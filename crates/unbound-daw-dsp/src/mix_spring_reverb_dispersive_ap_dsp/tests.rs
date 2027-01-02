use super::{SpringReverbConfig, SpringReverbDispersiveAp, SpringReverbError};

fn make_default() -> SpringReverbDispersiveAp {
    match SpringReverbDispersiveAp::new(SpringReverbConfig::default()) {
        Ok(proc) => proc,
        Err(err) => {
            assert!(false, "默认配置不应失败: {}", err);
            loop {}
        }
    }
}

fn contains_cjk_char(s: &str) -> bool {
    let mut has_cjk = false;
    for ch in s.chars() {
        let code = ch as u32;
        if (0x4E00..=0x9FFF).contains(&code) {
            has_cjk = true;
            break;
        }
    }
    has_cjk
}

#[test]
fn default_config_is_valid_and_resets_cleanly() {
    let mut proc = make_default();
    let cfg = proc.config();
    assert_eq!(cfg.ap_stages, 16);
    assert!(cfg.validate().is_ok());

    let first = proc.process_sample(0.8);
    assert!(first.is_finite());
    proc.reset();
    let silent = proc.process_sample(0.0);
    assert_eq!(silent, 0.0);
}

#[test]
fn rejects_invalid_config_parameters_with_chinese_messages() {
    let base = SpringReverbConfig::default();
    let cases = [
        (
            SpringReverbConfig {
                sample_rate_hz: 1_000.0,
                ..base
            },
            SpringReverbError::InvalidSampleRate,
        ),
        (
            SpringReverbConfig {
                ap_stages: 0,
                ..base
            },
            SpringReverbError::InvalidStageCount,
        ),
        (
            SpringReverbConfig {
                ap_stages: 64,
                ..base
            },
            SpringReverbError::InvalidStageCount,
        ),
        (
            SpringReverbConfig {
                ap_coeff: 0.99,
                ..base
            },
            SpringReverbError::InvalidAllpassCoeff,
        ),
        (
            SpringReverbConfig {
                delay_ms: 0.2,
                ..base
            },
            SpringReverbError::InvalidDelayMs,
        ),
        (
            SpringReverbConfig {
                sample_rate_hz: 192_000.0,
                delay_ms: 80.0,
                ..base
            },
            SpringReverbError::DelayExceedsBuffer,
        ),
        (
            SpringReverbConfig {
                feedback: 1.0,
                ..base
            },
            SpringReverbError::InvalidFeedback,
        ),
        (
            SpringReverbConfig {
                damping: -0.1,
                ..base
            },
            SpringReverbError::InvalidDamping,
        ),
        (
            SpringReverbConfig {
                dc_block_coeff: 0.5,
                ..base
            },
            SpringReverbError::InvalidDcBlock,
        ),
        (
            SpringReverbConfig {
                flutter_rate_hz: 20.0,
                ..base
            },
            SpringReverbError::InvalidFlutterRate,
        ),
        (
            SpringReverbConfig {
                flutter_depth_ms: 9.0,
                ..base
            },
            SpringReverbError::InvalidFlutterDepth,
        ),
        (
            SpringReverbConfig { mix: 1.5, ..base },
            SpringReverbError::InvalidMix,
        ),
        (
            SpringReverbConfig { drive: 8.0, ..base },
            SpringReverbError::InvalidDrive,
        ),
    ];

    let mut i = 0usize;
    while i < cases.len() {
        let (cfg, expected) = cases[i];
        let res = SpringReverbDispersiveAp::new(cfg);
        assert_eq!(res.err(), Some(expected));
        assert!(contains_cjk_char(expected.message_zh()));
        i += 1;
    }
}

#[test]
fn dry_only_mix_passes_signal_unchanged() {
    let cfg = SpringReverbConfig {
        mix: 0.0,
        ..SpringReverbConfig::default()
    };
    let mut proc = match SpringReverbDispersiveAp::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let input = [0.0, 0.25, -0.5, 0.75, -0.125, 0.0];
    let mut output = [0.0; 6];
    let metrics = proc.process_block(&input, &mut output);
    assert!(metrics.is_ok());
    assert_eq!(output, input);
}

#[test]
fn impulse_response_shows_dispersion_and_decay() {
    let cfg = SpringReverbConfig {
        sample_rate_hz: 48_000.0,
        ap_stages: 20,
        ap_coeff: 0.65,
        delay_ms: 20.0,
        feedback: 0.65,
        damping: 0.3,
        flutter_rate_hz: 0.0,
        flutter_depth_ms: 0.0,
        mix: 1.0,
        drive: 0.0,
        ..SpringReverbConfig::default()
    };
    let mut proc = match SpringReverbDispersiveAp::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut input = [0.0f32; 4096];
    input[0] = 1.0;
    let mut output = [0.0f32; 4096];
    let metrics = match proc.process_block(&input, &mut output) {
        Ok(m) => m,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(metrics.frames_processed, 4096);
    assert_eq!(metrics.sanitized_count, 0);
    assert!(metrics.peak_output > 0.01);

    let mut early_energy = 0.0f64;
    let mut mid_energy = 0.0f64;
    let mut late_energy = 0.0f64;
    let mut i = 0usize;
    while i < output.len() {
        let e = (output[i] as f64) * (output[i] as f64);
        if i < 900 {
            early_energy += e;
        } else if i < 2000 {
            mid_energy += e;
        } else {
            late_energy += e;
        }
        i += 1;
    }
    assert!(early_energy < 1.0e-12);
    assert!(mid_energy > late_energy);
    assert!(late_energy > 1.0e-5);
}

#[test]
fn higher_damping_attenuates_high_frequency_energy_faster() {
    let base = SpringReverbConfig {
        sample_rate_hz: 48_000.0,
        ap_stages: 8,
        ap_coeff: 0.55,
        delay_ms: 10.0,
        feedback: 0.78,
        flutter_rate_hz: 0.0,
        flutter_depth_ms: 0.0,
        mix: 1.0,
        drive: 0.0,
        ..SpringReverbConfig::default()
    };
    let mut low_damp = match SpringReverbDispersiveAp::new(SpringReverbConfig {
        damping: 0.05,
        ..base
    }) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut high_damp = match SpringReverbDispersiveAp::new(SpringReverbConfig {
        damping: 0.85,
        ..base
    }) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut input = [0.0f32; 2400];
    let mut i = 0usize;
    while i < 128 {
        input[i] = if i % 2 == 0 { 0.5 } else { -0.5 };
        i += 1;
    }
    let mut out_low = [0.0f32; 2400];
    let mut out_high = [0.0f32; 2400];
    assert!(low_damp.process_block(&input, &mut out_low).is_ok());
    assert!(high_damp.process_block(&input, &mut out_high).is_ok());

    let mut tail_low = 0.0f64;
    let mut tail_high = 0.0f64;
    let mut j = 1000usize;
    while j < 2400 {
        tail_low += (out_low[j] as f64) * (out_low[j] as f64);
        tail_high += (out_high[j] as f64) * (out_high[j] as f64);
        j += 1;
    }
    assert!(tail_low > tail_high * 2.0);
}

#[test]
fn flutter_modulation_changes_output_compared_to_static_delay() {
    let base = SpringReverbConfig {
        sample_rate_hz: 48_000.0,
        ap_stages: 8,
        ap_coeff: 0.5,
        delay_ms: 15.0,
        feedback: 0.6,
        damping: 0.25,
        mix: 1.0,
        drive: 0.0,
        ..SpringReverbConfig::default()
    };
    let mut static_proc = match SpringReverbDispersiveAp::new(SpringReverbConfig {
        flutter_rate_hz: 0.0,
        flutter_depth_ms: 0.0,
        ..base
    }) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut mod_proc = match SpringReverbDispersiveAp::new(SpringReverbConfig {
        flutter_rate_hz: 6.0,
        flutter_depth_ms: 2.0,
        ..base
    }) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut max_diff = 0.0f32;
    let mut i = 0usize;
    while i < 4096 {
        let s = if i < 2048 {
            ((i as f32) * 0.13).sin() * 0.3
        } else {
            0.0
        };
        let a = static_proc.process_sample(s);
        let b = mod_proc.process_sample(s);
        let d = (a - b).abs();
        if d > max_diff {
            max_diff = d;
        }
        i += 1;
    }
    assert!(max_diff > 0.02);
}

#[test]
fn sanitizes_nan_and_inf_inputs_and_remains_finite() {
    let mut proc = make_default();
    let input = [0.2, f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -0.3, 0.0];
    let mut output = [0.0f32; 6];
    let metrics = match proc.process_block(&input, &mut output) {
        Ok(m) => m,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(metrics.sanitized_count, 3);
    let mut i = 0usize;
    while i < output.len() {
        assert!(output[i].is_finite());
        i += 1;
    }
}

#[test]
fn block_and_in_place_match_sample_by_sample() {
    let mut a = make_default();
    let mut b = make_default();
    let mut c = make_default();

    let mut input = [0.0f32; 256];
    let mut i = 0usize;
    while i < input.len() {
        input[i] = ((i as f32) * 0.21).sin() * 0.4;
        i += 1;
    }

    let mut out_a = [0.0f32; 256];
    let mut j = 0usize;
    while j < input.len() {
        out_a[j] = a.process_sample(input[j]);
        j += 1;
    }

    let mut out_b = [0.0f32; 256];
    assert!(b.process_block(&input, &mut out_b).is_ok());

    let mut out_c = input;
    let metrics = c.process_in_place(&mut out_c);
    assert_eq!(metrics.frames_processed, 256);

    assert_eq!(out_a, out_b);
    assert_eq!(out_a, out_c);
}

#[test]
fn rejects_mismatched_buffer_lengths() {
    let mut proc = make_default();
    let input = [0.0f32; 8];
    let mut output = [0.0f32; 4];
    let res = proc.process_block(&input, &mut output);
    assert_eq!(res.err(), Some(SpringReverbError::BufferLengthMismatch));
}

#[test]
fn long_run_stability_under_high_feedback_and_drive() {
    let cfg = SpringReverbConfig {
        sample_rate_hz: 48_000.0,
        ap_stages: 32,
        ap_coeff: 0.85,
        delay_ms: 35.0,
        feedback: 0.95,
        damping: 0.2,
        mix: 0.9,
        drive: 3.5,
        ..SpringReverbConfig::default()
    };
    let mut proc = match SpringReverbDispersiveAp::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut max_abs = 0.0f32;
    let mut i = 0usize;
    while i < 16_384 {
        let s = if i % 2048 == 0 { 0.9 } else { 0.0 };
        let y = proc.process_sample(s);
        assert!(y.is_finite());
        let mag = y.abs();
        if mag > max_abs {
            max_abs = mag;
        }
        i += 1;
    }
    assert!(max_abs < 8.0);
}

#[test]
fn set_config_updates_valid_and_preserves_on_invalid() {
    let mut proc = make_default();
    let updated = SpringReverbConfig {
        ap_stages: 24,
        delay_ms: 25.0,
        ..SpringReverbConfig::default()
    };
    assert!(proc.set_config(updated).is_ok());
    assert_eq!(proc.config().ap_stages, 24);

    let invalid = SpringReverbConfig {
        feedback: 1.5,
        ..updated
    };
    assert_eq!(
        proc.set_config(invalid).err(),
        Some(SpringReverbError::InvalidFeedback)
    );
    assert_eq!(proc.config().ap_stages, 24);
}
