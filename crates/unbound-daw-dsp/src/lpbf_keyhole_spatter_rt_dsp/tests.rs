use core::f32::consts::TAU;
use std::fs;
use std::path::Path;

use assert_no_alloc::assert_no_alloc;

use super::{
    LPBF_DSP_FRAME_SIZE, LPBF_DSP_NUM_BANDS, LpbfDspConfig, LpbfKeyholeSpatterRtProcessor,
    RtMeltRegimeFlag,
};

fn default_config(sample_rate_hz: f32) -> LpbfDspConfig {
    let band_center_hz = if sample_rate_hz >= 192_000.0 {
        [4_000.0, 16_000.0, 42_000.0, 72_000.0]
    } else if sample_rate_hz >= 96_000.0 {
        [2_000.0, 8_000.0, 20_000.0, 36_000.0]
    } else {
        [1_500.0, 4_500.0, 10_000.0, 18_000.0]
    };

    LpbfDspConfig {
        sample_rate_hz,
        band_center_hz,
        keyhole_ratio_threshold: 0.55,
        lof_energy_floor_db: -60.0,
        spatter_kurtosis_threshold: 6.0,
        recoater_impact_threshold: 0.45,
        smoothing_alpha: 0.85,
    }
}

fn fill_sine(buf: &mut [f32], freq_hz: f32, sample_rate_hz: f32, amp: f32) {
    let mut idx = 0;
    while idx < buf.len() {
        let phase = TAU * freq_hz * (idx as f32) / sample_rate_hz;
        buf[idx] = amp * phase.sin();
        idx += 1;
    }
}

fn is_ident_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_'
}

fn contains_standalone_ident(src: &str, needle: &str) -> bool {
    let mut start = 0;
    while let Some(rel) = src[start..].find(needle) {
        let abs = start + rel;
        let prev_ok = src[..abs]
            .chars()
            .next_back()
            .is_none_or(|c| !is_ident_char(c));
        let end = abs + needle.len();
        let next_ok = src[end..].chars().next().is_none_or(|c| !is_ident_char(c));
        if prev_ok && next_ok {
            return true;
        }
        start = end;
    }
    false
}

#[test]
fn zero_heap_alloc_realtime_block() {
    let rates = [48_000.0_f32, 96_000.0_f32, 192_000.0_f32];
    for sr in rates {
        let cfg = default_config(sr);
        let mut proc = LpbfKeyholeSpatterRtProcessor::new(cfg);
        let mut air = [0.0_f32; LPBF_DSP_FRAME_SIZE];
        let mut ae = [0.0_f32; LPBF_DSP_FRAME_SIZE];
        fill_sine(&mut air, cfg.band_center_hz[0], sr, 0.25);
        fill_sine(&mut ae, cfg.band_center_hz[1], sr, 0.2);

        let mut frame_idx = 0;
        while frame_idx < 128 {
            let frame = assert_no_alloc(|| proc.process_block(&air, &ae));
            assert!(frame.airborne_rms.is_finite());
            assert!(frame.substrate_ae_rms.is_finite());
            assert!(frame.keyhole_band_ratio.is_finite());
            assert!(frame.envelope_kurtosis.is_finite());
            assert!(frame.keyhole_probability.is_finite());
            let mut b = 0;
            while b < LPBF_DSP_NUM_BANDS {
                assert!(frame.band_energies_db[b].is_finite());
                b += 1;
            }
            frame_idx += 1;
        }
        assert_eq!(
            proc.last_telemetry().regime_flag,
            RtMeltRegimeFlag::Conduction
        );
    }
}

#[test]
fn synthetic_keyhole_spatter_recoater_detection() {
    let sr = 96_000.0_f32;
    let cfg = default_config(sr);
    let mut proc = LpbfKeyholeSpatterRtProcessor::new(cfg);

    let mut air = [0.0_f32; LPBF_DSP_FRAME_SIZE];
    let mut ae = [0.0_f32; LPBF_DSP_FRAME_SIZE];

    fill_sine(&mut air, cfg.band_center_hz[0], sr, 0.3);
    fill_sine(&mut ae, cfg.band_center_hz[0], sr, 0.3);
    let baseline = proc.process_block(&air, &ae);
    assert_eq!(baseline.regime_flag, RtMeltRegimeFlag::Conduction);

    fill_sine(
        &mut air,
        cfg.band_center_hz[LPBF_DSP_NUM_BANDS - 1],
        sr,
        0.5,
    );
    fill_sine(&mut ae, cfg.band_center_hz[LPBF_DSP_NUM_BANDS - 1], sr, 0.5);
    let mut keyhole_frame = proc.process_block(&air, &ae);
    let mut step = 0;
    while step < 3 {
        keyhole_frame = proc.process_block(&air, &ae);
        step += 1;
    }
    assert!(keyhole_frame.keyhole_band_ratio > baseline.keyhole_band_ratio + 0.4);
    assert_eq!(keyhole_frame.regime_flag, RtMeltRegimeFlag::KeyholeAlert);

    proc.reset();
    let mut spatter_air = [0.0_f32; LPBF_DSP_FRAME_SIZE];
    let mut spatter_ae = [0.0_f32; LPBF_DSP_FRAME_SIZE];
    spatter_air[20] = 0.9;
    spatter_air[160] = -0.85;
    fill_sine(&mut spatter_ae, cfg.band_center_hz[0], sr, 0.05);
    let spatter_frame = proc.process_block(&spatter_air, &spatter_ae);
    assert!(spatter_frame.envelope_kurtosis >= cfg.spatter_kurtosis_threshold);
    assert!(spatter_frame.spatter_burst_count >= 1);

    proc.reset();
    let impact_air = [0.0_f32; LPBF_DSP_FRAME_SIZE];
    let mut impact_ae = [0.0_f32; LPBF_DSP_FRAME_SIZE];
    fill_sine(&mut impact_ae, 200.0, sr, 0.95);
    let impact_frame = proc.process_block(&impact_air, &impact_ae);
    assert!(impact_frame.recoater_impact_detected);
}

#[test]
fn nan_inf_and_empty_slice_resilience() {
    let mut proc = LpbfKeyholeSpatterRtProcessor::new(default_config(48_000.0));
    let empty: [f32; 0] = [];

    let f_empty = proc.process_block(&empty, &empty);
    assert!(f_empty.airborne_rms.is_finite());
    assert!(f_empty.substrate_ae_rms.is_finite());
    assert!(f_empty.keyhole_band_ratio.is_finite());

    let short_air = [0.2_f32; 16];
    let long_ae = [0.1_f32; 64];
    let f_mismatch = proc.process_block(&short_air, &long_ae);
    assert!(f_mismatch.airborne_rms.is_finite());
    assert!(f_mismatch.substrate_ae_rms.is_finite());
    assert!(f_mismatch.keyhole_probability.is_finite());

    let dirty_air = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        0.0,
        0.5,
        -0.5,
        f32::NAN,
        0.1,
    ];
    let dirty_ae = [
        f32::INFINITY,
        f32::NAN,
        0.2,
        f32::NEG_INFINITY,
        -0.3,
        0.4,
        0.0,
        f32::NAN,
    ];
    let f_dirty = proc.process_block(&dirty_air, &dirty_ae);
    assert!(f_dirty.airborne_rms.is_finite());
    assert!(f_dirty.substrate_ae_rms.is_finite());
    assert!(f_dirty.keyhole_band_ratio.is_finite());
    assert!(f_dirty.envelope_kurtosis.is_finite());
    assert!(f_dirty.keyhole_probability.is_finite());
    for energy in f_dirty.band_energies_db {
        assert!(energy.is_finite());
    }
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("lpbf_keyhole_spatter_rt_dsp");
    let entries = fs::read_dir(&dir);
    assert!(entries.is_ok());

    let forbidden_always = [
        concat!("/", "/"),
        concat!("/", "*"),
        concat!("*", "/"),
        concat!("un", "safe"),
        concat!("ex", "tern"),
        concat!("trans", "mute"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!(".un", "wrap("),
        concat!(".ex", "pect("),
        concat!("pan", "ic!"),
        concat!("to", "do!"),
        concat!("unimple", "mented!"),
    ];
    let forbidden_rt_alloc = [
        concat!("V", "ec"),
        concat!("Str", "ing"),
        concat!("B", "ox"),
        concat!("BTree", "Map"),
    ];
    let gen_kw = concat!("g", "en");

    let mut checked = 0_usize;
    if let Ok(read_dir) = entries {
        for item in read_dir.flatten() {
            let path = item.path();
            let is_rs = path.extension().and_then(|e| e.to_str()) == Some("rs");
            if !is_rs {
                continue;
            }
            let content = fs::read_to_string(&path);
            assert!(content.is_ok());
            if let Ok(text) = content {
                let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
                for tok in forbidden_always {
                    assert!(
                        !text.contains(tok),
                        "forbidden token {tok} found in {file_name}"
                    );
                }
                assert!(
                    !contains_standalone_ident(&text, gen_kw),
                    "reserved ident found in {file_name}"
                );
                if file_name != "tests.rs" {
                    for tok in forbidden_rt_alloc {
                        assert!(
                            !contains_standalone_ident(&text, tok),
                            "heap container {tok} found in RT file {file_name}"
                        );
                    }
                }
                checked += 1;
            }
        }
    }
    assert!(checked >= 5);
}
