use super::{
    ConditionEvalContext, ConditionGroupMode, LaneClockConfig, LaneCursorState, LaneSpec,
    PlayDirection, RatchetConfig, RatchetSlopeCurve, RatchetTimingCurve, SequencerPatternSpec,
    SequencerSpecError, SplitMix64Rng, StepResolution, StepSpec, TrigCondition,
    advance_lane_cursor, apply_rotation, build_euclidean_pattern,
    build_four_on_floor_ratchet_preset, build_poly_euclidean_probability_preset,
    compute_swing_offset_ticks, decode_pattern_text, encode_pattern_text, evaluate_condition_set,
    evaluate_single_condition, expand_ratchet_hits, format_diagnostic_report_zh,
    run_pattern_simulation,
};
use std::collections::BTreeMap;

#[test]
fn step_resolution_ticks_match_ppq_960() {
    assert_eq!(StepResolution::Quarter.step_ticks(960).ok(), Some(960));
    assert_eq!(StepResolution::Eighth.step_ticks(960).ok(), Some(480));
    assert_eq!(
        StepResolution::EighthTriplet.step_ticks(960).ok(),
        Some(320)
    );
    assert_eq!(StepResolution::Sixteenth.step_ticks(960).ok(), Some(240));
    assert_eq!(
        StepResolution::SixteenthTriplet.step_ticks(960).ok(),
        Some(160)
    );
    assert_eq!(StepResolution::ThirtySecond.step_ticks(960).ok(), Some(120));
    assert_eq!(
        StepResolution::ThirtySecondTriplet.step_ticks(960).ok(),
        Some(80)
    );
    assert_eq!(StepResolution::SixtyFourth.step_ticks(960).ok(), Some(60));
    assert!(StepResolution::Sixteenth.step_ticks(0).is_err());
}

#[test]
fn play_directions_follow_expected_sequence() {
    let mut fwd_clock = LaneClockConfig {
        length_steps: 4,
        direction: PlayDirection::Forward,
        ..LaneClockConfig::default()
    };
    let mut fwd_cur = LaneCursorState::new(&fwd_clock);
    let seq_fwd: Vec<u8> = (0..6)
        .map(|_| advance_lane_cursor(&mut fwd_cur, &fwd_clock, 7, 1))
        .collect();
    assert_eq!(seq_fwd, vec![0, 1, 2, 3, 0, 1]);
    assert_eq!(fwd_cur.cycle_index, 2);

    fwd_clock.direction = PlayDirection::Backward;
    let mut bwd_cur = LaneCursorState::new(&fwd_clock);
    let seq_bwd: Vec<u8> = (0..6)
        .map(|_| advance_lane_cursor(&mut bwd_cur, &fwd_clock, 7, 1))
        .collect();
    assert_eq!(seq_bwd, vec![3, 2, 1, 0, 3, 2]);

    fwd_clock.direction = PlayDirection::PingPongInclusive;
    let mut ppi_cur = LaneCursorState::new(&fwd_clock);
    let seq_ppi: Vec<u8> = (0..8)
        .map(|_| advance_lane_cursor(&mut ppi_cur, &fwd_clock, 7, 1))
        .collect();
    assert_eq!(seq_ppi, vec![0, 1, 2, 3, 3, 2, 1, 0]);

    fwd_clock.direction = PlayDirection::PingPongExclusive;
    let mut ppe_cur = LaneCursorState::new(&fwd_clock);
    let seq_ppe: Vec<u8> = (0..8)
        .map(|_| advance_lane_cursor(&mut ppe_cur, &fwd_clock, 7, 1))
        .collect();
    assert_eq!(seq_ppe, vec![0, 1, 2, 3, 2, 1, 0, 1]);

    assert_eq!(apply_rotation(0, 8, -1), 7);
    assert_eq!(apply_rotation(6, 8, 3), 1);
}

#[test]
fn random_walk_and_brownian_are_deterministic() {
    let clock_rw = LaneClockConfig {
        length_steps: 12,
        direction: PlayDirection::RandomWalk,
        ..LaneClockConfig::default()
    };
    let mut c1 = LaneCursorState::new(&clock_rw);
    let mut c2 = LaneCursorState::new(&clock_rw);
    let s1: Vec<u8> = (0..24)
        .map(|_| advance_lane_cursor(&mut c1, &clock_rw, 999, 3))
        .collect();
    let s2: Vec<u8> = (0..24)
        .map(|_| advance_lane_cursor(&mut c2, &clock_rw, 999, 3))
        .collect();
    assert_eq!(s1, s2);
    assert!(s1.iter().all(|v| *v < 12));

    let clock_bd = LaneClockConfig {
        length_steps: 8,
        direction: PlayDirection::BrownianDrift,
        ..LaneClockConfig::default()
    };
    let mut b1 = LaneCursorState::new(&clock_bd);
    let mut b2 = LaneCursorState::new(&clock_bd);
    let r1: Vec<u8> = (0..16)
        .map(|_| advance_lane_cursor(&mut b1, &clock_bd, 2027, 5))
        .collect();
    let r2: Vec<u8> = (0..16)
        .map(|_| advance_lane_cursor(&mut b2, &clock_bd, 2027, 5))
        .collect();
    assert_eq!(r1, r2);
}

#[test]
fn splitmix64_rng_reproduces_identical_streams() {
    let mut a = SplitMix64Rng::from_context(12345, 2, 3, 7, 11);
    let mut b = SplitMix64Rng::from_context(12345, 2, 3, 7, 11);
    let mut c = SplitMix64Rng::from_context(12346, 2, 3, 7, 11);
    assert_eq!(a.next_u64(), b.next_u64());
    assert_eq!(a.next_permille(), b.next_permille());
    assert_eq!(a.next_signed_range(12), b.next_signed_range(12));
    assert_ne!(
        SplitMix64Rng::from_context(12345, 2, 3, 7, 11).next_u64(),
        c.next_u64()
    );
}

#[test]
fn ratio_and_state_trig_conditions_work() {
    let mut nei = BTreeMap::new();
    nei.insert(1_u32, true);
    nei.insert(2_u32, false);

    let mk = |cycle: u32, prev: bool, fill: bool| ConditionEvalContext {
        master_seed: 77,
        lane_id: 4,
        cycle_index: cycle,
        step_index: 2,
        prev_step_fired: prev,
        neighbor_fired_map: nei.clone(),
        fill_active: fill,
    };

    assert!(
        evaluate_single_condition(
            TrigCondition::Ratio {
                hit_on: 1,
                cycle_len: 2
            },
            &mk(1, false, false),
            1
        )
        .fired
    );
    assert!(
        !evaluate_single_condition(
            TrigCondition::Ratio {
                hit_on: 1,
                cycle_len: 2
            },
            &mk(2, false, false),
            1
        )
        .fired
    );
    assert!(
        evaluate_single_condition(
            TrigCondition::Ratio {
                hit_on: 1,
                cycle_len: 2
            },
            &mk(3, false, false),
            1
        )
        .fired
    );
    assert!(
        evaluate_single_condition(
            TrigCondition::NotRatio {
                hit_on: 2,
                cycle_len: 4
            },
            &mk(1, false, false),
            1
        )
        .fired
    );
    assert!(
        !evaluate_single_condition(
            TrigCondition::NotRatio {
                hit_on: 2,
                cycle_len: 4
            },
            &mk(2, false, false),
            1
        )
        .fired
    );
    assert!(evaluate_single_condition(TrigCondition::FirstLoopOnly, &mk(1, false, false), 1).fired);
    assert!(
        !evaluate_single_condition(TrigCondition::FirstLoopOnly, &mk(2, false, false), 1).fired
    );
    assert!(evaluate_single_condition(TrigCondition::NotFirstLoop, &mk(2, false, false), 1).fired);
    assert!(evaluate_single_condition(TrigCondition::PreviousFired, &mk(1, true, false), 1).fired);
    assert!(
        evaluate_single_condition(TrigCondition::NotPreviousFired, &mk(1, false, false), 1).fired
    );
    assert!(
        evaluate_single_condition(
            TrigCondition::NeighborFired {
                neighbor_lane_id: 1
            },
            &mk(1, false, false),
            1
        )
        .fired
    );
    assert!(
        evaluate_single_condition(
            TrigCondition::NotNeighborFired {
                neighbor_lane_id: 2
            },
            &mk(1, false, false),
            1
        )
        .fired
    );
    assert!(evaluate_single_condition(TrigCondition::FillModeOnly, &mk(1, false, true), 1).fired);
    assert!(evaluate_single_condition(TrigCondition::NotFillMode, &mk(1, false, false), 1).fired);
}

#[test]
fn compound_condition_group_modes_and_probability_override() {
    let ctx = ConditionEvalContext {
        master_seed: 55,
        lane_id: 1,
        cycle_index: 1,
        step_index: 0,
        prev_step_fired: true,
        neighbor_fired_map: BTreeMap::new(),
        fill_active: false,
    };

    let all_fail = evaluate_condition_set(
        TrigCondition::FirstLoopOnly,
        &[TrigCondition::FillModeOnly],
        ConditionGroupMode::All,
        None,
        &ctx,
    );
    assert!(!all_fail.fired);
    assert!(all_fail.skipped_by_condition);

    let any_pass = evaluate_condition_set(
        TrigCondition::FirstLoopOnly,
        &[TrigCondition::FillModeOnly],
        ConditionGroupMode::Any,
        None,
        &ctx,
    );
    assert!(any_pass.fired);

    let xor_pass = evaluate_condition_set(
        TrigCondition::FirstLoopOnly,
        &[TrigCondition::FillModeOnly],
        ConditionGroupMode::Xor,
        None,
        &ctx,
    );
    assert!(xor_pass.fired);

    let blocked_prob = evaluate_condition_set(
        TrigCondition::Always,
        &[],
        ConditionGroupMode::All,
        Some(0),
        &ctx,
    );
    assert!(!blocked_prob.fired);
    assert!(blocked_prob.skipped_by_probability);
}

#[test]
fn ratchet_expansion_supports_slopes_timings_and_pitch_steps() {
    let cfg_up = RatchetConfig {
        subdivisions: 4,
        velocity_slope: RatchetSlopeCurve::LinearRampUp,
        end_velocity_ratio_permille: 1200,
        gate_ratio_permille: 700,
        timing_curve: RatchetTimingCurve::Even,
        timing_skew_permille: 500,
        pitch_step_semitones: 2,
        sub_probability_permille: 1000,
        preserve_first_hit: true,
    };
    let hits = expand_ratchet_hits(&cfg_up, 60, 80, 480, 240, 10, 1, 1, 0);
    assert_eq!(hits.len(), 4);
    assert_eq!(hits[0].start_tick, 480);
    assert_eq!(hits[1].start_tick, 540);
    assert_eq!(hits[2].start_tick, 600);
    assert_eq!(hits[3].start_tick, 660);
    assert!(hits[3].velocity > hits[0].velocity);
    assert_eq!(hits[0].note, 60);
    assert_eq!(hits[3].note, 66);

    let cfg_accel = RatchetConfig {
        subdivisions: 4,
        velocity_slope: RatchetSlopeCurve::LinearRampDown,
        end_velocity_ratio_permille: 400,
        gate_ratio_permille: 600,
        timing_curve: RatchetTimingCurve::Accelerando,
        timing_skew_permille: 750,
        pitch_step_semitones: 0,
        sub_probability_permille: 1000,
        preserve_first_hit: true,
    };
    let accel_hits = expand_ratchet_hits(&cfg_accel, 42, 100, 0, 240, 10, 1, 1, 0);
    assert_eq!(accel_hits.len(), 4);
    let gap_first = accel_hits[1].start_tick - accel_hits[0].start_tick;
    let gap_last = 240 - accel_hits[3].start_tick;
    assert!(gap_first > gap_last);
    assert!(accel_hits[0].velocity > accel_hits[3].velocity);
}

#[test]
fn ratchet_sub_probability_preserves_first_hit_when_configured() {
    let cfg = RatchetConfig {
        subdivisions: 6,
        velocity_slope: RatchetSlopeCurve::AlternatingAccent,
        end_velocity_ratio_permille: 500,
        gate_ratio_permille: 750,
        timing_curve: RatchetTimingCurve::SwingPaired,
        timing_skew_permille: 600,
        pitch_step_semitones: 0,
        sub_probability_permille: 0,
        preserve_first_hit: true,
    };
    let hits = expand_ratchet_hits(&cfg, 42, 100, 0, 240, 10, 1, 1, 0);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].ratchet_index, 0);
}

#[test]
fn swing_offset_applies_only_to_odd_steps() {
    assert_eq!(compute_swing_offset_ticks(0, 240, 600), 0);
    assert_eq!(compute_swing_offset_ticks(1, 240, 500), 0);
    assert_eq!(compute_swing_offset_ticks(1, 240, 600), 48);
    assert_eq!(compute_swing_offset_ticks(2, 240, 600), 0);
}

#[test]
fn euclidean_pattern_generates_expected_pulses() {
    let set = build_euclidean_pattern(16, 4, 0).ok();
    assert_eq!(set.as_ref().map(|s| s.len()), Some(4));
    let empty = build_euclidean_pattern(8, 0, 0).ok();
    assert_eq!(empty.as_ref().map(|s| s.len()), Some(0));
    assert!(matches!(
        build_euclidean_pattern(8, 9, 0),
        Err(SequencerSpecError::InvalidEuclideanArgs { .. })
    ));
}

#[test]
fn preset_simulation_is_deterministic_and_reports_chinese_diagnostics() {
    let preset = build_four_on_floor_ratchet_preset();
    let r1 = run_pattern_simulation(&preset, 4, false).ok();
    let r2 = run_pattern_simulation(&preset, 4, false).ok();
    let r1 = r1.as_ref();
    let r2 = r2.as_ref();
    assert!(r1.is_some());
    assert!(r2.is_some());
    if let (Some(a), Some(b)) = (r1, r2) {
        assert_eq!(a.fingerprint_fnv64, b.fingerprint_fnv64);
        assert_eq!(a.events, b.events);
        assert!(a.ratchet_subhits_emitted > 0);
        let diag = format_diagnostic_report_zh(&preset, a);
        assert!(diag.contains("步进音序器诊断报告"));
        assert!(diag.contains("确定性指纹"));
    }
}

#[test]
fn polymetric_preset_computes_lcm_and_respects_neighbor_condition() {
    let preset = build_poly_euclidean_probability_preset();
    assert_eq!(preset.polymetric_lcm_steps(), 336);
    let report = run_pattern_simulation(&preset, 2, false);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert!(!r.events.is_empty());
        assert_eq!(r.total_ticks, 7680);
    }
}

#[test]
fn text_codec_round_trips_losslessly() {
    let original = build_four_on_floor_ratchet_preset();
    let encoded = encode_pattern_text(&original);
    assert!(encoded.is_ok());
    if let Ok(text) = encoded {
        let decoded = decode_pattern_text(&text);
        assert!(decoded.is_ok());
        if let Ok(round_trip) = decoded {
            assert_eq!(original, round_trip);
        }
    }
}

#[test]
fn validation_rejects_invalid_inputs_with_chinese_errors() {
    let mut bad = SequencerPatternSpec::new(1, "异常测试");
    let mut lane = LaneSpec::new(1, "测试轨", 9, 36);
    let mut step = StepSpec::new(0);
    step.condition = TrigCondition::Ratio {
        hit_on: 5,
        cycle_len: 3,
    };
    lane.steps.insert(0, step);
    bad.lanes.insert(1, lane);
    let err = bad.validate().err();
    assert!(err.is_some());
    if let Some(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("条件循环比例无效"));
    }

    let mut missing_nei = SequencerPatternSpec::new(2, "邻轨缺失");
    let mut l2 = LaneSpec::new(1, "主轨", 9, 36);
    let mut s2 = StepSpec::new(0);
    s2.condition = TrigCondition::NeighborFired {
        neighbor_lane_id: 99,
    };
    l2.steps.insert(0, s2);
    missing_nei.lanes.insert(1, l2);
    let err2 = missing_nei.validate().err();
    assert!(matches!(
        err2,
        Some(SequencerSpecError::MissingNeighborLane {
            lane_id: 1,
            neighbor_lane_id: 99
        })
    ));
}
