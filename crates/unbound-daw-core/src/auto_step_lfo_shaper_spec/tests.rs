use super::{
    LfoNode, LfoRunState, PlaybackMode, RateMode, SegmentCurve, SmoothingSpec, StepLfoError,
    StepLfoShaper, StepLfoShaperSpec, SwingSpec, apply_curve, default_saw_nodes,
    default_step_gate_nodes, default_triangle_nodes,
};

fn approx_eq(actual: f64, target: f64, tol: f64) -> bool {
    (actual - target).abs() <= tol
}

#[test]
fn curve_shapes_match_target_properties() {
    let lin = match apply_curve(SegmentCurve::Linear, 0.25) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "线性曲线求值失败: {err}");
            return;
        }
    };
    assert!(approx_eq(lin, 0.25, 1e-9));

    let exp_pos = match apply_curve(SegmentCurve::Exponential { tension: 4.0 }, 0.5) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "正张力指数曲线求值失败: {err}");
            return;
        }
    };
    assert!(exp_pos < 0.5);

    let exp_neg = match apply_curve(SegmentCurve::Exponential { tension: -4.0 }, 0.5) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "负张力指数曲线求值失败: {err}");
            return;
        }
    };
    assert!(exp_neg > 0.5);

    let step_mid = match apply_curve(SegmentCurve::Step, 0.99) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "阶梯曲线中段求值失败: {err}");
            return;
        }
    };
    let step_end = match apply_curve(SegmentCurve::Step, 1.0) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "阶梯曲线终点求值失败: {err}");
            return;
        }
    };
    assert!(approx_eq(step_mid, 0.0, 1e-9));
    assert!(approx_eq(step_end, 1.0, 1e-9));

    let s_mid = match apply_curve(SegmentCurve::SCurve { sharpness: 2.0 }, 0.5) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "S 曲线中点求值失败: {err}");
            return;
        }
    };
    assert!(approx_eq(s_mid, 0.5, 1e-9));
}

#[test]
fn rate_mode_switching_preserves_frequency() {
    let beat_mode = RateMode::BeatSync {
        bpm: 120.0,
        beats_per_cycle: 0.5,
    };
    let hz_before = match beat_mode.effective_hz() {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "节拍同步频率计算失败: {err}");
            return;
        }
    };
    assert!(approx_eq(hz_before, 4.0, 1e-9));

    let free_mode = match beat_mode.switch_to_free_hz() {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "切换自由频率失败: {err}");
            return;
        }
    };
    let hz_after = match free_mode.effective_hz() {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "自由频率计算失败: {err}");
            return;
        }
    };
    assert!(approx_eq(hz_after, 4.0, 1e-9));

    let back_to_sync = match free_mode.switch_to_beat_sync(120.0) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "切回节拍同步失败: {err}");
            return;
        }
    };
    match back_to_sync {
        RateMode::BeatSync {
            bpm,
            beats_per_cycle,
        } => {
            assert!(approx_eq(bpm, 120.0, 1e-9));
            assert!(approx_eq(beats_per_cycle, 0.5, 1e-9));
        }
        RateMode::FreeHz { .. } => assert!(false, "切回后仍为自由频率模式"),
    }
}

#[test]
fn swing_offsets_midpoints_monotonically() {
    let swing = match SwingSpec::new(0.8, 4) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "摇摆规范构建失败: {err}");
            return;
        }
    };
    let neutral = SwingSpec::disabled();
    assert!(approx_eq(neutral.apply_phase(0.25), 0.25, 1e-9));
    assert!(swing.apply_phase(0.25) < 0.25);

    let mut prev = -1.0;
    for step in 0..100 {
        let p = step as f64 / 100.0;
        let warped = swing.apply_phase(p);
        assert!(warped >= prev);
        prev = warped;
    }
}

#[test]
fn editable_nodes_and_validation_rules() {
    let mut spec = match StepLfoShaperSpec::new(
        default_saw_nodes(),
        RateMode::FreeHz { hz: 2.0 },
        SwingSpec::disabled(),
        SmoothingSpec::disabled(),
        PlaybackMode::Loop,
    ) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "规范构建失败: {err}");
            return;
        }
    };

    let inserted_idx = match spec.insert_node(LfoNode {
        phase: 0.4,
        value: 0.2,
        curve: SegmentCurve::SCurve { sharpness: 1.5 },
    }) {
        Ok(idx) => idx,
        Err(err) => {
            assert!(false, "插入节点失败: {err}");
            return;
        }
    };
    assert_eq!(inserted_idx, 1);
    assert_eq!(spec.nodes().len(), 3);

    assert!(
        spec.update_node(1, 0.5, SegmentCurve::Exponential { tension: 2.0 })
            .is_ok()
    );
    assert!(spec.move_node_phase(1, 0.6).is_ok());
    assert!(approx_eq(spec.nodes()[1].phase, 0.6, 1e-9));

    let err_boundary = spec.remove_node(0);
    assert!(matches!(
        err_boundary,
        Err(StepLfoError::CannotRemoveBoundaryNode { index: 0 })
    ));

    let err_dup = spec.insert_node(LfoNode {
        phase: 0.6,
        value: 0.0,
        curve: SegmentCurve::Linear,
    });
    assert!(matches!(
        err_dup,
        Err(StepLfoError::DuplicateNodePhase { .. })
    ));

    assert!(spec.remove_node(1).is_ok());
    assert_eq!(spec.nodes().len(), 2);

    let err_bad_hz = spec.set_rate_mode(RateMode::FreeHz { hz: 0.0 });
    assert!(matches!(
        err_bad_hz,
        Err(StepLfoError::InvalidFreeHz { .. })
    ));
    assert!(
        err_bad_hz
            .err()
            .is_some_and(|e| e.message_zh().contains("自由频率非法"))
    );
}

#[test]
fn loop_state_machine_and_smoothing() {
    let smoothing = match SmoothingSpec::new(10.0) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "平滑规范构建失败: {err}");
            return;
        }
    };
    let spec = match StepLfoShaperSpec::new(
        default_triangle_nodes(),
        RateMode::FreeHz { hz: 2.0 },
        SwingSpec::disabled(),
        smoothing,
        PlaybackMode::Loop,
    ) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "规范构建失败: {err}");
            return;
        }
    };
    let mut shaper = match StepLfoShaper::new(spec) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "振荡器初始化失败: {err}");
            return;
        }
    };
    assert_eq!(shaper.state(), LfoRunState::Idle);
    shaper.trigger();
    assert_eq!(shaper.state(), LfoRunState::Running);

    let v1 = match shaper.advance(0.25) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "推进相位失败: {err}");
            return;
        }
    };
    assert!(approx_eq(shaper.phase(), 0.5, 1e-9));
    assert!(v1 > -1.0 && v1 < 1.0);

    let _ = shaper.advance(0.5);
    assert_eq!(shaper.cycle_count(), 1);
    shaper.stop();
    assert_eq!(shaper.state(), LfoRunState::Idle);
}

#[test]
fn oneshot_finishes_and_retrigger_resets_phase() {
    let oneshot_spec = match StepLfoShaperSpec::new(
        default_saw_nodes(),
        RateMode::FreeHz { hz: 2.0 },
        SwingSpec::disabled(),
        SmoothingSpec::disabled(),
        PlaybackMode::OneShot,
    ) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "单次规范构建失败: {err}");
            return;
        }
    };
    let mut oneshot = match StepLfoShaper::new(oneshot_spec) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "单次振荡器初始化失败: {err}");
            return;
        }
    };
    oneshot.trigger();
    let end_val = match oneshot.advance(1.0) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "单次推进失败: {err}");
            return;
        }
    };
    assert_eq!(oneshot.state(), LfoRunState::Finished);
    assert!(approx_eq(oneshot.phase(), 1.0, 1e-9));
    assert!(approx_eq(end_val, -1.0, 1e-9));

    let retrigger_spec = match StepLfoShaperSpec::new(
        default_triangle_nodes(),
        RateMode::FreeHz { hz: 2.0 },
        SwingSpec::disabled(),
        SmoothingSpec::disabled(),
        PlaybackMode::Retrigger,
    ) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "重触发规范构建失败: {err}");
            return;
        }
    };
    let mut retrigger = match StepLfoShaper::new(retrigger_spec) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "重触发振荡器初始化失败: {err}");
            return;
        }
    };
    retrigger.trigger();
    let _ = retrigger.advance(0.25);
    assert!(approx_eq(retrigger.phase(), 0.5, 1e-9));
    retrigger.trigger();
    assert!(approx_eq(retrigger.phase(), 0.0, 1e-9));
    assert_eq!(retrigger.state(), LfoRunState::Running);
}

#[test]
fn deterministic_fingerprint_and_step_gate_block() {
    let spec_a = match StepLfoShaperSpec::new(
        default_step_gate_nodes(),
        RateMode::BeatSync {
            bpm: 120.0,
            beats_per_cycle: 1.0,
        },
        SwingSpec::disabled(),
        SmoothingSpec::disabled(),
        PlaybackMode::Loop,
    ) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "规范 A 构建失败: {err}");
            return;
        }
    };
    let spec_b = spec_a.clone();
    assert_eq!(spec_a.fingerprint_fnv1a64(), spec_b.fingerprint_fnv1a64());

    let mut shaper = match StepLfoShaper::new(spec_a) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "振荡器初始化失败: {err}");
            return;
        }
    };
    shaper.trigger();
    let block = match shaper.sample_block(16.0, 8) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "块采样失败: {err}");
            return;
        }
    };
    assert_eq!(block.len(), 8);
    assert!(approx_eq(block[0], 1.0, 1e-9));
    assert!(approx_eq(block[4], -1.0, 1e-9));
}
