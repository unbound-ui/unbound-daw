use super::{
    AntiClickCurve, BypassMode, ClickGuardStatus, LatencyChangePolicy, PluginLatencyTailReport,
    SpecError, SwitchPhase, TailPolicy, Vst3BypassLatencyTailEngine, Vst3BypassSpecConfig,
};

fn base_config() -> Result<Vst3BypassSpecConfig, SpecError> {
    Ok(Vst3BypassSpecConfig {
        sample_rate_hz: 48_000,
        max_block_size: 512,
        channel_count: 2,
        crossfade_samples: 8,
        max_supported_latency_samples: 96_000,
        max_finite_tail_samples: 480_000,
        max_sample_step_delta: 0.5,
        default_curve: AntiClickCurve::EqualPower,
        latency_policy: LatencyChangePolicy::HoldAllocatedSlot,
    })
}

fn base_report(plugin_id: u64, latency: u64, tail: TailPolicy) -> PluginLatencyTailReport {
    PluginLatencyTailReport {
        plugin_id,
        reported_latency_samples: latency,
        tail_policy: tail,
        supports_vst3_bypass_param: true,
        is_transport_playing: true,
        report_timestamp_samples: 100,
    }
}

#[test]
fn config_validation_rejects_invalid_values() -> Result<(), SpecError> {
    let mut cfg = base_config()?;
    cfg.sample_rate_hz = 1_000;
    assert!(matches!(
        cfg.validate(),
        Err(SpecError::InvalidSampleRate {
            sample_rate_hz: 1_000
        })
    ));

    let mut cfg = base_config()?;
    cfg.max_block_size = 0;
    assert!(matches!(
        cfg.validate(),
        Err(SpecError::InvalidBlockSize { max_block_size: 0 })
    ));

    let mut cfg = base_config()?;
    cfg.channel_count = 0;
    assert!(matches!(
        cfg.validate(),
        Err(SpecError::InvalidChannelCount { channel_count: 0 })
    ));

    let mut cfg = base_config()?;
    cfg.crossfade_samples = cfg.max_block_size + 1;
    assert!(matches!(
        cfg.validate(),
        Err(SpecError::InvalidCrossfadeSamples { .. })
    ));

    let mut cfg = base_config()?;
    cfg.max_sample_step_delta = -0.1;
    assert!(matches!(cfg.validate(), Err(SpecError::InvalidStepDelta)));
    Ok(())
}

#[test]
fn hard_bypass_holds_pdc_slot_without_collapsing() -> Result<(), SpecError> {
    let mut engine = Vst3BypassLatencyTailEngine::new(base_config()?)?;
    engine.register_plugin(base_report(1, 256, TailPolicy::NoTail))?;

    let switch = engine.request_bypass_mode(1, BypassMode::HardBypass, true)?;
    assert_eq!(switch.pdc_held_samples, 256);
    assert_eq!(switch.next_mode, BypassMode::HardBypass);
    assert_eq!(switch.click_guard_status, ClickGuardStatus::Clean);
    assert!(switch.zero_sample_offset);
    assert!(engine.verify_pdc_invariance(1)?);
    Ok(())
}

#[test]
fn hard_bypass_falls_back_to_soft_when_param_missing_and_tail_present() -> Result<(), SpecError> {
    let mut engine = Vst3BypassLatencyTailEngine::new(base_config()?)?;
    let mut report = base_report(2, 128, TailPolicy::Finite(2_048));
    report.supports_vst3_bypass_param = false;
    engine.register_plugin(report)?;

    let switch = engine.request_bypass_mode(2, BypassMode::HardBypass, true)?;
    assert_eq!(switch.next_mode, BypassMode::SoftBypass);
    assert_eq!(switch.click_guard_status, ClickGuardStatus::FallbackBypass);
    assert_eq!(switch.tail_samples_scheduled, 2_048);
    assert!(engine.should_keep_plugin_awake(2)?);
    Ok(())
}

#[test]
fn soft_bypass_tail_countdown_sleeps_when_drained() -> Result<(), SpecError> {
    let mut engine = Vst3BypassLatencyTailEngine::new(base_config()?)?;
    engine.register_plugin(base_report(3, 64, TailPolicy::Finite(16)))?;
    engine.request_bypass_mode(3, BypassMode::SoftBypass, true)?;

    let dry = vec![0.0_f32; 16];
    let wet = vec![0.0_f32; 16];
    let mut out = vec![0.0_f32; 16];
    engine.process_block(3, &dry, &wet, &mut out)?;
    assert_eq!(engine.slot(3)?.current_mode, BypassMode::SoftBypass);
    assert_eq!(engine.slot(3)?.switch_phase, SwitchPhase::SteadySoftBypass);

    let remain = engine.advance_tail_countdown(3, 8)?;
    assert_eq!(remain, 8);
    assert!(engine.should_keep_plugin_awake(3)?);

    let remain = engine.advance_tail_countdown(3, 16)?;
    assert_eq!(remain, 0);
    assert!(!engine.should_keep_plugin_awake(3)?);
    Ok(())
}

#[test]
fn infinite_tail_stays_awake_in_soft_bypass() -> Result<(), SpecError> {
    let mut engine = Vst3BypassLatencyTailEngine::new(base_config()?)?;
    engine.register_plugin(base_report(4, 32, TailPolicy::Infinite))?;
    engine.request_bypass_mode(4, BypassMode::SoftBypass, true)?;
    let dry = vec![0.0_f32; 16];
    let wet = vec![0.0_f32; 16];
    let mut out = vec![0.0_f32; 16];
    engine.process_block(4, &dry, &wet, &mut out)?;
    let remain = engine.advance_tail_countdown(4, 100_000)?;
    assert_eq!(remain, u64::MAX);
    assert!(engine.should_keep_plugin_awake(4)?);
    Ok(())
}

#[test]
fn anti_click_clamps_large_step_delta() -> Result<(), SpecError> {
    let mut engine = Vst3BypassLatencyTailEngine::new(base_config()?)?;
    engine.register_plugin(base_report(5, 64, TailPolicy::NoTail))?;

    let dry = vec![0.0_f32; 4];
    let wet = vec![1.0_f32; 4];
    let mut out = vec![0.0_f32; 4];
    let (status, peak_delta) = engine.process_block(5, &dry, &wet, &mut out)?;
    assert_eq!(status, ClickGuardStatus::ClampedStep);
    assert!((peak_delta - 0.5).abs() < 1e-6);
    assert!((out[0] - 0.5).abs() < 1e-6);
    assert!((out[2] - 1.0).abs() < 1e-6);
    Ok(())
}

#[test]
fn crossfade_curves_satisfy_endpoints() -> Result<(), SpecError> {
    for curve in [
        AntiClickCurve::Linear,
        AntiClickCurve::EqualPower,
        AntiClickCurve::RaisedCosine,
    ] {
        let (d0, w0) = Vst3BypassLatencyTailEngine::compute_crossfade_gains(curve, 0, 8)?;
        let (d1, w1) = Vst3BypassLatencyTailEngine::compute_crossfade_gains(curve, 8, 8)?;
        assert!((d0 - 1.0).abs() < 1e-5);
        assert!(w0.abs() < 1e-5);
        assert!(d1.abs() < 1e-5);
        assert!((w1 - 1.0).abs() < 1e-5);
    }
    let (dm, wm) =
        Vst3BypassLatencyTailEngine::compute_crossfade_gains(AntiClickCurve::EqualPower, 4, 8)?;
    let energy = dm * dm + wm * wm;
    assert!((energy - 1.0).abs() < 1e-5);
    Ok(())
}

#[test]
fn deferred_latency_realign_applies_only_after_stop() -> Result<(), SpecError> {
    let mut engine = Vst3BypassLatencyTailEngine::new(base_config()?)?;
    engine.register_plugin(base_report(10, 128, TailPolicy::NoTail))?;

    let mut updated = base_report(10, 512, TailPolicy::NoTail);
    updated.report_timestamp_samples = 200;
    updated.is_transport_playing = true;
    engine.update_report(updated)?;

    assert_eq!(engine.slot(10)?.allocated_pdc_samples, 128);
    assert_eq!(engine.slot(10)?.pending_latency_samples, Some(512));
    assert!(matches!(
        engine.apply_pending_realign_on_stop(10),
        Err(SpecError::NotStoppedForRealign { plugin_id: 10 })
    ));

    let mut stopped = base_report(10, 512, TailPolicy::NoTail);
    stopped.report_timestamp_samples = 300;
    stopped.is_transport_playing = false;
    engine.update_report(stopped)?;
    assert_eq!(engine.slot(10)?.allocated_pdc_samples, 512);
    assert_eq!(engine.slot(10)?.pending_latency_samples, None);
    Ok(())
}

#[test]
fn timestamp_regression_is_rejected() -> Result<(), SpecError> {
    let mut engine = Vst3BypassLatencyTailEngine::new(base_config()?)?;
    engine.register_plugin(base_report(11, 64, TailPolicy::NoTail))?;

    let mut regressed = base_report(11, 64, TailPolicy::NoTail);
    regressed.report_timestamp_samples = 50;
    assert!(matches!(
        engine.update_report(regressed),
        Err(SpecError::TimestampRegression {
            previous: 100,
            incoming: 50
        })
    ));
    Ok(())
}

#[test]
fn bus_alignment_summary_computes_added_delay_and_counts() -> Result<(), SpecError> {
    let mut engine = Vst3BypassLatencyTailEngine::new(base_config()?)?;
    engine.register_plugin(base_report(20, 100, TailPolicy::Finite(500)))?;
    engine.register_plugin(base_report(21, 400, TailPolicy::NoTail))?;
    engine.request_bypass_mode(20, BypassMode::HardBypass, true)?;

    let dry = vec![0.0_f32; 16];
    let wet = vec![0.0_f32; 16];
    let mut out = vec![0.0_f32; 16];
    engine.process_block(20, &dry, &wet, &mut out)?;

    let summary = engine.bus_alignment_summary();
    assert_eq!(summary.bus_total_pdc_samples, 400);
    assert_eq!(summary.per_slot_added_delay.get(&20).copied(), Some(300));
    assert_eq!(summary.per_slot_added_delay.get(&21).copied(), Some(0));
    assert_eq!(summary.max_tail_samples, 500);
    assert!(!summary.has_infinite_tail);
    assert_eq!(summary.active_slot_count, 1);
    assert_eq!(summary.hard_bypass_slot_count, 1);
    assert_eq!(summary.soft_bypass_slot_count, 0);
    Ok(())
}

#[test]
fn error_messages_are_simplified_chinese() -> Result<(), SpecError> {
    let err = SpecError::PluginNotFound { plugin_id: 99 };
    let msg = err.to_string();
    assert!(msg.contains("未找到指定插件实例"));
    let err2 = SpecError::NonFiniteSampleDetected;
    assert!(err2.to_string().contains("非有限浮点采样值"));
    Ok(())
}
