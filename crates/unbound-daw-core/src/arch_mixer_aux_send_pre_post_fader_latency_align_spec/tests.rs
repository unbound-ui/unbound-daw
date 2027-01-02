use super::*;

#[test]
fn test_tap_point_gain_conversion_pre_insert_pre_fader_post_fader() {
    let stage = ChannelGainStage {
        input_trim_db: 2.0,
        insert_chain_gain_db: 3.0,
        channel_fader_db: -6.0,
        channel_pan: -1.0,
    };

    let pre_insert = compute_effective_send_gain(
        &stage,
        &AuxSendGainConfig {
            tap_point: AuxSendTapPoint::PreInsert,
            send_level_db: -2.0,
            send_pan: 0.0,
            follow_channel_pan: true,
            polarity_inverted: false,
        },
    );
    let Ok(pre_insert) = pre_insert else {
        assert!(false, "插入前抽头增益计算应成功");
        return;
    };
    assert!((pre_insert.combined_db - 0.0).abs() < 1e-9);
    assert!((pre_insert.mono_linear - 1.0).abs() < 1e-9);
    assert!((pre_insert.applied_pan - 0.0).abs() < 1e-9);
    assert!((pre_insert.stereo.left - (0.5_f64).sqrt()).abs() < 1e-9);
    assert!((pre_insert.stereo.right - (0.5_f64).sqrt()).abs() < 1e-9);

    let pre_fader = compute_effective_send_gain(
        &stage,
        &AuxSendGainConfig {
            tap_point: AuxSendTapPoint::PreFader,
            send_level_db: -2.0,
            send_pan: 1.0,
            follow_channel_pan: true,
            polarity_inverted: true,
        },
    );
    let Ok(pre_fader) = pre_fader else {
        assert!(false, "推前抽头增益计算应成功");
        return;
    };
    assert!((pre_fader.combined_db - 3.0).abs() < 1e-9);
    assert!(pre_fader.mono_linear < 0.0);
    assert!((pre_fader.applied_pan - 1.0).abs() < 1e-9);
    assert!(pre_fader.stereo.left.abs() < 1e-9);
    assert!((pre_fader.stereo.right - pre_fader.mono_linear).abs() < 1e-9);

    let post_fader = compute_effective_send_gain(
        &stage,
        &AuxSendGainConfig {
            tap_point: AuxSendTapPoint::PostFader,
            send_level_db: -2.0,
            send_pan: 1.0,
            follow_channel_pan: true,
            polarity_inverted: false,
        },
    );
    let Ok(post_fader) = post_fader else {
        assert!(false, "推后抽头增益计算应成功");
        return;
    };
    assert!((post_fader.combined_db - (-3.0)).abs() < 1e-9);
    assert!((post_fader.applied_pan - (-1.0)).abs() < 1e-9);
    assert!((post_fader.stereo.left - post_fader.mono_linear).abs() < 1e-9);
    assert!(post_fader.stereo.right.abs() < 1e-9);
}

#[test]
fn test_gain_conversion_roundtrip_and_invalid_inputs() {
    let Ok(linear) = db_to_linear_gain(-6.020_599_913_279_624) else {
        assert!(false, "有效分贝值转换应成功");
        return;
    };
    assert!((linear - 0.5).abs() < 1e-9);

    let Ok(db) = linear_gain_to_db(0.5) else {
        assert!(false, "有效线性增益转换应成功");
        return;
    };
    assert!((db - (-6.020_599_913_279_624)).abs() < 1e-9);

    let Ok(silent_lin) = db_to_linear_gain(-120.0) else {
        assert!(false, "静音下限应归零");
        return;
    };
    assert_eq!(silent_lin, 0.0);

    let Err(err_nan) = db_to_linear_gain(f64::NAN) else {
        assert!(false, "非数值增益应报错");
        return;
    };
    assert!(err_nan.to_string().contains("增益参数"));

    let Err(err_neg) = linear_gain_to_db(-0.1) else {
        assert!(false, "负线性增益应报错");
        return;
    };
    assert!(err_neg.to_string().contains("线性增益数值无效"));

    let Err(err_pan) = constant_power_pan_gains(1.5) else {
        assert!(false, "越界声像应报错");
        return;
    };
    assert!(err_pan.to_string().contains("声像参数"));
}

#[test]
fn test_mute_follow_and_solo_safe_linkage() {
    let muted_source = ChannelControlState {
        muted: true,
        soloed: false,
        solo_safe: false,
        global_sip_active: false,
    };
    let open_return = ReturnBusControlState {
        muted: false,
        soloed: false,
        solo_safe: true,
    };

    let follow_decision = evaluate_send_gate(
        &muted_source,
        &AuxSendGateConfig {
            send_enabled: true,
            send_muted: false,
            mute_policy: AuxSendTapPoint::PostFader.default_mute_policy(),
            solo_link_policy: AuxSendSoloLinkPolicy::FollowSourceSolo,
        },
        &open_return,
    );
    assert!(!follow_decision.audible);
    assert_eq!(
        follow_decision.block_reason,
        Some(SendGateBlockReason::FollowedChannelMute)
    );

    let cue_independent = evaluate_send_gate(
        &muted_source,
        &AuxSendGateConfig {
            send_enabled: true,
            send_muted: false,
            mute_policy: AuxSendTapPoint::PreFader.default_mute_policy(),
            solo_link_policy: AuxSendSoloLinkPolicy::SoloSafePassThrough,
        },
        &open_return,
    );
    assert!(cue_independent.audible);
    assert!(!cue_independent.effective_muted);

    let sip_other_source = ChannelControlState {
        muted: false,
        soloed: false,
        solo_safe: false,
        global_sip_active: true,
    };
    let unsafe_return = ReturnBusControlState {
        muted: false,
        soloed: false,
        solo_safe: false,
    };
    let blocked_by_return = evaluate_send_gate(
        &sip_other_source,
        &AuxSendGateConfig {
            send_enabled: true,
            send_muted: false,
            mute_policy: AuxSendMutePolicy::FollowChannelMute,
            solo_link_policy: AuxSendSoloLinkPolicy::SoloSafePassThrough,
        },
        &unsafe_return,
    );
    assert!(!blocked_by_return.audible);
    assert_eq!(
        blocked_by_return.block_reason,
        Some(SendGateBlockReason::ReturnBusBlockedBySolo)
    );

    let passed_solo_safe = evaluate_send_gate(
        &sip_other_source,
        &AuxSendGateConfig {
            send_enabled: true,
            send_muted: false,
            mute_policy: AuxSendMutePolicy::FollowChannelMute,
            solo_link_policy: AuxSendSoloLinkPolicy::SoloSafePassThrough,
        },
        &open_return,
    );
    assert!(passed_solo_safe.audible);
    assert!(passed_solo_safe.solo_safe_bypassed);
}

#[test]
fn test_parallel_latency_alignment_and_comb_filter_warnings() {
    let aligned = compute_parallel_latency_alignment(&LatencyAlignmentInput {
        sample_rate_hz: 48_000,
        source_pre_insert_latency_samples: 32,
        source_insert_chain_latency_samples: 256,
        main_bus_latency_samples: 64,
        pdc_enabled: true,
        max_compensation_samples: 4_096,
        parallel_returns: vec![
            ParallelAuxReturnPath {
                bus_id: "aux-parallel-comp".to_string(),
                tap_point: AuxSendTapPoint::PreInsert,
                aux_bus_processing_latency_samples: 128,
                return_mix_gain_linear: 0.5,
                dry_correlated: true,
            },
            ParallelAuxReturnPath {
                bus_id: "aux-reverb".to_string(),
                tap_point: AuxSendTapPoint::PostFader,
                aux_bus_processing_latency_samples: 512,
                return_mix_gain_linear: 0.35,
                dry_correlated: false,
            },
        ],
    });
    let Ok(aligned) = aligned else {
        assert!(false, "延迟对齐计算应成功");
        return;
    };
    assert_eq!(aligned.target_alignment_latency_samples, 800);
    assert_eq!(aligned.main_raw_latency_samples, 352);
    assert_eq!(aligned.main_applied_compensation_samples, 448);
    assert_eq!(aligned.main_effective_latency_samples, 800);
    assert!(aligned.comb_filter_warnings.is_empty());

    let Some(comp_plan) = aligned.return_plans.get("aux-parallel-comp") else {
        assert!(false, "应存在并行压缩返回总线计划");
        return;
    };
    assert_eq!(comp_plan.raw_path_latency_samples, 160);
    assert_eq!(comp_plan.applied_compensation_samples, 640);
    assert_eq!(comp_plan.residual_offset_vs_main_samples, 0);

    let unaligned = compute_parallel_latency_alignment(&LatencyAlignmentInput {
        sample_rate_hz: 48_000,
        source_pre_insert_latency_samples: 0,
        source_insert_chain_latency_samples: 120,
        main_bus_latency_samples: 0,
        pdc_enabled: false,
        max_compensation_samples: 4_096,
        parallel_returns: vec![ParallelAuxReturnPath {
            bus_id: "aux-parallel-crush".to_string(),
            tap_point: AuxSendTapPoint::PreInsert,
            aux_bus_processing_latency_samples: 24,
            return_mix_gain_linear: 0.6,
            dry_correlated: true,
        }],
    });
    let Ok(unaligned) = unaligned else {
        assert!(false, "关闭 PDC 时应输出未对齐告警");
        return;
    };
    assert_eq!(unaligned.comb_filter_warnings.len(), 1);
    let warning = &unaligned.comb_filter_warnings[0];
    assert_eq!(warning.bus_id, "aux-parallel-crush");
    assert_eq!(warning.residual_offset_samples, 96);
    assert!((warning.residual_offset_ms - 2.0).abs() < 1e-9);
    assert!((warning.first_notch_hz - 250.0).abs() < 1e-9);
    assert!((warning.comb_spacing_hz - 500.0).abs() < 1e-9);
    assert_eq!(warning.severity, CombFilterSeverity::Severe);
    assert!(warning.message_zh.contains("严重梳状滤波告警"));
}

#[test]
fn test_click_free_tap_switch_ramp_and_crossfade_block() {
    let plan = build_tap_switch_ramp_plan(
        AuxSendTapPoint::PreInsert,
        AuxSendTapPoint::PreFader,
        32,
        288,
        48_000,
        5.0,
        CrossfadeRampCurve::EqualPower,
    );
    let Ok(plan) = plan else {
        assert!(false, "无爆音斜坡计划创建应成功");
        return;
    };
    assert_eq!(plan.ramp_samples, 240);
    assert_eq!(plan.latency_delta_samples, 256);
    assert!(plan.requires_dual_read_pointer);

    let w0 = plan.weights_at(0);
    assert_eq!(w0.old_weight, 1.0);
    assert_eq!(w0.new_weight, 0.0);

    let w_mid = plan.weights_at(120);
    let power_sum = w_mid.old_weight * w_mid.old_weight + w_mid.new_weight * w_mid.new_weight;
    assert!((power_sum - 1.0).abs() < 1e-9);

    let w_end = plan.weights_at(239);
    assert_eq!(w_end.old_weight, 0.0);
    assert_eq!(w_end.new_weight, 1.0);

    let cosine_plan = build_tap_switch_ramp_plan(
        AuxSendTapPoint::PreFader,
        AuxSendTapPoint::PostFader,
        288,
        288,
        48_000,
        1.0,
        CrossfadeRampCurve::RaisedCosine,
    );
    let Ok(cosine_plan) = cosine_plan else {
        assert!(false, "余弦斜坡计划创建应成功");
        return;
    };
    assert!(!cosine_plan.requires_dual_read_pointer);
    let old_buf = vec![1.0; cosine_plan.ramp_samples];
    let new_buf = vec![2.0; cosine_plan.ramp_samples];
    let mut out_buf = vec![0.0; cosine_plan.ramp_samples];
    let Ok(next_pos) = cosine_plan.apply_crossfade_block(0, &old_buf, &new_buf, &mut out_buf)
    else {
        assert!(false, "整块交叉淡变处理应成功");
        return;
    };
    assert_eq!(next_pos, cosine_plan.ramp_samples);
    assert!((out_buf[0] - 1.0).abs() < 1e-9);
    assert!((out_buf[cosine_plan.ramp_samples - 1] - 2.0).abs() < 1e-9);
    for pair in out_buf.windows(2) {
        assert!(pair[1] >= pair[0]);
    }
}

#[test]
fn test_static_feedback_loop_detection_and_edge_validation() {
    let Ok(track_1) = MixerNodeId::new(MixerNodeKind::AudioTrack, "vocal-1") else {
        assert!(false, "节点创建应成功");
        return;
    };
    let Ok(aux_a) = MixerNodeId::new(MixerNodeKind::AuxBus, "aux-delay") else {
        assert!(false, "节点创建应成功");
        return;
    };
    let Ok(aux_b) = MixerNodeId::new(MixerNodeKind::AuxBus, "aux-reverb") else {
        assert!(false, "节点创建应成功");
        return;
    };
    let Ok(master) = MixerNodeId::new(MixerNodeKind::MasterBus, "master") else {
        assert!(false, "节点创建应成功");
        return;
    };

    let mut graph = AuxRoutingGraph::new();
    let initial_edges = vec![
        AuxRoutingEdge {
            send_id: "s-1".to_string(),
            source: track_1.clone(),
            target: aux_a.clone(),
            tap_point: AuxSendTapPoint::PostFader,
            enabled: true,
        },
        AuxRoutingEdge {
            send_id: "s-2".to_string(),
            source: aux_a.clone(),
            target: aux_b.clone(),
            tap_point: AuxSendTapPoint::PreFader,
            enabled: true,
        },
        AuxRoutingEdge {
            send_id: "s-3".to_string(),
            source: aux_b.clone(),
            target: master.clone(),
            tap_point: AuxSendTapPoint::PostFader,
            enabled: true,
        },
    ];
    for edge in initial_edges {
        if graph.add_edge(edge).is_err() {
            assert!(false, "合法无环边添加应成功");
            return;
        }
    }
    assert!(graph.detect_feedback_loops(true).is_empty());

    let feedback_edge = AuxRoutingEdge {
        send_id: "s-loop".to_string(),
        source: aux_b.clone(),
        target: aux_a.clone(),
        tap_point: AuxSendTapPoint::PostFader,
        enabled: true,
    };
    let Err(AuxSendSpecError::FeedbackLoopDetected { cycle }) =
        graph.validate_proposed_send_edge(&feedback_edge, true)
    else {
        assert!(false, "形成反馈环路的新边必须被静态拦截");
        return;
    };
    assert_eq!(cycle.len(), 3);
    assert_eq!(cycle[0], aux_a);
    assert_eq!(cycle[1], aux_b);
    assert_eq!(cycle[2], aux_a);

    let disabled_feedback_edge = AuxRoutingEdge {
        send_id: "s-loop-disabled".to_string(),
        source: aux_b.clone(),
        target: aux_a.clone(),
        tap_point: AuxSendTapPoint::PostFader,
        enabled: false,
    };
    assert!(
        graph
            .validate_proposed_send_edge(&disabled_feedback_edge, true)
            .is_ok()
    );
    assert!(
        graph
            .validate_proposed_send_edge(&disabled_feedback_edge, false)
            .is_err()
    );

    let self_loop = AuxRoutingEdge {
        send_id: "s-self".to_string(),
        source: aux_a.clone(),
        target: aux_a.clone(),
        tap_point: AuxSendTapPoint::PreInsert,
        enabled: true,
    };
    let Err(err_self) = graph.validate_proposed_send_edge(&self_loop, true) else {
        assert!(false, "自环发送必须被静态拦截");
        return;
    };
    assert!(err_self.to_string().contains("循环反馈环路"));
}
