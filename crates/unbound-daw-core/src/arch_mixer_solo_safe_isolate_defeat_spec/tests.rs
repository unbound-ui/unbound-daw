use super::*;

fn setup_basic_mixer() -> SoloSafeMatrix {
    let mut matrix = SoloSafeMatrix::new(SoloMode::InPlace);
    let _ = matrix.register_channel(ChannelDescriptor {
        id: ChannelId(1),
        name: String::from("主唱"),
        kind: ChannelKind::Audio,
        default_solo_safe: false,
    });
    let _ = matrix.register_channel(ChannelDescriptor {
        id: ChannelId(2),
        name: String::from("吉他"),
        kind: ChannelKind::Audio,
        default_solo_safe: false,
    });
    let _ = matrix.register_channel(ChannelDescriptor {
        id: ChannelId(10),
        name: String::from("混响返回"),
        kind: ChannelKind::FxReturn,
        default_solo_safe: false,
    });
    let _ = matrix.register_channel(ChannelDescriptor {
        id: ChannelId(99),
        name: String::from("主总线"),
        kind: ChannelKind::Master,
        default_solo_safe: false,
    });
    matrix
}

#[test]
fn master_invariant_locks_solo_safe_permanently() {
    let mut matrix = setup_basic_mixer();
    let master = matrix.channel_state(ChannelId(99));
    assert!(master.is_some());
    if let Some(ch) = master {
        assert!(ch.solo_safe_locked);
        assert!(
            ch.protection_origins
                .contains(&ProtectionOrigin::MasterInvariant)
        );
    }
    let disable_err = matrix.set_solo_safe(ChannelId(99), false);
    assert_eq!(
        disable_err,
        Err(SoloSafeError::MasterCannotDisableSoloSafe {
            channel_id: ChannelId(99)
        })
    );
    let solo_err = matrix.set_solo(ChannelId(99), true);
    assert_eq!(
        solo_err,
        Err(SoloSafeError::SoloSafeLockedCannotSolo {
            channel_id: ChannelId(99)
        })
    );
}

#[test]
fn fx_return_auto_link_protects_and_releases_cleanly() {
    let mut matrix = setup_basic_mixer();
    assert!(matrix.protected_fx_returns().is_empty());

    let res = matrix.add_fx_send_link(FxSendLink {
        source: ChannelId(1),
        target_return: ChannelId(10),
        pre_fader: false,
        enabled: true,
    });
    assert!(res.is_ok());
    assert!(matrix.protected_fx_returns().contains(&ChannelId(10)));

    assert!(matrix.set_solo(ChannelId(1), true).is_ok());
    assert_eq!(matrix.is_channel_audible(ChannelId(1)), Ok(true));
    assert_eq!(matrix.is_channel_audible(ChannelId(2)), Ok(false));
    assert_eq!(matrix.is_channel_audible(ChannelId(10)), Ok(true));
    assert_eq!(matrix.is_channel_audible(ChannelId(99)), Ok(true));

    assert!(
        matrix
            .set_fx_send_enabled(ChannelId(1), ChannelId(10), false)
            .is_ok()
    );
    assert!(matrix.protected_fx_returns().is_empty());
    assert_eq!(matrix.is_channel_audible(ChannelId(10)), Ok(false));

    assert!(
        matrix
            .set_fx_send_enabled(ChannelId(1), ChannelId(10), true)
            .is_ok()
    );
    assert!(matrix.protected_fx_returns().contains(&ChannelId(10)));
    assert_eq!(matrix.is_channel_audible(ChannelId(10)), Ok(true));

    assert!(
        matrix
            .remove_fx_send_link(ChannelId(1), ChannelId(10))
            .is_ok()
    );
    assert!(matrix.protected_fx_returns().is_empty());
}

#[test]
fn manual_mute_overrides_solo_safe_audibility() {
    let mut matrix = setup_basic_mixer();
    assert!(matrix.set_solo_safe(ChannelId(2), true).is_ok());
    assert!(matrix.set_solo(ChannelId(1), true).is_ok());
    assert_eq!(matrix.is_channel_audible(ChannelId(2)), Ok(true));

    assert!(matrix.set_manual_mute(ChannelId(2), true).is_ok());
    assert_eq!(matrix.is_channel_audible(ChannelId(2)), Ok(false));
    if let Some(ch) = matrix.channel_state(ChannelId(2)) {
        assert_eq!(ch.mute_reason, MuteReason::Manual);
    }
}

#[test]
fn global_solo_defeat_and_clear_preserve_locks() {
    let mut matrix = setup_basic_mixer();
    assert!(matrix.set_solo_safe(ChannelId(10), true).is_ok());
    assert!(matrix.set_solo(ChannelId(1), true).is_ok());
    assert!(matrix.is_any_solo_active());
    assert_eq!(matrix.is_channel_audible(ChannelId(2)), Ok(false));

    assert!(matrix.set_global_solo_defeat(true).is_ok());
    assert!(!matrix.is_any_solo_active());
    assert_eq!(matrix.is_channel_audible(ChannelId(2)), Ok(true));

    let report = matrix.clear_all_solo(SoloClearPolicy::ClearAllAndResetDefeat);
    assert!(!matrix.global_solo_defeat());
    assert!(report.cleared_channels.contains(&ChannelId(1)));
    assert!(report.preserved_safe_locks.contains(&ChannelId(10)));
    assert!(report.preserved_safe_locks.contains(&ChannelId(99)));
    assert!(!report.any_solo_after);
}

#[test]
fn clear_with_snapshot_and_restore_work() {
    let mut matrix = setup_basic_mixer();
    assert!(matrix.set_solo(ChannelId(1), true).is_ok());
    let report = matrix.clear_all_solo(SoloClearPolicy::ClearWithSnapshot);
    assert!(report.any_solo_before);
    assert!(!report.any_solo_after);

    let snap = matrix.last_snapshot().cloned();
    assert!(snap.is_some());
    if let Some(saved) = snap {
        assert!(matrix.restore_solo_snapshot(&saved).is_ok());
        assert_eq!(matrix.active_solo_count(), 1);
        assert_eq!(matrix.is_channel_audible(ChannelId(2)), Ok(false));
    }
}

#[test]
fn error_paths_are_chinese_and_validated() {
    let mut matrix = setup_basic_mixer();
    let dup = matrix.register_channel(ChannelDescriptor {
        id: ChannelId(1),
        name: String::from("重复"),
        kind: ChannelKind::Audio,
        default_solo_safe: false,
    });
    assert_eq!(
        dup,
        Err(SoloSafeError::DuplicateChannel {
            channel_id: ChannelId(1)
        })
    );

    let empty = matrix.register_channel(ChannelDescriptor {
        id: ChannelId(3),
        name: String::from("   "),
        kind: ChannelKind::Audio,
        default_solo_safe: false,
    });
    assert_eq!(
        empty,
        Err(SoloSafeError::EmptyChannelName {
            channel_id: ChannelId(3)
        })
    );

    let bad_target = matrix.add_fx_send_link(FxSendLink {
        source: ChannelId(1),
        target_return: ChannelId(2),
        pre_fader: true,
        enabled: true,
    });
    assert_eq!(
        bad_target,
        Err(SoloSafeError::InvalidFxReturnTarget {
            channel_id: ChannelId(2),
            actual_kind: ChannelKind::Audio
        })
    );

    let self_link = matrix.add_fx_send_link(FxSendLink {
        source: ChannelId(10),
        target_return: ChannelId(10),
        pre_fader: false,
        enabled: true,
    });
    assert_eq!(
        self_link,
        Err(SoloSafeError::SelfSendLinkNotAllowed {
            channel_id: ChannelId(10)
        })
    );

    if let Err(err) = bad_target {
        assert!(err.to_string().contains("效果返回轨"));
    }
}

#[test]
fn unregister_blocked_while_linked() {
    let mut matrix = setup_basic_mixer();
    assert!(
        matrix
            .add_fx_send_link(FxSendLink {
                source: ChannelId(1),
                target_return: ChannelId(10),
                pre_fader: false,
                enabled: true,
            })
            .is_ok()
    );
    let err = matrix.unregister_channel(ChannelId(10));
    assert_eq!(
        err,
        Err(SoloSafeError::ChannelStillReferencedByLinks {
            channel_id: ChannelId(10),
            link_count: 1
        })
    );
    assert!(
        matrix
            .remove_fx_send_link(ChannelId(1), ChannelId(10))
            .is_ok()
    );
    assert!(matrix.unregister_channel(ChannelId(10)).is_ok());
}
