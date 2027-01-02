use super::{
    CascadeConfig, CascadeConflictKind, CascadeError, ChannelId, ChannelNode, DcaGroup, DcaId,
    EffectiveMuteReason, MixerCascadeEngine, SafeLockFlags, SoloBusMode, SoloPolicy,
};

fn build_basic_engine() -> MixerCascadeEngine {
    let mut engine = MixerCascadeEngine::new(CascadeConfig::default());
    for id in 1..=4 {
        let mut ch = ChannelNode::new(ChannelId(id));
        ch.fader_db = -3.0 * (id as f64);
        assert!(engine.register_channel(ch).is_ok());
    }
    let mut dca = DcaGroup::new(DcaId(10));
    dca.fader_offset_db = -2.0;
    dca.members.insert(ChannelId(1));
    dca.members.insert(ChannelId(2));
    assert!(engine.register_dca(dca).is_ok());
    engine
}

#[test]
fn dca_mute_cascades_to_members_and_respects_mute_safe() {
    let mut engine = build_basic_engine();
    assert!(
        engine
            .set_channel_safe(
                ChannelId(2),
                SafeLockFlags {
                    solo_safe: false,
                    mute_safe: true,
                    dca_lock: false,
                },
            )
            .is_ok()
    );
    assert!(engine.set_dca_mute(DcaId(10), true).is_ok());

    let res = engine.resolve();
    assert!(res.is_ok());
    let resolved = match res {
        Ok(value) => value,
        Err(_) => return,
    };

    let ch1 = resolved.channels.get(&ChannelId(1));
    assert!(matches!(
        ch1.map(|c| (c.effective_muted, c.mute_reason)),
        Some((true, EffectiveMuteReason::DcaMute(DcaId(10))))
    ));

    let ch2 = resolved.channels.get(&ChannelId(2));
    assert!(matches!(
        ch2.map(|c| (c.effective_muted, c.protected_by_mute_safe)),
        Some((false, true))
    ));
    assert!(
        resolved
            .conflicts
            .iter()
            .any(|c| c.kind == CascadeConflictKind::MuteSafeBlockedDcaMute)
    );
}

#[test]
fn direct_mute_overrides_solo_and_records_combined_dca_reason() {
    let mut engine = build_basic_engine();
    assert!(engine.set_channel_mute(ChannelId(1), true).is_ok());
    assert!(engine.set_dca_mute(DcaId(10), true).is_ok());
    let conflicts =
        engine.toggle_channel_solo(ChannelId(1), true, SoloBusMode::Sip, SoloPolicy::Exclusive);
    assert!(conflicts.is_ok());

    let res = engine.resolve();
    assert!(res.is_ok());
    let resolved = match res {
        Ok(value) => value,
        Err(_) => return,
    };

    let ch1 = resolved.channels.get(&ChannelId(1));
    assert!(matches!(
        ch1.map(|c| (c.effective_muted, c.mute_reason, c.effective_solo)),
        Some((true, EffectiveMuteReason::BothDirectAndDca(DcaId(10)), true))
    ));
}

#[test]
fn sip_implicitly_mutes_non_soloed_except_solo_safe() {
    let mut engine = build_basic_engine();
    assert!(
        engine
            .set_channel_safe(
                ChannelId(4),
                SafeLockFlags {
                    solo_safe: true,
                    mute_safe: false,
                    dca_lock: false,
                },
            )
            .is_ok()
    );
    assert!(
        engine
            .toggle_channel_solo(ChannelId(1), true, SoloBusMode::Sip, SoloPolicy::Exclusive)
            .is_ok()
    );

    let res = engine.resolve();
    assert!(res.is_ok());
    let resolved = match res {
        Ok(value) => value,
        Err(_) => return,
    };

    assert!(resolved.monitor_bus.sip_active);
    assert_eq!(resolved.monitor_bus.active_mode, Some(SoloBusMode::Sip));
    assert!(matches!(
        resolved
            .channels
            .get(&ChannelId(1))
            .map(|c| c.effective_muted),
        Some(false)
    ));
    assert!(matches!(
        resolved.channels.get(&ChannelId(3)).map(|c| c.mute_reason),
        Some(EffectiveMuteReason::ImplicitSipMute)
    ));
    assert!(matches!(
        resolved
            .channels
            .get(&ChannelId(4))
            .map(|c| (c.effective_muted, c.protected_by_solo_safe)),
        Some((false, true))
    ));
    assert!(
        resolved
            .conflicts
            .iter()
            .any(|c| c.kind == CascadeConflictKind::SoloSafeProtectedSip)
    );
}

#[test]
fn exclusive_solo_preempts_previous_channel_and_dca_solo() {
    let mut engine = build_basic_engine();
    let first = engine.toggle_dca_solo(DcaId(10), true, SoloBusMode::Afl, SoloPolicy::Exclusive);
    assert!(matches!(first, Ok(ref list) if list.is_empty()));

    let second =
        engine.toggle_channel_solo(ChannelId(3), true, SoloBusMode::Pfl, SoloPolicy::Exclusive);
    assert!(matches!(second, Ok(ref list) if list.len() == 1));
    if let Ok(list) = second {
        assert_eq!(list[0].kind, CascadeConflictKind::ExclusiveSoloPreempted);
        assert_eq!(list[0].dca_id, Some(DcaId(10)));
    }

    let res = engine.resolve();
    assert!(res.is_ok());
    let resolved = match res {
        Ok(value) => value,
        Err(_) => return,
    };
    assert_eq!(resolved.active_solo_count, 1);
    assert_eq!(resolved.monitor_bus.active_mode, Some(SoloBusMode::Pfl));
    assert!(
        resolved
            .monitor_bus
            .pre_fader_channels
            .contains(&ChannelId(3))
    );
}

#[test]
fn additive_mixed_afl_and_pfl_converges_monitor_bus_to_afl() {
    let mut engine = build_basic_engine();
    assert!(
        engine
            .toggle_channel_solo(ChannelId(1), true, SoloBusMode::Pfl, SoloPolicy::Additive)
            .is_ok()
    );
    assert!(
        engine
            .toggle_channel_solo(ChannelId(2), true, SoloBusMode::Afl, SoloPolicy::Additive)
            .is_ok()
    );

    let res = engine.resolve();
    assert!(res.is_ok());
    let resolved = match res {
        Ok(value) => value,
        Err(_) => return,
    };
    assert!(!resolved.monitor_bus.sip_active);
    assert_eq!(resolved.monitor_bus.active_mode, Some(SoloBusMode::Afl));
    assert!(
        resolved
            .monitor_bus
            .pre_fader_channels
            .contains(&ChannelId(1))
    );
    assert!(
        resolved
            .monitor_bus
            .after_fader_channels
            .contains(&ChannelId(2))
    );
    assert!(
        resolved
            .conflicts
            .iter()
            .any(|c| c.kind == CascadeConflictKind::MixedSoloModeFallbackToAfl)
    );
}

#[test]
fn nested_dca_fader_offset_and_cycle_rejection() {
    let mut engine = build_basic_engine();
    let mut parent = DcaGroup::new(DcaId(20));
    parent.fader_offset_db = -1.5;
    assert!(engine.register_dca(parent).is_ok());
    assert!(engine.set_dca_parent(DcaId(10), Some(DcaId(20))).is_ok());

    let res = engine.resolve();
    assert!(res.is_ok());
    let resolved = match res {
        Ok(value) => value,
        Err(_) => return,
    };
    if let Some(ch1) = resolved.channels.get(&ChannelId(1)) {
        assert!((ch1.effective_fader_db - (-6.5)).abs() < 1e-9);
        assert!(ch1.contributing_dcas.contains(&DcaId(10)));
        assert!(ch1.contributing_dcas.contains(&DcaId(20)));
    }

    let cycle_err = engine.set_dca_parent(DcaId(20), Some(DcaId(10)));
    assert!(matches!(cycle_err, Err(CascadeError::DcaCycleDetected(_))));
    assert!(engine.resolve().is_ok());
}

#[test]
fn dca_lock_rejects_member_mutation_with_chinese_error() {
    let mut engine = build_basic_engine();
    assert!(
        engine
            .set_channel_safe(
                ChannelId(1),
                SafeLockFlags {
                    solo_safe: false,
                    mute_safe: false,
                    dca_lock: true,
                },
            )
            .is_ok()
    );

    let err = engine.remove_member(DcaId(10), ChannelId(1));
    assert!(matches!(
        err,
        Err(CascadeError::DcaMemberLocked {
            dca: DcaId(10),
            channel: ChannelId(1)
        })
    ));
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("DCA 成员锁"));
    }
}

#[test]
fn clear_all_solos_and_mutes_restores_clean_state() {
    let mut engine = build_basic_engine();
    assert!(engine.set_dca_mute(DcaId(10), true).is_ok());
    assert!(
        engine
            .toggle_channel_solo(ChannelId(3), true, SoloBusMode::Sip, SoloPolicy::Exclusive)
            .is_ok()
    );
    engine.clear_all_mutes();
    engine.clear_all_solos();

    let res = engine.resolve();
    assert!(res.is_ok());
    let resolved = match res {
        Ok(value) => value,
        Err(_) => return,
    };
    assert_eq!(resolved.active_solo_count, 0);
    assert_eq!(resolved.muted_channel_count, 0);
    assert_eq!(resolved.monitor_bus.active_mode, None);
}
