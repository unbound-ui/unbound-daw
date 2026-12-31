use super::*;

fn build_plan() -> Result<WarpPlan, StretchSpecError> {
    WarpPlan::new(
        TrackId(1),
        ClipId(10),
        48_000,
        48_000,
        0,
        1920,
        StretchPolicy::default(),
    )
}

#[test]
fn init_creates_pinned_boundaries_and_linear_mapping() -> Result<(), StretchSpecError> {
    let plan = build_plan()?;
    assert_eq!(plan.marker_count(), 2);
    assert_eq!(plan.transient_count(), 0);
    assert_eq!(plan.revision(), 0);
    let report = plan.validate()?;
    assert_eq!(report.segment_count, 1);
    assert!((report.min_ratio - 1.0).abs() < 1e-9);
    assert!((report.max_ratio - 1.0).abs() < 1e-9);
    assert!(report.is_monotonic);
    assert_eq!(plan.map_source_frame_to_tick(24_000), Some(960.0));
    assert_eq!(plan.map_tick_to_source_frame(960), Some(24_000.0));
    Ok(())
}

#[test]
fn rejects_invalid_initialization_parameters() {
    assert_eq!(
        WarpPlan::new(
            TrackId(1),
            ClipId(1),
            0,
            48_000,
            0,
            1920,
            StretchPolicy::default(),
        ),
        Err(StretchSpecError::SampleRateInvalid)
    );
    assert_eq!(
        WarpPlan::new(
            TrackId(1),
            ClipId(1),
            48_000,
            0,
            0,
            1920,
            StretchPolicy::default(),
        ),
        Err(StretchSpecError::InvalidSourceLength)
    );
    assert_eq!(
        WarpPlan::new(
            TrackId(1),
            ClipId(1),
            48_000,
            48_000,
            1000,
            1000,
            StretchPolicy::default(),
        ),
        Err(StretchSpecError::InvalidTargetRange)
    );
}

#[test]
fn insert_move_remove_marker_with_ratio_and_order_guards() -> Result<(), StretchSpecError> {
    let mut plan = build_plan()?;
    let m1 = plan.insert_marker(24_000, 1000, WarpAnchorKind::Free)?;
    assert_eq!(plan.marker_count(), 3);
    assert_eq!(plan.revision(), 1);

    let dup_err = plan.insert_marker(24_000, 1020, WarpAnchorKind::Free);
    assert_eq!(
        dup_err,
        Err(StretchSpecError::DuplicateMarkerPosition {
            source_frame: 24_000
        })
    );

    let ratio_err = plan.insert_marker(12_000, 990, WarpAnchorKind::Free);
    assert!(matches!(
        ratio_err,
        Err(StretchSpecError::StretchRatioOutOfBounds { .. })
    ));

    plan.move_marker(m1, 900)?;
    assert_eq!(plan.map_source_frame_to_tick(24_000), Some(900.0));

    plan.set_marker_pinned(m1, true)?;
    assert_eq!(
        plan.move_marker(m1, 950),
        Err(StretchSpecError::ProtectedAnchor(m1.0))
    );
    assert_eq!(
        plan.remove_marker(m1),
        Err(StretchSpecError::ProtectedAnchor(m1.0))
    );

    plan.set_marker_pinned(m1, false)?;
    let removed = plan.remove_marker(m1)?;
    assert_eq!(removed.id, m1);
    assert_eq!(plan.marker_count(), 2);
    Ok(())
}

#[test]
fn promote_transients_and_quantize_to_grid() -> Result<(), StretchSpecError> {
    let mut plan = build_plan()?;
    let t1 = plan.register_transient(12_000, 0.9, TransientSource::AutoDetected)?;
    let t2 = plan.register_transient(24_000, 0.4, TransientSource::UserPlaced)?;
    let _t3 = plan.register_transient(36_000, 0.85, TransientSource::AutoDetected)?;
    plan.toggle_transient(t2, false)?;
    assert_eq!(plan.transient_count(), 3);

    let promoted = plan.promote_transients_to_markers(0.7)?;
    assert_eq!(promoted, 2);
    assert_eq!(plan.marker_count(), 4);

    let mut q_plan = build_plan()?;
    let m1 = q_plan.insert_marker(12_000, 492, WarpAnchorKind::Free)?;
    let m2 = q_plan.insert_marker(24_000, 995, WarpAnchorKind::Free)?;
    let report = q_plan.quantize_markers_to_grid(240, 1.0, true)?;
    assert_eq!(report.evaluated_markers, 2);
    assert_eq!(report.aligned_markers, 1);
    assert_eq!(report.skipped_out_of_bounds, 1);
    assert_eq!(report.max_delta_ticks, 12);
    assert_eq!(q_plan.map_source_frame_to_tick(12_000), Some(480.0));
    assert_eq!(q_plan.map_source_frame_to_tick(24_000), Some(995.0));

    let segs = q_plan.compiled_segments();
    assert_eq!(segs.len(), 3);
    assert_eq!(m1.0 < m2.0, true);
    assert_eq!(t1.0 < t2.0, true);
    Ok(())
}

#[test]
fn undo_redo_and_reset_restore_exact_state() -> Result<(), StretchSpecError> {
    let mut plan = build_plan()?;
    let initial = plan.snapshot();

    let m1 = plan.insert_marker(16_000, 680, WarpAnchorKind::Free)?;
    let _m2 = plan.insert_marker(32_000, 1240, WarpAnchorKind::Quantized)?;
    let after_edits = plan.snapshot();

    plan.reset_to_linear()?;
    assert_eq!(plan.marker_count(), 2);

    plan.undo()?;
    assert_eq!(plan.snapshot(), after_edits);

    plan.undo()?;
    plan.undo()?;
    assert_eq!(plan.snapshot(), initial);

    assert_eq!(plan.undo(), Err(StretchSpecError::NothingToUndo));

    plan.redo()?;
    assert_eq!(plan.marker_count(), 3);
    plan.redo()?;
    assert_eq!(plan.snapshot(), after_edits);
    assert_eq!(plan.remove_marker(m1)?.id, m1);
    Ok(())
}

#[test]
fn error_messages_and_labels_are_simplified_chinese() {
    let samples = [
        StretchSpecError::InvalidSourceLength.to_string(),
        StretchSpecError::InvalidTargetRange.to_string(),
        StretchSpecError::SampleRateInvalid.to_string(),
        StretchSpecError::NonFiniteParameter { field: "ratio" }.to_string(),
        StretchSpecError::SensitivityOutOfRange.to_string(),
        StretchSpecError::QuantizeStrengthOutOfRange.to_string(),
        StretchSpecError::InvalidGridDivision.to_string(),
        StretchSpecError::InvalidRatioBounds.to_string(),
        StretchSpecError::StretchRatioOutOfBounds {
            ratio_milli: 5000,
            min_milli: 250,
            max_milli: 4000,
        }
        .to_string(),
        StretchSpecError::MarkerNotFound(7).to_string(),
        StretchSpecError::TransientNotFound(9).to_string(),
        StretchSpecError::DuplicateMarkerPosition { source_frame: 1200 }.to_string(),
        StretchSpecError::AnchorOrderViolation.to_string(),
        StretchSpecError::MarkerLimitReached { max: 2048 }.to_string(),
        StretchSpecError::TransientLimitReached { max: 4096 }.to_string(),
        StretchSpecError::ProtectedAnchor(1).to_string(),
        StretchSpecError::RevisionConflict {
            expected: 2,
            actual: 3,
        }
        .to_string(),
        StretchSpecError::NothingToUndo.to_string(),
        StretchSpecError::NothingToRedo.to_string(),
        StretchSpecError::TickOverflow.to_string(),
        StretchSpecError::FrameOverflow.to_string(),
        WarpAlgorithm::Rhythmic.label_zh().to_owned(),
        TransientSource::AutoDetected.label_zh().to_owned(),
        WarpAnchorKind::TransientLocked.label_zh().to_owned(),
    ];
    for text in samples {
        assert!(text.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}
