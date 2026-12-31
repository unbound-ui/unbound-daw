use super::{
    AutoPoint, ParameterBounds, TrimCombineMode, TrimCurveMode, TrimDeltaPoint, TrimPass,
    TrimPassError, TrimPassState, TrimRange, TrimSession, fingerprint_lane,
};

fn build_base_session() -> Result<TrimSession, TrimPassError> {
    let bounds = ParameterBounds::new(-60.0, 12.0)?;
    let base = vec![
        AutoPoint {
            time_tick: 0,
            value: -10.0,
        },
        AutoPoint {
            time_tick: 1000,
            value: -6.0,
        },
        AutoPoint {
            time_tick: 2000,
            value: -6.0,
        },
    ];
    TrimSession::new(7, 3, bounds, base)
}

#[test]
fn additive_trim_overlay_and_clamping() -> Result<(), TrimPassError> {
    let mut session = build_base_session()?;
    let pass_a = TrimPass::new(
        1,
        7,
        3,
        TrimRange::new(200, 1200)?,
        TrimCurveMode::Linear,
        TrimCombineMode::Additive,
        vec![
            TrimDeltaPoint {
                time_tick: 200,
                delta: 3.0,
            },
            TrimDeltaPoint {
                time_tick: 1200,
                delta: 3.0,
            },
        ],
    )?;
    let pass_b = TrimPass::new(
        2,
        7,
        3,
        TrimRange::new(500, 1000)?,
        TrimCurveMode::Step,
        TrimCombineMode::Additive,
        vec![
            TrimDeltaPoint {
                time_tick: 500,
                delta: 25.0,
            },
            TrimDeltaPoint {
                time_tick: 1000,
                delta: 25.0,
            },
        ],
    )?;
    session.add_pass(pass_a)?;
    session.add_pass(pass_b)?;

    let (val_outside, clamped_outside) = session.evaluate_effective(100);
    assert!((val_outside - (-9.6)).abs() < 1e-6);
    assert!(!clamped_outside);

    let (val_mid, clamped_mid) = session.evaluate_effective(750);
    assert!((val_mid - 12.0).abs() < 1e-9);
    assert!(clamped_mid);
    Ok(())
}

#[test]
fn multiplicative_trim_and_bypass_control() -> Result<(), TrimPassError> {
    let bounds = ParameterBounds::new(0.0, 2.0)?;
    let base = vec![
        AutoPoint {
            time_tick: 0,
            value: 1.0,
        },
        AutoPoint {
            time_tick: 1000,
            value: 1.0,
        },
    ];
    let mut session = TrimSession::new(1, 2, bounds, base)?;
    let pass = TrimPass::new(
        10,
        1,
        2,
        TrimRange::new(0, 1000)?,
        TrimCurveMode::Smooth,
        TrimCombineMode::Multiplicative,
        vec![
            TrimDeltaPoint {
                time_tick: 0,
                delta: 0.0,
            },
            TrimDeltaPoint {
                time_tick: 1000,
                delta: 0.5,
            },
        ],
    )?;
    session.add_pass(pass)?;

    let (mid_active, clamped) = session.evaluate_effective(500);
    assert!((mid_active - 1.25).abs() < 1e-6);
    assert!(!clamped);

    session.set_pass_state(10, TrimPassState::Bypassed)?;
    let (mid_bypass, _) = session.evaluate_effective(500);
    assert!((mid_bypass - 1.0).abs() < 1e-9);
    Ok(())
}

#[test]
fn coalesce_and_lossless_rollback_roundtrip() -> Result<(), TrimPassError> {
    let mut session = build_base_session()?;
    let original_fp = fingerprint_lane(&session.base_lane);
    let pass = TrimPass::new(
        5,
        7,
        3,
        TrimRange::new(0, 2000)?,
        TrimCurveMode::Linear,
        TrimCombineMode::Additive,
        vec![
            TrimDeltaPoint {
                time_tick: 0,
                delta: 2.0,
            },
            TrimDeltaPoint {
                time_tick: 1000,
                delta: 2.0,
            },
            TrimDeltaPoint {
                time_tick: 2000,
                delta: 2.0,
            },
        ],
    )?;
    session.add_pass(pass)?;
    assert_eq!(session.active_pass_count(), 1);

    let report = session.coalesce_active_passes_default()?;
    assert_eq!(report.merged_pass_count, 1);
    assert_eq!(session.active_pass_count(), 0);
    assert_ne!(report.fingerprint_before, report.fingerprint_after);
    assert!(!session.verify_lossless_roundtrip(report.snapshot_id)?);

    let (eval_after, _) = session.evaluate_effective(1000);
    assert!((eval_after - (-4.0)).abs() < 1e-6);

    let restored = session.rollback_to(report.snapshot_id)?;
    assert_eq!(fingerprint_lane(&restored), original_fp);
    assert_eq!(session.active_pass_count(), 1);
    assert!(session.verify_lossless_roundtrip(report.snapshot_id)?);
    Ok(())
}

#[test]
fn error_messages_are_chinese_and_inputs_validated() {
    let err_empty = TrimSession::new(
        1,
        1,
        ParameterBounds {
            min_value: 0.0,
            max_value: 1.0,
        },
        Vec::new(),
    );
    assert_eq!(err_empty, Err(TrimPassError::EmptyLane));

    let err_range = TrimRange::new(500, 100);
    assert_eq!(err_range, Err(TrimPassError::InvalidTimeRange));

    let err_bounds = ParameterBounds::new(10.0, 2.0);
    assert_eq!(err_bounds, Err(TrimPassError::InvalidBounds));

    let msg_delta = TrimPassError::InvalidDelta.to_string();
    assert!(msg_delta.contains("修剪偏移值"));
    assert!(msg_delta.contains("有限数值"));

    let msg_snap = TrimPassError::SnapshotNotFound.to_string();
    assert!(msg_snap.contains("回滚快照"));
}

#[test]
fn rejects_unsorted_points_duplicate_id_and_track_mismatch() -> Result<(), TrimPassError> {
    let mut session = build_base_session()?;
    let unsorted = TrimPass::new(
        1,
        7,
        3,
        TrimRange::new(0, 1000)?,
        TrimCurveMode::Linear,
        TrimCombineMode::Additive,
        vec![
            TrimDeltaPoint {
                time_tick: 500,
                delta: 1.0,
            },
            TrimDeltaPoint {
                time_tick: 200,
                delta: 2.0,
            },
        ],
    );
    assert_eq!(unsorted, Err(TrimPassError::UnsortedPoints));

    let wrong_track = TrimPass::new(
        2,
        99,
        3,
        TrimRange::new(0, 1000)?,
        TrimCurveMode::Linear,
        TrimCombineMode::Additive,
        vec![TrimDeltaPoint {
            time_tick: 100,
            delta: 1.0,
        }],
    )?;
    assert_eq!(
        session.add_pass(wrong_track),
        Err(TrimPassError::TrackMismatch)
    );

    let ok_pass = TrimPass::new(
        3,
        7,
        3,
        TrimRange::new(0, 1000)?,
        TrimCurveMode::Linear,
        TrimCombineMode::Additive,
        vec![TrimDeltaPoint {
            time_tick: 100,
            delta: 1.0,
        }],
    )?;
    session.add_pass(ok_pass.clone())?;
    assert_eq!(
        session.add_pass(ok_pass),
        Err(TrimPassError::DuplicatePassId)
    );
    Ok(())
}

#[test]
fn rejects_non_finite_delta_and_epsilon() -> Result<(), TrimPassError> {
    let mut session = build_base_session()?;
    let nan_pass = TrimPass::new(
        1,
        7,
        3,
        TrimRange::new(0, 1000)?,
        TrimCurveMode::Linear,
        TrimCombineMode::Additive,
        vec![TrimDeltaPoint {
            time_tick: 100,
            delta: f64::NAN,
        }],
    );
    assert_eq!(nan_pass, Err(TrimPassError::InvalidDelta));

    let inf_pass = TrimPass::new(
        2,
        7,
        3,
        TrimRange::new(0, 1000)?,
        TrimCurveMode::Linear,
        TrimCombineMode::Additive,
        vec![TrimDeltaPoint {
            time_tick: 100,
            delta: f64::INFINITY,
        }],
    );
    assert_eq!(inf_pass, Err(TrimPassError::InvalidDelta));

    assert_eq!(
        session.coalesce_active_passes(-0.1),
        Err(TrimPassError::InvalidEpsilon)
    );
    assert_eq!(
        session.coalesce_active_passes(f64::NAN),
        Err(TrimPassError::InvalidEpsilon)
    );
    Ok(())
}

#[test]
fn simplify_removes_collinear_points_during_coalesce() -> Result<(), TrimPassError> {
    let bounds = ParameterBounds::new(-60.0, 12.0)?;
    let base = vec![
        AutoPoint {
            time_tick: 0,
            value: 0.0,
        },
        AutoPoint {
            time_tick: 500,
            value: 0.0,
        },
        AutoPoint {
            time_tick: 1000,
            value: 0.0,
        },
        AutoPoint {
            time_tick: 1500,
            value: 0.0,
        },
        AutoPoint {
            time_tick: 2000,
            value: 0.0,
        },
    ];
    let mut session = TrimSession::new(1, 1, bounds, base)?;
    let pass = TrimPass::new(
        1,
        1,
        1,
        TrimRange::new(0, 2000)?,
        TrimCurveMode::Linear,
        TrimCombineMode::Additive,
        vec![
            TrimDeltaPoint {
                time_tick: 0,
                delta: 3.0,
            },
            TrimDeltaPoint {
                time_tick: 2000,
                delta: 3.0,
            },
        ],
    )?;
    session.add_pass(pass)?;
    let report = session.coalesce_active_passes(1e-6)?;
    assert!(report.removed_redundant_count >= 3);
    assert_eq!(report.output_point_count, 3);
    assert!((session.evaluate_base(2000) - 3.0).abs() < 1e-9);
    assert!(session.evaluate_base(2001).abs() < 1e-9);
    Ok(())
}

#[test]
fn remove_pass_and_unknown_snapshot_errors() -> Result<(), TrimPassError> {
    let mut session = build_base_session()?;
    let pass = TrimPass::new(
        42,
        7,
        3,
        TrimRange::new(100, 900)?,
        TrimCurveMode::Linear,
        TrimCombineMode::Additive,
        vec![TrimDeltaPoint {
            time_tick: 100,
            delta: 1.5,
        }],
    )?;
    session.add_pass(pass)?;
    let removed = session.remove_pass(42)?;
    assert_eq!(removed.pass_id, 42);
    assert_eq!(session.remove_pass(42), Err(TrimPassError::PassNotFound));
    assert_eq!(
        session.rollback_to(999),
        Err(TrimPassError::SnapshotNotFound)
    );
    Ok(())
}
