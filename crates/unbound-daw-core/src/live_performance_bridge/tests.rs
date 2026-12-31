use std::collections::BTreeMap;

use super::{
    ActiveBusSource, DEFAULT_FAILOVER_RAMP_MS_X100, FailoverMode, FailoverReason,
    HARDWARE_REDUNDANCY_FAILOVER_EXT_KEY, LIVE_PERFORMANCE_BRIDGE_EXT_KEY,
    LIVE_PERFORMANCE_BRIDGE_SCHEMA_VERSION, LIVE_SETLIST_EXT_KEY, LivePerformanceBridgeError,
    LivePerformanceCoordinator, MAX_SETLIST_SONGS, NodeRole, PreloadSlotState, RedundancyNodeSpec,
    RedundancyTopologySnapshot, SetlistSectionCue, SetlistSnapshot, SetlistSongEntry,
    SongTransitionMode, WatchdogPolicy, decode_coordinator_json, decode_setlist_json,
    decode_topology_json, encode_coordinator_json, encode_setlist_json, encode_topology_json,
    load_live_performance, load_live_performance_or_default, load_redundancy_topology,
    load_setlist_snapshot, remove_live_performance, remove_redundancy_topology,
    remove_setlist_snapshot, save_live_performance, save_redundancy_topology,
    save_setlist_snapshot,
};

fn build_song(idx: usize) -> SetlistSongEntry {
    SetlistSongEntry {
        song_id: format!("song-{idx:02}"),
        title: format!("现场曲目 \"{idx}\"\\序幕\n第一段"),
        bpm_millies: 120_000 + (idx as u32) * 500,
        time_sig_num: 4,
        time_sig_den: 4,
        key_signature: "Cmin".to_string(),
        transition_mode: match idx % 5 {
            0 => SongTransitionMode::Immediate,
            1 => SongTransitionMode::BarQuantized,
            2 => SongTransitionMode::EndOfSection,
            3 => SongTransitionMode::EndOfSong,
            _ => SongTransitionMode::ManualArmOnly,
        },
        crossfade_ms: 800,
        preload_lead_ms: 3_000,
        target_latency_us: 2_500,
        cues: vec![
            SetlistSectionCue {
                cue_id: format!("cue-{idx:02}-intro"),
                label: "前奏".to_string(),
                start_tick: 0,
                end_tick: 1_920,
                loop_enabled: false,
                jump_allowed: true,
            },
            SetlistSectionCue {
                cue_id: format!("cue-{idx:02}-chorus"),
                label: "副歌".to_string(),
                start_tick: 1_920,
                end_tick: 5_760,
                loop_enabled: true,
                jump_allowed: true,
            },
        ],
        notes: format!("舞台灯光提示 #{idx}"),
    }
}

fn build_fifty_song_setlist() -> SetlistSnapshot {
    let mut extra_metadata = BTreeMap::new();
    extra_metadata.insert("tour".to_string(), "2027 巡演".to_string());
    SetlistSnapshot {
        schema_version: LIVE_PERFORMANCE_BRIDGE_SCHEMA_VERSION,
        setlist_id: "tour-main-50".to_string(),
        display_name: "主舞台 50 曲演出单".to_string(),
        show_locked: true,
        songs: (0..MAX_SETLIST_SONGS).map(build_song).collect(),
        active_index: Some(0),
        armed_index: Some(1),
        extra_metadata,
    }
}

fn build_four_node_topology() -> RedundancyTopologySnapshot {
    let mut extra_metadata = BTreeMap::new();
    extra_metadata.insert("stage".to_string(), "主会场 A".to_string());
    RedundancyTopologySnapshot {
        schema_version: LIVE_PERFORMANCE_BRIDGE_SCHEMA_VERSION,
        cluster_id: "live-cluster-4".to_string(),
        display_name: "双机双备冗余集群".to_string(),
        nodes: vec![
            RedundancyNodeSpec {
                node_id: "node-a".to_string(),
                display_name: "主控机 A".to_string(),
                role: NodeRole::Primary,
                device_fingerprint: "fp-a".to_string(),
                sample_rate_hz: 48_000,
                buffer_frames: 128,
                priority: 100,
            },
            RedundancyNodeSpec {
                node_id: "node-b".to_string(),
                display_name: "热备机 B".to_string(),
                role: NodeRole::HotStandby,
                device_fingerprint: "fp-b".to_string(),
                sample_rate_hz: 48_000,
                buffer_frames: 128,
                priority: 80,
            },
            RedundancyNodeSpec {
                node_id: "node-c".to_string(),
                display_name: "冷备机 C".to_string(),
                role: NodeRole::ColdSpare,
                device_fingerprint: "fp-c".to_string(),
                sample_rate_hz: 48_000,
                buffer_frames: 128,
                priority: 50,
            },
            RedundancyNodeSpec {
                node_id: "node-obs".to_string(),
                display_name: "监控节点 D".to_string(),
                role: NodeRole::Observer,
                device_fingerprint: "fp-obs".to_string(),
                sample_rate_hz: 48_000,
                buffer_frames: 256,
                priority: 1,
            },
        ],
        policy: WatchdogPolicy {
            heartbeat_interval_ms: 200,
            missed_threshold: 3,
            xrun_spike_limit: 2,
            max_clock_drift_ppm: 40,
            cooldown_ms: 4_000,
            failover_mode: FailoverMode::Automatic,
            fencing_enabled: true,
        },
        extra_metadata,
    }
}

#[test]
fn fifty_song_and_four_node_roundtrip_is_lossless() {
    let setlist = build_fifty_song_setlist();
    let topology = build_four_node_topology();
    let mut coordinator =
        match LivePerformanceCoordinator::new(setlist, topology, "node-a".to_string()) {
            Ok(c) => c,
            Err(err) => {
                assert!(false, "初始化失败：{err}");
                return;
            }
        };
    assert!(coordinator.trigger_song_transition(12).is_ok());
    assert!(
        coordinator
            .plan_failover(
                "node-b",
                FailoverReason::HeartbeatTimeout,
                DEFAULT_FAILOVER_RAMP_MS_X100,
            )
            .is_ok()
    );
    coordinator
        .extra_metadata
        .insert("venue".to_string(), "台北小巨蛋".to_string());

    let encoded = match encode_coordinator_json(&coordinator) {
        Ok(text) => text,
        Err(err) => {
            assert!(false, "序列化失败：{err}");
            return;
        }
    };
    let decoded = match decode_coordinator_json(&encoded) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "反序列化失败：{err}");
            return;
        }
    };
    assert_eq!(decoded, coordinator);
}

#[test]
fn setlist_rejects_fifty_one_songs() {
    let mut setlist = build_fifty_song_setlist();
    setlist.songs.push(build_song(50));
    let err = setlist.validate();
    assert_eq!(
        err,
        Err(LivePerformanceBridgeError::SetlistTooLarge {
            count: 51,
            max: MAX_SETLIST_SONGS,
        })
    );
    if let Err(e) = err {
        assert!(e.to_string().contains("演出曲目数量超限"));
    }
}

#[test]
fn setlist_rejects_invalid_song_constraints() {
    let mut dup = SetlistSnapshot::empty_default();
    dup.songs = vec![build_song(1), build_song(1)];
    assert!(matches!(
        dup.validate(),
        Err(LivePerformanceBridgeError::DuplicateSongId { .. })
    ));

    let mut bad_bpm = SetlistSnapshot::empty_default();
    let mut song = build_song(2);
    song.bpm_millies = 10_000;
    bad_bpm.songs = vec![song];
    assert!(matches!(
        bad_bpm.validate(),
        Err(LivePerformanceBridgeError::InvalidBpm { .. })
    ));

    let mut bad_sig = SetlistSnapshot::empty_default();
    let mut song_sig = build_song(3);
    song_sig.time_sig_den = 3;
    bad_sig.songs = vec![song_sig];
    assert!(matches!(
        bad_sig.validate(),
        Err(LivePerformanceBridgeError::InvalidTimeSignature { .. })
    ));

    let mut bad_cue = SetlistSnapshot::empty_default();
    let mut song_cue = build_song(4);
    song_cue.cues[0].end_tick = 0;
    bad_cue.songs = vec![song_cue];
    assert!(matches!(
        bad_cue.validate(),
        Err(LivePerformanceBridgeError::InvalidCueRange { .. })
    ));

    let mut bad_idx = SetlistSnapshot::empty_default();
    bad_idx.songs = vec![build_song(5)];
    bad_idx.armed_index = Some(2);
    assert!(matches!(
        bad_idx.validate(),
        Err(LivePerformanceBridgeError::IndexOutOfBounds { .. })
    ));
}

#[test]
fn extra_fields_save_load_remove_coordinator() {
    let mut extra = BTreeMap::new();
    let coordinator = match LivePerformanceCoordinator::new(
        build_fifty_song_setlist(),
        build_four_node_topology(),
        "node-a".to_string(),
    ) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };

    assert!(save_live_performance(&mut extra, &coordinator).is_ok());
    assert!(extra.contains_key(LIVE_PERFORMANCE_BRIDGE_EXT_KEY));
    assert!(extra.contains_key(LIVE_SETLIST_EXT_KEY));
    assert!(extra.contains_key(HARDWARE_REDUNDANCY_FAILOVER_EXT_KEY));

    let loaded = load_live_performance(&extra);
    assert_eq!(loaded, Ok(Some(coordinator)));

    assert!(remove_live_performance(&mut extra));
    assert!(!remove_live_performance(&mut extra));
    assert_eq!(load_live_performance(&extra), Ok(None));
}

#[test]
fn missing_extra_fields_returns_backward_compatible_default() {
    let extra = BTreeMap::new();
    assert_eq!(load_live_performance(&extra), Ok(None));
    let fallback = load_live_performance_or_default(&extra);
    assert_eq!(
        fallback,
        Ok(LivePerformanceCoordinator::single_node_default())
    );
}

#[test]
fn individual_setlist_and_topology_persistence_work() {
    let mut extra = BTreeMap::new();
    let setlist = build_fifty_song_setlist();
    let topology = build_four_node_topology();

    assert!(save_setlist_snapshot(&mut extra, &setlist).is_ok());
    assert!(save_redundancy_topology(&mut extra, &topology).is_ok());

    assert_eq!(load_setlist_snapshot(&extra), Ok(Some(setlist.clone())));
    assert_eq!(load_redundancy_topology(&extra), Ok(Some(topology.clone())));

    let combined = load_live_performance(&extra);
    assert!(combined.is_ok());
    if let Ok(Some(c)) = combined {
        assert_eq!(c.setlist, setlist);
        assert_eq!(c.topology, topology);
        assert_eq!(c.active_node_id, "node-a");
    }

    assert!(remove_setlist_snapshot(&mut extra));
    assert!(remove_redundancy_topology(&mut extra));
    assert_eq!(load_setlist_snapshot(&extra), Ok(None));
    assert_eq!(load_redundancy_topology(&extra), Ok(None));
}

#[test]
fn failover_switches_bus_and_blocks_observer_promotion() {
    let mut coordinator = match LivePerformanceCoordinator::new(
        build_fifty_song_setlist(),
        build_four_node_topology(),
        "node-a".to_string(),
    ) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };
    assert_eq!(coordinator.active_bus, ActiveBusSource::PrimaryBus);

    let observer_err = coordinator.plan_failover(
        "node-obs",
        FailoverReason::ManualSwitch,
        DEFAULT_FAILOVER_RAMP_MS_X100,
    );
    assert!(matches!(
        observer_err,
        Err(LivePerformanceBridgeError::NodeNotPromotable { .. })
    ));

    let ramp_err = coordinator.plan_failover("node-b", FailoverReason::ManualSwitch, 0);
    assert_eq!(
        ramp_err,
        Err(LivePerformanceBridgeError::InvalidFailoverRamp { ramp_ms_x100: 0 })
    );

    let ok_cmd = coordinator.plan_failover(
        "node-b",
        FailoverReason::PrimaryOffline,
        DEFAULT_FAILOVER_RAMP_MS_X100,
    );
    assert!(ok_cmd.is_ok());
    assert_eq!(coordinator.active_node_id, "node-b");
    assert_eq!(coordinator.active_bus, ActiveBusSource::StandbyBus);
}

#[test]
fn setlist_and_topology_standalone_json_roundtrip() {
    let setlist = build_fifty_song_setlist();
    let encoded_s = match encode_setlist_json(&setlist) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "曲单编码失败：{err}");
            return;
        }
    };
    assert_eq!(decode_setlist_json(&encoded_s), Ok(setlist));

    let topology = build_four_node_topology();
    let encoded_t = match encode_topology_json(&topology) {
        Ok(t) => t,
        Err(err) => {
            assert!(false, "拓扑编码失败：{err}");
            return;
        }
    };
    assert_eq!(decode_topology_json(&encoded_t), Ok(topology));
}

#[test]
fn topology_rejects_five_nodes_and_empty_cluster() {
    let mut empty = RedundancyTopologySnapshot::single_node_default();
    empty.nodes.clear();
    assert_eq!(
        empty.validate(),
        Err(LivePerformanceBridgeError::EmptyTopology)
    );

    let mut five = build_four_node_topology();
    five.nodes.push(RedundancyNodeSpec {
        node_id: "node-e".to_string(),
        display_name: "多余节点".to_string(),
        role: NodeRole::ColdSpare,
        device_fingerprint: "fp-e".to_string(),
        sample_rate_hz: 48_000,
        buffer_frames: 128,
        priority: 10,
    });
    assert_eq!(
        five.validate(),
        Err(LivePerformanceBridgeError::TopologyNodeLimitExceeded { count: 5, max: 4 })
    );
}

#[test]
fn transition_intent_and_readonly_summary_match_state() {
    let mut coordinator = match LivePerformanceCoordinator::new(
        build_fifty_song_setlist(),
        build_four_node_topology(),
        "node-a".to_string(),
    ) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };
    let intent = coordinator.trigger_song_transition(7);
    assert!(intent.is_ok());
    if let Ok(item) = intent {
        assert_eq!(item.song_id, "song-07");
        assert_eq!(item.preload_state, PreloadSlotState::Active);
    }
    let summary = coordinator.setlist_summary();
    assert_eq!(summary.total_songs, MAX_SETLIST_SONGS);
    assert_eq!(summary.total_cues, MAX_SETLIST_SONGS * 2);
    assert_eq!(summary.active_song_id.as_deref(), Some("song-07"));
    assert_eq!(summary.armed_song_id.as_deref(), Some("song-01"));
    assert!(summary.show_locked);
}

#[test]
fn invalid_json_and_schema_version_return_chinese_errors() {
    let bad_json = decode_coordinator_json("{broken");
    assert!(matches!(
        bad_json,
        Err(LivePerformanceBridgeError::JsonParseError { .. })
    ));

    let mut bad_ver = SetlistSnapshot::empty_default();
    bad_ver.schema_version = 99;
    let err = encode_setlist_json(&bad_ver);
    assert_eq!(
        err,
        Err(LivePerformanceBridgeError::UnsupportedSchemaVersion {
            found: 99,
            expected: LIVE_PERFORMANCE_BRIDGE_SCHEMA_VERSION,
        })
    );
    if let Err(e) = err {
        assert!(e.to_string().contains("不支持的架构版本"));
    }
}

#[test]
fn preload_progress_over_permille_rejected() {
    let err = PreloadSlotState::Preloading {
        progress_permille: 1_001,
    }
    .validate();
    assert_eq!(
        err,
        Err(LivePerformanceBridgeError::InvalidPreloadProgress {
            progress_permille: 1_001,
        })
    );
}
