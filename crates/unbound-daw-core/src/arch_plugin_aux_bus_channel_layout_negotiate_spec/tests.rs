use super::*;

fn sample_spec() -> PluginAuxLayoutSpec {
    PluginAuxLayoutSpec {
        plugin_id: "org.unbound.compressor".to_string(),
        format: PluginFormat::Vst3,
        main_input: Some(ChannelLayout::stereo()),
        main_output: Some(ChannelLayout::stereo()),
        aux_buses: vec![
            AuxBusDescriptor {
                bus_id: "sidechain".to_string(),
                name: "外部侧链".to_string(),
                direction: BusDirection::Input,
                role: AuxBusRole::Sidechain,
                requirement: BusRequirement::Required,
                supported_layouts: vec![ChannelLayout::mono(), ChannelLayout::stereo()],
                default_layout: ChannelLayout::stereo(),
                supports_dynamic_activation: true,
                requires_main_layout_match: false,
                min_channels: 1,
                max_channels: 2,
            },
            AuxBusDescriptor {
                bus_id: "stem_a".to_string(),
                name: "分轨输出 A".to_string(),
                direction: BusDirection::Output,
                role: AuxBusRole::StemOutput,
                requirement: BusRequirement::Optional,
                supported_layouts: vec![ChannelLayout::stereo(), ChannelLayout::quad()],
                default_layout: ChannelLayout::stereo(),
                supports_dynamic_activation: true,
                requires_main_layout_match: false,
                min_channels: 2,
                max_channels: 4,
            },
            AuxBusDescriptor {
                bus_id: "cue_out".to_string(),
                name: "返听输出".to_string(),
                direction: BusDirection::Output,
                role: AuxBusRole::CueMix,
                requirement: BusRequirement::Optional,
                supported_layouts: vec![ChannelLayout::stereo()],
                default_layout: ChannelLayout::stereo(),
                supports_dynamic_activation: true,
                requires_main_layout_match: true,
                min_channels: 2,
                max_channels: 2,
            },
        ],
        max_active_aux_inputs: 1,
        max_active_aux_outputs: 1,
        allow_channel_folding: true,
    }
}

#[test]
fn test_exact_match_and_fingerprint_verification() {
    let spec = sample_spec();
    let policy = NegotiationPolicy::balanced_policy();
    let requests = vec![
        AuxBusRequest {
            bus_id: "sidechain".to_string(),
            desired_layout: ChannelLayout::stereo(),
            activate: true,
            priority: 10,
            preferred_fallback: None,
        },
        AuxBusRequest {
            bus_id: "stem_a".to_string(),
            desired_layout: ChannelLayout::stereo(),
            activate: true,
            priority: 8,
            preferred_fallback: None,
        },
    ];

    let plan = match negotiate_aux_bus_layouts(&spec, &requests, &policy) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外失败：{err}");
            return;
        }
    };
    assert_eq!(plan.active_aux_inputs, 1);
    assert_eq!(plan.active_aux_outputs, 1);
    assert_eq!(plan.total_input_channels, 4);
    assert_eq!(plan.total_output_channels, 4);
    assert!(verify_plan_fingerprint(&plan));
    assert!(plan.summary_zh.contains("协商完成"));

    let issues = audit_negotiation_plan(&spec, &plan, &policy);
    assert!(issues.is_empty());

    let mut tampered = plan.clone();
    tampered.total_output_channels = 99;
    assert!(!verify_plan_fingerprint(&tampered));
    let tampered_issues = audit_negotiation_plan(&spec, &tampered, &policy);
    assert!(
        tampered_issues
            .iter()
            .any(|item| item.code == "FINGERPRINT_MISMATCH")
    );
}

#[test]
fn test_channel_reorder_and_mono_to_stereo_mirror() {
    let reordered_src = ChannelLayout::Named {
        name: "3.0 中左右".to_string(),
        positions: vec![
            ChannelPosition::Center,
            ChannelPosition::Left,
            ChannelPosition::Right,
        ],
    };
    let lcr = ChannelLayout::lcr();
    let policy = NegotiationPolicy::balanced_policy();
    let result = build_channel_matrix(&reordered_src, &lcr, &policy);
    let Some((kind, routes)) = result else {
        assert!(false, "应命中声道重排");
        return;
    };
    assert_eq!(kind, AdaptationKind::LayoutReordered);
    assert_eq!(routes.len(), 3);
    assert_eq!(routes[0].src_index, 1);
    assert_eq!(routes[0].dst_index, 0);
    assert_eq!(routes[2].src_index, 0);
    assert_eq!(routes[2].dst_index, 2);

    let mirror = build_channel_matrix(&ChannelLayout::mono(), &ChannelLayout::stereo(), &policy);
    let Some((mirror_kind, mirror_routes)) = mirror else {
        assert!(false, "应命中单声道镜像");
        return;
    };
    assert_eq!(mirror_kind, AdaptationKind::MonoToStereoMirror);
    assert_eq!(mirror_routes.len(), 2);
    assert_eq!(mirror_routes[0].gain_db_milli, -3010);
}

#[test]
fn test_surround_downmix_fold_and_lfe_audit() {
    let policy = NegotiationPolicy::balanced_policy();
    let mut spec = sample_spec();
    spec.aux_buses[0].supported_layouts = vec![ChannelLayout::stereo()];
    let requests = vec![AuxBusRequest {
        bus_id: "sidechain".to_string(),
        desired_layout: ChannelLayout::surround_5_1(),
        activate: true,
        priority: 10,
        preferred_fallback: None,
    }];

    let plan = match negotiate_aux_bus_layouts(&spec, &requests, &policy) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "下混协商应成功：{err}");
            return;
        }
    };
    let sc = match plan.buses.get("sidechain") {
        Some(value) => value,
        None => {
            assert!(false, "缺少侧链总线记录");
            return;
        }
    };
    assert_eq!(sc.adaptation, AdaptationKind::DownmixFold);
    assert!(!sc.routes.is_empty());

    let issues = audit_negotiation_plan(&spec, &plan, &policy);
    assert!(issues.iter().any(|item| item.code == "DOWNMIX_FOLD_ACTIVE"));
    assert!(issues.iter().any(|item| item.code == "LFE_CHANNEL_FOLDED"));
}

#[test]
fn test_quota_priority_deactivates_lower_priority_optional_bus() {
    let spec = sample_spec();
    let policy = NegotiationPolicy::flexible_live_policy();
    let requests = vec![
        AuxBusRequest {
            bus_id: "stem_a".to_string(),
            desired_layout: ChannelLayout::stereo(),
            activate: true,
            priority: 20,
            preferred_fallback: None,
        },
        AuxBusRequest {
            bus_id: "cue_out".to_string(),
            desired_layout: ChannelLayout::stereo(),
            activate: true,
            priority: 5,
            preferred_fallback: None,
        },
    ];
    let plan = match negotiate_aux_bus_layouts(&spec, &requests, &policy) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "灵活策略下应成功降级：{err}");
            return;
        }
    };
    assert_eq!(plan.buses.get("stem_a").map(|bus| bus.active), Some(true));
    assert_eq!(plan.buses.get("cue_out").map(|bus| bus.active), Some(false));
    assert_eq!(plan.active_aux_outputs, 1);
}

#[test]
fn test_strict_policy_rejects_main_layout_mismatch() {
    let spec = sample_spec();
    let policy = NegotiationPolicy::strict_policy();
    let requests = vec![AuxBusRequest {
        bus_id: "sidechain".to_string(),
        desired_layout: ChannelLayout::mono(),
        activate: true,
        priority: 10,
        preferred_fallback: None,
    }];
    let err = match negotiate_aux_bus_layouts(&spec, &requests, &policy) {
        Ok(_) => {
            assert!(false, "严格策略下应拒绝主总线不匹配");
            return;
        }
        Err(value) => value,
    };
    assert!(matches!(err, NegotiateError::MainLayoutMismatch { .. }));
    assert!(err.message_zh().contains("主总线布局不匹配"));
}

#[test]
fn test_ambisonics_discrete_and_validation_errors() {
    let ambi = match ChannelLayout::ambisonics_order(2) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "二阶 Ambisonics 应合法：{err}");
            return;
        }
    };
    assert_eq!(ambi.channel_count(), 9);
    assert!(ambi.is_ambisonic());

    assert!(ChannelLayout::ambisonics_order(8).is_err());
    assert!(ChannelLayout::discrete(0).is_err());
    assert!(ChannelLayout::discrete(65).is_err());

    let discrete_4 = match ChannelLayout::discrete(4) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "四声道离散应合法：{err}");
            return;
        }
    };
    let policy = NegotiationPolicy::balanced_policy();
    let bridge = build_channel_matrix(&discrete_4, &ChannelLayout::stereo(), &policy);
    assert_eq!(
        bridge.map(|(kind, routes)| (kind, routes.len())),
        Some((AdaptationKind::DiscreteBridge, 2))
    );

    let dup_layout = ChannelLayout::Named {
        name: "重复布局".to_string(),
        positions: vec![ChannelPosition::Left, ChannelPosition::Left],
    };
    assert!(dup_layout.validate().is_err());
}

#[test]
fn test_plan_diff_detects_routing_break() {
    let spec = sample_spec();
    let policy = NegotiationPolicy::balanced_policy();
    let first = match negotiate_aux_bus_layouts(
        &spec,
        &[AuxBusRequest {
            bus_id: "stem_a".to_string(),
            desired_layout: ChannelLayout::stereo(),
            activate: true,
            priority: 10,
            preferred_fallback: None,
        }],
        &policy,
    ) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "首次协商失败：{err}");
            return;
        }
    };
    let second = match negotiate_aux_bus_layouts(
        &spec,
        &[AuxBusRequest {
            bus_id: "stem_a".to_string(),
            desired_layout: ChannelLayout::quad(),
            activate: true,
            priority: 10,
            preferred_fallback: None,
        }],
        &policy,
    ) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "二次协商失败：{err}");
            return;
        }
    };
    let diff = diff_negotiation_plans(&first, &second);
    assert_eq!(diff.changed_layout_buses, vec!["stem_a".to_string()]);
    assert_eq!(diff.output_channel_delta, 2);
    assert!(diff.breaks_existing_routing);
}

#[test]
fn test_error_messages_for_duplicate_and_unknown_bus() {
    let spec = sample_spec();
    let policy = NegotiationPolicy::balanced_policy();

    let unknown = negotiate_aux_bus_layouts(
        &spec,
        &[AuxBusRequest {
            bus_id: "missing_bus".to_string(),
            desired_layout: ChannelLayout::stereo(),
            activate: true,
            priority: 1,
            preferred_fallback: None,
        }],
        &policy,
    );
    assert!(matches!(unknown, Err(NegotiateError::UnknownBusId { .. })));

    let duplicate = negotiate_aux_bus_layouts(
        &spec,
        &[
            AuxBusRequest {
                bus_id: "sidechain".to_string(),
                desired_layout: ChannelLayout::stereo(),
                activate: true,
                priority: 1,
                preferred_fallback: None,
            },
            AuxBusRequest {
                bus_id: "sidechain".to_string(),
                desired_layout: ChannelLayout::mono(),
                activate: true,
                priority: 2,
                preferred_fallback: None,
            },
        ],
        &policy,
    );
    assert!(matches!(
        duplicate,
        Err(NegotiateError::DuplicateRequest { .. })
    ));

    let req_inactive = negotiate_aux_bus_layouts(
        &spec,
        &[AuxBusRequest {
            bus_id: "sidechain".to_string(),
            desired_layout: ChannelLayout::stereo(),
            activate: false,
            priority: 1,
            preferred_fallback: None,
        }],
        &policy,
    );
    assert!(matches!(
        req_inactive,
        Err(NegotiateError::RequiredBusInactive { .. })
    ));
}
