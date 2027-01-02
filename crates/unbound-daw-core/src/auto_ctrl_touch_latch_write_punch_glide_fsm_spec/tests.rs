use super::{
    AnchorKind, AutomationEngine, AutomationError, AutomationMode, ChannelAutomationFsm, FsmPhase,
    GlideConfig, GlideCurve, LaneConfig, LaneId, ValueRange, WriteSafeguardPolicy,
    evaluate_glide_progress,
};

fn default_fsm(mode: AutomationMode) -> ChannelAutomationFsm {
    let config = LaneConfig {
        sample_rate_hz: 48_000,
        range: ValueRange::normalized(),
        default_value: 0.25,
        glide: GlideConfig {
            duration_ms: 250,
            curve: GlideCurve::SCurveSmoothstep,
            step_samples: 64,
            trim_releases_with_glide: true,
        },
        write_safeguard: WriteSafeguardPolicy::AutoDowngradeToTouch,
        require_write_pass_for_downgrade: true,
        emit_head_anchor_on_punch_in: true,
    };
    let mut fsm = match ChannelAutomationFsm::new(LaneId(1), config) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "初始化状态机失败：{}", e);
            loop {}
        }
    };
    if let Err(e) = fsm.set_mode(mode) {
        assert!(false, "设置模式失败：{}", e);
    }
    fsm
}

#[test]
fn read_mode_ignores_touch_and_keeps_baseline() {
    let mut fsm = default_fsm(AutomationMode::Read);
    assert!(fsm.seed_point(0, 0.2).is_ok());
    assert!(fsm.seed_point(48_000, 0.8).is_ok());
    assert!(fsm.transport_play(0).is_ok());

    let out = fsm.touch_fader(24_000, 0.99);
    assert!(out.is_ok());
    if let Ok(v) = out {
        assert!((v - 0.5).abs() < 1e-6);
    }
    assert_eq!(fsm.phase(), FsmPhase::IdleRead);
    assert_eq!(fsm.lane().len(), 2);
}

#[test]
fn touch_mode_punches_in_and_glides_back_on_release() {
    let mut fsm = default_fsm(AutomationMode::Touch);
    assert!(fsm.seed_point(0, 0.2).is_ok());
    assert!(fsm.seed_point(96_000, 0.2).is_ok());
    assert!(fsm.transport_play(0).is_ok());

    assert!(fsm.touch_fader(10_000, 0.9).is_ok());
    assert_eq!(fsm.phase(), FsmPhase::TouchWriting);
    assert!((fsm.current_output_value() - 0.9).abs() < 1e-6);

    assert!(fsm.release_fader(20_000).is_ok());
    assert_eq!(fsm.phase(), FsmPhase::Gliding);

    let mid = fsm.advance_to(26_000);
    assert!(mid.is_ok());
    if let Ok(v) = mid {
        assert!(v > 0.2 && v < 0.9);
    }

    let end = fsm.advance_to(32_000);
    assert!(end.is_ok());
    if let Ok(v) = end {
        assert!((v - 0.2).abs() < 1e-6);
    }
    assert_eq!(fsm.phase(), FsmPhase::IdleRead);
    assert!(fsm.audit_integrity().is_valid);
}

#[test]
fn latch_mode_holds_value_until_stop_and_writes_tail_anchor() {
    let mut fsm = default_fsm(AutomationMode::Latch);
    assert!(fsm.seed_point(0, 0.1).is_ok());
    assert!(fsm.transport_play(0).is_ok());

    assert!(fsm.touch_fader(5_000, 0.75).is_ok());
    assert_eq!(fsm.phase(), FsmPhase::LatchWriting);

    assert!(fsm.release_fader(10_000).is_ok());
    assert_eq!(fsm.phase(), FsmPhase::LatchWriting);

    let held = fsm.advance_to(25_000);
    assert!(held.is_ok());
    if let Ok(v) = held {
        assert!((v - 0.75).abs() < 1e-6);
    }

    let stop_anchor = fsm.transport_stop(30_000);
    assert!(stop_anchor.is_ok());
    if let Ok(Some(anchor)) = stop_anchor {
        assert_eq!(anchor.sample, 30_000);
        assert_eq!(anchor.anchor, AnchorKind::TailStopAnchor);
        assert!((anchor.value - 0.75).abs() < 1e-6);
    } else {
        assert!(false, "停止时必须写入尾锚点");
    }
    assert_eq!(fsm.phase(), FsmPhase::IdleRead);
    assert!(fsm.audit_integrity().is_valid);
}

#[test]
fn write_mode_downgrades_after_single_pass_for_safety() {
    let mut fsm = default_fsm(AutomationMode::Write);
    assert_eq!(fsm.phase(), FsmPhase::WriteArmed);

    assert!(fsm.transport_play(0).is_ok());
    assert_eq!(fsm.phase(), FsmPhase::WriteWriting);
    assert!(fsm.move_fader(12_000, 0.65).is_ok());

    let stop_anchor = fsm.transport_stop(24_000);
    assert!(stop_anchor.is_ok());
    if let Ok(Some(anchor)) = stop_anchor {
        assert_eq!(anchor.anchor, AnchorKind::TailStopAnchor);
        assert!((anchor.value - 0.65).abs() < 1e-6);
    } else {
        assert!(false, "Write模式停止时必须写入尾锚点");
    }

    assert_eq!(fsm.mode(), AutomationMode::Touch);
    assert!(fsm.was_auto_downgraded());
    assert_eq!(
        fsm.last_mode_before_downgrade(),
        Some(AutomationMode::Write)
    );
    assert_eq!(fsm.write_pass_count(), 1);
    assert_eq!(fsm.phase(), FsmPhase::IdleRead);

    assert!(fsm.rearm_write_mode().is_ok());
    assert_eq!(fsm.mode(), AutomationMode::Write);
    assert_eq!(fsm.phase(), FsmPhase::WriteArmed);
    assert!(!fsm.was_auto_downgraded());
}

#[test]
fn trim_mode_applies_relative_offset_and_glides_back() {
    let mut fsm = default_fsm(AutomationMode::Trim);
    assert!(fsm.seed_point(0, 0.3).is_ok());
    assert!(fsm.seed_point(100_000, 0.7).is_ok());
    assert!(fsm.transport_play(0).is_ok());

    let touched = fsm.touch_fader(25_000, 0.6);
    assert!(touched.is_ok());
    assert_eq!(fsm.phase(), FsmPhase::TrimWriting);
    assert!((fsm.trim_offset() - 0.2).abs() < 1e-6);

    let moved = fsm.advance_to(50_000);
    assert!(moved.is_ok());
    if let Ok(v) = moved {
        assert!((v - 0.7).abs() < 1e-6);
    }

    assert!(fsm.release_fader(50_000).is_ok());
    assert_eq!(fsm.phase(), FsmPhase::Gliding);
    assert!(fsm.advance_to(62_000).is_ok());
    assert_eq!(fsm.phase(), FsmPhase::IdleRead);
}

#[test]
fn glide_curves_are_monotonic_and_bounded() {
    let curves = [
        GlideCurve::Linear,
        GlideCurve::EaseOutQuad,
        GlideCurve::EaseInOutCubic,
        GlideCurve::SCurveSmoothstep,
        GlideCurve::ExponentialDecay,
    ];
    for curve in curves {
        let mut prev = -0.1;
        for step in 0..=20 {
            let t = (step as f64) / 20.0;
            let res = evaluate_glide_progress(curve, t);
            assert!(res.is_ok());
            if let Ok(v) = res {
                assert!(v >= -1e-12 && v <= 1.0 + 1e-12);
                assert!(v >= prev - 1e-12);
                prev = v;
            }
        }
        assert_eq!(evaluate_glide_progress(curve, 0.0), Ok(0.0));
        assert_eq!(evaluate_glide_progress(curve, 1.0), Ok(1.0));
    }
    assert!(matches!(
        evaluate_glide_progress(GlideCurve::Linear, f64::NAN),
        Err(AutomationError::InvalidValue { .. })
    ));
}

#[test]
fn clock_regression_and_lock_guard_reject_invalid_ops() {
    let mut fsm = default_fsm(AutomationMode::Touch);
    assert!(fsm.transport_play(10_000).is_ok());
    assert!(fsm.touch_fader(20_000, 0.5).is_ok());

    let regressed = fsm.move_fader(15_000, 0.6);
    assert!(matches!(
        regressed,
        Err(AutomationError::ClockRegression { .. })
    ));

    assert!(fsm.set_locked(true).is_ok());
    assert_eq!(fsm.phase(), FsmPhase::LockedReadOnly);
    assert!(matches!(
        fsm.set_mode(AutomationMode::Write),
        Err(AutomationError::LaneLocked { .. })
    ));
    assert!(matches!(
        fsm.touch_fader(25_000, 0.8),
        Err(AutomationError::LaneLocked { .. })
    ));
}

#[test]
fn engine_coordinates_multiple_lanes_and_write_arming() {
    let mut engine = AutomationEngine::new();
    let cfg = LaneConfig {
        write_safeguard: WriteSafeguardPolicy::AutoDowngradeToLatch,
        ..LaneConfig::default()
    };
    assert!(engine.add_lane(LaneId(1), cfg.clone()).is_ok());
    assert!(engine.add_lane(LaneId(2), cfg).is_ok());
    assert!(
        engine
            .set_lane_mode(LaneId(1), AutomationMode::Write)
            .is_ok()
    );
    assert!(
        engine
            .set_lane_mode(LaneId(2), AutomationMode::Touch)
            .is_ok()
    );
    assert!(engine.armed_write_lanes().contains(&LaneId(1)));

    assert!(engine.transport_play_all(0).is_ok());
    assert!(engine.transport_stop_all(48_000).is_ok());

    assert!(!engine.armed_write_lanes().contains(&LaneId(1)));
    if let Some(lane1) = engine.lane(LaneId(1)) {
        assert_eq!(lane1.mode(), AutomationMode::Latch);
        assert!(lane1.was_auto_downgraded());
    } else {
        assert!(false, "应存在轨道1");
    }
    for report in engine.audit_all() {
        assert!(report.is_valid);
    }
}
