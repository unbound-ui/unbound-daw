use super::{
    AttentionPolicy, AttentionTrigger, EuconBankController, EuconBankLayoutConfig, EuconErrorCode,
    FaderCurve14Bit, FeedbackDecision, MotorTouchState, SlotRole, SlotTouchTracker, SpillKind,
    SurfaceProfile, TouchDebounceConfig, TrackDescriptor, TrackKind,
};

fn build_sample_controller(config: EuconBankLayoutConfig) -> Result<EuconBankController, String> {
    let mut ctrl = EuconBankController::new(config, TouchDebounceConfig::default())
        .map_err(|e| e.to_string())?;
    for id in 1..=12 {
        let mut track = TrackDescriptor::new(id, format!("轨道-{id}"), TrackKind::Audio)
            .map_err(|e| e.to_string())?;
        if (2..=4).contains(&id) {
            track.vca_owner = Some(100);
        }
        if (5..=8).contains(&id) {
            track.parent_folder = Some(200);
        }
        ctrl.register_track(track).map_err(|e| e.to_string())?;
    }
    let mut vca =
        TrackDescriptor::new(100, "鼓组 VCA", TrackKind::Vca).map_err(|e| e.to_string())?;
    vca.members = vec![2, 3, 4];
    ctrl.register_track(vca).map_err(|e| e.to_string())?;

    let mut folder =
        TrackDescriptor::new(200, "人声文件夹", TrackKind::Folder).map_err(|e| e.to_string())?;
    folder.members = vec![5, 6, 7, 8];
    ctrl.register_track(folder).map_err(|e| e.to_string())?;
    Ok(ctrl)
}

#[test]
fn physical_bank_layout_validation_and_paging() {
    let bad = EuconBankLayoutConfig {
        profile: SurfaceProfile::Custom(0),
        ..EuconBankLayoutConfig::default()
    };
    let err = bad.validate().err();
    assert!(err.is_some());
    if let Some(e) = err {
        assert_eq!(e.code, EuconErrorCode::InvalidBankWidth);
    }

    let mut ctrl = match build_sample_controller(EuconBankLayoutConfig {
        profile: SurfaceProfile::SingleBank8,
        dedicated_attention_slot: Some(7),
        ..EuconBankLayoutConfig::default()
    }) {
        Ok(c) => c,
        Err(msg) => {
            assert_eq!(msg, "");
            return;
        }
    };

    assert_eq!(ctrl.slots.len(), 8);
    assert_eq!(ctrl.slots[7].role, SlotRole::AttentionDedicated);
    assert_eq!(ctrl.slots[0].track_id, Some(1));
    assert_eq!(ctrl.slots[6].track_id, Some(7));

    let offset = ctrl.page_bank(true);
    assert_eq!(offset, Ok(7));
    assert_eq!(ctrl.slots[0].track_id, Some(8));
    assert_eq!(ctrl.slots[6].track_id, Some(200));

    let offset_back = ctrl.page_bank(false);
    assert_eq!(offset_back, Ok(0));
    assert_eq!(ctrl.slots[0].track_id, Some(1));
}

#[test]
fn pinned_slot_rejects_dedicated_attention_slot() {
    let mut ctrl = match build_sample_controller(EuconBankLayoutConfig {
        profile: SurfaceProfile::SingleBank8,
        dedicated_attention_slot: Some(0),
        ..EuconBankLayoutConfig::default()
    }) {
        Ok(c) => c,
        Err(msg) => {
            assert_eq!(msg, "");
            return;
        }
    };
    let res = ctrl.pin_slot(0, 1);
    assert!(res.is_err());
    if let Err(e) = res {
        assert_eq!(e.code, EuconErrorCode::InvalidChannelBinding);
    }
    assert!(ctrl.pin_slot(1, 100).is_ok());
    assert_eq!(ctrl.slots[1].track_id, Some(100));
    assert_eq!(ctrl.slots[1].role, SlotRole::UserPinned);
}

#[test]
fn attention_follow_lock_and_prune_policy() {
    let mut ctrl = match build_sample_controller(EuconBankLayoutConfig {
        profile: SurfaceProfile::SingleBank8,
        dedicated_attention_slot: None,
        ..EuconBankLayoutConfig::default()
    }) {
        Ok(c) => c,
        Err(msg) => {
            assert_eq!(msg, "");
            return;
        }
    };

    assert_eq!(
        ctrl.focus_track(11, AttentionTrigger::SelectionChanged),
        Ok(true)
    );
    assert_eq!(ctrl.attention.active_track, Some(11));
    assert!(ctrl.slots.iter().any(|s| s.track_id == Some(11)));

    assert!(ctrl.attention.lock_to(3, &ctrl.tracks).is_ok());
    assert_eq!(
        ctrl.focus_track(9, AttentionTrigger::SelectionChanged),
        Ok(false)
    );
    assert_eq!(ctrl.attention.active_track, Some(3));

    let manual_err = ctrl.focus_track(9, AttentionTrigger::ManualFocus);
    assert!(manual_err.is_err());
    if let Err(e) = manual_err {
        assert_eq!(e.code, EuconErrorCode::AttentionLocked);
    }

    assert!(
        ctrl.attention
            .unlock(AttentionPolicy::FollowLastTouched)
            .is_ok()
    );
    assert_eq!(
        ctrl.focus_track(9, AttentionTrigger::SelectionChanged),
        Ok(false)
    );
    assert_eq!(
        ctrl.focus_track(9, AttentionTrigger::TrackTouched),
        Ok(true)
    );
    assert_eq!(ctrl.attention.active_track, Some(9));

    assert_eq!(ctrl.remove_track(9), Ok(true));
    assert_eq!(ctrl.attention.active_track, None);
}

#[test]
fn spill_nested_override_and_restore_stack() {
    let mut ctrl = match build_sample_controller(EuconBankLayoutConfig {
        profile: SurfaceProfile::SingleBank8,
        keep_spill_master_on_first_slot: true,
        max_spill_depth: 2,
        ..EuconBankLayoutConfig::default()
    }) {
        Ok(c) => c,
        Err(msg) => {
            assert_eq!(msg, "");
            return;
        }
    };

    assert_eq!(ctrl.shift_bank(2), Ok(2));
    assert_eq!(
        ctrl.focus_track(12, AttentionTrigger::SelectionChanged),
        Ok(true)
    );

    assert_eq!(ctrl.push_spill(100, SpillKind::VcaMembers), Ok(1));
    assert_eq!(ctrl.slots[0].track_id, Some(100));
    assert_eq!(ctrl.slots[0].role, SlotRole::SpillMasterPinned);
    assert_eq!(ctrl.slots[1].track_id, Some(2));
    assert_eq!(ctrl.slots[1].role, SlotRole::SpillMember);
    assert_eq!(ctrl.slots[4].track_id, None);

    let dup = ctrl.push_spill(100, SpillKind::VcaMembers);
    assert!(dup.is_err());

    assert_eq!(ctrl.push_spill(200, SpillKind::FolderChildren), Ok(2));
    assert_eq!(ctrl.slots[0].track_id, Some(200));
    assert_eq!(ctrl.slots[1].track_id, Some(5));
    assert_eq!(ctrl.slots[4].track_id, Some(8));

    let overflow = ctrl.push_spill(100, SpillKind::FolderChildren);
    assert!(overflow.is_err());
    if let Err(e) = overflow {
        assert_eq!(e.code, EuconErrorCode::SpillDepthExceeded);
    }

    assert!(ctrl.pop_spill().is_ok());
    assert_eq!(ctrl.spill_stack.len(), 1);
    assert_eq!(ctrl.slots[0].track_id, Some(100));

    assert!(ctrl.pop_spill().is_ok());
    assert_eq!(ctrl.spill_stack.len(), 0);
    assert_eq!(ctrl.slots[0].track_id, Some(7));
    assert_eq!(ctrl.attention.active_track, Some(12));

    let empty = ctrl.pop_spill();
    assert!(empty.is_err());
    if let Err(e) = empty {
        assert_eq!(e.code, EuconErrorCode::SpillStackEmpty);
    }
}

#[test]
fn motorized_fader_touch_debounce_and_echo_dedup() {
    let config = TouchDebounceConfig {
        touch_sensitivity_delta: 10,
        release_debounce_ms: 40,
        echo_guard_ms: 100,
        echo_tolerance_raw: 16,
        min_move_interval_ms: 5,
    };
    assert!(config.validate().is_ok());

    let mut tracker = SlotTouchTracker::default();
    tracker.on_touch_down(100);
    assert_eq!(tracker.state, MotorTouchState::Touched);

    assert_eq!(tracker.on_local_fader_move(8000, 100, &config), Ok(true));
    assert_eq!(tracker.on_local_fader_move(8005, 110, &config), Ok(false));
    assert_eq!(tracker.on_local_fader_move(8020, 102, &config), Ok(false));
    assert_eq!(tracker.on_local_fader_move(8020, 110, &config), Ok(true));

    assert_eq!(
        tracker.on_host_feedback(8024, 115, &config),
        Ok(FeedbackDecision::SuppressWhileTouched)
    );

    tracker.on_touch_up(120, &config);
    assert_eq!(
        tracker.on_host_feedback(8025, 130, &config),
        Ok(FeedbackDecision::SuppressEcho)
    );
    assert_eq!(
        tracker.on_host_feedback(9500, 170, &config),
        Ok(FeedbackDecision::ApplyMotor(9500))
    );
    assert_eq!(tracker.state, MotorTouchState::Released);
    assert_eq!(
        tracker.on_host_feedback(9500, 220, &config),
        Ok(FeedbackDecision::SuppressEcho)
    );
    assert_eq!(tracker.accepted_local_moves, 2);
    assert_eq!(tracker.accepted_motor_updates, 1);
    assert_eq!(tracker.suppressed_echo_count, 3);
}

#[test]
fn fader_14bit_pack_unpack_and_taper_roundtrip() {
    let curve = FaderCurve14Bit::default();

    let packed = FaderCurve14Bit::pack_msb_lsb(96, 0);
    assert_eq!(packed, Ok(12288));
    assert_eq!(FaderCurve14Bit::unpack_msb_lsb(12288), Ok((96, 0)));
    assert!(FaderCurve14Bit::pack_msb_lsb(128, 0).is_err());
    assert!(FaderCurve14Bit::unpack_msb_lsb(16384).is_err());

    assert_eq!(FaderCurve14Bit::normalized_to_raw(0.0), Ok(0));
    assert_eq!(FaderCurve14Bit::normalized_to_raw(1.0), Ok(16383));
    assert!(FaderCurve14Bit::normalized_to_raw(1.2).is_err());
    assert!(FaderCurve14Bit::normalized_to_raw(f64::NAN).is_err());

    assert_eq!(curve.apply_unity_snap(12280), Ok(12288));
    assert_eq!(curve.apply_unity_snap(12350), Ok(12350));

    let unity_db = curve.raw_to_db(12288);
    assert_eq!(unity_db, Ok(0.0));
    assert_eq!(curve.db_to_raw(0.0), Ok(12288));
    assert_eq!(curve.db_to_raw(-120.0), Ok(0));
    assert_eq!(curve.db_to_raw(24.0), Ok(16383));

    for target_db in [-60.0, -40.0, -20.0, -10.0, 0.0, 6.0, 12.0] {
        let raw = curve.db_to_raw(target_db);
        assert!(raw.is_ok());
        if let Ok(r) = raw {
            let back = curve.raw_to_db(r);
            assert!(back.is_ok());
            if let Ok(b) = back {
                assert!((b - target_db).abs() <= 0.1);
            }
        }
    }
}
