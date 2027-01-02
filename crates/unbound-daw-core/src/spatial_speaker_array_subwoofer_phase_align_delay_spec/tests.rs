use super::{
    AlignmentStatus, AllPassSectionKind, ArrayAlignmentSpec, CalibrationTargetMode,
    CrossoverTopology, PhaseAlignError, PolarityState, SpeakerChannelConfig, SpeakerRole,
    SubwooferConfig, acoustic_delay_ms, crossover_phase_shift_deg, db_to_linear,
    delay_ms_to_phase_deg, design_allpass_by_order, design_allpass_first_order,
    design_allpass_second_order, evaluate_polarity_inversion, linear_to_db, phase_distance_deg,
    phase_lag_deg_to_delay_ms, sanitize_f64, solve_allpass_for_phase_lag,
    speed_of_sound_for_temp_c, wrap_phase_deg,
};

fn build_standard_51_spec() -> ArrayAlignmentSpec {
    let mut spec = ArrayAlignmentSpec::new(48_000, 80.0, CrossoverTopology::LinkwitzRiley4);
    let _ = spec.add_speaker(SpeakerChannelConfig {
        channel_id: 1,
        role: SpeakerRole::MainLeft,
        distance_meters: 3.0,
        trim_db: 0.0,
        polarity: PolarityState::Normal,
        extra_group_delay_ms: 0.0,
    });
    let _ = spec.add_speaker(SpeakerChannelConfig {
        channel_id: 2,
        role: SpeakerRole::MainRight,
        distance_meters: 3.0,
        trim_db: 0.0,
        polarity: PolarityState::Normal,
        extra_group_delay_ms: 0.0,
    });
    let _ = spec.add_speaker(SpeakerChannelConfig {
        channel_id: 3,
        role: SpeakerRole::Center,
        distance_meters: 2.6,
        trim_db: 0.0,
        polarity: PolarityState::Normal,
        extra_group_delay_ms: 0.0,
    });
    let _ = spec.add_subwoofer(SubwooferConfig {
        sub_id: 100,
        distance_meters: 3.5,
        trim_db: 0.0,
        polarity: PolarityState::Normal,
        lowpass_freq_hz: 80.0,
        topology: CrossoverTopology::LinkwitzRiley4,
        extra_group_delay_ms: 1.2,
    });
    spec
}

#[test]
fn sanitize_and_phase_wrap_behave_accurately() {
    assert_eq!(sanitize_f64(-0.0).to_bits(), 0.0_f64.to_bits());
    assert!((wrap_phase_deg(180.0) - 180.0).abs() < 1.0e-9);
    assert!((wrap_phase_deg(-180.0) - 180.0).abs() < 1.0e-9);
    assert!((wrap_phase_deg(540.0) - 180.0).abs() < 1.0e-9);
    assert!((wrap_phase_deg(45.0) - 45.0).abs() < 1.0e-9);
    assert!((phase_distance_deg(170.0, -170.0) - 20.0).abs() < 1.0e-9);
}

#[test]
fn db_and_linear_round_trip() {
    for &db in &[-24.0, -6.0, 0.0, 3.0, 6.0] {
        let lin = db_to_linear(db);
        let back = linear_to_db(lin);
        assert!((back - db).abs() < 1.0e-9);
    }
}

#[test]
fn speed_of_sound_and_delay_calculation() {
    let c20 = speed_of_sound_for_temp_c(20.0);
    assert!(c20.is_ok());
    if let Ok(speed) = c20 {
        assert!((speed - 343.42).abs() < 1.0e-6);
        let delay = acoustic_delay_ms(3.4342, speed);
        assert!(delay.is_ok());
        if let Ok(ms) = delay {
            assert!((ms - 10.0).abs() < 1.0e-6);
        }
    }
    assert!(matches!(
        speed_of_sound_for_temp_c(99.0),
        Err(PhaseAlignError::InvalidTemperatureC { .. })
    ));
}

#[test]
fn crossover_phase_relationships_at_fc() {
    let lr2_hp = crossover_phase_shift_deg(CrossoverTopology::LinkwitzRiley2, true, 80.0, 80.0);
    let lr2_lp = crossover_phase_shift_deg(CrossoverTopology::LinkwitzRiley2, false, 80.0, 80.0);
    assert!((phase_distance_deg(lr2_hp, lr2_lp) - 180.0).abs() < 1.0e-6);

    let lr4_hp = crossover_phase_shift_deg(CrossoverTopology::LinkwitzRiley4, true, 80.0, 80.0);
    let lr4_lp = crossover_phase_shift_deg(CrossoverTopology::LinkwitzRiley4, false, 80.0, 80.0);
    assert!(phase_distance_deg(lr4_hp, lr4_lp) < 1.0e-6);

    let parsed = CrossoverTopology::from_lr_slope(24);
    assert_eq!(parsed, Ok(CrossoverTopology::LinkwitzRiley4));
    assert!(matches!(
        CrossoverTopology::from_lr_slope(18),
        Err(PhaseAlignError::InvalidSlopeDbPerOct { slope: 18 })
    ));
}

#[test]
fn polarity_inversion_detects_cancellation() {
    let res = evaluate_polarity_inversion(0.0, 1.0, 180.0, 1.0);
    assert!(res.is_ok());
    if let Ok(check) = res {
        assert_eq!(check.recommended_polarity, PolarityState::Inverted);
        assert!(check.inverted_sum_db > 5.9);
        assert!(check.gain_advantage_db > 100.0);
    }

    let aligned = evaluate_polarity_inversion(45.0, 1.0, 45.0, 1.0);
    assert!(aligned.is_ok());
    if let Ok(check) = aligned {
        assert_eq!(check.recommended_polarity, PolarityState::Normal);
        assert!(check.normal_sum_db > 5.9);
    }
}

#[test]
fn allpass_filters_preserve_unity_magnitude() {
    let ap1 = design_allpass_first_order(80.0, 48_000.0);
    assert!(ap1.is_ok());
    if let Ok(coeff) = ap1 {
        assert_eq!(coeff.kind, AllPassSectionKind::FirstOrder);
        for &f in &[20.0, 80.0, 500.0, 4_000.0, 16_000.0] {
            let mag = coeff.magnitude_response(f, 48_000.0);
            assert!((mag - 1.0).abs() < 1.0e-9);
        }
        let phase_at_fc = coeff.phase_response_deg(80.0, 48_000.0);
        assert!((phase_at_fc + 90.0).abs() < 1.0e-2);
        assert!(coeff.group_delay_samples(80.0, 48_000.0) > 0.0);
    }

    let ap2 = design_allpass_second_order(80.0, 0.707_106_78, 48_000.0);
    assert!(ap2.is_ok());
    if let Ok(coeff) = ap2 {
        assert_eq!(coeff.kind, AllPassSectionKind::SecondOrder);
        for &f in &[20.0, 80.0, 250.0, 2_000.0, 12_000.0] {
            let mag = coeff.magnitude_response(f, 48_000.0);
            assert!((mag - 1.0).abs() < 1.0e-9);
        }
        let phase_at_fc = coeff.phase_response_deg(80.0, 48_000.0);
        assert!(phase_distance_deg(phase_at_fc, 180.0) < 1.0e-2);
    }

    assert!(matches!(
        design_allpass_by_order(3, 80.0, 0.707, 48_000.0),
        Err(PhaseAlignError::InvalidAllPassOrder { order: 3 })
    ));
}

#[test]
fn allpass_solver_and_delay_conversion_match_target() {
    let sections = solve_allpass_for_phase_lag(90.0, 80.0, 48_000.0);
    assert!(sections.is_ok());
    if let Ok(list) = sections {
        assert!(!list.is_empty());
        let mut total_phase = 0.0;
        for sec in &list {
            total_phase += sec.phase_response_deg(80.0, 48_000.0);
        }
        assert!(phase_distance_deg(total_phase, -90.0) < 2.0);
    }

    let delay_ms = phase_lag_deg_to_delay_ms(90.0, 80.0);
    let back_phase = delay_ms_to_phase_deg(delay_ms, 80.0);
    assert!(phase_distance_deg(back_phase, -90.0) < 1.0e-6);
}

#[test]
fn calibrate_standard_51_is_deterministic_and_aligned() {
    let spec = build_standard_51_spec();
    let r1 = spec.calibrate();
    let r2 = spec.calibrate();
    assert!(r1.is_ok() && r2.is_ok());
    if let (Ok(rep1), Ok(rep2)) = (r1, r2) {
        assert_eq!(rep1.fingerprint_fnv1a64, rep2.fingerprint_fnv1a64);
        assert_eq!(rep1.overall_status, AlignmentStatus::Aligned);
        let center_plan = rep1.channel_plans.get(&3);
        let sub_plan = rep1.subwoofer_plans.get(&100);
        assert!(center_plan.is_some() && sub_plan.is_some());
        if let (Some(c), Some(s)) = (center_plan, sub_plan) {
            assert!(c.compensation_delay_ms > s.compensation_delay_ms);
            assert!(c.compensation_samples >= c.compensation_samples_int as f64);
            assert!((0.0..1.0).contains(&c.fractional_sample));
        }
    }
}

#[test]
fn calibrate_lr2_auto_flips_subwoofer_polarity() {
    let mut spec = ArrayAlignmentSpec::new(48_000, 80.0, CrossoverTopology::LinkwitzRiley2);
    spec.target_mode = CalibrationTargetMode::AcousticTimeFirst;
    let _ = spec.add_speaker(SpeakerChannelConfig {
        channel_id: 1,
        role: SpeakerRole::MainLeft,
        distance_meters: 3.0,
        trim_db: 0.0,
        polarity: PolarityState::Normal,
        extra_group_delay_ms: 0.0,
    });
    let _ = spec.add_subwoofer(SubwooferConfig {
        sub_id: 100,
        distance_meters: 3.0,
        trim_db: 0.0,
        polarity: PolarityState::Normal,
        lowpass_freq_hz: 80.0,
        topology: CrossoverTopology::LinkwitzRiley2,
        extra_group_delay_ms: 0.0,
    });
    let report = spec.calibrate();
    assert!(report.is_ok());
    if let Ok(rep) = report {
        assert_eq!(rep.overall_status, AlignmentStatus::Aligned);
        if let Some(sub) = rep.subwoofer_plans.get(&100) {
            assert_eq!(sub.polarity, PolarityState::Inverted);
            assert!(sub.residual_phase_deg < 1.0);
        }
    }
}

#[test]
fn validation_rejects_invalid_inputs_with_zh_messages() {
    let empty = ArrayAlignmentSpec::new(48_000, 80.0, CrossoverTopology::LinkwitzRiley4);
    let err = empty.validate();
    assert_eq!(err, Err(PhaseAlignError::EmptyArray));
    if let Err(e) = err {
        assert!(!e.message_zh().is_empty());
        assert!(!format!("{e}").is_empty());
    }

    let mut bad_sr = build_standard_51_spec();
    bad_sr.sample_rate_hz = 8_000;
    assert!(matches!(
        bad_sr.validate(),
        Err(PhaseAlignError::InvalidSampleRate { hz: 8_000 })
    ));

    let mut bad_xo = build_standard_51_spec();
    bad_xo.crossover_freq_hz = 30_000.0;
    assert!(matches!(
        bad_xo.validate(),
        Err(PhaseAlignError::InvalidCrossoverFreq { .. })
    ));

    let mut bad_delay = build_standard_51_spec();
    bad_delay.max_delay_ms = 0.5;
    assert!(matches!(
        bad_delay.calibrate(),
        Err(PhaseAlignError::ExceedsMaxDelayMs { .. })
    ));
}
