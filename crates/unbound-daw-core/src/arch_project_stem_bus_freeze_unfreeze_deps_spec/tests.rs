use super::*;

fn sample_node(id: &str, kind: StemNodeKind, cpu: u32, duration: u64) -> StemNodeSpec {
    StemNodeSpec {
        id: id.to_owned(),
        label: format!("轨道-{id}"),
        kind,
        channel_count: 2,
        plugin_fingerprint: 0x1001,
        source_revision: 1,
        state: FreezeState::Live,
        cpu_cost_units: cpu,
        duration_samples: duration,
        tail_samples: 4800,
        sample_rate_hz: 48_000,
        cache_format: CacheAudioFormat::Float32,
    }
}

fn sample_edge(from: &str, to: &str, kind: DepEdgeKind) -> DepEdge {
    DepEdge {
        from: from.to_owned(),
        to: to.to_owned(),
        kind,
        gain_db_tenths: 0,
        active: true,
    }
}

fn sample_graph() -> StemBusFreezeGraph {
    let policy = DiskCachePolicy {
        max_total_bytes: 1_000_000,
        soft_limit_bytes: 800_000,
        max_entry_count: 32,
        verify_checksum_on_read: true,
        protect_active_frozen: true,
        evict_stale_first: true,
    };
    let mut g = StemBusFreezeGraph::new(policy).ok().into_iter().next();
    let mut graph = match g.take() {
        Some(v) => v,
        None => unreachable_error_fallback(),
    };
    assert!(
        graph
            .add_node(sample_node("kick", StemNodeKind::AudioTrack, 12, 10_000))
            .is_ok()
    );
    assert!(
        graph
            .add_node(sample_node("snare", StemNodeKind::AudioTrack, 18, 10_000))
            .is_ok()
    );
    assert!(
        graph
            .add_node(sample_node("drums", StemNodeKind::GroupBus, 25, 10_000))
            .is_ok()
    );
    assert!(
        graph
            .add_node(sample_node("reverb", StemNodeKind::AuxSendBus, 35, 10_000))
            .is_ok()
    );
    assert!(
        graph
            .add_node(sample_node("master", StemNodeKind::MasterBus, 15, 10_000))
            .is_ok()
    );
    assert!(
        graph
            .add_edge(sample_edge("kick", "drums", DepEdgeKind::Route))
            .is_ok()
    );
    assert!(
        graph
            .add_edge(sample_edge("snare", "drums", DepEdgeKind::Route))
            .is_ok()
    );
    assert!(
        graph
            .add_edge(sample_edge("drums", "reverb", DepEdgeKind::PostFaderSend))
            .is_ok()
    );
    assert!(
        graph
            .add_edge(sample_edge("drums", "master", DepEdgeKind::Route))
            .is_ok()
    );
    assert!(
        graph
            .add_edge(sample_edge("reverb", "master", DepEdgeKind::Route))
            .is_ok()
    );
    graph
}

fn unreachable_error_fallback() -> StemBusFreezeGraph {
    StemBusFreezeGraph {
        nodes: BTreeMap::new(),
        edges: BTreeSet::new(),
        cache: BTreeMap::new(),
        policy: DiskCachePolicy::default(),
    }
}

#[test]
fn test_policy_and_node_validation() {
    let bad_policy = DiskCachePolicy {
        max_total_bytes: 0,
        soft_limit_bytes: 0,
        max_entry_count: 1,
        verify_checksum_on_read: true,
        protect_active_frozen: true,
        evict_stale_first: true,
    };
    assert_eq!(
        StemBusFreezeGraph::new(bad_policy),
        Err(FreezeDepError::InvalidCacheLimit)
    );
    let mut g = sample_graph();
    assert_eq!(
        g.add_node(sample_node("   ", StemNodeKind::AudioTrack, 1, 100)),
        Err(FreezeDepError::EmptyNodeId)
    );
    assert_eq!(
        g.add_node(sample_node("kick", StemNodeKind::AudioTrack, 1, 100)),
        Err(FreezeDepError::DuplicateNode("kick".to_owned()))
    );
    let mut bad_ch = sample_node("bass", StemNodeKind::InstrumentTrack, 5, 100);
    bad_ch.channel_count = 0;
    assert_eq!(
        g.add_node(bad_ch),
        Err(FreezeDepError::InvalidChannelCount(0))
    );
    let mut bad_sr = sample_node("vox", StemNodeKind::AudioTrack, 5, 100);
    bad_sr.sample_rate_hz = 0;
    assert_eq!(
        g.add_node(bad_sr),
        Err(FreezeDepError::InvalidSampleRate(0))
    );
}

#[test]
fn test_edge_cycle_and_self_dependency_rejected() {
    let mut g = sample_graph();
    assert_eq!(
        g.add_edge(sample_edge("kick", "kick", DepEdgeKind::Route)),
        Err(FreezeDepError::SelfDependency("kick".to_owned()))
    );
    assert_eq!(
        g.add_edge(sample_edge("master", "kick", DepEdgeKind::Sidechain)),
        Err(FreezeDepError::CycleDetected {
            from: "master".to_owned(),
            to: "kick".to_owned(),
        })
    );
    assert_eq!(
        g.add_edge(sample_edge("kick", "drums", DepEdgeKind::Route)),
        Err(FreezeDepError::DuplicateEdge {
            from: "kick".to_owned(),
            to: "drums".to_owned(),
            kind: DepEdgeKind::Route,
        })
    );
}

#[test]
fn test_topological_order_and_closures() {
    let g = sample_graph();
    let topo = match g.topological_order() {
        Ok(v) => v,
        Err(e) => panic_free_fail(&e.to_string()),
    };
    let pos = |id: &str| topo.iter().position(|x| x == id).unwrap_or(usize::MAX);
    assert!(pos("kick") < pos("drums"));
    assert!(pos("snare") < pos("drums"));
    assert!(pos("drums") < pos("reverb"));
    assert!(pos("drums") < pos("master"));
    assert!(pos("reverb") < pos("master"));

    let up = g.upstream_closure("master").unwrap_or_default();
    assert_eq!(up.len(), 4);
    assert!(up.contains("kick"));
    assert!(up.contains("snare"));
    assert!(up.contains("drums"));
    assert!(up.contains("reverb"));

    let down = g.downstream_closure("kick").unwrap_or_default();
    assert_eq!(down.len(), 3);
    assert!(down.contains("drums"));
    assert!(down.contains("reverb"));
    assert!(down.contains("master"));
}

#[test]
fn test_freeze_plan_and_commit_flow() {
    let mut g = sample_graph();
    let blocked = g.plan_freeze("drums", false);
    assert!(matches!(
        blocked,
        Err(FreezeDepError::UpstreamNotFrozen { .. })
    ));

    let plan = match g.plan_freeze("drums", true) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let ids: Vec<&str> = plan.steps.iter().map(|s| s.node_id.as_str()).collect();
    assert_eq!(ids, vec!["kick", "snare", "drums"]);
    assert_eq!(plan.total_cpu_saved_units, 55);

    assert!(g.begin_freeze("kick").is_ok());
    assert!(g.commit_freeze("kick", 10, 120_000, 0xaa01).is_ok());
    assert!(g.commit_freeze("snare", 11, 120_000, 0xaa02).is_ok());
    assert!(g.commit_freeze("drums", 12, 160_000, 0xaa03).is_ok());

    let health = g.audit_health();
    assert_eq!(health.frozen_count, 3);
    assert_eq!(health.live_count, 2);
    assert_eq!(health.total_cache_bytes, 400_000);
    assert_eq!(health.saved_cpu_units, 55);
    assert_eq!(health.utilization_bps, 4_000);
    assert!(health.missing_cache_nodes.is_empty());
    assert!(health.orphan_cache_keys.is_empty());
}

#[test]
fn test_source_change_invalidation_and_cache_key_change() {
    let mut g = sample_graph();
    let key_before = g.compute_cache_key("drums").unwrap_or_default();
    assert!(g.commit_freeze("kick", 1, 100_000, 0x1111).is_ok());
    assert!(g.commit_freeze("snare", 2, 100_000, 0x2222).is_ok());
    assert!(g.commit_freeze("drums", 3, 150_000, 0x3333).is_ok());

    let invalidated = g.mark_source_changed("kick", 2, 0x9999).unwrap_or_default();
    assert!(invalidated.contains("kick"));
    assert!(invalidated.contains("drums"));
    assert!(!invalidated.contains("snare"));
    assert_eq!(g.node("kick").map(|n| n.state), Some(FreezeState::Stale));
    assert_eq!(g.node("drums").map(|n| n.state), Some(FreezeState::Stale));
    assert_eq!(g.node("snare").map(|n| n.state), Some(FreezeState::Frozen));

    let key_after = g.compute_cache_key("drums").unwrap_or_default();
    assert_ne!(key_before, key_after);
}

#[test]
fn test_unfreeze_block_and_cascade() {
    let mut g = sample_graph();
    assert!(g.commit_freeze("kick", 1, 100_000, 0x11).is_ok());
    assert!(g.commit_freeze("snare", 2, 100_000, 0x22).is_ok());
    assert!(g.commit_freeze("drums", 3, 100_000, 0x33).is_ok());

    let blocked = g.unfreeze_node("kick", false, true);
    assert!(matches!(
        blocked,
        Err(FreezeDepError::DownstreamBlocked { .. })
    ));

    let report = match g.unfreeze_node("kick", true, true) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(report.unfrozen_nodes, vec!["drums", "kick"]);
    assert_eq!(report.freed_bytes, 200_000);
    assert_eq!(g.node("kick").map(|n| n.state), Some(FreezeState::Live));
    assert_eq!(g.node("drums").map(|n| n.state), Some(FreezeState::Live));
    assert_eq!(g.node("snare").map(|n| n.state), Some(FreezeState::Frozen));
}

#[test]
fn test_cache_verify_pin_and_eviction() {
    let mut g = sample_graph();
    assert!(g.commit_freeze("kick", 1, 300_000, 0x5555).is_ok());
    assert!(g.commit_freeze("snare", 2, 300_000, 0x6666).is_ok());
    assert!(g.commit_freeze("drums", 3, 300_000, 0x7777).is_ok());

    assert_eq!(g.verify_cache_entry("kick", 0x5555), Ok(true));
    assert!(matches!(
        g.verify_cache_entry("kick", 0xdead),
        Err(FreezeDepError::CacheChecksumMismatch { .. })
    ));

    let _ = g.mark_source_changed("snare", 2, 0x8888);
    let _ = g.touch_cache_entry("snare", 50);
    assert!(g.set_cache_pinned("kick", true).is_ok());

    let evict = match g.evict_to_fit(400_000) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(evict.evicted_node_ids, vec!["drums"]);
    assert_eq!(evict.freed_bytes, 300_000);
    assert_eq!(evict.remaining_bytes, 600_000);
    assert_eq!(g.node("kick").map(|n| n.state), Some(FreezeState::Frozen));
    assert_eq!(g.node("snare").map(|n| n.state), Some(FreezeState::Stale));
    assert_eq!(g.node("drums").map(|n| n.state), Some(FreezeState::Live));

    let pinned_block = g.evict_to_fit(900_000);
    assert!(matches!(
        pinned_block,
        Err(FreezeDepError::CacheQuotaExceeded { .. })
    ));
}

#[test]
fn test_estimate_bytes_and_snapshot_digest_deterministic() {
    let bytes_24 = estimate_pcm_bytes(48_000, 4_800, 2, CacheAudioFormat::Pcm24);
    let bytes_32 = estimate_pcm_bytes(48_000, 4_800, 2, CacheAudioFormat::Float32);
    let bytes_64 = estimate_pcm_bytes(48_000, 4_800, 2, CacheAudioFormat::Float64);
    assert_eq!(bytes_24, 316_800);
    assert_eq!(bytes_32, 422_400);
    assert_eq!(bytes_64, 844_800);

    let g1 = sample_graph();
    let g2 = sample_graph();
    assert_eq!(g1.snapshot_digest(), g2.snapshot_digest());
}

fn panic_free_fail(msg: &str) -> Vec<String> {
    assert!(false, "{msg}");
    Vec::new()
}
