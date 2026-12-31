use assert_no_alloc::assert_no_alloc;
use core::f32::consts::PI;
use std::fs;
use std::path::Path;

use super::{
    BESS_AE_BAND_COUNT, BESS_AE_WINDOW_LEN, BESS_DENORMAL_FLOOR, BessRtDspConfig, BessRtDspError,
    BessVentBoilingRtProcessor,
};

fn default_config() -> BessRtDspConfig {
    BessRtDspConfig {
        sample_rate_hz: 48_000.0,
        boiling_hf_low_hz: 8_000.0,
        boiling_ratio_threshold: 2.5,
        venting_crest_threshold: 4.0,
        venting_kurtosis_threshold: 6.0,
        floor_ema_alpha: 0.1,
    }
}

#[test]
fn invalid_config_and_empty_input_rejected() {
    let mut bad_sr = default_config();
    bad_sr.sample_rate_hz = 0.0;
    let mut p_sr = BessVentBoilingRtProcessor::new(bad_sr);
    assert_eq!(
        p_sr.process_block(&[0.1; 16]).err(),
        Some(BessRtDspError::InvalidSampleRate)
    );

    let mut bad_band = default_config();
    bad_band.boiling_hf_low_hz = 24_000.0;
    let mut p_band = BessVentBoilingRtProcessor::new(bad_band);
    assert_eq!(
        p_band.process_block(&[0.1; 16]).err(),
        Some(BessRtDspError::InvalidThresholdConfig)
    );

    let mut bad_thresh = default_config();
    bad_thresh.venting_crest_threshold = 0.5;
    let mut p_thresh = BessVentBoilingRtProcessor::new(bad_thresh);
    assert_eq!(
        p_thresh.process_block(&[0.1; 16]).err(),
        Some(BessRtDspError::InvalidThresholdConfig)
    );

    let mut p_ok = BessVentBoilingRtProcessor::new(default_config());
    assert_eq!(
        p_ok.process_block(&[]).err(),
        Some(BessRtDspError::EmptyInputBuffer)
    );
}

#[test]
fn zero_alloc_rt_block() {
    let mut proc = BessVentBoilingRtProcessor::new(default_config());
    let mut block = [0.0_f32; BESS_AE_WINDOW_LEN];
    for (idx, sample) in block.iter_mut().enumerate() {
        let t = (idx as f32) / 48_000.0;
        *sample = 0.2 * (2.0 * PI * 1_000.0 * t).sin();
    }

    for _ in 0..1000 {
        let res = assert_no_alloc(|| proc.process_block(&block));
        assert!(res.is_ok());
        if let Ok(metrics) = res {
            assert!(metrics.rms_energy.is_finite());
            assert_eq!(metrics.band_energy.len(), BESS_AE_BAND_COUNT);
        }
    }
}

#[test]
fn boiling_hf_trigger() {
    let mut proc = BessVentBoilingRtProcessor::new(default_config());
    let mut lf_block = [0.0_f32; BESS_AE_WINDOW_LEN];
    for (idx, sample) in lf_block.iter_mut().enumerate() {
        let t = (idx as f32) / 48_000.0;
        *sample = 0.4 * (2.0 * PI * 1_200.0 * t).sin();
    }
    let lf_res = proc.process_block(&lf_block);
    assert!(lf_res.is_ok());
    if let Ok(metrics) = lf_res {
        assert!(!metrics.boiling_triggered);
        assert!(metrics.boiling_hf_lf_ratio < 1.0);
    }

    proc.reset();
    let mut hf_block = [0.0_f32; BESS_AE_WINDOW_LEN];
    for (idx, sample) in hf_block.iter_mut().enumerate() {
        let t = (idx as f32) / 48_000.0;
        *sample = 0.4 * (2.0 * PI * 14_000.0 * t).sin();
    }
    let hf_res = proc.process_block(&hf_block);
    assert!(hf_res.is_ok());
    if let Ok(metrics) = hf_res {
        assert!(metrics.boiling_triggered);
        assert!(metrics.boiling_hf_lf_ratio >= 2.5);
        assert!(metrics.band_energy[2] + metrics.band_energy[3] > metrics.band_energy[0]);
    }
}

#[test]
fn valve_vent_impulse_trigger() {
    let mut proc = BessVentBoilingRtProcessor::new(default_config());
    let mut steady = [0.0_f32; BESS_AE_WINDOW_LEN];
    for (idx, sample) in steady.iter_mut().enumerate() {
        let t = (idx as f32) / 48_000.0;
        *sample = 0.25 * (2.0 * PI * 2_000.0 * t).sin();
    }
    let steady_res = proc.process_block(&steady);
    assert!(steady_res.is_ok());
    if let Ok(metrics) = steady_res {
        assert!(!metrics.valve_vent_triggered);
    }

    let mut impulse = [0.0_f32; BESS_AE_WINDOW_LEN];
    impulse[128] = 1.0;
    let imp_res = proc.process_block(&impulse);
    assert!(imp_res.is_ok());
    if let Ok(metrics) = imp_res {
        assert!(metrics.valve_vent_triggered);
        assert!(metrics.crest_factor >= 4.0);
        assert!(metrics.kurtosis >= 6.0);
    }
}

#[test]
fn nan_inf_subnormal_sanitize() {
    let mut proc = BessVentBoilingRtProcessor::new(default_config());
    let mut input = [0.0_f32; BESS_AE_WINDOW_LEN];
    input[0] = f32::NAN;
    input[1] = f32::INFINITY;
    input[2] = f32::NEG_INFINITY;
    input[3] = f32::from_bits(1);
    input[4] = BESS_DENORMAL_FLOOR * 0.25;
    input[5] = 0.3;

    let res = proc.process_block(&input);
    assert!(res.is_ok());
    if let Ok(metrics) = res {
        assert_eq!(metrics.sanitized_sample_count, 5);
        assert!(metrics.rms_energy.is_finite());
        assert!(metrics.peak_abs.is_finite());
        assert!(metrics.crest_factor.is_finite());
        assert!(metrics.kurtosis.is_finite());
        assert!(metrics.boiling_hf_lf_ratio.is_finite());
        for energy in metrics.band_energy {
            assert!(energy.is_finite());
        }
    }
}

fn has_standalone_ident(src: &str, target: &str) -> bool {
    src.split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .any(|tok| tok == target)
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("bess_vent_boiling_rt_dsp");
    let entries = fs::read_dir(&dir);
    assert!(entries.is_ok());
    let Ok(read_dir) = entries else {
        return;
    };

    let forbidden_substrings: &[&str] = &[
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

    let forbidden_idents: &[&str] = &[
        concat!("g", "en"),
        concat!("V", "ec"),
        concat!("Str", "ing"),
        concat!("B", "ox"),
        concat!("BTree", "Map"),
        concat!("BTree", "Set"),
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
        for token in forbidden_substrings {
            assert!(
                !content.contains(token),
                "forbidden token found in {}",
                path.display()
            );
        }
        for ident in forbidden_idents {
            assert!(
                !has_standalone_ident(&content, ident),
                "forbidden ident found in {}",
                path.display()
            );
        }
    }
    assert!(checked >= 4);
}
