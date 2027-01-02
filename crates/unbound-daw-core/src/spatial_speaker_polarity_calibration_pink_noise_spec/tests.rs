use super::{
    CalibrationError, CalibrationPhase, CalibrationSequenceConfig, CalibrationSession,
    CalibrationStandard, LatchPolicy, PinkNoiseConfig, PinkNoiseGenerator, PolarityState,
    ReferenceLatchState, ReferenceLevelConfig, SpeakerChannelRole, SpeakerLayoutPreset, StepMode,
    evaluate_polarity,
};

#[test]
fn layout_presets_and_lfe_flags_are_valid() {
    let stereo = SpeakerLayoutPreset::Stereo20.build_descriptors();
    assert_eq!(stereo.len(), 2);
    assert!(!stereo[0].is_lfe);
    assert_eq!(stereo[0].role, SpeakerChannelRole::Left);

    let atmos_714 = SpeakerLayoutPreset::Atmos714.build_descriptors();
    assert_eq!(atmos_714.len(), 12);
    assert!(atmos_714[3].is_lfe);
    assert_eq!(atmos_714[3].role, SpeakerChannelRole::Lfe);
    assert_eq!(atmos_714[3].label_zh, "低频效果");
}

#[test]
fn reference_level_validation_and_lfe_boost() {
    let k20 = ReferenceLevelConfig::from_standard(CalibrationStandard::KSystemK20);
    assert!(k20.validate().is_ok());
    assert!((k20.target_spl_for_channel(false) - 83.0).abs() < 1.0e-9);
    assert!((k20.target_spl_for_channel(true) - 93.0).abs() < 1.0e-9);

    let mut invalid = k20.clone();
    invalid.target_spl_db = 150.0;
    let err = invalid.validate();
    assert!(matches!(
        err,
        Err(CalibrationError::InvalidSplTarget { .. })
    ));
    if let Err(e) = err {
        assert!(e.message_zh().contains("目标声压级无效"));
    }
}

#[test]
fn pink_noise_generator_is_deterministic_and_level_accurate() {
    let cfg = PinkNoiseConfig {
        seed: 0x1234_5678_9abc_def0,
        target_rms_dbfs: -20.0,
        peak_ceiling_dbfs: -1.0,
        correlated_channels: false,
    };
    let mut g1 = match PinkNoiseGenerator::for_channel(cfg, 0) {
        Ok(g) => g,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let mut g2 = match PinkNoiseGenerator::for_channel(cfg, 0) {
        Ok(g) => g,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let mut g_other = match PinkNoiseGenerator::for_channel(cfg, 1) {
        Ok(g) => g,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let b1 = match g1.render_burst(4096) {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let b2 = match g2.render_burst(4096) {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let b_other = match g_other.render_burst(4096) {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(b1.fingerprint, b2.fingerprint);
    assert_ne!(b1.fingerprint, b_other.fingerprint);
    assert!((b1.measured_rms_dbfs - (-20.0)).abs() < 0.25);
    assert!(b1.measured_peak_dbfs <= -0.99);
    assert!(b1.crest_factor_db > 0.0);
}

#[test]
fn polarity_evaluation_detects_in_phase_inverted_and_ambiguous() {
    let reference: Vec<f64> = (0..64).map(|i| (i as f64 * 0.25).sin()).collect();
    let inverted: Vec<f64> = reference.iter().map(|v| -v).collect();
    let zeros = vec![0.0; 64];

    let in_phase = match evaluate_polarity(&reference, &reference, 0.5) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(in_phase.state, PolarityState::InPhase);
    assert!(!in_phase.recommend_invert);
    assert!((in_phase.correlation - 1.0).abs() < 1.0e-9);

    let inv = match evaluate_polarity(&reference, &inverted, 0.5) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(inv.state, PolarityState::Inverted);
    assert!(inv.recommend_invert);
    assert!((inv.correlation - (-1.0)).abs() < 1.0e-9);

    let amb = match evaluate_polarity(&reference, &zeros, 0.5) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(amb.state, PolarityState::Ambiguous);
    assert!(!amb.recommend_invert);

    let mismatch = evaluate_polarity(&reference, &zeros[..10], 0.5);
    assert!(matches!(
        mismatch,
        Err(CalibrationError::SignalLengthMismatch { .. })
    ));
}

#[test]
fn auto_sequence_advances_through_all_channels_to_completion() {
    let seq = CalibrationSequenceConfig {
        sample_rate_hz: 10_000,
        warmup_ms: 100,
        step_duration_ms: 200,
        polarity_impulse_ms: 100,
        gap_ms: 50,
        fade_ms: 10,
        step_mode: StepMode::AutoTimedCycle,
        repeat_count: 1,
        include_lfe: true,
        active_channels_override: None,
    };
    let ref_cfg = ReferenceLevelConfig::from_standard(CalibrationStandard::DolbyNearfield79DbSpl);
    let mut session = match CalibrationSession::new(
        SpeakerLayoutPreset::Stereo20.build_descriptors(),
        seq,
        ref_cfg,
    ) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    assert_eq!(session.phase(), CalibrationPhase::Idle);
    assert_eq!(session.steps().len(), 6);
    assert!(session.start().is_ok());
    assert_eq!(session.phase(), CalibrationPhase::WarmupSilence);

    let phase = match session.advance_frames(1000) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(phase, CalibrationPhase::SplPinkNoise);
    assert_eq!(session.current_step().map(|s| s.channel_index), Some(0));

    let done = match session.advance_frames(100_000) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(done, CalibrationPhase::Completed);
    assert!(session.audit_log().len() >= 6);
}

#[test]
fn manual_stepping_jump_abort_and_reset() {
    let mut seq = CalibrationSequenceConfig::default_auto(48_000);
    seq.step_mode = StepMode::ManualStep;
    let ref_cfg = ReferenceLevelConfig::from_standard(CalibrationStandard::KSystemK20);
    let mut session =
        match CalibrationSession::new(SpeakerLayoutPreset::Lcr30.build_descriptors(), seq, ref_cfg)
        {
            Ok(s) => s,
            Err(e) => {
                assert!(false, "{e}");
                return;
            }
        };

    assert!(session.start().is_ok());
    assert_eq!(
        session.step_next().ok(),
        Some(CalibrationPhase::SplPinkNoise)
    );
    assert_eq!(
        session.step_prev().ok(),
        Some(CalibrationPhase::WarmupSilence)
    );
    let jumped = session.jump_to_channel(2);
    assert_eq!(jumped.ok().map(|s| s.channel_index), Some(2));
    assert!(session.abort().is_ok());
    assert_eq!(session.phase(), CalibrationPhase::Aborted);
    session.reset();
    assert_eq!(session.phase(), CalibrationPhase::Idle);
}

#[test]
fn reference_level_latch_enforces_tolerance_polarity_and_unlock() {
    let seq = CalibrationSequenceConfig::default_auto(48_000);
    let ref_cfg = ReferenceLevelConfig::from_standard(CalibrationStandard::KSystemK20);
    let mut session = match CalibrationSession::new(
        SpeakerLayoutPreset::Stereo20.build_descriptors(),
        seq,
        ref_cfg,
    ) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    let ref_sig: Vec<f64> = (0..64).map(|i| (i as f64 * 0.3).cos()).collect();
    let inv_sig: Vec<f64> = ref_sig.iter().map(|v| -v).collect();

    assert!(matches!(
        session.latch_reference_level(LatchPolicy::strict()),
        Err(CalibrationError::IncompleteMeasurements { .. })
    ));

    assert!(session.record_spl_measurement(0, 83.2).is_ok());
    assert!(
        session
            .record_polarity_measurement(0, &ref_sig, &ref_sig)
            .is_ok()
    );
    assert!(session.record_spl_measurement(1, 84.5).is_ok());
    assert!(
        session
            .record_polarity_measurement(1, &ref_sig, &inv_sig)
            .is_ok()
    );

    assert!(matches!(
        session.latch_reference_level(LatchPolicy::strict()),
        Err(CalibrationError::SplOutOfTolerance { .. })
    ));

    let allow_out_tol = LatchPolicy {
        require_all_channels_measured: true,
        require_in_tolerance: false,
        require_in_phase: true,
    };
    assert!(matches!(
        session.latch_reference_level(allow_out_tol),
        Err(CalibrationError::PolarityInvertedDetected { .. })
    ));

    let diagnostic_policy = LatchPolicy {
        require_all_channels_measured: true,
        require_in_tolerance: false,
        require_in_phase: false,
    };
    let snap = match session.latch_reference_level(diagnostic_policy) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(snap.revision, 1);
    assert!(snap.latched_inverts.contains(&1));
    assert!((snap.latched_trims_db[&0] - (-0.2)).abs() < 1.0e-9);
    assert!((snap.latched_trims_db[&1] - (-1.5)).abs() < 1.0e-9);
    assert_eq!(
        *session.latch_state(),
        ReferenceLatchState::Latched { revision: 1 }
    );

    assert!(matches!(
        session.record_spl_measurement(0, 83.0),
        Err(CalibrationError::ReferenceAlreadyLatched)
    ));
    assert!(session.unlock_reference().is_ok());
    assert_eq!(*session.latch_state(), ReferenceLatchState::Unlocked);
    assert!(session.record_spl_measurement(0, 83.0).is_ok());
}
