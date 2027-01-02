use super::{
    ChannelPressureEvent, DeadzoneConfig, ModRoute, ModTarget, MonoAftertouchError,
    MonoAftertouchProcessor, SmoothingConfig, validate_channel, validate_deadzone, validate_depth,
    validate_pressure, validate_sample_rate, validate_time_constant_ms,
};

fn build_default_processor(
    smoothing: SmoothingConfig,
    deadzone: DeadzoneConfig,
) -> Result<MonoAftertouchProcessor, MonoAftertouchError> {
    let routes = vec![
        ModRoute::new(0, ModTarget::FilterCutoff, 0.8, false)?,
        ModRoute::new(0, ModTarget::VibratoDepth, -0.5, true)?,
        ModRoute::new(15, ModTarget::VolumeTremolo, 1.0, false)?,
    ];
    MonoAftertouchProcessor::new(smoothing, deadzone, routes)
}

#[test]
fn validates_channel_and_pressure_bounds() {
    assert_eq!(validate_channel(0), Ok(0));
    assert_eq!(validate_channel(15), Ok(15));
    assert_eq!(
        validate_channel(16),
        Err(MonoAftertouchError::InvalidChannel { channel: 16 })
    );
    assert_eq!(validate_pressure(0), Ok(0));
    assert_eq!(validate_pressure(127), Ok(127));
    assert_eq!(
        validate_pressure(128),
        Err(MonoAftertouchError::InvalidPressure { value: 128 })
    );
}

#[test]
fn error_messages_are_simplified_chinese() {
    let err = MonoAftertouchError::InvalidChannel { channel: 20 };
    assert!(err.to_string().contains("通道编号"));
    let err_p = MonoAftertouchError::InvalidPressure { value: 130 };
    assert!(err_p.to_string().contains("压力值"));
    let err_d = MonoAftertouchError::InvalidDepth;
    assert!(err_d.to_string().contains("调制深度"));
    let err_t = MonoAftertouchError::EmptyRouteTable;
    assert!(err_t.to_string().contains("路由表"));
}

#[test]
fn smoothing_config_validation_and_coefficient() {
    assert_eq!(
        validate_sample_rate(0),
        Err(MonoAftertouchError::InvalidSampleRate { sample_rate_hz: 0 })
    );
    assert_eq!(
        validate_time_constant_ms(-1.0),
        Err(MonoAftertouchError::InvalidTimeConstant)
    );
    assert_eq!(
        validate_time_constant_ms(f64::NAN),
        Err(MonoAftertouchError::InvalidTimeConstant)
    );
    assert_eq!(
        validate_time_constant_ms(10_001.0),
        Err(MonoAftertouchError::InvalidTimeConstant)
    );

    let instant = SmoothingConfig::new(48_000, 0.0);
    assert!(matches!(instant, Ok(cfg) if (cfg.coefficient() - 1.0).abs() < 1e-12));

    let smooth = SmoothingConfig::new(48_000, 10.0);
    assert!(matches!(smooth, Ok(cfg) if cfg.coefficient() > 0.0 && cfg.coefficient() < 0.01));
}

#[test]
fn deadzone_suppresses_low_values_and_remaps_active_range() {
    assert_eq!(
        validate_deadzone(127),
        Err(MonoAftertouchError::InvalidDeadzone { threshold: 127 })
    );
    assert_eq!(
        DeadzoneConfig::new(20, 20),
        Err(MonoAftertouchError::InvalidMaxOutput {
            threshold: 20,
            max_output: 20,
        })
    );
    assert_eq!(
        DeadzoneConfig::new(20, 128),
        Err(MonoAftertouchError::InvalidMaxOutput {
            threshold: 20,
            max_output: 128,
        })
    );

    let dz = match DeadzoneConfig::new(27, 127) {
        Ok(cfg) => cfg,
        Err(err) => {
            assert!(false, "意外的死区配置错误：{err}");
            return;
        }
    };
    assert_eq!(dz.apply(0), Ok(0.0));
    assert_eq!(dz.apply(27), Ok(0.0));
    assert_eq!(dz.apply(77), Ok(0.5));
    assert_eq!(dz.apply(127), Ok(1.0));
}

#[test]
fn route_validation_rejects_duplicates_bad_names_and_limits() {
    assert_eq!(validate_depth(1.1), Err(MonoAftertouchError::InvalidDepth));
    assert_eq!(
        validate_depth(f64::INFINITY),
        Err(MonoAftertouchError::InvalidDepth)
    );
    assert_eq!(
        ModTarget::Custom("  cutoff".to_owned()).validate(),
        Err(MonoAftertouchError::InvalidTargetName)
    );
    assert_eq!(
        ModTarget::Custom(String::new()).validate(),
        Err(MonoAftertouchError::InvalidTargetName)
    );

    let smoothing = match SmoothingConfig::new(48_000, 0.0) {
        Ok(cfg) => cfg,
        Err(err) => {
            assert!(false, "意外的平滑配置错误：{err}");
            return;
        }
    };
    let deadzone = match DeadzoneConfig::new(0, 127) {
        Ok(cfg) => cfg,
        Err(err) => {
            assert!(false, "意外的死区配置错误：{err}");
            return;
        }
    };

    assert_eq!(
        MonoAftertouchProcessor::new(smoothing, deadzone, Vec::new()),
        Err(MonoAftertouchError::EmptyRouteTable)
    );

    let r1 = match ModRoute::new(3, ModTarget::FilterCutoff, 0.5, false) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "意外的路由错误：{err}");
            return;
        }
    };
    let r2 = match ModRoute::new(3, ModTarget::FilterCutoff, 0.9, true) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "意外的路由错误：{err}");
            return;
        }
    };
    assert_eq!(
        MonoAftertouchProcessor::new(smoothing, deadzone, vec![r1, r2]),
        Err(MonoAftertouchError::DuplicateRoute {
            channel: 3,
            target: "filter_cutoff".to_owned(),
        })
    );

    let mut too_many = Vec::new();
    for i in 0..17 {
        let route = match ModRoute::new(2, ModTarget::Custom(format!("target_{i}")), 0.1, false) {
            Ok(r) => r,
            Err(err) => {
                assert!(false, "意外的路由错误：{err}");
                return;
            }
        };
        too_many.push(route);
    }
    assert_eq!(
        MonoAftertouchProcessor::new(smoothing, deadzone, too_many),
        Err(MonoAftertouchError::RouteLimitExceeded {
            channel: 2,
            count: 17,
            limit: 16,
        })
    );
}

#[test]
fn processor_applies_deadzone_smoothing_and_multi_target_routing() {
    let smoothing = match SmoothingConfig::new(1000, 1.0) {
        Ok(cfg) => cfg,
        Err(err) => {
            assert!(false, "意外的平滑配置错误：{err}");
            return;
        }
    };
    let deadzone = match DeadzoneConfig::new(27, 127) {
        Ok(cfg) => cfg,
        Err(err) => {
            assert!(false, "意外的死区配置错误：{err}");
            return;
        }
    };
    let mut proc = match build_default_processor(smoothing, deadzone) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "意外的处理器构造错误：{err}");
            return;
        }
    };

    let ev_below = match ChannelPressureEvent::new(0, 20) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "意外的事件错误：{err}");
            return;
        }
    };
    let out_below = match proc.process_event(ev_below) {
        Ok(o) => o,
        Err(err) => {
            assert!(false, "意外的处理错误：{err}");
            return;
        }
    };
    assert_eq!(out_below.get("filter_cutoff").copied(), Some(0.0));
    assert_eq!(out_below.get("vibrato_depth").copied(), Some(0.5));

    let ev_full = match ChannelPressureEvent::new(0, 127) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "意外的事件错误：{err}");
            return;
        }
    };
    let out1 = match proc.process_event(ev_full) {
        Ok(o) => o,
        Err(err) => {
            assert!(false, "意外的处理错误：{err}");
            return;
        }
    };
    let s1 = match proc.channel_state(0) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "意外的状态读取错误：{err}");
            return;
        }
    };
    assert!(s1 > 0.6 && s1 < 0.7);
    let cutoff_1 = match out1.get("filter_cutoff").copied() {
        Some(v) => v,
        None => {
            assert!(false, "缺少滤波器截止频率输出");
            return;
        }
    };
    assert!((cutoff_1 - s1 * 0.8).abs() < 1e-12);

    let out2 = match proc.process_event(ev_full) {
        Ok(o) => o,
        Err(err) => {
            assert!(false, "意外的处理错误：{err}");
            return;
        }
    };
    let cutoff_2 = match out2.get("filter_cutoff").copied() {
        Some(v) => v,
        None => {
            assert!(false, "缺少滤波器截止频率输出");
            return;
        }
    };
    assert!(cutoff_2 > cutoff_1);
}

#[test]
fn processor_batch_and_reset_keep_channels_isolated() {
    let smoothing = match SmoothingConfig::new(48_000, 0.0) {
        Ok(cfg) => cfg,
        Err(err) => {
            assert!(false, "意外的平滑配置错误：{err}");
            return;
        }
    };
    let deadzone = match DeadzoneConfig::new(0, 127) {
        Ok(cfg) => cfg,
        Err(err) => {
            assert!(false, "意外的死区配置错误：{err}");
            return;
        }
    };
    let mut proc = match build_default_processor(smoothing, deadzone) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "意外的处理器构造错误：{err}");
            return;
        }
    };

    assert_eq!(proc.route_count(0), Ok(2));
    assert_eq!(proc.route_count(15), Ok(1));
    assert_eq!(proc.route_count(7), Ok(0));
    assert_eq!(proc.routed_channels().len(), 2);

    let ev0 = match ChannelPressureEvent::new(0, 127) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "意外的事件错误：{err}");
            return;
        }
    };
    let ev15 = match ChannelPressureEvent::new(15, 127) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "意外的事件错误：{err}");
            return;
        }
    };
    let batch = match proc.process_batch(&[ev0, ev15]) {
        Ok(b) => b,
        Err(err) => {
            assert!(false, "意外的批处理错误：{err}");
            return;
        }
    };
    assert_eq!(batch.len(), 2);
    assert_eq!(batch[0].get("filter_cutoff").copied(), Some(0.8));
    assert_eq!(batch[0].get("vibrato_depth").copied(), Some(-0.5));
    assert_eq!(batch[1].get("volume_tremolo").copied(), Some(1.0));

    assert_eq!(proc.reset_channel(0), Ok(()));
    assert_eq!(proc.channel_state(0), Ok(0.0));
    assert_eq!(proc.channel_state(15), Ok(1.0));

    proc.reset_all();
    assert_eq!(proc.channel_state(15), Ok(0.0));
}

#[test]
fn unrouted_channel_updates_state_and_returns_empty_map() {
    let smoothing = match SmoothingConfig::new(48_000, 0.0) {
        Ok(cfg) => cfg,
        Err(err) => {
            assert!(false, "意外的平滑配置错误：{err}");
            return;
        }
    };
    let deadzone = match DeadzoneConfig::new(0, 127) {
        Ok(cfg) => cfg,
        Err(err) => {
            assert!(false, "意外的事件错误：{err}");
            return;
        }
    };
    let mut proc = match build_default_processor(smoothing, deadzone) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "意外的处理器构造错误：{err}");
            return;
        }
    };
    let ev = match ChannelPressureEvent::new(4, 127) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "意外的事件错误：{err}");
            return;
        }
    };
    let out = match proc.process_event(ev) {
        Ok(o) => o,
        Err(err) => {
            assert!(false, "意外的处理错误：{err}");
            return;
        }
    };
    assert!(out.is_empty());
    assert_eq!(proc.channel_state(4), Ok(1.0));
}
