use super::*;

#[test]
fn ratchet_even_subdivision_preserves_total_span() {
    let mut step = StepSpec::new(0, 36, 100, 240);
    step.ratchet.count = 4;
    step.ratchet.gate_pct = 100;
    step.ratchet.timing_curve = RatchetTimingCurve::Even;
    let events = expand_ratchet_sub_steps(&step, 960);
    assert!(events.is_ok());
    let list = events.unwrap_or_default();
    assert_eq!(list.len(), 4);
    assert_eq!(list[0].start_tick, 960);
    assert_eq!(list[0].duration_ticks, 60);
    assert_eq!(list[1].start_tick, 1020);
    assert_eq!(list[2].start_tick, 1080);
    assert_eq!(list[3].start_tick, 1140);
    assert_eq!(list[3].start_tick + list[3].duration_ticks, 1200);
}

#[test]
fn ratchet_accelerating_and_decelerating_curves() {
    let mut accel = StepSpec::new(0, 42, 96, 600);
    accel.ratchet.count = 3;
    accel.ratchet.gate_pct = 100;
    accel.ratchet.timing_curve = RatchetTimingCurve::Accelerating;
    let a_events = expand_ratchet_sub_steps(&accel, 0).unwrap_or_default();
    assert_eq!(a_events.len(), 3);
    assert!(a_events[0].duration_ticks > a_events[1].duration_ticks);
    assert!(a_events[1].duration_ticks > a_events[2].duration_ticks);

    let mut decel = accel.clone();
    decel.ratchet.timing_curve = RatchetTimingCurve::Decelerating;
    let d_events = expand_ratchet_sub_steps(&decel, 0).unwrap_or_default();
    assert_eq!(d_events.len(), 3);
    assert!(d_events[0].duration_ticks < d_events[1].duration_ticks);
    assert!(d_events[1].duration_ticks < d_events[2].duration_ticks);
}

#[test]
fn ratchet_swing_pairs_curve_applies_ratio() {
    let mut step = StepSpec::new(0, 38, 110, 400);
    step.ratchet.count = 4;
    step.ratchet.gate_pct = 100;
    step.ratchet.timing_curve = RatchetTimingCurve::SwingPairs { swing_pct: 60 };
    let events = expand_ratchet_sub_steps(&step, 0).unwrap_or_default();
    assert_eq!(events.len(), 4);
    assert_eq!(events[0].duration_ticks, 120);
    assert_eq!(events[1].duration_ticks, 80);
    assert_eq!(events[2].duration_ticks, 120);
    assert_eq!(events[3].duration_ticks, 80);
}

#[test]
fn ratchet_custom_weights_and_validation_errors() {
    let mut step = StepSpec::new(0, 40, 100, 300);
    step.ratchet.count = 3;
    step.ratchet.gate_pct = 100;
    step.ratchet.timing_curve = RatchetTimingCurve::CustomWeights;
    step.custom_weights = vec![1, 2];
    assert!(matches!(
        expand_ratchet_sub_steps(&step, 0),
        Err(RatchetSpecError::InvalidCustomWeights {
            expected: 3,
            actual: 2
        })
    ));

    step.custom_weights = vec![0, 0, 0];
    assert!(matches!(
        expand_ratchet_sub_steps(&step, 0),
        Err(RatchetSpecError::InvalidZeroWeightSum)
    ));

    step.custom_weights = vec![1, 2, 3];
    let events = expand_ratchet_sub_steps(&step, 0).unwrap_or_default();
    assert_eq!(events.len(), 3);
    assert_eq!(events[0].duration_ticks, 50);
    assert_eq!(events[1].duration_ticks, 100);
    assert_eq!(events[2].duration_ticks, 150);
}

#[test]
fn ratchet_velocity_curves_and_accent_flags() {
    let mut step = StepSpec::new(0, 36, 80, 240);
    step.ratchet.count = 4;
    step.ratchet.velocity_curve = RatchetVelocityCurve::AccentFirst {
        first_pct: 125,
        rest_pct: 60,
    };
    let first_ev = expand_ratchet_sub_steps(&step, 0).unwrap_or_default();
    assert_eq!(first_ev[0].velocity, 100);
    assert!(first_ev[0].accented);
    assert_eq!(first_ev[1].velocity, 48);
    assert!(!first_ev[1].accented);

    step.ratchet.velocity_curve = RatchetVelocityCurve::RampUp {
        start_pct: 50,
        end_pct: 150,
    };
    let ramp_ev = expand_ratchet_sub_steps(&step, 0).unwrap_or_default();
    assert!(ramp_ev[0].velocity < ramp_ev[3].velocity);

    step.ratchet.velocity_curve = RatchetVelocityCurve::Alternating {
        odd_pct: 120,
        even_pct: 50,
    };
    let alt_ev = expand_ratchet_sub_steps(&step, 0).unwrap_or_default();
    assert_eq!(alt_ev[0].velocity, alt_ev[2].velocity);
    assert_eq!(alt_ev[1].velocity, alt_ev[3].velocity);
    assert!(alt_ev[0].accented);
}

#[test]
fn ratchet_pitch_step_clamps_to_midi_bounds() {
    let mut step = StepSpec::new(0, 125, 100, 240);
    step.ratchet.count = 4;
    step.ratchet.pitch_step_semitones = 3;
    let events = expand_ratchet_sub_steps(&step, 0).unwrap_or_default();
    assert_eq!(events[0].midi_note, 125);
    assert_eq!(events[1].midi_note, 127);
    assert_eq!(events[2].midi_note, 127);
    assert_eq!(events[3].midi_note, 127);
}

#[test]
fn deterministic_probability_roll_is_reproducible() {
    let a = compute_deterministic_roll_bps(42, 7, 13, 3);
    let b = compute_deterministic_roll_bps(42, 7, 13, 3);
    let c = compute_deterministic_roll_bps(43, 7, 13, 3);
    assert_eq!(a, b);
    assert!(a < 10_000);
    assert_ne!(a, c);
}

#[test]
fn trig_conditions_cover_fill_cycle_and_prev_chain() {
    let mut pattern = PatternRatchetSpec::new(1, 8, 2027).unwrap_or_else(|_| PatternRatchetSpec {
        track_id: 1,
        ppq: 960,
        step_count: 8,
        step_duration_ticks: 240,
        seed: 2027,
        steps: BTreeMap::new(),
    });

    let mut s0 = StepSpec::new(0, 36, 100, 240);
    s0.condition = TrigCondition::CycleRatio { hit: 1, cycle: 2 };
    assert!(pattern.insert_step(s0).is_ok());

    let mut s1 = StepSpec::new(1, 38, 100, 240);
    s1.condition = TrigCondition::PrevTriggered;
    assert!(pattern.insert_step(s1).is_ok());

    let mut s2 = StepSpec::new(2, 42, 100, 240);
    s2.condition = TrigCondition::PrevNotTriggered;
    assert!(pattern.insert_step(s2).is_ok());

    let mut s3 = StepSpec::new(3, 46, 100, 240);
    s3.condition = TrigCondition::FillOnly;
    assert!(pattern.insert_step(s3).is_ok());

    let mut s4 = StepSpec::new(4, 48, 100, 240);
    s4.condition = TrigCondition::NotFill;
    assert!(pattern.insert_step(s4).is_ok());

    let loop0 = evaluate_pattern_loop(
        &pattern,
        EvalContext {
            loop_index: 0,
            fill_active: false,
            start_tick_offset: 0,
        },
    )
    .ok();
    assert!(loop0.is_some());
    if let Some(summary) = loop0 {
        assert!(summary.active_indices.contains(&0));
        assert!(summary.active_indices.contains(&1));
        assert!(!summary.active_indices.contains(&2));
        assert!(!summary.active_indices.contains(&3));
        assert!(summary.active_indices.contains(&4));
    }

    let loop1 = evaluate_pattern_loop(
        &pattern,
        EvalContext {
            loop_index: 1,
            fill_active: true,
            start_tick_offset: 0,
        },
    )
    .ok();
    assert!(loop1.is_some());
    if let Some(summary) = loop1 {
        assert!(!summary.active_indices.contains(&0));
        assert!(!summary.active_indices.contains(&1));
        assert!(summary.active_indices.contains(&2));
        assert!(summary.active_indices.contains(&3));
        assert!(!summary.active_indices.contains(&4));
    }
}

#[test]
fn multi_loop_probability_stats_track_target_rate() {
    let mut pattern =
        PatternRatchetSpec::new(5, 16, 999_999).unwrap_or_else(|_| PatternRatchetSpec {
            track_id: 5,
            ppq: 960,
            step_count: 16,
            step_duration_ticks: 240,
            seed: 999_999,
            steps: BTreeMap::new(),
        });
    let mut s = StepSpec::new(2, 42, 90, 240);
    s.condition = TrigCondition::Probability { bps: 5_000 };
    assert!(pattern.insert_step(s).is_ok());

    let report = evaluate_multi_loop_stats(&pattern, 2, 2_000, false);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.configured_bps, 5_000);
        assert_eq!(r.total_loops, 2_000);
        assert!(r.drift_bps.abs() < 400);
    }
}

#[test]
fn legacy_ppq_normalization_aligns_to_960() {
    assert_eq!(normalize_legacy_step_tick(240, 480), Ok(480));
    assert_eq!(normalize_legacy_step_tick(-120, 480), Ok(-240));
    assert_eq!(normalize_legacy_step_tick(100, 960), Ok(100));
    assert!(matches!(
        normalize_legacy_step_tick(100, 0),
        Err(RatchetSpecError::InvalidPpq { actual: 0 })
    ));
}

#[test]
fn error_messages_are_chinese_and_digest_changes_on_edit() {
    let err = RatchetSpecError::InvalidRatchetCount {
        count: 20,
        min: 1,
        max: 16,
    };
    let text = format!("{err}");
    assert!(text.contains("连击棘轮次数无效"));

    let mut pattern = PatternRatchetSpec::new(2, 4, 77).unwrap_or_else(|_| PatternRatchetSpec {
        track_id: 2,
        ppq: 960,
        step_count: 4,
        step_duration_ticks: 240,
        seed: 77,
        steps: BTreeMap::new(),
    });
    let d1 = compute_pattern_digest(&pattern);
    let mut s = StepSpec::new(1, 36, 100, 240);
    s.ratchet.count = 3;
    assert!(pattern.insert_step(s).is_ok());
    let d2 = compute_pattern_digest(&pattern);
    assert_ne!(d1.hash, d2.hash);
    assert_eq!(d2.enabled_count, 1);
    assert_eq!(d2.total_ratchet_hits, 3);
}
