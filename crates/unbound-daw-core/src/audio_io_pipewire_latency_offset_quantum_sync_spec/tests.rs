use super::{
    LatencyDirection, LatencySyncError, NodeDescriptor, NodeId, NodeRole, PipewireLatencyGraph,
    QuantumPolicy, SpaLatencyParam,
};

fn default_policy() -> QuantumPolicy {
    QuantumPolicy {
        min_quantum: 64,
        max_quantum: 1024,
        default_quantum: 256,
        force_quantum: None,
        require_power_of_two: true,
        cooldown_cycles: 2,
    }
}

fn input_param(
    min_q: f32,
    max_q: f32,
    min_r: i32,
    max_r: i32,
    min_ns: u64,
    max_ns: u64,
) -> SpaLatencyParam {
    SpaLatencyParam {
        direction: LatencyDirection::Input,
        min_quantum: min_q,
        max_quantum: max_q,
        min_rate: min_r,
        max_rate: max_r,
        min_ns,
        max_ns,
    }
}

fn output_param(
    min_q: f32,
    max_q: f32,
    min_r: i32,
    max_r: i32,
    min_ns: u64,
    max_ns: u64,
) -> SpaLatencyParam {
    SpaLatencyParam {
        direction: LatencyDirection::Output,
        min_quantum: min_q,
        max_quantum: max_q,
        min_rate: min_r,
        max_rate: max_r,
        min_ns,
        max_ns,
    }
}

#[test]
fn propagates_upstream_and_downstream_latencies_in_dag() {
    let mut graph = match PipewireLatencyGraph::new(48_000, default_policy()) {
        Ok(g) => g,
        Err(err) => {
            assert!(false, "初始化图失败：{}", err);
            return;
        }
    };

    let n1 = NodeId(1);
    let n2 = NodeId(2);
    let n3 = NodeId(3);
    assert!(
        graph
            .add_node(NodeDescriptor::new(n1, NodeRole::Driver, 64, 512))
            .is_ok()
    );
    assert!(
        graph
            .add_node(NodeDescriptor::new(n2, NodeRole::Follower, 64, 1024))
            .is_ok()
    );
    assert!(
        graph
            .add_node(NodeDescriptor::new(n3, NodeRole::Follower, 64, 1024))
            .is_ok()
    );
    assert!(graph.connect(n1, n2).is_ok());
    assert!(graph.connect(n2, n3).is_ok());

    assert!(
        graph
            .update_intrinsic_latency(n1, input_param(0.0, 1.0, 0, 48, 0, 100_000))
            .is_ok()
    );
    assert!(
        graph
            .update_intrinsic_latency(n2, input_param(0.0, 0.5, 0, 48, 0, 50_000))
            .is_ok()
    );
    assert!(
        graph
            .update_intrinsic_latency(n3, output_param(0.0, 1.0, 0, 96, 0, 200_000))
            .is_ok()
    );
    assert!(
        graph
            .update_intrinsic_latency(n2, output_param(0.0, 0.0, 0, 48, 0, 100_000))
            .is_ok()
    );

    let snap = match graph.recalculate(None) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "延迟重算失败：{}", err);
            return;
        }
    };

    assert_eq!(snap.active_quantum, 256);
    assert_eq!(snap.revision, 1);
    assert_eq!(snap.changed_nodes.len(), 3);

    if let Some(r3) = snap.reports.get(&n3) {
        assert_eq!(r3.input_latency.max_quantum, 1.5);
        assert_eq!(r3.input_latency.max_rate, 96);
        assert_eq!(r3.input_latency.max_ns, 150_000);
    } else {
        assert!(false, "缺少节点 3 报告");
    }

    if let Some(r1) = snap.reports.get(&n1) {
        assert_eq!(r1.output_latency.max_quantum, 1.0);
        assert_eq!(r1.output_latency.max_rate, 144);
        assert_eq!(r1.output_latency.max_ns, 300_000);
    } else {
        assert!(false, "缺少节点 1 报告");
    }
}

#[test]
fn detects_cycle_in_graph() {
    let mut graph = match PipewireLatencyGraph::new(48_000, default_policy()) {
        Ok(g) => g,
        Err(_) => {
            assert!(false, "初始化失败");
            return;
        }
    };
    let a = NodeId(10);
    let b = NodeId(20);
    assert!(
        graph
            .add_node(NodeDescriptor::new(a, NodeRole::Driver, 64, 512))
            .is_ok()
    );
    assert!(
        graph
            .add_node(NodeDescriptor::new(b, NodeRole::Follower, 64, 512))
            .is_ok()
    );
    assert!(graph.connect(a, b).is_ok());
    assert!(graph.connect(b, a).is_ok());

    let res = graph.recalculate(None);
    assert_eq!(res.err(), Some(LatencySyncError::CycleDetected));
}

#[test]
fn enforces_driver_bounds_power_of_two_and_cooldown() {
    let mut graph = match PipewireLatencyGraph::new(48_000, default_policy()) {
        Ok(g) => g,
        Err(_) => {
            assert!(false, "初始化失败");
            return;
        }
    };
    let d1 = NodeId(1);
    assert!(
        graph
            .add_node(NodeDescriptor::new(d1, NodeRole::Driver, 128, 512))
            .is_ok()
    );

    let s1 = match graph.recalculate(Some(190)) {
        Ok(s) => s,
        Err(_) => {
            assert!(false, "第 1 次重算失败");
            return;
        }
    };
    assert_eq!(s1.active_quantum, 256);
    assert!(!s1.quantum_changed);

    let s2 = match graph.recalculate(Some(900)) {
        Ok(s) => s,
        Err(_) => {
            assert!(false, "第 2 次重算失败");
            return;
        }
    };
    assert_eq!(s2.active_quantum, 512);
    assert!(s2.quantum_changed);
    assert_eq!(s2.cooldown_remaining, 2);

    let s3 = match graph.recalculate(Some(128)) {
        Ok(s) => s,
        Err(_) => {
            assert!(false, "冷却期内重算失败");
            return;
        }
    };
    assert_eq!(s3.active_quantum, 512);
    assert!(!s3.quantum_changed);
    assert_eq!(s3.cooldown_remaining, 1);

    let s4 = match graph.recalculate(Some(128)) {
        Ok(s) => s,
        Err(_) => {
            assert!(false, "冷却期第 2 轮重算失败");
            return;
        }
    };
    assert_eq!(s4.active_quantum, 512);
    assert_eq!(s4.cooldown_remaining, 0);

    let s5 = match graph.recalculate(Some(128)) {
        Ok(s) => s,
        Err(_) => {
            assert!(false, "冷却期结束重算失败");
            return;
        }
    };
    assert_eq!(s5.active_quantum, 128);
    assert!(s5.quantum_changed);
}

#[test]
fn force_quantum_bypasses_cooldown() {
    let mut graph = match PipewireLatencyGraph::new(48_000, default_policy()) {
        Ok(g) => g,
        Err(_) => {
            assert!(false, "初始化失败");
            return;
        }
    };
    let d1 = NodeId(1);
    assert!(
        graph
            .add_node(NodeDescriptor::new(d1, NodeRole::Driver, 64, 512))
            .is_ok()
    );

    let _ = graph.recalculate(Some(512));
    assert!(graph.update_force_quantum(Some(128)).is_ok());
    let snap = match graph.recalculate(Some(512)) {
        Ok(s) => s,
        Err(_) => {
            assert!(false, "强制量子重算失败");
            return;
        }
    };
    assert_eq!(snap.active_quantum, 128);
    assert!(snap.quantum_changed);
}

#[test]
fn rejects_invalid_latency_parameters_and_sample_rate() {
    let bad = input_param(2.0, 1.0, 0, 0, 0, 0);
    assert!(matches!(
        bad.validate(),
        Err(LatencySyncError::InvalidLatencyParam(_))
    ));

    let bad_rate = PipewireLatencyGraph::new(0, default_policy());
    assert_eq!(bad_rate.err(), Some(LatencySyncError::InvalidSampleRate(0)));

    let mut graph = match PipewireLatencyGraph::new(48_000, default_policy()) {
        Ok(g) => g,
        Err(_) => {
            assert!(false, "初始化失败");
            return;
        }
    };
    assert_eq!(
        graph.set_sample_rate(0).err(),
        Some(LatencySyncError::InvalidSampleRate(0))
    );
}
