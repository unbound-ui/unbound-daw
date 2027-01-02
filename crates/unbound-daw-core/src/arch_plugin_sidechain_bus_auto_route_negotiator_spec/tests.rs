use super::{
    BusCapability, BusDirection, BusPurpose, ChannelMatrixKind, FallbackPolicy,
    NegotiationOutcomeKind, NegotiatorError, PluginBusManifest, PluginFormat,
    SidechainNegotiatorRegistry, SidechainRouteRequest, SidechainSourceKind, SpeakerLayout,
    apply_channel_conversion_frame, build_channel_conversion_plan, negotiate_sidechain_route,
    preset_mono_key_gate_lv2, preset_no_sidechain_eq_au, preset_stereo_compressor_vst3,
    preset_surround_limiter_clap,
};

fn make_request(
    route_id: &str,
    source_node_id: &str,
    target_plugin_id: &str,
    source_layout: SpeakerLayout,
    policy: FallbackPolicy,
) -> SidechainRouteRequest {
    SidechainRouteRequest {
        route_id: route_id.to_string(),
        source_node_id: source_node_id.to_string(),
        target_plugin_id: target_plugin_id.to_string(),
        target_bus_id: None,
        source_kind: SidechainSourceKind::TrackPostFader,
        source_layout,
        preferred_bus_layout: None,
        send_gain_db: 0.0,
        enabled: true,
        sample_rate_hz: 48_000,
        max_block_size: 512,
        policy,
        max_latency_budget_samples: 512,
        allow_auto_activate_bus: true,
    }
}

#[test]
fn exact_match_and_alternate_layout_negotiation() {
    let manifest = preset_stereo_compressor_vst3("comp_1", "总线压缩器");
    let req_exact = make_request(
        "r_exact",
        "kick_track",
        "comp_1",
        SpeakerLayout::Stereo,
        FallbackPolicy::StrictReject,
    );
    let res_exact = negotiate_sidechain_route(&manifest, &req_exact);
    assert!(res_exact.is_ok());
    if let Ok(route) = res_exact {
        assert_eq!(route.outcome, NegotiationOutcomeKind::ExactMatch);
        assert_eq!(route.negotiated_layout, SpeakerLayout::Stereo);
        assert_eq!(route.compatibility_score_bps, 10_000);
        assert!(!route.silent_buffer_active);
        assert!(route.conversion.is_lossless());
        assert!(route.bus_activated);
        assert!(route.render_summary_zh().contains("精确匹配"));
    }

    let req_alt = make_request(
        "r_alt",
        "vox_mono",
        "comp_1",
        SpeakerLayout::Mono,
        FallbackPolicy::StrictReject,
    );
    let res_alt = negotiate_sidechain_route(&manifest, &req_alt);
    assert!(res_alt.is_ok());
    if let Ok(route) = res_alt {
        assert_eq!(
            route.outcome,
            NegotiationOutcomeKind::MatchedAlternateLayout
        );
        assert_eq!(route.negotiated_layout, SpeakerLayout::Mono);
        assert!(!route.silent_buffer_active);
    }
}

#[test]
fn surround_to_stereo_and_mono_key_conversion_frames() {
    let plan_51_to_20 = build_channel_conversion_plan(
        &SpeakerLayout::Surround51,
        &SpeakerLayout::Stereo,
        FallbackPolicy::AllowChannelConversion,
    );
    assert!(plan_51_to_20.is_ok());
    if let Ok(plan) = plan_51_to_20 {
        assert_eq!(plan.kind, ChannelMatrixKind::DownMixItu775);
        assert!(plan.drops_lfe);
        let input = [1.0, 0.5, 0.2, 0.9, 0.1, 0.1];
        let mut output = [0.0, 0.0];
        let applied = apply_channel_conversion_frame(&plan, &input, &mut output, 1.0);
        assert!(applied.is_ok());
        assert!(output[0] > output[1]);
        assert!(output[0].is_finite() && output[1].is_finite());
    }

    let plan_20_to_10 = build_channel_conversion_plan(
        &SpeakerLayout::Stereo,
        &SpeakerLayout::Mono,
        FallbackPolicy::PreferMonoKey,
    );
    assert!(plan_20_to_10.is_ok());
    if let Ok(plan) = plan_20_to_10 {
        let input = [f64::NAN, 1.0];
        let mut output = [0.0];
        let applied = apply_channel_conversion_frame(&plan, &input, &mut output, 1.0);
        assert!(applied.is_ok());
        assert!(output[0].is_finite());
        assert!(output[0] > 0.7 && output[0] < 0.72);
    }
}

#[test]
fn mono_key_gate_forces_mono_fallback_from_stereo_source() {
    let gate = preset_mono_key_gate_lv2("gate_1", "键控门限器");
    let req = make_request(
        "r_gate",
        "snare_bus",
        "gate_1",
        SpeakerLayout::Stereo,
        FallbackPolicy::AutoBestFit,
    );
    let res = negotiate_sidechain_route(&gate, &req);
    assert!(res.is_ok());
    if let Ok(route) = res {
        assert_eq!(route.outcome, NegotiationOutcomeKind::FallbackMonoKey);
        assert_eq!(route.negotiated_layout, SpeakerLayout::Mono);
        assert!(!route.silent_buffer_active);
        assert!(!route.diagnostics.is_empty());
    }
}

#[test]
fn missing_sidechain_bus_silent_fallback_vs_strict_reject() {
    let eq = preset_no_sidechain_eq_au("eq_1", "无侧链均衡器");

    let req_silent = make_request(
        "r_silent",
        "bass_track",
        "eq_1",
        SpeakerLayout::Stereo,
        FallbackPolicy::AllowSilentBypass,
    );
    let ok_res = negotiate_sidechain_route(&eq, &req_silent);
    assert!(ok_res.is_ok());
    if let Ok(route) = ok_res {
        assert_eq!(
            route.outcome,
            NegotiationOutcomeKind::FallbackSilentDetached
        );
        assert!(route.silent_buffer_active);
        assert_eq!(route.negotiated_layout, SpeakerLayout::Disabled);
        assert_eq!(route.applied_gain_linear, 0.0);
    }

    let req_strict = make_request(
        "r_strict",
        "bass_track",
        "eq_1",
        SpeakerLayout::Stereo,
        FallbackPolicy::StrictReject,
    );
    let err_res = negotiate_sidechain_route(&eq, &req_strict);
    assert!(matches!(
        err_res,
        Err(NegotiatorError::UnsupportedSidechainLayout { .. })
    ));
    if let Err(err) = err_res {
        assert!(err.to_string().contains("不支持侧链通道布局"));
    }
}

#[test]
fn latency_budget_and_activation_policy() {
    let limiter = preset_surround_limiter_clap("lim_1", "环绕声限制器");
    let mut req = make_request(
        "r_lat",
        "stem_51",
        "lim_1",
        SpeakerLayout::Surround51,
        FallbackPolicy::StrictReject,
    );
    req.max_latency_budget_samples = 64;
    let err_res = negotiate_sidechain_route(&limiter, &req);
    assert!(matches!(
        err_res,
        Err(NegotiatorError::LatencyBudgetExceeded { .. })
    ));

    req.policy = FallbackPolicy::AutoBestFit;
    let ok_res = negotiate_sidechain_route(&limiter, &req);
    assert!(ok_res.is_ok());
    if let Ok(route) = ok_res {
        assert!(route.silent_buffer_active);
        assert_eq!(
            route.outcome,
            NegotiationOutcomeKind::FallbackSilentDetached
        );
    }

    let mut req_no_act = make_request(
        "r_no_act",
        "stem_51",
        "lim_1",
        SpeakerLayout::Surround51,
        FallbackPolicy::AllowSilentBypass,
    );
    req_no_act.allow_auto_activate_bus = false;
    let res_no_act = negotiate_sidechain_route(&limiter, &req_no_act);
    assert!(res_no_act.is_ok());
    if let Ok(route) = res_no_act {
        assert!(route.silent_buffer_active);
        assert!(!route.bus_activated);
    }
}

#[test]
fn registry_cycle_detection_and_dynamic_renegotiation() {
    let mut registry = SidechainNegotiatorRegistry::new();
    let comp_a = preset_stereo_compressor_vst3("comp_a", "压缩器A");
    let comp_b = preset_stereo_compressor_vst3("comp_b", "压缩器B");
    let gate_c = preset_mono_key_gate_lv2("gate_c", "门限器C");

    assert!(registry.register_plugin(comp_a).is_ok());
    assert!(registry.register_plugin(comp_b).is_ok());
    assert!(registry.register_plugin(gate_c).is_ok());

    let r1 = make_request(
        "route_ab",
        "comp_a",
        "comp_b",
        SpeakerLayout::Stereo,
        FallbackPolicy::AutoBestFit,
    );
    assert!(registry.commit_route(r1).is_ok());

    let r_cycle = make_request(
        "route_ba",
        "comp_b",
        "comp_a",
        SpeakerLayout::Stereo,
        FallbackPolicy::AutoBestFit,
    );
    let cycle_res = registry.commit_route(r_cycle);
    assert!(matches!(
        cycle_res,
        Err(NegotiatorError::RouteCycleDetected { .. })
    ));

    let r_gate = make_request(
        "route_ag",
        "comp_a",
        "gate_c",
        SpeakerLayout::Stereo,
        FallbackPolicy::AutoBestFit,
    );
    assert!(registry.commit_route(r_gate).is_ok());

    let updated = registry.renegotiate_source_layout("comp_a", SpeakerLayout::Surround51);
    assert!(updated.is_ok());
    if let Ok(list) = updated {
        assert_eq!(list.len(), 2);
        for item in list {
            assert_eq!(item.source_layout, SpeakerLayout::Surround51);
        }
    }

    let report = registry.audit_report();
    assert_eq!(report.plugin_count, 3);
    assert_eq!(report.route_count, 2);
    assert!(!report.warnings_zh.is_empty());
    assert!(report.render_zh().contains("侧链协商审计"));

    let removed = registry.disconnect_route("route_ab");
    assert!(removed.is_ok());
    let report_after = registry.audit_report();
    assert_eq!(report_after.route_count, 1);
}

#[test]
fn validation_rejects_invalid_manifest_and_request_with_zh_errors() {
    let invalid_manifest = PluginBusManifest {
        plugin_id: "bad_plugin".to_string(),
        plugin_name: "缺失主总线".to_string(),
        format: PluginFormat::Internal,
        spec_version: 1,
        buses: vec![BusCapability {
            bus_id: "sc_only".to_string(),
            bus_index: 0,
            direction: BusDirection::Input,
            purpose: BusPurpose::Sidechain,
            default_layout: SpeakerLayout::Mono,
            supported_layouts: vec![SpeakerLayout::Mono],
            optional: true,
            requires_activation: false,
            supports_dynamic_resize: false,
            max_channels: 1,
        }],
        supports_independent_sidechain_layout: true,
        prefers_mono_key_input: true,
        reported_sidechain_latency_samples: 0,
    };
    let err = invalid_manifest.validate();
    assert!(matches!(err, Err(NegotiatorError::MissingMainBus { .. })));
    if let Err(e) = err {
        assert!(e.to_string().contains("缺少必需的主音频输入或主输出总线"));
    }

    let mut bad_req = make_request(
        "r_bad_gain",
        "track_1",
        "comp_1",
        SpeakerLayout::Stereo,
        FallbackPolicy::AutoBestFit,
    );
    bad_req.send_gain_db = 120.0;
    let gain_err = bad_req.validate();
    assert!(matches!(
        gain_err,
        Err(NegotiatorError::GainOutOfRange { .. })
    ));
    if let Err(e) = gain_err {
        assert!(e.to_string().contains("超出安全范围"));
    }
}
