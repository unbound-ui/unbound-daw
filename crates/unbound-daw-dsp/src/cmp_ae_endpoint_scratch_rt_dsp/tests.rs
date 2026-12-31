use std::path::Path;

use assert_no_alloc::assert_no_alloc;

use super::{
    CMP_AE_BAND_COUNT, CMP_AE_WINDOW_LEN, CmpAeEndpointScratchProcessor, CmpRtDspConfig,
    CmpRtDspMetrics,
};

fn default_config() -> CmpRtDspConfig {
    CmpRtDspConfig {
        sample_rate_hz: 48_000.0,
        endpoint_cusum_threshold: 0.35,
        scratch_kurtosis_threshold: 8.0,
        scratch_crest_threshold: 4.5,
        hf_band_gain: 1.0,
    }
}

fn assert_metrics_finite(metrics: &CmpRtDspMetrics) {
    assert!(metrics.rms_energy.is_finite());
    assert!(metrics.peak_abs.is_finite());
    assert!(metrics.crest_factor.is_finite());
    assert!(metrics.kurtosis.is_finite());
    assert!(metrics.hf_lf_ratio.is_finite());
    assert!(metrics.cusum_stat.is_finite());
    for energy in metrics.band_energy {
        assert!(energy.is_finite());
        assert!(energy >= 0.0);
    }
    assert_eq!(metrics.band_energy.len(), CMP_AE_BAND_COUNT);
}

#[test]
fn assert_no_alloc_thousand_blocks() {
    let mut processor = CmpAeEndpointScratchProcessor::new(default_config());
    let mut input = [0.0_f32; CMP_AE_WINDOW_LEN];
    for (idx, sample) in input.iter_mut().enumerate() {
        *sample = ((idx as f32) * 0.13).sin() * 0.08;
    }

    let mut last = CmpRtDspMetrics::default();
    assert_no_alloc(|| {
        for _ in 0..1_000 {
            last = processor.process_block(&input);
        }
    });

    assert_metrics_finite(&last);
    assert!(last.rms_energy > 0.0);
    assert_eq!(last.sanitized_sample_count, 0);
}

#[test]
fn endpoint_triggered_on_step_friction_signal() {
    let config = default_config();
    let mut processor = CmpAeEndpointScratchProcessor::new(config);
    let mut low_noise = [0.0_f32; CMP_AE_WINDOW_LEN];
    for (idx, sample) in low_noise.iter_mut().enumerate() {
        *sample = if idx % 2 == 0 { 0.05 } else { -0.05 };
    }

    for _ in 0..8 {
        let metrics = processor.process_block(&low_noise);
        assert_metrics_finite(&metrics);
        assert!(!metrics.endpoint_triggered);
    }

    let mut step_friction = [0.0_f32; CMP_AE_WINDOW_LEN];
    for (idx, sample) in step_friction.iter_mut().enumerate() {
        *sample = if idx % 2 == 0 { 0.28 } else { -0.28 };
    }

    let mut triggered = false;
    let mut peak_cusum = 0.0_f32;
    for _ in 0..6 {
        let metrics = processor.process_block(&step_friction);
        assert_metrics_finite(&metrics);
        if metrics.cusum_stat > peak_cusum {
            peak_cusum = metrics.cusum_stat;
        }
        if metrics.endpoint_triggered {
            triggered = true;
            break;
        }
    }

    assert!(triggered);
    assert!(peak_cusum >= config.endpoint_cusum_threshold);
}

#[test]
fn scratch_triggered_on_high_kurtosis_impulse() {
    let config = default_config();
    let mut processor = CmpAeEndpointScratchProcessor::new(config);
    let mut block = [0.0_f32; CMP_AE_WINDOW_LEN];
    for (idx, sample) in block.iter_mut().enumerate() {
        *sample = if idx % 2 == 0 { 0.005 } else { -0.005 };
    }
    block[CMP_AE_WINDOW_LEN / 2] = 1.0;

    let metrics = processor.process_block(&block);
    assert_metrics_finite(&metrics);
    assert!(metrics.scratch_triggered);
    assert!(metrics.kurtosis >= config.scratch_kurtosis_threshold);
    assert!(metrics.crest_factor >= config.scratch_crest_threshold);
}

#[test]
fn sanitizes_nan_inf_and_subnormals() {
    let mut processor = CmpAeEndpointScratchProcessor::new(default_config());
    let mut block = [0.04_f32; CMP_AE_WINDOW_LEN];
    block[0] = f32::NAN;
    block[1] = f32::INFINITY;
    block[2] = f32::NEG_INFINITY;
    block[3] = f32::MIN_POSITIVE * 0.5;

    let metrics = processor.process_block(&block);
    assert_metrics_finite(&metrics);
    assert_eq!(metrics.sanitized_sample_count, 4);
    assert!(!metrics.scratch_triggered);
}

#[test]
fn reset_and_empty_block_behave_safely() {
    let mut processor = CmpAeEndpointScratchProcessor::new(default_config());
    let empty_metrics = processor.process_block(&[]);
    assert_metrics_finite(&empty_metrics);
    assert_eq!(empty_metrics.rms_energy, 0.0);
    assert!(!empty_metrics.endpoint_triggered);
    assert!(!empty_metrics.scratch_triggered);

    let baseline = [0.05_f32; CMP_AE_WINDOW_LEN];
    let step = [0.45_f32; CMP_AE_WINDOW_LEN];
    let _ = processor.process_block(&baseline);
    let after_step = processor.process_block(&step);
    assert!(after_step.cusum_stat > 0.0);

    processor.reset();
    let after_reset = processor.process_block(&baseline);
    assert_metrics_finite(&after_reset);
    assert_eq!(after_reset.cusum_stat, 0.0);
    assert!(!after_reset.endpoint_triggered);
}

fn contains_ident_token(content: &str, token: &str) -> bool {
    let bytes = content.as_bytes();
    let pat = token.as_bytes();
    if pat.is_empty() || bytes.len() < pat.len() {
        return false;
    }
    let is_ident = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let mut idx = 0;
    while idx + pat.len() <= bytes.len() {
        if &bytes[idx..idx + pat.len()] == pat {
            let left_ok = idx == 0 || !is_ident(bytes[idx - 1]);
            let right_ok = idx + pat.len() == bytes.len() || !is_ident(bytes[idx + pat.len()]);
            if left_ok && right_ok {
                return true;
            }
        }
        idx += 1;
    }
    false
}

#[test]
fn source_hygiene_guard() {
    let module_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("cmp_ae_endpoint_scratch_rt_dsp");
    let entries = std::fs::read_dir(&module_dir);
    assert!(entries.is_ok());
    let Ok(read_dir) = entries else {
        return;
    };

    let slash_slash = ["/", "/"].concat();
    let slash_star = ["/", "*"].concat();
    let star_slash = ["*", "/"].concat();

    let forbidden_tokens = [
        ["un", "safe"].concat(),
        ["ex", "tern"].concat(),
        ["trans", "mute"].concat(),
        ["un", "wrap"].concat(),
        ["ex", "pect"].concat(),
        ["pan", "ic!"].concat(),
        ["to", "do!"].concat(),
        ["un", "implemented!"].concat(),
        ["un", "reachable!"].concat(),
        ["Hash", "Map"].concat(),
        ["Hash", "Set"].concat(),
        ["g", "en"].concat(),
    ];

    let forbidden_alloc_tokens = [
        ["V", "ec"].concat(),
        ["Str", "ing"].concat(),
        ["B", "ox"].concat(),
        ["BTree", "Map"].concat(),
        ["BTree", "Set"].concat(),
        ["for", "mat!"].concat(),
    ];

    let mut checked = 0_usize;
    for entry_result in read_dir {
        assert!(entry_result.is_ok());
        let Ok(entry) = entry_result else {
            return;
        };
        let path = entry.path();
        let is_rs = path.extension().and_then(|ext| ext.to_str()) == Some("rs");
        if !is_rs {
            continue;
        }
        checked += 1;
        let read_result = std::fs::read_to_string(&path);
        assert!(read_result.is_ok());
        let Ok(content) = read_result else {
            return;
        };

        assert!(!content.contains(&slash_slash));
        assert!(!content.contains(&slash_star));
        assert!(!content.contains(&star_slash));

        for token in &forbidden_tokens {
            assert!(
                !contains_ident_token(&content, token),
                "forbidden token found in {:?}: {}",
                path,
                token
            );
        }

        let is_test_file = path.file_name().and_then(|name| name.to_str()) == Some("tests.rs");
        if !is_test_file {
            for token in &forbidden_alloc_tokens {
                assert!(
                    !contains_ident_token(&content, token),
                    "forbidden alloc token found in {:?}: {}",
                    path,
                    token
                );
            }
        }
    }

    assert!(checked >= 3);
}
