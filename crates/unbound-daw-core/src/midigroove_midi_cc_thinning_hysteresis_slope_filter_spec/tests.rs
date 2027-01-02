use super::{
    CcEvent, CcResolution, CcStreamKey, CcThinningEngine, CcThinningError, ThinningDecision,
    ThinningPolicy, compute_slope_milli, is_boundary_value, is_direction_reversal,
};

#[test]
fn policy_validation_rejects_invalid_bounds() {
    let mut policy = ThinningPolicy::standard_7bit();
    policy.ppq = 0;
    assert_eq!(policy.validate(), Err(CcThinningError::ZeroPpq));

    let mut policy = ThinningPolicy::standard_7bit();
    policy.hysteresis_tolerance = 99;
    assert_eq!(
        policy.validate(),
        Err(CcThinningError::InvalidHysteresisTolerance {
            tolerance: 99,
            max_tolerance: 32,
        })
    );

    let mut policy = ThinningPolicy::studio_14bit();
    policy.slope_change_threshold_milli = 200_000;
    assert_eq!(
        policy.validate(),
        Err(CcThinningError::InvalidSlopeThreshold {
            threshold_milli: 200_000,
        })
    );

    let mut policy = ThinningPolicy::standard_7bit();
    policy.heartbeat_ticks = 960 * 65;
    assert_eq!(
        policy.validate(),
        Err(CcThinningError::InvalidHeartbeatTicks {
            heartbeat_ticks: 960 * 65,
        })
    );
}

#[test]
fn error_display_is_simplified_chinese() {
    let err = CcThinningError::InvalidChannel { channel: 16 };
    let msg = err.to_string();
    assert!(msg.contains("MIDI 通道号超出范围"));
    assert!(msg.contains("16"));

    let err = CcThinningError::NonMonotonicTick {
        previous_tick: 120,
        current_tick: 100,
    };
    let msg = err.to_string();
    assert!(msg.contains("时间戳未保持单调非递减"));
}

#[test]
fn event_validation_checks_channel_cc_and_value() {
    assert_eq!(
        CcEvent::new(16, 1, 0, 64, CcResolution::SevenBit),
        Err(CcThinningError::InvalidChannel { channel: 16 })
    );
    assert_eq!(
        CcEvent::new(0, 128, 0, 64, CcResolution::SevenBit),
        Err(CcThinningError::InvalidCcNumber { cc_number: 128 })
    );
    assert_eq!(
        CcEvent::new(0, 1, 0, 128, CcResolution::SevenBit),
        Err(CcThinningError::ValueOutOfRange {
            value: 128,
            max_value: 127,
        })
    );
    assert!(CcEvent::new(0, 1, 0, 16_383, CcResolution::FourteenBit).is_ok());
}

#[test]
fn hysteresis_drops_micro_jitter_and_emits_on_break() {
    let policy = ThinningPolicy::standard_7bit();
    let mut engine = match CcThinningEngine::new(policy) {
        Ok(value) => value,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };

    let events = [
        (0, 50, ThinningDecision::RetainInitial),
        (20, 50, ThinningDecision::DropRedundantDuplicate),
        (40, 51, ThinningDecision::DropWithinHysteresis),
        (60, 52, ThinningDecision::DropWithinHysteresis),
        (80, 58, ThinningDecision::RetainHysteresisBreak),
    ];

    for (tick, value, expected) in events {
        let event = match CcEvent::new(0, 11, tick, value, CcResolution::SevenBit) {
            Ok(ev) => ev,
            Err(err) => {
                assert!(err.to_string().is_empty());
                return;
            }
        };
        let verdict = match engine.process_event(event) {
            Ok(v) => v,
            Err(err) => {
                assert!(err.to_string().is_empty());
                return;
            }
        };
        assert_eq!(verdict.decision, expected);
    }

    assert_eq!(engine.stats().input_count, 5);
    assert_eq!(engine.stats().retained_count, 2);
    assert_eq!(engine.stats().dropped_count, 3);
    assert_eq!(engine.stats().duplicate_drops, 1);
    assert_eq!(engine.stats().hysteresis_drops, 2);
    assert_eq!(engine.stats().retention_ratio_permille(), 400);
    assert_eq!(engine.stats().reduction_ratio_permille(), 600);
}

#[test]
fn slope_reversal_and_boundary_points_are_preserved() {
    let mut policy = ThinningPolicy::standard_7bit();
    policy.hysteresis_tolerance = 4;
    policy.min_interval_ticks = 20;
    let mut engine = match CcThinningEngine::new(policy) {
        Ok(value) => value,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };

    let seq = [
        (0, 60, ThinningDecision::RetainInitial),
        (10, 63, ThinningDecision::DropWithinHysteresis),
        (20, 61, ThinningDecision::RetainSlopeInflection),
        (25, 127, ThinningDecision::RetainBoundary),
        (30, 0, ThinningDecision::RetainBoundary),
    ];

    for (tick, value, expected) in seq {
        let event = match CcEvent::new(0, 1, tick, value, CcResolution::SevenBit) {
            Ok(ev) => ev,
            Err(err) => {
                assert!(err.to_string().is_empty());
                return;
            }
        };
        let verdict = match engine.process_event(event) {
            Ok(v) => v,
            Err(err) => {
                assert!(err.to_string().is_empty());
                return;
            }
        };
        assert_eq!(verdict.decision, expected);
    }

    assert_eq!(engine.stats().boundary_retains, 2);
    assert_eq!(engine.stats().inflection_retains, 1);
}

#[test]
fn bypassed_sustain_pedal_never_gets_thinned() {
    let policy = ThinningPolicy::standard_7bit();
    let mut engine = match CcThinningEngine::new(policy) {
        Ok(value) => value,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };

    for tick in [0, 5, 10, 15] {
        let event = match CcEvent::new(0, 64, tick, 127, CcResolution::SevenBit) {
            Ok(ev) => ev,
            Err(err) => {
                assert!(err.to_string().is_empty());
                return;
            }
        };
        let verdict = match engine.process_event(event) {
            Ok(v) => v,
            Err(err) => {
                assert!(err.to_string().is_empty());
                return;
            }
        };
        assert_eq!(verdict.decision, ThinningDecision::RetainBypassed);
        assert!(verdict.retained());
    }
    assert_eq!(engine.stats().bypassed_retains, 4);
    assert_eq!(engine.stats().dropped_count, 0);
}

#[test]
fn heartbeat_and_flush_emit_tail_state() {
    let mut policy = ThinningPolicy::standard_7bit();
    policy.heartbeat_ticks = 960;
    let mut engine = match CcThinningEngine::new(policy) {
        Ok(value) => value,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };

    let e1 = match CcEvent::new(1, 7, 0, 100, CcResolution::SevenBit) {
        Ok(ev) => ev,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    let e2 = match CcEvent::new(1, 7, 960, 100, CcResolution::SevenBit) {
        Ok(ev) => ev,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    let e3 = match CcEvent::new(1, 7, 1_000, 101, CcResolution::SevenBit) {
        Ok(ev) => ev,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };

    let v1 = engine.process_event(e1);
    let v2 = engine.process_event(e2);
    let v3 = engine.process_event(e3);
    assert!(matches!(
        v1,
        Ok(v) if v.decision == ThinningDecision::RetainInitial
    ));
    assert!(matches!(
        v2,
        Ok(v) if v.decision == ThinningDecision::RetainHeartbeat
    ));
    assert!(matches!(
        v3,
        Ok(v) if v.decision == ThinningDecision::DropWithinHysteresis
    ));

    let flushed = engine.flush_all();
    assert_eq!(flushed.len(), 1);
    assert_eq!(flushed[0].value, 101);
    assert_eq!(engine.stats().flush_retains, 1);

    let key = match CcStreamKey::new(1, 7) {
        Ok(k) => k,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    assert!(engine.flush_stream(key).is_none());
}

#[test]
fn non_monotonic_tick_returns_error() {
    let policy = ThinningPolicy::standard_7bit();
    let mut engine = match CcThinningEngine::new(policy) {
        Ok(value) => value,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    let e1 = match CcEvent::new(0, 74, 240, 64, CcResolution::SevenBit) {
        Ok(ev) => ev,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    let e2 = match CcEvent::new(0, 74, 120, 70, CcResolution::SevenBit) {
        Ok(ev) => ev,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    assert!(engine.process_event(e1).is_ok());
    assert_eq!(
        engine.process_event(e2),
        Err(CcThinningError::NonMonotonicTick {
            previous_tick: 240,
            current_tick: 120,
        })
    );
}

#[test]
fn helper_math_functions_are_exact() {
    assert_eq!(compute_slope_milli(0, 10, 100, 110), 1_000);
    assert_eq!(compute_slope_milli(100, 110, 200, 10), -1_000);
    assert_eq!(compute_slope_milli(50, 20, 50, 90), 0);
    assert!(is_direction_reversal(500, -10));
    assert!(is_direction_reversal(-500, 10));
    assert!(!is_direction_reversal(0, 100));
    assert!(is_boundary_value(0, CcResolution::SevenBit));
    assert!(is_boundary_value(127, CcResolution::SevenBit));
    assert!(is_boundary_value(16_383, CcResolution::FourteenBit));
    assert!(!is_boundary_value(64, CcResolution::SevenBit));
}

#[test]
fn studio_14bit_batch_processing_succeeds() {
    let policy = ThinningPolicy::studio_14bit();
    let mut engine = match CcThinningEngine::new(policy) {
        Ok(value) => value,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };

    let mut batch = Vec::new();
    for idx in 0..10_u64 {
        let ev = match CcEvent::new(
            2,
            1,
            idx * 20,
            (8_000 + idx * 10) as u16,
            CcResolution::FourteenBit,
        ) {
            Ok(ev) => ev,
            Err(err) => {
                assert!(err.to_string().is_empty());
                return;
            }
        };
        batch.push(ev);
    }

    let retained = match engine.process_batch(&batch) {
        Ok(list) => list,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    assert!(!retained.is_empty());
    assert!(retained.len() < batch.len());
    assert_eq!(engine.active_stream_count(), 1);
    engine.reset();
    assert_eq!(engine.active_stream_count(), 0);
    assert_eq!(engine.stats().input_count, 0);
}
