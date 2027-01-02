use super::{
    AlignmentTransitionPlan, CompensationTarget, FadeCurveKind, FallbackState, LatencyStage,
    PluginNodeSpec, PluginSlotId, PreFaderMutePolicy, RouteId, SampleDelayLine,
    SidechainAlignmentGraph, SidechainBusConfig, SidechainBusId, SidechainError,
    SidechainRouteSpec, SidechainTapPoint, SilentFallbackGate, TrackId, TrackNodeSpec,
};

fn build_plugin(slot: u64, order: usize, stage: LatencyStage, latency: u64) -> PluginNodeSpec {
    PluginNodeSpec {
        slot_id: PluginSlotId(slot),
        order_index: order,
        stage,
        latency_samples: latency,
        bypassed: false,
    }
}

fn find_impulse_index(buffer: &[f64]) -> Option<usize> {
    buffer.iter().position(|sample| sample.abs() > 0.5)
}

#[test]
fn main_slower_than_sidechain_delays_sidechain_feed_exactly() -> Result<(), SidechainError> {
    let mut graph = SidechainAlignmentGraph::new();
    let kick = TrackId(1);
    let bass = TrackId(2);
    graph.register_track(TrackNodeSpec::new(kick, "底鼓"))?;
    graph.register_track(TrackNodeSpec::new(bass, "贝斯"))?;

    graph.insert_plugin(kick, build_plugin(10, 0, LatencyStage::PreFader, 12))?;
    graph.insert_plugin(bass, build_plugin(20, 0, LatencyStage::PreFader, 50))?;
    graph.insert_plugin(bass, build_plugin(21, 1, LatencyStage::PreFader, 8))?;

    let bus_id = SidechainBusId(100);
    let mut bus_cfg = SidechainBusConfig::new(bus_id, bass, PluginSlotId(21), 48_000)?;
    bus_cfg.ramp_samples = 32;
    graph.register_bus(bus_cfg)?;

    let route = SidechainRouteSpec {
        route_id: RouteId(1000),
        source_track: kick,
        target_bus: bus_id,
        tap_point: SidechainTapPoint::PreFader,
        pre_fader_mute_policy: PreFaderMutePolicy::FollowSourceMute,
        send_gain_linear: 1.0,
        enabled: true,
    };
    let plan = graph.connect_sidechain(route)?;
    assert_eq!(plan.main_path_latency_samples, 50);
    assert_eq!(plan.sidechain_path_latency_samples, 12);
    assert_eq!(
        plan.compensation_target,
        CompensationTarget::DelaySidechainFeed
    );
    assert_eq!(plan.compensation_delay_samples, 38);
    assert_eq!(plan.target_aligned_latency_samples, 50);

    let block = 128usize;
    let mut main_in = vec![0.0; block];
    let mut sc_in = vec![0.0; block];
    main_in[50] = 1.0;
    sc_in[12] = 1.0;
    let mut main_out = vec![0.0; block];
    let mut sc_out = vec![0.0; block];
    graph.process_route_pair(RouteId(1000), &main_in, &sc_in, &mut main_out, &mut sc_out)?;

    assert_eq!(find_impulse_index(&main_out), Some(50));
    assert_eq!(find_impulse_index(&sc_out), Some(50));
    Ok(())
}

#[test]
fn sidechain_slower_than_main_delays_main_chain_exactly() -> Result<(), SidechainError> {
    let mut graph = SidechainAlignmentGraph::new();
    let vocal = TrackId(1);
    let pad = TrackId(2);
    graph.register_track(TrackNodeSpec::new(vocal, "人声"))?;
    graph.register_track(TrackNodeSpec::new(pad, "铺底"))?;

    graph.insert_plugin(vocal, build_plugin(10, 0, LatencyStage::PreFader, 40))?;
    graph.insert_plugin(vocal, build_plugin(11, 0, LatencyStage::PostFader, 24))?;
    graph.insert_plugin(pad, build_plugin(20, 0, LatencyStage::PreFader, 15))?;

    let bus_id = SidechainBusId(101);
    let mut bus_cfg = SidechainBusConfig::new(bus_id, pad, PluginSlotId(20), 48_000)?;
    bus_cfg.ramp_samples = 32;
    graph.register_bus(bus_cfg)?;

    let route = SidechainRouteSpec {
        route_id: RouteId(1001),
        source_track: vocal,
        target_bus: bus_id,
        tap_point: SidechainTapPoint::PostFader,
        pre_fader_mute_policy: PreFaderMutePolicy::FollowSourceMute,
        send_gain_linear: 1.0,
        enabled: true,
    };
    let plan = graph.connect_sidechain(route)?;
    assert_eq!(plan.main_path_latency_samples, 0);
    assert_eq!(plan.sidechain_path_latency_samples, 64);
    assert_eq!(plan.compensation_target, CompensationTarget::DelayMainChain);
    assert_eq!(plan.compensation_delay_samples, 64);
    assert_eq!(plan.latency_delta_signed, -64);

    let block = 128usize;
    let mut main_in = vec![0.0; block];
    let mut sc_in = vec![0.0; block];
    main_in[0] = 1.0;
    sc_in[64] = 1.0;
    let mut main_out = vec![0.0; block];
    let mut sc_out = vec![0.0; block];
    graph.process_route_pair(RouteId(1001), &main_in, &sc_in, &mut main_out, &mut sc_out)?;

    assert_eq!(find_impulse_index(&main_out), Some(64));
    assert_eq!(find_impulse_index(&sc_out), Some(64));
    Ok(())
}

#[test]
fn latency_change_and_bypass_trigger_realignment_transition() -> Result<(), SidechainError> {
    let mut graph = SidechainAlignmentGraph::new();
    let src = TrackId(1);
    let dst = TrackId(2);
    graph.register_track(TrackNodeSpec::new(src, "源"))?;
    graph.register_track(TrackNodeSpec::new(dst, "目标"))?;

    graph.insert_plugin(src, build_plugin(1, 0, LatencyStage::PreFader, 20))?;
    graph.insert_plugin(dst, build_plugin(2, 0, LatencyStage::PreFader, 20))?;
    graph.insert_plugin(dst, build_plugin(3, 1, LatencyStage::PreFader, 10))?;

    let bus_id = SidechainBusId(102);
    let mut bus_cfg = SidechainBusConfig::new(bus_id, dst, PluginSlotId(3), 48_000)?;
    bus_cfg.ramp_samples = 64;
    graph.register_bus(bus_cfg)?;

    let plan = graph.connect_sidechain(SidechainRouteSpec {
        route_id: RouteId(1002),
        source_track: src,
        target_bus: bus_id,
        tap_point: SidechainTapPoint::PreFader,
        pre_fader_mute_policy: PreFaderMutePolicy::FollowSourceMute,
        send_gain_linear: 1.0,
        enabled: true,
    })?;
    assert_eq!(
        plan.compensation_target,
        CompensationTarget::AlignedZeroDiff
    );
    assert_eq!(plan.compensation_delay_samples, 0);

    let updates = graph.set_plugin_latency(dst, PluginSlotId(2), 100)?;
    assert_eq!(updates.len(), 1);
    let transition: &AlignmentTransitionPlan = &updates[0];
    assert!(transition.requires_crossfade);
    assert_eq!(transition.previous_delay_samples, 0);
    assert_eq!(transition.next_delay_samples, 80);
    assert_eq!(
        transition.next_target,
        CompensationTarget::DelaySidechainFeed
    );
    assert_eq!(transition.crossfade_samples, 64);

    let bypass_updates = graph.set_plugin_bypassed(dst, PluginSlotId(2), true)?;
    assert_eq!(bypass_updates.len(), 1);
    assert_eq!(
        bypass_updates[0].next_target,
        CompensationTarget::DelayMainChain
    );
    assert_eq!(bypass_updates[0].next_delay_samples, 20);
    Ok(())
}

#[test]
fn multihop_upstream_audio_latency_aggregates_max_path() -> Result<(), SidechainError> {
    let mut graph = SidechainAlignmentGraph::new();
    let t1 = TrackId(1);
    let t2 = TrackId(2);
    let bus_a = TrackId(3);
    let target = TrackId(4);
    graph.register_track(TrackNodeSpec::new(t1, "支路一"))?;
    graph.register_track(TrackNodeSpec::new(t2, "支路二"))?;
    graph.register_track(TrackNodeSpec::new(bus_a, "汇流总线"))?;
    graph.register_track(TrackNodeSpec::new(target, "目标"))?;

    graph.insert_plugin(t1, build_plugin(1, 0, LatencyStage::PreFader, 30))?;
    graph.insert_plugin(t2, build_plugin(2, 0, LatencyStage::PostFader, 90))?;
    graph.insert_plugin(bus_a, build_plugin(3, 0, LatencyStage::PreFader, 15))?;
    graph.insert_plugin(target, build_plugin(4, 0, LatencyStage::PreFader, 5))?;

    graph.add_audio_edge(t1, bus_a)?;
    graph.add_audio_edge(t2, bus_a)?;

    let bus_id = SidechainBusId(200);
    graph.register_bus(SidechainBusConfig::new(
        bus_id,
        target,
        PluginSlotId(4),
        48_000,
    )?)?;
    let plan = graph.connect_sidechain(SidechainRouteSpec {
        route_id: RouteId(2000),
        source_track: bus_a,
        target_bus: bus_id,
        tap_point: SidechainTapPoint::PostFader,
        pre_fader_mute_policy: PreFaderMutePolicy::FollowSourceMute,
        send_gain_linear: 1.0,
        enabled: true,
    })?;
    assert_eq!(plan.sidechain_path_latency_samples, 105);
    assert_eq!(plan.main_path_latency_samples, 0);
    assert_eq!(plan.compensation_target, CompensationTarget::DelayMainChain);
    assert_eq!(plan.compensation_delay_samples, 105);
    Ok(())
}

#[test]
fn tap_points_and_mute_policies_behave_accurately() -> Result<(), SidechainError> {
    let mut graph = SidechainAlignmentGraph::new();
    let src = TrackId(1);
    let dst = TrackId(2);
    graph.register_track(TrackNodeSpec::new(src, "军鼓"))?;
    graph.register_track(TrackNodeSpec::new(dst, "吉他"))?;

    graph.insert_plugin(src, build_plugin(1, 0, LatencyStage::PreFader, 10))?;
    graph.insert_plugin(src, build_plugin(2, 0, LatencyStage::PostFader, 25))?;
    graph.insert_plugin(dst, build_plugin(3, 0, LatencyStage::PreFader, 0))?;
    graph.set_track_fader_gain(src, 0.25)?;
    graph.set_track_pan(src, 1.0)?;

    let bus_id = SidechainBusId(300);
    graph.register_bus(SidechainBusConfig::new(
        bus_id,
        dst,
        PluginSlotId(3),
        48_000,
    )?)?;

    let pre_fx = graph.connect_sidechain(SidechainRouteSpec {
        route_id: RouteId(3001),
        source_track: src,
        target_bus: bus_id,
        tap_point: SidechainTapPoint::PreFx,
        pre_fader_mute_policy: PreFaderMutePolicy::IgnoreSourceMute,
        send_gain_linear: 0.8,
        enabled: true,
    })?;
    assert_eq!(pre_fx.sidechain_path_latency_samples, 0);

    let pre_fader = graph.connect_sidechain(SidechainRouteSpec {
        route_id: RouteId(3002),
        source_track: src,
        target_bus: bus_id,
        tap_point: SidechainTapPoint::PreFader,
        pre_fader_mute_policy: PreFaderMutePolicy::ForceSilentWhenMuted,
        send_gain_linear: 0.8,
        enabled: true,
    })?;
    assert_eq!(pre_fader.sidechain_path_latency_samples, 10);

    let post_fader = graph.connect_sidechain(SidechainRouteSpec {
        route_id: RouteId(3003),
        source_track: src,
        target_bus: bus_id,
        tap_point: SidechainTapPoint::PostFader,
        pre_fader_mute_policy: PreFaderMutePolicy::IgnoreSourceMute,
        send_gain_linear: 0.8,
        enabled: true,
    })?;
    assert_eq!(post_fader.sidechain_path_latency_samples, 35);

    let post_pan = graph.connect_sidechain(SidechainRouteSpec {
        route_id: RouteId(3004),
        source_track: src,
        target_bus: bus_id,
        tap_point: SidechainTapPoint::PostPan,
        pre_fader_mute_policy: PreFaderMutePolicy::FollowSourceMute,
        send_gain_linear: 1.0,
        enabled: true,
    })?;
    assert_eq!(post_pan.sidechain_path_latency_samples, 35);

    let pre_gain = graph.extract_tap_gains(RouteId(3002), 2)?;
    assert!((pre_gain.effective_gain_left - 0.8).abs() < 1.0e-9);
    let post_gain = graph.extract_tap_gains(RouteId(3003), 2)?;
    assert!((post_gain.effective_gain_left - 0.2).abs() < 1.0e-9);
    let pan_gain = graph.extract_tap_gains(RouteId(3004), 2)?;
    assert!(pan_gain.effective_gain_left.abs() < 1.0e-9);
    assert!((pan_gain.effective_gain_right - 0.25).abs() < 1.0e-9);
    assert_eq!(
        graph.extract_tap_gains(RouteId(3004), 1),
        Err(SidechainError::EmptyStereoRequired)
    );

    graph.set_track_muted(src, true)?;
    assert!(!graph.extract_tap_gains(RouteId(3001), 2)?.muted_by_policy);
    assert!(graph.extract_tap_gains(RouteId(3002), 2)?.muted_by_policy);
    assert!(graph.extract_tap_gains(RouteId(3003), 2)?.muted_by_policy);
    assert!(graph.extract_tap_gains(RouteId(3004), 2)?.muted_by_policy);
    Ok(())
}

#[test]
fn mute_and_restore_fade_with_zero_pop_and_silence() -> Result<(), SidechainError> {
    let mut gate = SilentFallbackGate::new(64, FadeCurveKind::RaisedCosine, false)?;
    let input = vec![1.0; 256];
    let mut output = vec![0.0; 256];

    gate.process_block(&input[..32], &mut output[..32], 0)?;
    assert_eq!(gate.state(), FallbackState::Active);
    assert!((output[31] - 1.0).abs() < 1.0e-9);

    gate.trigger_mute();
    assert_eq!(gate.state(), FallbackState::FadingOutToMute);
    gate.process_block(&input[32..128], &mut output[32..128], 0)?;
    assert_eq!(gate.state(), FallbackState::SilentMuted);
    for sample in &output[96..128] {
        assert_eq!(*sample, 0.0);
    }

    gate.trigger_restore_active();
    assert_eq!(gate.state(), FallbackState::FadingIn);
    gate.process_block(&input[128..256], &mut output[128..256], 0)?;
    assert_eq!(gate.state(), FallbackState::Active);
    assert!((output[255] - 1.0).abs() < 1.0e-9);

    let telemetry = gate.telemetry();
    assert!(telemetry.max_step_delta < 0.03);
    assert_eq!(telemetry.total_fade_transitions, 2);
    assert!(telemetry.total_muted_samples >= 32);
    Ok(())
}

#[test]
fn delete_source_track_fades_to_permanent_silence() -> Result<(), SidechainError> {
    let mut graph = SidechainAlignmentGraph::new();
    let src = TrackId(10);
    let dst = TrackId(20);
    graph.register_track(TrackNodeSpec::new(src, "已删源轨"))?;
    graph.register_track(TrackNodeSpec::new(dst, "目标轨"))?;
    graph.insert_plugin(dst, build_plugin(1, 0, LatencyStage::PreFader, 0))?;

    let bus_id = SidechainBusId(400);
    let mut bus_cfg = SidechainBusConfig::new(bus_id, dst, PluginSlotId(1), 48_000)?;
    bus_cfg.ramp_samples = 32;
    graph.register_bus(bus_cfg)?;
    graph.connect_sidechain(SidechainRouteSpec {
        route_id: RouteId(4000),
        source_track: src,
        target_bus: bus_id,
        tap_point: SidechainTapPoint::PostFader,
        pre_fader_mute_policy: PreFaderMutePolicy::FollowSourceMute,
        send_gain_linear: 1.0,
        enabled: true,
    })?;

    let affected = graph.delete_source_track(src)?;
    assert_eq!(affected, vec![RouteId(4000)]);

    let rt = match graph.runtime_mut(RouteId(4000)) {
        Some(value) => value,
        None => {
            return Err(SidechainError::RouteNotFound {
                route_id: RouteId(4000),
            });
        }
    };
    let main_in = vec![0.5; 96];
    let sc_in = vec![0.8; 96];
    let mut main_out = vec![0.0; 96];
    let mut sc_out = vec![0.0; 96];
    rt.process_aligned_pair(&main_in, &sc_in, &mut main_out, &mut sc_out)?;
    assert_eq!(rt.fallback_gate.state(), FallbackState::SilentDeleted);
    for sample in &sc_out[32..] {
        assert_eq!(*sample, 0.0);
    }

    rt.fallback_gate.trigger_restore_active();
    assert_eq!(rt.fallback_gate.state(), FallbackState::SilentDeleted);

    let err = graph.set_track_muted(src, false);
    assert_eq!(err, Err(SidechainError::TrackDeleted { track_id: src }));
    Ok(())
}

#[test]
fn non_finite_and_denormal_sanitization_and_strict_mode() -> Result<(), SidechainError> {
    let mut soft = SilentFallbackGate::new(16, FadeCurveKind::Linear, false)?;
    let input = [
        0.25,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        1.0e-35,
        0.5,
    ];
    let mut out = [0.0; 6];
    soft.process_block(&input, &mut out, 0)?;
    assert_eq!(out[0], 0.25);
    assert_eq!(out[1], 0.0);
    assert_eq!(out[2], 0.0);
    assert_eq!(out[3], 0.0);
    assert_eq!(out[4], 0.0);
    assert_eq!(out[5], 0.5);
    let tel = soft.telemetry();
    assert_eq!(tel.non_finite_sanitized_count, 3);
    assert_eq!(tel.denormal_flushed_count, 1);

    let mut strict = SilentFallbackGate::new(16, FadeCurveKind::Linear, true)?;
    let err = strict.process_block(&input, &mut out, 2);
    assert_eq!(
        err,
        Err(SidechainError::NonFiniteSampleDetected {
            channel_index: 2,
            sample_index: 1,
        })
    );
    Ok(())
}

#[test]
fn circular_sidechain_and_mixed_audio_loops_are_blocked_atomically() -> Result<(), SidechainError> {
    let mut graph = SidechainAlignmentGraph::new();
    let a = TrackId(1);
    let b = TrackId(2);
    let c = TrackId(3);
    for (id, name) in [(a, "甲轨"), (b, "乙轨"), (c, "丙轨")] {
        graph.register_track(TrackNodeSpec::new(id, name))?;
        graph.insert_plugin(id, build_plugin(id.0 * 10, 0, LatencyStage::PreFader, 10))?;
        graph.register_bus(SidechainBusConfig::new(
            SidechainBusId(id.0),
            id,
            PluginSlotId(id.0 * 10),
            48_000,
        )?)?;
    }

    let self_err = graph.connect_sidechain(SidechainRouteSpec {
        route_id: RouteId(1),
        source_track: a,
        target_bus: SidechainBusId(1),
        tap_point: SidechainTapPoint::PreFader,
        pre_fader_mute_policy: PreFaderMutePolicy::FollowSourceMute,
        send_gain_linear: 1.0,
        enabled: true,
    });
    assert_eq!(
        self_err,
        Err(SidechainError::SelfSidechainForbidden { track_id: a })
    );

    graph.connect_sidechain(SidechainRouteSpec {
        route_id: RouteId(2),
        source_track: a,
        target_bus: SidechainBusId(2),
        tap_point: SidechainTapPoint::PreFader,
        pre_fader_mute_policy: PreFaderMutePolicy::FollowSourceMute,
        send_gain_linear: 1.0,
        enabled: true,
    })?;
    graph.connect_sidechain(SidechainRouteSpec {
        route_id: RouteId(3),
        source_track: b,
        target_bus: SidechainBusId(3),
        tap_point: SidechainTapPoint::PreFader,
        pre_fader_mute_policy: PreFaderMutePolicy::FollowSourceMute,
        send_gain_linear: 1.0,
        enabled: true,
    })?;

    let cycle_err = graph.connect_sidechain(SidechainRouteSpec {
        route_id: RouteId(4),
        source_track: c,
        target_bus: SidechainBusId(1),
        tap_point: SidechainTapPoint::PreFader,
        pre_fader_mute_policy: PreFaderMutePolicy::FollowSourceMute,
        send_gain_linear: 1.0,
        enabled: true,
    });
    match cycle_err {
        Err(SidechainError::CircularSidechainDetected { cycle }) => {
            assert!(cycle.len() >= 4);
            assert_eq!(cycle.first(), cycle.last());
        }
        other => {
            assert!(matches!(
                other,
                Err(SidechainError::CircularSidechainDetected { .. })
            ));
        }
    }

    let audio_loop_err = graph.add_audio_edge(c, a);
    assert!(matches!(
        audio_loop_err,
        Err(SidechainError::AudioLoopDetected { .. })
    ));

    let audit = graph.audit();
    assert!(audit.cycle_free);
    assert_eq!(audit.route_count, 2);
    Ok(())
}

#[test]
fn delay_line_and_chinese_error_display_and_checksum() -> Result<(), SidechainError> {
    let mut line = SampleDelayLine::new(16)?;
    line.set_delay(4)?;
    let input = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0];
    let mut output = [0.0; 6];
    line.process_block(&input, &mut output)?;
    assert_eq!(output, [0.0, 0.0, 0.0, 0.0, 1.0, 2.0]);

    let sample_err = SidechainError::CircularSidechainDetected {
        cycle: vec![TrackId(1), TrackId(2), TrackId(1)],
    };
    let text = sample_err.to_string();
    assert!(text.contains("环形侧链"));
    assert!(text.contains("轨道#1"));

    let mut graph = SidechainAlignmentGraph::new();
    let before = graph.compute_checksum();
    graph.register_track(TrackNodeSpec::new(TrackId(1), "测试轨"))?;
    let after = graph.compute_checksum();
    assert_ne!(before, after);
    assert_eq!(graph.audit().state_checksum, after);
    Ok(())
}
