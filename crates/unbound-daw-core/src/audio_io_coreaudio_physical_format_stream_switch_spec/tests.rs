use super::{
    CoreAudioSwitchCoordinator, FormatError, ListenerScope, NegotiationPolicy, PhysicalFormat,
    RateRange, SampleFormatKind, StreamDescriptor, StreamDirection, SwitchPhase,
};

fn build_fmt(
    rate: u32,
    ch: u16,
    kind: SampleFormatKind,
    interleaved: bool,
    mixable: bool,
) -> PhysicalFormat {
    PhysicalFormat::new(rate, ch, kind, interleaved, mixable).unwrap_or_else(|e| {
        let msg = e.to_string();
        assert!(msg.is_empty(), "{msg}");
        PhysicalFormat {
            sample_rate_hz: rate,
            channels: ch,
            format_kind: kind,
            interleaved,
            bytes_per_frame: kind.bytes_per_sample(),
            mixable,
        }
    })
}

fn setup_coordinator(policy: NegotiationPolicy) -> CoreAudioSwitchCoordinator {
    let mut coord = CoreAudioSwitchCoordinator::new(4242, 48_000, policy).unwrap_or_else(|e| {
        let msg = e.to_string();
        assert!(msg.is_empty(), "{msg}");
        CoreAudioSwitchCoordinator::new(1, 48_000, NegotiationPolicy::default())
            .unwrap_or_else(|_| loop {})
    });

    let out_stream = StreamDescriptor {
        stream_id: 1,
        direction: StreamDirection::Output,
        starting_channel: 1,
        current_format: build_fmt(48_000, 2, SampleFormatKind::Float32, false, true),
        available_formats: vec![
            build_fmt(48_000, 2, SampleFormatKind::Float32, false, true),
            build_fmt(96_000, 2, SampleFormatKind::Int24, true, true),
            build_fmt(96_000, 2, SampleFormatKind::Int32, true, false),
            build_fmt(96_000, 2, SampleFormatKind::Int24, true, false),
        ],
        available_ranges: vec![RateRange {
            min_hz: 44_100,
            max_hz: 192_000,
        }],
        exclusive_owner_pid: None,
    };

    let in_stream = StreamDescriptor {
        stream_id: 2,
        direction: StreamDirection::Input,
        starting_channel: 1,
        current_format: build_fmt(48_000, 2, SampleFormatKind::Float32, false, true),
        available_formats: vec![
            build_fmt(48_000, 2, SampleFormatKind::Float32, false, true),
            build_fmt(96_000, 2, SampleFormatKind::Float32, false, false),
        ],
        available_ranges: vec![RateRange {
            min_hz: 44_100,
            max_hz: 96_000,
        }],
        exclusive_owner_pid: None,
    };

    assert!(coord.register_stream(out_stream).is_ok());
    assert!(coord.register_stream(in_stream).is_ok());
    assert!(
        coord
            .register_listener(10, None, ListenerScope::NominalSampleRate)
            .is_ok()
    );
    assert!(
        coord
            .register_listener(11, Some(1), ListenerScope::PhysicalFormat)
            .is_ok()
    );
    coord
}

#[test]
fn full_exclusive_switch_happy_path_and_scoring() {
    let mut coord = setup_coordinator(NegotiationPolicy::default());
    let plan = coord.begin_switch(96_000);
    assert!(plan.is_ok());
    let plan = match plan {
        Ok(p) => p,
        Err(_) => return,
    };
    assert_eq!(plan.requested_rate_hz, 96_000);
    assert_eq!(plan.resolved_rate_hz, 96_000);
    assert!(plan.requires_hog_mode);

    let out_target = plan.stream_targets.get(&1).cloned();
    assert_eq!(
        out_target.as_ref().map(|f| (f.mixable, f.format_kind)),
        Some((false, SampleFormatKind::Int32))
    );

    let paused = coord.suspend_listeners();
    assert_eq!(paused, Ok(vec![10, 11]));
    assert_eq!(
        coord.deliver_property_notification(10),
        Err(FormatError::ListenerSuspended(10))
    );

    assert!(coord.acquire_hog_mode().is_ok());
    assert_eq!(coord.hog_owner_pid(), Some(4242));

    let in_target = plan.stream_targets.get(&2).cloned();
    if let (Some(out_f), Some(in_f)) = (out_target, in_target) {
        assert!(coord.apply_physical_format(1, out_f).is_ok());
        assert_eq!(coord.phase(), SwitchPhase::ApplyingPhysicalFormat);
        assert!(coord.apply_physical_format(2, in_f).is_ok());
        assert_eq!(coord.phase(), SwitchPhase::AwaitingHardwareSettle);
    }

    assert_eq!(coord.confirm_hardware_settle(120, 48_000), Ok(false));
    assert_eq!(coord.confirm_hardware_settle(180, 96_000), Ok(true));
    assert_eq!(coord.device_nominal_rate_hz(), 96_000);

    assert_eq!(coord.restore_active_listeners(), Ok(2));
    assert!(coord.deliver_property_notification(10).is_ok());
    assert_eq!(coord.listener(10).map(|l| l.notification_count), Some(1));

    let summary = coord.commit();
    assert!(summary.is_ok());
    if let Ok(s) = summary {
        assert_eq!(s.phase, SwitchPhase::Committed);
        assert_eq!(s.applied_rate_hz, 96_000);
        assert_eq!(s.updated_streams, 2);
        assert_eq!(s.active_listeners, 2);
        assert_eq!(s.restored_listeners, 2);
        assert_eq!(s.retries_used, 1);
    }
}

#[test]
fn fallback_rate_negotiation_policy() {
    let mut strict_policy = NegotiationPolicy::default();
    strict_policy.allow_rate_fallback = false;
    let strict_coord = setup_coordinator(strict_policy);
    assert_eq!(
        strict_coord.negotiate_plan(192_000),
        Err(FormatError::NoCompatibleFormat {
            stream_id: 1,
            rate_hz: 192_000,
        })
    );

    let mut fallback_policy = NegotiationPolicy::default();
    fallback_policy.allow_rate_fallback = true;
    fallback_policy.fallback_rates_hz = vec![96_000, 48_000];
    let fallback_coord = setup_coordinator(fallback_policy);
    let plan = fallback_coord.negotiate_plan(192_000);
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(p.requested_rate_hz, 192_000);
        assert_eq!(p.resolved_rate_hz, 96_000);
    }
}

#[test]
fn hog_mode_conflict_blocks_acquisition() {
    let mut coord = setup_coordinator(NegotiationPolicy::default());
    coord.set_external_hog_owner(Some(9999));
    assert!(coord.begin_switch(96_000).is_ok());
    assert!(coord.suspend_listeners().is_ok());
    assert_eq!(
        coord.acquire_hog_mode(),
        Err(FormatError::HogModeConflict {
            owner_pid: 9999,
            requester_pid: 4242,
        })
    );
    let rollback = coord.rollback("独占模式冲突");
    assert!(rollback.is_ok());
    assert_eq!(coord.phase(), SwitchPhase::RolledBack);
    assert_eq!(coord.hog_owner_pid(), Some(9999));
    assert_eq!(coord.listener(10).map(|l| l.active), Some(true));
}

#[test]
fn settle_timeout_and_rollback_restore_previous_state() {
    let mut policy = NegotiationPolicy::default();
    policy.settle_timeout_ms = 200;
    policy.max_retries = 0;
    let mut coord = setup_coordinator(policy);
    let plan = match coord.begin_switch(96_000) {
        Ok(p) => p,
        Err(_) => return,
    };
    assert!(coord.suspend_listeners().is_ok());
    assert!(coord.acquire_hog_mode().is_ok());
    for (sid, fmt_item) in &plan.stream_targets {
        assert!(coord.apply_physical_format(*sid, fmt_item.clone()).is_ok());
    }
    assert_eq!(
        coord.confirm_hardware_settle(250, 96_000),
        Err(FormatError::SettleTimeout {
            elapsed_ms: 250,
            limit_ms: 200,
        })
    );
    let summary = coord.rollback("硬件稳定超时");
    assert!(summary.is_ok());
    assert_eq!(coord.device_nominal_rate_hz(), 48_000);
    assert_eq!(coord.hog_owner_pid(), None);
    assert_eq!(
        coord.stream(1).map(|s| s.current_format.sample_rate_hz),
        Some(48_000)
    );
    assert_eq!(coord.listener(11).map(|l| l.active), Some(true));
}

#[test]
fn invalid_format_and_state_transitions_return_zh_errors() {
    assert_eq!(
        PhysicalFormat::new(0, 2, SampleFormatKind::Float32, false, true),
        Err(FormatError::InvalidSampleRate(0))
    );
    let bad = PhysicalFormat {
        sample_rate_hz: 48_000,
        channels: 2,
        format_kind: SampleFormatKind::Int32,
        interleaved: true,
        bytes_per_frame: 4,
        mixable: false,
    };
    assert_eq!(
        bad.validate(),
        Err(FormatError::InvalidBytesPerFrame {
            expected: 8,
            actual: 4,
        })
    );
    let msg = FormatError::HogModeConflict {
        owner_pid: 100,
        requester_pid: 200,
    }
    .to_string();
    assert!(msg.contains("独占模式"));

    let mut coord = setup_coordinator(NegotiationPolicy::default());
    assert!(coord.acquire_hog_mode().is_err());
    assert!(coord.commit().is_err());
    assert!(coord.deliver_property_notification(999).is_err());
}
