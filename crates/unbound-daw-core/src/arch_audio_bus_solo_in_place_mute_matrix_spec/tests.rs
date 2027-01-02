use super::{
    AudioBusSoloMuteMatrix, BusId, BusKind, BusNodeSpec, DimTriggerSource, EffectiveMuteState,
    MatrixSpecError, MonitorDimConfig, RoutingEdge, SendTapPoint, SipPenetrationRole,
    SoloListenMode, SoloMutePriority, SoloSelectionMode,
};

fn build_standard_studio_matrix() -> AudioBusSoloMuteMatrix {
    let mut matrix = AudioBusSoloMuteMatrix::new();
    assert!(
        matrix
            .add_bus(BusNodeSpec::new(BusId(1), "底鼓音轨", BusKind::AudioTrack))
            .is_ok()
    );
    assert!(
        matrix
            .add_bus(BusNodeSpec::new(BusId(2), "军鼓音轨", BusKind::AudioTrack))
            .is_ok()
    );
    assert!(
        matrix
            .add_bus(BusNodeSpec::new(BusId(3), "主唱音轨", BusKind::AudioTrack))
            .is_ok()
    );
    assert!(
        matrix
            .add_bus(BusNodeSpec::new(BusId(10), "鼓组编组", BusKind::GroupBus))
            .is_ok()
    );
    assert!(
        matrix
            .add_bus(BusNodeSpec::new(BusId(11), "人声编组", BusKind::GroupBus))
            .is_ok()
    );
    assert!(
        matrix
            .add_bus(BusNodeSpec::new(
                BusId(20),
                "大厅混响返回",
                BusKind::FxReturn
            ))
            .is_ok()
    );
    assert!(
        matrix
            .add_bus(BusNodeSpec::new(
                BusId(99),
                "主输出总线",
                BusKind::MasterBus
            ))
            .is_ok()
    );

    assert!(
        matrix
            .add_edge(RoutingEdge::main_output(BusId(1), BusId(10)))
            .is_ok()
    );
    assert!(
        matrix
            .add_edge(RoutingEdge::main_output(BusId(2), BusId(10)))
            .is_ok()
    );
    assert!(
        matrix
            .add_edge(RoutingEdge::main_output(BusId(3), BusId(11)))
            .is_ok()
    );
    assert!(
        matrix
            .add_edge(RoutingEdge::main_output(BusId(10), BusId(99)))
            .is_ok()
    );
    assert!(
        matrix
            .add_edge(RoutingEdge::main_output(BusId(11), BusId(99)))
            .is_ok()
    );
    assert!(
        matrix
            .add_edge(RoutingEdge::aux_send(
                BusId(3),
                BusId(20),
                SendTapPoint::PostFader,
                -6.0
            ))
            .is_ok()
    );
    assert!(
        matrix
            .add_edge(RoutingEdge::main_output(BusId(20), BusId(99)))
            .is_ok()
    );
    matrix
}

#[test]
fn test_sip_upstream_and_downstream_penetration() {
    let mut matrix = build_standard_studio_matrix();
    assert_eq!(matrix.master_bus_id(), Some(BusId(99)));
    assert_eq!(matrix.bus_count(), 7);

    let outcome = matrix.toggle_solo(BusId(3), true);
    assert!(outcome.is_ok());

    let eval = match matrix.evaluate() {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "求值失败: {}", err);
            return;
        }
    };

    assert_eq!(
        eval.bus_states[&BusId(3)].penetration_role,
        SipPenetrationRole::DirectSolo
    );
    assert!(!eval.bus_states[&BusId(3)].effective_muted);
    assert_eq!(
        eval.bus_states[&BusId(11)].penetration_role,
        SipPenetrationRole::DownstreamReceiver
    );
    assert!(!eval.bus_states[&BusId(11)].effective_muted);
    assert_eq!(
        eval.bus_states[&BusId(20)].penetration_role,
        SipPenetrationRole::DownstreamReceiver
    );
    assert!(!eval.bus_states[&BusId(20)].effective_muted);
    assert_eq!(
        eval.bus_states[&BusId(99)].penetration_role,
        SipPenetrationRole::DownstreamReceiver
    );
    assert!(!eval.bus_states[&BusId(99)].effective_muted);

    assert!(eval.bus_states[&BusId(1)].implicit_mute);
    assert!(eval.bus_states[&BusId(2)].implicit_mute);
    assert!(eval.bus_states[&BusId(10)].implicit_mute);
    assert_eq!(
        eval.bus_states[&BusId(1)].mute_state,
        EffectiveMuteState::ImplicitlyMutedBySolo
    );

    assert!(matrix.solo_defeat_all().contains(&BusId(3)));
    assert!(matrix.toggle_solo(BusId(10), true).is_ok());
    let group_eval = match matrix.evaluate() {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "编组独奏求值失败: {}", err);
            return;
        }
    };

    assert_eq!(
        group_eval.bus_states[&BusId(10)].penetration_role,
        SipPenetrationRole::DirectSolo
    );
    assert_eq!(
        group_eval.bus_states[&BusId(1)].penetration_role,
        SipPenetrationRole::UpstreamFeeder
    );
    assert_eq!(
        group_eval.bus_states[&BusId(2)].penetration_role,
        SipPenetrationRole::UpstreamFeeder
    );
    assert_eq!(
        group_eval.bus_states[&BusId(99)].penetration_role,
        SipPenetrationRole::DownstreamReceiver
    );
    assert!(!group_eval.bus_states[&BusId(1)].effective_muted);
    assert!(!group_eval.bus_states[&BusId(2)].effective_muted);
    assert!(group_eval.bus_states[&BusId(3)].implicit_mute);
    assert!(group_eval.bus_states[&BusId(11)].implicit_mute);
    assert!(group_eval.bus_states[&BusId(20)].implicit_mute);
}

#[test]
fn test_solo_safe_exemption_and_downstream_master() {
    let mut matrix = build_standard_studio_matrix();
    assert!(matrix.set_solo_safe(BusId(20), true).is_ok());
    assert!(matrix.toggle_solo(BusId(1), true).is_ok());

    let eval = match matrix.evaluate() {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "独奏安全求值失败: {}", err);
            return;
        }
    };

    assert!(eval.solo_safe_buses.contains(&BusId(20)));
    assert_eq!(
        eval.bus_states[&BusId(20)].penetration_role,
        SipPenetrationRole::SoloSafeExempt
    );
    assert!(!eval.bus_states[&BusId(20)].implicit_mute);
    assert!(!eval.bus_states[&BusId(20)].effective_muted);
    assert!(!eval.bus_states[&BusId(99)].effective_muted);
    assert!(eval.bus_states[&BusId(3)].implicit_mute);
    assert!(eval.bus_states[&BusId(11)].implicit_mute);
}

#[test]
fn test_exclusive_and_latch_solo_modes() {
    let mut matrix = build_standard_studio_matrix();
    assert_eq!(matrix.solo_selection_mode(), SoloSelectionMode::Latch);
    assert_eq!(matrix.solo_selection_mode().label_zh(), "多选叠加独奏");

    assert!(matrix.toggle_solo(BusId(1), true).is_ok());
    let second = match matrix.toggle_solo(BusId(3), true) {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "叠加独奏切换失败: {}", err);
            return;
        }
    };
    assert!(second.cleared_buses.is_empty());
    assert_eq!(second.active_solo_count, 2);

    let cleared_on_switch =
        match matrix.set_solo_selection_mode(SoloSelectionMode::Exclusive, Some(BusId(3))) {
            Ok(res) => res,
            Err(err) => {
                assert!(false, "切换单选模式失败: {}", err);
                return;
            }
        };
    assert_eq!(cleared_on_switch.len(), 1);
    assert!(cleared_on_switch.contains(&BusId(1)));
    assert_eq!(matrix.solo_selection_mode().label_zh(), "单选互斥独奏");

    let exclusive_switch = match matrix.toggle_solo(BusId(2), true) {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "单选互斥切换失败: {}", err);
            return;
        }
    };
    assert!(exclusive_switch.solo_active);
    assert_eq!(exclusive_switch.target, BusId(2));
    assert_eq!(exclusive_switch.active_solo_count, 1);
    assert!(exclusive_switch.cleared_buses.contains(&BusId(3)));
}

#[test]
fn test_pfl_afl_monitor_routing_and_main_dim() {
    let mut matrix = build_standard_studio_matrix();
    assert!(matrix.set_fader_gain_db(BusId(3), -9.5).is_ok());
    assert!(matrix.set_explicit_mute(BusId(3), true).is_ok());
    assert!(matrix.toggle_solo(BusId(3), true).is_ok());

    matrix.set_global_listen_mode(SoloListenMode::PreFaderListen);
    assert_eq!(matrix.global_listen_mode().label_zh(), "推子前监听");
    let pfl_eval = match matrix.evaluate() {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "推子前监听求值失败: {}", err);
            return;
        }
    };

    assert!(pfl_eval.implicit_muted_buses.is_empty());
    assert!(pfl_eval.monitor_routing.listen_bus_active);
    let pfl_tap = &pfl_eval.monitor_routing.tapped_buses[&BusId(3)];
    assert_eq!(pfl_tap.tap_point, SendTapPoint::PreFader);
    assert_eq!(pfl_tap.tap_gain_db, 0.0);
    assert!(pfl_tap.bypasses_explicit_mute);
    assert!(pfl_tap.audible_in_monitor);
    assert!(pfl_eval.main_dim_state.dim_active);
    assert_eq!(
        pfl_eval.main_dim_state.dim_source,
        DimTriggerSource::AutoPflAflListen
    );
    assert_eq!(pfl_eval.main_dim_state.attenuation_db, -20.0);
    assert!((pfl_eval.main_dim_state.linear_gain_factor - 0.1).abs() < 1e-6);

    matrix.set_global_listen_mode(SoloListenMode::AfterFaderListen);
    matrix.set_solo_mute_priority(SoloMutePriority::ExplicitMuteOverridesSolo);
    assert!(
        matrix
            .set_monitor_dim_config(MonitorDimConfig {
                enabled: true,
                dim_attenuation_db: -12.0,
                auto_dim_on_pfl_afl: true,
                manual_dim_active: true,
                exclusive_monitor_cue: true,
            })
            .is_ok()
    );
    let afl_eval = match matrix.evaluate() {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "推子后监听求值失败: {}", err);
            return;
        }
    };

    let afl_tap = &afl_eval.monitor_routing.tapped_buses[&BusId(3)];
    assert_eq!(afl_tap.tap_point, SendTapPoint::PostFader);
    assert_eq!(afl_tap.tap_gain_db, -9.5);
    assert!(!afl_tap.bypasses_explicit_mute);
    assert!(!afl_tap.audible_in_monitor);
    assert_eq!(
        afl_eval.main_dim_state.dim_source,
        DimTriggerSource::ManualAndAutoListen
    );
    assert_eq!(afl_eval.main_dim_state.attenuation_db, -12.0);
    assert!(afl_eval.main_dim_state.main_output_replaced_by_cue);
}

#[test]
fn test_explicit_and_implicit_mute_separation() {
    let mut matrix = build_standard_studio_matrix();
    assert!(matrix.set_explicit_mute(BusId(1), true).is_ok());
    assert!(matrix.set_explicit_mute(BusId(2), true).is_ok());
    assert!(matrix.toggle_solo(BusId(3), true).is_ok());

    let eval_with_solo = match matrix.evaluate() {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "静音分离求值失败: {}", err);
            return;
        }
    };
    assert!(eval_with_solo.bus_states[&BusId(1)].explicit_mute);
    assert!(eval_with_solo.bus_states[&BusId(1)].implicit_mute);
    assert_eq!(
        eval_with_solo.bus_states[&BusId(1)].mute_state,
        EffectiveMuteState::ExplicitAndImplicitMuted
    );
    assert_eq!(
        eval_with_solo.bus_states[&BusId(1)].mute_state.label_zh(),
        "显式与隐式双重静音"
    );

    matrix.solo_defeat_all();
    let eval_after_unsolo = match matrix.evaluate() {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "取消独奏后求值失败: {}", err);
            return;
        }
    };
    assert!(eval_after_unsolo.bus_states[&BusId(1)].explicit_mute);
    assert!(!eval_after_unsolo.bus_states[&BusId(1)].implicit_mute);
    assert_eq!(
        eval_after_unsolo.bus_states[&BusId(1)].mute_state,
        EffectiveMuteState::ExplicitlyMuted
    );
    assert_eq!(
        eval_after_unsolo.bus_states[&BusId(3)].mute_state,
        EffectiveMuteState::Audible
    );
}

#[test]
fn test_routing_cycle_detection_and_chinese_errors() {
    let mut matrix = AudioBusSoloMuteMatrix::new();
    assert!(
        matrix
            .add_bus(BusNodeSpec::new(BusId(1), "编组甲", BusKind::GroupBus))
            .is_ok()
    );
    assert!(
        matrix
            .add_bus(BusNodeSpec::new(BusId(2), "编组乙", BusKind::GroupBus))
            .is_ok()
    );
    assert!(
        matrix
            .add_bus(BusNodeSpec::new(BusId(3), "编组丙", BusKind::GroupBus))
            .is_ok()
    );

    let self_loop = matrix.add_edge(RoutingEdge::main_output(BusId(1), BusId(1)));
    match self_loop {
        Err(MatrixSpecError::RoutingCycleDetected { cycle_path }) => {
            assert_eq!(cycle_path, vec![BusId(1), BusId(1)]);
        }
        other => assert!(false, "预期自环报错，实际得到: {:?}", other),
    }

    assert!(
        matrix
            .add_edge(RoutingEdge::main_output(BusId(1), BusId(2)))
            .is_ok()
    );
    assert!(
        matrix
            .add_edge(RoutingEdge::main_output(BusId(2), BusId(3)))
            .is_ok()
    );
    let multi_hop_cycle = matrix.add_edge(RoutingEdge::main_output(BusId(3), BusId(1)));
    match multi_hop_cycle {
        Err(err @ MatrixSpecError::RoutingCycleDetected { .. }) => {
            let msg = err.to_string();
            assert!(msg.contains("检测到音频总线路由环路"));
            assert!(msg.contains("总线#1"));
            assert!(msg.contains("总线#2"));
            assert!(msg.contains("总线#3"));
        }
        other => assert!(false, "预期多跳环路报错，实际得到: {:?}", other),
    }

    let invalid_dim = matrix.set_monitor_dim_config(MonitorDimConfig {
        dim_attenuation_db: 6.0,
        ..MonitorDimConfig::default()
    });
    match invalid_dim {
        Err(err @ MatrixSpecError::InvalidDimAttenuation { .. }) => {
            assert!(err.to_string().contains("主输出衰减分贝值无效"));
        }
        other => assert!(false, "预期衰减分贝报错，实际得到: {:?}", other),
    }

    let duplicate_bus = matrix.add_bus(BusNodeSpec::new(BusId(1), "重复编组", BusKind::GroupBus));
    match duplicate_bus {
        Err(err @ MatrixSpecError::DuplicateBusId { .. }) => {
            assert!(err.to_string().contains("总线标识重复"));
        }
        other => assert!(false, "预期重复总线报错，实际得到: {:?}", other),
    }
}

#[test]
fn test_pre_fader_vs_post_fader_send_flow_under_mute() {
    let mut matrix = AudioBusSoloMuteMatrix::new();
    assert!(
        matrix
            .add_bus(BusNodeSpec::new(BusId(1), "吉他音轨", BusKind::AudioTrack))
            .is_ok()
    );
    assert!(
        matrix
            .add_bus(BusNodeSpec::new(
                BusId(2),
                "耳机返听辅助",
                BusKind::FxReturn
            ))
            .is_ok()
    );
    assert!(
        matrix
            .add_bus(BusNodeSpec::new(
                BusId(3),
                "延迟效果返回",
                BusKind::FxReturn
            ))
            .is_ok()
    );
    assert!(
        matrix
            .add_edge(RoutingEdge::aux_send(
                BusId(1),
                BusId(2),
                SendTapPoint::PreFader,
                0.0
            ))
            .is_ok()
    );
    assert!(
        matrix
            .add_edge(RoutingEdge::aux_send(
                BusId(1),
                BusId(3),
                SendTapPoint::PostFader,
                -3.0
            ))
            .is_ok()
    );
    assert!(matrix.set_explicit_mute(BusId(1), true).is_ok());

    let eval_default = match matrix.evaluate() {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "推子前发送求值失败: {}", err);
            return;
        }
    };
    let pre_edge = eval_default
        .edge_states
        .iter()
        .find(|edge| edge.target == BusId(2));
    let post_edge = eval_default
        .edge_states
        .iter()
        .find(|edge| edge.target == BusId(3));
    assert!(matches!(pre_edge, Some(edge) if edge.signal_passing));
    assert!(matches!(
        post_edge,
        Some(edge) if !edge.signal_passing && edge.blocked_by_explicit_mute
    ));

    matrix.set_pre_fader_muted_by_explicit_mute(true);
    let eval_strict = match matrix.evaluate() {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "严格推子前静音求值失败: {}", err);
            return;
        }
    };
    let pre_edge_strict = eval_strict
        .edge_states
        .iter()
        .find(|edge| edge.target == BusId(2));
    assert!(matches!(
        pre_edge_strict,
        Some(edge) if !edge.signal_passing && edge.blocked_by_explicit_mute
    ));
}

#[test]
fn test_deterministic_topological_order_and_digest() {
    let mut matrix_a = AudioBusSoloMuteMatrix::new();
    assert!(
        matrix_a
            .add_bus(BusNodeSpec::new(BusId(1), "轨道一", BusKind::AudioTrack))
            .is_ok()
    );
    assert!(
        matrix_a
            .add_bus(BusNodeSpec::new(BusId(2), "编组一", BusKind::GroupBus))
            .is_ok()
    );
    assert!(
        matrix_a
            .add_bus(BusNodeSpec::new(BusId(3), "主总线", BusKind::MasterBus))
            .is_ok()
    );
    assert!(
        matrix_a
            .add_edge(RoutingEdge::main_output(BusId(1), BusId(2)))
            .is_ok()
    );
    assert!(
        matrix_a
            .add_edge(RoutingEdge::main_output(BusId(2), BusId(3)))
            .is_ok()
    );

    let mut matrix_b = AudioBusSoloMuteMatrix::new();
    assert!(
        matrix_b
            .add_bus(BusNodeSpec::new(BusId(3), "主总线", BusKind::MasterBus))
            .is_ok()
    );
    assert!(
        matrix_b
            .add_bus(BusNodeSpec::new(BusId(2), "编组一", BusKind::GroupBus))
            .is_ok()
    );
    assert!(
        matrix_b
            .add_bus(BusNodeSpec::new(BusId(1), "轨道一", BusKind::AudioTrack))
            .is_ok()
    );
    assert!(
        matrix_b
            .add_edge(RoutingEdge::main_output(BusId(2), BusId(3)))
            .is_ok()
    );
    assert!(
        matrix_b
            .add_edge(RoutingEdge::main_output(BusId(1), BusId(2)))
            .is_ok()
    );

    let eval_a = match matrix_a.evaluate() {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "矩阵甲求值失败: {}", err);
            return;
        }
    };
    let eval_b = match matrix_b.evaluate() {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "矩阵乙求值失败: {}", err);
            return;
        }
    };

    assert_eq!(eval_a.topological_order, vec![BusId(1), BusId(2), BusId(3)]);
    assert_eq!(eval_a.topological_order, eval_b.topological_order);
    assert_eq!(eval_a.state_digest, eval_b.state_digest);

    assert_eq!(BusKind::AudioTrack.label_zh(), "音轨");
    assert_eq!(BusKind::GroupBus.label_zh(), "编组总线");
    assert_eq!(BusKind::FxReturn.label_zh(), "效果返回总线");
    assert_eq!(BusKind::MasterBus.label_zh(), "主总线");
    assert_eq!(SendTapPoint::PreFader.label_zh(), "推子前");
    assert_eq!(SendTapPoint::PostFader.label_zh(), "推子后");
    assert_eq!(SipPenetrationRole::DirectSolo.label_zh(), "直接独奏源");
    assert_eq!(DimTriggerSource::ManualDim.label_zh(), "手动衰减");
}
