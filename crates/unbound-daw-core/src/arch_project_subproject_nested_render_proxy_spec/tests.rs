use super::{
    EvictionPolicy, InvalidationReason, NestingEdge, ProxyCacheCoordinator, ProxyCacheError,
    ProxyCachePolicy, ProxyFormat, ProxyQualityTier, ProxyState, SampleDepth, SubprojectId,
    SubprojectNode, TailPolicy, fnv1a_64,
};
use std::collections::BTreeSet;

fn make_format(sample_rate_hz: u32, channels: u16, depth: SampleDepth) -> ProxyFormat {
    ProxyFormat {
        sample_rate_hz,
        channels,
        depth,
        quality: ProxyQualityTier::Standard,
    }
}

fn make_node(id: &str, digest: u64, body_frames: u64) -> SubprojectNode {
    SubprojectNode {
        id: SubprojectId::new(id).unwrap_or_else(|e| panic_helper(&e.to_string())),
        display_name: format!("子项目-{}", id),
        revision: 1,
        content_digest: digest,
        tempo_mbpm: 120_000,
        time_sig_num: 4,
        time_sig_den: 4,
        body_frames,
        format: make_format(48_000, 2, SampleDepth::Float32),
        tail_policy: TailPolicy::FixedFrames(4_800),
        pinned: false,
        tags: BTreeSet::new(),
    }
}

fn panic_helper(_msg: &str) -> SubprojectId {
    loop {}
}

fn sid(raw: &str) -> SubprojectId {
    match SubprojectId::new(raw) {
        Ok(id) => id,
        Err(err) => {
            assert!(false, "标识创建失败：{}", err);
            loop {}
        }
    }
}

fn must_ok<T>(res: Result<T, ProxyCacheError>) -> T {
    match res {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "预期成功但返回错误：{}", err);
            loop {}
        }
    }
}

#[test]
fn test_config_and_format_validation() {
    let mut bad_policy = ProxyCachePolicy::default_policy();
    bad_policy.max_nesting_depth = 0;
    assert!(matches!(
        ProxyCacheCoordinator::new(bad_policy),
        Err(ProxyCacheError::InvalidConfig(_))
    ));

    let mut bad_rate = make_node("bad_rate", 1, 1000);
    bad_rate.format.sample_rate_hz = 22_050;
    let mut coord = must_ok(ProxyCacheCoordinator::new(
        ProxyCachePolicy::default_policy(),
    ));
    assert!(matches!(
        coord.register_subproject(bad_rate),
        Err(ProxyCacheError::InvalidAudioFormat(_))
    ));

    assert!(matches!(
        SubprojectId::new("   "),
        Err(ProxyCacheError::EmptyIdentifier(_))
    ));
}

#[test]
fn test_dag_cycle_and_depth_limit() {
    let mut policy = ProxyCachePolicy::default_policy();
    policy.max_nesting_depth = 2;
    let mut coord = must_ok(ProxyCacheCoordinator::new(policy));

    must_ok(coord.register_subproject(make_node("a", 10, 48_000)));
    must_ok(coord.register_subproject(make_node("b", 20, 48_000)));
    must_ok(coord.register_subproject(make_node("c", 30, 48_000)));
    must_ok(coord.register_subproject(make_node("d", 40, 48_000)));

    let self_edge = NestingEdge {
        parent_id: sid("a"),
        child_id: sid("a"),
        instance_id: "self".to_string(),
        start_frame: 0,
        gain_mdb: 0,
        stretch_ratio_bps: 10_000,
        bypassed: false,
    };
    assert!(matches!(
        coord.add_nesting_edge(self_edge),
        Err(ProxyCacheError::SelfCycleDetected(_))
    ));

    must_ok(coord.add_nesting_edge(NestingEdge {
        parent_id: sid("a"),
        child_id: sid("b"),
        instance_id: "inst-1".to_string(),
        start_frame: 0,
        gain_mdb: 0,
        stretch_ratio_bps: 10_000,
        bypassed: false,
    }));
    must_ok(coord.add_nesting_edge(NestingEdge {
        parent_id: sid("b"),
        child_id: sid("c"),
        instance_id: "inst-2".to_string(),
        start_frame: 0,
        gain_mdb: 0,
        stretch_ratio_bps: 10_000,
        bypassed: false,
    }));

    assert!(matches!(
        coord.add_nesting_edge(NestingEdge {
            parent_id: sid("c"),
            child_id: sid("a"),
            instance_id: "cyc".to_string(),
            start_frame: 0,
            gain_mdb: 0,
            stretch_ratio_bps: 10_000,
            bypassed: false,
        }),
        Err(ProxyCacheError::CycleDetected(_))
    ));

    assert!(matches!(
        coord.add_nesting_edge(NestingEdge {
            parent_id: sid("c"),
            child_id: sid("d"),
            instance_id: "too-deep".to_string(),
            start_frame: 0,
            gain_mdb: 0,
            stretch_ratio_bps: 10_000,
            bypassed: false,
        }),
        Err(ProxyCacheError::NestingDepthExceeded { .. })
    ));

    let audit = coord.audit_invariants();
    assert!(audit.healthy);
    assert_eq!(audit.max_depth_observed, 2);
}

#[test]
fn test_bottom_up_nested_render_and_cache_hits() {
    let mut coord = must_ok(ProxyCacheCoordinator::new(
        ProxyCachePolicy::default_policy(),
    ));
    must_ok(coord.register_subproject(make_node("root", 100, 96_000)));
    must_ok(coord.register_subproject(make_node("mid", 200, 48_000)));
    must_ok(coord.register_subproject(make_node("leaf", 300, 24_000)));

    must_ok(coord.add_nesting_edge(NestingEdge {
        parent_id: sid("root"),
        child_id: sid("mid"),
        instance_id: "m1".to_string(),
        start_frame: 0,
        gain_mdb: -3_000,
        stretch_ratio_bps: 10_000,
        bypassed: false,
    }));
    must_ok(coord.add_nesting_edge(NestingEdge {
        parent_id: sid("mid"),
        child_id: sid("leaf"),
        instance_id: "l1".to_string(),
        start_frame: 128,
        gain_mdb: 0,
        stretch_ratio_bps: 10_000,
        bypassed: false,
    }));

    let plan = must_ok(coord.plan_nested_render(&[sid("root")], 1_000));
    assert_eq!(plan.waves.len(), 3);
    assert_eq!(plan.total_tasks(), 3);
    assert!(plan.cache_hits.is_empty());

    let root_task_id = plan.waves[2][0].task_id;
    assert!(matches!(
        coord.begin_render_task(root_task_id, 1_010),
        Err(ProxyCacheError::DependencyNotReady { .. })
    ));

    for wave in &plan.waves {
        for task in wave {
            must_ok(coord.begin_render_task(task.task_id, 1_020));
            let csum = fnv1a_64(task.subproject_id.as_str().as_bytes());
            must_ok(coord.complete_render_task(
                task.task_id,
                48_000,
                task.estimated_bytes,
                csum,
                1_030,
            ));
        }
    }

    let plan2 = must_ok(coord.plan_nested_render(&[sid("root")], 2_000));
    assert!(plan2.is_empty());
    assert_eq!(plan2.cache_hits.len(), 3);
    assert_eq!(coord.metrics().cache_hits, 3);
    assert_eq!(coord.metrics().cache_misses, 3);
    assert_eq!(coord.metrics().hit_rate_bps(), 5_000);
}

#[test]
fn test_content_addressed_deduplication() {
    let mut coord = must_ok(ProxyCacheCoordinator::new(
        ProxyCachePolicy::default_policy(),
    ));
    must_ok(coord.register_subproject(make_node("dup_a", 777, 48_000)));
    must_ok(coord.register_subproject(make_node("dup_b", 777, 48_000)));

    let key_a = must_ok(coord.compute_cache_key(&sid("dup_a")));
    let key_b = must_ok(coord.compute_cache_key(&sid("dup_b")));
    assert_eq!(key_a, key_b);

    let plan_a = must_ok(coord.plan_nested_render(&[sid("dup_a")], 100));
    let task_a = &plan_a.waves[0][0];
    must_ok(coord.begin_render_task(task_a.task_id, 110));
    must_ok(coord.complete_render_task(task_a.task_id, 52_800, 1_024, 0x1234, 120));

    let plan_b = must_ok(coord.plan_nested_render(&[sid("dup_b")], 200));
    assert!(plan_b.is_empty());
    assert_eq!(coord.metrics().dedup_hits, 1);
    assert_eq!(coord.metrics().bytes_saved_by_reuse, 1_024);
}

#[test]
fn test_transitive_invalidation_and_checksum() {
    let mut coord = must_ok(ProxyCacheCoordinator::new(
        ProxyCachePolicy::default_policy(),
    ));
    must_ok(coord.register_subproject(make_node("parent", 1, 48_000)));
    must_ok(coord.register_subproject(make_node("child", 2, 24_000)));
    must_ok(coord.add_nesting_edge(NestingEdge {
        parent_id: sid("parent"),
        child_id: sid("child"),
        instance_id: "c1".to_string(),
        start_frame: 0,
        gain_mdb: 0,
        stretch_ratio_bps: 10_000,
        bypassed: false,
    }));

    let plan = must_ok(coord.plan_nested_render(&[sid("parent")], 10));
    for wave in &plan.waves {
        for task in wave {
            must_ok(coord.begin_render_task(task.task_id, 20));
            must_ok(coord.complete_render_task(task.task_id, 28_800, 2_048, 0xabcd, 30));
        }
    }

    let parent_key = must_ok(coord.compute_cache_key(&sid("parent")));
    let affected = must_ok(coord.update_subproject_content(&sid("child"), 999, 24_000));
    assert_eq!(affected.len(), 2);

    let parent_entry = coord.get_entry(parent_key);
    assert_eq!(parent_entry.map(|e| e.state), Some(ProxyState::Stale));
    assert_eq!(
        parent_entry.and_then(|e| e.invalidation_reason),
        Some(InvalidationReason::ChildProxyChanged)
    );

    assert!(matches!(
        coord.verify_proxy_checksum(parent_key, 0xdead),
        Err(ProxyCacheError::ChecksumMismatch { .. })
    ));
    assert_eq!(
        coord.get_entry(parent_key).map(|e| e.state),
        Some(ProxyState::Corrupted)
    );
}

#[test]
fn test_eviction_policy_and_pin_protection() {
    let mut policy = ProxyCachePolicy::default_policy();
    policy.max_cache_bytes = 5_000;
    policy.soft_watermark_bps = 6_000;
    policy.eviction_policy = EvictionPolicy::StaleThenLru;
    let mut coord = must_ok(ProxyCacheCoordinator::new(policy));

    must_ok(coord.register_subproject(make_node("n1", 1, 100)));
    must_ok(coord.register_subproject(make_node("n2", 2, 100)));
    must_ok(coord.register_subproject(make_node("n3", 3, 100)));

    let p1 = must_ok(coord.plan_nested_render(&[sid("n1")], 10));
    must_ok(coord.begin_render_task(p1.waves[0][0].task_id, 11));
    let k1 = must_ok(coord.complete_render_task(p1.waves[0][0].task_id, 100, 2_000, 1, 12));
    must_ok(coord.set_proxy_pinned(k1, true));

    let p2 = must_ok(coord.plan_nested_render(&[sid("n2")], 20));
    must_ok(coord.begin_render_task(p2.waves[0][0].task_id, 21));
    let k2 = must_ok(coord.complete_render_task(p2.waves[0][0].task_id, 100, 2_000, 2, 22));

    assert!(matches!(
        coord.manual_evict(k1),
        Err(ProxyCacheError::ProxyLockedOrPinned(_))
    ));

    let p3 = must_ok(coord.plan_nested_render(&[sid("n3")], 30));
    must_ok(coord.begin_render_task(p3.waves[0][0].task_id, 31));
    let _k3 = must_ok(coord.complete_render_task(p3.waves[0][0].task_id, 100, 2_000, 3, 32));

    assert_eq!(
        coord.get_entry(k1).map(|e| e.state),
        Some(ProxyState::Valid)
    );
    assert_eq!(
        coord.get_entry(k2).map(|e| e.state),
        Some(ProxyState::Evicted)
    );
    assert!(coord.total_cached_bytes() <= 5_000);
}

#[test]
fn test_snapshot_verify_and_summary_zh() {
    let mut coord = must_ok(ProxyCacheCoordinator::new(
        ProxyCachePolicy::default_policy(),
    ));
    must_ok(coord.register_subproject(make_node("snap", 42, 48_000)));
    let snap = coord.export_snapshot();
    must_ok(coord.verify_snapshot(&snap));

    let mut corrupted = snap.clone();
    corrupted.checksum ^= 1;
    assert!(matches!(
        coord.verify_snapshot(&corrupted),
        Err(ProxyCacheError::SnapshotCorrupted(_))
    ));

    let summary = coord.render_summary_zh();
    assert!(summary.contains("健康"));
    assert!(summary.contains("节点数：1"));
}
