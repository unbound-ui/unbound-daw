use super::{
    CoalesceDecision, GestureSource, GestureSpecError, GestureUndoCoordinator, ParameterAddress,
    ParameterKind, ParameterMeta, default_studio_policy, granular_audit_policy, tight_live_policy,
};

fn build_demo_coordinator() -> (GestureUndoCoordinator, ParameterAddress, ParameterAddress) {
    let mut coord = match GestureUndoCoordinator::new(default_studio_policy()) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "初始化协调器失败: {err}");
            loop {}
        }
    };
    let gain_addr = ParameterAddress::new(1, 10, 0);
    let freq_addr = ParameterAddress::new(1, 10, 1);
    let gain_meta = match ParameterMeta::new(
        gain_addr,
        String::from("输出增益"),
        ParameterKind::NormalizedDb,
        -60.0,
        12.0,
        0.5,
        None,
        String::from("dB"),
    ) {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "构建增益参数失败: {err}");
            loop {}
        }
    };
    let freq_meta = match ParameterMeta::new(
        freq_addr,
        String::from("高切频率"),
        ParameterKind::FrequencyHz,
        20.0,
        20_000.0,
        0.5,
        None,
        String::from("Hz"),
    ) {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "构建频率参数失败: {err}");
            loop {}
        }
    };
    assert!(coord.register_parameter(gain_meta).is_ok());
    assert!(coord.register_parameter(freq_meta).is_ok());
    (coord, gain_addr, freq_addr)
}

#[test]
fn drag_gesture_coalesces_into_single_undo_transaction() {
    let (mut coord, gain_addr, _) = build_demo_coordinator();
    let started = coord.begin_gesture(gain_addr, GestureSource::MouseDrag, 100, false);
    assert!(started.is_ok());
    let gid = match started.ok().and_then(|o| o.gesture_id) {
        Some(id) => id,
        None => {
            assert!(false, "必须返回手势编号");
            return;
        }
    };
    for step in 1..=20_u32 {
        let val = 0.5 + (step as f64) * 0.02;
        let res = coord.update_gesture(gid, val, 100 + (step as u64) * 16);
        assert!(res.is_ok());
    }
    let ended = coord.end_gesture(gid, 500);
    assert!(ended.is_ok());
    let end_out = match ended {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(end_out.decision, CoalesceDecision::CreatedTransaction);
    assert_eq!(coord.undo_depth(), 1);
    assert_eq!(coord.redo_depth(), 0);
    assert_eq!(coord.active_gesture_count(), 0);

    let after_drag = match coord.get_parameter_value(gain_addr) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert!((after_drag.normalized - 0.9).abs() < 1e-9);

    let undone = coord.undo();
    assert!(undone.is_ok());
    let after_undo = match coord.get_parameter_value(gain_addr) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert!((after_undo.normalized - 0.5).abs() < 1e-9);
    assert_eq!(coord.undo_depth(), 0);
    assert_eq!(coord.redo_depth(), 1);

    let redone = coord.redo();
    assert!(redone.is_ok());
    let after_redo = match coord.get_parameter_value(gain_addr) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert!((after_redo.normalized - 0.9).abs() < 1e-9);
    assert!(coord.audit().is_healthy());
}

#[test]
fn noop_gesture_within_epsilon_is_not_pushed_to_undo_stack() {
    let (mut coord, gain_addr, _) = build_demo_coordinator();
    let gid = match coord
        .begin_gesture(gain_addr, GestureSource::MouseDrag, 100, true)
        .ok()
        .and_then(|o| o.gesture_id)
    {
        Some(id) => id,
        None => {
            assert!(false, "开启手势失败");
            return;
        }
    };
    assert!(coord.update_gesture(gid, 0.500001, 120).is_ok());
    let ended = match coord.end_gesture(gid, 140) {
        Ok(v) => v,
        Err(_) => {
            assert!(false, "结束手势失败");
            return;
        }
    };
    assert_eq!(ended.decision, CoalesceDecision::IgnoredNoOp);
    assert_eq!(coord.undo_depth(), 0);
    assert_eq!(ended.tx_id, None);
}

#[test]
fn cancel_gesture_rolls_back_value_without_polluting_history() {
    let (mut coord, gain_addr, _) = build_demo_coordinator();
    let gid = match coord
        .begin_gesture(gain_addr, GestureSource::TouchControl, 200, false)
        .ok()
        .and_then(|o| o.gesture_id)
    {
        Some(id) => id,
        None => {
            assert!(false, "开启触摸手势失败");
            return;
        }
    };
    assert!(coord.update_gesture(gid, 0.85, 220).is_ok());
    let cancelled = match coord.cancel_gesture(gid) {
        Ok(v) => v,
        Err(_) => {
            assert!(false, "取消手势失败");
            return;
        }
    };
    assert_eq!(cancelled.decision, CoalesceDecision::CancelledRolledBack);
    let current = match coord.get_parameter_value(gain_addr) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert!((current.normalized - 0.5).abs() < 1e-9);
    assert_eq!(coord.undo_depth(), 0);
    assert_eq!(coord.active_gesture_count(), 0);
}

#[test]
fn discrete_wheel_edits_merge_within_window_and_split_after_timeout() {
    let (mut coord, gain_addr, _) = build_demo_coordinator();
    let first = match coord.apply_discrete_edit(gain_addr, GestureSource::MouseWheel, 0.55, 1000) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(first.decision, CoalesceDecision::CreatedTransaction);

    let second = match coord.apply_discrete_edit(gain_addr, GestureSource::MouseWheel, 0.62, 1200) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(second.decision, CoalesceDecision::MergedIntoTopTransaction);
    assert_eq!(first.tx_id, second.tx_id);
    assert_eq!(coord.undo_depth(), 1);

    let third = match coord.apply_discrete_edit(gain_addr, GestureSource::MouseWheel, 0.70, 2000) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(third.decision, CoalesceDecision::CreatedTransaction);
    assert_ne!(first.tx_id, third.tx_id);
    assert_eq!(coord.undo_depth(), 2);

    let cross_source =
        match coord.apply_discrete_edit(gain_addr, GestureSource::KeyboardStep, 0.75, 2100) {
            Ok(v) => v,
            Err(_) => return,
        };
    assert_eq!(cross_source.decision, CoalesceDecision::CreatedTransaction);
    assert_eq!(coord.undo_depth(), 3);
}

#[test]
fn concurrent_gesture_and_locked_parameter_are_rejected_in_chinese() {
    let (mut coord, gain_addr, freq_addr) = build_demo_coordinator();
    let first_gid = match coord
        .begin_gesture(gain_addr, GestureSource::MouseDrag, 10, false)
        .ok()
        .and_then(|o| o.gesture_id)
    {
        Some(id) => id,
        None => return,
    };
    let conflict = coord.begin_gesture(gain_addr, GestureSource::MouseDrag, 20, false);
    match conflict {
        Err(GestureSpecError::GestureConflict {
            existing_gesture_id,
            ..
        }) => {
            assert_eq!(existing_gesture_id, first_gid);
        }
        _ => assert!(false, "应当拦截并发拖拽冲突"),
    }
    if let Err(err) = conflict {
        assert!(err.message_zh().contains("禁止并发开启"));
    }

    assert!(coord.set_parameter_locked(freq_addr, true).is_ok());
    let locked_err = coord.begin_gesture(freq_addr, GestureSource::MouseDrag, 30, false);
    assert!(matches!(
        locked_err,
        Err(GestureSpecError::ParameterLocked { .. })
    ));
    let token_err = coord.apply_discrete_edit(gain_addr, GestureSource::MouseDrag, 0.7, 40);
    assert!(matches!(
        token_err,
        Err(GestureSpecError::GestureTokenRequired { .. })
    ));
}

#[test]
fn expired_active_gestures_flush_and_commit_automatically() {
    let (mut coord, gain_addr, _) = build_demo_coordinator();
    let gid = match coord
        .begin_gesture(gain_addr, GestureSource::MouseDrag, 100, false)
        .ok()
        .and_then(|o| o.gesture_id)
    {
        Some(id) => id,
        None => return,
    };
    assert!(coord.update_gesture(gid, 0.77, 150).is_ok());
    let early_flush = coord.flush_expired_gestures(500);
    assert!(early_flush.is_empty());
    assert_eq!(coord.active_gesture_count(), 1);

    let sealed = coord.flush_expired_gestures(1000);
    assert_eq!(sealed.len(), 1);
    assert_eq!(coord.active_gesture_count(), 0);
    assert_eq!(coord.undo_depth(), 1);
}

#[test]
fn macro_group_merges_multiple_parameters_and_supports_atomic_cancel() {
    let (mut coord, gain_addr, freq_addr) = build_demo_coordinator();
    let group_id = match coord.begin_macro_group(
        String::from("联动调整增益与高切"),
        GestureSource::HardwareEncoder,
        100,
    ) {
        Ok(id) => id,
        Err(_) => return,
    };
    assert!(
        coord
            .apply_discrete_edit(gain_addr, GestureSource::HardwareEncoder, 0.8, 120)
            .is_ok()
    );
    assert!(
        coord
            .apply_discrete_edit(freq_addr, GestureSource::HardwareEncoder, 0.25, 140)
            .is_ok()
    );
    let tx_id = match coord.end_macro_group(group_id, 180) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert!(tx_id.is_some());
    assert_eq!(coord.undo_depth(), 1);

    assert!(coord.undo().is_ok());
    let g_after = match coord.get_parameter_value(gain_addr) {
        Ok(v) => v,
        Err(_) => return,
    };
    let f_after = match coord.get_parameter_value(freq_addr) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert!((g_after.normalized - 0.5).abs() < 1e-9);
    assert!((f_after.normalized - 0.5).abs() < 1e-9);

    let cancel_group = match coord.begin_macro_group(
        String::from("待取消联动组"),
        GestureSource::HardwareEncoder,
        300,
    ) {
        Ok(id) => id,
        Err(_) => return,
    };
    assert!(
        coord
            .apply_discrete_edit(gain_addr, GestureSource::HardwareEncoder, 0.9, 320)
            .is_ok()
    );
    let rolled = coord.cancel_macro_group(cancel_group);
    assert_eq!(rolled, Ok(1));
    let g_restored = match coord.get_parameter_value(gain_addr) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert!((g_restored.normalized - 0.5).abs() < 1e-9);
    assert_eq!(coord.undo_depth(), 0);
}

#[test]
fn history_eviction_redo_clear_and_audit_checksum() {
    let mut policy = tight_live_policy();
    policy.max_undo_entries = 2;
    let mut coord = match GestureUndoCoordinator::new(policy) {
        Ok(c) => c,
        Err(_) => return,
    };
    let addr = ParameterAddress::new(2, 1, 3);
    let meta = match ParameterMeta::new(
        addr,
        String::from("干湿混合"),
        ParameterKind::Continuous,
        0.0,
        100.0,
        0.0,
        None,
        String::from("%"),
    ) {
        Ok(m) => m,
        Err(_) => return,
    };
    assert!(coord.register_parameter(meta).is_ok());

    for (t, v) in [(100_u64, 0.2), (1000, 0.4), (2000, 0.6)] {
        assert!(
            coord
                .apply_discrete_edit(addr, GestureSource::MouseWheel, v, t)
                .is_ok()
        );
    }
    assert_eq!(coord.undo_depth(), 2);
    let report = coord.audit();
    assert_eq!(report.evicted_transaction_count, 1);
    assert!(report.is_healthy());

    assert!(coord.undo().is_ok());
    assert_eq!(coord.redo_depth(), 1);
    assert!(
        coord
            .apply_discrete_edit(addr, GestureSource::MouseWheel, 0.9, 3000)
            .is_ok()
    );
    assert_eq!(coord.redo_depth(), 0);

    let timeline = coord.export_timeline_summary();
    assert_eq!(timeline.len(), 2);
    assert!(granular_audit_policy().validate().is_ok());
}
