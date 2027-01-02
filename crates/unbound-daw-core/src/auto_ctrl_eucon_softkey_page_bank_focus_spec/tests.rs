use super::{
    EuconBankAlignPolicy, EuconChannelEntry, EuconFocusLockMode, EuconSoftkeyBinding,
    EuconSoftkeyPage, EuconSurfaceZone, EuconSyncConfig, EuconSyncCoordinator,
    EuconSyncDisposition, EuconSyncError, EuconSyncEvent,
};
use std::collections::BTreeMap;

fn make_page(
    page_id: &str,
    title: &str,
    order_index: u16,
    bank_context_sensitive: bool,
) -> Result<EuconSoftkeyPage, EuconSyncError> {
    EuconSoftkeyPage::new(
        page_id.to_string(),
        title.to_string(),
        order_index,
        bank_context_sensitive,
    )
}

fn make_channels(count: u32) -> Result<BTreeMap<u32, EuconChannelEntry>, EuconSyncError> {
    let mut map = BTreeMap::new();
    for i in 0..count {
        let tid = 100 + i;
        let entry =
            EuconChannelEntry::new(tid, i, format!("轨道 {}", i + 1), true, false, false, false)?;
        map.insert(tid, entry);
    }
    Ok(map)
}

fn make_coordinator(bank_width: usize) -> Result<EuconSyncCoordinator, EuconSyncError> {
    let cfg = EuconSyncConfig {
        bank_width,
        max_softkey_slots_per_page: 12,
        max_overlay_depth: 3,
        bank_align_policy: EuconBankAlignPolicy::SnapToBankBoundary,
        follow_focus_when_unlocked: true,
        hide_unavailable_locked_bindings: false,
    };
    let mut p0 = make_page("mix_main", "混音主页", 0, true)?;
    p0.insert_binding(
        EuconSoftkeyBinding::new(
            0,
            "cmd.mute_all".to_string(),
            "全部静音".to_string(),
            EuconSurfaceZone::MainSoftkeys,
            1,
            false,
            false,
        )?,
        12,
    )?;
    p0.insert_binding(
        EuconSoftkeyBinding::new(
            1,
            "cmd.focus_eq".to_string(),
            "锁定均衡".to_string(),
            EuconSurfaceZone::TrackSoftkeys,
            4,
            true,
            true,
        )?,
        12,
    )?;
    let mut coord = EuconSyncCoordinator::new(cfg, p0)?;
    coord.register_page(make_page("edit_main", "编辑主页", 1, false)?)?;
    coord.register_page(make_page("auto_page", "自动化页", 2, true)?)?;
    coord.reconcile_channels(make_channels(20)?)?;
    Ok(coord)
}

#[test]
fn test_config_validation_rejects_invalid_bounds() {
    let mut cfg = EuconSyncConfig::default();
    cfg.bank_width = 0;
    assert!(matches!(
        cfg.validate(),
        Err(EuconSyncError::InvalidConfig(_))
    ));
    cfg.bank_width = 65;
    assert!(matches!(
        cfg.validate(),
        Err(EuconSyncError::InvalidConfig(_))
    ));
    cfg.bank_width = 8;
    cfg.max_softkey_slots_per_page = 0;
    assert!(matches!(
        cfg.validate(),
        Err(EuconSyncError::InvalidConfig(_))
    ));
    cfg.max_softkey_slots_per_page = 12;
    cfg.max_overlay_depth = 0;
    assert!(matches!(
        cfg.validate(),
        Err(EuconSyncError::InvalidConfig(_))
    ));
}

#[test]
fn test_page_switching_and_wrapping_order() -> Result<(), EuconSyncError> {
    let mut coord = make_coordinator(8)?;
    assert_eq!(coord.active_page_id(), "mix_main");
    let next = coord.step_page(1)?;
    assert_eq!(next, "edit_main");
    let next2 = coord.step_page(1)?;
    assert_eq!(next2, "auto_page");
    let wrapped = coord.step_page(1)?;
    assert_eq!(wrapped, "mix_main");
    let prev = coord.step_page(-1)?;
    assert_eq!(prev, "auto_page");
    assert_eq!(
        coord.switch_page("auto_page")?,
        EuconSyncDisposition::NoChange
    );
    assert!(matches!(
        coord.switch_page("missing"),
        Err(EuconSyncError::PageNotFound(_))
    ));
    coord.validate_invariants()?;
    Ok(())
}

#[test]
fn test_overlay_stack_push_pop_and_depth_limit() -> Result<(), EuconSyncError> {
    let mut coord = make_coordinator(8)?;
    coord.push_overlay_page("edit_main")?;
    assert_eq!(coord.effective_page_id(), "edit_main");
    coord.push_overlay_page("auto_page")?;
    coord.push_overlay_page("mix_main")?;
    assert!(matches!(
        coord.push_overlay_page("edit_main"),
        Err(EuconSyncError::OverlayDepthExceeded { max_depth: 3 })
    ));
    assert_eq!(coord.pop_overlay_page()?, "mix_main");
    assert_eq!(coord.effective_page_id(), "auto_page");
    assert_eq!(coord.pop_overlay_page()?, "auto_page");
    assert_eq!(coord.pop_overlay_page()?, "edit_main");
    assert!(matches!(
        coord.pop_overlay_page(),
        Err(EuconSyncError::OverlayStackEmpty)
    ));
    assert_eq!(coord.effective_page_id(), "mix_main");
    coord.validate_invariants()?;
    Ok(())
}

#[test]
fn test_unlocked_focus_snaps_bank_window_to_boundary() -> Result<(), EuconSyncError> {
    let mut coord = make_coordinator(8)?;
    assert_eq!(coord.apply_daw_focus(111)?, EuconSyncDisposition::Applied);
    assert_eq!(coord.bank_offset(), 8);
    let snap = coord.snapshot()?;
    assert_eq!(
        snap.bank_window.visible_track_ids,
        vec![108, 109, 110, 111, 112, 113, 114, 115]
    );
    assert_eq!(coord.apply_daw_focus(119)?, EuconSyncDisposition::Applied);
    assert_eq!(coord.bank_offset(), 12);
    assert_eq!(coord.apply_daw_focus(119)?, EuconSyncDisposition::NoChange);
    coord.validate_invariants()?;
    Ok(())
}

#[test]
fn test_minimal_nudge_policy_shifts_just_enough() -> Result<(), EuconSyncError> {
    let cfg = EuconSyncConfig {
        bank_width: 4,
        max_softkey_slots_per_page: 12,
        max_overlay_depth: 3,
        bank_align_policy: EuconBankAlignPolicy::MinimalNudge,
        follow_focus_when_unlocked: true,
        hide_unavailable_locked_bindings: false,
    };
    let mut coord = EuconSyncCoordinator::new(cfg, make_page("main", "主页", 0, true)?)?;
    coord.reconcile_channels(make_channels(10)?)?;
    coord.apply_daw_focus(105)?;
    assert_eq!(coord.bank_offset(), 2);
    coord.apply_daw_focus(101)?;
    assert_eq!(coord.bank_offset(), 1);
    coord.validate_invariants()?;
    Ok(())
}

#[test]
fn test_track_lock_and_bank_lock_suppress_and_block() -> Result<(), EuconSyncError> {
    let mut coord = make_coordinator(8)?;
    coord.apply_daw_focus(102)?;
    coord.set_focus_lock_mode(EuconFocusLockMode::TrackLocked, None)?;
    assert_eq!(coord.locked_track_id(), Some(102));
    let snap_locked = coord.snapshot()?;
    assert!(snap_locked.resolved_softkeys.iter().all(|k| k.enabled));
    assert_eq!(
        coord.apply_daw_focus(115)?,
        EuconSyncDisposition::SuppressedByTrackLock
    );
    assert_eq!(coord.focused_track_id(), Some(102));
    assert_eq!(coord.bank_offset(), 0);

    coord.set_focus_lock_mode(EuconFocusLockMode::BankLocked, None)?;
    assert_eq!(coord.locked_track_id(), None);
    let snap_unlocked_track = coord.snapshot()?;
    assert_eq!(snap_unlocked_track.resolved_softkeys.len(), 2);
    assert!(!snap_unlocked_track.resolved_softkeys[1].enabled);
    assert_eq!(
        coord.apply_daw_focus(115)?,
        EuconSyncDisposition::SuppressedByBankLock
    );
    assert_eq!(coord.focused_track_id(), Some(115));
    assert_eq!(coord.bank_offset(), 0);
    assert!(matches!(
        coord.step_bank(1),
        Err(EuconSyncError::BankLocked {
            mode: EuconFocusLockMode::BankLocked
        })
    ));
    assert!(matches!(
        coord.nudge_bank(1),
        Err(EuconSyncError::BankLocked {
            mode: EuconFocusLockMode::BankLocked
        })
    ));
    coord.validate_invariants()?;
    Ok(())
}

#[test]
fn test_removing_locked_track_auto_unlocks_and_emits_event() -> Result<(), EuconSyncError> {
    let mut coord = make_coordinator(8)?;
    coord.set_focus_lock_mode(EuconFocusLockMode::DualLocked, Some(118))?;
    coord.clear_events();
    let reduced = make_channels(10)?;
    coord.reconcile_channels(reduced)?;
    assert_eq!(coord.focus_lock_mode(), EuconFocusLockMode::BankLocked);
    assert_eq!(coord.locked_track_id(), None);
    assert_eq!(coord.bank_offset(), 0);
    assert!(coord.events().iter().any(|e| matches!(
        e,
        EuconSyncEvent::LockedTrackRemoved {
            removed_track_id: 118,
            ..
        }
    )));
    coord.validate_invariants()?;
    Ok(())
}

#[test]
fn test_remote_sync_revision_conflict_and_fingerprint_determinism() -> Result<(), EuconSyncError> {
    let mut coord = make_coordinator(8)?;
    let rev = coord.revision();
    let fp1 = coord.canonical_fingerprint();
    let fp2 = coord.canonical_fingerprint();
    assert_eq!(fp1, fp2);
    assert!(matches!(
        coord.apply_remote_sync(rev.saturating_sub(1), "edit_main", Some(103)),
        Err(EuconSyncError::RevisionConflict { .. })
    ));
    assert_eq!(coord.metrics().remote_conflicts, 1);
    let snap = coord.apply_remote_sync(rev, "edit_main", Some(103))?;
    assert_eq!(snap.active_page_id, "edit_main");
    assert_eq!(snap.focused_track_id, Some(103));
    assert_ne!(snap.fingerprint, fp1);
    coord.validate_invariants()?;
    Ok(())
}

#[test]
fn test_hide_unavailable_locked_bindings_and_bank_stepping() -> Result<(), EuconSyncError> {
    let mut cfg = EuconSyncConfig::default();
    cfg.bank_width = 8;
    cfg.hide_unavailable_locked_bindings = true;
    let mut p0 = make_page("main", "主页", 0, true)?;
    p0.insert_binding(
        EuconSoftkeyBinding::new(
            0,
            "cmd.free".to_string(),
            "自由键".to_string(),
            EuconSurfaceZone::MainSoftkeys,
            0,
            false,
            false,
        )?,
        12,
    )?;
    p0.insert_binding(
        EuconSoftkeyBinding::new(
            1,
            "cmd.lock_only".to_string(),
            "锁定专用键".to_string(),
            EuconSurfaceZone::TrackSoftkeys,
            2,
            false,
            true,
        )?,
        12,
    )?;
    let mut coord = EuconSyncCoordinator::new(cfg, p0)?;
    coord.reconcile_channels(make_channels(16)?)?;
    assert_eq!(coord.snapshot()?.resolved_softkeys.len(), 1);
    assert_eq!(coord.step_bank(1)?, 8);
    assert_eq!(coord.step_bank(5)?, 8);
    assert_eq!(coord.nudge_bank(-3)?, 5);
    assert_eq!(coord.nudge_bank(-100)?, 0);
    coord.validate_invariants()?;
    Ok(())
}
