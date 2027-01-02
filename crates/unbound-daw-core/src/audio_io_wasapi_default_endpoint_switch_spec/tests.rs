use std::collections::BTreeSet;

use super::{
    AudioStreamFormat, DefaultDeviceChangedEvent, EndpointCapabilities, EventFilterDecision,
    MigrationPhase, NegotiationStrategy, RoleBindingPolicy, SwitchError, WasapiDataFlow,
    WasapiEndpointState, WasapiEndpointSwitchEngine, WasapiRole, WasapiSampleFormat,
    WasapiShareMode, compute_period_100ns, negotiate_format, reduced_resample_ratio,
};

fn make_format(
    sample_rate_hz: u32,
    channels: u16,
    sample_format: WasapiSampleFormat,
    buffer_frames: u32,
    share_mode: WasapiShareMode,
) -> AudioStreamFormat {
    AudioStreamFormat {
        sample_rate_hz,
        channels,
        sample_format,
        buffer_frames,
        share_mode,
        channel_mask: 0x3,
        period_100ns: compute_period_100ns(buffer_frames, sample_rate_hz),
    }
}

fn make_endpoint(
    id: &str,
    name: &str,
    flow: WasapiDataFlow,
    rates: &[u32],
    channels: &[u16],
    formats: &[WasapiSampleFormat],
    mix_rate: u32,
    mix_channels: u16,
    supports_exclusive: bool,
    latency_us: u64,
) -> EndpointCapabilities {
    let supported_rates_hz: BTreeSet<u32> = rates.iter().copied().collect();
    let supported_channels: BTreeSet<u16> = channels.iter().copied().collect();
    let supported_formats: BTreeSet<WasapiSampleFormat> = formats.iter().copied().collect();
    EndpointCapabilities {
        endpoint_id: id.to_string(),
        friendly_name: name.to_string(),
        flow,
        state: WasapiEndpointState::Active,
        mix_format: make_format(
            mix_rate,
            mix_channels,
            WasapiSampleFormat::Float32,
            256,
            WasapiShareMode::Shared,
        ),
        supported_rates_hz,
        supported_channels,
        supported_formats,
        min_period_frames: 64,
        max_period_frames: 2048,
        supports_exclusive,
        supports_event_driven: true,
        hardware_latency_us: latency_us,
    }
}

fn assert_ok<T, E: std::fmt::Display>(res: Result<T, E>) -> T {
    match res {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "预期成功但返回错误：{}", err);
            loop {}
        }
    }
}

#[test]
fn test_reduced_resample_ratio_gcd() {
    assert_eq!(reduced_resample_ratio(44_100, 48_000), (160, 147));
    assert_eq!(reduced_resample_ratio(48_000, 96_000), (2, 1));
    assert_eq!(reduced_resample_ratio(48_000, 48_000), (1, 1));
    assert_eq!(reduced_resample_ratio(96_000, 44_100), (147, 320));
}

#[test]
fn test_negotiate_exact_preserve() {
    let current = make_format(
        48_000,
        2,
        WasapiSampleFormat::Float32,
        256,
        WasapiShareMode::Shared,
    );
    let target = make_endpoint(
        "ep-dac-a",
        "声卡 A",
        WasapiDataFlow::Render,
        &[44_100, 48_000, 96_000],
        &[2],
        &[WasapiSampleFormat::Float32, WasapiSampleFormat::Pcm24In32],
        48_000,
        2,
        true,
        2_500,
    );

    let outcome = assert_ok(negotiate_format(&current, &target, true));
    assert_eq!(outcome.strategy, NegotiationStrategy::ExactPreserve);
    assert!(!outcome.needs_resampler);
    assert!(!outcome.needs_channel_remap);
    assert!(!outcome.dropped_from_exclusive);
    assert_eq!(outcome.ratio_num, 1);
    assert_eq!(outcome.ratio_den, 1);
}

#[test]
fn test_negotiate_sample_format_adjust() {
    let current = make_format(
        48_000,
        2,
        WasapiSampleFormat::Pcm24In32,
        256,
        WasapiShareMode::Shared,
    );
    let target = make_endpoint(
        "ep-float-only",
        "浮点耳机",
        WasapiDataFlow::Render,
        &[48_000],
        &[2],
        &[WasapiSampleFormat::Float32],
        48_000,
        2,
        false,
        3_000,
    );

    let outcome = assert_ok(negotiate_format(&current, &target, true));
    assert_eq!(outcome.strategy, NegotiationStrategy::SampleFormatAdjust);
    assert_eq!(
        outcome.selected_format.sample_format,
        WasapiSampleFormat::Float32
    );
    assert!(!outcome.notes_zh.is_empty());
}

#[test]
fn test_negotiate_resample_only() {
    let current = make_format(
        44_100,
        2,
        WasapiSampleFormat::Float32,
        256,
        WasapiShareMode::Shared,
    );
    let target = make_endpoint(
        "ep-48k",
        "蓝牙耳机",
        WasapiDataFlow::Render,
        &[48_000],
        &[2],
        &[WasapiSampleFormat::Float32],
        48_000,
        2,
        false,
        12_000,
    );

    let outcome = assert_ok(negotiate_format(&current, &target, true));
    assert_eq!(outcome.strategy, NegotiationStrategy::ResampleOnly);
    assert!(outcome.needs_resampler);
    assert!(!outcome.needs_channel_remap);
    assert_eq!(outcome.ratio_num, 160);
    assert_eq!(outcome.ratio_den, 147);
}

#[test]
fn test_negotiate_channel_remap_only() {
    let current = make_format(
        48_000,
        2,
        WasapiSampleFormat::Float32,
        256,
        WasapiShareMode::Shared,
    );
    let target = make_endpoint(
        "ep-mono",
        "单声道监听",
        WasapiDataFlow::Render,
        &[48_000],
        &[1],
        &[WasapiSampleFormat::Float32],
        48_000,
        1,
        false,
        1_800,
    );

    let outcome = assert_ok(negotiate_format(&current, &target, true));
    assert_eq!(outcome.strategy, NegotiationStrategy::ChannelRemapOnly);
    assert!(!outcome.needs_resampler);
    assert!(outcome.needs_channel_remap);
    assert_eq!(outcome.selected_format.channels, 1);
}

#[test]
fn test_negotiate_exclusive_downgrade_and_forbidden() {
    let current = make_format(
        48_000,
        2,
        WasapiSampleFormat::Float32,
        128,
        WasapiShareMode::Exclusive,
    );
    let target = make_endpoint(
        "ep-shared-only",
        "共享扬声器",
        WasapiDataFlow::Render,
        &[48_000],
        &[2],
        &[WasapiSampleFormat::Float32],
        48_000,
        2,
        false,
        4_000,
    );

    let downgraded = assert_ok(negotiate_format(&current, &target, true));
    assert_eq!(downgraded.strategy, NegotiationStrategy::DowngradeToShared);
    assert!(downgraded.dropped_from_exclusive);
    assert_eq!(
        downgraded.selected_format.share_mode,
        WasapiShareMode::Shared
    );

    let forbidden = negotiate_format(&current, &target, false);
    assert!(matches!(
        forbidden,
        Err(SwitchError::ExclusiveModeForbidden { .. })
    ));
}

#[test]
fn test_negotiate_resample_and_remap() {
    let current = make_format(
        44_100,
        2,
        WasapiSampleFormat::Float32,
        256,
        WasapiShareMode::Shared,
    );
    let target = make_endpoint(
        "ep-surround",
        "多声道接收机",
        WasapiDataFlow::Render,
        &[48_000, 96_000],
        &[6, 8],
        &[WasapiSampleFormat::Float32],
        48_000,
        6,
        true,
        5_000,
    );

    let outcome = assert_ok(negotiate_format(&current, &target, true));
    assert_eq!(outcome.strategy, NegotiationStrategy::ResampleAndRemap);
    assert!(outcome.needs_resampler);
    assert!(outcome.needs_channel_remap);
    assert_eq!(outcome.selected_format.sample_rate_hz, 48_000);
    assert_eq!(outcome.selected_format.channels, 6);
}

#[test]
fn test_role_and_flow_filtering() {
    let mut engine = assert_ok(WasapiEndpointSwitchEngine::new(
        RoleBindingPolicy::daw_default(),
    ));
    let ep_a = make_endpoint(
        "ep-a",
        "默认声卡",
        WasapiDataFlow::Render,
        &[48_000],
        &[2],
        &[WasapiSampleFormat::Float32],
        48_000,
        2,
        true,
        2_000,
    );
    assert_ok(engine.register_endpoint(ep_a));
    assert_ok(engine.activate_initial(
        "ep-a",
        make_format(
            48_000,
            2,
            WasapiSampleFormat::Float32,
            256,
            WasapiShareMode::Shared,
        ),
        WasapiRole::Console,
    ));

    let capture_event = DefaultDeviceChangedEvent {
        sequence_id: 1,
        timestamp_ms: 100,
        flow: WasapiDataFlow::Capture,
        role: WasapiRole::Console,
        new_endpoint_id: Some("ep-mic".to_string()),
    };
    assert_eq!(
        assert_ok(engine.submit_event(capture_event)),
        EventFilterDecision::IgnoreFlowMismatch
    );

    let comm_event = DefaultDeviceChangedEvent {
        sequence_id: 2,
        timestamp_ms: 110,
        flow: WasapiDataFlow::Render,
        role: WasapiRole::Communications,
        new_endpoint_id: Some("ep-headset".to_string()),
    };
    assert_eq!(
        assert_ok(engine.submit_event(comm_event)),
        EventFilterDecision::IgnoreRoleMismatch
    );

    let same_event = DefaultDeviceChangedEvent {
        sequence_id: 3,
        timestamp_ms: 120,
        flow: WasapiDataFlow::Render,
        role: WasapiRole::Multimedia,
        new_endpoint_id: Some("ep-a".to_string()),
    };
    assert_eq!(
        assert_ok(engine.submit_event(same_event)),
        EventFilterDecision::IgnoreSameEndpoint
    );
    assert_eq!(engine.phase(), MigrationPhase::Idle);
}

#[test]
fn test_rapid_switch_coalesce_and_full_hot_migration() {
    let mut engine = assert_ok(WasapiEndpointSwitchEngine::new(
        RoleBindingPolicy::daw_default(),
    ));
    let ep_a = make_endpoint(
        "ep-a",
        "板载扬声器",
        WasapiDataFlow::Render,
        &[48_000],
        &[2],
        &[WasapiSampleFormat::Float32],
        48_000,
        2,
        false,
        2_000,
    );
    let ep_b = make_endpoint(
        "ep-b",
        "临时耳机",
        WasapiDataFlow::Render,
        &[44_100],
        &[2],
        &[WasapiSampleFormat::Float32],
        44_100,
        2,
        false,
        3_000,
    );
    let ep_c = make_endpoint(
        "ep-c",
        "专业音频接口",
        WasapiDataFlow::Render,
        &[44_100, 48_000, 96_000],
        &[2],
        &[WasapiSampleFormat::Float32, WasapiSampleFormat::Pcm24In32],
        48_000,
        2,
        true,
        1_200,
    );
    assert_ok(engine.register_endpoint(ep_a));
    assert_ok(engine.register_endpoint(ep_b));
    assert_ok(engine.register_endpoint(ep_c));
    assert_ok(engine.activate_initial(
        "ep-a",
        make_format(
            48_000,
            2,
            WasapiSampleFormat::Float32,
            256,
            WasapiShareMode::Shared,
        ),
        WasapiRole::Console,
    ));

    let ev1 = DefaultDeviceChangedEvent {
        sequence_id: 1,
        timestamp_ms: 1_000,
        flow: WasapiDataFlow::Render,
        role: WasapiRole::Console,
        new_endpoint_id: Some("ep-b".to_string()),
    };
    let ev2 = DefaultDeviceChangedEvent {
        sequence_id: 2,
        timestamp_ms: 1_050,
        flow: WasapiDataFlow::Render,
        role: WasapiRole::Multimedia,
        new_endpoint_id: Some("ep-c".to_string()),
    };
    assert_eq!(
        assert_ok(engine.submit_event(ev1)),
        EventFilterDecision::Accept
    );
    assert_eq!(
        assert_ok(engine.submit_event(ev2)),
        EventFilterDecision::CoalescePending
    );

    assert!(assert_ok(engine.advance_debounce(1_100)).is_none());
    let plan_opt = assert_ok(engine.advance_debounce(1_200));
    let plan = match plan_opt {
        Some(p) => p,
        None => {
            assert!(false, "预期防抖窗口结束后生成迁移计划");
            return;
        }
    };
    assert_eq!(plan.source_endpoint_id, "ep-a");
    assert_eq!(plan.target_endpoint_id, "ep-c");
    assert!(plan.budget.estimated_latency_delta_us < 0);
    assert!(plan.budget.within_rt_glitch_budget);
    assert_eq!(engine.phase(), MigrationPhase::DrainingOldEndpoint);

    assert_eq!(
        assert_ok(engine.confirm_drain_complete(1_220)),
        MigrationPhase::OpeningNewEndpoint
    );
    assert_eq!(
        assert_ok(engine.confirm_new_endpoint_opened(1_240)),
        MigrationPhase::WarmupCrossfade
    );
    let active = assert_ok(engine.confirm_crossfade_complete(1_260));
    assert_eq!(active.endpoint_id, "ep-c");
    assert_eq!(active.total_switch_count, 1);
    assert_eq!(engine.phase(), MigrationPhase::Idle);
    assert!(engine.render_status_report_zh().contains("ep-c"));
}

#[test]
fn test_open_failure_triggers_automatic_rollback() {
    let mut engine = assert_ok(WasapiEndpointSwitchEngine::new(
        RoleBindingPolicy::daw_default(),
    ));
    let ep_a = make_endpoint(
        "ep-old",
        "旧声卡",
        WasapiDataFlow::Render,
        &[48_000],
        &[2],
        &[WasapiSampleFormat::Float32],
        48_000,
        2,
        false,
        2_500,
    );
    let ep_b = make_endpoint(
        "ep-bad",
        "故障设备",
        WasapiDataFlow::Render,
        &[48_000],
        &[2],
        &[WasapiSampleFormat::Float32],
        48_000,
        2,
        false,
        2_500,
    );
    assert_ok(engine.register_endpoint(ep_a));
    assert_ok(engine.register_endpoint(ep_b));
    assert_ok(engine.activate_initial(
        "ep-old",
        make_format(
            48_000,
            2,
            WasapiSampleFormat::Float32,
            256,
            WasapiShareMode::Shared,
        ),
        WasapiRole::Console,
    ));

    let ev = DefaultDeviceChangedEvent {
        sequence_id: 10,
        timestamp_ms: 500,
        flow: WasapiDataFlow::Render,
        role: WasapiRole::Console,
        new_endpoint_id: Some("ep-bad".to_string()),
    };
    assert_eq!(
        assert_ok(engine.submit_event(ev)),
        EventFilterDecision::Accept
    );
    assert!(assert_ok(engine.advance_debounce(700)).is_some());
    assert_eq!(
        assert_ok(engine.confirm_drain_complete(710)),
        MigrationPhase::OpeningNewEndpoint
    );

    assert_eq!(
        assert_ok(engine.report_open_failure(720, "设备被其他应用独占")),
        MigrationPhase::RollingBack
    );
    let rolled_back = assert_ok(engine.complete_rollback(730));
    assert_eq!(rolled_back.endpoint_id, "ep-old");
    assert_eq!(rolled_back.total_switch_count, 0);
    assert_eq!(engine.phase(), MigrationPhase::Idle);
}

#[test]
fn test_no_endpoint_enters_silent_fallback() {
    let mut engine = assert_ok(WasapiEndpointSwitchEngine::new(
        RoleBindingPolicy::daw_default(),
    ));
    let ep = make_endpoint(
        "ep-only",
        "唯一输出",
        WasapiDataFlow::Render,
        &[48_000],
        &[2],
        &[WasapiSampleFormat::Float32],
        48_000,
        2,
        false,
        2_000,
    );
    assert_ok(engine.register_endpoint(ep));
    assert_ok(engine.activate_initial(
        "ep-only",
        make_format(
            48_000,
            2,
            WasapiSampleFormat::Float32,
            256,
            WasapiShareMode::Shared,
        ),
        WasapiRole::Console,
    ));

    let ev = DefaultDeviceChangedEvent {
        sequence_id: 20,
        timestamp_ms: 900,
        flow: WasapiDataFlow::Render,
        role: WasapiRole::Console,
        new_endpoint_id: None,
    };
    assert_eq!(
        assert_ok(engine.submit_event(ev)),
        EventFilterDecision::NoEndpointFallbackSilence
    );
    assert_eq!(engine.phase(), MigrationPhase::SilentFallback);
    if let Some(active) = engine.active() {
        assert!(active.silent_fallback_active);
    } else {
        assert!(false, "静音兜底时应保留上下文");
    }
}

#[test]
fn test_validation_errors_and_chinese_messages() {
    let mut engine = assert_ok(WasapiEndpointSwitchEngine::new(
        RoleBindingPolicy::daw_default(),
    ));
    let mut invalid_ep = make_endpoint(
        "ep-dup",
        "重复设备",
        WasapiDataFlow::Render,
        &[48_000],
        &[2],
        &[WasapiSampleFormat::Float32],
        48_000,
        2,
        false,
        1_000,
    );
    invalid_ep.endpoint_id = "   ".to_string();
    let err = engine.register_endpoint(invalid_ep);
    assert!(matches!(err, Err(SwitchError::EmptyEndpointId)));
    if let Err(e) = err {
        assert!(e.message_zh().contains("不能为空"));
    }

    let valid_ep = make_endpoint(
        "ep-dup",
        "重复设备",
        WasapiDataFlow::Render,
        &[48_000],
        &[2],
        &[WasapiSampleFormat::Float32],
        48_000,
        2,
        false,
        1_000,
    );
    assert_ok(engine.register_endpoint(valid_ep.clone()));
    assert!(matches!(
        engine.register_endpoint(valid_ep),
        Err(SwitchError::DuplicateEndpoint(_))
    ));

    assert_ok(engine.update_endpoint_state("ep-dup", WasapiEndpointState::Unplugged));
    let activate_err = engine.activate_initial(
        "ep-dup",
        make_format(
            48_000,
            2,
            WasapiSampleFormat::Float32,
            256,
            WasapiShareMode::Shared,
        ),
        WasapiRole::Console,
    );
    assert!(matches!(
        activate_err,
        Err(SwitchError::EndpointUnavailable { .. })
    ));
}
