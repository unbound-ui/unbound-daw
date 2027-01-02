use super::{
    BreakerState, ChannelRemapMode, FilterDropReason, LoopDropReason, LoopGuardPolicy,
    MessageCategoryFilter, MidiChannelMask, MidiMessageKind, MidiPortId, MidiThruGuardEngine,
    MidiThruGuardError, MidiThruMessage, MidiThruRouteRule, ThruDecision, TripReason,
    validate_policy,
};

fn default_route(route_id: u32, source: u32, target: u32) -> MidiThruRouteRule {
    MidiThruRouteRule {
        route_id,
        source_port: MidiPortId(source),
        target_port: MidiPortId(target),
        channel_mask: MidiChannelMask::all(),
        category_filter: MessageCategoryFilter::default(),
        remap_mode: ChannelRemapMode::PassThrough,
        enabled: true,
        block_self_port_loop: true,
    }
}

fn note_on(source: u32, target: u32, channel: u8, note: u8, vel: u8, ts: u64) -> MidiThruMessage {
    MidiThruMessage {
        source_port: MidiPortId(source),
        target_port: MidiPortId(target),
        channel,
        kind: MidiMessageKind::NoteOn,
        data1: note,
        data2: vel,
        timestamp_us: ts,
        hop_count: 0,
        origin_tag: 0,
    }
}

#[test]
fn channel_mask_and_remap_filtering() {
    let mut engine = match MidiThruGuardEngine::new(LoopGuardPolicy::default()) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };
    let mask = match MidiChannelMask::from_channels(&[0, 2, 9]) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "掩码构造失败：{err}");
            return;
        }
    };
    let mut rule = default_route(1, 10, 20);
    rule.channel_mask = mask;
    rule.remap_mode = ChannelRemapMode::ForceChannel { target_channel: 5 };
    assert!(engine.add_route(rule).is_ok());

    let blocked = engine.process_message(&note_on(10, 20, 1, 60, 100, 1_000));
    assert_eq!(
        blocked,
        Ok(vec![ThruDecision::DroppedFiltered {
            route_id: 1,
            reason: FilterDropReason::ChannelBlocked,
        }])
    );

    let allowed = engine.process_message(&note_on(10, 20, 2, 60, 100, 2_000));
    match allowed {
        Ok(decisions) => {
            assert_eq!(decisions.len(), 1);
            match decisions[0] {
                ThruDecision::Forward {
                    route_id,
                    target_port,
                    output_channel,
                    next_hop_count,
                    assigned_origin_tag,
                } => {
                    assert_eq!(route_id, 1);
                    assert_eq!(target_port, MidiPortId(20));
                    assert_eq!(output_channel, 5);
                    assert_eq!(next_hop_count, 1);
                    assert_ne!(assigned_origin_tag, 0);
                }
                other => assert!(false, "预期转发，实际为：{other:?}"),
            }
        }
        Err(err) => assert!(false, "处理消息失败：{err}"),
    }
}

#[test]
fn self_port_loop_and_hop_limit_trip_breaker() {
    let mut engine = match MidiThruGuardEngine::new(LoopGuardPolicy::default()) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };
    assert!(engine.add_route(default_route(1, 7, 7)).is_ok());
    let self_loop = engine.process_message(&note_on(7, 7, 0, 64, 90, 1_000));
    assert_eq!(
        self_loop,
        Ok(vec![ThruDecision::DroppedLoopGuard {
            route_id: 1,
            reason: LoopDropReason::SelfPortFeedback,
        }])
    );
    assert_eq!(
        engine.breaker_state(1),
        Ok(BreakerState::Open {
            tripped_at_us: 1_000,
            reason: TripReason::SelfPortLoop,
        })
    );

    assert!(engine.add_route(default_route(2, 1, 2)).is_ok());
    let mut hopped = note_on(1, 2, 0, 64, 90, 2_000);
    hopped.hop_count = 2;
    let hop_res = engine.process_message(&hopped);
    assert_eq!(
        hop_res,
        Ok(vec![ThruDecision::DroppedLoopGuard {
            route_id: 2,
            reason: LoopDropReason::HopCountExceeded,
        }])
    );
    assert_eq!(
        engine.breaker_state(2),
        Ok(BreakerState::Open {
            tripped_at_us: 2_000,
            reason: TripReason::HopLimitExceeded,
        })
    );
}

#[test]
fn duplicate_echo_and_origin_tag_detection_trips_and_recovers() {
    let policy = LoopGuardPolicy {
        max_hops: 3,
        echo_window_us: 20_000,
        storm_window_us: 100_000,
        max_events_per_window: 64,
        max_echo_hits_before_trip: 2,
        cooldown_us: 50_000,
        half_open_probe_limit: 2,
    };
    let mut engine = match MidiThruGuardEngine::new(policy) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };
    assert!(engine.add_route(default_route(1, 1, 2)).is_ok());

    let first = engine.process_message(&note_on(1, 2, 0, 60, 100, 10_000));
    let origin_tag = match first {
        Ok(decisions) => match decisions[0] {
            ThruDecision::Forward {
                assigned_origin_tag,
                ..
            } => assigned_origin_tag,
            other => {
                assert!(false, "首条消息应转发：{other:?}");
                0
            }
        },
        Err(err) => {
            assert!(false, "首条消息失败：{err}");
            0
        }
    };

    let echo1 = engine.process_message(&note_on(1, 2, 0, 60, 100, 15_000));
    assert_eq!(
        echo1,
        Ok(vec![ThruDecision::DroppedLoopGuard {
            route_id: 1,
            reason: LoopDropReason::DuplicateEchoSignature,
        }])
    );

    let mut tagged_back = note_on(1, 2, 0, 67, 80, 16_000);
    tagged_back.origin_tag = origin_tag;
    let echo2 = engine.process_message(&tagged_back);
    assert_eq!(
        echo2,
        Ok(vec![ThruDecision::DroppedLoopGuard {
            route_id: 1,
            reason: LoopDropReason::DuplicateEchoSignature,
        }])
    );
    assert_eq!(
        engine.breaker_state(1),
        Ok(BreakerState::Open {
            tripped_at_us: 16_000,
            reason: TripReason::EchoSignatureBurst,
        })
    );

    let blocked = engine.process_message(&note_on(1, 2, 0, 72, 100, 40_000));
    assert!(matches!(
        blocked,
        Ok(ref list) if matches!(list.first(), Some(ThruDecision::DroppedBreakerOpen { .. }))
    ));

    let probe1 = engine.process_message(&note_on(1, 2, 0, 72, 100, 70_000));
    assert!(matches!(
        probe1,
        Ok(ref list) if matches!(list.first(), Some(ThruDecision::Forward { .. }))
    ));
    let probe2 = engine.process_message(&note_on(1, 2, 0, 74, 100, 71_000));
    assert!(matches!(
        probe2,
        Ok(ref list) if matches!(list.first(), Some(ThruDecision::Forward { .. }))
    ));
    assert_eq!(engine.breaker_state(1), Ok(BreakerState::Closed));
    assert_eq!(engine.stats().breaker_trips, 1);
    assert_eq!(engine.stats().breaker_recoveries, 1);
}

#[test]
fn rate_storm_breaker_and_manual_panic_actions() {
    let policy = LoopGuardPolicy {
        max_hops: 2,
        echo_window_us: 5_000,
        storm_window_us: 100_000,
        max_events_per_window: 3,
        max_echo_hits_before_trip: 4,
        cooldown_us: 50_000,
        half_open_probe_limit: 2,
    };
    let mut engine = match MidiThruGuardEngine::new(policy) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };
    let mut route = default_route(9, 3, 4);
    route.channel_mask = match MidiChannelMask::from_channels(&[0]) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "掩码失败：{err}");
            return;
        }
    };
    assert!(engine.add_route(route).is_ok());

    for idx in 0_u8..3 {
        let res = engine.process_message(&note_on(
            3,
            4,
            0,
            60 + idx,
            100,
            10_000 + u64::from(idx) * 1_000,
        ));
        assert!(matches!(
            res,
            Ok(ref list) if matches!(list.first(), Some(ThruDecision::Forward { .. }))
        ));
    }

    let storm = engine.process_message(&note_on(3, 4, 0, 65, 100, 14_000));
    assert_eq!(
        storm,
        Ok(vec![ThruDecision::DroppedLoopGuard {
            route_id: 9,
            reason: LoopDropReason::RateStormLimit,
        }])
    );

    let actions = engine.trigger_manual_panic(20_000);
    assert_eq!(actions.len(), 3);
    assert_eq!(actions[0].control_number, 64);
    assert_eq!(actions[1].control_number, 120);
    assert_eq!(actions[2].control_number, 123);

    let after_cooldown = engine.process_message(&note_on(3, 4, 0, 66, 100, 200_000));
    assert!(matches!(
        after_cooldown,
        Ok(ref list) if matches!(list.first(), Some(ThruDecision::DroppedBreakerOpen { .. }))
    ));

    assert!(engine.reset_breaker(9, 210_000).is_ok());
    assert_eq!(engine.breaker_state(9), Ok(BreakerState::Closed));
    let recovery = engine.drain_recovery_panic_actions(9);
    assert_eq!(recovery.map(|items| items.len()), Ok(3));
}

#[test]
fn validation_errors_use_chinese_messages_and_category_filter_works() {
    let bad_policy = LoopGuardPolicy {
        max_hops: 0,
        ..LoopGuardPolicy::default()
    };
    let err = validate_policy(&bad_policy);
    assert!(matches!(err, Err(MidiThruGuardError::InvalidPolicy { .. })));
    if let Err(detail) = err {
        assert!(detail.to_string().contains("最大跳数"));
    }

    let mut engine = match MidiThruGuardEngine::new(LoopGuardPolicy::default()) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };
    assert!(engine.add_route(default_route(1, 5, 6)).is_ok());

    let sysex_msg = MidiThruMessage {
        source_port: MidiPortId(5),
        target_port: MidiPortId(6),
        channel: 0,
        kind: MidiMessageKind::SysEx,
        data1: 0,
        data2: 0,
        timestamp_us: 1_000,
        hop_count: 0,
        origin_tag: 0,
    };
    assert_eq!(
        engine.process_message(&sysex_msg),
        Ok(vec![ThruDecision::DroppedFiltered {
            route_id: 1,
            reason: FilterDropReason::CategoryBlocked,
        }])
    );

    let regression = engine.process_message(&note_on(5, 6, 0, 60, 100, 500));
    assert_eq!(
        regression,
        Err(MidiThruGuardError::ClockRegression {
            previous_us: 1_000,
            current_us: 500,
        })
    );
}
