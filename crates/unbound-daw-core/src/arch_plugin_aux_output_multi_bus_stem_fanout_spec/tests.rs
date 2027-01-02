use super::*;

fn make_drum_plugin() -> PluginOutputProfile {
    PluginOutputProfile::new("drum_kit_1", "多层鼓组采样器", "VST3")
        .with_bus(PluginAuxBus {
            bus_id: "main".to_string(),
            bus_index: 0,
            name: "主总线".to_string(),
            role: AuxBusRole::Main,
            layout: ChannelLayout::Stereo,
            is_active: true,
            supports_mono_split: true,
        })
        .with_bus(PluginAuxBus {
            bus_id: "kick".to_string(),
            bus_index: 1,
            name: "底鼓".to_string(),
            role: AuxBusRole::Kick,
            layout: ChannelLayout::Mono,
            is_active: true,
            supports_mono_split: false,
        })
        .with_bus(PluginAuxBus {
            bus_id: "snare".to_string(),
            bus_index: 2,
            name: "军鼓".to_string(),
            role: AuxBusRole::Snare,
            layout: ChannelLayout::Stereo,
            is_active: true,
            supports_mono_split: true,
        })
        .with_bus(PluginAuxBus {
            bus_id: "sc_out".to_string(),
            bus_index: 3,
            name: "侧链输出".to_string(),
            role: AuxBusRole::Sidechain,
            layout: ChannelLayout::Mono,
            is_active: false,
            supports_mono_split: false,
        })
}

#[test]
fn register_and_validate_plugin_and_targets() {
    let mut engine = AuxOutputFanoutEngine::new(FanoutPolicy::default()).ok();
    assert!(engine.is_some());
    let engine = match engine.as_mut() {
        Some(e) => e,
        None => return,
    };

    let plugin = make_drum_plugin();
    assert_eq!(plugin.total_channels(), 6);
    assert_eq!(plugin.active_bus_count(), 3);
    assert!(engine.register_plugin(plugin.clone()).is_ok());
    assert!(matches!(
        engine.register_plugin(plugin),
        Err(FanoutSpecError::DuplicatePlugin(_))
    ));

    let dup_idx = PluginOutputProfile::new("bad_plugin", "异常插件", "CLAP")
        .with_bus(PluginAuxBus {
            bus_id: "a".to_string(),
            bus_index: 0,
            name: "总线A".to_string(),
            role: AuxBusRole::Dry,
            layout: ChannelLayout::Mono,
            is_active: true,
            supports_mono_split: false,
        })
        .with_bus(PluginAuxBus {
            bus_id: "b".to_string(),
            bus_index: 0,
            name: "总线B".to_string(),
            role: AuxBusRole::Wet,
            layout: ChannelLayout::Mono,
            is_active: true,
            supports_mono_split: false,
        });
    assert!(matches!(
        engine.register_plugin(dup_idx),
        Err(FanoutSpecError::DuplicateBusIndex { .. })
    ));

    let target = StemTarget {
        target_id: "stem_kick".to_string(),
        name: "底鼓分轨".to_string(),
        kind: StemTargetKind::AudioTrack,
        layout: ChannelLayout::Mono,
        locked: false,
        accepts_multiple_sources: false,
        group_tag: "drums".to_string(),
    };
    assert!(engine.register_target(target).is_ok());
    assert!(engine.set_target_locked("stem_kick", true).is_ok());
    assert!(matches!(
        engine.unregister_target("stem_kick"),
        Err(FanoutSpecError::TargetLocked(_))
    ));
}

#[test]
fn auto_fanout_with_stereo_mono_split() {
    let mut engine = match AuxOutputFanoutEngine::new(FanoutPolicy::default()) {
        Ok(e) => e,
        Err(_) => return,
    };
    assert!(engine.register_plugin(make_drum_plugin()).is_ok());

    let plan = match engine.auto_fanout_plugin("drum_kit_1", "drums", true) {
        Ok(p) => p,
        Err(_) => return,
    };
    assert_eq!(plan.created_targets.len(), 5);
    assert_eq!(plan.created_routes.len(), 5);
    assert_eq!(plan.skipped_buses, vec!["sc_out".to_string()]);

    let audit = engine.audit();
    assert_eq!(audit.plugin_count, 1);
    assert_eq!(audit.target_count, 5);
    assert_eq!(audit.route_count, 5);
    assert!(audit.unmapped_active_buses.is_empty());
    assert_eq!(audit.health_score_bps, 10000);
}

#[test]
fn channel_mapping_modes_and_overflow_policy() {
    let mut policy = FanoutPolicy::default();
    policy.overflow_action = OverflowAction::RejectRoute;
    let mut engine = match AuxOutputFanoutEngine::new(policy) {
        Ok(e) => e,
        Err(_) => return,
    };
    assert!(engine.register_plugin(make_drum_plugin()).is_ok());
    assert!(
        engine
            .register_target(StemTarget {
                target_id: "mono_bus".to_string(),
                name: "单声道总线".to_string(),
                kind: StemTargetKind::AuxBus,
                layout: ChannelLayout::Mono,
                locked: false,
                accepts_multiple_sources: true,
                group_tag: "mix".to_string(),
            })
            .is_ok()
    );
    assert!(
        engine
            .register_target(StemTarget {
                target_id: "stereo_bus".to_string(),
                name: "立体声总线".to_string(),
                kind: StemTargetKind::GroupStem,
                layout: ChannelLayout::Stereo,
                locked: false,
                accepts_multiple_sources: true,
                group_tag: "mix".to_string(),
            })
            .is_ok()
    );

    let overflow_rt = FanoutRoute::new(
        "rt_overflow",
        "drum_kit_1",
        "snare",
        "mono_bus",
        ChannelMapMode::DirectPass,
    );
    assert!(matches!(
        engine.bind_route(overflow_rt),
        Err(FanoutSpecError::ChannelMappingOverflow { .. })
    ));

    let downmix_rt = FanoutRoute::new(
        "rt_downmix",
        "drum_kit_1",
        "snare",
        "mono_bus",
        ChannelMapMode::DownmixToMono,
    );
    assert!(engine.bind_route(downmix_rt).is_ok());
    let taps = match engine.compute_channel_gain_matrix("rt_downmix") {
        Ok(t) => t,
        Err(_) => return,
    };
    assert_eq!(taps.len(), 2);
    assert_eq!(taps[0].effective_gain_db_milli, -3010);
    assert_eq!(taps[1].effective_gain_db_milli, -3010);

    let upmix_rt = FanoutRoute::new(
        "rt_upmix",
        "drum_kit_1",
        "kick",
        "stereo_bus",
        ChannelMapMode::UpmixCenter,
    );
    assert!(engine.bind_route(upmix_rt).is_ok());
    let up_taps = match engine.compute_channel_gain_matrix("rt_upmix") {
        Ok(t) => t,
        Err(_) => return,
    };
    assert_eq!(up_taps.len(), 2);
    assert_eq!(up_taps[0].target_channel, 0);
    assert_eq!(up_taps[1].target_channel, 1);

    let mut explicit = FanoutRoute::new(
        "rt_explicit",
        "drum_kit_1",
        "main",
        "stereo_bus",
        ChannelMapMode::ExplicitPairs,
    );
    explicit.channel_maps.push(ChannelMapping {
        source_channel: 0,
        target_channel: 1,
        gain_db_milli: -1500,
        invert_phase: true,
    });
    assert!(engine.bind_route(explicit).is_ok());
    let ex_taps = match engine.compute_channel_gain_matrix("rt_explicit") {
        Ok(t) => t,
        Err(_) => return,
    };
    assert_eq!(ex_taps.len(), 1);
    assert_eq!(ex_taps[0].source_channel, 0);
    assert_eq!(ex_taps[0].target_channel, 1);
    assert_eq!(ex_taps[0].effective_gain_db_milli, -1500);
    assert!(ex_taps[0].invert_phase);
}

#[test]
fn solo_mute_priority_and_phase_safety() {
    let mut policy = FanoutPolicy::default();
    policy.enforce_phase_safety = true;
    let mut engine = match AuxOutputFanoutEngine::new(policy) {
        Ok(e) => e,
        Err(_) => return,
    };
    assert!(engine.register_plugin(make_drum_plugin()).is_ok());
    assert!(
        engine
            .register_target(StemTarget {
                target_id: "grp_a".to_string(),
                name: "编组A".to_string(),
                kind: StemTargetKind::GroupStem,
                layout: ChannelLayout::Stereo,
                locked: false,
                accepts_multiple_sources: true,
                group_tag: "grp".to_string(),
            })
            .is_ok()
    );

    let mut r1 = FanoutRoute::new(
        "rt_a",
        "drum_kit_1",
        "main",
        "grp_a",
        ChannelMapMode::DirectPass,
    );
    r1.priority = 20;
    let mut r2 = FanoutRoute::new(
        "rt_b",
        "drum_kit_1",
        "snare",
        "grp_a",
        ChannelMapMode::DirectPass,
    );
    r2.priority = 10;
    assert!(engine.bind_route(r1).is_ok());
    assert!(engine.bind_route(r2).is_ok());

    let mut bad_phase = FanoutRoute::new(
        "rt_phase_bad",
        "drum_kit_1",
        "main",
        "grp_a",
        ChannelMapMode::DirectPass,
    );
    bad_phase.polarity_invert = true;
    assert!(matches!(
        engine.bind_route(bad_phase),
        Err(FanoutSpecError::PhaseSafetyViolation { .. })
    ));

    assert!(engine.set_route_state("rt_b", RouteState::Soloed).is_ok());
    let resolved = match engine.resolve_effective_routing("drum_kit_1") {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(resolved.len(), 2);
    assert_eq!(resolved[0].route_id, "rt_b");
    assert!(resolved[0].audible);
    assert_eq!(resolved[1].route_id, "rt_a");
    assert!(!resolved[1].audible);
}

#[test]
fn snapshot_checksum_diff_and_undo_redo() {
    let mut engine = match AuxOutputFanoutEngine::new(FanoutPolicy::default()) {
        Ok(e) => e,
        Err(_) => return,
    };
    assert!(engine.register_plugin(make_drum_plugin()).is_ok());
    assert!(
        engine
            .auto_fanout_plugin("drum_kit_1", "drums", false)
            .is_ok()
    );
    let snap1 = engine.capture_snapshot();

    assert!(
        engine
            .set_route_gain_pan("rt_drum_kit_1_kick", -2500, -150)
            .is_ok()
    );
    let snap2 = engine.capture_snapshot();
    let diff = diff_snapshots(&snap1, &snap2);
    assert_eq!(diff.modified_routes, vec!["rt_drum_kit_1_kick".to_string()]);

    let mut tampered = snap2.clone();
    tampered.checksum ^= 0x55;
    assert!(matches!(
        engine.restore_snapshot(&tampered),
        Err(FanoutSpecError::SnapshotChecksumMismatch { .. })
    ));

    assert!(engine.undo().is_ok());
    assert_eq!(
        engine
            .routes()
            .get("rt_drum_kit_1_kick")
            .map(|r| r.gain_db_milli),
        Some(0)
    );
    assert!(engine.redo().is_ok());
    assert_eq!(
        engine
            .routes()
            .get("rt_drum_kit_1_kick")
            .map(|r| r.gain_db_milli),
        Some(-2500)
    );

    assert!(engine.restore_snapshot(&snap1).is_ok());
    assert_eq!(
        engine
            .routes()
            .get("rt_drum_kit_1_kick")
            .map(|r| r.gain_db_milli),
        Some(0)
    );
    let summary = engine.render_summary_zh();
    assert!(summary.contains("插件辅助输出扇出状态"));
    assert!(summary.contains("健康度=10000bps"));
}

#[test]
fn locked_route_and_shared_target_constraints() {
    let mut policy = FanoutPolicy::default();
    policy.allow_shared_targets = false;
    let mut engine = match AuxOutputFanoutEngine::new(policy) {
        Ok(e) => e,
        Err(_) => return,
    };
    assert!(engine.register_plugin(make_drum_plugin()).is_ok());
    assert!(
        engine
            .register_target(StemTarget {
                target_id: "t_solo".to_string(),
                name: "独占分轨".to_string(),
                kind: StemTargetKind::AudioTrack,
                layout: ChannelLayout::Stereo,
                locked: false,
                accepts_multiple_sources: true,
                group_tag: "g".to_string(),
            })
            .is_ok()
    );

    let r1 = FanoutRoute::new(
        "rt_1",
        "drum_kit_1",
        "main",
        "t_solo",
        ChannelMapMode::DirectPass,
    );
    assert!(engine.bind_route(r1).is_ok());
    let r2 = FanoutRoute::new(
        "rt_2",
        "drum_kit_1",
        "snare",
        "t_solo",
        ChannelMapMode::DirectPass,
    );
    assert!(matches!(
        engine.bind_route(r2),
        Err(FanoutSpecError::SharedTargetForbidden { .. })
    ));

    assert!(engine.set_route_locked("rt_1", true).is_ok());
    assert!(matches!(
        engine.set_route_state("rt_1", RouteState::Muted),
        Err(FanoutSpecError::RouteLocked(_))
    ));
    assert!(matches!(
        engine.unbind_route("rt_1"),
        Err(FanoutSpecError::RouteLocked(_))
    ));
}
