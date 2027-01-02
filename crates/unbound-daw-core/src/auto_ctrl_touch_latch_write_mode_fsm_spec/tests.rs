use std::collections::BTreeMap;

use super::{
    AutomationModeFsmEngine, AutomationWriteMode, FsmSpecError, LaneSpec, ReturnSlopeConfig,
    ReturnSlopeCurve, SealPolicy, TouchLatchFsmState, TransportEvent, apply_trim_offset,
    compute_glide_elapsed_ms, validate_normalized,
};

fn touch_spec(lane_id: u64, duration_ms: f64, curve: ReturnSlopeCurve) -> LaneSpec {
    LaneSpec {
        lane_id,
        mode: AutomationWriteMode::Touch,
        slope: ReturnSlopeConfig {
            curve,
            duration_ms,
            exp_decay_lambda: 4.5,
            min_snap_epsilon: 0.001,
            max_delta_per_sec: 8.0,
        },
        seal_policy: AutomationWriteMode::Touch.default_seal_policy(),
        sample_rate_hz: 48_000,
    }
}

#[test]
fn mode_properties_match_spec() {
    assert!(!AutomationWriteMode::Read.is_writable());
    assert!(AutomationWriteMode::Touch.returns_on_release());
    assert!(AutomationWriteMode::Latch.stays_latched_after_release());
    assert!(AutomationWriteMode::Write.stays_latched_after_release());
    assert!(AutomationWriteMode::Trim.is_relative());
    assert_eq!(
        AutomationWriteMode::Write.default_seal_policy(),
        SealPolicy::WriteEndBreakpoint
    );
    assert_eq!(
        AutomationWriteMode::Touch.default_seal_policy(),
        SealPolicy::RampToBaselineThenSeal
    );
    assert_eq!(
        AutomationWriteMode::Trim.default_seal_policy(),
        SealPolicy::KeepRelativeTrimOffset
    );
}

#[test]
fn return_slope_curves_are_monotonic_and_bounded() {
    let curves = [
        ReturnSlopeCurve::Linear,
        ReturnSlopeCurve::EaseOutCubic,
        ReturnSlopeCurve::ExponentialDecay,
        ReturnSlopeCurve::StepImmediate,
    ];
    for curve in curves {
        let cfg = ReturnSlopeConfig {
            curve,
            duration_ms: 200.0,
            exp_decay_lambda: 5.0,
            min_snap_epsilon: 0.0005,
            max_delta_per_sec: 10.0,
        };
        let mut prev = 0.0;
        for step in 0..=10 {
            let t = (step as f64) * 20.0;
            let p = match cfg.sample_progress(t) {
                Ok(v) => v,
                Err(e) => {
                    assert_eq!(Ok(()), Err(e));
                    return;
                }
            };
            assert!(p >= prev - 1e-12);
            assert!((0.0..=1.0).contains(&p));
            prev = p;
        }
        assert_eq!(cfg.sample_progress(250.0), Ok(1.0));
        assert_eq!(cfg.interpolate(0.8, 0.2, 200.0), Ok(0.2));
    }
}

#[test]
fn invalid_slope_and_values_return_chinese_errors() {
    let bad_rate = LaneSpec {
        lane_id: 1,
        mode: AutomationWriteMode::Read,
        slope: ReturnSlopeConfig::default(),
        seal_policy: SealPolicy::HoldLastValueToStop,
        sample_rate_hz: 0,
    };
    let err = bad_rate.validate();
    assert_eq!(err, Err(FsmSpecError::InvalidSampleRate(0)));
    if let Err(e) = err {
        assert!(e.to_string().contains("采样率"));
    }
    assert_eq!(
        validate_normalized(1.2),
        Err(FsmSpecError::InvalidNormalizedValue(1.2))
    );
    assert_eq!(
        validate_normalized(f64::NAN),
        Err(FsmSpecError::NotFiniteValue)
    );
    assert_eq!(
        apply_trim_offset(0.5, 1.5),
        Err(FsmSpecError::InvalidTrimOffset(1.5))
    );
    assert_eq!(
        compute_glide_elapsed_ms(480, 0),
        Err(FsmSpecError::InvalidSampleRate(0))
    );
}

#[test]
fn touch_mode_glides_back_to_baseline_and_seals() {
    let mut engine = AutomationModeFsmEngine::new();
    let res = engine.register_lane(touch_spec(10, 100.0, ReturnSlopeCurve::Linear), 0.2);
    assert!(res.is_ok());
    assert!(engine.start_transport(0).is_ok());
    assert_eq!(engine.lane_state(10), Ok(TouchLatchFsmState::Armed));

    let begin = engine.begin_touch(10, 480, 0.8, 0.2);
    assert!(begin.is_ok());
    assert_eq!(engine.lane_state(10), Ok(TouchLatchFsmState::Touching));
    assert_eq!(engine.lane_value(10), Ok(0.8));

    let release = engine.release_touch(10, 960, 0.2);
    assert!(release.is_ok());
    assert_eq!(
        engine.lane_state(10),
        Ok(TouchLatchFsmState::GlideReturning)
    );

    let mid = engine.step_tick(10, 960 + 2_400, 0.2);
    assert!(mid.is_ok());
    if let Ok(v) = mid {
        assert!((v - 0.5).abs() < 0.02);
    }

    let end = engine.step_tick(10, 960 + 4_800, 0.2);
    assert_eq!(end, Ok(0.2));
    assert_eq!(engine.lane_state(10), Ok(TouchLatchFsmState::Armed));

    let mut baselines = BTreeMap::new();
    baselines.insert(10, 0.2);
    let sealed = engine.stop_transport(6_000, &baselines);
    assert!(sealed.is_ok());
    assert_eq!(engine.lane_state(10), Ok(TouchLatchFsmState::Sealed));
    assert!(engine.sealed_lane_ids().contains(&10));
    let record = engine.seal_record(10);
    assert!(record.is_some());
    if let Some(r) = record {
        assert_eq!(r.final_value, 0.2);
        assert_eq!(r.points_emitted, 1);
    }
}

#[test]
fn latch_and_trim_hold_across_release_and_seal_properly() {
    let mut engine = AutomationModeFsmEngine::new();
    let latch_spec = LaneSpec {
        lane_id: 20,
        mode: AutomationWriteMode::Latch,
        slope: ReturnSlopeConfig::default(),
        seal_policy: SealPolicy::HoldLastValueToStop,
        sample_rate_hz: 48_000,
    };
    let trim_spec = LaneSpec {
        lane_id: 21,
        mode: AutomationWriteMode::Trim,
        slope: ReturnSlopeConfig::default(),
        seal_policy: SealPolicy::KeepRelativeTrimOffset,
        sample_rate_hz: 48_000,
    };
    assert!(engine.register_lane(latch_spec, 0.3).is_ok());
    assert!(engine.register_lane(trim_spec, 0.4).is_ok());
    assert!(engine.start_transport(0).is_ok());

    assert!(engine.begin_touch(20, 100, 0.75, 0.3).is_ok());
    assert!(engine.release_touch(20, 200, 0.3).is_ok());
    assert_eq!(engine.lane_state(20), Ok(TouchLatchFsmState::Latched));
    assert_eq!(engine.step_tick(20, 400, 0.1), Ok(0.75));

    assert!(engine.begin_touch(21, 100, 0.65, 0.4).is_ok());
    assert!(engine.release_touch(21, 200, 0.4).is_ok());
    assert_eq!(
        engine.lane_state(21),
        Ok(TouchLatchFsmState::TrimOffsetting)
    );
    let trimmed = engine.step_tick(21, 400, 0.5);
    assert!(trimmed.is_ok());
    if let Ok(v) = trimmed {
        assert!((v - 0.75).abs() < 1e-9);
    }

    let mut baselines = BTreeMap::new();
    baselines.insert(20, 0.1);
    baselines.insert(21, 0.5);
    let sealed = engine.stop_transport(800, &baselines);
    assert!(sealed.is_ok());
    assert_eq!(engine.lane_value(20), Ok(0.75));
    if let Ok(v) = engine.lane_value(21) {
        assert!((v - 0.75).abs() < 1e-9);
    }
}

#[test]
fn write_mode_records_on_start_and_punch_out_seals_with_ramp() {
    let mut engine = AutomationModeFsmEngine::new();
    let write_spec = LaneSpec {
        lane_id: 30,
        mode: AutomationWriteMode::Write,
        slope: ReturnSlopeConfig::default(),
        seal_policy: SealPolicy::WriteEndBreakpoint,
        sample_rate_hz: 48_000,
    };
    assert!(engine.register_lane(write_spec, 0.6).is_ok());
    assert!(engine.start_transport(0).is_ok());
    assert_eq!(
        engine.lane_state(30),
        Ok(TouchLatchFsmState::WritingAbsolute)
    );
    assert!(engine.update_touch(30, 500, 0.9, 0.6).is_ok());
    let punch = engine.punch_out(30, 1_000, 0.2);
    assert!(punch.is_ok());
    if let Ok(r) = punch {
        assert_eq!(r.final_value, 0.9);
        assert_eq!(r.policy, SealPolicy::WriteEndBreakpoint);
    }
    let points = engine.lane_points(30);
    assert!(points.is_ok());
    if let Ok(pts) = points {
        assert!(pts.iter().any(|p| p.is_seal_point && p.sample_pos == 1_000));
    }

    assert!(
        engine
            .register_lane(touch_spec(31, 100.0, ReturnSlopeCurve::Linear), 0.1)
            .is_ok()
    );
    assert!(engine.start_transport(1_100).is_ok());
    assert!(engine.begin_touch(31, 1_200, 0.9, 0.1).is_ok());
    let ramp_seal = engine.punch_out(31, 1_500, 0.1);
    assert!(ramp_seal.is_ok());
    if let Ok(r) = ramp_seal {
        assert_eq!(r.final_value, 0.1);
        assert_eq!(r.points_emitted, 2);
    }
}

#[test]
fn abort_discard_and_timestamp_guard_behave_correctly() {
    let mut engine = AutomationModeFsmEngine::new();
    assert!(
        engine
            .register_lane(touch_spec(40, 120.0, ReturnSlopeCurve::EaseOutCubic), 0.25)
            .is_ok()
    );
    assert!(engine.start_transport(100).is_ok());
    assert!(engine.begin_touch(40, 200, 0.7, 0.25).is_ok());

    let bad_ts = engine.update_touch(40, 150, 0.6, 0.25);
    assert_eq!(
        bad_ts,
        Err(FsmSpecError::InvalidTimestampOrder {
            previous: 200,
            current: 150
        })
    );

    let aborted = engine.abort_and_discard(40, 300, 0.25);
    assert!(aborted.is_ok());
    if let Ok(tr) = aborted {
        assert_eq!(tr.event, TransportEvent::AbortDiscard);
        assert_eq!(tr.to_state, TouchLatchFsmState::Armed);
    }
    assert_eq!(engine.lane_points(40).map(|p| p.len()), Ok(0));
    assert_eq!(engine.lane_value(40), Ok(0.25));
}

#[test]
fn switch_mode_from_read_to_touch_and_reject_read_touch() {
    let mut engine = AutomationModeFsmEngine::new();
    let read_spec = LaneSpec {
        lane_id: 50,
        mode: AutomationWriteMode::Read,
        slope: ReturnSlopeConfig::default(),
        seal_policy: SealPolicy::HoldLastValueToStop,
        sample_rate_hz: 44_100,
    };
    assert!(engine.register_lane(read_spec, 0.5).is_ok());
    assert!(engine.start_transport(0).is_ok());
    assert_eq!(
        engine.begin_touch(50, 100, 0.8, 0.5),
        Err(FsmSpecError::InvalidModeTransition {
            state: TouchLatchFsmState::IdleRead,
            event: TransportEvent::TouchBegin,
        })
    );
    assert_eq!(
        engine.switch_mode(50, AutomationWriteMode::Touch, 200),
        Ok(TouchLatchFsmState::Armed)
    );
    assert!(engine.begin_touch(50, 300, 0.8, 0.5).is_ok());
    assert_eq!(engine.lane_state(50), Ok(TouchLatchFsmState::Touching));
}
