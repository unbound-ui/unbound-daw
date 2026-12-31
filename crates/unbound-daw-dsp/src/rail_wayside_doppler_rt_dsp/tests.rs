use std::collections::BTreeSet;
use std::f32::consts::TAU;
use std::fs;
use std::path::Path;

use assert_no_alloc::assert_no_alloc;

use super::{
    ENVELOPE_RING_LEN, MAX_BLOCK_FRAMES, RailWaysideDopplerError, RailWaysideDopplerProcessor,
    SPEED_OF_SOUND_MPS, WaysideDopplerConfig, sanitize_sample, validate_config,
};

fn default_config() -> WaysideDopplerConfig {
    WaysideDopplerConfig {
        sample_rate_hz: 48_000.0,
        track_offset_m: 7.5,
        train_speed_mps: 60.0,
        flat_impact_threshold: 0.35,
    }
}

#[test]
fn rt_hot_path_zero_alloc_under_assert_no_alloc() {
    let mut proc = RailWaysideDopplerProcessor::new(default_config());
    let mut input = [0.0_f32; MAX_BLOCK_FRAMES];
    let mut output = [0.0_f32; MAX_BLOCK_FRAMES];
    for (idx, sample) in input.iter_mut().enumerate() {
        let phase = TAU * 800.0 * (idx as f32 / 48_000.0);
        *sample = 0.25 * phase.sin();
    }

    let metrics = assert_no_alloc(|| proc.process_block(&input, &mut output));
    assert!(metrics.demodulated_freq_ratio >= 0.5 && metrics.demodulated_freq_ratio <= 1.5);
    assert!(metrics.envelope_rms.is_finite());
    assert!(metrics.peak_impact.is_finite());
    assert!(metrics.crest_factor.is_finite());
    assert!(metrics.corrugation_energy_ratio.is_finite());
}

#[test]
fn doppler_freq_ratio_stays_within_bounds_across_speeds() {
    for speed in [0.0_f32, 15.0, 50.0, 90.0, 125.0, 200.0, -10.0, f32::NAN] {
        let cfg = WaysideDopplerConfig {
            sample_rate_hz: 48_000.0,
            track_offset_m: 5.0,
            train_speed_mps: speed,
            flat_impact_threshold: 0.3,
        };
        let mut proc = RailWaysideDopplerProcessor::new(cfg);
        let input = [0.2_f32; 256];
        let mut output = [0.0_f32; 256];
        for _ in 0..20 {
            let m = proc.process_block(&input, &mut output);
            assert!(m.demodulated_freq_ratio >= 0.5 && m.demodulated_freq_ratio <= 1.5);
            assert!(m.demodulated_freq_ratio.is_finite());
        }
    }
    assert!((SPEED_OF_SOUND_MPS - 343.0).abs() < 1.0e-5);
}

#[test]
fn doppler_ratio_increases_as_train_moves_past_sensor() {
    let cfg = WaysideDopplerConfig {
        sample_rate_hz: 1_000.0,
        track_offset_m: 5.0,
        train_speed_mps: 80.0,
        flat_impact_threshold: 10.0,
    };
    let mut proc = RailWaysideDopplerProcessor::new(cfg);
    let input = [0.1_f32; 128];
    let mut output = [0.0_f32; 128];
    let first = proc.process_block(&input, &mut output);
    let second = proc.process_block(&input, &mut output);
    assert!(second.demodulated_freq_ratio > first.demodulated_freq_ratio);
    assert!(first.demodulated_freq_ratio >= 1.0);
    assert!(second.demodulated_freq_ratio <= 1.5);
}

#[test]
fn periodic_wheel_flat_impacts_are_detected_and_counted() {
    let cfg = WaysideDopplerConfig {
        sample_rate_hz: 48_000.0,
        track_offset_m: 7.5,
        train_speed_mps: 40.0,
        flat_impact_threshold: 0.35,
    };
    let mut proc = RailWaysideDopplerProcessor::new(cfg);
    let mut input = [0.0_f32; MAX_BLOCK_FRAMES];
    let mut output = [0.0_f32; MAX_BLOCK_FRAMES];
    for pos in [64_usize, 192, 320, 448] {
        input[pos] = 1.0;
    }

    let metrics = proc.process_block(&input, &mut output);
    assert!(metrics.impact_event_count >= 4);
    assert!(metrics.peak_impact > 0.35);
    assert!(metrics.crest_factor > 1.5);
    assert_eq!(proc.total_impacts(), metrics.impact_event_count);
    assert_eq!(proc.envelope_history().len(), ENVELOPE_RING_LEN);
}

#[test]
fn nan_inf_and_subnormal_inputs_are_fully_sanitized() {
    let mut proc = RailWaysideDopplerProcessor::new(default_config());
    let mut input = [f32::NAN; 128];
    input[10] = f32::INFINITY;
    input[20] = f32::NEG_INFINITY;
    input[30] = f32::MIN_POSITIVE * 0.5;
    input[40] = -f32::MIN_POSITIVE * 0.25;
    let mut output = [0.0_f32; 128];

    let metrics = proc.process_block(&input, &mut output);
    assert!(output.iter().all(|s| s.is_finite() && !s.is_subnormal()));
    assert_eq!(metrics.envelope_rms, 0.0);
    assert_eq!(metrics.peak_impact, 0.0);
    assert_eq!(metrics.crest_factor, 0.0);
    assert_eq!(metrics.corrugation_energy_ratio, 0.0);
    assert_eq!(sanitize_sample(f32::NAN), 0.0);
    assert_eq!(sanitize_sample(f32::INFINITY), 0.0);
    assert_eq!(sanitize_sample(f32::MIN_POSITIVE * 0.5), 0.0);
}

#[test]
fn reset_produces_bitwise_identical_output() {
    let mut proc = RailWaysideDopplerProcessor::new(default_config());
    let mut input = [0.0_f32; 256];
    for (idx, sample) in input.iter_mut().enumerate() {
        *sample = if idx % 64 == 0 {
            0.9
        } else {
            0.1 * (idx as f32 * 0.25).sin()
        };
    }
    let mut out_a = [0.0_f32; 256];
    let mut out_b = [0.0_f32; 256];

    let m_a = proc.process_block(&input, &mut out_a);
    proc.reset();
    let m_b = proc.process_block(&input, &mut out_b);

    for (a, b) in out_a.iter().zip(out_b.iter()) {
        assert_eq!(a.to_bits(), b.to_bits());
    }
    assert_eq!(
        m_a.demodulated_freq_ratio.to_bits(),
        m_b.demodulated_freq_ratio.to_bits()
    );
    assert_eq!(m_a.envelope_rms.to_bits(), m_b.envelope_rms.to_bits());
    assert_eq!(m_a.peak_impact.to_bits(), m_b.peak_impact.to_bits());
    assert_eq!(m_a.crest_factor.to_bits(), m_b.crest_factor.to_bits());
    assert_eq!(m_a.impact_event_count, m_b.impact_event_count);
    assert_eq!(
        m_a.corrugation_energy_ratio.to_bits(),
        m_b.corrugation_energy_ratio.to_bits()
    );
}

#[test]
fn empty_and_oversized_blocks_are_handled_safely() {
    let mut proc = RailWaysideDopplerProcessor::new(default_config());
    let empty_in: [f32; 0] = [];
    let mut empty_out: [f32; 0] = [];
    let m_empty = proc.process_block(&empty_in, &mut empty_out);
    assert_eq!(m_empty.demodulated_freq_ratio, 1.0);
    assert_eq!(m_empty.envelope_rms, 0.0);

    let big_in = [0.15_f32; MAX_BLOCK_FRAMES + 64];
    let mut big_out = [-1.0_f32; MAX_BLOCK_FRAMES + 64];
    let m_big = proc.process_block(&big_in, &mut big_out);
    assert!(m_big.envelope_rms.is_finite());
    assert_eq!(big_out[MAX_BLOCK_FRAMES], -1.0);
}

#[test]
fn validate_config_returns_chinese_errors() {
    assert!(validate_config(&default_config()).is_ok());

    let bad_sr = WaysideDopplerConfig {
        sample_rate_hz: 0.0,
        ..default_config()
    };
    assert_eq!(
        validate_config(&bad_sr),
        Err(RailWaysideDopplerError::InvalidSampleRate)
    );

    let bad_offset = WaysideDopplerConfig {
        track_offset_m: 0.2,
        ..default_config()
    };
    assert_eq!(
        validate_config(&bad_offset),
        Err(RailWaysideDopplerError::InvalidTrackOffset)
    );

    let bad_speed = WaysideDopplerConfig {
        train_speed_mps: 150.0,
        ..default_config()
    };
    assert_eq!(
        validate_config(&bad_speed),
        Err(RailWaysideDopplerError::InvalidTrainSpeed)
    );

    let bad_thresh = WaysideDopplerConfig {
        flat_impact_threshold: -0.1,
        ..default_config()
    };
    assert_eq!(
        validate_config(&bad_thresh),
        Err(RailWaysideDopplerError::InvalidImpactThreshold)
    );

    for err in [
        RailWaysideDopplerError::InvalidSampleRate,
        RailWaysideDopplerError::InvalidTrackOffset,
        RailWaysideDopplerError::InvalidTrainSpeed,
        RailWaysideDopplerError::InvalidImpactThreshold,
        RailWaysideDopplerError::BlockTooLarge,
    ] {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().all(|ch| !ch.is_ascii_alphabetic()));
    }
}

#[test]
fn corrugation_spatial_freq_estimation_is_finite_and_positive() {
    let cfg = WaysideDopplerConfig {
        sample_rate_hz: 48_000.0,
        track_offset_m: 7.5,
        train_speed_mps: 30.0,
        flat_impact_threshold: 0.9,
    };
    let mut proc = RailWaysideDopplerProcessor::new(cfg);
    let mut input = [0.0_f32; MAX_BLOCK_FRAMES];
    let mut output = [0.0_f32; MAX_BLOCK_FRAMES];
    for (idx, sample) in input.iter_mut().enumerate() {
        let phase = TAU * 600.0 * (idx as f32 / 48_000.0);
        *sample = 0.5 * phase.sin();
    }
    let _ = proc.process_block(&input, &mut output);
    let spatial = proc.estimate_corrugation_spatial_freq_cpm(MAX_BLOCK_FRAMES);
    assert!(spatial.is_finite());
    assert!(spatial > 0.0);
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("rail_wayside_doppler_rt_dsp");
    let entries = match fs::read_dir(&dir) {
        Ok(iter) => iter,
        Err(err) => {
            assert!(dir.exists(), "模块目录读取失败: {err}");
            return;
        }
    };

    let slash_slash = ["/", "/"].concat();
    let slash_star = ["/", "*"].concat();
    let star_slash = ["*", "/"].concat();
    let kw_u = ["un", "safe"].concat();
    let kw_e = ["ex", "tern"].concat();
    let kw_t = ["trans", "mute"].concat();
    let kw_hm = ["Hash", "Map"].concat();
    let kw_hs = ["Hash", "Set"].concat();
    let kw_uw = [".un", "wrap("].concat();
    let kw_ex = [".ex", "pect("].concat();
    let kw_pn = ["pan", "ic!("].concat();
    let kw_td = ["to", "do!("].concat();
    let kw_ui = ["unimple", "mented!("].concat();
    let kw_gr = ["g", "en"].concat();

    let mut checked = BTreeSet::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
            continue;
        }
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        let Ok(content) = fs::read_to_string(&path) else {
            continue;
        };

        assert!(!content.contains(&slash_slash), "{name} 禁止包含行注释");
        assert!(!content.contains(&slash_star), "{name} 禁止包含块注释开头");
        assert!(!content.contains(&star_slash), "{name} 禁止包含块注释结尾");

        for forbidden in [&kw_u, &kw_e, &kw_t, &kw_hm, &kw_hs] {
            assert!(
                !content.contains(forbidden.as_str()),
                "{name} 禁止包含 {forbidden}"
            );
        }

        if name != "tests.rs" {
            for forbidden in [&kw_uw, &kw_ex, &kw_pn, &kw_td, &kw_ui] {
                assert!(
                    !content.contains(forbidden.as_str()),
                    "{name} 生产路径禁止包含 {forbidden}"
                );
            }
        }

        for token in content.split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_')) {
            assert_ne!(token, kw_gr, "{name} 禁止使用保留字 {kw_gr}");
        }

        checked.insert(name);
    }

    assert!(checked.contains("mod.rs"));
    assert!(checked.contains("config.rs"));
    assert!(checked.contains("filter.rs"));
    assert!(checked.contains("processor.rs"));
    assert!(checked.contains("tests.rs"));
}
