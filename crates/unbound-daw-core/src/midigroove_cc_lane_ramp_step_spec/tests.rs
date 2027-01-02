use super::*;

#[test]
fn validates_channel_controller_and_value_bounds() {
    let bad_ch = CcLaneKey::new(16, 1);
    assert_eq!(
        bad_ch,
        Err(CcLaneRampStepError::ChannelOutOfRange { channel: 16 })
    );
    if let Err(err) = bad_ch {
        assert!(err.to_string().contains("通道号超出有效范围"));
    }

    let bad_cc = CcLaneKey::new(0, 128);
    assert_eq!(
        bad_cc,
        Err(CcLaneRampStepError::ControllerOutOfRange { controller: 128 })
    );
    if let Err(err) = bad_cc {
        assert!(err.to_string().contains("控制器编号超出有效范围"));
    }

    let Ok(key) = CcLaneKey::new(0, 74) else {
        assert!(false);
        return;
    };
    let bad_default = CcLaneSpec::new(
        key,
        CcResolution::SevenBit,
        200,
        BoundaryClampPolicy::HoldEndpoint,
    );
    assert_eq!(
        bad_default,
        Err(CcLaneRampStepError::ValueOutOfRange {
            value: 200,
            max: 127
        })
    );
    if let Err(err) = bad_default {
        assert!(err.to_string().contains("超出当前分辨率上限"));
    }
}

#[test]
fn evaluates_step_hold_and_step_midpoint_correctly() -> Result<(), CcLaneRampStepError> {
    let key = CcLaneKey::new(1, 1)?;
    let mut lane = CcLaneSpec::new(
        key,
        CcResolution::SevenBit,
        0,
        BoundaryClampPolicy::HoldEndpoint,
    )?;
    lane.upsert_point(CcControlPoint {
        tick: 0,
        value: 20,
        mode: CcInterpolationMode::StepHold,
    })?;
    lane.upsert_point(CcControlPoint {
        tick: 960,
        value: 100,
        mode: CcInterpolationMode::StepMidpoint,
    })?;
    lane.upsert_point(CcControlPoint {
        tick: 1_920,
        value: 40,
        mode: CcInterpolationMode::StepHold,
    })?;

    assert_eq!(lane.evaluate_at(0), 20);
    assert_eq!(lane.evaluate_at(480), 20);
    assert_eq!(lane.evaluate_at(959), 20);
    assert_eq!(lane.evaluate_at(960), 100);
    assert_eq!(lane.evaluate_at(1_439), 100);
    assert_eq!(lane.evaluate_at(1_440), 40);
    assert_eq!(lane.evaluate_at(1_920), 40);
    Ok(())
}

#[test]
fn evaluates_linear_exponential_and_smooth_ramps() -> Result<(), CcLaneRampStepError> {
    let key = CcLaneKey::new(0, 11)?;
    let mut lane = CcLaneSpec::new(
        key,
        CcResolution::FourteenBit,
        0,
        BoundaryClampPolicy::HoldEndpoint,
    )?;
    lane.upsert_point(CcControlPoint {
        tick: 0,
        value: 0,
        mode: CcInterpolationMode::LinearRamp,
    })?;
    lane.upsert_point(CcControlPoint {
        tick: 960,
        value: 10_000,
        mode: CcInterpolationMode::ExponentialRamp {
            curvature_milli: 2_500,
        },
    })?;
    lane.upsert_point(CcControlPoint {
        tick: 1_920,
        value: 0,
        mode: CcInterpolationMode::SmoothRamp,
    })?;
    lane.upsert_point(CcControlPoint {
        tick: 2_880,
        value: 16_000,
        mode: CcInterpolationMode::StepHold,
    })?;

    assert_eq!(lane.evaluate_at(480), 5_000);
    let exp_mid = lane.evaluate_at(1_440);
    assert!(exp_mid > 5_000 && exp_mid < 10_000);
    assert_eq!(lane.evaluate_at(2_400), 8_000);
    let smooth_quarter = lane.evaluate_at(2_160);
    assert!(smooth_quarter > 0 && smooth_quarter < 4_000);
    Ok(())
}

#[test]
fn rejects_out_of_range_curvature_and_enforces_point_limit() -> Result<(), CcLaneRampStepError> {
    let key = CcLaneKey::new(2, 7)?;
    let mut lane = CcLaneSpec::new(
        key,
        CcResolution::SevenBit,
        64,
        BoundaryClampPolicy::DefaultValue,
    )?;
    let err = lane.upsert_point(CcControlPoint {
        tick: 0,
        value: 64,
        mode: CcInterpolationMode::ExponentialRamp {
            curvature_milli: 4_001,
        },
    });
    assert_eq!(
        err,
        Err(CcLaneRampStepError::CurvatureOutOfRange {
            curvature_milli: 4_001
        })
    );

    let limit = max_points_per_lane();
    for idx in 0..limit {
        lane.upsert_point(CcControlPoint {
            tick: idx as u64,
            value: (idx % 128) as u16,
            mode: CcInterpolationMode::LinearRamp,
        })?;
    }
    let overflow = lane.upsert_point(CcControlPoint {
        tick: limit as u64,
        value: 10,
        mode: CcInterpolationMode::LinearRamp,
    });
    assert_eq!(
        overflow,
        Err(CcLaneRampStepError::TooManyPoints {
            count: limit + 1,
            max: limit
        })
    );
    Ok(())
}

#[test]
fn respects_boundary_clamp_policies() -> Result<(), CcLaneRampStepError> {
    let key = CcLaneKey::new(0, 64)?;
    let mut hold_lane = CcLaneSpec::new(
        key,
        CcResolution::SevenBit,
        64,
        BoundaryClampPolicy::HoldEndpoint,
    )?;
    hold_lane.upsert_point(CcControlPoint {
        tick: 960,
        value: 10,
        mode: CcInterpolationMode::LinearRamp,
    })?;
    hold_lane.upsert_point(CcControlPoint {
        tick: 1_920,
        value: 120,
        mode: CcInterpolationMode::StepHold,
    })?;
    assert_eq!(hold_lane.evaluate_at(0), 10);
    assert_eq!(hold_lane.evaluate_at(3_000), 120);

    let mut default_lane = CcLaneSpec::new(
        key,
        CcResolution::SevenBit,
        64,
        BoundaryClampPolicy::DefaultValue,
    )?;
    default_lane.upsert_point(CcControlPoint {
        tick: 960,
        value: 10,
        mode: CcInterpolationMode::LinearRamp,
    })?;
    default_lane.upsert_point(CcControlPoint {
        tick: 1_920,
        value: 120,
        mode: CcInterpolationMode::StepHold,
    })?;
    assert_eq!(default_lane.evaluate_at(0), 64);
    assert_eq!(default_lane.evaluate_at(3_000), 64);
    Ok(())
}

#[test]
fn samples_events_with_thinning_and_bakes_rt_table() -> Result<(), CcLaneRampStepError> {
    let key = CcLaneKey::new(3, 74)?;
    let mut lane = CcLaneSpec::new(
        key,
        CcResolution::SevenBit,
        0,
        BoundaryClampPolicy::HoldEndpoint,
    )?;
    lane.upsert_point(CcControlPoint {
        tick: 0,
        value: 0,
        mode: CcInterpolationMode::LinearRamp,
    })?;
    lane.upsert_point(CcControlPoint {
        tick: standard_ppq(),
        value: 120,
        mode: CcInterpolationMode::StepHold,
    })?;

    let exact_events = lane.sample_events(0, 960, 120, CcThinningMode::Exact)?;
    assert_eq!(exact_events.len(), 9);
    assert_eq!(exact_events[0].value, 0);
    assert_eq!(exact_events[8].value, 120);

    let thinned = lane.sample_events(
        0,
        960,
        60,
        CcThinningMode::DeltaThreshold {
            min_value_delta: 30,
            min_tick_gap: 120,
        },
    )?;
    assert!(thinned.len() < exact_events.len());
    assert_eq!(thinned[0].tick, 0);
    assert_eq!(thinned[thinned.len() - 1].tick, 960);

    let table = lane.bake_uniform_table(0, 960, 65)?;
    assert_eq!(table.values.len(), 65);
    assert_eq!(table.lookup_tick(0), 0);
    assert_eq!(table.lookup_tick(480), 60);
    assert_eq!(table.lookup_tick(960), 120);
    assert_eq!(table.lookup_tick(1_500), 120);
    Ok(())
}

#[test]
fn manages_multi_lane_bank_and_summary() -> Result<(), CcLaneRampStepError> {
    let k1 = CcLaneKey::new(0, 1)?;
    let k2 = CcLaneKey::new(0, 11)?;

    let mut l1 = CcLaneSpec::new(
        k1,
        CcResolution::SevenBit,
        0,
        BoundaryClampPolicy::HoldEndpoint,
    )?;
    l1.upsert_point(CcControlPoint {
        tick: 0,
        value: 10,
        mode: CcInterpolationMode::StepHold,
    })?;
    l1.upsert_point(CcControlPoint {
        tick: 480,
        value: 100,
        mode: CcInterpolationMode::LinearRamp,
    })?;
    l1.upsert_point(CcControlPoint {
        tick: 960,
        value: 50,
        mode: CcInterpolationMode::StepHold,
    })?;

    let summary = l1.summarize();
    assert_eq!(summary.point_count, 3);
    assert_eq!(summary.step_segment_count, 1);
    assert_eq!(summary.ramp_segment_count, 1);
    assert_eq!(summary.min_value, Some(10));
    assert_eq!(summary.max_value, Some(100));
    assert_eq!(summary.span_ticks, 960);

    let mut l2 = CcLaneSpec::new(
        k2,
        CcResolution::FourteenBit,
        8_192,
        BoundaryClampPolicy::DefaultValue,
    )?;
    l2.upsert_point(CcControlPoint {
        tick: 0,
        value: 4_000,
        mode: CcInterpolationMode::LinearRamp,
    })?;
    l2.upsert_point(CcControlPoint {
        tick: 960,
        value: 12_000,
        mode: CcInterpolationMode::StepHold,
    })?;

    let mut bank = CcLaneSpecBank::new();
    bank.register_lane(l1)?;
    bank.register_lane(l2)?;
    assert_eq!(bank.lane_count(), 2);

    let snap = bank.evaluate_all_at(480);
    assert_eq!(snap.get(&k1), Some(&100));
    assert_eq!(snap.get(&k2), Some(&8_000));

    let removed = bank.remove_lane(k1)?;
    assert_eq!(removed.point_count(), 3);
    assert_eq!(bank.lane_count(), 1);
    assert!(bank.get_lane(k1).is_err());
    Ok(())
}
