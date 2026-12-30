use super::{
    AOIP_ROUTING_SCHEMA_VERSION, AoipRoutingError, AoipRoutingMatrix, ChannelKey, DscpClass,
    FailoverPolicy, LinkHealth, LinkLeg, MAX_ROOMS, NodeId, PtpLockState, RoomId, RoomNode,
    SnapshotId, evaluate_recovery_hold_elapsed, health_of_leg, is_hitless_ready,
};

fn sample_node(
    node_id: u16,
    room_id: u16,
    name_zh: &str,
    tx_channels: u16,
    rx_channels: u16,
    policy: FailoverPolicy,
) -> RoomNode {
    RoomNode {
        node_id: NodeId(node_id),
        room_id: RoomId(room_id),
        display_name_zh: name_zh.to_string(),
        tx_channels,
        rx_channels,
        dscp_audio: DscpClass::Ef46,
        dscp_ptp: DscpClass::Cs6Clock,
        primary_health: LinkHealth::Up,
        secondary_health: LinkHealth::Up,
        failover_policy: policy,
    }
}

fn setup_two_room_matrix() -> AoipRoutingMatrix {
    let mut matrix = AoipRoutingMatrix::new(0);
    assert!(matrix.register_room(RoomId(1), "控制室 A").is_ok());
    assert!(matrix.register_room(RoomId(2), "录音室 B").is_ok());
    assert!(
        matrix
            .register_node(sample_node(
                10,
                1,
                "主控调音台",
                8,
                8,
                FailoverPolicy::HitlessMergeSt2022_7,
            ))
            .is_ok()
    );
    assert!(
        matrix
            .register_node(sample_node(
                20,
                2,
                "棚内接口箱",
                16,
                4,
                FailoverPolicy::AutoPreferPrimary {
                    recover_hold_ms: 500,
                },
            ))
            .is_ok()
    );
    matrix
}

#[test]
fn new_matrix_initializes_defaults() {
    let matrix = AoipRoutingMatrix::new(7);
    assert_eq!(matrix.schema_version, AOIP_ROUTING_SCHEMA_VERSION);
    assert_eq!(matrix.ptp_status.domain, 7);
    assert_eq!(matrix.ptp_status.lock_state, PtpLockState::FreeRun);
    assert!(matrix.rooms.is_empty());
    assert!(matrix.nodes.is_empty());
    assert!(matrix.rx_subscriptions.is_empty());
    assert!(matrix.snapshots.is_empty());
}

#[test]
fn register_room_enforces_limit_and_allows_update() {
    let mut matrix = AoipRoutingMatrix::new(0);
    for i in 0..MAX_ROOMS {
        let id = RoomId(i as u16);
        assert!(matrix.register_room(id, format!("房间 {i}")).is_ok());
    }
    assert_eq!(
        matrix.register_room(RoomId(MAX_ROOMS as u16), "超限房间"),
        Err(AoipRoutingError::RoomLimitExceeded)
    );
    assert!(matrix.register_room(RoomId(0), "更新房间 0").is_ok());
    assert_eq!(matrix.rooms.get(&RoomId(0)).map(String::as_str), Some("更新房间 0"));
}

#[test]
fn patch_validates_nodes_channels_and_gain() {
    let mut matrix = setup_two_room_matrix();
    let src = ChannelKey {
        node: NodeId(20),
        channel_index: 0,
    };
    let dst = ChannelKey {
        node: NodeId(10),
        channel_index: 1,
    };
    assert_eq!(
        matrix.patch_crosspoint(src, dst, 1201),
        Err(AoipRoutingError::InvalidGainCentiDb(1201))
    );
    assert_eq!(
        matrix.patch_crosspoint(src, dst, -6001),
        Err(AoipRoutingError::InvalidGainCentiDb(-6001))
    );
    assert_eq!(
        matrix.patch_crosspoint(
            ChannelKey {
                node: NodeId(99),
                channel_index: 0,
            },
            dst,
            0
        ),
        Err(AoipRoutingError::UnknownNode(NodeId(99)))
    );
    assert_eq!(
        matrix.patch_crosspoint(
            ChannelKey {
                node: NodeId(20),
                channel_index: 16,
            },
            dst,
            0
        ),
        Err(AoipRoutingError::ChannelOutOfRange {
            node: NodeId(20),
            channel_index: 16,
        })
    );
    assert_eq!(
        matrix.patch_crosspoint(
            src,
            ChannelKey {
                node: NodeId(10),
                channel_index: 8,
            },
            0
        ),
        Err(AoipRoutingError::ChannelOutOfRange {
            node: NodeId(10),
            channel_index: 8,
        })
    );
    assert!(matrix.patch_crosspoint(src, dst, -350).is_ok());
    assert_eq!(
        matrix.rx_subscriptions.get(&dst).map(|s| s.gain_centidb),
        Some(-350)
    );
}

#[test]
fn locked_crosspoint_rejects_overwrite_and_unpatch() {
    let mut matrix = setup_two_room_matrix();
    let src_a = ChannelKey {
        node: NodeId(20),
        channel_index: 0,
    };
    let src_b = ChannelKey {
        node: NodeId(20),
        channel_index: 1,
    };
    let dst = ChannelKey {
        node: NodeId(10),
        channel_index: 0,
    };

    assert!(matrix.patch_crosspoint(src_a, dst, 0).is_ok());
    assert!(matrix.set_crosspoint_lock(dst, true).is_ok());
    assert_eq!(
        matrix.patch_crosspoint(src_b, dst, 100),
        Err(AoipRoutingError::CrosspointLocked(dst))
    );
    assert_eq!(
        matrix.unpatch_destination(dst),
        Err(AoipRoutingError::CrosspointLocked(dst))
    );

    assert!(matrix.set_crosspoint_lock(dst, false).is_ok());
    assert!(matrix.unpatch_destination(dst).is_ok());
    assert!(!matrix.rx_subscriptions.contains_key(&dst));
}

#[test]
fn snapshot_capture_and_recall_respect_locks() {
    let mut matrix = setup_two_room_matrix();
    let src_a = ChannelKey {
        node: NodeId(20),
        channel_index: 0,
    };
    let src_b = ChannelKey {
        node: NodeId(20),
        channel_index: 1,
    };
    let dst_0 = ChannelKey {
        node: NodeId(10),
        channel_index: 0,
    };
    let dst_1 = ChannelKey {
        node: NodeId(10),
        channel_index: 1,
    };

    assert!(matrix.patch_crosspoint(src_a, dst_0, 0).is_ok());
    assert!(matrix.patch_crosspoint(src_b, dst_1, -200).is_ok());
    assert!(matrix.capture_snapshot(SnapshotId(1), "彩排场景").is_ok());

    assert!(matrix.patch_crosspoint(src_b, dst_0, 300).is_ok());
    assert!(matrix.set_crosspoint_lock(dst_0, true).is_ok());
    assert!(matrix.unpatch_destination(dst_1).is_ok());

    let applied = matrix.recall_snapshot(SnapshotId(1), true);
    assert_eq!(applied, Ok(1));
    assert_eq!(
        matrix.rx_subscriptions.get(&dst_0).map(|s| s.source),
        Some(src_b)
    );
    assert_eq!(
        matrix.rx_subscriptions.get(&dst_1).map(|s| s.source),
        Some(src_b)
    );

    let force_applied = matrix.recall_snapshot(SnapshotId(1), false);
    assert_eq!(force_applied, Ok(2));
    assert_eq!(
        matrix.rx_subscriptions.get(&dst_0).map(|s| s.source),
        Some(src_a)
    );
    assert_eq!(
        matrix.recall_snapshot(SnapshotId(404), false),
        Err(AoipRoutingError::UnknownSnapshot(SnapshotId(404)))
    );
}

#[test]
fn failover_policies_and_no_healthy_link() {
    let mut node = sample_node(
        1,
        1,
        "双网节点",
        4,
        4,
        FailoverPolicy::HitlessMergeSt2022_7,
    );
    assert!(is_hitless_ready(&node));
    assert_eq!(health_of_leg(&node, LinkLeg::Primary), LinkHealth::Up);
    assert_eq!(
        AoipRoutingMatrix::select_active_leg(&node, LinkLeg::Secondary),
        Ok(LinkLeg::Secondary)
    );

    node.primary_health = LinkHealth::Down;
    assert!(!is_hitless_ready(&node));
    assert_eq!(
        AoipRoutingMatrix::select_active_leg(&node, LinkLeg::Primary),
        Ok(LinkLeg::Secondary)
    );

    node.secondary_health = LinkHealth::Degraded;
    assert_eq!(
        AoipRoutingMatrix::select_active_leg(&node, LinkLeg::Primary),
        Ok(LinkLeg::Secondary)
    );

    node.secondary_health = LinkHealth::Down;
    assert_eq!(
        AoipRoutingMatrix::select_active_leg(&node, LinkLeg::Primary),
        Err(AoipRoutingError::NoHealthyLink(NodeId(1)))
    );

    node.primary_health = LinkHealth::Up;
    node.secondary_health = LinkHealth::Up;
    node.failover_policy = FailoverPolicy::AutoPreferSecondary {
        recover_hold_ms: 800,
    };
    assert!(!evaluate_recovery_hold_elapsed(node.failover_policy, 799));
    assert!(evaluate_recovery_hold_elapsed(node.failover_policy, 800));
    assert_eq!(
        AoipRoutingMatrix::select_active_leg(&node, LinkLeg::Primary),
        Ok(LinkLeg::Secondary)
    );

    node.failover_policy = FailoverPolicy::ManualLock(LinkLeg::Primary);
    node.primary_health = LinkHealth::Down;
    assert_eq!(
        AoipRoutingMatrix::select_active_leg(&node, LinkLeg::Secondary),
        Err(AoipRoutingError::NoHealthyLink(NodeId(1)))
    );
}

#[test]
fn list_sources_and_deterministic_json() {
    let mut matrix = setup_two_room_matrix();
    let sources = matrix.list_sources_for_room(RoomId(2));
    assert_eq!(sources.len(), 16);
    assert!(sources.contains(&ChannelKey {
        node: NodeId(20),
        channel_index: 0,
    }));
    assert!(sources.contains(&ChannelKey {
        node: NodeId(20),
        channel_index: 15,
    }));

    assert!(
        matrix
            .patch_crosspoint(
                ChannelKey {
                    node: NodeId(20),
                    channel_index: 2,
                },
                ChannelKey {
                    node: NodeId(10),
                    channel_index: 3,
                },
                -100,
            )
            .is_ok()
    );
    assert!(matrix.capture_snapshot(SnapshotId(10), "主备切换").is_ok());

    let json_a = matrix.to_deterministic_json();
    let json_b = matrix.to_deterministic_json();
    assert!(json_a.is_ok());
    assert_eq!(json_a, json_b);
    if let Ok(text) = json_a {
        assert!(text.contains("控制室 A"));
        assert!(text.contains("00010:00003"));
    }
}

#[test]
fn dscp_and_error_display_are_simplified_chinese() {
    assert_eq!(DscpClass::Ef46.code_point(), 46);
    assert_eq!(DscpClass::Cs6Clock.code_point(), 48);
    assert!(DscpClass::Ef46.label_zh().contains("实时音频"));
    assert!(PtpLockState::Locked.label_zh().contains("已锁定"));
    assert!(
        AoipRoutingError::RoomLimitExceeded
            .to_string()
            .contains("房间数量超出上限")
    );
    assert!(
        AoipRoutingError::NoHealthyLink(NodeId(5))
            .to_string()
            .contains("主备双链路均不可用")
    );
}
