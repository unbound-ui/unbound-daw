use super::{
    AutomationFsmError, AutomationMode, AutomationModeFsm, ReleaseReturnConfig, ReleaseReturnCurve,
    TransportState, WritePhase,
};
use std::collections::BTreeMap;

fn make_fsm() -> Result<AutomationModeFsm, AutomationFsmError> {
    let cfg = ReleaseReturnConfig::new(200, ReleaseReturnCurve::Linear, true)?;
    AutomationModeFsm::new(cfg)
}

#[test]
fn mode_labels_and_capabilities() {
    assert_eq!(AutomationMode::Read.label_zh(), "读取");
    assert_eq!(AutomationMode::Touch.label_zh(), "触碰");
    assert_eq!(AutomationMode::Latch.label_zh(), "锁存");
    assert_eq!(AutomationMode::Write.label_zh(), "写入");
    assert_eq!(AutomationMode::Trim.label_zh(), "微调");
    assert_eq!(AutomationMode::Preview.label_zh(), "预览");

    assert!(!AutomationMode::Read.is_write_capable());
    assert!(AutomationMode::Touch.is_write_capable());
    assert!(AutomationMode::Latch.is_write_capable());
    assert!(AutomationMode::Write.is_write_capable());
    assert!(AutomationMode::Trim.is_relative_mode());
    assert!(AutomationMode::Preview.is_buffered_mode());
}

#[test]
fn reject_invalid_release_duration() {
    let err_low = ReleaseReturnConfig::new(5, ReleaseReturnCurve::Linear, true);
    assert_eq!(
        err_low,
        Err(AutomationFsmError::InvalidReleaseDurationMs(5))
    );
    let err_high = ReleaseReturnConfig::new(9000, ReleaseReturnCurve::SCurve, false);
    assert_eq!(
        err_high,
        Err(AutomationFsmError::InvalidReleaseDurationMs(9000))
    );
    if let Err(e) = err_low {
        assert!(e.to_string().contains("松手回弹平滑时长"));
    }
}

#[test]
fn touch_mode_release_return_interpolates_smoothly() {
    let Ok(mut fsm) = make_fsm() else {
        return;
    };
    assert!(fsm.register_lane(1, 0.2, AutomationMode::Touch).is_ok());
    let _ = fsm.set_transport(TransportState::Playing);
    let down = fsm.touch_down(1, 0.8);
    assert!(down.is_ok());
    if let Ok(out) = down {
        assert_eq!(out.phase, WritePhase::WritingAbsolute);
        assert!((out.effective_value - 0.8).abs() < 1e-9);
        assert!(out.should_commit_point);
    }

    let rel = fsm.touch_release(1);
    assert!(rel.is_ok());
    if let Ok(out) = rel {
        assert_eq!(out.phase, WritePhase::ReleasingReturn);
    }

    let base_map = BTreeMap::new();
    let step1 = fsm.advance_time(100, &base_map);
    assert!(step1.is_ok());
    if let Ok(outs) = step1 {
        assert_eq!(outs.len(), 1);
        assert_eq!(outs[0].phase, WritePhase::ReleasingReturn);
        assert!((outs[0].effective_value - 0.5).abs() < 1e-9);
        assert!(outs[0].should_commit_point);
    }

    let step2 = fsm.advance_time(100, &base_map);
    assert!(step2.is_ok());
    if let Ok(outs) = step2 {
        assert_eq!(outs[0].phase, WritePhase::Armed);
        assert!((outs[0].effective_value - 0.2).abs() < 1e-9);
    }
}

#[test]
fn latch_mode_holds_after_release_until_stop() {
    let Ok(mut fsm) = make_fsm() else {
        return;
    };
    assert!(fsm.register_lane(2, 0.3, AutomationMode::Latch).is_ok());
    let _ = fsm.set_transport(TransportState::Playing);
    assert!(fsm.touch_down(2, 0.75).is_ok());
    let rel = fsm.touch_release(2);
    assert!(rel.is_ok());
    if let Ok(out) = rel {
        assert_eq!(out.phase, WritePhase::LatchedHold);
        assert!((out.effective_value - 0.75).abs() < 1e-9);
    }

    let base_map = BTreeMap::new();
    let stepped = fsm.advance_time(500, &base_map);
    assert!(stepped.is_ok());
    if let Ok(outs) = stepped {
        assert_eq!(outs[0].phase, WritePhase::LatchedHold);
        assert!((outs[0].effective_value - 0.75).abs() < 1e-9);
    }

    let stopped = fsm.set_transport(TransportState::Stopped);
    assert_eq!(stopped.len(), 1);
    assert_eq!(stopped[0].mode, AutomationMode::Read);
    assert!(stopped[0].returned_to_read);
    assert_eq!(stopped[0].phase, WritePhase::Idle);
    assert!((stopped[0].effective_value - 0.3).abs() < 1e-9);
}

#[test]
fn write_mode_always_returns_to_read_on_stop() {
    let cfg = ReleaseReturnConfig::new(200, ReleaseReturnCurve::Exponential, false);
    assert!(cfg.is_ok());
    let Ok(cfg_val) = cfg else {
        return;
    };
    let Ok(mut fsm) = AutomationModeFsm::new(cfg_val) else {
        return;
    };
    assert!(fsm.register_lane(3, 0.4, AutomationMode::Write).is_ok());
    let started = fsm.set_transport(TransportState::Playing);
    assert_eq!(started[0].phase, WritePhase::WritingAbsolute);
    assert!(started[0].should_commit_point);

    let moved = fsm.touch_move(3, 0.9);
    assert!(moved.is_ok());
    if let Ok(out) = moved {
        assert!((out.effective_value - 0.9).abs() < 1e-9);
    }

    let stopped = fsm.set_transport(TransportState::Stopped);
    assert_eq!(stopped[0].mode, AutomationMode::Read);
    assert!(stopped[0].returned_to_read);
    assert_eq!(stopped[0].phase, WritePhase::Idle);
}

#[test]
fn trim_mode_overlays_relative_offset_and_clamps() {
    let Ok(mut fsm) = make_fsm() else {
        return;
    };
    assert!(fsm.register_lane(4, 0.6, AutomationMode::Trim).is_ok());
    let _ = fsm.set_transport(TransportState::Playing);
    let trimmed = fsm.apply_trim_delta(4, 0.25);
    assert!(trimmed.is_ok());
    if let Ok(out) = trimmed {
        assert_eq!(out.phase, WritePhase::WritingRelative);
        assert!((out.effective_value - 0.85).abs() < 1e-9);
    }

    let mut base_map = BTreeMap::new();
    base_map.insert(4, 0.9);
    let stepped = fsm.advance_time(50, &base_map);
    assert!(stepped.is_ok());
    if let Ok(outs) = stepped {
        assert!((outs[0].effective_value - 1.0).abs() < 1e-9);
    }

    let neg = fsm.apply_trim_delta(4, -0.5);
    assert!(neg.is_ok());
    if let Ok(out) = neg {
        assert!((out.effective_value - 0.65).abs() < 1e-9);
    }
}

#[test]
fn preview_mode_blocks_direct_write_and_supports_commit_or_discard() {
    let Ok(mut fsm) = make_fsm() else {
        return;
    };
    assert!(fsm.register_lane(5, 0.3, AutomationMode::Preview).is_ok());
    let invalid = fsm.set_lane_mode(5, AutomationMode::Write);
    assert_eq!(
        invalid,
        Err(AutomationFsmError::InvalidTransition {
            from: AutomationMode::Preview,
            to: AutomationMode::Write,
        })
    );
    assert!(fsm.touch_down(5, 0.7).is_ok());
    let committed = fsm.commit_preview(5);
    assert!(committed.is_ok());
    if let Ok(out) = committed {
        assert_eq!(out.mode, AutomationMode::Read);
        assert!(out.returned_to_read);
        assert!(out.should_commit_point);
        assert!((out.effective_value - 0.7).abs() < 1e-9);
    }

    assert!(fsm.set_lane_mode(5, AutomationMode::Preview).is_ok());
    assert!(fsm.touch_down(5, 0.1).is_ok());
    let discarded = fsm.discard_preview(5);
    assert!(discarded.is_ok());
    if let Ok(out) = discarded {
        assert_eq!(out.mode, AutomationMode::Read);
        assert!(!out.should_commit_point);
        assert!((out.effective_value - 0.7).abs() < 1e-9);
    }
}

#[test]
fn curves_and_error_messages_are_chinese() {
    let s0 = ReleaseReturnCurve::SCurve.evaluate(0.0);
    let s_mid = ReleaseReturnCurve::SCurve.evaluate(0.5);
    let s1 = ReleaseReturnCurve::SCurve.evaluate(1.0);
    assert!((s0 - 0.0).abs() < 1e-9);
    assert!((s_mid - 0.5).abs() < 1e-9);
    assert!((s1 - 1.0).abs() < 1e-9);

    let e_exp = ReleaseReturnCurve::Exponential.evaluate(0.5);
    assert!(e_exp > 0.5 && e_exp < 1.0);

    let missing = AutomationFsmError::LaneNotFound(99);
    assert!(missing.to_string().contains("未找到自动化通道99"));

    let Ok(mut fsm) = make_fsm() else {
        return;
    };
    let bad_step = fsm.advance_time(0, &BTreeMap::new());
    assert_eq!(bad_step, Err(AutomationFsmError::InvalidStepDeltaMs(0)));
}
