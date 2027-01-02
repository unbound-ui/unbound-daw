use super::*;
use std::collections::BTreeMap;

#[test]
fn positive_drift_converges_and_locks() -> Result<(), String> {
    let config = ClockDriftResamplerConfig::default_48k();
    let mut channel =
        DeviceClockResamplerChannel::new(String::from("usb-mic-in"), ClockRole::SlaveInput, config)
            .map_err(|e| e.to_string())?;

    let master_frames = 512.0;
    let drift_ppm = 180.0;
    let device_frames = master_frames * (1.0 + drift_ppm / 1_000_000.0);
    let dt_sec = master_frames / 48_000.0;

    let mut last = None;
    for _ in 0..400 {
        let step = channel
            .step_cycle(master_frames, device_frames, dt_sec)
            .map_err(|e| e.to_string())?;
        last = Some(step);
    }

    let final_step = match last {
        Some(v) => v,
        None => return Err(String::from("未产生任何周期遥测结果")),
    };

    assert_eq!(final_step.state, ClockLockState::Locked);
    assert!((final_step.estimated_drift_ppm - drift_ppm).abs() < 0.5);
    assert!((final_step.smoothed_ppm - drift_ppm).abs() < 2.0);
    assert!(final_step.fill_error_frames.abs() < 2.0);
    assert_eq!(channel.reset_count(), 0);
    Ok(())
}

#[test]
fn negative_drift_converges_for_slave_output() -> Result<(), String> {
    let config = ClockDriftResamplerConfig::default_48k();
    let mut channel =
        DeviceClockResamplerChannel::new(String::from("dac-out"), ClockRole::SlaveOutput, config)
            .map_err(|e| e.to_string())?;

    let master_frames = 512.0;
    let drift_ppm = -220.0;
    let device_frames = master_frames * (1.0 + drift_ppm / 1_000_000.0);
    let dt_sec = master_frames / 48_000.0;

    let mut last = None;
    for _ in 0..400 {
        let step = channel
            .step_cycle(master_frames, device_frames, dt_sec)
            .map_err(|e| e.to_string())?;
        last = Some(step);
    }

    let final_step = match last {
        Some(v) => v,
        None => return Err(String::from("未产生任何周期遥测结果")),
    };

    assert_eq!(final_step.state, ClockLockState::Locked);
    assert!((final_step.estimated_drift_ppm - drift_ppm).abs() < 0.5);
    assert!((final_step.smoothed_ppm - drift_ppm).abs() < 2.0);
    assert!(final_step.fill_error_frames.abs() < 2.0);
    Ok(())
}

#[test]
fn extreme_drift_clamps_ratio_and_engages_anti_windup() -> Result<(), String> {
    let mut config = ClockDriftResamplerConfig::default_48k();
    config.buffer.capacity_frames = 8192;
    config.buffer.target_fill_frames = 4096.0;
    config.buffer.underrun_threshold_frames = 256.0;
    config.buffer.overflow_threshold_frames = 7936.0;

    let mut channel = DeviceClockResamplerChannel::new(
        String::from("extreme-clock-in"),
        ClockRole::SlaveInput,
        config,
    )
    .map_err(|e| e.to_string())?;

    let master_frames = 512.0;
    let extreme_drift_ppm = 1200.0;
    let device_frames = master_frames * (1.0 + extreme_drift_ppm / 1_000_000.0);
    let dt_sec = master_frames / 48_000.0;

    let mut saw_saturated = false;
    let mut saw_anti_windup = false;

    for _ in 0..80 {
        let step = channel
            .step_cycle(master_frames, device_frames, dt_sec)
            .map_err(|e| e.to_string())?;
        assert!(step.smoothed_ppm <= 500.0 + 1e-9);
        assert!(step.smoothed_ppm >= -500.0 - 1e-9);
        assert!(step.resample_ratio <= 1.0005 + 1e-12);
        assert!(step.resample_ratio >= 0.9995 - 1e-12);
        if step.saturated {
            saw_saturated = true;
        }
        if step.anti_windup_engaged {
            saw_anti_windup = true;
        }
    }

    assert!(saw_saturated);
    assert!(saw_anti_windup);
    assert!(channel.servo().windup_clamp_events() > 0);
    assert!(channel.servo().integral_ppm().abs() <= 500.0);
    Ok(())
}

#[test]
fn overflow_and_underrun_trigger_emergency_reset_and_recover() -> Result<(), String> {
    let config = ClockDriftResamplerConfig::default_48k();
    let target_fill = config.buffer.target_fill_frames;
    let mut channel = DeviceClockResamplerChannel::new(
        String::from("fault-prone-in"),
        ClockRole::SlaveInput,
        config,
    )
    .map_err(|e| e.to_string())?;

    let dt_sec = 512.0 / 48_000.0;
    channel.inject_buffer_fill_frames(1950.0);
    let overflow_step = channel
        .step_cycle(512.0, 512.0, dt_sec)
        .map_err(|e| e.to_string())?;
    assert_eq!(overflow_step.state, ClockLockState::EmergencyReset);
    assert_eq!(
        overflow_step.reset_triggered,
        Some(ResetReason::BufferOverflow)
    );
    assert!((channel.buffer_fill_frames() - target_fill).abs() < 1e-9);
    assert_eq!(channel.overflow_count(), 1);
    assert_eq!(channel.reset_count(), 1);

    channel.inject_buffer_fill_frames(64.0);
    let underrun_step = channel
        .step_cycle(512.0, 512.0, dt_sec)
        .map_err(|e| e.to_string())?;
    assert_eq!(underrun_step.state, ClockLockState::EmergencyReset);
    assert_eq!(
        underrun_step.reset_triggered,
        Some(ResetReason::BufferUnderrun)
    );
    assert_eq!(channel.underrun_count(), 1);
    assert_eq!(channel.reset_count(), 2);

    for _ in 0..40 {
        let _ = channel
            .step_cycle(512.0, 512.0, dt_sec)
            .map_err(|e| e.to_string())?;
    }
    assert_eq!(channel.state(), ClockLockState::Locked);
    Ok(())
}

#[test]
fn cubic_hermite_and_lagrange4_interpolators_preserve_polynomial_precision() -> Result<(), String> {
    let linear_input: Vec<f64> = (0..32).map(|i| 2.5 * (i as f64) - 1.25).collect();

    let mut hermite = FractionalDelayInterpolator::new(InterpolationKernel::CubicHermite);
    let out_h = hermite
        .process_block(&linear_input, 1.00025, 16)
        .map_err(|e| e.to_string())?;
    assert_eq!(out_h.len(), 16);

    let mut lagrange = FractionalDelayInterpolator::new(InterpolationKernel::Lagrange4);
    let out_l = lagrange
        .process_block(&linear_input, 1.00025, 16)
        .map_err(|e| e.to_string())?;
    assert_eq!(out_l.len(), 16);

    for idx in 0..16 {
        let pos = 1.0 + (idx as f64) * 1.00025;
        let ideal = 2.5 * pos - 1.25;
        assert!((out_h[idx] - ideal).abs() < 1e-9);
        assert!((out_l[idx] - ideal).abs() < 1e-9);
    }

    let cubic_window = [-1.0, 0.0, 1.0, 8.0];
    let exact_at_half = 0.125;
    let lagrange_half = FractionalDelayInterpolator::eval_four_point(
        InterpolationKernel::Lagrange4,
        cubic_window,
        0.5,
    );
    assert!((lagrange_half - exact_at_half).abs() < 1e-12);
    Ok(())
}

#[test]
fn aggregate_coordinator_tracks_multiple_independent_devices() -> Result<(), String> {
    let mut coordinator = AggregateClockCoordinator::new();
    coordinator
        .register_device(
            String::from("core-master"),
            ClockRole::Master,
            ClockDriftResamplerConfig::default_48k(),
        )
        .map_err(|e| e.to_string())?;
    coordinator
        .register_device(
            String::from("adat-in"),
            ClockRole::SlaveInput,
            ClockDriftResamplerConfig::default_48k(),
        )
        .map_err(|e| e.to_string())?;
    coordinator
        .register_device(
            String::from("spdif-out"),
            ClockRole::SlaveOutput,
            ClockDriftResamplerConfig::default_48k(),
        )
        .map_err(|e| e.to_string())?;

    let master_frames = 512.0;
    let dt_sec = master_frames / 48_000.0;
    let mut counts = BTreeMap::new();
    counts.insert(String::from("core-master"), master_frames);
    counts.insert(
        String::from("adat-in"),
        master_frames * (1.0 + 120.0 / 1_000_000.0),
    );
    counts.insert(
        String::from("spdif-out"),
        master_frames * (1.0 - 95.0 / 1_000_000.0),
    );

    for _ in 0..400 {
        let _ = coordinator
            .step_all(master_frames, &counts, dt_sec)
            .map_err(|e| e.to_string())?;
    }

    let snap = coordinator.snapshot().map_err(|e| e.to_string())?;
    assert_eq!(snap.master_device_id, "core-master");
    assert!(snap.locked_devices.contains("core-master"));
    assert!(snap.locked_devices.contains("adat-in"));
    assert!(snap.locked_devices.contains("spdif-out"));
    assert!(snap.reset_devices.is_empty());

    let in_ratio = match snap.device_ratios.get("adat-in") {
        Some(v) => *v,
        None => return Err(String::from("缺少输入从设备重采样比值")),
    };
    let out_ratio = match snap.device_ratios.get("spdif-out") {
        Some(v) => *v,
        None => return Err(String::from("缺少输出从设备重采样比值")),
    };
    assert!((in_ratio - 1.00012).abs() < 5e-6);
    assert!((out_ratio - 0.999905).abs() < 5e-6);
    Ok(())
}

#[test]
fn slew_rate_limiter_prevents_abrupt_ratio_jumps() -> Result<(), String> {
    let mut config = ClockDriftResamplerConfig::default_48k();
    config.max_slew_ppm_per_sec = 200.0;
    config.ratio_smooth_alpha = 1.0;

    let mut channel =
        DeviceClockResamplerChannel::new(String::from("smooth-in"), ClockRole::SlaveInput, config)
            .map_err(|e| e.to_string())?;

    let dt_sec = 0.01;
    let step = channel
        .step_cycle(480.0, 480.0 * 1.0004, dt_sec)
        .map_err(|e| e.to_string())?;
    assert!(step.smoothed_ppm <= 2.0 + 1e-9);
    assert!(step.smoothed_ppm > 0.0);
    Ok(())
}

#[test]
fn invalid_configurations_return_chinese_errors() {
    let mut bad_rate = ClockDriftResamplerConfig::default_48k();
    bad_rate.nominal_sample_rate_hz = 0.0;
    let err_rate = match bad_rate.validate() {
        Err(e) => e.to_string(),
        Ok(()) => String::new(),
    };
    assert!(err_rate.contains("采样率非法"));

    let mut bad_clamp = ClockDriftResamplerConfig::default_48k();
    bad_clamp.max_ratio_ppm = 750.0;
    let err_clamp = match bad_clamp.validate() {
        Err(e) => e.to_string(),
        Ok(()) => String::new(),
    };
    assert!(err_clamp.contains("重采样率钳位上限非法"));

    let mut bad_watermarks = ClockDriftResamplerConfig::default_48k();
    bad_watermarks.buffer.underrun_threshold_frames = 1500.0;
    bad_watermarks.buffer.target_fill_frames = 1024.0;
    let err_wm = match bad_watermarks.validate() {
        Err(e) => e.to_string(),
        Ok(()) => String::new(),
    };
    assert!(err_wm.contains("缓冲水位阈值非法"));

    let mut bad_pi = ClockDriftResamplerConfig::default_48k();
    bad_pi.servo.kp_ppm_per_frame = -1.0;
    let err_pi = match bad_pi.validate() {
        Err(e) => e.to_string(),
        Ok(()) => String::new(),
    };
    assert!(err_pi.contains("比例积分伺服参数非法"));

    let mut coord = AggregateClockCoordinator::new();
    let err_no_master = match coord.snapshot() {
        Err(e) => e.to_string(),
        Ok(_) => String::new(),
    };
    assert!(err_no_master.contains("缺少主时钟"));

    let _ = coord.register_device(
        String::from("m1"),
        ClockRole::Master,
        ClockDriftResamplerConfig::default_48k(),
    );
    let err_two_masters = match coord.register_device(
        String::from("m2"),
        ClockRole::Master,
        ClockDriftResamplerConfig::default_48k(),
    ) {
        Err(e) => e.to_string(),
        Ok(()) => String::new(),
    };
    assert!(err_two_masters.contains("仅允许一个主时钟"));
}
