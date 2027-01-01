use super::*;

#[test]
fn mode_properties_and_labels_are_consistent() {
    assert!(!AutomationMode::Off.writes_on_touch());
    assert!(!AutomationMode::Read.writes_on_touch());
    assert!(AutomationMode::Touch.writes_on_touch());
    assert!(AutomationMode::Latch.writes_on_touch());
    assert!(AutomationMode::Write.writes_on_touch());
    assert!(AutomationMode::Trim.writes_on_touch());
    assert!(!AutomationMode::LatchPreview.writes_on_touch());

    assert!(AutomationMode::Latch.holds_after_release());
    assert!(AutomationMode::Write.holds_after_release());
    assert!(AutomationMode::LatchPreview.holds_after_release());
    assert!(!AutomationMode::Touch.holds_after_release());

    assert!(AutomationMode::Write.overwrites_continuously());
    assert!(AutomationMode::Trim.is_relative_trim());
    assert!(AutomationMode::Touch.uses_return_glide());
    assert!(AutomationMode::Trim.uses_return_glide());
    assert_eq!(AutomationMode::Touch.label_zh(), "触摸");
}

#[test]
fn config_validation_rejects_invalid_inputs_in_chinese() {
    let mut cfg = AutomationConfig::default_normalized(48_000).ok();
    assert!(cfg.is_some());
    if let Some(ref mut c) = cfg {
        c.sample_rate = 0;
        let msg = c.validate().err().map(|e| e.to_string());
        assert!(msg.as_deref().is_some_and(|m| m.contains("采样率无效")));

        c.sample_rate = 48_000;
        c.return_time_ms = -1.0;
        let msg = c.validate().err().map(|e| e.to_string());
        assert!(
            msg.as_deref()
                .is_some_and(|m| m.contains("平滑回落时长无效"))
        );

        c.return_time_ms = 200.0;
        c.min_value = 1.0;
        c.max_value = 1.0;
        let msg = c.validate().err().map(|e| e.to_string());
        assert!(
            msg.as_deref()
                .is_some_and(|m| m.contains("参数取值范围无效"))
        );

        c.min_value = 0.0;
        c.trim_limit_abs = f64::NAN;
        let msg = c.validate().err().map(|e| e.to_string());
        assert!(
            msg.as_deref()
                .is_some_and(|m| m.contains("微调偏移上限无效"))
        );

        c.trim_limit_abs = 0.5;
        c.write_stop_mode_fallback = AutomationMode::Write;
        let msg = c.validate().err().map(|e| e.to_string());
        assert!(
            msg.as_deref()
                .is_some_and(|m| m.contains("覆写模式停止后的回落目标"))
        );
    }
}

#[test]
fn return_curves_evaluate_endpoints_and_monotonicity() {
    for curve in [
        ReturnCurve::Step,
        ReturnCurve::Linear,
        ReturnCurve::Exponential,
        ReturnCurve::SCurve,
    ] {
        assert!((curve.evaluate(0.0) - 0.0).abs() < 1e-6);
        assert!((curve.evaluate(1.0) - 1.0).abs() < 1e-6);
        assert!(curve.evaluate(0.5) >= curve.evaluate(0.0));
        assert!(curve.evaluate(1.0) >= curve.evaluate(0.5));
    }
    assert!((ReturnCurve::Step.evaluate(0.5) - 0.0).abs() < 1e-6);
    assert!((ReturnCurve::Linear.evaluate(0.25) - 0.25).abs() < 1e-6);
    assert!(ReturnCurve::Exponential.evaluate(0.5) > 0.5);
    assert!((ReturnCurve::SCurve.evaluate(0.5) - 0.5).abs() < 1e-6);
}

#[test]
fn touch_mode_glides_back_to_baseline_smoothly() {
    let mut cfg = match AutomationConfig::default_normalized(1_000) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "意外配置错误: {e}");
            return;
        }
    };
    cfg.return_time_ms = 200.0;
    cfg.return_curve = ReturnCurve::Linear;

    let mut lane = match AutomationLaneState::new("主推子", cfg, 0.2) {
        Ok(l) => l,
        Err(e) => {
            assert!(false, "意外轨道错误: {e}");
            return;
        }
    };
    assert!(lane.set_mode(AutomationMode::Touch).is_ok());
    assert!(
        lane.set_baseline(vec![
            AutomationPoint {
                sample: 0,
                value: 0.2
            },
            AutomationPoint {
                sample: 1_000,
                value: 0.2
            },
        ])
        .is_ok()
    );
    assert!(lane.start_transport(0).is_ok());
    assert!(lane.touch(100, 0.8).is_ok());
    assert_eq!(lane.phase(), TouchPhase::Tracking);
    assert!(lane.release(200).is_ok());
    assert_eq!(lane.phase(), TouchPhase::Returning);

    let mid = lane.advance_to(300).ok();
    assert!(mid.is_some_and(|v| (v - 0.5).abs() < 1e-6));
    assert_eq!(lane.phase(), TouchPhase::Returning);

    let end = lane.advance_to(400).ok();
    assert!(end.is_some_and(|v| (v - 0.2).abs() < 1e-6));
    assert_eq!(lane.phase(), TouchPhase::Idle);
    assert!(!lane.captured_points().is_empty());
}

#[test]
fn latch_and_write_modes_hold_and_fallback_on_stop() {
    let cfg = match AutomationConfig::default_normalized(48_000) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "意外配置错误: {e}");
            return;
        }
    };
    let mut lane = match AutomationLaneState::new("滤波器截止", cfg, 0.5) {
        Ok(l) => l,
        Err(e) => {
            assert!(false, "意外轨道错误: {e}");
            return;
        }
    };
    assert!(lane.set_mode(AutomationMode::Latch).is_ok());
    assert!(lane.start_transport(0).is_ok());
    assert!(lane.touch(100, 0.9).is_ok());
    assert!(lane.release(200).is_ok());
    assert_eq!(lane.phase(), TouchPhase::Latched);
    let held = lane.advance_to(2_000).ok();
    assert!(held.is_some_and(|v| (v - 0.9).abs() < 1e-6));

    assert!(lane.set_mode(AutomationMode::Write).is_ok());
    let summary = lane.stop_transport(3_000).ok();
    assert!(summary.is_some_and(|s| s.final_mode == AutomationMode::Touch));
    assert_eq!(lane.mode(), AutomationMode::Touch);
    assert_eq!(lane.phase(), TouchPhase::Idle);
}

#[test]
fn trim_mode_applies_relative_delta_and_returns_to_zero() {
    let mut cfg = match AutomationConfig::default_normalized(1_000) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "意外配置错误: {e}");
            return;
        }
    };
    cfg.return_time_ms = 100.0;
    cfg.return_curve = ReturnCurve::Linear;
    cfg.trim_limit_abs = 0.4;

    let mut lane = match AutomationLaneState::new("人声增益", cfg, 0.5) {
        Ok(l) => l,
        Err(e) => {
            assert!(false, "意外轨道错误: {e}");
            return;
        }
    };
    assert!(lane.set_mode(AutomationMode::Trim).is_ok());
    assert!(
        lane.set_baseline(vec![
            AutomationPoint {
                sample: 0,
                value: 0.4
            },
            AutomationPoint {
                sample: 1_000,
                value: 0.6
            },
        ])
        .is_ok()
    );
    assert!(lane.start_transport(0).is_ok());
    assert!(lane.touch(0, 0.7).is_ok());
    assert!((lane.pending_trim_delta() - 0.3).abs() < 1e-6);
    assert!(lane.release(100).is_ok());
    assert_eq!(lane.phase(), TouchPhase::Returning);
    let _ = lane.advance_to(200);
    assert_eq!(lane.phase(), TouchPhase::Idle);
    assert!(lane.pending_trim_delta().abs() < 1e-6);

    let merged = lane.apply_trim_to_baseline();
    assert!(!merged.is_empty());
}

#[test]
fn latch_preview_and_consolidation_work_deterministically() {
    let cfg = match AutomationConfig::default_normalized(48_000) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "意外配置错误: {e}");
            return;
        }
    };
    let mut lane = match AutomationLaneState::new("声像", cfg, 0.5) {
        Ok(l) => l,
        Err(e) => {
            assert!(false, "意外配置错误: {e}");
            return;
        }
    };
    assert!(lane.set_mode(AutomationMode::LatchPreview).is_ok());
    assert!(lane.start_transport(0).is_ok());
    assert!(lane.touch(100, 0.8).is_ok());
    assert!(lane.release(150).is_ok());
    assert_eq!(lane.phase(), TouchPhase::PreviewHolding);
    assert!(lane.commit_preview(200).is_ok());
    assert_eq!(lane.captured_points().len(), 1);

    assert!(lane.set_mode(AutomationMode::Touch).is_ok());
    assert!(lane.touch(300, 0.0).is_ok());
    assert!(lane.move_control(400, 0.5).is_ok());
    assert!(lane.move_control(500, 1.0).is_ok());
    let removed = lane.consolidate_captured(1e-6);
    assert!(removed >= 1);
}

#[test]
fn coordinator_manages_multiple_lanes_deterministically() {
    let cfg_a = match AutomationConfig::default_normalized(48_000) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "意外配置错误: {e}");
            return;
        }
    };
    let cfg_b = cfg_a.clone();
    let mut lane_a = match AutomationLaneState::new("轨道A", cfg_a, 0.3) {
        Ok(l) => l,
        Err(e) => {
            assert!(false, "意外轨道错误: {e}");
            return;
        }
    };
    let mut lane_b = match AutomationLaneState::new("轨道B", cfg_b, 0.7) {
        Ok(l) => l,
        Err(e) => {
            assert!(false, "意外轨道错误: {e}");
            return;
        }
    };
    assert!(lane_a.set_mode(AutomationMode::Touch).is_ok());
    assert!(lane_b.set_mode(AutomationMode::Latch).is_ok());

    let mut coord = AutomationPassCoordinator::new();
    assert!(coord.register_lane(lane_a).is_ok());
    assert!(coord.register_lane(lane_b).is_ok());
    assert_eq!(coord.lane_count(), 2);
    assert!(coord.start_all(0).is_ok());
    assert!(coord.touch_lane("轨道A", 10, 0.9).is_ok());
    assert_eq!(coord.touched_count(), 1);
    let advanced = coord.advance_all(20).ok();
    assert!(advanced.is_some_and(|m| m.len() == 2));
    assert!(coord.release_lane("轨道A", 30).is_ok());
    assert_eq!(coord.touched_count(), 0);
    let modes = coord.snapshot_modes();
    assert_eq!(modes.get("轨道B").copied(), Some(AutomationMode::Latch));
    let summaries = coord.stop_all(40).ok();
    assert!(summaries.is_some_and(|s| s.len() == 2));
}

#[test]
fn non_finite_and_backward_timestamp_errors_are_reported() {
    let cfg = match AutomationConfig::default_normalized(48_000) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "意外配置错误: {e}");
            return;
        }
    };
    let mut lane = match AutomationLaneState::new("混响发送", cfg, 0.2) {
        Ok(l) => l,
        Err(e) => {
            assert!(false, "意外轨道错误: {e}");
            return;
        }
    };
    assert!(lane.set_mode(AutomationMode::Touch).is_ok());
    assert!(lane.start_transport(100).is_ok());
    let err_nan = lane.touch(120, f64::NAN).err().map(|e| e.to_string());
    assert!(err_nan.as_deref().is_some_and(|m| m.contains("有限实数")));
    let err_ts = lane.touch(50, 0.5).err().map(|e| e.to_string());
    assert!(
        err_ts
            .as_deref()
            .is_some_and(|m| m.contains("采样时间戳无效"))
    );
}
