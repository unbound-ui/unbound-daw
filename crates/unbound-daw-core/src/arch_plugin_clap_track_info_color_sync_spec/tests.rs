use super::{
    ChannelPortType, PluginSubscription, TrackChannelTopology, TrackColorRgba, TrackInfoChangeMask,
    TrackInfoFlags, TrackInfoHostRegistry, TrackInfoSnapshot, TrackInfoSyncError, TrackRoleFilter,
};

fn sample_stereo_topology() -> TrackChannelTopology {
    TrackChannelTopology {
        audio_channel_count: 2,
        audio_port_type: ChannelPortType::Stereo,
        has_sidechain: false,
        aux_send_count: 2,
        channel_names: vec!["左声道".to_string(), "右声道".to_string()],
    }
}

fn sample_snapshot(track_id: u64, name: &str, revision: u64) -> TrackInfoSnapshot {
    let flags = TrackInfoFlags::empty()
        .with_track_name()
        .with_track_color()
        .with_audio_channel();
    TrackInfoSnapshot {
        track_id,
        flags,
        name: Some(name.to_string()),
        color: Some(TrackColorRgba::new(0x2E, 0x7D, 0x32, 0xFF)),
        topology: Some(sample_stereo_topology()),
        revision,
        is_selected: false,
        is_muted: false,
        is_soloed: false,
    }
}

fn subscribe_all(plugin_id: &str, track_id: u64, coalesce_pending: bool) -> PluginSubscription {
    PluginSubscription {
        plugin_id: plugin_id.to_string(),
        track_id,
        interest_mask: TrackInfoChangeMask {
            removed: true,
            ..TrackInfoChangeMask::full_snapshot()
        },
        coalesce_pending,
    }
}

#[test]
fn flags_validate_known_and_roles() {
    let ok = TrackInfoFlags::from_bits(0b111);
    assert!(ok.is_ok());
    let unknown = TrackInfoFlags::from_bits(1 << 40);
    assert!(matches!(
        unknown,
        Err(TrackInfoSyncError::UnknownFlagBits { .. })
    ));
    let master_and_bus = TrackInfoFlags::empty().with_master().with_bus();
    assert!(matches!(
        master_and_bus.validate_role_exclusivity(),
        Err(TrackInfoSyncError::ConflictingTrackRoleFlags { .. })
    ));
    let return_and_bus = TrackInfoFlags::empty().with_return_track().with_bus();
    assert!(matches!(
        return_and_bus.validate_role_exclusivity(),
        Err(TrackInfoSyncError::ConflictingTrackRoleFlags { .. })
    ));
}

#[test]
fn color_roundtrip_and_luminance() {
    let color = TrackColorRgba::new(0x12, 0x34, 0x56, 0xAB);
    let packed = color.to_argb_u32();
    assert_eq!(TrackColorRgba::from_argb_u32(packed), color);
    let hex = color.to_hex_argb();
    assert_eq!(hex, "#AB123456");
    let parsed = TrackColorRgba::from_hex_argb(&hex);
    assert_eq!(parsed, Ok(color));
    let bad = TrackColorRgba::from_hex_argb("#XYZ");
    assert!(matches!(
        bad,
        Err(TrackInfoSyncError::InvalidHexColor { .. })
    ));
    assert!(TrackColorRgba::new(255, 255, 255, 255).relative_luminance_milli() > 900);
    assert_eq!(
        TrackColorRgba::new(0, 0, 0, 255).relative_luminance_milli(),
        0
    );
}

#[test]
fn snapshot_validation_rejects_mismatched_payload_and_bad_name() {
    let mut snap = sample_snapshot(1, "主唱", 1);
    snap.color = None;
    assert!(matches!(
        snap.validate(),
        Err(TrackInfoSyncError::FlagPayloadMismatch {
            field: "音轨主题色"
        })
    ));

    let mut empty = sample_snapshot(2, "   ", 1);
    assert!(matches!(
        empty.validate(),
        Err(TrackInfoSyncError::EmptyTrackName)
    ));
    empty.name = Some("a\nb".to_string());
    assert!(matches!(
        empty.validate(),
        Err(TrackInfoSyncError::InvalidTrackNameCharacter)
    ));
    empty.name = Some("x".repeat(300));
    assert!(matches!(
        empty.validate(),
        Err(TrackInfoSyncError::TrackNameTooLong {
            length: 300,
            max: 256
        })
    ));
}

#[test]
fn topology_validation_covers_counts_and_names() {
    let mut topo = sample_stereo_topology();
    topo.audio_channel_count = 6;
    assert!(matches!(
        topo.validate(),
        Err(TrackInfoSyncError::ChannelCountMismatch {
            expected: 2,
            actual: 6
        })
    ));

    topo.audio_channel_count = 0;
    assert!(matches!(
        topo.validate(),
        Err(TrackInfoSyncError::InvalidChannelCount { count: 0, max: 64 })
    ));

    topo.audio_channel_count = 2;
    topo.channel_names = vec!["单声道".to_string()];
    assert!(matches!(
        topo.validate(),
        Err(TrackInfoSyncError::ChannelNameCountMismatch {
            expected: 2,
            actual: 1
        })
    ));

    topo.audio_port_type = ChannelPortType::Custom(" ".to_string());
    topo.channel_names = vec!["甲".to_string(), "乙".to_string()];
    assert!(matches!(
        topo.validate(),
        Err(TrackInfoSyncError::InvalidChannelName { .. })
    ));
}

#[test]
fn registry_register_subscribe_update_and_coalesce() {
    let mut reg = TrackInfoHostRegistry::default();
    let base = sample_snapshot(10, "吉他", 1);
    assert_eq!(reg.register_track(base.clone()), Ok(()));
    assert!(matches!(
        reg.register_track(base.clone()),
        Err(TrackInfoSyncError::DuplicateTrackId { track_id: 10 })
    ));
    assert_eq!(
        reg.subscribe_plugin(subscribe_all("plugin-a", 10, true), true),
        Ok(())
    );
    assert_eq!(reg.pending_count("plugin-a"), 1);

    let mut renamed = base.clone();
    renamed.name = Some("电吉他".to_string());
    renamed.revision = 2;
    let mask_name = reg.update_track(renamed.clone());
    assert!(mask_name.is_ok());

    let mut recolored = renamed;
    recolored.color = Some(TrackColorRgba::new(0xFF, 0x57, 0x22, 0xFF));
    recolored.revision = 3;
    let mask_color = reg.update_track(recolored);
    assert!(mask_color.is_ok());

    let events = reg.drain_notifications("plugin-a");
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].new_revision, 3);
    assert!(events[0].change_mask.name_changed);
    assert!(events[0].change_mask.color_changed);
    assert_eq!(reg.pending_count("plugin-a"), 0);
}

#[test]
fn registry_rejects_revision_regression_and_filters_roles() {
    let mut reg = TrackInfoHostRegistry::default();
    let mut master = sample_snapshot(1, "主输出", 5);
    master.flags = master.flags.with_master();
    let mut bus = sample_snapshot(2, "鼓总线", 2);
    bus.flags = bus.flags.with_bus();
    let standard = sample_snapshot(3, "贝斯", 1);

    assert_eq!(reg.register_track(master.clone()), Ok(()));
    assert_eq!(reg.register_track(bus), Ok(()));
    assert_eq!(reg.register_track(standard), Ok(()));

    let mut older = master;
    older.revision = 4;
    assert!(matches!(
        reg.update_track(older),
        Err(TrackInfoSyncError::RevisionRegression {
            track_id: 1,
            current: 5,
            incoming: 4
        })
    ));

    assert_eq!(reg.query_by_role(TrackRoleFilter::Master).len(), 1);
    assert_eq!(reg.query_by_role(TrackRoleFilter::Bus).len(), 1);
    assert_eq!(reg.query_by_role(TrackRoleFilter::Standard).len(), 1);
    assert_eq!(reg.query_by_role(TrackRoleFilter::ReturnTrack).len(), 0);
}

#[test]
fn registry_remove_resync_and_unsubscribe() {
    let mut reg = TrackInfoHostRegistry::new(4, 1);
    assert_eq!(reg.register_track(sample_snapshot(7, "合成器", 1)), Ok(()));
    assert_eq!(
        reg.subscribe_plugin(subscribe_all("plugin-b", 7, false), false),
        Ok(())
    );
    assert_eq!(reg.resync_plugin("plugin-b"), Ok(()));
    assert_eq!(reg.pending_count("plugin-b"), 1);

    let full = reg.update_track({
        let mut next = sample_snapshot(7, "合成器铺底", 2);
        next.is_muted = true;
        next
    });
    assert!(matches!(
        full,
        Err(TrackInfoSyncError::NotificationQueueFull { .. })
    ));
    reg.clear_notifications("plugin-b");

    let removed = reg.remove_track(7);
    assert!(removed.is_ok());
    let events = reg.drain_notifications("plugin-b");
    assert_eq!(events.len(), 1);
    assert!(events[0].change_mask.removed);
    assert!(events[0].snapshot.is_none());

    assert_eq!(reg.unsubscribe_plugin("plugin-b"), Ok(()));
    assert!(matches!(
        reg.unsubscribe_plugin("plugin-b"),
        Err(TrackInfoSyncError::PluginNotSubscribed { .. })
    ));
}

#[test]
fn error_display_messages_are_chinese() {
    let err = TrackInfoSyncError::EmptyTrackName;
    assert_eq!(err.to_string(), "音轨名称不能为空");
    let err2 = TrackInfoSyncError::TrackNotFound { track_id: 9 };
    assert_eq!(err2.to_string(), "未找到音轨 9");
}
