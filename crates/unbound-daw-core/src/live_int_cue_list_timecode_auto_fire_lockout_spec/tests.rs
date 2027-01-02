use super::*;

fn make_controller() -> Result<CueListController, CueTimecodeError> {
    CueListController::new(CueListConfig::default())
}

#[test]
fn config_validation_accepts_default_and_rejects_invalid() {
    let default_cfg = CueListConfig::default();
    assert!(default_cfg.validate().is_ok());

    let mut bad_lockout = default_cfg.clone();
    bad_lockout.lockout_window_ms = 10;
    let err = bad_lockout.validate();
    assert!(err.is_err());
    if let Err(e) = err {
        assert!(e.to_string().contains("闭锁窗口时长"));
    }

    let mut bad_cap = default_cfg.clone();
    bad_cap.max_cues = 0;
    assert!(bad_cap.validate().is_err());

    let mut bad_rearm = default_cfg;
    bad_rearm.allow_rearm_on_backward_seek = true;
    bad_rearm.backward_seek_rearm_threshold_ms = 0;
    assert!(bad_rearm.validate().is_err());
}

#[test]
fn timecode_fps_conversion_is_deterministic() {
    assert_eq!(TimecodeFps::Fps25.frames_to_ms(25), 1000);
    assert_eq!(TimecodeFps::Fps30.frames_to_ms(30), 1000);
    assert_eq!(TimecodeFps::Fps50.frames_to_ms(50), 1000);
    assert_eq!(TimecodeFps::Fps60.frames_to_ms(60), 1000);
    assert_eq!(TimecodeFps::Fps24.frames_to_ms(24), 1000);
    assert_eq!(TimecodeFps::Fps2997.frames_to_ms(30), 1001);
}

#[test]
fn register_rejects_empty_duplicate_and_over_capacity() -> Result<(), CueTimecodeError> {
    let mut cfg = CueListConfig::default();
    cfg.max_cues = 2;
    let mut ctrl = CueListController::new(cfg)?;

    assert!(matches!(
        ctrl.register_cue(CueItem::new("   ", "空编号", 1000)),
        Err(CueTimecodeError::InvalidCueId(_))
    ));

    ctrl.register_cue(CueItem::new("cue-1", "开场灯光", 1000))?;
    assert!(matches!(
        ctrl.register_cue(CueItem::new("cue-1", "重复编号", 1500)),
        Err(CueTimecodeError::DuplicateCueId(_))
    ));

    ctrl.register_cue(CueItem::new("cue-2", "主歌进入", 2000))?;
    assert!(matches!(
        ctrl.register_cue(CueItem::new("cue-3", "超容量", 3000)),
        Err(CueTimecodeError::CapacityExceeded { max: 2 })
    ));

    let removed = ctrl.remove_cue("cue-1")?;
    assert_eq!(removed.cue_id, "cue-1");
    assert_eq!(ctrl.summary().total_cues, 1);
    Ok(())
}

#[test]
fn equal_timestamp_orders_by_priority_then_cue_id() -> Result<(), CueTimecodeError> {
    let mut ctrl = make_controller()?;

    let mut low = CueItem::new("cue-b", "低优先级", 5000);
    low.priority = 50;
    let mut high_z = CueItem::new("cue-z", "高优先级Z", 5000);
    high_z.priority = 200;
    let mut high_a = CueItem::new("cue-a", "高优先级A", 5000);
    high_a.priority = 200;

    ctrl.register_cue(low)?;
    ctrl.register_cue(high_z)?;
    ctrl.register_cue(high_a)?;

    assert_eq!(ctrl.cursor_cue_id(), Some("cue-a"));
    Ok(())
}

#[test]
fn auto_fire_triggers_in_window_and_lockout_blocks_double_fire() -> Result<(), CueTimecodeError> {
    let mut ctrl = make_controller()?;
    ctrl.register_cue(CueItem::new("cue-1", "副歌爆发", 1000))?;

    let early_miss = ctrl.evaluate_timecode(980)?;
    assert!(early_miss.is_empty());

    let fired = ctrl.evaluate_timecode(990)?;
    assert_eq!(fired.len(), 1);
    assert!(matches!(
        fired[0].action,
        CueAction::Fire {
            source: TriggerSource::TimecodeAuto,
            lockout_until_ms: 1490
        }
    ));
    assert_eq!(ctrl.fire_count("cue-1"), Some(1));

    let blocked = ctrl.evaluate_timecode(1100)?;
    assert_eq!(blocked.len(), 1);
    assert!(matches!(
        blocked[0].action,
        CueAction::BlockedByLockout { remaining_ms: 390 }
    ));
    assert_eq!(ctrl.fire_count("cue-1"), Some(1));

    let after_lockout = ctrl.evaluate_timecode(1500)?;
    assert!(after_lockout.is_empty());
    assert_eq!(ctrl.fire_count("cue-1"), Some(1));
    Ok(())
}

#[test]
fn cue_lockout_override_supersedes_global_lockout() -> Result<(), CueTimecodeError> {
    let mut ctrl = make_controller()?;
    let mut cue = CueItem::new("cue-1", "快速连闪", 1000);
    cue.lockout_override_ms = Some(150);
    ctrl.register_cue(cue)?;

    let fired = ctrl.evaluate_timecode(1000)?;
    assert_eq!(fired.len(), 1);
    assert!(matches!(
        fired[0].action,
        CueAction::Fire {
            lockout_until_ms: 1150,
            ..
        }
    ));

    let blocked = ctrl.evaluate_timecode(1100)?;
    assert_eq!(blocked.len(), 1);
    assert!(matches!(
        blocked[0].action,
        CueAction::BlockedByLockout { remaining_ms: 50 }
    ));

    let clear = ctrl.evaluate_timecode(1160)?;
    assert!(clear.is_empty());
    Ok(())
}

#[test]
fn global_lockout_blocks_subsequent_cue_too_close() -> Result<(), CueTimecodeError> {
    let mut ctrl = make_controller()?;
    ctrl.register_cue(CueItem::new("cue-1", "第一提示", 1000))?;
    ctrl.register_cue(CueItem::new("cue-2", "第二提示", 1200))?;

    let first = ctrl.evaluate_timecode(1000)?;
    assert_eq!(first.len(), 1);
    assert!(matches!(first[0].action, CueAction::Fire { .. }));

    let second = ctrl.evaluate_timecode(1200)?;
    assert_eq!(second.len(), 2);
    assert!(
        second
            .iter()
            .any(|d| d.cue_id == "cue-2" && matches!(d.action, CueAction::BlockedByLockout { .. }))
    );
    assert_eq!(ctrl.fire_count("cue-2"), Some(0));
    Ok(())
}

#[test]
fn missed_cue_is_marked_when_auto_skip_enabled() -> Result<(), CueTimecodeError> {
    let mut ctrl = make_controller()?;
    ctrl.register_cue(CueItem::new("cue-1", "开场", 1000))?;
    ctrl.register_cue(CueItem::new("cue-2", "尾声", 3000))?;

    let decisions = ctrl.evaluate_timecode(1500)?;
    assert_eq!(decisions.len(), 1);
    assert_eq!(decisions[0].cue_id, "cue-1");
    assert_eq!(decisions[0].action, CueAction::MarkedMissed);
    assert!(matches!(
        ctrl.cue_status("cue-1"),
        Some(CueStatus::Missed { .. })
    ));
    assert_eq!(ctrl.cursor_cue_id(), Some("cue-2"));
    Ok(())
}

#[test]
fn backward_seek_rearms_only_when_enabled_and_above_threshold() -> Result<(), CueTimecodeError> {
    let mut cfg = CueListConfig::default();
    cfg.allow_rearm_on_backward_seek = true;
    cfg.backward_seek_rearm_threshold_ms = 800;
    let mut ctrl = CueListController::new(cfg)?;
    ctrl.register_cue(CueItem::new("cue-1", "反复段", 2000))?;

    let fired = ctrl.evaluate_timecode(2000)?;
    assert_eq!(fired.len(), 1);
    assert!(matches!(
        ctrl.cue_status("cue-1"),
        Some(CueStatus::Fired { .. })
    ));

    let _ = ctrl.evaluate_timecode(1500)?;
    assert!(matches!(
        ctrl.cue_status("cue-1"),
        Some(CueStatus::Fired { .. })
    ));

    let _ = ctrl.evaluate_timecode(500)?;
    assert_eq!(ctrl.cue_status("cue-1"), Some(&CueStatus::Armed));
    Ok(())
}

#[test]
fn manual_skip_prevents_auto_fire_and_advances_cursor() -> Result<(), CueTimecodeError> {
    let mut ctrl = make_controller()?;
    ctrl.register_cue(CueItem::new("cue-1", "过门A", 1000))?;
    ctrl.register_cue(CueItem::new("cue-2", "过门B", 2000))?;

    let skipped = ctrl.manual_skip_next(500, "导演要求直接跳到过门B")?;
    assert_eq!(skipped.cue_id, "cue-1");
    assert_eq!(skipped.action, CueAction::SkippedManual);
    assert_eq!(ctrl.cursor_cue_id(), Some("cue-2"));

    let at_skipped = ctrl.evaluate_timecode(1000)?;
    assert!(at_skipped.is_empty());
    assert_eq!(ctrl.fire_count("cue-1"), Some(0));

    let at_next = ctrl.evaluate_timecode(2000)?;
    assert_eq!(at_next.len(), 1);
    assert_eq!(at_next[0].cue_id, "cue-2");
    assert!(matches!(at_next[0].action, CueAction::Fire { .. }));
    Ok(())
}

#[test]
fn manual_override_and_frozen_modes_block_auto_fire() -> Result<(), CueTimecodeError> {
    let mut ctrl = make_controller()?;
    ctrl.register_cue(CueItem::new("cue-1", "主题进入", 1000))?;
    ctrl.set_takeover_mode(TakeoverMode::ManualOverride, 500)?;

    let paused = ctrl.evaluate_timecode(1000)?;
    assert_eq!(paused.len(), 1);
    assert_eq!(paused[0].action, CueAction::Ignored);
    assert_eq!(ctrl.fire_count("cue-1"), Some(0));

    let manual = ctrl.manual_fire("cue-1", 1050, false)?;
    assert!(matches!(
        manual.action,
        CueAction::Fire {
            source: TriggerSource::ManualFire,
            ..
        }
    ));
    assert_eq!(ctrl.fire_count("cue-1"), Some(1));

    let denied = ctrl.manual_fire("cue-1", 1200, false);
    assert!(matches!(
        denied,
        Err(CueTimecodeError::LockoutActive { .. })
    ));

    let forced = ctrl.manual_fire("cue-1", 1200, true)?;
    assert!(matches!(
        forced.action,
        CueAction::Fire {
            source: TriggerSource::ManualTakeoverFire,
            ..
        }
    ));
    assert_eq!(ctrl.fire_count("cue-1"), Some(2));
    Ok(())
}

#[test]
fn summary_and_rearm_all_stay_consistent_with_audit_log() -> Result<(), CueTimecodeError> {
    let mut ctrl = make_controller()?;
    ctrl.register_cue(CueItem::new("cue-1", "段一", 1000))?;
    ctrl.register_cue(CueItem::new("cue-2", "段二", 2000))?;
    let mut disarmed = CueItem::new("cue-3", "备用", 3000);
    disarmed.auto_fire_enabled = false;
    ctrl.register_cue(disarmed)?;

    let _ = ctrl.evaluate_timecode(1000)?;
    let _ = ctrl.manual_skip("cue-2", 1200, "跳过")?;

    let summary = ctrl.summary();
    assert_eq!(summary.total_cues, 3);
    assert_eq!(summary.fired_count, 1);
    assert_eq!(summary.manually_skipped_count, 1);
    assert_eq!(summary.disarmed_count, 1);
    assert_eq!(summary.armed_count, 0);

    let rearmed = ctrl.rearm_all(4000);
    assert_eq!(rearmed, 2);
    assert_eq!(ctrl.summary().armed_count, 2);

    let mut expected_seq = 1u64;
    for evt in ctrl.audit_log() {
        assert_eq!(evt.seq, expected_seq);
        expected_seq += 1;
    }
    Ok(())
}
