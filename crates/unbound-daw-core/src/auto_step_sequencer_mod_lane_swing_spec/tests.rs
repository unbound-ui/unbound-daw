use super::{
    ClockDivision, GlideCurve, GlideSpec, LaneRuntimeState, ModLaneError, ModLaneSpec,
    ModTargetBinding, ModulationMatrixSpec, PlayDirection, StepCell, StepMode, SwingSpec,
};
use std::collections::BTreeMap;

fn approx_eq(a: f64, b: f64, eps: f64) -> bool {
    (a - b).abs() <= eps
}

fn make_cells(values: &[f64]) -> Result<Vec<StepCell>, ModLaneError> {
    let mut cells = Vec::with_capacity(values.len());
    for (idx, val) in values.iter().enumerate() {
        cells.push(StepCell::new(idx, *val, StepMode::Trigger, 1.0, 1, None)?);
    }
    Ok(cells)
}

#[test]
fn test_forward_and_backward_step_order() -> Result<(), ModLaneError> {
    let cells = make_cells(&[0.1, 0.4, 0.7, 1.0])?;
    let div = ClockDivision::new(1, 16)?;
    let forward_lane = ModLaneSpec::new(
        "fwd",
        cells.clone(),
        div,
        PlayDirection::Forward,
        SwingSpec::straight(),
        GlideSpec::instant(),
        42,
    )?;
    let backward_lane = ModLaneSpec::new(
        "bwd",
        cells,
        div,
        PlayDirection::Backward,
        SwingSpec::straight(),
        GlideSpec::instant(),
        42,
    )?;

    let mut matrix = ModulationMatrixSpec::new(120.0)?;
    matrix.add_lane(forward_lane)?;
    matrix.add_lane(backward_lane)?;

    let fwd_indices: Vec<usize> = matrix
        .simulate_ticks("fwd", 6)?
        .into_iter()
        .map(|ev| ev.step_index)
        .collect();
    assert_eq!(fwd_indices, vec![0, 1, 2, 3, 0, 1]);

    let bwd_indices: Vec<usize> = matrix
        .simulate_ticks("bwd", 6)?
        .into_iter()
        .map(|ev| ev.step_index)
        .collect();
    assert_eq!(bwd_indices, vec![3, 2, 1, 0, 3, 2]);
    Ok(())
}

#[test]
fn test_pendulum_direction_bounce_and_single_step() -> Result<(), ModLaneError> {
    let div = ClockDivision::new(1, 8)?;
    let cells = make_cells(&[0.0, 0.25, 0.5, 1.0])?;
    let lane = ModLaneSpec::new(
        "pendulum",
        cells,
        div,
        PlayDirection::Pendulum,
        SwingSpec::straight(),
        GlideSpec::instant(),
        7,
    )?;
    let mut state = LaneRuntimeState::new(&lane);
    let mut indices = Vec::new();
    for _ in 0..9 {
        let events = state.advance_step(&lane, 120.0)?;
        indices.push(events[0].step_index);
    }
    assert_eq!(indices, vec![0, 1, 2, 3, 2, 1, 0, 1, 2]);

    let single_lane = ModLaneSpec::new(
        "single",
        make_cells(&[0.5])?,
        div,
        PlayDirection::Pendulum,
        SwingSpec::straight(),
        GlideSpec::instant(),
        0,
    )?;
    let mut single_state = LaneRuntimeState::new(&single_lane);
    for _ in 0..4 {
        let events = single_state.advance_step(&single_lane, 120.0)?;
        assert_eq!(events[0].step_index, 0);
    }
    Ok(())
}

#[test]
fn test_deterministic_probability_and_seed_reproducibility() -> Result<(), ModLaneError> {
    let div = ClockDivision::new(1, 16)?;
    let mut cells = Vec::new();
    for idx in 0..8 {
        cells.push(StepCell::new(
            idx,
            (idx as f64 + 1.0) / 8.0,
            StepMode::Trigger,
            0.5,
            1,
            None,
        )?);
    }
    let lane_a = ModLaneSpec::new(
        "rand_a",
        cells.clone(),
        div,
        PlayDirection::RandomSeeded,
        SwingSpec::straight(),
        GlideSpec::instant(),
        2026,
    )?;
    let lane_b = ModLaneSpec::new(
        "rand_b",
        cells,
        div,
        PlayDirection::RandomSeeded,
        SwingSpec::straight(),
        GlideSpec::instant(),
        2026,
    )?;

    let mut state_a = LaneRuntimeState::new(&lane_a);
    let mut state_b = LaneRuntimeState::new(&lane_b);
    let mut triggers_a = 0usize;

    for _ in 0..32 {
        let ev_a = state_a.advance_step(&lane_a, 128.0)?;
        let ev_b = state_b.advance_step(&lane_b, 128.0)?;
        assert_eq!(ev_a[0].step_index, ev_b[0].step_index);
        assert_eq!(ev_a[0].triggered, ev_b[0].triggered);
        assert!(approx_eq(
            ev_a[0].probability_roll,
            ev_b[0].probability_roll,
            1e-12
        ));
        if ev_a[0].triggered {
            triggers_a += 1;
        }
    }
    assert!(triggers_a > 0 && triggers_a < 32);
    Ok(())
}

#[test]
fn test_swing_timing_offset_and_pair_conservation() -> Result<(), ModLaneError> {
    let div = ClockDivision::new(1, 16)?;
    let step_beats = div.step_duration_beats();
    assert!(approx_eq(step_beats, 0.25, 1e-12));
    assert!(approx_eq(div.step_duration_seconds(120.0)?, 0.125, 1e-12));

    let swing_66 = SwingSpec::new(66.666_666_666_7)?;
    assert!(approx_eq(swing_66.offset_beats(0, step_beats), 0.0, 1e-12));
    let delay = swing_66.offset_beats(1, step_beats);
    assert!(approx_eq(delay, step_beats / 3.0, 1e-9));

    let (d0, d1) = swing_66.pair_duration_beats(step_beats);
    assert!(approx_eq(d0 + d1, 2.0 * step_beats, 1e-12));
    assert!(approx_eq(d0 / d1, 2.0, 1e-8));

    let swing_75 = SwingSpec::new(75.0)?;
    let lane = ModLaneSpec::new(
        "swung",
        make_cells(&[0.2, 0.8, 0.4, 0.9])?,
        div,
        PlayDirection::Forward,
        swing_75,
        GlideSpec::instant(),
        11,
    )?;
    let mut state = LaneRuntimeState::new(&lane);
    let e0 = state.advance_step(&lane, 120.0)?;
    let e1 = state.advance_step(&lane, 120.0)?;
    assert!(approx_eq(e0[0].duration_beats, 0.375, 1e-12));
    assert!(approx_eq(e1[0].start_beat, 0.375, 1e-12));
    assert!(approx_eq(e1[0].duration_beats, 0.125, 1e-12));
    assert!(approx_eq(
        e0[0].duration_seconds + e1[0].duration_seconds,
        0.25,
        1e-12
    ));
    Ok(())
}

#[test]
fn test_glide_interpolation_curves_and_step_override() -> Result<(), ModLaneError> {
    let lin = GlideSpec::new(1.0, GlideCurve::Linear)?;
    let exp = GlideSpec::new(1.0, GlideCurve::Exponential)?;
    let log = GlideSpec::new(1.0, GlideCurve::Logarithmic)?;
    let scurve = GlideSpec::new(1.0, GlideCurve::SCurve)?;

    assert!(approx_eq(lin.sample(0.0, 1.0, 0.5), 0.5, 1e-12));
    assert!(approx_eq(exp.sample(0.0, 1.0, 0.5), 0.25, 1e-12));
    assert!(approx_eq(log.sample(0.0, 1.0, 0.5), 0.75, 1e-12));
    assert!(approx_eq(scurve.sample(0.0, 1.0, 0.5), 0.5, 1e-12));
    assert!(approx_eq(scurve.sample(0.0, 1.0, 0.25), 0.15625, 1e-12));
    assert!(approx_eq(lin.sample(0.2, 0.8, 0.0), 0.2, 1e-12));
    assert!(approx_eq(lin.sample(0.2, 0.8, 2.0), 0.8, 1e-12));

    let override_glide = GlideSpec::new(0.4, GlideCurve::Exponential)?;
    let div = ClockDivision::new(1, 4)?;
    let mut lane = ModLaneSpec::new(
        "glide_lane",
        make_cells(&[0.0, 1.0])?,
        div,
        PlayDirection::Forward,
        SwingSpec::straight(),
        lin,
        5,
    )?;
    lane.set_step(
        1,
        StepCell::new(1, 1.0, StepMode::Trigger, 1.0, 1, Some(override_glide))?,
    )?;

    let mut state = LaneRuntimeState::new(&lane);
    let _first = state.advance_step(&lane, 120.0)?;
    let second = state.advance_step(&lane, 120.0)?;
    assert_eq!(second[0].effective_glide, override_glide);
    assert!(approx_eq(second[0].sample_value(0.2), 0.25, 1e-12));
    assert!(approx_eq(second[0].sample_value(0.4), 1.0, 1e-12));
    Ok(())
}

#[test]
fn test_ratchet_subdivision_and_hold_skip_modes() -> Result<(), ModLaneError> {
    let div = ClockDivision::new(1, 8)?;
    let cells = vec![
        StepCell::new(0, 0.6, StepMode::Trigger, 1.0, 4, None)?,
        StepCell::new(1, 0.9, StepMode::Hold, 1.0, 1, None)?,
        StepCell::new(2, 0.1, StepMode::Skip, 1.0, 1, None)?,
    ];
    let lane = ModLaneSpec::new(
        "modes",
        cells,
        div,
        PlayDirection::Forward,
        SwingSpec::straight(),
        GlideSpec::instant(),
        3,
    )?;
    assert_eq!(lane.active_step_count(), 2);

    let mut state = LaneRuntimeState::new(&lane);
    let ratchet_events = state.advance_step(&lane, 120.0)?;
    assert_eq!(ratchet_events.len(), 4);
    for (idx, ev) in ratchet_events.iter().enumerate() {
        assert_eq!(ev.ratchet_index as usize, idx);
        assert_eq!(ev.ratchet_total, 4);
        assert!(ev.triggered);
        assert!(approx_eq(ev.duration_beats, 0.125, 1e-12));
        assert!(approx_eq(ev.value, 0.6, 1e-12));
    }

    let hold_events = state.advance_step(&lane, 120.0)?;
    assert_eq!(hold_events[0].mode, StepMode::Hold);
    assert!(!hold_events[0].triggered);
    assert!(approx_eq(hold_events[0].value, 0.6, 1e-12));
    assert!(approx_eq(hold_events[0].sample_value(0.05), 0.6, 1e-12));

    let skip_events = state.advance_step(&lane, 120.0)?;
    assert_eq!(skip_events[0].mode, StepMode::Skip);
    assert!(!skip_events[0].triggered);
    assert!(approx_eq(skip_events[0].value, 0.6, 1e-12));
    Ok(())
}

#[test]
fn test_polyrhythmic_multi_lane_and_target_aggregation() -> Result<(), ModLaneError> {
    let mut lane_3 = ModLaneSpec::new(
        "lane_3",
        make_cells(&[0.5, 1.0, 0.0])?,
        ClockDivision::new(1, 8)?,
        PlayDirection::Forward,
        SwingSpec::straight(),
        GlideSpec::instant(),
        1,
    )?;
    lane_3.bind_target(ModTargetBinding::new(
        "filter_cutoff",
        0.5,
        false,
        -1.0,
        1.0,
    )?)?;
    lane_3.bind_target(ModTargetBinding::new("temp_target", 1.0, false, 0.0, 1.0)?)?;
    let removed = lane_3.unbind_target("temp_target")?;
    assert_eq!(removed.target_id, "temp_target");

    let mut lane_5 = ModLaneSpec::new(
        "lane_5",
        make_cells(&[0.0, 0.25, 0.5, 0.75, 1.0])?,
        ClockDivision::new(1, 16)?,
        PlayDirection::Forward,
        SwingSpec::straight(),
        GlideSpec::instant(),
        2,
    )?;
    lane_5.bind_target(ModTargetBinding::new(
        "filter_cutoff",
        0.4,
        true,
        -1.0,
        1.0,
    )?)?;

    let mut matrix = ModulationMatrixSpec::new(120.0)?;
    matrix.add_lane(lane_3)?;
    matrix.add_lane(lane_5)?;

    let poly = matrix.simulate_all_polyrhythmic(2.0)?;
    assert_eq!(poly["lane_3"].len(), 4);
    assert_eq!(poly["lane_5"].len(), 8);

    let mut values = BTreeMap::new();
    values.insert("lane_3".to_string(), 0.8);
    values.insert("lane_5".to_string(), 0.25);
    let agg = matrix.aggregate_target_outputs(&values)?;
    assert!(approx_eq(agg["filter_cutoff"], 0.4 - 0.2, 1e-12));

    let summary = matrix.summary_report();
    assert_eq!(summary.lane_count, 2);
    assert_eq!(summary.total_steps, 8);
    assert_eq!(summary.active_steps, 8);
    assert!(summary.unique_targets.contains("filter_cutoff"));
    assert!(approx_eq(summary.cycle_beats_by_lane["lane_3"], 1.5, 1e-12));
    assert!(approx_eq(
        summary.cycle_beats_by_lane["lane_5"],
        1.25,
        1e-12
    ));

    let dropped = matrix.remove_lane("lane_5")?;
    assert_eq!(dropped.lane_id, "lane_5");
    assert_eq!(matrix.summary_report().lane_count, 1);
    Ok(())
}

#[test]
fn test_validation_errors_are_simplified_chinese() {
    let err_len = ModLaneSpec::new(
        "empty",
        vec![],
        ClockDivision {
            numerator: 1,
            denominator: 16,
        },
        PlayDirection::Forward,
        SwingSpec::straight(),
        GlideSpec::instant(),
        0,
    );
    assert!(err_len.is_err());
    if let Err(e) = err_len {
        assert!(e.to_string().contains("步进通道长度无效"));
    }

    if let Err(e) = ClockDivision::new(0, 16) {
        assert!(e.to_string().contains("时钟分频无效"));
    } else {
        assert!(false);
    }

    if let Err(e) = SwingSpec::new(80.0) {
        assert!(e.to_string().contains("摇摆比例无效"));
    } else {
        assert!(false);
    }

    if let Err(e) = StepCell::new(2, 0.5, StepMode::Trigger, 1.5, 1, None) {
        assert!(e.to_string().contains("触发概率无效"));
    } else {
        assert!(false);
    }

    if let Err(e) = StepCell::new(1, 0.5, StepMode::Trigger, 0.5, 9, None) {
        assert!(e.to_string().contains("棘轮重复次数无效"));
    } else {
        assert!(false);
    }

    if let Err(e) = StepCell::new(0, f64::NAN, StepMode::Trigger, 0.5, 1, None) {
        assert!(e.to_string().contains("非有限数值"));
    } else {
        assert!(false);
    }

    if let Err(e) = GlideSpec::new(-1.0, GlideCurve::Linear) {
        assert!(e.to_string().contains("斜坡平滑时长无效"));
    } else {
        assert!(false);
    }

    if let Err(e) = ModulationMatrixSpec::new(10.0) {
        assert!(e.to_string().contains("速度 BPM 无效"));
    } else {
        assert!(false);
    }

    if let Err(e) = ModTargetBinding::new("t", 3.0, false, 0.0, 1.0) {
        assert!(e.to_string().contains("目标调制权重无效"));
    } else {
        assert!(false);
    }
}
