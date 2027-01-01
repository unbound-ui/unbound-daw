use super::*;

fn make_ep(
    id: u64,
    name: &str,
    kind: EndpointKind,
    channels: ChannelLayout,
    latency: u64,
    accepts_sidechain: bool,
    max_key_inputs: u8,
) -> SidechainEndpoint {
    SidechainEndpoint {
        id: EndpointId(id),
        name: name.to_string(),
        kind,
        channels,
        processing_latency_samples: latency,
        muted: false,
        bypassed: false,
        accepts_sidechain,
        max_key_inputs,
    }
}

#[test]
fn valid_sidechain_alignment_and_key_delay() -> Result<(), SidechainRouteError> {
    let mut graph = SidechainGraph::new();
    graph.register_endpoint(make_ep(
        1,
        "底鼓",
        EndpointKind::AudioTrack,
        ChannelLayout::Mono,
        64,
        false,
        0,
    ))?;
    graph.register_endpoint(make_ep(
        2,
        "贝斯",
        EndpointKind::InstrumentTrack,
        ChannelLayout::Stereo,
        256,
        false,
        0,
    ))?;
    graph.register_endpoint(make_ep(
        3,
        "贝斯压缩",
        EndpointKind::SidechainProcessor,
        ChannelLayout::Stereo,
        128,
        true,
        2,
    ))?;
    graph.register_endpoint(make_ep(
        4,
        "主输出",
        EndpointKind::MasterBus,
        ChannelLayout::Stereo,
        0,
        false,
        0,
    ))?;

    graph.connect_main(RouteId(10), EndpointId(2), EndpointId(3))?;
    graph.connect_sidechain_key(
        RouteId(11),
        EndpointId(1),
        EndpointId(3),
        SidechainKeyConfig {
            tap_point: TapPoint::PreFader,
            fold_mode: ChannelFoldMode::MonoSum,
            gain_db_milli: -6000,
            polarity: RoutePolarity::Normal,
            hpf_hz: Some(80),
            lpf_hz: Some(4000),
            listen_enabled: false,
            priority: 1,
        },
    )?;
    graph.connect_main(RouteId(12), EndpointId(3), EndpointId(4))?;

    let plan = compute_latency_alignment(&graph, 4096)?;
    assert_eq!(plan.total_graph_latency_samples, 384);
    assert_eq!(plan.key_alignments.len(), 1);
    let align = &plan.key_alignments[0];
    assert_eq!(align.route_id, RouteId(11));
    assert_eq!(align.key_delay_samples, 192);
    assert_eq!(align.main_delay_samples, 0);
    assert_eq!(align.effective_channel_count, 1);
    assert!((align.gain_linear_approx - 0.501187).abs() < 0.001);
    Ok(())
}

#[test]
fn detects_multi_hop_sidechain_cycle() -> Result<(), SidechainRouteError> {
    let mut graph = SidechainGraph::new();
    graph.register_endpoint(make_ep(
        1,
        "轨道甲",
        EndpointKind::SidechainProcessor,
        ChannelLayout::Stereo,
        0,
        true,
        2,
    ))?;
    graph.register_endpoint(make_ep(
        2,
        "轨道乙",
        EndpointKind::SidechainProcessor,
        ChannelLayout::Stereo,
        0,
        true,
        2,
    ))?;
    graph.register_endpoint(make_ep(
        3,
        "轨道丙",
        EndpointKind::SidechainProcessor,
        ChannelLayout::Stereo,
        0,
        true,
        2,
    ))?;

    graph.connect_sidechain_key(
        RouteId(1),
        EndpointId(1),
        EndpointId(2),
        SidechainKeyConfig::default(),
    )?;
    graph.connect_main(RouteId(2), EndpointId(2), EndpointId(3))?;
    graph.connect_sidechain_key(
        RouteId(3),
        EndpointId(3),
        EndpointId(1),
        SidechainKeyConfig::default(),
    )?;

    let err = match graph.validate_topology() {
        Ok(()) => return Err(SidechainRouteError::EmptyGraph),
        Err(e) => e,
    };
    match err {
        SidechainRouteError::CycleDetected { path } => {
            assert!(path.len() >= 4);
            assert_eq!(path.first(), path.last());
        }
        other => {
            assert!(other.message_zh().contains("环路"));
        }
    }
    Ok(())
}

#[test]
fn main_delay_applied_when_key_path_is_slower() -> Result<(), SidechainRouteError> {
    let mut graph = SidechainGraph::new();
    graph.register_endpoint(make_ep(
        1,
        "重延迟钥匙源",
        EndpointKind::AudioTrack,
        ChannelLayout::Stereo,
        512,
        false,
        0,
    ))?;
    graph.register_endpoint(make_ep(
        2,
        "低延迟主轨",
        EndpointKind::AudioTrack,
        ChannelLayout::Stereo,
        100,
        false,
        0,
    ))?;
    graph.register_endpoint(make_ep(
        3,
        "闪避器",
        EndpointKind::SidechainProcessor,
        ChannelLayout::Stereo,
        50,
        true,
        1,
    ))?;

    graph.connect_main(RouteId(1), EndpointId(2), EndpointId(3))?;
    graph.connect_sidechain_key(
        RouteId(2),
        EndpointId(1),
        EndpointId(3),
        SidechainKeyConfig::default(),
    )?;

    let plan = compute_latency_alignment(&graph, 1024)?;
    let entry = plan.endpoints.get(&EndpointId(3));
    assert!(entry.is_some());
    if let Some(e) = entry {
        assert_eq!(e.main_compensation_delay_samples, 412);
        assert_eq!(e.key_compensation_delays.get(&RouteId(2)), Some(&0));
        assert_eq!(e.cumulative_latency_samples, 562);
    }
    Ok(())
}

#[test]
fn rejects_invalid_config_and_limit_exceeded() -> Result<(), SidechainRouteError> {
    let mut graph = SidechainGraph::new();
    graph.register_endpoint(make_ep(
        1,
        "人声",
        EndpointKind::AudioTrack,
        ChannelLayout::Mono,
        0,
        false,
        0,
    ))?;
    graph.register_endpoint(make_ep(
        2,
        "不支持侧链的总线",
        EndpointKind::GroupBus,
        ChannelLayout::Stereo,
        0,
        false,
        0,
    ))?;
    graph.register_endpoint(make_ep(
        3,
        "单输入侧链",
        EndpointKind::SidechainProcessor,
        ChannelLayout::Stereo,
        0,
        true,
        1,
    ))?;

    let no_sc = graph.connect_sidechain_key(
        RouteId(1),
        EndpointId(1),
        EndpointId(2),
        SidechainKeyConfig::default(),
    );
    assert!(matches!(
        no_sc,
        Err(SidechainRouteError::TargetDoesNotAcceptSidechain(
            EndpointId(2)
        ))
    ));

    let bad_fold = graph.connect_sidechain_key(
        RouteId(2),
        EndpointId(1),
        EndpointId(3),
        SidechainKeyConfig {
            fold_mode: ChannelFoldMode::LeftOnly,
            ..SidechainKeyConfig::default()
        },
    );
    assert!(matches!(
        bad_fold,
        Err(SidechainRouteError::IncompatibleChannelFold { .. })
    ));

    let bad_filter = graph.connect_sidechain_key(
        RouteId(3),
        EndpointId(1),
        EndpointId(3),
        SidechainKeyConfig {
            hpf_hz: Some(1500),
            lpf_hz: Some(1000),
            ..SidechainKeyConfig::default()
        },
    );
    assert!(matches!(
        bad_filter,
        Err(SidechainRouteError::InvalidFilterRange { .. })
    ));

    graph.connect_sidechain_key(
        RouteId(4),
        EndpointId(1),
        EndpointId(3),
        SidechainKeyConfig::default(),
    )?;
    graph.connect_sidechain_key(
        RouteId(5),
        EndpointId(1),
        EndpointId(3),
        SidechainKeyConfig::default(),
    )?;
    assert!(matches!(
        graph.validate_topology(),
        Err(SidechainRouteError::KeyInputLimitExceeded {
            target: EndpointId(3),
            limit: 1,
            actual: 2
        })
    ));
    Ok(())
}

#[test]
fn muted_key_source_emits_chinese_warning_and_bypass_zeroes_latency()
-> Result<(), SidechainRouteError> {
    let mut graph = SidechainGraph::new();
    let mut src = make_ep(
        1,
        "静音钥匙",
        EndpointKind::AudioTrack,
        ChannelLayout::Stereo,
        200,
        false,
        0,
    );
    src.muted = true;
    src.bypassed = true;
    graph.register_endpoint(src)?;
    graph.register_endpoint(make_ep(
        2,
        "目标处理器",
        EndpointKind::SidechainProcessor,
        ChannelLayout::Stereo,
        100,
        true,
        1,
    ))?;
    graph.connect_sidechain_key(
        RouteId(1),
        EndpointId(1),
        EndpointId(2),
        SidechainKeyConfig::default(),
    )?;

    let plan = compute_latency_alignment(&graph, 512)?;
    assert_eq!(plan.total_graph_latency_samples, 100);
    assert_eq!(plan.warnings_zh.len(), 1);
    assert!(plan.warnings_zh[0].contains("静音"));
    Ok(())
}
