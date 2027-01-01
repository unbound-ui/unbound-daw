use super::{
    CombChorusMode, ResonantCombChorusConfig, ResonantCombChorusError, ResonantCombChorusProcessor,
    abs_f32, db_to_linear, sin_turns, sqrt_approx,
};

fn build_processor(
    config: ResonantCombChorusConfig,
) -> Result<ResonantCombChorusProcessor, ResonantCombChorusError> {
    ResonantCombChorusProcessor::new(config)
}

#[test]
fn default_config_is_valid_and_labels_are_chinese() {
    let cfg = ResonantCombChorusConfig::default();
    assert_eq!(cfg.validate(), Ok(()));
    let modes = [
        CombChorusMode::ClassicChorus,
        CombChorusMode::ResonantComb,
        CombChorusMode::ThroughZeroPhase,
        CombChorusMode::DiffuseEnsemble,
    ];
    for mode in modes {
        let label = mode.label_zh();
        assert!(!label.is_empty());
        assert!(label.chars().all(|c| !c.is_ascii_alphabetic()));
    }
}

#[test]
fn invalid_config_parameters_return_chinese_errors() {
    let cases = [
        (
            ResonantCombChorusConfig {
                sample_rate_hz: 1_000.0,
                ..ResonantCombChorusConfig::default()
            },
            ResonantCombChorusError::InvalidSampleRate,
        ),
        (
            ResonantCombChorusConfig {
                base_delay_ms: 0.1,
                ..ResonantCombChorusConfig::default()
            },
            ResonantCombChorusError::InvalidBaseDelayMs,
        ),
        (
            ResonantCombChorusConfig {
                depth_ms: 30.0,
                ..ResonantCombChorusConfig::default()
            },
            ResonantCombChorusError::InvalidDepthMs,
        ),
        (
            ResonantCombChorusConfig {
                rate_hz: 0.0,
                ..ResonantCombChorusConfig::default()
            },
            ResonantCombChorusError::InvalidRateHz,
        ),
        (
            ResonantCombChorusConfig {
                feedback: 0.99,
                ..ResonantCombChorusConfig::default()
            },
            ResonantCombChorusError::InvalidFeedback,
        ),
        (
            ResonantCombChorusConfig {
                damping: 1.2,
                ..ResonantCombChorusConfig::default()
            },
            ResonantCombChorusError::InvalidDamping,
        ),
        (
            ResonantCombChorusConfig {
                diffusion: -0.1,
                ..ResonantCombChorusConfig::default()
            },
            ResonantCombChorusError::InvalidDiffusion,
        ),
        (
            ResonantCombChorusConfig {
                stereo_phase_deg: 240.0,
                ..ResonantCombChorusConfig::default()
            },
            ResonantCombChorusError::InvalidStereoPhaseDeg,
        ),
        (
            ResonantCombChorusConfig {
                mix: 1.5,
                ..ResonantCombChorusConfig::default()
            },
            ResonantCombChorusError::InvalidMix,
        ),
        (
            ResonantCombChorusConfig {
                output_trim_db: 20.0,
                ..ResonantCombChorusConfig::default()
            },
            ResonantCombChorusError::InvalidOutputTrimDb,
        ),
    ];

    for (cfg, expected) in cases {
        let err = cfg.validate().err();
        assert_eq!(err, Some(expected));
        assert!(!expected.message_zh().is_empty());
        assert!(
            expected
                .message_zh()
                .chars()
                .any(|c| c >= '\u{4e00}' && c <= '\u{9fff}')
        );
    }
}

#[test]
fn buffer_validation_rejects_empty_and_mismatched_lengths() {
    let Ok(mut proc) = build_processor(ResonantCombChorusConfig::default()) else {
        assert!(false);
        return;
    };
    let mut empty_l = [];
    let mut empty_r = [];
    assert_eq!(
        proc.process_stereo_block(&mut empty_l, &mut empty_r).err(),
        Some(ResonantCombChorusError::EmptyBuffer)
    );

    let mut l = [0.1_f32; 8];
    let mut r = [0.1_f32; 4];
    assert_eq!(
        proc.process_stereo_block(&mut l, &mut r).err(),
        Some(ResonantCombChorusError::BufferLengthMismatch)
    );

    let mono = [0.2_f32; 8];
    assert_eq!(
        proc.process_mono_to_stereo(&mono, &mut l, &mut r).err(),
        Some(ResonantCombChorusError::BufferLengthMismatch)
    );
}

#[test]
fn non_finite_input_rejected_without_poisoning_state() {
    let Ok(mut proc) = build_processor(ResonantCombChorusConfig::default()) else {
        assert!(false);
        return;
    };
    assert_eq!(
        proc.process_sample(f32::NAN, 0.0).err(),
        Some(ResonantCombChorusError::NonFiniteInput)
    );
    assert_eq!(
        proc.process_sample(0.0, f32::INFINITY).err(),
        Some(ResonantCombChorusError::NonFiniteInput)
    );

    let Ok((out_l, out_r)) = proc.process_sample(0.25, -0.25) else {
        assert!(false);
        return;
    };
    assert!(out_l.is_finite());
    assert!(out_r.is_finite());
}

#[test]
fn zero_mix_bypasses_dry_signal_with_trim() {
    let cfg = ResonantCombChorusConfig {
        mix: 0.0,
        output_trim_db: 6.020_599_9,
        ..ResonantCombChorusConfig::default()
    };
    let Ok(mut proc) = build_processor(cfg) else {
        assert!(false);
        return;
    };
    let Ok((out_l, out_r)) = proc.process_sample(0.2, -0.15) else {
        assert!(false);
        return;
    };
    assert!(abs_f32(out_l - 0.4) < 0.005);
    assert!(abs_f32(out_r + 0.3) < 0.005);
}

#[test]
fn stereo_phase_offset_creates_decorrelated_wet_output() {
    let cfg = ResonantCombChorusConfig {
        mix: 1.0,
        stereo_phase_deg: 90.0,
        base_delay_ms: 4.0,
        depth_ms: 2.5,
        rate_hz: 2.0,
        diffusion: 0.5,
        ..ResonantCombChorusConfig::default()
    };
    let Ok(mut proc) = build_processor(cfg) else {
        assert!(false);
        return;
    };
    let mut left = [0.0_f32; 1024];
    let mut right = [0.0_f32; 1024];
    for (idx, sample) in left.iter_mut().enumerate() {
        let s = 0.5 * sin_turns((idx as f32) * 220.0 / 48_000.0);
        *sample = s;
        right[idx] = s;
    }
    let Ok(tel) = proc.process_stereo_block(&mut left, &mut right) else {
        assert!(false);
        return;
    };
    let mut diff_energy = 0.0_f32;
    for (l, r) in left.iter().zip(right.iter()) {
        let d = *l - *r;
        diff_energy += d * d;
    }
    assert!(diff_energy > 0.5);
    assert!(tel.processed_frames == 1024);
}

#[test]
fn all_modes_produce_finite_bounded_output() {
    let modes = [
        CombChorusMode::ClassicChorus,
        CombChorusMode::ResonantComb,
        CombChorusMode::ThroughZeroPhase,
        CombChorusMode::DiffuseEnsemble,
    ];
    for mode in modes {
        let cfg = ResonantCombChorusConfig {
            mode,
            base_delay_ms: 6.0,
            depth_ms: 3.0,
            feedback: 0.72,
            diffusion: 0.6,
            mix: 0.65,
            ..ResonantCombChorusConfig::default()
        };
        let Ok(mut proc) = build_processor(cfg) else {
            assert!(false);
            return;
        };
        let mut left = [0.0_f32; 1024];
        let mut right = [0.0_f32; 1024];
        for idx in 0..1024 {
            let s = 0.6 * sin_turns((idx as f32) * 330.0 / 48_000.0);
            left[idx] = s;
            right[idx] = -s * 0.8;
        }
        let Ok(tel) = proc.process_stereo_block(&mut left, &mut right) else {
            assert!(false);
            return;
        };
        assert!(tel.peak_left.is_finite() && tel.peak_left <= 1.06);
        assert!(tel.peak_right.is_finite() && tel.peak_right <= 1.06);
        assert!(tel.rms_left.is_finite() && tel.rms_right.is_finite());
    }
}

#[test]
fn high_feedback_resonant_comb_stays_stable() {
    let cfg = ResonantCombChorusConfig {
        mode: CombChorusMode::ResonantComb,
        base_delay_ms: 3.0,
        depth_ms: 1.0,
        feedback: 0.95,
        damping: 0.2,
        diffusion: 0.7,
        mix: 1.0,
        ..ResonantCombChorusConfig::default()
    };
    let Ok(mut proc) = build_processor(cfg) else {
        assert!(false);
        return;
    };
    let mut left = [0.0_f32; 2048];
    let mut right = [0.0_f32; 2048];
    left[0] = 1.0;
    right[0] = 1.0;
    let Ok(tel) = proc.process_stereo_block(&mut left, &mut right) else {
        assert!(false);
        return;
    };
    assert!(tel.peak_left.is_finite() && tel.peak_left <= 1.06);
    assert!(tel.peak_right.is_finite() && tel.peak_right <= 1.06);
    assert!(tel.feedback_energy.is_finite());
}

#[test]
fn diffusion_increases_phase_spread_on_impulse() {
    let cfg_no_diff = ResonantCombChorusConfig {
        diffusion: 0.0,
        feedback: 0.0,
        base_delay_ms: 2.0,
        depth_ms: 0.0,
        mix: 1.0,
        ..ResonantCombChorusConfig::default()
    };
    let cfg_with_diff = ResonantCombChorusConfig {
        diffusion: 0.8,
        feedback: 0.0,
        base_delay_ms: 2.0,
        depth_ms: 0.0,
        mix: 1.0,
        ..ResonantCombChorusConfig::default()
    };
    let (Ok(mut p0), Ok(mut p1)) = (build_processor(cfg_no_diff), build_processor(cfg_with_diff))
    else {
        assert!(false);
        return;
    };
    let mut l0 = [0.0_f32; 1024];
    let mut r0 = [0.0_f32; 1024];
    let mut l1 = [0.0_f32; 1024];
    let mut r1 = [0.0_f32; 1024];
    l0[0] = 1.0;
    r0[0] = 1.0;
    l1[0] = 1.0;
    r1[0] = 1.0;
    assert!(p0.process_stereo_block(&mut l0, &mut r0).is_ok());
    assert!(p1.process_stereo_block(&mut l1, &mut r1).is_ok());

    let active_0 = l0.iter().filter(|s| abs_f32(**s) > 0.005).count();
    let active_1 = l1.iter().filter(|s| abs_f32(**s) > 0.005).count();
    assert!(active_1 > active_0);
}

#[test]
fn reset_clears_delay_and_lfo_deterministically() {
    let cfg = ResonantCombChorusConfig::default();
    let Ok(mut proc) = build_processor(cfg) else {
        assert!(false);
        return;
    };
    let mut l1 = [0.0_f32; 256];
    let mut r1 = [0.0_f32; 256];
    for idx in 0..256 {
        let s = 0.4 * sin_turns((idx as f32) * 440.0 / 48_000.0);
        l1[idx] = s;
        r1[idx] = s * 0.5;
    }
    let mut l2 = l1;
    let mut r2 = r1;
    assert!(proc.process_stereo_block(&mut l1, &mut r1).is_ok());
    proc.reset();
    assert_eq!(proc.telemetry().processed_frames, 0);
    assert_eq!(proc.telemetry().lfo_phase_norm, 0.0);
    assert!(proc.process_stereo_block(&mut l2, &mut r2).is_ok());
    assert_eq!(l1, l2);
    assert_eq!(r1, r2);
}

#[test]
fn mono_to_stereo_matches_dual_mono_stereo_block() {
    let cfg = ResonantCombChorusConfig::default();
    let (Ok(mut p_mono), Ok(mut p_stereo)) = (build_processor(cfg), build_processor(cfg)) else {
        assert!(false);
        return;
    };
    let mut mono = [0.0_f32; 512];
    for (idx, sample) in mono.iter_mut().enumerate() {
        *sample = 0.35 * sin_turns((idx as f32) * 260.0 / 48_000.0);
    }
    let mut lm = [0.0_f32; 512];
    let mut rm = [0.0_f32; 512];
    let mut ls = mono;
    let mut rs = mono;
    assert!(
        p_mono
            .process_mono_to_stereo(&mono, &mut lm, &mut rm)
            .is_ok()
    );
    assert!(p_stereo.process_stereo_block(&mut ls, &mut rs).is_ok());
    assert_eq!(lm, ls);
    assert_eq!(rm, rs);
}

#[test]
fn db_to_linear_and_math_helpers_accuracy() {
    assert!(abs_f32(db_to_linear(0.0) - 1.0) < 1.0e-5);
    assert!(abs_f32(db_to_linear(6.020_599_9) - 2.0) < 1.0e-4);
    assert!(abs_f32(db_to_linear(-6.020_599_9) - 0.5) < 1.0e-4);
    assert!(abs_f32(sqrt_approx(9.0) - 3.0) < 1.0e-5);
    assert!(abs_f32(sqrt_approx(0.0)) < 1.0e-6);
    assert!(abs_f32(sin_turns(0.0)) < 1.0e-5);
    assert!(abs_f32(sin_turns(0.25) - 1.0) < 1.0e-4);
    assert!(abs_f32(sin_turns(0.75) + 1.0) < 1.0e-4);
}
