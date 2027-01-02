use super::{
    CpuArchProfile, DenormalGuardError, DenormalGuardProcessor, DenormalMode, DenormalPolicySpec,
    DitherEmitter, DitherWaveform, FloatPrecision, GuardStage, RiskLevel,
};

#[test]
fn recommended_policy_passes_validation() {
    let f32_policy = DenormalPolicySpec::recommended(FloatPrecision::F32, 48_000);
    assert!(f32_policy.validate().is_ok());
    assert!(
        f32_policy.threshold_for_stage(GuardStage::FeedbackLoopReturn) > f32_policy.flush_threshold
    );
    assert!(f32_policy.dither_floor_db() < -400.0);

    let f64_policy = DenormalPolicySpec::recommended(FloatPrecision::F64, 96_000);
    assert!(f64_policy.validate().is_ok());
    assert!(
        f64_policy.threshold_for_stage(GuardStage::MeterEnvelopeDecay) > f64_policy.flush_threshold
    );
}

#[test]
fn policy_validation_rejects_invalid_parameters() {
    let mut bad_rate = DenormalPolicySpec::recommended(FloatPrecision::F32, 4_000);
    assert!(matches!(
        bad_rate.validate(),
        Err(DenormalGuardError::InvalidSampleRate { hz: 4_000 })
    ));

    bad_rate.sample_rate_hz = 48_000;
    bad_rate.flush_threshold = 1.0e-42;
    assert!(matches!(
        bad_rate.validate(),
        Err(DenormalGuardError::InvalidThreshold { .. })
    ));

    let mut bad_dither = DenormalPolicySpec::recommended(FloatPrecision::F32, 48_000);
    bad_dither.dither_amplitude = 1.0e-3;
    assert!(matches!(
        bad_dither.validate(),
        Err(DenormalGuardError::DitherAmplitudeOutOfRange { .. })
    ));

    let mut bad_nan = DenormalPolicySpec::recommended(FloatPrecision::F32, 48_000);
    bad_nan.flush_threshold = f64::NAN;
    assert!(matches!(
        bad_nan.validate(),
        Err(DenormalGuardError::NonFiniteValue {
            field: "flush_threshold"
        })
    ));

    let mut missing_entry = DenormalPolicySpec::recommended(FloatPrecision::F32, 48_000);
    missing_entry
        .enabled_stages
        .remove(&GuardStage::AudioBlockEntry);
    assert!(matches!(
        missing_entry.validate(),
        Err(DenormalGuardError::MissingRequiredStage {
            stage: GuardStage::AudioBlockEntry
        })
    ));
}

#[test]
fn dither_emitter_waveforms_are_bounded_and_deterministic() {
    let amp = 1.0e-20;
    let mut dc = DitherEmitter::new(DitherWaveform::DcOffset, amp, 1);
    assert_eq!(dc.next_sample(), amp);
    assert_eq!(dc.next_sample(), amp);

    let mut sq = DitherEmitter::new(DitherWaveform::AlternatingSquare, amp, 1);
    assert_eq!(sq.next_sample(), amp);
    assert_eq!(sq.next_sample(), -amp);
    assert_eq!(sq.next_sample(), amp);

    let mut tri_a = DitherEmitter::new(DitherWaveform::TriangularPdf, amp, 42);
    let mut tri_b = DitherEmitter::new(DitherWaveform::TriangularPdf, amp, 42);
    for _ in 0..32 {
        let a = tri_a.next_sample();
        let b = tri_b.next_sample();
        assert_eq!(a, b);
        assert!(a.abs() <= amp);
    }

    let mut wn = DitherEmitter::new(DitherWaveform::WhiteNoiseLcg, amp, 0);
    for _ in 0..32 {
        let v = wn.next_sample();
        assert!(v.abs() <= amp);
    }
}

#[test]
fn processor_flushes_subnormals_and_sanitizes_non_finite() {
    let mut policy = DenormalPolicySpec::recommended(FloatPrecision::F32, 48_000);
    policy.mode = DenormalMode::FtzAndDaz;
    let mut processor = match DenormalGuardProcessor::new(policy, 7) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };

    let sub = 1.0e-40_f32 as f64;
    let mut block = [0.25, sub, f64::NAN, f64::INFINITY, -sub, -0.5];
    processor.process_block_in_place(GuardStage::AudioBlockEntry, &mut block);

    assert_eq!(block[0], 0.25);
    assert_eq!(block[1], 0.0);
    assert_eq!(block[2], 0.0);
    assert_eq!(block[3], 0.0);
    assert_eq!(block[4], 0.0);
    assert_eq!(block[5], -0.5);

    let stats = processor.stats();
    assert_eq!(stats.total_samples, 6);
    assert_eq!(stats.subnormal_detected, 2);
    assert_eq!(stats.flushed_to_zero, 2);
    assert_eq!(stats.non_finite_sanitized, 2);
    assert_eq!(stats.max_subnormal_streak, 1);
}

#[test]
fn adaptive_mode_injects_dither_on_feedback_and_filter_stages() {
    let policy = DenormalPolicySpec::recommended(FloatPrecision::F32, 48_000);
    let mut processor = match DenormalGuardProcessor::new(policy, 99) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };

    let out_fb = processor.process_sample(GuardStage::FeedbackLoopReturn, 0.0);
    let out_flt = processor.process_sample(GuardStage::FilterStateUpdate, 0.0);
    assert_eq!(out_fb, 1.0e-24);
    assert_eq!(out_flt, -1.0e-24);
    assert_eq!(processor.stats().dither_injected, 2);
}

#[test]
fn streak_limit_and_audit_report_reflect_risk_levels() {
    let mut policy = DenormalPolicySpec::recommended(FloatPrecision::F32, 48_000);
    policy.max_consecutive_subnormals = 2;
    policy.cpu_profile = CpuArchProfile::PortableScalar;
    let mut processor = match DenormalGuardProcessor::new(policy, 11) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };

    let sub = 1.0e-40_f32 as f64;
    let mut block = [sub, sub, sub];
    processor.process_block_in_place(GuardStage::AudioBlockEntry, &mut block);

    assert!(matches!(
        processor.check_streak_limit(),
        Err(DenormalGuardError::ConsecutiveSubnormalsExceeded {
            observed: 3,
            limit: 2
        })
    ));

    let report = processor.audit_report();
    assert_eq!(report.risk_level, RiskLevel::Critical);
    assert!(!report.hardware_assisted);
    assert!(
        report
            .diagnostics
            .iter()
            .any(|msg| msg.contains("可移植标量"))
    );
    assert!(
        report
            .diagnostics
            .iter()
            .any(|msg| msg.contains("超过规范上限"))
    );
}
