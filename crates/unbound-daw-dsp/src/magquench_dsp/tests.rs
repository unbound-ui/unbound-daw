use assert_no_alloc::assert_no_alloc;
use std::f32::consts::PI;
use std::fs;
use std::path::Path;

use super::{
    MAGQUENCH_DENORMAL_FLOOR, MAGQUENCH_RT_MAX_FRAMES, MAGQUENCH_RT_SPECTRUM_BINS,
    MagquenchRtConfig, MagquenchRtDspError, MagquenchRtProcessor,
};

fn default_config() -> MagquenchRtConfig {
    MagquenchRtConfig::default()
}

#[test]
fn invalid_config_and_dual_buffer_rejected() {
    let mut bad_sr = default_config();
    bad_sr.sample_rate_hz = 4_000.0;
    assert_eq!(
        MagquenchRtProcessor::new(bad_sr).err(),
        Some(MagquenchRtDspError::InvalidSampleRate)
    );

    let mut bad_band = default_config();
    bad_band.ae_bp_high_hz = bad_band.ae_bp_low_hz;
    assert_eq!(
        MagquenchRtProcessor::new(bad_band).err(),
        Some(MagquenchRtDspError::InvalidBandConfig)
    );

    let mut bad_thresh = default_config();
    bad_thresh.floor_ema_alpha = 1.0;
    assert_eq!(
        MagquenchRtProcessor::new(bad_thresh).err(),
        Some(MagquenchRtDspError::InvalidThresholdConfig)
    );

    let created = MagquenchRtProcessor::new(default_config());
    assert!(created.is_ok());
    if let Ok(mut proc) = created {
        let empty: [f32; 0] = [];
        assert_eq!(
            proc.process_dual_block(&empty, &empty).err(),
            Some(MagquenchRtDspError::InvalidDualChannelBuffer)
        );
        let a = [0.0_f32; 16];
        let b = [0.0_f32; 8];
        assert_eq!(
            proc.process_dual_block(&a, &b).err(),
            Some(MagquenchRtDspError::InvalidDualChannelBuffer)
        );
    }

    let errors = [
        MagquenchRtDspError::InvalidSampleRate,
        MagquenchRtDspError::InvalidBandConfig,
        MagquenchRtDspError::InvalidThresholdConfig,
        MagquenchRtDspError::InvalidDualChannelBuffer,
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(!msg.chars().any(|ch| ch.is_ascii_alphabetic()));
    }
}

#[test]
fn zero_alloc_dual_block() {
    let created = MagquenchRtProcessor::new(default_config());
    assert!(created.is_ok());
    let Ok(mut proc) = created else {
        return;
    };

    let mut ch_a = [0.0_f32; 256];
    let mut ch_b = [0.0_f32; 256];
    for idx in 0..256 {
        let t = (idx as f32) / 48_000.0;
        let v = 0.04 * (2.0 * PI * 8_000.0 * t).sin();
        ch_a[idx] = v;
        ch_b[idx] = v;
    }

    let mut last_processed = 0_u64;
    for _ in 0..1000 {
        let outcome = assert_no_alloc(|| proc.process_dual_block(&ch_a, &ch_b));
        assert!(outcome.is_ok());
        if let Ok(tel) = outcome {
            last_processed = tel.processed_samples;
            assert_eq!(tel.spectrum_bins_db.len(), MAGQUENCH_RT_SPECTRUM_BINS);
            assert!(tel.ae_band_rms.is_finite());
            assert!(tel.boiling_floor_db.is_finite());
        }
    }
    assert_eq!(last_processed, 1000 * 256);
}

#[test]
fn stick_slip_burst_detection() {
    let cfg = default_config();
    let created = MagquenchRtProcessor::new(cfg);
    assert!(created.is_ok());
    let Ok(mut proc) = created else {
        return;
    };

    let mut quiet = [0.0_f32; 256];
    for (idx, slot) in quiet.iter_mut().enumerate() {
        let t = (idx as f32) / cfg.sample_rate_hz;
        *slot = 0.004 * (2.0 * PI * 9_000.0 * t).sin();
    }
    for _ in 0..4 {
        let res = proc.process_dual_block(&quiet, &quiet);
        assert!(res.is_ok());
        if let Ok(tel) = res {
            assert_eq!(tel.burst_count_block, 0);
        }
    }

    let mut burst = quiet;
    for idx in 120..136 {
        let local = (idx - 120) as f32;
        let env = (PI * local / 15.0).sin();
        let carrier = (2.0 * PI * 10_000.0 * (idx as f32) / cfg.sample_rate_hz).sin();
        burst[idx] += 0.9 * env * carrier;
    }

    let res = proc.process_dual_block(&burst, &burst);
    assert!(res.is_ok());
    if let Ok(tel) = res {
        assert!(tel.burst_count_block >= 1);
        assert!(tel.ae_crest_factor >= cfg.burst_crest_threshold);
        assert!(tel.ae_peak_amplitude > 0.2);
    }
}

#[test]
fn boiling_floor_flag_trigger() {
    let cfg = default_config();
    let created = MagquenchRtProcessor::new(cfg);
    assert!(created.is_ok());
    let Ok(mut proc) = created else {
        return;
    };

    let silent = [0.0_f32; 256];
    let quiet_res = proc.process_dual_block(&silent, &silent);
    assert!(quiet_res.is_ok());
    if let Ok(tel) = quiet_res {
        assert!(!tel.boiling_onset_flag);
        assert!(tel.boiling_floor_db < cfg.boiling_floor_threshold_db);
    }

    let mut boiling = [0.0_f32; 256];
    for (idx, slot) in boiling.iter_mut().enumerate() {
        let t = (idx as f32) / cfg.sample_rate_hz;
        *slot = 0.25 * (2.0 * PI * 800.0 * t).sin() + 0.15 * (2.0 * PI * 1_400.0 * t).sin();
    }

    let mut triggered = false;
    let mut final_floor_db = -120.0_f32;
    for _ in 0..24 {
        let res = proc.process_dual_block(&boiling, &boiling);
        assert!(res.is_ok());
        if let Ok(tel) = res {
            triggered = tel.boiling_onset_flag;
            final_floor_db = tel.boiling_floor_db;
        }
    }
    assert!(triggered);
    assert!(final_floor_db >= cfg.boiling_floor_threshold_db);
}

#[test]
fn nan_inf_subnormal_sanitize() {
    let created = MagquenchRtProcessor::new(default_config());
    assert!(created.is_ok());
    let Ok(mut proc) = created else {
        return;
    };

    let subnormal = f32::from_bits(1);
    let tiny = MAGQUENCH_DENORMAL_FLOOR * 0.25;
    let mut a = [0.0_f32; 64];
    let mut b = [0.0_f32; 64];
    a[0] = f32::NAN;
    a[1] = f32::INFINITY;
    a[2] = f32::NEG_INFINITY;
    b[3] = subnormal;
    b[4] = tiny;
    a[5] = 0.2;
    b[5] = 0.2;

    let res = proc.process_dual_block(&a, &b);
    assert!(res.is_ok());
    if let Ok(tel) = res {
        assert_eq!(tel.sanitized_sample_count, 5);
        assert!(tel.ae_band_rms.is_finite());
        assert!(tel.ae_peak_amplitude.is_finite());
        assert!(tel.ae_crest_factor.is_finite());
        assert!(tel.boiling_floor_db.is_finite());
        for bin in tel.spectrum_bins_db {
            assert!(bin.is_finite());
        }
    }

    let all_nan = [f32::NAN; 64];
    let nan_res = proc.process_dual_block(&all_nan, &all_nan);
    assert!(nan_res.is_ok());
    if let Ok(tel) = nan_res {
        assert_eq!(tel.sanitized_sample_count, 5 + 128);
        assert!(tel.ae_band_rms.is_finite());
        assert!(tel.ae_peak_amplitude.is_finite());
        assert!(tel.ae_crest_factor.is_finite());
        assert!(tel.boiling_floor_db.is_finite());
        for bin in tel.spectrum_bins_db {
            assert!(bin.is_finite());
        }
    }
}

#[test]
fn overrun_count_guard() {
    let created = MagquenchRtProcessor::new(default_config());
    assert!(created.is_ok());
    let Ok(mut proc) = created else {
        return;
    };

    let oversized = [0.05_f32; MAGQUENCH_RT_MAX_FRAMES + 128];
    let first = proc.process_dual_block(&oversized, &oversized);
    assert!(first.is_ok());
    if let Ok(tel) = first {
        assert_eq!(tel.overrun_count, 1);
        assert_eq!(tel.processed_samples, MAGQUENCH_RT_MAX_FRAMES as u64);
    }

    let second = proc.process_dual_block(&oversized, &oversized);
    assert!(second.is_ok());
    if let Ok(tel) = second {
        assert_eq!(tel.overrun_count, 2);
        assert_eq!(tel.processed_samples, (MAGQUENCH_RT_MAX_FRAMES * 2) as u64);
    }

    proc.reset();
    let normal = [0.0_f32; 64];
    let third = proc.process_dual_block(&normal, &normal);
    assert!(third.is_ok());
    if let Ok(tel) = third {
        assert_eq!(tel.overrun_count, 0);
        assert_eq!(tel.processed_samples, 64);
    }
}

fn has_standalone_reserved_ident(src: &str) -> bool {
    let target = concat!("g", "e", "n");
    src.split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_')
        .any(|tok| tok == target)
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("magquench_dsp");
    let entries = fs::read_dir(&dir);
    assert!(entries.is_ok());
    let Ok(read_dir) = entries else {
        return;
    };

    let forbidden: &[&str] = &[
        concat!("/", "/"),
        concat!("/", "*"),
        concat!("*", "/"),
        concat!("un", "safe"),
        concat!("ex", "tern"),
        concat!("trans", "mute"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("un", "wrap"),
        concat!("ex", "pect"),
        concat!("pan", "ic!"),
        concat!("to", "do!"),
        concat!("unimple", "mented!"),
        concat!("unreach", "able!"),
    ];

    let mut checked = 0_usize;
    for item in read_dir {
        assert!(item.is_ok());
        let Ok(entry) = item else {
            continue;
        };
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        let read_res = fs::read_to_string(&path);
        assert!(read_res.is_ok());
        let Ok(content) = read_res else {
            continue;
        };
        checked += 1;
        for token in forbidden {
            assert!(
                !content.contains(token),
                "发现禁用标记于 {}",
                path.display()
            );
        }
        assert!(
            !has_standalone_reserved_ident(&content),
            "发现保留标识符于 {}",
            path.display()
        );
    }
    assert_eq!(checked, 5);
}
