use super::{
    AudioClipGainSpec, ClipGainError, ClipGainRegistry, CurveShape, db_to_linear, linear_to_db,
};

fn make_clip() -> Result<AudioClipGainSpec, ClipGainError> {
    AudioClipGainSpec::new(
        "clip_vocal_01".to_string(),
        0xDEAD_BEEF,
        480_000,
        48_000,
        10.0,
        0.0,
    )
}

#[test]
fn db_and_linear_round_trip() -> Result<(), ClipGainError> {
    let lin = db_to_linear(6.020_599_913)?;
    assert!((lin - 2.0).abs() < 1.0e-6);
    let back = linear_to_db(lin)?;
    assert!((back - 6.020_599_913).abs() < 1.0e-5);
    assert_eq!(db_to_linear(-96.0)?, 0.0);
    assert_eq!(linear_to_db(0.0)?, -96.0);
    assert!(db_to_linear(25.0).is_err());
    assert!(linear_to_db(-0.1).is_err());
    Ok(())
}

#[test]
fn validation_errors_are_chinese() {
    let err = AudioClipGainSpec::new("".to_string(), 1, 100, 48_000, 1.0, 0.0);
    assert!(err.is_err());
    if let Err(e) = err {
        assert!(e.to_string().contains("音频片段标识"));
    }
    let bad_sr = AudioClipGainSpec::new("c1".to_string(), 1, 100, 0, 1.0, 0.0);
    assert!(bad_sr.is_err());
    if let Err(e) = bad_sr {
        assert!(e.to_string().contains("采样率"));
    }
}

#[test]
fn linear_and_step_hold_breakpoint_evaluation() -> Result<(), ClipGainError> {
    let mut clip = make_clip()?;
    clip.add_breakpoint(2.0, 0.0, CurveShape::Linear, 0.0)?;
    clip.add_breakpoint(4.0, 6.0, CurveShape::StepHold, 0.0)?;
    clip.add_breakpoint(6.0, -6.0, CurveShape::Linear, 0.0)?;

    let e_before = clip.eval_at_time(0.5)?;
    assert!((e_before.envelope_db - 0.0).abs() < 1.0e-9);

    let e_mid = clip.eval_at_time(3.0)?;
    assert!((e_mid.envelope_db - 3.0).abs() < 1.0e-6);

    let e_hold = clip.eval_at_time(5.5)?;
    assert!((e_hold.envelope_db - 6.0).abs() < 1.0e-6);

    let e_after = clip.eval_at_time(8.0)?;
    assert!((e_after.envelope_db - (-6.0)).abs() < 1.0e-6);
    Ok(())
}

#[test]
fn curved_shapes_are_monotonic_and_bounded() -> Result<(), ClipGainError> {
    let shapes = [
        CurveShape::Exponential,
        CurveShape::Logarithmic,
        CurveShape::SCurve,
    ];
    for shape in shapes {
        let mut clip = make_clip()?;
        clip.add_breakpoint(0.0, 0.0, shape, 0.25)?;
        clip.add_breakpoint(2.0, 12.0, CurveShape::Linear, 0.0)?;
        let mut prev = -1.0_f64;
        for step in 0..=20 {
            let t = step as f64 * 0.1;
            let val = clip.eval_at_time(t)?.envelope_db;
            assert!(val >= prev - 1.0e-9);
            assert!(val >= -1.0e-9 && val <= 12.0 + 1.0e-9);
            prev = val;
        }
    }
    Ok(())
}

#[test]
fn duplicate_and_move_breakpoint_enforced() -> Result<(), ClipGainError> {
    let mut clip = make_clip()?;
    let id1 = clip.add_breakpoint(1.0, -3.0, CurveShape::Linear, 0.0)?;
    let _id2 = clip.add_breakpoint(2.0, 3.0, CurveShape::Linear, 0.0)?;
    assert!(matches!(
        clip.add_breakpoint(1.0, 0.0, CurveShape::Linear, 0.0),
        Err(ClipGainError::DuplicateBreakpointTime(_))
    ));
    assert!(matches!(
        clip.move_breakpoint(id1, 2.0, 0.0),
        Err(ClipGainError::DuplicateBreakpointTime(_))
    ));
    clip.move_breakpoint(id1, 1.5, -1.5)?;
    assert!((clip.eval_at_time(1.5)?.envelope_db - (-1.5)).abs() < 1.0e-6);
    clip.set_breakpoint_curve(id1, CurveShape::SCurve, -0.2)?;
    clip.remove_breakpoint(id1)?;
    assert_eq!(clip.breakpoint_count(), 1);
    Ok(())
}

#[test]
fn handle_lifecycle_overlap_and_lock() -> Result<(), ClipGainError> {
    let mut clip = make_clip()?;
    let h1 = clip.add_handle("verse".to_string(), 1.0, 4.0, 3.0)?;
    assert!(matches!(
        clip.add_handle("overlap".to_string(), 3.0, 5.0, 1.0),
        Err(ClipGainError::OverlappingHandleRange { handle_id }) if handle_id == h1
    ));
    assert!((clip.eval_at_time(2.0)?.total_db - 3.0).abs() < 1.0e-6);
    assert!((clip.eval_at_time(4.5)?.total_db - 0.0).abs() < 1.0e-6);

    clip.nudge_handle_db(h1, 2.5)?;
    assert!((clip.eval_at_time(2.0)?.total_db - 5.5).abs() < 1.0e-6);

    clip.set_handle_locked(h1, true)?;
    assert!(matches!(
        clip.nudge_handle_db(h1, 1.0),
        Err(ClipGainError::HandleLocked(id)) if id == h1
    ));
    assert!(matches!(
        clip.set_handle_enabled(h1, false),
        Err(ClipGainError::HandleLocked(id)) if id == h1
    ));
    assert!(matches!(
        clip.remove_handle(h1),
        Err(ClipGainError::HandleLocked(id)) if id == h1
    ));

    clip.set_handle_locked(h1, false)?;
    clip.set_handle_enabled(h1, false)?;
    assert!((clip.eval_at_time(2.0)?.total_db - 0.0).abs() < 1.0e-6);
    clip.remove_handle(h1)?;
    assert_eq!(clip.handle_count(), 0);
    Ok(())
}

#[test]
fn bypass_and_clamp_behavior() -> Result<(), ClipGainError> {
    let mut clip = make_clip()?;
    clip.set_base_gain_db(20.0)?;
    clip.add_handle("boost".to_string(), 0.0, 5.0, 12.0)?;
    let clamped = clip.eval_at_time(2.0)?;
    assert!(clamped.clamped);
    assert!((clamped.total_db - 24.0).abs() < 1.0e-9);

    clip.set_bypassed(true);
    let bypassed = clip.eval_at_time(2.0)?;
    assert!(!bypassed.clamped);
    assert!((bypassed.linear_gain - 1.0).abs() < 1.0e-9);
    Ok(())
}

#[test]
fn non_destructive_block_and_smoothed_eval() -> Result<(), ClipGainError> {
    let mut clip = make_clip()?;
    clip.add_breakpoint(0.0, 0.0, CurveShape::StepHold, 0.0)?;
    clip.add_breakpoint(0.001, 6.0, CurveShape::Linear, 0.0)?;
    let input = vec![0.25_f64; 128];
    let original = input.clone();
    let mut output = vec![0.0_f64; 128];
    let report = clip.eval_block(0, &input, &mut output)?;
    assert_eq!(input, original);
    assert!(report.non_destructive_verified);
    assert_eq!(report.frames_processed, 128);
    assert!(report.peak_output_abs > report.peak_input_abs);

    let mut smooth_out = vec![0.0_f64; 128];
    let smooth_report = clip.eval_block_smoothed(0, &input, &mut smooth_out, 16)?;
    assert_eq!(smooth_report.frames_processed, 128);
    assert!(smooth_out[48] < output[48]);
    assert!(smooth_out[127] > smooth_out[48]);

    let mut bad_out = vec![0.0_f64; 2];
    assert!(matches!(
        clip.eval_block(0, &[0.0, f64::NAN], &mut bad_out),
        Err(ClipGainError::NonFiniteSample)
    ));
    Ok(())
}

#[test]
fn split_preserves_gain_continuity_and_handles() -> Result<(), ClipGainError> {
    let mut clip = make_clip()?;
    clip.add_breakpoint(0.0, -6.0, CurveShape::Linear, 0.0)?;
    clip.add_breakpoint(10.0, 6.0, CurveShape::Linear, 0.0)?;
    clip.add_handle("mid".to_string(), 2.0, 8.0, 3.0)?;

    let (left, right) = clip.split_at(5.0, "clip_vocal_02".to_string())?;
    assert!((left.eval_at_time(5.0)?.total_db - right.eval_at_time(0.0)?.total_db).abs() < 1.0e-6);
    assert_eq!(left.handle_count(), 1);
    assert_eq!(right.handle_count(), 1);
    assert!(left.audit_integrity().breakpoints_strictly_ordered);
    assert!(right.audit_integrity().handles_non_overlapping);
    Ok(())
}

#[test]
fn undo_redo_and_snapshot_mismatch() -> Result<(), ClipGainError> {
    let mut clip = make_clip()?;
    let initial_snap = clip.snapshot();
    clip.set_base_gain_db(6.0)?;
    let rev1 = clip.revision();
    clip.add_handle("h".to_string(), 0.0, 2.0, 3.0)?;
    assert_eq!(clip.handle_count(), 1);

    clip.undo()?;
    assert_eq!(clip.handle_count(), 0);
    assert_eq!(clip.revision(), rev1);

    clip.redo()?;
    assert_eq!(clip.handle_count(), 1);

    let mut wrong_snap = initial_snap.clone();
    wrong_snap.source_fingerprint = 0xCAFE_BABE;
    assert!(matches!(
        clip.restore_snapshot(&wrong_snap),
        Err(ClipGainError::SnapshotSourceMismatch { .. })
    ));

    clip.restore_snapshot(&initial_snap)?;
    assert!((clip.base_gain_db() - 0.0).abs() < 1.0e-9);
    assert_eq!(clip.handle_count(), 0);
    Ok(())
}

#[test]
fn registry_split_and_summary() -> Result<(), ClipGainError> {
    let mut reg = ClipGainRegistry::new();
    let mut clip = make_clip()?;
    clip.add_breakpoint(1.0, 2.0, CurveShape::Linear, 0.0)?;
    clip.add_handle("intro".to_string(), 0.0, 3.0, -1.5)?;
    reg.register_clip(clip)?;

    reg.split_clip("clip_vocal_01", 5.0, "clip_vocal_01_b".to_string())?;
    let summary = reg.summary();
    assert_eq!(summary.clip_count, 2);
    assert_eq!(summary.total_handles, 1);
    assert_eq!(summary.bypassed_count, 0);

    reg.get_clip_mut("clip_vocal_01")?.set_bypassed(true);
    assert_eq!(reg.summary().bypassed_count, 1);
    reg.remove_clip("clip_vocal_01_b")?;
    assert_eq!(reg.summary().clip_count, 1);
    Ok(())
}
