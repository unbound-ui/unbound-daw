use super::*;

#[test]
fn midi_byte_roundtrip_poly_and_channel_pressure() {
    let ev_res = PolyAftertouchEvent::new(480, 3, 60, 96);
    assert!(ev_res.is_ok());
    if let Ok(ev) = ev_res {
        let bytes = ev.to_bytes();
        assert_eq!(bytes, [0xA3, 60, 96]);
        let decoded = PolyAftertouchEvent::from_bytes(480, &bytes);
        assert_eq!(decoded, Ok(ev));
    }

    let cp_res = ChannelPressureEvent::new(960, 7, 110);
    assert!(cp_res.is_ok());
    if let Ok(cp) = cp_res {
        let bytes = cp.to_bytes();
        assert_eq!(bytes, [0xD7, 110]);
        let decoded = ChannelPressureEvent::from_bytes(960, &bytes);
        assert_eq!(decoded, Ok(cp));
    }
}

#[test]
fn invalid_midi_bounds_return_chinese_errors() {
    let ch_err = PolyAftertouchEvent::new(0, 16, 60, 50);
    assert_eq!(
        ch_err,
        Err(PolyAftertouchError::InvalidChannel { channel: 16 })
    );
    if let Err(err) = ch_err {
        assert!(err.to_string().contains("通道"));
    }

    let note_err = PolyAftertouchEvent::new(0, 0, 128, 50);
    assert_eq!(
        note_err,
        Err(PolyAftertouchError::InvalidNote { note: 128 })
    );
    if let Err(err) = note_err {
        assert!(err.to_string().contains("音高"));
    }

    let pres_err = PolyAftertouchEvent::new(0, 0, 60, 200);
    assert_eq!(
        pres_err,
        Err(PolyAftertouchError::InvalidPressure { pressure: 200 })
    );
    if let Err(err) = pres_err {
        assert!(err.to_string().contains("压力"));
    }

    let bad_status = PolyAftertouchEvent::from_bytes(0, &[0xB0, 60, 50]);
    assert_eq!(
        bad_status,
        Err(PolyAftertouchError::InvalidStatusByte {
            status: 0xB0,
            expected_base: 0xA0,
        })
    );

    let bad_len = ChannelPressureEvent::from_bytes(0, &[0xD0]);
    assert_eq!(
        bad_len,
        Err(PolyAftertouchError::InvalidMessageLength {
            expected: 2,
            actual: 1,
        })
    );
}

#[test]
fn routing_priority_key_override_channel_default_and_fallback() {
    let redirect_key = PressureLaneKey::new(2, 64);
    assert!(redirect_key.is_ok());
    let override_key = PressureLaneKey::new(0, 60);
    assert!(override_key.is_ok());
    let drop_key = PressureLaneKey::new(1, 36);
    assert!(drop_key.is_ok());

    let (Ok(rk), Ok(ok), Ok(dk)) = (redirect_key, override_key, drop_key) else {
        assert!(false);
        return;
    };

    let cfg = LaneRouterConfig::new(RouteDestination::KeepPolyLane)
        .and_then(|c| {
            c.with_channel_default(1, RouteDestination::DownmixChannelPressure { channel: 4 })
        })
        .and_then(|c| c.with_key_override(ok, RouteDestination::RedirectPolyLane(rk)))
        .and_then(|c| c.with_key_override(dk, RouteDestination::Drop));
    assert!(cfg.is_ok());
    let Ok(router) = cfg else {
        assert!(false);
        return;
    };

    let events = [
        PolyAftertouchEvent {
            tick: 10,
            channel: 0,
            note: 60,
            pressure: 70,
        },
        PolyAftertouchEvent {
            tick: 20,
            channel: 0,
            note: 62,
            pressure: 80,
        },
        PolyAftertouchEvent {
            tick: 30,
            channel: 1,
            note: 48,
            pressure: 90,
        },
        PolyAftertouchEvent {
            tick: 40,
            channel: 1,
            note: 36,
            pressure: 55,
        },
    ];

    let routed = route_poly_aftertouch(&events, &router);
    assert!(routed.is_ok());
    if let Ok(out) = routed {
        assert_eq!(out.routed_count, 3);
        assert_eq!(out.dropped_count, 1);
        assert_eq!(
            out.poly_lanes.get(&rk),
            Some(&vec![LaneSample {
                tick: 10,
                pressure: 70
            }])
        );
        let kept_key = PressureLaneKey {
            channel: 0,
            note: 62,
        };
        assert_eq!(
            out.poly_lanes.get(&kept_key),
            Some(&vec![LaneSample {
                tick: 20,
                pressure: 80
            }])
        );
        assert_eq!(
            out.downmix_inputs.get(&4),
            Some(&vec![PolyAftertouchEvent {
                tick: 30,
                channel: 4,
                note: 48,
                pressure: 90,
            }])
        );
    }
}

#[test]
fn routing_enforces_max_active_lanes() {
    let cfg = LaneRouterConfig::default().with_max_active_lanes(1);
    assert!(cfg.is_ok());
    let Ok(router) = cfg else {
        assert!(false);
        return;
    };
    let events = [
        PolyAftertouchEvent {
            tick: 0,
            channel: 0,
            note: 60,
            pressure: 40,
        },
        PolyAftertouchEvent {
            tick: 1,
            channel: 0,
            note: 61,
            pressure: 50,
        },
    ];
    let res = route_poly_aftertouch(&events, &router);
    assert_eq!(
        res,
        Err(PolyAftertouchError::LaneLimitExceeded {
            limit: 1,
            actual: 2
        })
    );
}

#[test]
fn downmix_strategies_max_mean_min_last_and_release() {
    let events = [
        PolyAftertouchEvent {
            tick: 10,
            channel: 0,
            note: 60,
            pressure: 60,
        },
        PolyAftertouchEvent {
            tick: 10,
            channel: 0,
            note: 64,
            pressure: 100,
        },
        PolyAftertouchEvent {
            tick: 20,
            channel: 0,
            note: 64,
            pressure: 0,
        },
        PolyAftertouchEvent {
            tick: 30,
            channel: 0,
            note: 60,
            pressure: 0,
        },
    ];

    let max_out = downmix_to_channel_pressure(
        &events,
        DownmixConfig {
            strategy: DownmixMergeStrategy::Max,
            release_to_zero_when_idle: true,
            deduplicate_output: true,
        },
    );
    assert_eq!(
        max_out,
        Ok(vec![
            ChannelPressureEvent {
                tick: 10,
                channel: 0,
                pressure: 100
            },
            ChannelPressureEvent {
                tick: 20,
                channel: 0,
                pressure: 60
            },
            ChannelPressureEvent {
                tick: 30,
                channel: 0,
                pressure: 0
            },
        ])
    );

    let mean_out = downmix_to_channel_pressure(
        &events,
        DownmixConfig {
            strategy: DownmixMergeStrategy::Mean,
            release_to_zero_when_idle: true,
            deduplicate_output: true,
        },
    );
    assert_eq!(
        mean_out,
        Ok(vec![
            ChannelPressureEvent {
                tick: 10,
                channel: 0,
                pressure: 80
            },
            ChannelPressureEvent {
                tick: 20,
                channel: 0,
                pressure: 60
            },
            ChannelPressureEvent {
                tick: 30,
                channel: 0,
                pressure: 0
            },
        ])
    );

    let min_out = downmix_to_channel_pressure(
        &events,
        DownmixConfig {
            strategy: DownmixMergeStrategy::Min,
            release_to_zero_when_idle: false,
            deduplicate_output: true,
        },
    );
    assert_eq!(
        min_out,
        Ok(vec![ChannelPressureEvent {
            tick: 10,
            channel: 0,
            pressure: 60
        }])
    );

    let last_out = downmix_to_channel_pressure(
        &events,
        DownmixConfig {
            strategy: DownmixMergeStrategy::LastNote,
            release_to_zero_when_idle: true,
            deduplicate_output: true,
        },
    );
    assert_eq!(
        last_out,
        Ok(vec![
            ChannelPressureEvent {
                tick: 10,
                channel: 0,
                pressure: 100
            },
            ChannelPressureEvent {
                tick: 20,
                channel: 0,
                pressure: 0
            },
        ])
    );
}

#[test]
fn thinning_deduplicates_deadband_interval_and_preserves_edges() {
    let lane = PressureLaneKey {
        channel: 0,
        note: 60,
    };
    let samples = [
        LaneSample {
            tick: 0,
            pressure: 0,
        },
        LaneSample {
            tick: 2,
            pressure: 30,
        },
        LaneSample {
            tick: 4,
            pressure: 30,
        },
        LaneSample {
            tick: 6,
            pressure: 34,
        },
        LaneSample {
            tick: 15,
            pressure: 33,
        },
        LaneSample {
            tick: 25,
            pressure: 50,
        },
        LaneSample {
            tick: 27,
            pressure: 127,
        },
        LaneSample {
            tick: 28,
            pressure: 0,
        },
    ];
    let cfg = ThinningConfig {
        min_tick_interval: 10,
        min_pressure_delta: 8,
        deduplicate_same_value: true,
        preserve_zero_edges: true,
        preserve_peak_127: true,
    };

    let res = thin_lane_samples(lane, &samples, cfg);
    assert!(res.is_ok());
    if let Ok(out) = res {
        assert_eq!(
            out.events,
            vec![
                LaneSample {
                    tick: 0,
                    pressure: 0
                },
                LaneSample {
                    tick: 2,
                    pressure: 30
                },
                LaneSample {
                    tick: 25,
                    pressure: 50
                },
                LaneSample {
                    tick: 27,
                    pressure: 127
                },
                LaneSample {
                    tick: 28,
                    pressure: 0
                },
            ]
        );
        assert_eq!(out.stats.input_count, 8);
        assert_eq!(out.stats.output_count, 5);
        assert_eq!(out.stats.dropped_duplicate, 1);
        assert_eq!(out.stats.dropped_interval, 1);
        assert_eq!(out.stats.dropped_deadband, 1);
        assert_eq!(out.stats.preserved_edges, 3);
    }
}

#[test]
fn thinning_rejects_non_monotonic_tick() {
    let lane = PressureLaneKey {
        channel: 1,
        note: 64,
    };
    let samples = [
        LaneSample {
            tick: 100,
            pressure: 20,
        },
        LaneSample {
            tick: 90,
            pressure: 30,
        },
    ];
    let res = thin_lane_samples(lane, &samples, ThinningConfig::default());
    assert_eq!(
        res,
        Err(PolyAftertouchError::NonMonotonicTick {
            lane,
            previous_tick: 100,
            current_tick: 90,
        })
    );
}

#[test]
fn pipeline_end_to_end_routes_thins_and_downmixes() {
    let router = LaneRouterConfig::default()
        .with_channel_default(2, RouteDestination::DownmixChannelPressure { channel: 2 });
    assert!(router.is_ok());
    let Ok(router_cfg) = router else {
        assert!(false);
        return;
    };

    let cfg = PipelineConfig {
        sort_by_tick: true,
        router: router_cfg,
        poly_thinning: ThinningConfig {
            min_tick_interval: 5,
            min_pressure_delta: 4,
            deduplicate_same_value: true,
            preserve_zero_edges: true,
            preserve_peak_127: true,
        },
        downmix: DownmixConfig::default(),
        channel_thinning: ThinningConfig::default(),
    };

    let events = [
        PolyAftertouchEvent {
            tick: 20,
            channel: 0,
            note: 60,
            pressure: 80,
        },
        PolyAftertouchEvent {
            tick: 10,
            channel: 0,
            note: 60,
            pressure: 60,
        },
        PolyAftertouchEvent {
            tick: 12,
            channel: 0,
            note: 60,
            pressure: 60,
        },
        PolyAftertouchEvent {
            tick: 10,
            channel: 2,
            note: 60,
            pressure: 40,
        },
        PolyAftertouchEvent {
            tick: 10,
            channel: 2,
            note: 64,
            pressure: 95,
        },
        PolyAftertouchEvent {
            tick: 20,
            channel: 2,
            note: 64,
            pressure: 0,
        },
        PolyAftertouchEvent {
            tick: 20,
            channel: 2,
            note: 60,
            pressure: 0,
        },
    ];

    let report = run_pressure_lane_pipeline(&events, &cfg);
    assert!(report.is_ok());
    if let Ok(out) = report {
        assert_eq!(out.routed_count, 7);
        assert_eq!(out.dropped_by_router, 0);
        let key = PressureLaneKey {
            channel: 0,
            note: 60,
        };
        assert_eq!(
            out.poly_lanes.get(&key),
            Some(&vec![
                LaneSample {
                    tick: 10,
                    pressure: 60
                },
                LaneSample {
                    tick: 20,
                    pressure: 80
                },
            ])
        );
        assert_eq!(
            out.channel_pressure,
            vec![
                ChannelPressureEvent {
                    tick: 10,
                    channel: 2,
                    pressure: 95
                },
                ChannelPressureEvent {
                    tick: 20,
                    channel: 2,
                    pressure: 0
                },
            ]
        );
    }
}
