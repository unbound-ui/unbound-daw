use assert_no_alloc::assert_no_alloc;
use core::f32::consts::TAU;
use std::fs;
use std::path::Path;

use crate::pipe_gcc_phat_leak_rt_dsp::{
    GCC_PHAT_FFT_SIZE, PipeCorrelatorDspError, PipeGccPhatDspConfig, PipeGccPhatLeakRtProcessor,
};

fn default_test_config() -> PipeGccPhatDspConfig {
    PipeGccPhatDspConfig {
        sample_rate_hz: 16_000.0,
        bandpass_low_hz: 200.0,
        bandpass_high_hz: 4_000.0,
        max_search_lag_samples: 80,
        phat_whitening_epsilon: 1.0e-6,
        cross_spec_smoothing_alpha: 0.25,
        coherence_alert_threshold: 0.55,
        psr_alert_threshold_db: 8.0,
    }
}

fn next_lcg(state: &mut u64) -> f32 {
    *state = state
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    let bits = ((*state >> 32) as u32) as f32;
    (bits / (u32::MAX as f32)) * 2.0 - 1.0
}

fn build_fractional_delayed_pair(
    total_len: usize,
    delay_samples: f32,
    seed: u64,
) -> (Vec<f32>, Vec<f32>) {
    let mut rng = seed;
    let margin = 64_usize;
    let raw_len = total_len + margin * 2;
    let mut raw = vec![0.0_f32; raw_len];
    for sample in &mut raw {
        *sample = next_lcg(&mut rng) * 0.5;
    }

    let mut upstream = vec![0.0_f32; total_len];
    let mut downstream = vec![0.0_f32; total_len];
    let half_taps = 16_isize;

    for i in 0..total_len {
        let base = margin + i;
        upstream[i] = raw[base];
        let src = (base as f32) - delay_samples;
        let center = src.floor() as isize;
        let mut acc = 0.0_f32;
        let mut norm = 0.0_f32;
        for tap in -half_taps..=half_taps {
            let idx = center + tap;
            if idx >= 0 && (idx as usize) < raw_len {
                let d = src - (idx as f32);
                let sinc = if d.abs() < 1.0e-6 {
                    1.0_f32
                } else {
                    let pi_d = core::f32::consts::PI * d;
                    pi_d.sin() / pi_d
                };
                let w = 0.5_f32
                    * (1.0_f32 + (core::f32::consts::PI * d / ((half_taps + 1) as f32)).cos());
                let coeff = sinc * w;
                acc += raw[idx as usize] * coeff;
                norm += coeff;
            }
        }
        downstream[i] = if norm.abs() > 1.0e-6 { acc / norm } else { 0.0 };
    }

    (upstream, downstream)
}

#[test]
fn zero_alloc_rt_gcc_phat_block() -> Result<(), PipeCorrelatorDspError> {
    let mut proc = PipeGccPhatLeakRtProcessor::new(default_test_config())?;
    let (up, down) = build_fractional_delayed_pair(GCC_PHAT_FFT_SIZE, 12.5, 0x1234_5678);
    let mut last = proc.process_dual_block(&up, &down)?;
    assert_no_alloc(|| {
        for _ in 0..1000 {
            if let Ok(tel) = proc.process_dual_block(&up, &down) {
                last = tel;
            }
        }
    });
    assert!(last.processed_samples >= 1001 * (GCC_PHAT_FFT_SIZE as u64));
    Ok(())
}

#[test]
fn known_delay_gcc_phat_subsample_accuracy() -> Result<(), PipeCorrelatorDspError> {
    let mut proc = PipeGccPhatLeakRtProcessor::new(default_test_config())?;
    let target_delay = 12.5_f32;
    let total_len = 4096_usize;
    let (up, down) = build_fractional_delayed_pair(total_len, target_delay, 0xdead_beef_cafe);

    let mut telemetry =
        proc.process_dual_block(&up[..GCC_PHAT_FFT_SIZE], &down[..GCC_PHAT_FFT_SIZE])?;
    for start in (GCC_PHAT_FFT_SIZE..total_len).step_by(GCC_PHAT_FFT_SIZE) {
        let end = start + GCC_PHAT_FFT_SIZE;
        telemetry = proc.process_dual_block(&up[start..end], &down[start..end])?;
    }

    let err = (telemetry.estimated_lag_samples - target_delay).abs();
    assert!(err <= 0.25);
    assert!(telemetry.peak_to_sidelobe_db >= 8.0);
    assert!(telemetry.leak_alert_active);
    let expected_ms = target_delay * 1000.0 / 16_000.0;
    assert!((telemetry.estimated_tdoa_ms - expected_ms).abs() <= 0.02);
    Ok(())
}

#[test]
fn bandpass_rejects_out_of_band_pump_hum() -> Result<(), PipeCorrelatorDspError> {
    let mut proc = PipeGccPhatLeakRtProcessor::new(default_test_config())?;
    let total_len = 4096_usize;
    let mut up = vec![0.0_f32; total_len];
    let mut down = vec![0.0_f32; total_len];
    let hum_freq_hz = 40.0_f32;
    let sample_rate = 16_000.0_f32;
    for i in 0..total_len {
        let val = 0.5_f32 * (TAU * hum_freq_hz * (i as f32) / sample_rate).sin();
        up[i] = val;
        down[i] = val;
    }

    let in_rms_dbfs = 20.0_f32 * (0.5_f32 / core::f32::consts::SQRT_2).log10();
    let mut telemetry =
        proc.process_dual_block(&up[..GCC_PHAT_FFT_SIZE], &down[..GCC_PHAT_FFT_SIZE])?;
    for start in (GCC_PHAT_FFT_SIZE..total_len).step_by(GCC_PHAT_FFT_SIZE) {
        let end = start + GCC_PHAT_FFT_SIZE;
        telemetry = proc.process_dual_block(&up[start..end], &down[start..end])?;
    }

    let rejection_db = in_rms_dbfs - telemetry.upstream_rms_dbfs;
    assert!(rejection_db >= 24.0);
    Ok(())
}

#[test]
fn uncorrelated_noise_suppresses_alert() -> Result<(), PipeCorrelatorDspError> {
    let mut proc = PipeGccPhatLeakRtProcessor::new(default_test_config())?;
    let mut rng_a = 0x1111_2222_3333_4444_u64;
    let mut rng_b = 0x9999_8888_7777_6666_u64;
    let mut up = [0.0_f32; GCC_PHAT_FFT_SIZE];
    let mut down = [0.0_f32; GCC_PHAT_FFT_SIZE];

    let mut telemetry = proc.process_dual_block(&[0.0], &[0.0])?;
    for _ in 0..32 {
        for i in 0..GCC_PHAT_FFT_SIZE {
            up[i] = next_lcg(&mut rng_a) * 0.4;
            down[i] = next_lcg(&mut rng_b) * 0.4;
        }
        telemetry = proc.process_dual_block(&up, &down)?;
    }

    assert!(!telemetry.leak_alert_active);
    assert!(telemetry.mean_band_coherence < 0.55);
    Ok(())
}

#[test]
fn nan_inf_subnormal_sanitize() -> Result<(), PipeCorrelatorDspError> {
    let mut proc = PipeGccPhatLeakRtProcessor::new(default_test_config())?;
    let up = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1.0e-30, 0.1];
    let down = [0.1, f32::NAN, 1.0e-25, f32::INFINITY, -0.1];
    let telemetry = proc.process_dual_block(&up, &down)?;
    assert_eq!(telemetry.sanitized_sample_count, 7);
    assert!(telemetry.upstream_rms_dbfs.is_finite());
    assert!(telemetry.downstream_rms_dbfs.is_finite());
    Ok(())
}

#[test]
fn rt_vs_offline_consistency() -> Result<(), PipeCorrelatorDspError> {
    let cfg = default_test_config();
    let total_len = 2048_usize;
    let (up, down) = build_fractional_delayed_pair(total_len, 18.25, 0x55aa_aa55_0102);

    let mut offline_proc = PipeGccPhatLeakRtProcessor::new(cfg)?;
    let offline = offline_proc.process_dual_block(&up, &down)?;

    let mut rt_proc = PipeGccPhatLeakRtProcessor::new(cfg)?;
    let mut rt = rt_proc.process_dual_block(&up[..64], &down[..64])?;
    for start in (64..total_len).step_by(64) {
        rt = rt_proc.process_dual_block(&up[start..start + 64], &down[start..start + 64])?;
    }

    assert!((rt.estimated_lag_samples - offline.estimated_lag_samples).abs() <= 1.0e-6);
    assert!((rt.estimated_tdoa_ms - offline.estimated_tdoa_ms).abs() <= 1.0e-6);
    assert!((rt.peak_correlation_norm - offline.peak_correlation_norm).abs() <= 1.0e-6);
    assert!((rt.peak_to_sidelobe_db - offline.peak_to_sidelobe_db).abs() <= 1.0e-6);
    assert!((rt.mean_band_coherence - offline.mean_band_coherence).abs() <= 1.0e-6);
    assert_eq!(rt.leak_alert_active, offline.leak_alert_active);
    assert_eq!(rt.processed_samples, offline.processed_samples);
    Ok(())
}

#[test]
fn invalid_config_and_buffer_errors() -> Result<(), PipeCorrelatorDspError> {
    let mut bad_sr = default_test_config();
    bad_sr.sample_rate_hz = 1000.0;
    assert_eq!(
        PipeGccPhatLeakRtProcessor::new(bad_sr).err(),
        Some(PipeCorrelatorDspError::InvalidSampleRate)
    );

    let mut bad_bp = default_test_config();
    bad_bp.bandpass_low_hz = 5000.0;
    assert_eq!(
        PipeGccPhatLeakRtProcessor::new(bad_bp).err(),
        Some(PipeCorrelatorDspError::InvalidBandpassRange)
    );

    let mut bad_lag = default_test_config();
    bad_lag.max_search_lag_samples = 200;
    assert_eq!(
        PipeGccPhatLeakRtProcessor::new(bad_lag).err(),
        Some(PipeCorrelatorDspError::InvalidCorrelatorConfig)
    );

    let mut proc = PipeGccPhatLeakRtProcessor::new(default_test_config())?;
    assert_eq!(
        proc.process_dual_block(&[0.0; 4], &[0.0; 3]).err(),
        Some(PipeCorrelatorDspError::InvalidDualChannelBuffer)
    );
    assert_eq!(
        proc.process_dual_block(&[], &[]).err(),
        Some(PipeCorrelatorDspError::InvalidDualChannelBuffer)
    );
    Ok(())
}

fn word_from_chars(chars: &[char]) -> String {
    chars.iter().collect()
}

fn has_standalone_token(source: &str, token: &str) -> bool {
    let mut offset = 0_usize;
    while let Some(pos) = source[offset..].find(token) {
        let start = offset + pos;
        let end = start + token.len();
        let prev_is_ident = source[..start]
            .chars()
            .next_back()
            .is_some_and(|ch| ch.is_ascii_alphanumeric() || ch == '_');
        let next_is_ident = source[end..]
            .chars()
            .next()
            .is_some_and(|ch| ch.is_ascii_alphanumeric() || ch == '_');
        if !prev_is_ident && !next_is_ident {
            return true;
        }
        offset = end;
    }
    false
}

#[test]
fn source_hygiene_guard() -> Result<(), std::io::Error> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/pipe_gcc_phat_leak_rt_dsp");
    let slash = '/';
    let star = '*';
    let banned_substrings = [
        word_from_chars(&[slash, slash]),
        word_from_chars(&[slash, star]),
        word_from_chars(&[star, slash]),
        word_from_chars(&['H', 'a', 's', 'h', 'M', 'a', 'p']),
        word_from_chars(&['H', 'a', 's', 'h', 'S', 'e', 't']),
        word_from_chars(&['t', 'r', 'a', 'n', 's', 'm', 'u', 't', 'e']),
        word_from_chars(&['.', 'u', 'n', 'w', 'r', 'a', 'p', '(']),
        word_from_chars(&['.', 'e', 'x', 'p', 'e', 'c', 't', '(']),
        word_from_chars(&['p', 'a', 'n', 'i', 'c', '!']),
        word_from_chars(&['t', 'o', 'd', 'o', '!']),
        word_from_chars(&[
            'u', 'n', 'i', 'm', 'p', 'l', 'e', 'm', 'e', 'n', 't', 'e', 'd', '!',
        ]),
    ];
    let banned_tokens = [
        word_from_chars(&['u', 'n', 's', 'a', 'f', 'e']),
        word_from_chars(&['e', 'x', 't', 'e', 'r', 'n']),
        word_from_chars(&['g', 'e', 'n']),
    ];

    let mut checked_files = 0_usize;
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        let content = fs::read_to_string(&path)?;
        checked_files += 1;
        for pattern in &banned_substrings {
            assert!(!content.contains(pattern.as_str()));
        }
        for token in &banned_tokens {
            assert!(!has_standalone_token(&content, token.as_str()));
        }
    }
    assert_eq!(checked_files, 6);
    Ok(())
}
