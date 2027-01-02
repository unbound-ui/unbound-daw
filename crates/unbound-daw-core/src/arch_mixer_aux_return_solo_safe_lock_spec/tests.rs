use super::{
    AuxSendEdge, BusId, BusNode, CascadeRule, ChannelId, ChannelKind, ChannelNode,
    EffectiveAudioState, MixerGraph, SendTapPoint, SoloMode, SoloSafeError, SoloSafePolicy,
};

fn base_graph() -> MixerGraph {
    let mut g = MixerGraph::new(SoloMode::SoloInPlace);
    let bus_drums = BusNode {
        id: BusId(10),
        name: "鼓组母线".to_string(),
        parent_bus: Some(BusId(1)),
        solo_safe: SoloSafePolicy::Unlocked,
        cascade_rule: CascadeRule::PropagateUpstreamSolo,
        user_muted: false,
        user_soloed: false,
    };
    let bus_master = BusNode {
        id: BusId(1),
        name: "总母线".to_string(),
        parent_bus: None,
        solo_safe: SoloSafePolicy::SystemProtected,
        cascade_rule: CascadeRule::ForcePassThrough,
        user_muted: false,
        user_soloed: false,
    };
    assert!(g.add_bus(bus_master).is_ok());
    assert!(g.add_bus(bus_drums).is_ok());
    assert!(
        g.add_channel(ChannelNode {
            id: ChannelId(1),
            name: "主输出".to_string(),
            kind: ChannelKind::MasterBus,
            parent_bus: None,
            user_muted: false,
            user_soloed: false,
            solo_safe: SoloSafePolicy::SystemProtected,
            is_wet_return: false,
        })
        .is_ok()
    );
    assert!(
        g.add_channel(ChannelNode {
            id: ChannelId(101),
            name: "底鼓".to_string(),
            kind: ChannelKind::AudioTrack,
            parent_bus: Some(BusId(10)),
            user_muted: false,
            user_soloed: false,
            solo_safe: SoloSafePolicy::Unlocked,
            is_wet_return: false,
        })
        .is_ok()
    );
    assert!(
        g.add_channel(ChannelNode {
            id: ChannelId(102),
            name: "贝斯".to_string(),
            kind: ChannelKind::AudioTrack,
            parent_bus: Some(BusId(1)),
            user_muted: false,
            user_soloed: false,
            solo_safe: SoloSafePolicy::Unlocked,
            is_wet_return: false,
        })
        .is_ok()
    );
    assert!(
        g.add_channel(ChannelNode {
            id: ChannelId(201),
            name: "混响返回".to_string(),
            kind: ChannelKind::AuxReturn,
            parent_bus: Some(BusId(1)),
            user_muted: false,
            user_soloed: false,
            solo_safe: SoloSafePolicy::ManualLock,
            is_wet_return: true,
        })
        .is_ok()
    );
    assert!(
        g.add_send(AuxSendEdge {
            source: ChannelId(101),
            target: ChannelId(201),
            tap_point: SendTapPoint::PostFader,
            enabled: true,
            level_db: -6.0,
        })
        .is_ok()
    );
    g
}

#[test]
fn empty_graph_rejected() {
    let g = MixerGraph::new(SoloMode::SoloInPlace);
    assert_eq!(g.validate(), Err(SoloSafeError::EmptyGraph));
}

#[test]
fn bus_cycle_detected() {
    let mut g = MixerGraph::new(SoloMode::SoloInPlace);
    assert!(
        g.add_bus(BusNode {
            id: BusId(1),
            name: "A".to_string(),
            parent_bus: Some(BusId(2)),
            solo_safe: SoloSafePolicy::Unlocked,
            cascade_rule: CascadeRule::MuteWhenAnyUnprotected,
            user_muted: false,
            user_soloed: false,
        })
        .is_ok()
    );
    assert!(
        g.add_bus(BusNode {
            id: BusId(2),
            name: "B".to_string(),
            parent_bus: Some(BusId(1)),
            solo_safe: SoloSafePolicy::Unlocked,
            cascade_rule: CascadeRule::MuteWhenAnyUnprotected,
            user_muted: false,
            user_soloed: false,
        })
        .is_ok()
    );
    assert!(matches!(
        g.validate(),
        Err(SoloSafeError::BusCycleDetected(_))
    ));
}

#[test]
fn solo_safe_aux_stays_audible_and_cascades_upstream() {
    let mut g = base_graph();
    assert!(g.toggle_channel_solo(ChannelId(101), true).is_ok());
    let report = g.evaluate();
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert!(r.solo_active);
        assert!(r.cascaded_buses.contains(&BusId(10)));
        assert!(r.cascaded_buses.contains(&BusId(1)));
        assert!(r.active_aux_locks.contains(&ChannelId(201)));
        assert_eq!(
            r.channels.get(&ChannelId(101)).map(|e| e.state),
            Some(EffectiveAudioState::SoloedDirect)
        );
        assert_eq!(
            r.channels.get(&ChannelId(102)).map(|e| e.state),
            Some(EffectiveAudioState::MutedBySolo)
        );
        assert_eq!(
            r.channels.get(&ChannelId(201)).map(|e| e.state),
            Some(EffectiveAudioState::SafePassThrough)
        );
        assert_eq!(
            r.channels.get(&ChannelId(1)).map(|e| e.state),
            Some(EffectiveAudioState::SafePassThrough)
        );
        assert!(r.summary_zh.contains("独奏激活=是"));
    }
}

#[test]
fn unlocked_aux_receiving_wet_send_from_solo_stays_audible() {
    let mut g = base_graph();
    assert!(
        g.set_channel_solo_safe(ChannelId(201), SoloSafePolicy::Unlocked)
            .is_ok()
    );
    assert!(g.toggle_channel_solo(ChannelId(101), true).is_ok());
    let report = g.evaluate();
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert!(r.active_aux_locks.contains(&ChannelId(201)));
        assert_eq!(
            r.channels.get(&ChannelId(201)).map(|e| e.state),
            Some(EffectiveAudioState::SafePassThrough)
        );
    }
}

#[test]
fn unlocked_aux_without_solo_send_is_muted() {
    let mut g = base_graph();
    assert!(
        g.set_channel_solo_safe(ChannelId(201), SoloSafePolicy::Unlocked)
            .is_ok()
    );
    assert!(g.toggle_channel_solo(ChannelId(102), true).is_ok());
    let report = g.evaluate();
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert!(!r.active_aux_locks.contains(&ChannelId(201)));
        assert_eq!(
            r.channels.get(&ChannelId(201)).map(|e| e.state),
            Some(EffectiveAudioState::MutedBySolo)
        );
    }
}

#[test]
fn system_protected_cannot_be_unlocked() {
    let mut g = base_graph();
    assert_eq!(
        g.set_channel_solo_safe(ChannelId(1), SoloSafePolicy::Unlocked),
        Err(SoloSafeError::SystemProtectedCannotUnlock(1))
    );
    assert_eq!(
        g.set_bus_solo_safe(BusId(1), SoloSafePolicy::Unlocked),
        Err(SoloSafeError::SystemProtectedCannotUnlock(1))
    );
}

#[test]
fn auto_aux_lock_rejected_on_non_aux_channel() {
    let mut g = base_graph();
    assert_eq!(
        g.set_channel_solo_safe(ChannelId(101), SoloSafePolicy::AutoAuxLock),
        Err(SoloSafeError::AutoLockConflict(101))
    );
}

#[test]
fn exclusive_solo_clears_previous_solo() {
    let mut g = base_graph();
    g.solo_mode = SoloMode::ExclusiveSolo;
    assert!(g.toggle_channel_solo(ChannelId(101), true).is_ok());
    assert!(g.toggle_channel_solo(ChannelId(102), true).is_ok());
    let report = g.evaluate();
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(
            r.channels.get(&ChannelId(101)).map(|e| e.state),
            Some(EffectiveAudioState::MutedBySolo)
        );
        assert_eq!(
            r.channels.get(&ChannelId(102)).map(|e| e.state),
            Some(EffectiveAudioState::SoloedDirect)
        );
    }
}

#[test]
fn batch_lock_and_unlock_helpers_work() {
    let mut g = base_graph();
    assert_eq!(g.unlock_manual_aux_returns(), 1);
    assert_eq!(
        g.channels.get(&ChannelId(201)).map(|c| c.solo_safe),
        Some(SoloSafePolicy::Unlocked)
    );
    assert_eq!(g.lock_all_aux_returns(), 1);
    assert_eq!(
        g.channels.get(&ChannelId(201)).map(|c| c.solo_safe),
        Some(SoloSafePolicy::AutoAuxLock)
    );
}

#[test]
fn send_validation_and_chinese_errors() {
    let mut g = base_graph();
    let bad_level = g.add_send(AuxSendEdge {
        source: ChannelId(102),
        target: ChannelId(201),
        tap_point: SendTapPoint::PreFader,
        enabled: true,
        level_db: f64::NAN,
    });
    assert!(matches!(bad_level, Err(SoloSafeError::InvalidSendLevel(_))));
    if let Err(err) = bad_level {
        assert!(err.to_string().contains("非有限浮点数"));
    }
    let bad_target = g.add_send(AuxSendEdge {
        source: ChannelId(101),
        target: ChannelId(102),
        tap_point: SendTapPoint::PostPan,
        enabled: true,
        level_db: 0.0,
    });
    assert_eq!(bad_target, Err(SoloSafeError::InvalidSendTarget(102)));
    let dup = g.add_send(AuxSendEdge {
        source: ChannelId(101),
        target: ChannelId(201),
        tap_point: SendTapPoint::PostFader,
        enabled: true,
        level_db: -3.0,
    });
    assert_eq!(
        dup,
        Err(SoloSafeError::DuplicateSend {
            source: 101,
            target: 201
        })
    );
}

#[test]
fn fingerprint_changes_with_state() {
    let mut g = base_graph();
    let fp1 = g.fingerprint();
    assert!(g.toggle_channel_solo(ChannelId(101), true).is_ok());
    let fp2 = g.fingerprint();
    assert_ne!(fp1, fp2);
}
