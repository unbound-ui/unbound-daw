use std::collections::BTreeSet;

use super::{
    BridgeTransportMode, ChannelBufferLayout, LatencyGrade, LatencyHintMode, OutputLatencyInputs,
    OverflowPolicy, RingBridgeConfig, RingBridgeHealth, RingBridgeSimulator, WorkletProfile,
    WorkletProfileRegistry, WorkletQuantumConfig, WorkletSpecError, estimate_output_latency,
    max_channel_count, max_ring_quantums, max_sample_rate_hz, min_ring_quantums,
    min_sample_rate_hz, plan_host_quantum_cadence, render_quantum_frames,
};

fn assert_approx(actual: f64, target: f64, eps: f64) {
    let diff = (actual - target).abs();
    assert!(
        diff <= eps,
        "actual={} target={} diff={} eps={}",
        actual,
        target,
        diff,
        eps
    );
}

#[test]
fn quantum_config_validates_fixed_128_frames_and_layout_metrics() -> Result<(), String> {
    assert_eq!(render_quantum_frames(), 128);
    assert_eq!(min_sample_rate_hz(), 8_000);
    assert_eq!(max_sample_rate_hz(), 384_000);
    assert_eq!(max_channel_count(), 32);
    assert_eq!(min_ring_quantums(), 4);
    assert_eq!(max_ring_quantums(), 1024);

    let stereo = WorkletQuantumConfig::standard_stereo(48_000).map_err(|e| e.to_string())?;
    assert_approx(
        stereo.quantum_duration_ms(),
        128.0 * 1000.0 / 48_000.0,
        1e-6,
    );
    assert_approx(stereo.quantum_duration_us(), 2_666.666667, 1e-3);
    assert_approx(stereo.safe_render_budget_us(), 2_666.666667 * 0.70, 1e-2);
    assert_eq!(stereo.quantum_bytes(), 1024);
    assert_eq!(stereo.channel_stride_bytes(), 512);

    let interleaved =
        WorkletQuantumConfig::new(128, 96_000, 4, ChannelBufferLayout::InterleavedF32, 0.50)
            .map_err(|e| e.to_string())?;
    assert_eq!(interleaved.quantum_bytes(), 2048);
    assert_eq!(interleaved.channel_stride_bytes(), 16);

    let bad_quantum =
        WorkletQuantumConfig::new(256, 48_000, 2, ChannelBufferLayout::PlanarF32, 0.70);
    assert_eq!(
        bad_quantum,
        Err(WorkletSpecError::InvalidQuantumFrames {
            actual: 256,
            required: 128
        })
    );
    if let Err(err) = bad_quantum {
        assert_eq!(err.code(), "WORKLET_QUANTUM_INVALID");
        assert!(err.to_string().contains("渲染量子帧数无效"));
    }

    let bad_sr = WorkletQuantumConfig::standard_stereo(4_000);
    assert_eq!(
        bad_sr,
        Err(WorkletSpecError::InvalidSampleRate {
            sample_rate_hz: 4_000
        })
    );

    let bad_ch = WorkletQuantumConfig::new(128, 48_000, 64, ChannelBufferLayout::PlanarF32, 0.70);
    assert_eq!(
        bad_ch,
        Err(WorkletSpecError::InvalidChannelCount { channel_count: 64 })
    );

    let bad_budget =
        WorkletQuantumConfig::new(128, 48_000, 2, ChannelBufferLayout::PlanarF32, f64::NAN);
    assert!(bad_budget.is_err());
    Ok(())
}

#[test]
fn host_quantum_cadence_detects_exact_and_non_aligned_blocks() -> Result<(), String> {
    let cfg = WorkletQuantumConfig::standard_stereo(48_000).map_err(|e| e.to_string())?;

    let exact_256 = plan_host_quantum_cadence(&cfg, 256).map_err(|e| e.to_string())?;
    assert!(exact_256.exact_multiple);
    assert_eq!(exact_256.gcd_frames, 128);
    assert_eq!(exact_256.lcm_frames, 256);
    assert_eq!(exact_256.quantums_per_lcm_cycle, 2);
    assert_eq!(exact_256.host_blocks_per_lcm_cycle, 1);
    assert_eq!(exact_256.alignment_jitter_frames, 0);

    let sub_64 = plan_host_quantum_cadence(&cfg, 64).map_err(|e| e.to_string())?;
    assert!(sub_64.exact_multiple);
    assert_eq!(sub_64.gcd_frames, 64);
    assert_eq!(sub_64.lcm_frames, 128);
    assert_eq!(sub_64.host_blocks_per_lcm_cycle, 2);
    assert_eq!(sub_64.alignment_jitter_frames, 0);

    let odd_192 = plan_host_quantum_cadence(&cfg, 192).map_err(|e| e.to_string())?;
    assert!(!odd_192.exact_multiple);
    assert_eq!(odd_192.gcd_frames, 64);
    assert_eq!(odd_192.lcm_frames, 384);
    assert_eq!(odd_192.quantums_per_lcm_cycle, 3);
    assert_eq!(odd_192.host_blocks_per_lcm_cycle, 2);
    assert_eq!(odd_192.alignment_jitter_frames, 64);
    assert_approx(odd_192.alignment_jitter_ms, 64.0 * 1000.0 / 48_000.0, 1e-6);

    let zero_err = plan_host_quantum_cadence(&cfg, 0);
    assert_eq!(
        zero_err,
        Err(WorkletSpecError::InvalidHostBlockFrames {
            host_block_frames: 0
        })
    );
    Ok(())
}

#[test]
fn ring_bridge_config_enforces_coi_capacity_and_watermarks() -> Result<(), String> {
    let default_cfg = RingBridgeConfig::lock_free_default(8).map_err(|e| e.to_string())?;
    assert_eq!(default_cfg.capacity_frames, 1024);
    assert_eq!(default_cfg.capacity_quantums(), 8);
    assert_eq!(default_cfg.target_fill_frames, 512);

    let mut no_coi = default_cfg.clone();
    no_coi.cross_origin_isolated = false;
    assert_eq!(
        no_coi.validate(),
        Err(WorkletSpecError::CrossOriginIsolationRequired)
    );

    let mut non_pow2 = default_cfg.clone();
    non_pow2.capacity_frames = 768;
    non_pow2.high_watermark_frames = 640;
    assert!(non_pow2.validate().is_err());
    non_pow2.require_power_of_two = false;
    non_pow2.validate().map_err(|e| e.to_string())?;

    let mut bad_watermarks = default_cfg;
    bad_watermarks.low_watermark_frames = 640;
    bad_watermarks.target_fill_frames = 512;
    assert!(bad_watermarks.validate().is_err());
    Ok(())
}

#[test]
fn ring_bridge_simulator_handles_priming_steady_pull_and_underrun_recovery() -> Result<(), String> {
    let cfg = RingBridgeConfig::lock_free_default(8).map_err(|e| e.to_string())?;
    let mut sim = RingBridgeSimulator::new(cfg).map_err(|e| e.to_string())?;
    assert_eq!(sim.health(), RingBridgeHealth::Priming);
    assert!(!sim.is_primed());

    let p0 = sim.pull_worklet_quantum();
    assert!(p0.concealed_silence);
    assert_eq!(sim.metrics().underrun_count, 0);
    assert_eq!(sim.metrics().concealed_quantums, 1);

    let push1 = sim.push_from_main(256).map_err(|e| e.to_string())?;
    assert!(!push1.primed);
    assert_eq!(push1.buffered_frames, 256);

    let push2 = sim.push_from_main(256).map_err(|e| e.to_string())?;
    assert!(push2.primed);
    assert_eq!(push2.buffered_frames, 512);
    assert_eq!(sim.health(), RingBridgeHealth::Healthy);

    for _ in 0..4 {
        let pulled = sim.pull_worklet_quantum();
        assert!(!pulled.concealed_silence);
        assert_eq!(pulled.rendered_frames, 128);
    }
    assert_eq!(sim.buffered_frames(), 0);
    assert_eq!(sim.health(), RingBridgeHealth::LowWatermark);

    let underrun_pull = sim.pull_worklet_quantum();
    assert!(underrun_pull.concealed_silence);
    assert!(!underrun_pull.primed);
    assert_eq!(underrun_pull.health, RingBridgeHealth::UnderrunActive);
    assert_eq!(sim.metrics().underrun_count, 1);

    sim.reset();
    assert_eq!(sim.buffered_frames(), 0);
    assert_eq!(sim.metrics().total_pulled_quantums, 0);
    Ok(())
}

#[test]
fn ring_bridge_simulator_enforces_all_overflow_policies() -> Result<(), String> {
    let reject_cfg = RingBridgeConfig::lock_free_default(4).map_err(|e| e.to_string())?;
    let mut reject_sim = RingBridgeSimulator::new(reject_cfg).map_err(|e| e.to_string())?;
    reject_sim.push_from_main(384).map_err(|e| e.to_string())?;
    let reject_res = reject_sim.push_from_main(256);
    assert_eq!(
        reject_res,
        Err(WorkletSpecError::RingOverflowRejected {
            requested_frames: 256,
            free_frames: 128
        })
    );
    assert_eq!(reject_sim.health(), RingBridgeHealth::OverrunActive);
    assert_eq!(reject_sim.metrics().overrun_count, 1);

    let mut partial_cfg = RingBridgeConfig::lock_free_default(4).map_err(|e| e.to_string())?;
    partial_cfg.overflow_policy = OverflowPolicy::PartialWrite;
    let mut partial_sim = RingBridgeSimulator::new(partial_cfg).map_err(|e| e.to_string())?;
    partial_sim.push_from_main(384).map_err(|e| e.to_string())?;
    let partial_out = partial_sim.push_from_main(256).map_err(|e| e.to_string())?;
    assert_eq!(partial_out.written_frames, 128);
    assert_eq!(partial_out.dropped_frames, 128);
    assert_eq!(partial_out.buffered_frames, 512);

    let mut evict_cfg = RingBridgeConfig::lock_free_default(4).map_err(|e| e.to_string())?;
    evict_cfg.overflow_policy = OverflowPolicy::DropOldestQuantum;
    let mut evict_sim = RingBridgeSimulator::new(evict_cfg).map_err(|e| e.to_string())?;
    evict_sim.push_from_main(384).map_err(|e| e.to_string())?;
    let evict_out = evict_sim.push_from_main(256).map_err(|e| e.to_string())?;
    assert_eq!(evict_out.evicted_old_frames, 128);
    assert_eq!(evict_out.written_frames, 256);
    assert_eq!(evict_out.dropped_frames, 0);
    assert_eq!(evict_out.buffered_frames, 512);

    let zero_push = evict_sim.push_from_main(0);
    assert_eq!(
        zero_push,
        Err(WorkletSpecError::InvalidTransferFrames { frames: 0 })
    );
    Ok(())
}

#[test]
fn output_latency_estimator_computes_direct_and_fallback_breakdowns() -> Result<(), String> {
    let quantum = WorkletQuantumConfig::standard_stereo(48_000).map_err(|e| e.to_string())?;
    let bridge = RingBridgeConfig::lock_free_default(4).map_err(|e| e.to_string())?;

    let direct_inputs = OutputLatencyInputs {
        hint: LatencyHintMode::Interactive,
        base_latency_seconds: Some(0.005),
        output_latency_seconds: Some(0.008),
        fallback_hardware_output_ms: 12.0,
        input_capture_latency_ms: Some(4.5),
    };
    let direct =
        estimate_output_latency(&quantum, &bridge, &direct_inputs).map_err(|e| e.to_string())?;
    assert!(!direct.base_latency_estimated);
    assert!(!direct.output_latency_estimated);
    assert_approx(direct.quantum_latency_ms, 2.666667, 1e-4);
    assert_approx(direct.ring_bridge_latency_ms, 5.333333, 1e-4);
    assert_approx(direct.transport_hop_latency_ms, 0.0, 1e-9);
    assert_approx(direct.base_latency_ms, 5.0, 1e-6);
    assert_approx(direct.hardware_output_latency_ms, 8.0, 1e-6);
    assert_approx(direct.total_output_latency_ms, 21.0, 1e-4);
    assert_eq!(direct.total_output_latency_frames, 1008);
    assert_eq!(direct.grade, LatencyGrade::Balanced);
    if let Some(rt) = direct.roundtrip_estimate_ms {
        assert_approx(rt, 25.5, 1e-4);
    } else {
        return Err("缺少往返延迟估算".to_string());
    }

    let fallback_bridge = RingBridgeConfig {
        transport: BridgeTransportMode::MessagePortChunked,
        cross_origin_isolated: false,
        capacity_frames: 1024,
        require_power_of_two: true,
        low_watermark_frames: 128,
        target_fill_frames: 512,
        high_watermark_frames: 896,
        overflow_policy: OverflowPolicy::PartialWrite,
        reprime_on_underrun: true,
        message_port_hop_ms: 2.0,
    };
    let fallback_inputs = OutputLatencyInputs {
        hint: LatencyHintMode::Playback,
        base_latency_seconds: None,
        output_latency_seconds: Some(0.0),
        fallback_hardware_output_ms: 15.0,
        input_capture_latency_ms: None,
    };
    let fallback = estimate_output_latency(&quantum, &fallback_bridge, &fallback_inputs)
        .map_err(|e| e.to_string())?;
    assert!(fallback.base_latency_estimated);
    assert!(fallback.output_latency_estimated);
    assert_approx(fallback.transport_hop_latency_ms, 2.0, 1e-6);
    assert_approx(fallback.hardware_output_latency_ms, 15.0, 1e-6);
    assert_eq!(fallback.grade, LatencyGrade::High);

    let bad_inputs = OutputLatencyInputs {
        hint: LatencyHintMode::ExactSeconds(-0.1),
        base_latency_seconds: None,
        output_latency_seconds: None,
        fallback_hardware_output_ms: 10.0,
        input_capture_latency_ms: None,
    };
    assert!(estimate_output_latency(&quantum, &bridge, &bad_inputs).is_err());
    Ok(())
}

#[test]
fn profile_registry_evaluates_tags_and_selects_lowest_latency_profile() -> Result<(), String> {
    let mut registry = WorkletProfileRegistry::new();
    assert!(registry.is_empty());

    let q48 = WorkletQuantumConfig::standard_stereo(48_000).map_err(|e| e.to_string())?;
    let low_bridge = RingBridgeConfig::lock_free_default(4).map_err(|e| e.to_string())?;
    let safe_bridge = RingBridgeConfig::lock_free_default(16).map_err(|e| e.to_string())?;

    let mut low_tags = BTreeSet::new();
    low_tags.insert("live".to_string());
    low_tags.insert("sab".to_string());

    let mut safe_tags = BTreeSet::new();
    safe_tags.insert("mix".to_string());
    safe_tags.insert("sab".to_string());

    let low_profile = WorkletProfile {
        quantum: q48.clone(),
        bridge: low_bridge,
        latency_inputs: OutputLatencyInputs {
            hint: LatencyHintMode::Interactive,
            base_latency_seconds: Some(0.002),
            output_latency_seconds: Some(0.003),
            fallback_hardware_output_ms: 8.0,
            input_capture_latency_ms: None,
        },
        tags: low_tags,
    };
    let safe_profile = WorkletProfile {
        quantum: q48,
        bridge: safe_bridge,
        latency_inputs: OutputLatencyInputs {
            hint: LatencyHintMode::Balanced,
            base_latency_seconds: Some(0.010),
            output_latency_seconds: Some(0.012),
            fallback_hardware_output_ms: 12.0,
            input_capture_latency_ms: None,
        },
        tags: safe_tags,
    };

    registry
        .register("live_48k", low_profile.clone())
        .map_err(|e| e.to_string())?;
    registry
        .register("mix_48k", safe_profile)
        .map_err(|e| e.to_string())?;
    assert_eq!(registry.len(), 2);

    assert_eq!(
        registry.register("   ", low_profile.clone()),
        Err(WorkletSpecError::EmptyProfileName)
    );
    assert_eq!(
        registry.register("live_48k", low_profile),
        Err(WorkletSpecError::DuplicateProfileName {
            name: "live_48k".to_string()
        })
    );
    assert!(registry.get("missing").is_err());

    let sab_names = registry.names_with_tag("sab");
    assert_eq!(sab_names.len(), 2);
    assert!(sab_names.contains("live_48k"));
    assert!(sab_names.contains("mix_48k"));

    let best = registry
        .lowest_latency_profile()
        .map_err(|e| e.to_string())?;
    if let Some((name, breakdown)) = best {
        assert_eq!(name, "live_48k");
        assert!(breakdown.total_output_latency_ms < 20.0);
        assert_eq!(breakdown.grade, LatencyGrade::Interactive);
    } else {
        return Err("缺少最优配置档案".to_string());
    }
    Ok(())
}
