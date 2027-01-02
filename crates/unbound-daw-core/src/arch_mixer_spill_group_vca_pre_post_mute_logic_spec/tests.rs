use std::collections::BTreeSet;

use super::{
    ChannelId, ChannelMuteState, ExclusiveClusterId, MuteGroupConfig, MuteGroupId,
    MuteGroupSpecError, MuteMatrixEngine, MuteSourceKind, MuteSwitchMode, PreListenSafeState,
    SignalTapPoint, SpillGroupConfig, SpillGroupId, VcaGroupId, VcaMuteConfig,
};

fn taps_pre_post() -> BTreeSet<SignalTapPoint> {
    let mut s = BTreeSet::new();
    s.insert(SignalTapPoint::PreFader);
    s.insert(SignalTapPoint::PostFader);
    s
}

fn taps_post_only() -> BTreeSet<SignalTapPoint> {
    let mut s = BTreeSet::new();
    s.insert(SignalTapPoint::PostFader);
    s
}

fn members(ids: &[u64]) -> BTreeSet<ChannelId> {
    ids.iter().copied().map(ChannelId).collect()
}

fn setup_engine() -> MuteMatrixEngine {
    let mut engine = MuteMatrixEngine::new();
    for id in [1_u64, 2, 3, 4] {
        let res = engine.register_channel(ChannelMuteState::new(ChannelId(id), format!("CH-{id}")));
        assert!(res.is_ok());
    }
    engine
}

#[test]
fn priority_override_prefers_higher_priority_and_tie_break_rank() {
    let mut engine = setup_engine();
    assert!(engine.set_channel_manual_mute(ChannelId(1), true).is_ok());
    assert!(
        engine
            .register_mute_group(MuteGroupConfig {
                id: MuteGroupId(10),
                name: "鼓组静音".to_string(),
                priority: 200,
                active: true,
                switch_mode: MuteSwitchMode::Latch,
                exclusive_cluster: None,
                masked_taps: taps_pre_post(),
                members: members(&[1, 2]),
            })
            .is_ok()
    );
    assert!(
        engine
            .register_vca_group(VcaMuteConfig {
                id: VcaGroupId(20),
                name: "节奏VCA".to_string(),
                priority: 200,
                active: true,
                masked_taps: taps_pre_post(),
                members: members(&[1]),
            })
            .is_ok()
    );

    let decision = engine.evaluate_channel_mute(ChannelId(1), SignalTapPoint::PostFader);
    assert!(decision.is_ok());
    if let Ok(d) = decision {
        assert!(d.is_muted);
        assert_eq!(d.effective_source, Some(MuteSourceKind::VcaMaster));
        assert_eq!(d.effective_source_id, Some(20));
        assert_eq!(d.effective_priority, Some(200));
        assert_eq!(d.contributors.len(), 3);
    }
}

#[test]
fn spill_override_suppresses_lower_priority_mute_groups() {
    let mut engine = setup_engine();
    assert!(
        engine
            .register_mute_group(MuteGroupConfig {
                id: MuteGroupId(1),
                name: "基础静音".to_string(),
                priority: 300,
                active: true,
                switch_mode: MuteSwitchMode::Latch,
                exclusive_cluster: None,
                masked_taps: taps_pre_post(),
                members: members(&[2]),
            })
            .is_ok()
    );
    assert!(
        engine
            .register_spill_group(SpillGroupConfig {
                id: SpillGroupId(50),
                name: "主唱展开".to_string(),
                priority: 500,
                active: true,
                override_mute_groups: true,
                respects_pre_listen_safe: true,
                masked_taps: taps_post_only(),
                members: members(&[2]),
            })
            .is_ok()
    );

    let post = engine.evaluate_channel_mute(ChannelId(2), SignalTapPoint::PostFader);
    assert!(post.is_ok());
    if let Ok(d) = post {
        assert!(d.is_muted);
        assert_eq!(d.effective_source, Some(MuteSourceKind::SpillMaster));
        assert_eq!(d.effective_source_id, Some(50));
        assert_eq!(d.contributors.len(), 1);
    }

    let pre = engine.evaluate_channel_mute(ChannelId(2), SignalTapPoint::PreFader);
    assert!(pre.is_ok());
    if let Ok(d) = pre {
        assert!(!d.is_muted);
        assert!(d.contributors.is_empty());
    }
}

#[test]
fn pre_listen_safe_bypass_protects_cue_and_pfl_but_not_post_fader() {
    let mut engine = setup_engine();
    assert!(
        engine
            .set_channel_pre_listen_safe(ChannelId(3), PreListenSafeState::CueSafeBypass)
            .is_ok()
    );
    assert!(
        engine
            .register_mute_group(MuteGroupConfig {
                id: MuteGroupId(7),
                name: "编组安全测试".to_string(),
                priority: 400,
                active: true,
                switch_mode: MuteSwitchMode::Latch,
                exclusive_cluster: None,
                masked_taps: taps_pre_post(),
                members: members(&[3]),
            })
            .is_ok()
    );

    let pre = engine.evaluate_channel_mute(ChannelId(3), SignalTapPoint::PreFader);
    assert!(pre.is_ok());
    if let Ok(d) = pre {
        assert!(!d.is_muted);
        assert!(d.pre_listen_bypassed);
        assert_eq!(d.contributors.len(), 1);
    }

    let post = engine.evaluate_channel_mute(ChannelId(3), SignalTapPoint::PostFader);
    assert!(post.is_ok());
    if let Ok(d) = post {
        assert!(d.is_muted);
        assert!(!d.pre_listen_bypassed);
        assert_eq!(d.effective_source, Some(MuteSourceKind::MuteGroup));
    }

    assert!(
        engine
            .set_channel_pre_listen_safe(ChannelId(3), PreListenSafeState::PflAflSafeBypass)
            .is_ok()
    );
    assert!(
        engine
            .register_mute_group(MuteGroupConfig {
                id: MuteGroupId(8),
                name: "插入前静音".to_string(),
                priority: 450,
                active: true,
                switch_mode: MuteSwitchMode::Latch,
                exclusive_cluster: None,
                masked_taps: {
                    let mut s = BTreeSet::new();
                    s.insert(SignalTapPoint::PreInsert);
                    s
                },
                members: members(&[3]),
            })
            .is_ok()
    );
    let pre_insert = engine.evaluate_channel_mute(ChannelId(3), SignalTapPoint::PreInsert);
    assert!(pre_insert.is_ok());
    if let Ok(d) = pre_insert {
        assert!(!d.is_muted);
        assert!(d.pre_listen_bypassed);
    }
}

#[test]
fn system_safety_mute_cannot_be_bypassed() {
    let mut engine = setup_engine();
    assert!(
        engine
            .set_channel_system_safety_mute(ChannelId(4), true)
            .is_ok()
    );
    let err = engine.set_channel_pre_listen_safe(ChannelId(4), PreListenSafeState::CueSafeBypass);
    assert_eq!(
        err,
        Err(MuteGroupSpecError::SystemSafetyConflict(ChannelId(4)))
    );

    let decision = engine.evaluate_channel_mute(ChannelId(4), SignalTapPoint::PreFader);
    assert!(decision.is_ok());
    if let Ok(d) = decision {
        assert!(d.is_muted);
        assert_eq!(d.effective_source, Some(MuteSourceKind::SystemSafety));
        assert!(!d.pre_listen_bypassed);
    }
}

#[test]
fn exclusive_radio_cluster_deactivates_peers_deterministically() {
    let mut engine = setup_engine();
    let cluster = ExclusiveClusterId(99);
    assert!(
        engine
            .register_mute_group(MuteGroupConfig {
                id: MuteGroupId(101),
                name: "场景A".to_string(),
                priority: 300,
                active: true,
                switch_mode: MuteSwitchMode::ExclusiveRadio,
                exclusive_cluster: Some(cluster),
                masked_taps: taps_pre_post(),
                members: members(&[1, 2]),
            })
            .is_ok()
    );
    assert!(
        engine
            .register_mute_group(MuteGroupConfig {
                id: MuteGroupId(102),
                name: "场景B".to_string(),
                priority: 300,
                active: false,
                switch_mode: MuteSwitchMode::ExclusiveRadio,
                exclusive_cluster: Some(cluster),
                masked_taps: taps_pre_post(),
                members: members(&[3]),
            })
            .is_ok()
    );

    let transition = engine.set_mute_group_active(MuteGroupId(102), true);
    assert!(transition.is_ok());
    if let Ok(t) = transition {
        assert_eq!(t.target_group, MuteGroupId(102));
        assert!(t.new_active);
        assert!(t.deactivated_peers.contains(&MuteGroupId(101)));
        assert_eq!(t.affected_channels, members(&[1, 2, 3]));
    }

    let ch1 = engine.evaluate_channel_mute(ChannelId(1), SignalTapPoint::PostFader);
    assert!(ch1.is_ok());
    if let Ok(d) = ch1 {
        assert!(!d.is_muted);
    }
    let ch3 = engine.evaluate_channel_mute(ChannelId(3), SignalTapPoint::PostFader);
    assert!(ch3.is_ok());
    if let Ok(d) = ch3 {
        assert!(d.is_muted);
    }
}

#[test]
fn momentary_release_and_validation_errors_are_chinese() {
    let mut engine = setup_engine();
    assert!(
        engine
            .register_mute_group(MuteGroupConfig {
                id: MuteGroupId(200),
                name: "瞬时点动".to_string(),
                priority: 250,
                active: true,
                switch_mode: MuteSwitchMode::Momentary,
                exclusive_cluster: None,
                masked_taps: taps_post_only(),
                members: members(&[1]),
            })
            .is_ok()
    );
    assert!(engine.release_momentary_group(MuteGroupId(200)).is_ok());
    let released = engine.evaluate_channel_mute(ChannelId(1), SignalTapPoint::PostFader);
    assert!(released.is_ok());
    if let Ok(d) = released {
        assert!(!d.is_muted);
    }

    let bad = engine.register_mute_group(MuteGroupConfig {
        id: MuteGroupId(201),
        name: "缺簇互斥".to_string(),
        priority: 200,
        active: false,
        switch_mode: MuteSwitchMode::ExclusiveRadio,
        exclusive_cluster: None,
        masked_taps: taps_post_only(),
        members: members(&[1]),
    });
    assert_eq!(
        bad,
        Err(MuteGroupSpecError::MissingExclusiveCluster(MuteGroupId(
            201
        )))
    );
    if let Err(err) = bad {
        assert!(err.to_string().contains("互斥簇"));
    }

    let summary = engine.summarize();
    assert_eq!(summary.total_channels, 4);
    assert_eq!(summary.active_mute_groups, 0);
}
