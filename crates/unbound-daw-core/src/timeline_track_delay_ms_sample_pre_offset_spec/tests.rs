use super::{
    TrackDelayBudgetPlanner, TrackDelayError, TrackDelayLimits, TrackDelayMode, TrackDelaySpec,
    TrackId, TrackPdcInput, ms_to_samples, resolve_effective_offset_samples, samples_to_ms,
    validate_sample_rate,
};

fn sample_input(
    id: u64,
    plugin_pdc: u64,
    bus_pdc: u64,
    delay_spec: TrackDelaySpec,
    clip_start: u64,
    pre_roll: u64,
) -> TrackPdcInput {
    TrackPdcInput {
        track_id: TrackId(id),
        plugin_pdc_samples: plugin_pdc,
        bus_chain_pdc_samples: bus_pdc,
        delay_spec,
        clip_start_sample: clip_start,
        available_pre_roll_samples: pre_roll,
        is_live_input_armed: false,
        frozen: false,
    }
}

#[test]
fn unit_conversion_roundtrip_standard_rates() -> Result<(), TrackDelayError> {
    for sr in [44_100.0, 48_000.0, 96_000.0, 192_000.0] {
        let samples = ms_to_samples(-25.0, sr)?;
        assert!(samples < 0);
        let back_ms = samples_to_ms(samples, sr)?;
        assert!((back_ms - (-25.0)).abs() < 0.05);
    }
    assert_eq!(ms_to_samples(10.0, 48_000.0)?, 480);
    assert_eq!(ms_to_samples(-10.0, 48_000.0)?, -480);
    assert_eq!(samples_to_ms(240, 48_000.0)?, 5.0);
    Ok(())
}

#[test]
fn invalid_sample_rate_and_non_finite_rejected() {
    assert_eq!(
        validate_sample_rate(0.0),
        Err(TrackDelayError::InvalidSampleRate)
    );
    assert_eq!(
        validate_sample_rate(-48_000.0),
        Err(TrackDelayError::InvalidSampleRate)
    );
    assert_eq!(
        validate_sample_rate(f64::NAN),
        Err(TrackDelayError::InvalidSampleRate)
    );
    assert_eq!(
        validate_sample_rate(f64::INFINITY),
        Err(TrackDelayError::InvalidSampleRate)
    );
    assert_eq!(
        validate_sample_rate(4_000.0),
        Err(TrackDelayError::InvalidSampleRate)
    );
    assert_eq!(
        validate_sample_rate(1_000_000.0),
        Err(TrackDelayError::InvalidSampleRate)
    );

    let limits = TrackDelayLimits::default();
    let nan_spec = TrackDelaySpec::from_ms(TrackId(1), f64::NAN, false);
    assert_eq!(
        resolve_effective_offset_samples(&nan_spec, 48_000.0, &limits),
        Err(TrackDelayError::NonFiniteDelayValue {
            track_id: TrackId(1)
        })
    );
}

#[test]
fn range_limits_enforce_positive_and_negative_bounds() {
    let limits = TrackDelayLimits {
        max_positive_delay_ms: 100.0,
        max_negative_delay_ms: 50.0,
        max_positive_delay_samples: 4_800,
        max_negative_delay_samples: 2_400,
        ..TrackDelayLimits::default()
    };

    let over_pos_ms = TrackDelaySpec::from_ms(TrackId(1), 101.0, false);
    assert!(matches!(
        resolve_effective_offset_samples(&over_pos_ms, 48_000.0, &limits),
        Err(TrackDelayError::DelayOutOfRange { .. })
    ));

    let over_neg_ms = TrackDelaySpec::from_ms(TrackId(2), -51.0, false);
    assert!(matches!(
        resolve_effective_offset_samples(&over_neg_ms, 48_000.0, &limits),
        Err(TrackDelayError::DelayOutOfRange { .. })
    ));

    let over_neg_samples = TrackDelaySpec::from_samples(TrackId(3), -2_401, false);
    assert!(matches!(
        resolve_effective_offset_samples(&over_neg_samples, 48_000.0, &limits),
        Err(TrackDelayError::DelayOutOfRange { .. })
    ));
}

#[test]
fn positive_bypass_and_negative_pre_read_alignment() -> Result<(), TrackDelayError> {
    let mut planner = TrackDelayBudgetPlanner::new(48_000.0, TrackDelayLimits::default())?;
    planner.register_track(sample_input(
        1,
        256,
        64,
        TrackDelaySpec::from_ms(TrackId(1), -10.0, false),
        2_000,
        0,
    ))?;
    planner.register_track(sample_input(
        2,
        128,
        0,
        TrackDelaySpec::from_samples(TrackId(2), 300, false),
        1_000,
        0,
    ))?;
    planner.register_track(sample_input(
        3,
        0,
        0,
        TrackDelaySpec::bypassed(TrackId(3)),
        0,
        0,
    ))?;

    let report = planner.validate_session_strict()?;
    assert!(report.alignment_verified);
    assert_eq!(report.max_session_pdc_samples, 800);

    let Some(t1) = report.tracks.get(&TrackId(1)) else {
        return Err(TrackDelayError::TrackNotFound {
            track_id: TrackId(1),
        });
    };
    assert_eq!(t1.mode, TrackDelayMode::NegativePreRead);
    assert_eq!(t1.negative_pre_read_samples, 480);
    assert_eq!(t1.effective_read_start_sample, 1_520);
    assert_eq!(t1.compensation_delay_samples, 0);

    let Some(t2) = report.tracks.get(&TrackId(2)) else {
        return Err(TrackDelayError::TrackNotFound {
            track_id: TrackId(2),
        });
    };
    assert_eq!(t2.mode, TrackDelayMode::PositiveDelay);
    assert_eq!(t2.positive_delay_samples, 300);
    assert_eq!(t2.compensation_delay_samples, 672);

    let Some(t3) = report.tracks.get(&TrackId(3)) else {
        return Err(TrackDelayError::TrackNotFound {
            track_id: TrackId(3),
        });
    };
    assert_eq!(t3.mode, TrackDelayMode::Bypassed);
    assert_eq!(t3.compensation_delay_samples, 800);

    let matrix = planner.compute_alignment_matrix()?;
    assert_eq!(matrix.get(&TrackId(1)), Some(&0));
    assert_eq!(matrix.get(&TrackId(2)), Some(&672));
    assert_eq!(matrix.get(&TrackId(3)), Some(&800));
    Ok(())
}

#[test]
fn pre_roll_borrow_and_shortfall_detection() -> Result<(), TrackDelayError> {
    let mut planner = TrackDelayBudgetPlanner::new(48_000.0, TrackDelayLimits::default())?;
    planner.register_track(sample_input(
        10,
        0,
        0,
        TrackDelaySpec::from_samples(TrackId(10), -1_000, true),
        400,
        700,
    ))?;

    let ok_report = planner.validate_session_strict()?;
    let Some(eval_ok) = ok_report.tracks.get(&TrackId(10)) else {
        return Err(TrackDelayError::TrackNotFound {
            track_id: TrackId(10),
        });
    };
    assert_eq!(eval_ok.effective_read_start_sample, 0);
    assert_eq!(eval_ok.borrowed_pre_roll_samples, 600);
    assert_eq!(eval_ok.pre_roll_shortfall_samples, 0);

    planner.update_track_delay(
        TrackId(10),
        TrackDelaySpec::from_samples(TrackId(10), -1_000, false),
    )?;
    assert_eq!(
        planner.validate_session_strict(),
        Err(TrackDelayError::PreRollShortfall {
            track_id: TrackId(10),
            shortfall_samples: 600,
        })
    );
    Ok(())
}

#[test]
fn live_monitor_conflict_and_budget_exceeded() -> Result<(), TrackDelayError> {
    let limits = TrackDelayLimits {
        max_total_pdc_budget_samples: 1_000,
        max_track_pre_read_samples: 800,
        ..TrackDelayLimits::default()
    };
    let mut planner = TrackDelayBudgetPlanner::new(48_000.0, limits)?;
    let mut live_track = sample_input(
        1,
        100,
        0,
        TrackDelaySpec::from_samples(TrackId(1), -200, false),
        500,
        0,
    );
    live_track.is_live_input_armed = true;
    planner.register_track(live_track)?;

    assert_eq!(
        planner.validate_session_strict(),
        Err(TrackDelayError::LiveInputPreReadConflict {
            track_id: TrackId(1),
            requested_samples: 200,
        })
    );

    planner.remove_track(TrackId(1))?;
    planner.register_track(sample_input(
        2,
        700,
        0,
        TrackDelaySpec::from_samples(TrackId(2), -400, false),
        1_000,
        0,
    ))?;
    assert_eq!(
        planner.validate_session_strict(),
        Err(TrackDelayError::PdcBudgetExceeded {
            required_samples: 1_100,
            budget_samples: 1_000,
        })
    );
    Ok(())
}

#[test]
fn frozen_track_and_sample_rate_update_semantics() -> Result<(), TrackDelayError> {
    let mut planner = TrackDelayBudgetPlanner::new(48_000.0, TrackDelayLimits::default())?;
    let mut frozen = sample_input(
        5,
        0,
        0,
        TrackDelaySpec::from_ms(TrackId(5), -10.0, false),
        5_000,
        0,
    );
    frozen.frozen = true;
    planner.register_track(frozen)?;

    assert_eq!(
        planner.update_track_delay(TrackId(5), TrackDelaySpec::bypassed(TrackId(5))),
        Err(TrackDelayError::TrackFrozen {
            track_id: TrackId(5)
        })
    );

    planner.set_sample_rate(96_000.0)?;
    let eval = planner.evaluate_track(TrackId(5))?;
    assert_eq!(eval.raw_offset_samples, -960);
    assert_eq!(eval.negative_pre_read_samples, 960);
    Ok(())
}

#[test]
fn capacity_limit_and_chinese_error_messages() -> Result<(), TrackDelayError> {
    let limits = TrackDelayLimits {
        max_tracks: 1,
        ..TrackDelayLimits::default()
    };
    let mut planner = TrackDelayBudgetPlanner::new(48_000.0, limits)?;
    planner.register_track(sample_input(
        1,
        0,
        0,
        TrackDelaySpec::bypassed(TrackId(1)),
        0,
        0,
    ))?;
    assert_eq!(
        planner.register_track(sample_input(
            2,
            0,
            0,
            TrackDelaySpec::bypassed(TrackId(2)),
            0,
            0,
        )),
        Err(TrackDelayError::TrackCapacityExceeded { max_tracks: 1 })
    );

    let err_msg = TrackDelayError::PdcBudgetExceeded {
        required_samples: 2_000,
        budget_samples: 1_000,
    }
    .to_string();
    assert!(err_msg.contains("超出工程预算上限"));
    assert!(
        err_msg
            .chars()
            .any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
    );
    Ok(())
}
