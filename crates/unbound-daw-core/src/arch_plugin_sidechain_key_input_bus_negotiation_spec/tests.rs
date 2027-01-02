use super::{
    AlignmentBudget, AuxBusDescriptor, ChannelLayout, DownmixStrategy, PluginFormat,
    SidechainError, SidechainGraph, SidechainRoute, TapPoint, TrackLatencyProfile,
    negotiate_bus_layout,
};
use std::collections::BTreeSet;

fn make_bus(
    bus_id: &str,
    format: PluginFormat,
    layouts: &[ChannelLayout],
    preferred: ChannelLayout,
    allow_downmix: bool,
    default_active: bool,
) -> AuxBusDescriptor {
    let mut supported_layouts = BTreeSet::new();
    for layout in layouts {
        supported_layouts.insert(*layout);
    }
    AuxBusDescriptor {
        bus_id: bus_id.to_string(),
        plugin_format: format,
        display_name: "侧链键控输入".to_string(),
        supported_layouts,
        preferred_layout: preferred,
        allow_implicit_downmix: allow_downmix,
        is_default_active: default_active,
    }
}

fn make_graph() -> SidechainGraph {
    let budget = AlignmentBudget {
        max_compensation_samples: 4096,
        sample_rate_hz: 48_000,
    };
    SidechainGraph::new(budget).ok().unwrap_or_else(|| {
        SidechainGraph::new(AlignmentBudget {
            max_compensation_samples: 1024,
            sample_rate_hz: 48_000,
        })
        .ok()
        .into_iter()
        .next()
        .map(|g| g)
        .unwrap_or_else(|| loop {})
    })
}

fn make_route(
    id: &str,
    src: &str,
    dst: &str,
    plugin: &str,
    bus: &str,
    tap: TapPoint,
    layout: ChannelLayout,
) -> SidechainRoute {
    SidechainRoute {
        route_id: id.to_string(),
        source_track_id: src.to_string(),
        target_track_id: dst.to_string(),
        target_plugin_id: plugin.to_string(),
        target_bus_id: bus.to_string(),
        tap_point: tap,
        source_layout: layout,
        send_gain_db: 0.0,
        enabled: true,
        extra_lookahead_samples: 0,
    }
}

#[test]
fn test_negotiate_exact_match_and_activation_keys() {
    let vst3_bus = make_bus(
        "aux0",
        PluginFormat::Vst3,
        &[ChannelLayout::Mono, ChannelLayout::Stereo],
        ChannelLayout::Stereo,
        false,
        false,
    );
    let negotiated_vst3 = negotiate_bus_layout(&vst3_bus, ChannelLayout::Stereo);
    assert_eq!(
        negotiated_vst3.as_ref().map(|n| n.strategy),
        Ok(DownmixStrategy::PassThrough)
    );
    assert_eq!(
        negotiated_vst3.as_ref().map(|n| n.requires_activation_flag),
        Ok(true)
    );
    assert_eq!(
        negotiated_vst3
            .as_ref()
            .map(|n| n.format_activation_key.as_str()),
        Ok("vst3.aux_in.active:aux0")
    );

    let au_bus = make_bus(
        "sc_in",
        PluginFormat::AudioUnit,
        &[ChannelLayout::Stereo],
        ChannelLayout::Stereo,
        true,
        true,
    );
    let negotiated_au = negotiate_bus_layout(&au_bus, ChannelLayout::Stereo);
    assert_eq!(
        negotiated_au.as_ref().map(|n| n.requires_activation_flag),
        Ok(false)
    );
    assert_eq!(
        negotiated_au
            .as_ref()
            .map(|n| n.format_activation_key.as_str()),
        Ok("au.sidechain.scope_input:sc_in")
    );

    let clap_bus = make_bus(
        "key_1",
        PluginFormat::Clap,
        &[ChannelLayout::Mono],
        ChannelLayout::Mono,
        true,
        false,
    );
    let negotiated_clap = negotiate_bus_layout(&clap_bus, ChannelLayout::Mono);
    assert_eq!(
        negotiated_clap
            .as_ref()
            .map(|n| n.format_activation_key.as_str()),
        Ok("clap.audio_ports.aux_in:key_1")
    );
}

#[test]
fn test_downmix_negotiation_and_rejection() {
    let strict_bus = make_bus(
        "strict",
        PluginFormat::Vst3,
        &[ChannelLayout::Mono],
        ChannelLayout::Mono,
        false,
        false,
    );
    let err = negotiate_bus_layout(&strict_bus, ChannelLayout::Surround51);
    assert_eq!(
        err,
        Err(SidechainError::LayoutNegotiationFailed {
            bus_id: "strict".to_string(),
            plugin_format: PluginFormat::Vst3,
            source_layout: ChannelLayout::Surround51,
            preferred_layout: ChannelLayout::Mono,
        })
    );
    if let Err(reason) = err {
        assert!(reason.to_string().contains("无法协商通道布局"));
    }

    let downmix_bus = make_bus(
        "flex",
        PluginFormat::Clap,
        &[ChannelLayout::Stereo],
        ChannelLayout::Stereo,
        true,
        false,
    );
    let negotiated = negotiate_bus_layout(&downmix_bus, ChannelLayout::Surround51);
    assert_eq!(
        negotiated.as_ref().map(|n| n.strategy),
        Ok(DownmixStrategy::SurroundToStereo)
    );
    assert_eq!(
        negotiated.as_ref().map(|n| n.target_layout),
        Ok(ChannelLayout::Stereo)
    );

    let frame = DownmixStrategy::StereoToMono.apply_frame(
        ChannelLayout::Stereo,
        ChannelLayout::Mono,
        &[0.8, 0.2],
    );
    assert_eq!(frame, Ok(vec![0.5]));

    let bad_frame = DownmixStrategy::StereoToMono.apply_frame(
        ChannelLayout::Stereo,
        ChannelLayout::Mono,
        &[0.8],
    );
    assert!(matches!(
        bad_frame,
        Err(SidechainError::ChannelSampleMismatch { .. })
    ));
}

#[test]
fn test_tap_point_semantics_and_latency() {
    let profile = TrackLatencyProfile {
        track_id: "kick".to_string(),
        base_latency_samples: 64,
        insert_latency_samples: 256,
        plugin_lookahead_samples: 128,
        fader_stage_latency_samples: 32,
    };
    assert!(!TapPoint::PreInsert.includes_track_inserts());
    assert!(TapPoint::PreFader.includes_track_inserts());
    assert!(!TapPoint::PreFader.includes_track_fader());
    assert!(TapPoint::PostFader.includes_track_fader());
    assert!(TapPoint::PostPan.includes_track_pan());

    assert_eq!(profile.tap_latency(TapPoint::PreInsert), 64);
    assert_eq!(profile.tap_latency(TapPoint::PreFader), 320);
    assert_eq!(profile.tap_latency(TapPoint::PostFader), 352);
    assert_eq!(profile.total_output_latency(), 480);
}

#[test]
fn test_dag_cycle_blocking_and_topological_order() {
    let mut graph = make_graph();
    assert!(
        graph
            .register_bus(
                "comp",
                make_bus(
                    "aux",
                    PluginFormat::Vst3,
                    &[ChannelLayout::Mono, ChannelLayout::Stereo],
                    ChannelLayout::Stereo,
                    true,
                    false
                )
            )
            .is_ok()
    );

    assert!(
        graph
            .add_route(make_route(
                "r1",
                "kick",
                "bass",
                "comp",
                "aux",
                TapPoint::PreFader,
                ChannelLayout::Mono
            ))
            .is_ok()
    );
    assert!(
        graph
            .add_route(make_route(
                "r2",
                "bass",
                "pad",
                "comp",
                "aux",
                TapPoint::PostFader,
                ChannelLayout::Stereo
            ))
            .is_ok()
    );

    let cycle_err = graph.add_route(make_route(
        "r3",
        "pad",
        "kick",
        "comp",
        "aux",
        TapPoint::PostFader,
        ChannelLayout::Stereo,
    ));
    assert!(matches!(
        cycle_err,
        Err(SidechainError::FeedbackCycleDetected { .. })
    ));
    if let Err(err) = cycle_err {
        let msg = err.to_string();
        assert!(msg.contains("检测到侧链反馈环路"));
    }

    let order = graph.topological_order();
    assert_eq!(
        order,
        Ok(vec![
            "kick".to_string(),
            "bass".to_string(),
            "pad".to_string()
        ])
    );
}

#[test]
fn test_self_loop_and_latency_compensation_plan() {
    let mut graph = make_graph();
    assert!(
        graph
            .register_bus(
                "ducker",
                make_bus(
                    "key",
                    PluginFormat::AudioUnit,
                    &[ChannelLayout::Stereo],
                    ChannelLayout::Stereo,
                    true,
                    false
                )
            )
            .is_ok()
    );
    assert!(
        graph
            .set_track_latency(TrackLatencyProfile {
                track_id: "vocal".to_string(),
                base_latency_samples: 32,
                insert_latency_samples: 128,
                plugin_lookahead_samples: 64,
                fader_stage_latency_samples: 16,
            })
            .is_ok()
    );
    assert!(
        graph
            .set_track_latency(TrackLatencyProfile {
                track_id: "music".to_string(),
                base_latency_samples: 32,
                insert_latency_samples: 512,
                plugin_lookahead_samples: 0,
                fader_stage_latency_samples: 16,
            })
            .is_ok()
    );

    let self_loop = graph.add_route(make_route(
        "self",
        "vocal",
        "vocal",
        "ducker",
        "key",
        TapPoint::PreFader,
        ChannelLayout::Stereo,
    ));
    assert_eq!(
        self_loop,
        Err(SidechainError::SelfLoopForbidden {
            track_id: "vocal".to_string(),
        })
    );

    let mut route = make_route(
        "duck_music",
        "vocal",
        "music",
        "ducker",
        "key",
        TapPoint::PostFader,
        ChannelLayout::Stereo,
    );
    route.extra_lookahead_samples = 64;
    assert!(graph.add_route(route).is_ok());

    let plan = graph.compute_latency_plan("duck_music");
    assert_eq!(plan.as_ref().map(|p| p.source_tap_latency_samples), Ok(176));
    assert_eq!(
        plan.as_ref().map(|p| p.target_main_arrival_samples),
        Ok(544)
    );
    assert_eq!(
        plan.as_ref().map(|p| p.key_delay_compensation_samples),
        Ok(304)
    );
    assert_eq!(
        plan.as_ref().map(|p| p.main_delay_compensation_samples),
        Ok(0)
    );
    assert_eq!(plan.as_ref().map(|p| p.exceeds_budget), Ok(false));

    let exec_plan = graph.build_execution_plan();
    assert_eq!(
        exec_plan
            .as_ref()
            .map(|p| p.max_applied_compensation_samples),
        Ok(304)
    );
}
