use super::{
    AllpassPhaser, FeedbackMode, PhaserConfig, PhaserError, PhaserStages, SweepWaveform,
    clamp_feedback_value, compute_allpass_coeff,
};

#[test]
fn stages_and_notch_counts_match_spec() {
    assert_eq!(PhaserStages::Four.count(), 4);
    assert_eq!(PhaserStages::Four.notch_count(), 2);
    assert_eq!(PhaserStages::Six.count(), 6);
    assert_eq!(PhaserStages::Six.notch_count(), 3);
    assert_eq!(PhaserStages::Eight.count(), 8);
    assert_eq!(PhaserStages::Eight.notch_count(), 4);
    assert_eq!(PhaserStages::Twelve.count(), 12);
    assert_eq!(PhaserStages::Twelve.notch_count(), 6);

    assert_eq!(PhaserStages::try_from_count(4), Ok(PhaserStages::Four));
    assert_eq!(PhaserStages::try_from_count(6), Ok(PhaserStages::Six));
    assert_eq!(PhaserStages::try_from_count(8), Ok(PhaserStages::Eight));
    assert_eq!(PhaserStages::try_from_count(12), Ok(PhaserStages::Twelve));
    assert_eq!(
        PhaserStages::try_from_count(5),
        Err(PhaserError::InvalidStageCount)
    );
    assert_eq!(
        PhaserStages::try_from_count(0),
        Err(PhaserError::InvalidStageCount)
    );
}

#[test]
fn error_messages_are_simplified_chinese() {
    let errors = [
        PhaserError::InvalidSampleRate,
        PhaserError::InvalidStageCount,
        PhaserError::InvalidFrequencyRange,
        PhaserError::InvalidRate,
        PhaserError::InvalidDepth,
        PhaserError::InvalidFeedback,
        PhaserError::InvalidMix,
        PhaserError::InvalidPhaseOffset,
        PhaserError::InvalidManualPhase,
        PhaserError::ChannelLengthMismatch,
    ];
    for err in errors {
        let msg = err.as_str();
        assert!(!msg.is_empty());
        assert!(
            msg.chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
    }
}

#[test]
fn config_validation_rejects_invalid_inputs() {
    let mut cfg = PhaserConfig::default();
    cfg.sample_rate_hz = 100.0;
    assert_eq!(
        AllpassPhaser::new(cfg).err(),
        Some(PhaserError::InvalidSampleRate)
    );

    let mut cfg = PhaserConfig::default();
    cfg.min_freq_hz = 2_000.0;
    cfg.max_freq_hz = 1_000.0;
    assert_eq!(
        AllpassPhaser::new(cfg).err(),
        Some(PhaserError::InvalidFrequencyRange)
    );

    let mut cfg = PhaserConfig::default();
    cfg.max_freq_hz = 23_000.0;
    assert_eq!(
        AllpassPhaser::new(cfg).err(),
        Some(PhaserError::InvalidFrequencyRange)
    );

    let mut cfg = PhaserConfig::default();
    cfg.rate_hz = -1.0;
    assert_eq!(
        AllpassPhaser::new(cfg).err(),
        Some(PhaserError::InvalidRate)
    );

    let mut cfg = PhaserConfig::default();
    cfg.depth = 1.5;
    assert_eq!(
        AllpassPhaser::new(cfg).err(),
        Some(PhaserError::InvalidDepth)
    );

    let mut cfg = PhaserConfig::default();
    cfg.feedback = f32::NAN;
    assert_eq!(
        AllpassPhaser::new(cfg).err(),
        Some(PhaserError::InvalidFeedback)
    );

    let mut cfg = PhaserConfig::default();
    cfg.mix = -0.1;
    assert_eq!(AllpassPhaser::new(cfg).err(), Some(PhaserError::InvalidMix));

    let mut cfg = PhaserConfig::default();
    cfg.stereo_phase_offset = 1.2;
    assert_eq!(
        AllpassPhaser::new(cfg).err(),
        Some(PhaserError::InvalidPhaseOffset)
    );
}

#[test]
fn feedback_clamping_limits_both_polarities() {
    assert_eq!(clamp_feedback_value(0.5), Ok((0.5, false)));
    assert_eq!(clamp_feedback_value(-0.95), Ok((-0.95, false)));
    assert_eq!(clamp_feedback_value(1.25), Ok((0.95, true)));
    assert_eq!(clamp_feedback_value(-2.0), Ok((-0.95, true)));
    assert_eq!(
        clamp_feedback_value(f32::INFINITY),
        Err(PhaserError::InvalidFeedback)
    );

    let mut cfg = PhaserConfig::default();
    cfg.feedback = 1.8;
    let phaser = match AllpassPhaser::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let snap = phaser.snapshot();
    assert!(snap.feedback_clamped);
    assert!((snap.effective_feedback - 0.95).abs() < 1.0e-6);
}

#[test]
fn allpass_coefficient_is_monotonic_and_bounded() {
    let fs = 48_000.0;
    let a_low = compute_allpass_coeff(200.0, fs);
    let a_mid = compute_allpass_coeff(4_000.0, fs);
    let a_quarter = compute_allpass_coeff(12_000.0, fs);
    let a_high = compute_allpass_coeff(20_000.0, fs);
    assert!(a_low > -1.0 && a_low < a_mid);
    assert!(a_mid < a_quarter && a_quarter < a_high && a_high < 1.0);
    assert!(a_quarter.abs() < 1.0e-5);
}

#[test]
fn dry_wet_mix_zero_passes_input_unchanged() {
    let mut cfg = PhaserConfig::default();
    cfg.mix = 0.0;
    cfg.feedback = 0.8;
    let mut phaser = match AllpassPhaser::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let input = [0.0, 0.5, -0.75, 0.25, -0.1, 0.9];
    let mut buf = input;
    phaser.process_block_mono(&mut buf);
    for (a, b) in input.iter().zip(buf.iter()) {
        assert!((a - b).abs() < 1.0e-6);
    }
}

#[test]
fn inverted_and_non_inverted_feedback_remain_bounded() {
    let stages_list = [
        PhaserStages::Four,
        PhaserStages::Six,
        PhaserStages::Eight,
        PhaserStages::Twelve,
    ];
    for stages in stages_list {
        for mode in [FeedbackMode::Inverted, FeedbackMode::NonInverted] {
            let mut cfg = PhaserConfig::default();
            cfg.stages = stages;
            cfg.feedback = 1.5;
            cfg.feedback_mode = mode;
            cfg.mix = 0.7;
            let mut phaser = match AllpassPhaser::new(cfg) {
                Ok(p) => p,
                Err(_) => {
                    assert!(false);
                    return;
                }
            };
            let mut max_abs = 0.0f32;
            for i in 0..512 {
                let sample = if i == 0 { 1.0 } else { 0.0 };
                let out = phaser.process_sample(sample);
                assert!(out.is_finite());
                if out.abs() > max_abs {
                    max_abs = out.abs();
                }
            }
            assert!(max_abs <= 4.0);
        }
    }
}

#[test]
fn triangle_sweep_spans_configured_frequency_range() {
    let mut cfg = PhaserConfig::default();
    cfg.waveform = SweepWaveform::Triangle;
    cfg.min_freq_hz = 250.0;
    cfg.max_freq_hz = 4_000.0;
    cfg.depth = 1.0;
    cfg.stereo_phase_offset = 0.5;
    let mut phaser = match AllpassPhaser::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(phaser.set_manual_phase(Some(0.0)), Ok(()));
    let s0 = phaser.snapshot();
    assert!((s0.left_freq_hz - 250.0).abs() < 1.0);
    assert!((s0.right_freq_hz - 4_000.0).abs() < 2.0);

    assert_eq!(phaser.set_manual_phase(Some(0.5)), Ok(()));
    let s1 = phaser.snapshot();
    assert!((s1.left_freq_hz - 4_000.0).abs() < 2.0);
    assert!((s1.right_freq_hz - 250.0).abs() < 1.0);
}

#[test]
fn stereo_length_mismatch_returns_error() {
    let cfg = PhaserConfig::default();
    let mut phaser = match AllpassPhaser::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut left = [0.0f32; 4];
    let mut right = [0.0f32; 3];
    assert_eq!(
        phaser.process_block_stereo(&mut left, &mut right),
        Err(PhaserError::ChannelLengthMismatch)
    );
}
