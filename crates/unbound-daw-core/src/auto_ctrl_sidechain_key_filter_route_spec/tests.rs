use super::*;

fn sample_node(id: &str, name: &str, kind: SidechainSourceKind, channels: u8) -> SidechainNodeSpec {
    SidechainNodeSpec {
        node_id: id.to_owned(),
        display_name: name.to_owned(),
        kind,
        channel_count: channels,
        sample_rate_hz: 48_000,
        max_block_frames: 256,
        active: true,
        latency_samples: 64,
    }
}

fn base_topology() -> SidechainTopologySpec {
    let mut nodes = BTreeMap::new();
    nodes.insert(
        "trk_kick".to_owned(),
        sample_node("trk_kick", "底鼓轨道", SidechainSourceKind::AudioTrack, 2),
    );
    nodes.insert(
        "bus_bass".to_owned(),
        sample_node("bus_bass", "贝斯总线", SidechainSourceKind::BusChannel, 2),
    );
    nodes.insert(
        "trk_vocal".to_owned(),
        sample_node("trk_vocal", "主唱轨道", SidechainSourceKind::AudioTrack, 2),
    );
    nodes.insert(
        "bus_synth".to_owned(),
        sample_node(
            "bus_synth",
            "合成器总线",
            SidechainSourceKind::BusChannel,
            2,
        ),
    );
    SidechainTopologySpec {
        nodes,
        routes: BTreeMap::new(),
    }
}

#[test]
fn valid_kick_ducking_and_vocal_deess_topology() {
    let mut topo = base_topology();
    let r1 = default_kick_ducking_route("sc_kick_bass", "trk_kick", "bus_bass");
    let r2 = default_vocal_deess_key_route("sc_vox_synth", "trk_vocal", "bus_synth");
    topo.routes.insert(r1.route_id.clone(), r1);
    topo.routes.insert(r2.route_id.clone(), r2);

    let summary = match validate_topology(&topo) {
        Ok(s) => s,
        Err(err) => {
            assert!(err.to_string().is_empty(), "意外校验失败：{err}");
            return;
        }
    };
    assert_eq!(summary.node_count, 4);
    assert_eq!(summary.route_count, 2);
    assert_eq!(summary.active_route_count, 2);
    assert_eq!(summary.audition_route_count, 0);
    assert_eq!(summary.max_latency_samples, 160);

    let report = match summary.route_reports.get("sc_kick_bass") {
        Some(r) => r,
        None => {
            assert!(false, "缺少底鼓闪避路由报告");
            return;
        }
    };
    assert_eq!(report.effective_channel_count, 1);
    assert_eq!(report.enabled_filter_count, 2);
    assert!((report.nyquist_hz - 24_000.0).abs() < 1e-6);
    assert!(report.normalized_chain_summary.contains("高通@60Hz"));
    assert!(report.normalized_chain_summary.contains("低通@180Hz"));
}

#[test]
fn rejects_self_feedback_and_indirect_cycle() {
    let mut topo = base_topology();
    let self_route = default_kick_ducking_route("sc_self", "bus_bass", "bus_bass");
    topo.routes.insert(self_route.route_id.clone(), self_route);
    let err = validate_topology(&topo);
    assert!(matches!(
        err,
        Err(SidechainValidationError::SelfFeedbackLoop { .. })
    ));

    let mut cyc = base_topology();
    let a = default_kick_ducking_route("sc_a", "bus_bass", "bus_synth");
    let b = default_kick_ducking_route("sc_b", "bus_synth", "bus_bass");
    cyc.routes.insert(a.route_id.clone(), a);
    cyc.routes.insert(b.route_id.clone(), b);
    let err_cycle = validate_topology(&cyc);
    assert!(matches!(
        err_cycle,
        Err(SidechainValidationError::RoutingCycleDetected { .. })
    ));
    if let Err(e) = err_cycle {
        assert!(e.to_string().contains("环路"));
    }
}

#[test]
fn rejects_mono_source_with_stereo_or_mid_side_mode() {
    let mut topo = base_topology();
    topo.nodes.insert(
        "ext_mono".to_owned(),
        sample_node(
            "ext_mono",
            "硬件单声道输入",
            SidechainSourceKind::ExternalHardwareInput,
            1,
        ),
    );
    let mut route = default_kick_ducking_route("sc_ext", "ext_mono", "bus_bass");
    route.channel_mode = SidechainChannelMode::SideOnly;
    topo.routes.insert(route.route_id.clone(), route.clone());

    let err = validate_route(&topo, &route);
    assert!(matches!(
        err,
        Err(SidechainValidationError::IncompatibleChannelMode {
            source_channels: 1,
            mode: SidechainChannelMode::SideOnly,
            ..
        })
    ));
}

#[test]
fn rejects_invalid_tap_point_for_external_and_send() {
    let mut topo = base_topology();
    topo.nodes.insert(
        "ext_in".to_owned(),
        sample_node(
            "ext_in",
            "外部硬件输入",
            SidechainSourceKind::ExternalHardwareInput,
            2,
        ),
    );
    topo.nodes.insert(
        "snd_1".to_owned(),
        sample_node("snd_1", "发送抽头", SidechainSourceKind::SendTap, 2),
    );

    let mut r_ext = default_kick_ducking_route("sc_ext_bad", "ext_in", "bus_bass");
    r_ext.tap_point = SidechainTapPoint::PostFader;
    assert!(matches!(
        validate_route(&topo, &r_ext),
        Err(SidechainValidationError::IncompatibleTapPoint { .. })
    ));

    let mut r_send = default_kick_ducking_route("sc_send_bad", "snd_1", "bus_bass");
    r_send.tap_point = SidechainTapPoint::PreInsert;
    assert!(matches!(
        validate_route(&topo, &r_send),
        Err(SidechainValidationError::IncompatibleTapPoint { .. })
    ));
}

#[test]
fn rejects_band_ordering_conflict_and_excess_stages() {
    let topo = base_topology();
    let mut route = default_kick_ducking_route("sc_band", "trk_kick", "bus_bass");
    route.filter_stages[0].cutoff_hz = 250.0;
    route.filter_stages[1].cutoff_hz = 120.0;
    assert!(matches!(
        validate_route(&topo, &route),
        Err(SidechainValidationError::BandOrderingConflict { .. })
    ));

    let mut excess = default_kick_ducking_route("sc_excess", "trk_kick", "bus_bass");
    excess.max_filter_stages = 1;
    assert!(matches!(
        validate_route(&topo, &excess),
        Err(SidechainValidationError::ExcessFilterStages {
            count: 2,
            limit: 1,
            ..
        })
    ));
}

#[test]
fn rejects_sample_rate_and_block_size_mismatch() {
    let mut topo = base_topology();
    if let Some(node) = topo.nodes.get_mut("bus_bass") {
        node.sample_rate_hz = 96_000;
    }
    let route = default_kick_ducking_route("sc_sr", "trk_kick", "bus_bass");
    assert!(matches!(
        validate_route(&topo, &route),
        Err(SidechainValidationError::SampleRateMismatch {
            source_hz: 48_000,
            target_hz: 96_000,
            ..
        })
    ));

    let mut topo2 = base_topology();
    if let Some(node) = topo2.nodes.get_mut("bus_bass") {
        node.max_block_frames = 512;
    }
    let route2 = default_kick_ducking_route("sc_blk", "trk_kick", "bus_bass");
    assert!(matches!(
        validate_route(&topo2, &route2),
        Err(SidechainValidationError::BlockSizeMismatch {
            source_frames: 256,
            target_frames: 512,
            ..
        })
    ));
}

#[test]
fn rejects_multiple_audition_routes() {
    let mut topo = base_topology();
    let mut r1 = default_kick_ducking_route("sc_1", "trk_kick", "bus_bass");
    r1.listen_audition = true;
    let mut r2 = default_vocal_deess_key_route("sc_2", "trk_vocal", "bus_synth");
    r2.listen_audition = true;
    topo.routes.insert(r1.route_id.clone(), r1);
    topo.routes.insert(r2.route_id.clone(), r2);

    assert!(matches!(
        validate_topology(&topo),
        Err(SidechainValidationError::MultipleAuditionRoutes { .. })
    ));
}

#[test]
fn validates_filter_cutoff_q_gain_and_response() {
    let bad_cutoff = KeyFilterStage {
        stage_id: "lpf_bad".to_owned(),
        kind: KeyFilterKind::LowPass,
        cutoff_hz: 24_000.0,
        q_factor: 0.707,
        gain_db: 0.0,
        slope: KeyFilterSlope::Slope12DbOct,
        enabled: true,
    };
    assert!(matches!(
        validate_filter_stage("sc_x", &bad_cutoff, 48_000),
        Err(SidechainValidationError::InvalidCutoffHz { .. })
    ));

    let bad_q = KeyFilterStage {
        stage_id: "bp_bad".to_owned(),
        kind: KeyFilterKind::BandPass,
        cutoff_hz: 1_000.0,
        q_factor: 30.0,
        gain_db: 0.0,
        slope: KeyFilterSlope::Slope12DbOct,
        enabled: true,
    };
    assert!(matches!(
        validate_filter_stage("sc_x", &bad_q, 48_000),
        Err(SidechainValidationError::InvalidQFactor { .. })
    ));

    let bad_gain = KeyFilterStage {
        stage_id: "bell_bad".to_owned(),
        kind: KeyFilterKind::Bell,
        cutoff_hz: 2_000.0,
        q_factor: 1.5,
        gain_db: 30.0,
        slope: KeyFilterSlope::Slope12DbOct,
        enabled: true,
    };
    assert!(matches!(
        validate_filter_stage("sc_x", &bad_gain, 48_000),
        Err(SidechainValidationError::InvalidFilterGainDb { .. })
    ));

    let hp = KeyFilterStage {
        stage_id: "hp".to_owned(),
        kind: KeyFilterKind::HighPass,
        cutoff_hz: 100.0,
        q_factor: 0.707,
        gain_db: 0.0,
        slope: KeyFilterSlope::Slope12DbOct,
        enabled: true,
    };
    assert!((estimate_filter_response_db(&hp, 100.0)).abs() < 1e-6);
    assert!((estimate_filter_response_db(&hp, 50.0) + 12.0).abs() < 1e-6);
    assert!((estimate_filter_response_db(&hp, 400.0)).abs() < 1e-6);
}

#[test]
fn rejects_non_power_of_two_block_size_and_key_mismatch() {
    let mut bad_node = sample_node("n1", "非法块节点", SidechainSourceKind::AudioTrack, 2);
    bad_node.max_block_frames = 300;
    assert!(matches!(
        validate_node(&bad_node),
        Err(SidechainValidationError::InvalidBlockSize { .. })
    ));

    let mut topo = SidechainTopologySpec::default();
    topo.nodes.insert(
        "wrong_key".to_owned(),
        sample_node("real_id", "键不匹配", SidechainSourceKind::AudioTrack, 2),
    );
    assert!(matches!(
        validate_topology(&topo),
        Err(SidechainValidationError::NodeIdKeyMismatch { .. })
    ));
}
