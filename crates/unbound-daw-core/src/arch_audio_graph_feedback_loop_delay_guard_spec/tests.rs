use super::{
    AudioGraphEdge, AudioGraphNode, DelayGuardError, EdgeId, FeedbackEdgePolicy,
    FeedbackLoopDelayGuard, GuardPolicyConfig, HowlingClampMode, NodeId, NodeKind, PortIndex,
    clamp_feedback_gain, db_to_linear, linear_to_db,
};

fn build_basic_guard(config: GuardPolicyConfig) -> Result<FeedbackLoopDelayGuard, DelayGuardError> {
    FeedbackLoopDelayGuard::new(config)
}

#[test]
fn acyclic_dag_passes_with_zero_breaks_and_deterministic_order() -> Result<(), DelayGuardError> {
    let mut guard = build_basic_guard(GuardPolicyConfig::default_studio())?;
    guard.add_node(AudioGraphNode::new(
        NodeId(1),
        "麦克风输入",
        NodeKind::InputBus,
        0,
        2,
    ))?;
    guard.add_node(AudioGraphNode::new(
        NodeId(2),
        "人声轨",
        NodeKind::TrackChannel,
        2,
        2,
    ))?;
    guard.add_node(AudioGraphNode::new(
        NodeId(3),
        "压缩器",
        NodeKind::PluginProcessor,
        2,
        2,
    ))?;
    guard.add_node(AudioGraphNode::new(
        NodeId(4),
        "主输出",
        NodeKind::MasterOutput,
        2,
        0,
    ))?;

    guard.add_edge(AudioGraphEdge::new(EdgeId(10), NodeId(1), NodeId(2), 1.0))?;
    guard.add_edge(AudioGraphEdge::new(EdgeId(11), NodeId(2), NodeId(3), 0.9))?;
    guard.add_edge(AudioGraphEdge::new(EdgeId(12), NodeId(3), NodeId(4), 0.85))?;

    let guarded = guard.build_guarded_graph()?;
    assert!(!guarded.has_zero_delay_cycle());
    assert_eq!(guarded.break_count(), 0);
    assert_eq!(guarded.clamped_count(), 0);
    assert_eq!(guarded.cycle_scc_count(), 0);
    assert_eq!(
        guarded.execution_order,
        vec![NodeId(1), NodeId(2), NodeId(3), NodeId(4)]
    );
    assert!(guarded.audit_summary_zh().contains("音频路由图守卫审计"));
    Ok(())
}

#[test]
fn tarjan_detects_simple_and_overlapping_sccs() -> Result<(), DelayGuardError> {
    let mut guard = build_basic_guard(GuardPolicyConfig::default_studio())?;
    for id in 1..=6 {
        guard.add_node(AudioGraphNode::new(
            NodeId(id),
            &format!("总线{}", id),
            NodeKind::SendReturnBus,
            2,
            2,
        ))?;
    }
    guard.add_edge(AudioGraphEdge::new(EdgeId(1), NodeId(1), NodeId(2), 0.8))?;
    guard.add_edge(AudioGraphEdge::new(EdgeId(2), NodeId(2), NodeId(3), 0.8))?;
    guard.add_edge(
        AudioGraphEdge::new(EdgeId(3), NodeId(3), NodeId(1), 0.6)
            .with_policy(FeedbackEdgePolicy::AllowWithOneBlockDelay),
    )?;
    guard.add_edge(AudioGraphEdge::new(EdgeId(4), NodeId(3), NodeId(4), 0.7))?;
    guard.add_edge(AudioGraphEdge::new(EdgeId(5), NodeId(4), NodeId(5), 0.7))?;
    guard.add_edge(
        AudioGraphEdge::new(EdgeId(6), NodeId(5), NodeId(4), 0.5)
            .with_policy(FeedbackEdgePolicy::AllowWithOneBlockDelay),
    )?;
    guard.add_edge(
        AudioGraphEdge::new(EdgeId(7), NodeId(6), NodeId(6), 0.4)
            .with_policy(FeedbackEdgePolicy::AllowWithOneBlockDelay),
    )?;

    let sccs = guard.detect_sccs();
    let cyclic: Vec<_> = sccs.iter().filter(|s| s.is_cycle).collect();
    assert_eq!(cyclic.len(), 3);
    assert_eq!(cyclic[0].nodes, vec![NodeId(1), NodeId(2), NodeId(3)]);
    assert_eq!(cyclic[1].nodes, vec![NodeId(4), NodeId(5)]);
    assert_eq!(cyclic[2].nodes, vec![NodeId(6)]);
    assert!(cyclic[2].is_self_loop);
    Ok(())
}

#[test]
fn allowed_feedback_edge_inserts_one_block_delay_break() -> Result<(), DelayGuardError> {
    let config = GuardPolicyConfig::default_studio();
    let target_block = config.block_size_samples;
    let mut guard = build_basic_guard(config)?;

    guard.add_node(AudioGraphNode::new(
        NodeId(1),
        "主轨",
        NodeKind::TrackChannel,
        2,
        2,
    ))?;
    guard.add_node(AudioGraphNode::new(
        NodeId(2),
        "混响返回",
        NodeKind::SendReturnBus,
        2,
        2,
    ))?;

    guard.add_edge(AudioGraphEdge::new(EdgeId(100), NodeId(1), NodeId(2), 0.8))?;
    guard.add_edge(
        AudioGraphEdge::new(EdgeId(101), NodeId(2), NodeId(1), 0.5)
            .with_policy(FeedbackEdgePolicy::AllowWithOneBlockDelay)
            .with_tag("混响回授"),
    )?;

    let guarded = guard.build_guarded_graph()?;
    assert!(!guarded.has_zero_delay_cycle());
    assert_eq!(guarded.break_count(), 1);
    assert_eq!(guarded.max_loop_delay_samples, target_block);

    let brk = &guarded.inserted_breaks[0];
    assert_eq!(brk.original_edge_id, EdgeId(101));
    assert_eq!(brk.inserted_delay_samples, target_block);
    assert_eq!(brk.from_node, NodeId(2));
    assert_eq!(brk.to_node, NodeId(1));
    assert!(!brk.was_clamped);
    Ok(())
}

#[test]
fn illegal_zero_delay_cycle_is_blocked_with_chinese_error() -> Result<(), DelayGuardError> {
    let mut guard = build_basic_guard(GuardPolicyConfig::default_studio())?;
    guard.add_node(AudioGraphNode::new(
        NodeId(10),
        "轨道A",
        NodeKind::TrackChannel,
        1,
        1,
    ))?;
    guard.add_node(AudioGraphNode::new(
        NodeId(20),
        "轨道B",
        NodeKind::TrackChannel,
        1,
        1,
    ))?;
    guard.add_edge(AudioGraphEdge::new(EdgeId(1), NodeId(10), NodeId(20), 0.7))?;
    guard.add_edge(AudioGraphEdge::new(EdgeId(2), NodeId(20), NodeId(10), 0.7))?;

    let err = guard.build_guarded_graph().err();
    match err {
        Some(DelayGuardError::IllegalZeroDelayCycle { violations }) => {
            assert_eq!(violations.len(), 1);
            assert_eq!(violations[0].nodes, vec![NodeId(10), NodeId(20)]);
            let msg = DelayGuardError::IllegalZeroDelayCycle { violations }.to_string();
            assert!(msg.contains("非法零延迟反馈环路"));
        }
        other => panic_free_fail(&format!("期望 IllegalZeroDelayCycle，实际为：{:?}", other)),
    }
    Ok(())
}

#[test]
fn partial_feedback_permission_still_blocks_remaining_zero_delay_loop()
-> Result<(), DelayGuardError> {
    let mut guard = build_basic_guard(GuardPolicyConfig::default_studio())?;
    for id in 1..=3 {
        guard.add_node(AudioGraphNode::new(
            NodeId(id),
            &format!("节点{}", id),
            NodeKind::SendReturnBus,
            2,
            2,
        ))?;
    }
    guard.add_edge(AudioGraphEdge::new(EdgeId(1), NodeId(1), NodeId(2), 0.5))?;
    guard.add_edge(AudioGraphEdge::new(EdgeId(2), NodeId(2), NodeId(1), 0.5))?;
    guard.add_edge(AudioGraphEdge::new(EdgeId(3), NodeId(2), NodeId(3), 0.5))?;
    guard.add_edge(
        AudioGraphEdge::new(EdgeId(4), NodeId(3), NodeId(1), 0.4)
            .with_policy(FeedbackEdgePolicy::AllowWithOneBlockDelay),
    )?;

    let err = guard.build_guarded_graph().err();
    assert!(matches!(
        err,
        Some(DelayGuardError::IllegalZeroDelayCycle { .. })
    ));
    Ok(())
}

#[test]
fn howling_clamp_edge_mode_clamps_positive_and_negative_feedback_gains()
-> Result<(), DelayGuardError> {
    let config = GuardPolicyConfig::default_studio();
    let target_limit = config
        .effective_edge_gain_ceiling()
        .min(config.effective_loop_gain_ceiling());
    let mut guard = build_basic_guard(config)?;

    guard.add_node(AudioGraphNode::new(
        NodeId(1),
        "轨道",
        NodeKind::TrackChannel,
        1,
        1,
    ))?;
    guard.add_node(AudioGraphNode::new(
        NodeId(2),
        "效果器",
        NodeKind::PluginProcessor,
        1,
        1,
    ))?;
    guard.add_edge(AudioGraphEdge::new(EdgeId(1), NodeId(1), NodeId(2), 1.0))?;
    guard.add_edge(
        AudioGraphEdge::new(EdgeId(2), NodeId(2), NodeId(1), -1.8)
            .with_policy(FeedbackEdgePolicy::AllowWithOneBlockDelay),
    )?;

    let guarded = guard.build_guarded_graph()?;
    assert_eq!(guarded.clamped_count(), 1);
    let brk = &guarded.inserted_breaks[0];
    assert!(brk.was_clamped);
    assert!(brk.clamped_gain_linear < 0.0);
    assert!((brk.clamped_gain_linear.abs() - target_limit).abs() < 1e-9);
    assert!(guarded.clamped_events[0].reason.contains("防啸叫"));
    Ok(())
}

#[test]
fn howling_clamp_loop_product_attenuates_multi_edge_loop() -> Result<(), DelayGuardError> {
    let mut config = GuardPolicyConfig::live_safe();
    config.howling_clamp_mode = HowlingClampMode::ClampLoopProduct;
    let loop_ceiling = config.effective_loop_gain_ceiling();
    let mut guard = build_basic_guard(config)?;

    guard.add_node(AudioGraphNode::new(
        NodeId(1),
        "发送1",
        NodeKind::SendReturnBus,
        1,
        1,
    ))?;
    guard.add_node(AudioGraphNode::new(
        NodeId(2),
        "发送2",
        NodeKind::SendReturnBus,
        1,
        1,
    ))?;
    guard.add_edge(AudioGraphEdge::new(EdgeId(1), NodeId(1), NodeId(2), 1.5))?;
    guard.add_edge(
        AudioGraphEdge::new(EdgeId(2), NodeId(2), NodeId(1), 0.8)
            .with_policy(FeedbackEdgePolicy::AllowWithOneBlockDelay),
    )?;

    let guarded = guard.build_guarded_graph()?;
    assert_eq!(guarded.clamped_count(), 1);
    let brk = &guarded.inserted_breaks[0];
    let effective_product = 1.5 * brk.clamped_gain_linear.abs();
    assert!(effective_product <= loop_ceiling + 1e-9);
    Ok(())
}

#[test]
fn reject_exceeding_gain_mode_blocks_unsafe_feedback() -> Result<(), DelayGuardError> {
    let mut config = GuardPolicyConfig::default_studio();
    config.howling_clamp_mode = HowlingClampMode::RejectExceedingGain;
    let mut guard = build_basic_guard(config)?;

    guard.add_node(AudioGraphNode::new(
        NodeId(1),
        "母线",
        NodeKind::MixerSummingBus,
        1,
        1,
    ))?;
    guard.add_edge(
        AudioGraphEdge::new(EdgeId(1), NodeId(1), NodeId(1), 1.2)
            .with_policy(FeedbackEdgePolicy::AllowWithOneBlockDelay),
    )?;

    let err = guard.build_guarded_graph().err();
    match err {
        Some(DelayGuardError::FeedbackGainExceedsLimit { .. }) => Ok(()),
        other => panic_free_fail(&format!(
            "期望 FeedbackGainExceedsLimit，实际为：{:?}",
            other
        )),
    }
}

#[test]
fn min_block_delay_and_strict_zero_feedback_validations() -> Result<(), DelayGuardError> {
    let mut guard = build_basic_guard(GuardPolicyConfig::default_studio())?;
    guard.add_node(AudioGraphNode::new(
        NodeId(1),
        "侧链源",
        NodeKind::SidechainTap,
        1,
        1,
    ))?;
    guard.add_edge(
        AudioGraphEdge::new(EdgeId(1), NodeId(1), NodeId(1), 0.5)
            .with_policy(FeedbackEdgePolicy::AllowWithMinBlockDelay)
            .with_declared_delay(32),
    )?;

    assert!(matches!(
        guard.build_guarded_graph().err(),
        Some(DelayGuardError::InsufficientFeedbackDelay {
            declared_delay_samples: 32,
            required_delay_samples: 128,
            ..
        })
    ));

    let mut strict_guard = build_basic_guard(GuardPolicyConfig::strict_zero_feedback())?;
    strict_guard.add_node(AudioGraphNode::new(
        NodeId(1),
        "母线",
        NodeKind::MixerSummingBus,
        1,
        1,
    ))?;
    strict_guard.add_edge(
        AudioGraphEdge::new(EdgeId(1), NodeId(1), NodeId(1), 0.5)
            .with_policy(FeedbackEdgePolicy::AllowWithOneBlockDelay),
    )?;
    assert!(matches!(
        strict_guard.build_guarded_graph().err(),
        Some(DelayGuardError::TooManyCyclicSccs { found: 1, limit: 0 })
    ));
    Ok(())
}

#[test]
fn muted_cycle_edge_does_not_trigger_violation() -> Result<(), DelayGuardError> {
    let mut guard = build_basic_guard(GuardPolicyConfig::default_studio())?;
    guard.add_node(AudioGraphNode::new(
        NodeId(1),
        "轨1",
        NodeKind::TrackChannel,
        1,
        1,
    ))?;
    guard.add_node(AudioGraphNode::new(
        NodeId(2),
        "轨2",
        NodeKind::TrackChannel,
        1,
        1,
    ))?;
    guard.add_edge(AudioGraphEdge::new(EdgeId(1), NodeId(1), NodeId(2), 0.8))?;
    guard.add_edge(AudioGraphEdge::new(EdgeId(2), NodeId(2), NodeId(1), 0.8).with_muted(true))?;

    let guarded = guard.build_guarded_graph()?;
    assert_eq!(guarded.break_count(), 0);
    assert_eq!(guarded.cycle_scc_count(), 0);
    assert_eq!(guard.evaluate_loop_gain(&[EdgeId(1), EdgeId(2)])?, 0.0);
    Ok(())
}

#[test]
fn port_and_non_finite_gain_and_db_helpers_work() -> Result<(), DelayGuardError> {
    let mut guard = build_basic_guard(GuardPolicyConfig::default_studio())?;
    guard.add_node(AudioGraphNode::new(
        NodeId(1),
        "节点1",
        NodeKind::TrackChannel,
        1,
        1,
    ))?;
    guard.add_node(AudioGraphNode::new(
        NodeId(2),
        "节点2",
        NodeKind::TrackChannel,
        1,
        1,
    ))?;

    assert!(matches!(
        guard.add_edge(
            AudioGraphEdge::new(EdgeId(1), NodeId(1), NodeId(2), 0.5)
                .with_ports(PortIndex(2), PortIndex(0))
        ),
        Err(DelayGuardError::PortOutOfRange { .. })
    ));
    assert!(matches!(
        guard.add_edge(AudioGraphEdge::new(
            EdgeId(2),
            NodeId(1),
            NodeId(2),
            f64::NAN
        )),
        Err(DelayGuardError::NonFiniteEdgeGain { .. })
    ));
    assert!(matches!(
        guard.update_edge_gain(EdgeId(999), 0.5),
        Err(DelayGuardError::EdgeNotFound { .. })
    ));

    let fp1 = guard.compute_graph_fingerprint();
    guard.add_edge(AudioGraphEdge::new(EdgeId(3), NodeId(1), NodeId(2), 0.75))?;
    let fp2 = guard.compute_graph_fingerprint();
    assert_ne!(fp1, fp2);

    assert!((db_to_linear(0.0) - 1.0).abs() < 1e-12);
    assert!((linear_to_db(1.0) - 0.0).abs() < 1e-12);
    assert_eq!(db_to_linear(f64::NEG_INFINITY), 0.0);
    assert_eq!(clamp_feedback_gain(1.5, 0.9), (0.9, true));
    assert_eq!(clamp_feedback_gain(-0.4, 0.9), (-0.4, false));
    Ok(())
}

fn panic_free_fail(msg: &str) -> ! {
    assert!(false, "{msg}");
    loop {}
}
