use super::*;

fn sample_cmaj7_chord(onset_tick: u64, duration_ticks: u64) -> Vec<ChordNoteInput> {
    vec![
        ChordNoteInput {
            note_id: 101,
            pitch: 60,
            velocity: 100,
            onset_tick,
            duration_ticks,
        },
        ChordNoteInput {
            note_id: 102,
            pitch: 64,
            velocity: 100,
            onset_tick,
            duration_ticks,
        },
        ChordNoteInput {
            note_id: 103,
            pitch: 67,
            velocity: 100,
            onset_tick,
            duration_ticks,
        },
        ChordNoteInput {
            note_id: 104,
            pitch: 71,
            velocity: 100,
            onset_tick,
            duration_ticks,
        },
    ]
}

#[test]
fn validates_standard_spec_and_rejects_invalid_ppq_or_bounds() {
    let valid = ChordStrumDelayRampSpec::standard_acoustic_downstroke("guitar_strum_v1");
    assert_eq!(validate_spec(&valid), Ok(()));

    let mut bad_ppq = valid.clone();
    bad_ppq.ppq = 480;
    let err = validate_spec(&bad_ppq);
    assert!(matches!(
        err,
        Err(StrumRampSpecError::UnsupportedPpq {
            actual: 480,
            expected: 960
        })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("时间基准 PPQ 不合规"));
    }

    let mut bad_spread = valid.clone();
    bad_spread.total_spread_ticks = 1200;
    assert!(matches!(
        validate_spec(&bad_spread),
        Err(StrumRampSpecError::SpreadExceedsLimit { .. })
    ));

    let mut bad_vel_bounds = valid.clone();
    bad_vel_bounds.min_midi_velocity = 110;
    bad_vel_bounds.max_midi_velocity = 90;
    assert!(matches!(
        validate_spec(&bad_vel_bounds),
        Err(StrumRampSpecError::InvalidVelocityBounds { .. })
    ));

    let mut bad_gate = valid;
    bad_gate.gate_trim_policy = GateTrimPolicy::PreserveMinGate { min_gate_ticks: 0 };
    assert!(matches!(
        validate_spec(&bad_gate),
        Err(StrumRampSpecError::InvalidMinGateTicks { min_gate_ticks: 0 })
    ));
}

#[test]
fn verifies_delay_ramp_curves_monotonicity_and_endpoints() {
    let curves = [
        DelayRampCurve::Linear,
        DelayRampCurve::ExponentialEaseIn { tension: 2.2 },
        DelayRampCurve::ExponentialEaseOut { tension: 2.5 },
        DelayRampCurve::SCurve { steepness: 3.0 },
    ];
    for curve in curves {
        assert_eq!(verify_curve_monotonicity(curve, 64), Ok(true));
        assert_eq!(evaluate_delay_ramp_norm(curve, 0.0), Ok(0.0));
        assert_eq!(evaluate_delay_ramp_norm(curve, 1.0), Ok(1.0));
    }

    let ease_in_mid =
        evaluate_delay_ramp_norm(DelayRampCurve::ExponentialEaseIn { tension: 2.0 }, 0.5);
    let ease_out_mid =
        evaluate_delay_ramp_norm(DelayRampCurve::ExponentialEaseOut { tension: 2.0 }, 0.5);
    let scurve_mid = evaluate_delay_ramp_norm(DelayRampCurve::SCurve { steepness: 3.0 }, 0.5);
    if let (Ok(in_v), Ok(out_v), Ok(s_v)) = (ease_in_mid, ease_out_mid, scurve_mid) {
        assert!(in_v < 0.5);
        assert!(out_v > 0.5);
        assert!((s_v - 0.5).abs() < 1e-9);
    } else {
        assert!(false);
    }

    assert!(matches!(
        evaluate_delay_ramp_norm(DelayRampCurve::ExponentialEaseIn { tension: 0.5 }, 0.5),
        Err(StrumRampSpecError::InvalidDelayCurveParam { .. })
    ));
    assert!(matches!(
        evaluate_delay_ramp_norm(DelayRampCurve::Linear, 1.2),
        Err(StrumRampSpecError::InvalidNormalizedProgress { .. })
    ));
}

#[test]
fn verifies_velocity_decay_curves_and_floor_clamping() {
    let flat = evaluate_velocity_decay_ratio(VelocityDecayCurve::Flat, 0.5, 0.8);
    assert_eq!(flat, Ok(1.0));

    let linear_start = evaluate_velocity_decay_ratio(VelocityDecayCurve::LinearDecay, 0.6, 0.0);
    let linear_mid = evaluate_velocity_decay_ratio(VelocityDecayCurve::LinearDecay, 0.6, 0.5);
    let linear_end = evaluate_velocity_decay_ratio(VelocityDecayCurve::LinearDecay, 0.6, 1.0);
    if let (Ok(s), Ok(m), Ok(e)) = (linear_start, linear_mid, linear_end) {
        assert!((s - 1.0).abs() < 1e-9);
        assert!((m - 0.8).abs() < 1e-9);
        assert!((e - 0.6).abs() < 1e-9);
    } else {
        assert!(false);
    }

    let exp_start = evaluate_velocity_decay_ratio(
        VelocityDecayCurve::ExponentialDecay { decay_rate: 2.0 },
        0.5,
        0.0,
    );
    let exp_mid = evaluate_velocity_decay_ratio(
        VelocityDecayCurve::ExponentialDecay { decay_rate: 2.0 },
        0.5,
        0.5,
    );
    let exp_end = evaluate_velocity_decay_ratio(
        VelocityDecayCurve::ExponentialDecay { decay_rate: 2.0 },
        0.5,
        1.0,
    );
    if let (Ok(s), Ok(m), Ok(e)) = (exp_start, exp_mid, exp_end) {
        assert!((s - 1.0).abs() < 1e-9);
        assert!(m < 0.75 && m > 0.5);
        assert!((e - 0.5).abs() < 1e-9);
    } else {
        assert!(false);
    }

    let accent_mid = evaluate_velocity_decay_ratio(
        VelocityDecayCurve::AccentHeadTail { mid_dip: 0.6 },
        0.55,
        0.5,
    );
    if let Ok(mid) = accent_mid {
        assert!((mid - 0.55).abs() < 1e-9);
    } else {
        assert!(false);
    }
}

#[test]
fn plans_and_audits_strum_directions_gaps_and_gate_policies() {
    let chord = sample_cmaj7_chord(960, 480);
    let mut spec = ChordStrumDelayRampSpec::standard_acoustic_downstroke("strum_audit_1");
    spec.direction = StrumDirection::AlternateByChordIndex;
    spec.total_spread_ticks = 180;
    spec.min_note_gap_ticks = 20;
    spec.gate_trim_policy = GateTrimPolicy::PreserveMinGate {
        min_gate_ticks: 360,
    };

    let even_report = plan_and_audit_chord_strum(&spec, &chord, 0);
    let odd_report = plan_and_audit_chord_strum(&spec, &chord, 1);
    if let (Ok(even), Ok(odd)) = (even_report, odd_report) {
        assert_eq!(even.effective_direction, StrumDirection::Upstroke);
        assert_eq!(odd.effective_direction, StrumDirection::Downstroke);
        assert_eq!(even.events[0].pitch, 60);
        assert_eq!(even.events[3].pitch, 71);
        assert_eq!(odd.events[0].pitch, 71);
        assert_eq!(odd.events[3].pitch, 60);
        assert_eq!(even.actual_spread_ticks, 180);
        assert!(even.min_adjacent_gap_ticks >= 20);
        assert!(even.monotonic_delay_ok);
        assert!(even.velocity_bounds_ok);
        assert_eq!(even.events[3].scheduled_duration_ticks, 360);
        let summary = summarize_strum_report_zh(&even);
        assert!(summary.contains("校验通过"));
        assert!(summary.contains("低音到高音下扫"));
    } else {
        assert!(false);
    }

    let center_order = order_chord_notes(&chord, StrumDirection::CenterOut);
    let center_pitches: Vec<u8> = center_order.iter().map(|n| n.pitch).collect();
    assert_eq!(center_pitches, vec![64, 67, 60, 71]);

    let outer_order = order_chord_notes(&chord, StrumDirection::OuterIn);
    let outer_pitches: Vec<u8> = outer_order.iter().map(|n| n.pitch).collect();
    assert_eq!(outer_pitches, vec![60, 71, 64, 67]);
}

#[test]
fn rejects_invalid_chord_inputs_and_insufficient_gap_spread() {
    let spec = ChordStrumDelayRampSpec::standard_acoustic_downstroke("strict_check");
    let mut chord = sample_cmaj7_chord(0, 480);

    assert!(matches!(
        plan_and_audit_chord_strum(&spec, &chord[..1], 0),
        Err(StrumRampSpecError::InsufficientChordNotes { count: 1 })
    ));

    chord[1].onset_tick = 12;
    assert!(matches!(
        plan_and_audit_chord_strum(&spec, &chord, 0),
        Err(StrumRampSpecError::MisalignedChordOnset {
            note_id: 102,
            expected_tick: 0,
            actual_tick: 12
        })
    ));

    let mut dup_pitch = sample_cmaj7_chord(0, 480);
    dup_pitch[2].pitch = 60;
    assert!(matches!(
        plan_and_audit_chord_strum(&spec, &dup_pitch, 0),
        Err(StrumRampSpecError::DuplicatePitch { pitch: 60 })
    ));

    let mut tight_spec = spec;
    tight_spec.total_spread_ticks = 25;
    tight_spec.min_note_gap_ticks = 10;
    let valid_chord = sample_cmaj7_chord(0, 480);
    assert!(matches!(
        plan_and_audit_chord_strum(&tight_spec, &valid_chord, 0),
        Err(StrumRampSpecError::InsufficientSpreadForMinGap {
            total_spread_ticks: 25,
            required_ticks: 30
        })
    ));
}

#[test]
fn manages_registry_deterministically_with_btreemap_and_btreeset() {
    let mut registry = StrumRampSpecRegistry::new();
    let mut spec_b = ChordStrumDelayRampSpec::standard_acoustic_downstroke("b_nylon_soft");
    spec_b.delay_curve = DelayRampCurve::SCurve { steepness: 2.0 };
    let spec_a = ChordStrumDelayRampSpec::standard_acoustic_downstroke("a_steel_bright");

    assert_eq!(registry.register(spec_b.clone()), Ok(()));
    assert_eq!(registry.register(spec_a), Ok(()));
    assert!(matches!(
        registry.register(spec_b),
        Err(StrumRampSpecError::DuplicateSpecId { .. })
    ));

    assert_eq!(
        registry.list_ids(),
        vec!["a_steel_bright".to_string(), "b_nylon_soft".to_string()]
    );
    assert_eq!(registry.verified_ids().len(), 2);

    let chord = sample_cmaj7_chord(480, 960);
    let batch = registry.audit_all_against_chord(&chord, 2);
    assert_eq!(batch.len(), 2);
    for report in batch.values() {
        assert!(report.is_ok());
    }

    assert!(registry.remove("a_steel_bright").is_some());
    assert!(registry.get("a_steel_bright").is_none());
    assert_eq!(registry.verified_ids().len(), 1);
}
