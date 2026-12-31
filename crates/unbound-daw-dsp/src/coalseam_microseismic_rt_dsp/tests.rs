use assert_no_alloc::assert_no_alloc;
use std::fs;
use std::path::Path;

use super::{
    COALSEAM_DENORMAL_FLOOR, COALSEAM_RT_MAX_BLOCK_FRAMES, COALSEAM_SPECTRUM_BINS,
    CoalseamMicroseismicRtProcessor, CoalseamRtConfig, CoalseamRtDspError,
};

fn default_config() -> CoalseamRtConfig {
    CoalseamRtConfig {
        sample_rate_hz: 2000.0,
        roof_low_band_high_hz: 40.0,
        fracture_band_high_hz: 240.0,
        ae_precursor_high_hz: 800.0,
        sta_alpha: 0.1,
        lta_alpha: 0.002,
        sta_lta_trigger_ratio: 3.5,
    }
}

#[test]
fn invalid_config_and_empty_input_rejected() {
    let mut bad_sr = default_config();
    bad_sr.sample_rate_hz = 0.0;
    assert_eq!(
        CoalseamMicroseismicRtProcessor::new(bad_sr).err(),
        Some(CoalseamRtDspError::InvalidSampleRate)
    );

    let mut bad_bands = default_config();
    bad_bands.fracture_band_high_hz = bad_bands.roof_low_band_high_hz;
    assert_eq!(
        CoalseamMicroseismicRtProcessor::new(bad_bands).err(),
        Some(CoalseamRtDspError::InvalidFrequencyBands)
    );

    let mut bad_det = default_config();
    bad_det.lta_alpha = bad_det.sta_alpha;
    assert_eq!(
        CoalseamMicroseismicRtProcessor::new(bad_det).err(),
        Some(CoalseamRtDspError::InvalidDetectorConfig)
    );

    let created = CoalseamMicroseismicRtProcessor::new(default_config());
    assert!(created.is_ok());
    if let Ok(mut proc) = created {
        let res = proc.process_block(&[]);
        assert_eq!(res.err(), Some(CoalseamRtDspError::EmptyInputBuffer));
    }
}

#[test]
fn zero_alloc_rt_block() {
    let created = CoalseamMicroseismicRtProcessor::new(default_config());
    assert!(created.is_ok());
    let Ok(mut proc) = created else {
        return;
    };

    let mut block = [0.0_f32; 256];
    for (idx, sample) in block.iter_mut().enumerate() {
        let t = (idx as f32) / 2000.0;
        *sample = 0.05 * (2.0 * std::f32::consts::PI * 120.0 * t).sin();
    }

    let mut last_processed = 0_u64;
    for _ in 0..1000 {
        let outcome = assert_no_alloc(|| proc.process_block(&block));
        assert!(outcome.is_ok());
        if let Ok(tel) = outcome {
            last_processed = tel.processed_samples;
            assert_eq!(tel.spectrum_bins_db.len(), COALSEAM_SPECTRUM_BINS);
        }
    }
    assert_eq!(last_processed, 1000 * 256);
}

#[test]
fn sta_lta_burst_trigger() {
    let created = CoalseamMicroseismicRtProcessor::new(default_config());
    assert!(created.is_ok());
    let Ok(mut proc) = created else {
        return;
    };

    let mut bg = [0.0_f32; 256];
    for (idx, sample) in bg.iter_mut().enumerate() {
        let sign = if idx % 2 == 0 { 1.0 } else { -1.0 };
        *sample = sign * 0.02;
    }

    let mut baseline_ratio = 0.0_f32;
    for _ in 0..10 {
        if let Ok(tel) = proc.process_block(&bg) {
            baseline_ratio = tel.sta_lta_ratio;
        }
    }
    assert!(baseline_ratio < 3.5);

    let mut burst = [0.0_f32; 256];
    for (idx, sample) in burst.iter_mut().enumerate() {
        let t = (idx as f32) / 2000.0;
        *sample = 0.85 * (2.0 * std::f32::consts::PI * 140.0 * t).sin();
    }

    let res = proc.process_block(&burst);
    assert!(res.is_ok());
    if let Ok(tel) = res {
        assert!(tel.sta_lta_ratio >= 3.5);
        assert!(tel.burst_triggered);
        assert!(tel.coal_fracture_rms > tel.roof_pressure_rms);
    }
}

#[test]
fn nan_inf_subnormal_sanitize() {
    let created = CoalseamMicroseismicRtProcessor::new(default_config());
    assert!(created.is_ok());
    let Ok(mut proc) = created else {
        return;
    };

    let subnormal = f32::from_bits(1);
    let tiny = COALSEAM_DENORMAL_FLOOR * 0.25;
    let mut input = [0.0_f32; 64];
    input[0] = f32::NAN;
    input[1] = f32::INFINITY;
    input[2] = f32::NEG_INFINITY;
    input[3] = subnormal;
    input[4] = tiny;
    input[5] = 0.25;

    let res = proc.process_block(&input);
    assert!(res.is_ok());
    if let Ok(tel) = res {
        assert_eq!(tel.sanitized_sample_count, 5);
        assert!(tel.roof_pressure_rms.is_finite());
        assert!(tel.coal_fracture_rms.is_finite());
        assert!(tel.ae_precursor_rms.is_finite());
        assert!(tel.sta_lta_ratio.is_finite());
        assert!(tel.block_energy_accum.is_finite());
        for bin in tel.spectrum_bins_db {
            assert!(bin.is_finite());
        }
    }
}

#[test]
fn overrun_accounting() {
    let created = CoalseamMicroseismicRtProcessor::new(default_config());
    assert!(created.is_ok());
    let Ok(mut proc) = created else {
        return;
    };

    let oversized = [0.1_f32; COALSEAM_RT_MAX_BLOCK_FRAMES + 128];
    let res = proc.process_block(&oversized);
    assert!(res.is_ok());
    if let Ok(tel) = res {
        assert_eq!(tel.overrun_count, 1);
        assert_eq!(tel.processed_samples, COALSEAM_RT_MAX_BLOCK_FRAMES as u64);
    }

    let res2 = proc.process_block(&oversized);
    assert!(res2.is_ok());
    if let Ok(tel2) = res2 {
        assert_eq!(tel2.overrun_count, 2);
        assert_eq!(
            tel2.processed_samples,
            (COALSEAM_RT_MAX_BLOCK_FRAMES * 2) as u64
        );
    }

    proc.reset();
    let normal = [0.0_f32; 64];
    let res3 = proc.process_block(&normal);
    assert!(res3.is_ok());
    if let Ok(tel3) = res3 {
        assert_eq!(tel3.overrun_count, 0);
        assert_eq!(tel3.processed_samples, 64);
    }
}

#[test]
fn rt_vs_offline_consistency() {
    let cfg = default_config();
    let offline_created = CoalseamMicroseismicRtProcessor::new(cfg);
    let rt_created = CoalseamMicroseismicRtProcessor::new(cfg);
    assert!(offline_created.is_ok());
    assert!(rt_created.is_ok());
    let (Ok(mut offline_proc), Ok(mut rt_proc)) = (offline_created, rt_created) else {
        return;
    };

    let mut signal = [0.0_f32; 512];
    for (idx, sample) in signal.iter_mut().enumerate() {
        let t = (idx as f32) / cfg.sample_rate_hz;
        *sample = 0.2 * (2.0 * std::f32::consts::PI * 20.0 * t).sin()
            + 0.3 * (2.0 * std::f32::consts::PI * 120.0 * t).sin()
            + 0.1 * (2.0 * std::f32::consts::PI * 420.0 * t).sin();
    }

    let offline_res = offline_proc.process_block(&signal);
    assert!(offline_res.is_ok());

    let mut rt_energy_sum = 0.0_f32;
    let mut rt_peak_ratio = 0.0_f32;
    let mut rt_last = None;
    for chunk in signal.chunks(64) {
        let res = rt_proc.process_block(chunk);
        assert!(res.is_ok());
        if let Ok(tel) = res {
            rt_energy_sum += tel.block_energy_accum;
            if tel.sta_lta_ratio > rt_peak_ratio {
                rt_peak_ratio = tel.sta_lta_ratio;
            }
            rt_last = Some(tel);
        }
    }

    if let (Ok(off), Some(rt)) = (offline_res, rt_last) {
        assert!((off.block_energy_accum - rt_energy_sum).abs() < 1.0e-4);
        assert!((off.sta_lta_ratio - rt_peak_ratio).abs() < 1.0e-4);
        assert_eq!(off.processed_samples, rt.processed_samples);
    }
}

fn has_standalone_gen_ident(src: &str) -> bool {
    let target = concat!("g", "e", "n");
    src.split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .any(|tok| tok == target)
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("coalseam_microseismic_rt_dsp");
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
                "forbidden token found in {}",
                path.display()
            );
        }
        assert!(
            !has_standalone_gen_ident(&content),
            "forbidden reserved ident found in {}",
            path.display()
        );
    }
    assert!(checked >= 5);
}
