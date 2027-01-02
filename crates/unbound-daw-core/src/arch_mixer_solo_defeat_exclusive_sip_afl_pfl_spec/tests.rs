use super::{
    ArbitrationError, ArbitrationPolicy, BusId, ChannelStripSpec, EffectiveAudibleState,
    ListeningMode, MixerSoloArbitrator, MonitorBusRoute, SoloDefeatSource, SoloGroupId,
    SoloLatchPolicy, StripId, StripKind, TapPoint,
};

fn build_basic_mixer() -> Result<MixerSoloArbitrator, ArbitrationError> {
    let policy = ArbitrationPolicy {
        auto_defeat_fx_returns: false,
        ..ArbitrationPolicy::default()
    };
    let mut arb = MixerSoloArbitrator::new(policy)?;
    let items = [
        (StripId(1), "底鼓", StripKind::AudioTrack, BusId(1)),
        (StripId(2), "军鼓", StripKind::AudioTrack, BusId(1)),
        (StripId(3), "贝斯", StripKind::AudioTrack, BusId(2)),
        (StripId(10), "鼓组母线", StripKind::SubGroup, BusId(1)),
        (StripId(20), "混响返回", StripKind::FxBus, BusId(3)),
        (StripId(99), "主母线", StripKind::MasterBus, BusId(0)),
    ];
    for (id, name, kind, bus) in items {
        arb.register_strip(ChannelStripSpec::new(id, name.to_string(), kind, bus))?;
    }
    arb.connect_route(StripId(1), StripId(10))?;
    arb.connect_route(StripId(2), StripId(10))?;
    arb.connect_route(StripId(10), StripId(99))?;
    arb.connect_route(StripId(3), StripId(99))?;
    arb.connect_route(StripId(20), StripId(99))?;
    Ok(arb)
}

#[test]
fn policy_validation_rejects_invalid_values() {
    let bad_limit = ArbitrationPolicy {
        max_concurrent_solos: 0,
        ..ArbitrationPolicy::default()
    };
    assert_eq!(
        MixerSoloArbitrator::new(bad_limit).err(),
        Some(ArbitrationError::InvalidSoloLimit)
    );

    let bad_pfl = ArbitrationPolicy {
        pfl_dim_main_db_tenths: -601,
        ..ArbitrationPolicy::default()
    };
    assert_eq!(
        MixerSoloArbitrator::new(bad_pfl).err(),
        Some(ArbitrationError::InvalidAttenuationDb { db_tenths: -601 })
    );

    let bad_afl = ArbitrationPolicy {
        afl_dim_main_db_tenths: 10,
        ..ArbitrationPolicy::default()
    };
    assert_eq!(
        MixerSoloArbitrator::new(bad_afl).err(),
        Some(ArbitrationError::InvalidAttenuationDb { db_tenths: 10 })
    );
}

#[test]
fn error_messages_are_simplified_chinese() {
    let err = ArbitrationError::MasterBusCannotSolo { strip_id: 99 };
    let text = format!("{}", err);
    assert!(text.contains("主母线"));
    assert!(text.contains("99"));

    let err_cycle = ArbitrationError::RoutingCycleDetected { strip_id: 5 };
    assert!(format!("{}", err_cycle).contains("环路"));

    let err_lock = ArbitrationError::ModeLockedBySystem {
        current_mode: ListeningMode::Pfl,
    };
    assert!(format!("{}", err_lock).contains("推子前监听"));
}

#[test]
fn topology_guards_duplicate_empty_self_and_cycle() -> Result<(), ArbitrationError> {
    let mut arb = build_basic_mixer()?;
    assert_eq!(
        arb.register_strip(ChannelStripSpec::new(
            StripId(1),
            "重复".to_string(),
            StripKind::AudioTrack,
            BusId(1),
        )),
        Err(ArbitrationError::DuplicateStrip { strip_id: 1 })
    );
    assert_eq!(
        arb.register_strip(ChannelStripSpec::new(
            StripId(50),
            "   ".to_string(),
            StripKind::AudioTrack,
            BusId(1),
        )),
        Err(ArbitrationError::EmptyStripName { strip_id: 50 })
    );
    assert_eq!(
        arb.connect_route(StripId(1), StripId(1)),
        Err(ArbitrationError::SelfRouteForbidden { strip_id: 1 })
    );
    assert_eq!(
        arb.connect_route(StripId(99), StripId(1)),
        Err(ArbitrationError::RoutingCycleDetected { strip_id: 1 })
    );
    assert_eq!(
        arb.set_fader_db_tenths(StripId(1), 500),
        Err(ArbitrationError::InvalidFaderLevel { db_tenths: 500 })
    );
    Ok(())
}

#[test]
fn master_bus_cannot_solo() -> Result<(), ArbitrationError> {
    let mut arb = build_basic_mixer()?;
    let res = arb.set_solo(StripId(99), true, false);
    assert_eq!(
        res,
        Err(ArbitrationError::MasterBusCannotSolo { strip_id: 99 })
    );
    arb.validate_invariants()
}

#[test]
fn sip_solo_mutes_unrelated_and_propagates_downstream_defeat() -> Result<(), ArbitrationError> {
    let mut arb = build_basic_mixer()?;
    let snap = arb.set_solo(StripId(1), true, false)?;
    assert_eq!(snap.mode, ListeningMode::Sip);
    assert_eq!(snap.monitor_route, MonitorBusRoute::MainProgram);
    assert_eq!(snap.main_dim_db_tenths, 0);
    assert_eq!(
        snap.strip_decisions
            .get(&StripId(1))
            .map(|d| d.audible_state),
        Some(EffectiveAudibleState::AudibleDirectSolo)
    );
    assert_eq!(
        snap.strip_decisions
            .get(&StripId(2))
            .map(|d| d.audible_state),
        Some(EffectiveAudibleState::MutedBySolo)
    );
    assert_eq!(
        snap.strip_decisions
            .get(&StripId(3))
            .map(|d| d.audible_state),
        Some(EffectiveAudibleState::MutedBySolo)
    );
    assert_eq!(
        snap.strip_decisions
            .get(&StripId(10))
            .map(|d| d.audible_state),
        Some(EffectiveAudibleState::AudibleByLink)
    );
    assert_eq!(
        snap.strip_decisions
            .get(&StripId(99))
            .map(|d| d.audible_state),
        Some(EffectiveAudibleState::AudibleByDefeat)
    );
    assert_eq!(snap.muted_by_solo_count, 3);
    Ok(())
}

#[test]
fn solo_bus_propagates_upstream_sources() -> Result<(), ArbitrationError> {
    let mut arb = build_basic_mixer()?;
    let snap = arb.set_solo(StripId(10), true, false)?;
    let kick = snap.strip_decisions.get(&StripId(1));
    assert_eq!(
        kick.map(|d| d.audible_state),
        Some(EffectiveAudibleState::AudibleByLink)
    );
    assert!(matches!(
        kick.map(|d| d
            .defeat_sources
            .contains(&SoloDefeatSource::UpstreamAutoPropagated)),
        Some(true)
    ));
    assert_eq!(
        snap.strip_decisions
            .get(&StripId(3))
            .map(|d| d.audible_state),
        Some(EffectiveAudibleState::MutedBySolo)
    );
    Ok(())
}

#[test]
fn manual_defeat_survives_sip_and_clear_all_solo() -> Result<(), ArbitrationError> {
    let mut arb = build_basic_mixer()?;
    arb.set_manual_defeat(StripId(20), true)?;
    let snap = arb.set_solo(StripId(1), true, false)?;
    assert_eq!(
        snap.strip_decisions
            .get(&StripId(20))
            .map(|d| d.audible_state),
        Some(EffectiveAudibleState::AudibleByDefeat)
    );
    let cleared = arb.clear_all_solos();
    assert!(cleared.active_solo_strips.is_empty());
    assert!(cleared.defeated_strips.contains(&StripId(20)));
    Ok(())
}

#[test]
fn sidechain_source_stays_alive_when_target_soloed() -> Result<(), ArbitrationError> {
    let mut arb = build_basic_mixer()?;
    arb.connect_sidechain(StripId(1), StripId(3))?;
    let snap = arb.set_solo(StripId(3), true, false)?;
    let kick = snap.strip_decisions.get(&StripId(1));
    assert_eq!(
        kick.map(|d| d.audible_state),
        Some(EffectiveAudibleState::AudibleByLink)
    );
    assert!(matches!(
        kick.map(|d| d
            .defeat_sources
            .contains(&SoloDefeatSource::UpstreamAutoPropagated)),
        Some(true)
    ));
    Ok(())
}

#[test]
fn exclusive_and_additive_latch_policies() -> Result<(), ArbitrationError> {
    let mut arb = build_basic_mixer()?;
    arb.set_solo(StripId(1), true, false)?;
    let snap_add = arb.set_solo(StripId(3), true, false)?;
    assert_eq!(snap_add.active_solo_strips.len(), 2);

    let snap_override = arb.set_solo(StripId(2), true, true)?;
    assert_eq!(snap_override.active_solo_strips.len(), 1);
    assert!(snap_override.active_solo_strips.contains(&StripId(2)));

    arb.set_latch_policy(SoloLatchPolicy::Exclusive);
    let snap_excl = arb.set_solo(StripId(3), true, false)?;
    assert_eq!(snap_excl.active_solo_strips.len(), 1);
    assert!(snap_excl.active_solo_strips.contains(&StripId(3)));
    Ok(())
}

#[test]
fn solo_group_links_members() -> Result<(), ArbitrationError> {
    let mut arb = build_basic_mixer()?;
    arb.bind_solo_group(SoloGroupId(7), StripId(1))?;
    arb.bind_solo_group(SoloGroupId(7), StripId(2))?;
    let snap = arb.set_solo(StripId(1), true, false)?;
    assert!(snap.active_solo_strips.contains(&StripId(1)));
    assert!(snap.active_solo_strips.contains(&StripId(2)));
    let snap_off = arb.toggle_solo(StripId(2), false)?;
    assert!(snap_off.active_solo_strips.is_empty());
    Ok(())
}

#[test]
fn afl_mode_uses_after_fader_tap_and_dims_main() -> Result<(), ArbitrationError> {
    let mut arb = build_basic_mixer()?;
    arb.set_fader_db_tenths(StripId(1), -60)?;
    arb.set_listening_mode(ListeningMode::Afl)?;
    let snap = arb.set_solo(StripId(1), true, false)?;
    assert_eq!(snap.monitor_route, MonitorBusRoute::DimmedMainPlusCue);
    assert_eq!(snap.main_dim_db_tenths, -120);
    let kick = snap.strip_decisions.get(&StripId(1));
    assert_eq!(kick.map(|d| d.tap_point), Some(TapPoint::AfterFaderListen));
    assert_eq!(kick.map(|d| d.effective_gain_db_tenths), Some(-60));
    assert_eq!(kick.map(|d| d.listen_bus_active), Some(true));

    let bass = snap.strip_decisions.get(&StripId(3));
    assert_eq!(
        bass.map(|d| d.audible_state),
        Some(EffectiveAudibleState::NormalAudible)
    );
    assert_eq!(bass.map(|d| d.is_dimmed), Some(true));
    assert_eq!(bass.map(|d| d.effective_gain_db_tenths), Some(-120));
    Ok(())
}

#[test]
fn pfl_mode_bypasses_fader_and_user_mute() -> Result<(), ArbitrationError> {
    let mut arb = build_basic_mixer()?;
    arb.set_fader_db_tenths(StripId(1), -360)?;
    arb.set_user_mute(StripId(1), true)?;
    arb.set_listening_mode(ListeningMode::Pfl)?;
    let snap = arb.set_solo(StripId(1), true, false)?;
    let kick = snap.strip_decisions.get(&StripId(1));
    assert_eq!(kick.map(|d| d.tap_point), Some(TapPoint::PreFaderListen));
    assert_eq!(kick.map(|d| d.effective_gain_db_tenths), Some(0));
    assert_eq!(kick.map(|d| d.listen_bus_active), Some(true));
    assert_eq!(kick.map(|d| d.main_bus_gain_active), Some(false));
    Ok(())
}

#[test]
fn mode_lock_prevents_switching_listening_mode() -> Result<(), ArbitrationError> {
    let mut arb = build_basic_mixer()?;
    arb.set_listening_mode(ListeningMode::Pfl)?;
    arb.set_mode_locked(true);
    assert_eq!(
        arb.set_listening_mode(ListeningMode::Sip),
        Err(ArbitrationError::ModeLockedBySystem {
            current_mode: ListeningMode::Pfl,
        })
    );
    assert!(arb.set_listening_mode(ListeningMode::Pfl).is_ok());
    Ok(())
}

#[test]
fn momentary_exclusive_audition_restores_previous_state() -> Result<(), ArbitrationError> {
    let mut arb = build_basic_mixer()?;
    arb.set_solo(StripId(1), true, false)?;
    arb.set_listening_mode(ListeningMode::Sip)?;
    let active = arb.begin_momentary_exclusive(StripId(3), ListeningMode::Pfl)?;
    assert!(active.momentary_active);
    assert_eq!(active.mode, ListeningMode::Pfl);
    assert_eq!(active.active_solo_strips.len(), 1);
    assert!(active.active_solo_strips.contains(&StripId(3)));

    let restored = arb.end_momentary_exclusive()?;
    assert!(!restored.momentary_active);
    assert_eq!(restored.mode, ListeningMode::Sip);
    assert!(restored.active_solo_strips.contains(&StripId(1)));
    assert!(!restored.active_solo_strips.contains(&StripId(3)));
    assert_eq!(
        arb.end_momentary_exclusive(),
        Err(ArbitrationError::MomentaryNotActive)
    );
    Ok(())
}

#[test]
fn snapshot_save_and_restore_round_trip() -> Result<(), ArbitrationError> {
    let mut arb = build_basic_mixer()?;
    arb.set_solo(StripId(1), true, false)?;
    arb.set_manual_defeat(StripId(20), true)?;
    arb.set_user_mute(StripId(2), true)?;
    arb.set_listening_mode(ListeningMode::Afl)?;
    let snap_id = arb.save_snapshot();

    let _ = arb.clear_all_solos();
    arb.set_manual_defeat(StripId(20), false)?;
    arb.set_user_mute(StripId(2), false)?;
    arb.set_listening_mode(ListeningMode::Sip)?;

    let restored = arb.restore_snapshot(snap_id)?;
    assert_eq!(restored.mode, ListeningMode::Afl);
    assert!(restored.active_solo_strips.contains(&StripId(1)));
    assert!(restored.defeated_strips.contains(&StripId(20)));
    assert_eq!(
        restored
            .strip_decisions
            .get(&StripId(2))
            .map(|d| d.audible_state),
        Some(EffectiveAudibleState::MutedByUser)
    );
    assert_eq!(
        arb.restore_snapshot(999),
        Err(ArbitrationError::UnknownSnapshotId { snapshot_id: 999 })
    );
    Ok(())
}

#[test]
fn fx_return_auto_defeat_respects_policy_flag() -> Result<(), ArbitrationError> {
    let policy = ArbitrationPolicy {
        auto_defeat_fx_returns: true,
        ..ArbitrationPolicy::default()
    };
    let mut arb = MixerSoloArbitrator::new(policy)?;
    arb.register_strip(ChannelStripSpec::new(
        StripId(1),
        "人声".to_string(),
        StripKind::AudioTrack,
        BusId(1),
    ))?;
    arb.register_strip(ChannelStripSpec::new(
        StripId(2),
        "延迟效果".to_string(),
        StripKind::AuxReturn,
        BusId(2),
    ))?;
    let snap = arb.set_solo(StripId(1), true, false)?;
    let aux = snap.strip_decisions.get(&StripId(2));
    assert_eq!(
        aux.map(|d| d.audible_state),
        Some(EffectiveAudibleState::AudibleByDefeat)
    );
    assert!(matches!(
        aux.map(|d| d
            .defeat_sources
            .contains(&SoloDefeatSource::FxReturnAutoProtected)),
        Some(true)
    ));
    Ok(())
}

#[test]
fn solo_limit_is_enforced() -> Result<(), ArbitrationError> {
    let policy = ArbitrationPolicy {
        max_concurrent_solos: 1,
        latch_policy: SoloLatchPolicy::Additive,
        ..ArbitrationPolicy::default()
    };
    let mut arb = MixerSoloArbitrator::new(policy)?;
    arb.register_strip(ChannelStripSpec::new(
        StripId(1),
        "轨道一".to_string(),
        StripKind::AudioTrack,
        BusId(1),
    ))?;
    arb.register_strip(ChannelStripSpec::new(
        StripId(2),
        "轨道二".to_string(),
        StripKind::AudioTrack,
        BusId(1),
    ))?;
    assert!(arb.set_solo(StripId(1), true, false).is_ok());
    assert_eq!(
        arb.set_solo(StripId(2), true, false),
        Err(ArbitrationError::SoloLimitExceeded { limit: 1 })
    );
    Ok(())
}

#[test]
fn disconnect_route_updates_defeat_propagation() -> Result<(), ArbitrationError> {
    let mut arb = build_basic_mixer()?;
    arb.set_solo(StripId(1), true, false)?;
    let before = arb.evaluate();
    assert!(before.defeated_strips.contains(&StripId(10)));

    arb.disconnect_route(StripId(1), StripId(10))?;
    let after = arb.evaluate();
    assert!(!after.defeated_strips.contains(&StripId(10)));
    assert!(after.revision.0 > before.revision.0);
    Ok(())
}
