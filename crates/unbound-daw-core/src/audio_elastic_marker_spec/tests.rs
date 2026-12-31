use super::{
    DEFAULT_MAX_MARKERS_PER_CLIP, DEFAULT_MAX_STRETCH_RATIO, DEFAULT_MAX_UNDO_DEPTH,
    DEFAULT_MIN_MARKER_SPACING_SAMPLES, DEFAULT_MIN_STRETCH_RATIO, DEFAULT_SAFE_MAX_STRETCH_RATIO,
    DEFAULT_SAFE_MIN_STRETCH_RATIO, DEFAULT_WARN_MAX_STRETCH_RATIO, DEFAULT_WARN_MIN_STRETCH_RATIO,
    ElasticClipSnapshot, ElasticMarker, ElasticMarkerError, ElasticMarkerSpecState,
    ElasticSnapshotHistory, MarkerConstraintConfig, MarkerKind, RatioQualityBand,
    SPEC_SCHEMA_VERSION, StretchRatioPolicy,
};

fn build_default_state(clip_len: u64) -> Result<ElasticMarkerSpecState, ElasticMarkerError> {
    let config = MarkerConstraintConfig::commercial_default();
    ElasticMarkerSpecState::new(clip_len, config)
}

#[test]
fn defaults_and_constants_are_coherent() -> Result<(), ElasticMarkerError> {
    assert_eq!(SPEC_SCHEMA_VERSION, 1);
    assert!(DEFAULT_MIN_MARKER_SPACING_SAMPLES > 0);
    assert!(DEFAULT_MIN_STRETCH_RATIO < DEFAULT_SAFE_MIN_STRETCH_RATIO);
    assert!(DEFAULT_SAFE_MIN_STRETCH_RATIO < DEFAULT_WARN_MIN_STRETCH_RATIO);
    assert!(DEFAULT_WARN_MAX_STRETCH_RATIO < DEFAULT_SAFE_MAX_STRETCH_RATIO);
    assert!(DEFAULT_SAFE_MAX_STRETCH_RATIO < DEFAULT_MAX_STRETCH_RATIO);
    assert!(DEFAULT_MAX_MARKERS_PER_CLIP >= 2);
    assert!(DEFAULT_MAX_UNDO_DEPTH > 0);

    let wide = StretchRatioPolicy::wide_creative();
    wide.validate()?;
    let commercial = StretchRatioPolicy::commercial_default();
    commercial.validate()?;
    Ok(())
}

#[test]
fn boundary_anchors_are_locked_and_protected() -> Result<(), ElasticMarkerError> {
    let mut state = build_default_state(48_000)?;
    assert_eq!(state.clip_length_samples(), 48_000);
    assert_eq!(state.config().min_source_spacing_samples, 128);
    assert_eq!(state.markers().len(), 2);
    assert!(state.markers()[0].is_boundary_anchor());
    assert!(state.markers()[1].is_boundary_anchor());
    assert!(state.markers()[0].locked);
    assert!(state.markers()[1].locked);

    let move_err = state.move_marker_target(1, 500);
    assert_eq!(move_err, Err(ElasticMarkerError::AnchorLocked { id: 1 }));
    let remove_err = state.remove_marker(2);
    assert_eq!(remove_err, Err(ElasticMarkerError::AnchorLocked { id: 2 }));

    state.set_boundary_anchors_locked(false)?;
    assert!(!state.markers()[0].locked);
    assert_eq!(
        state.move_marker_target(1, 100),
        Err(ElasticMarkerError::AnchorLocked { id: 1 })
    );
    state.set_boundary_anchors_locked(true)?;
    assert!(state.markers()[0].locked);
    Ok(())
}

#[test]
fn monotonic_and_spacing_constraints_reject_invalid_inserts() -> Result<(), ElasticMarkerError> {
    let mut state = build_default_state(10_000)?;
    let first_id = state.insert_transient(2_000, 2_000)?;
    assert_eq!(first_id, 3);
    assert_eq!(state.revision(), 1);

    let too_close = state.insert_transient(2_064, 2_100);
    assert!(matches!(
        too_close,
        Err(ElasticMarkerError::MarkerSpacingViolation { .. })
    ));

    let non_monotonic_target = state.insert_transient(3_000, 1_500);
    assert!(matches!(
        non_monotonic_target,
        Err(ElasticMarkerError::NonMonotonicMarkerOrder { .. })
    ));

    let out_of_bounds = state.insert_transient(12_000, 12_000);
    assert!(matches!(
        out_of_bounds,
        Err(ElasticMarkerError::MarkerOutOfClipBounds { .. })
    ));

    let second_id = state.insert_transient(5_000, 5_000)?;
    assert_eq!(second_id, 4);
    assert_eq!(state.markers().len(), 4);
    Ok(())
}

#[test]
fn ratio_clamp_prevents_extreme_tearing_distortion() -> Result<(), ElasticMarkerError> {
    let policy = StretchRatioPolicy::commercial_default();

    let transparent = policy.clamp_ratio(1.0)?;
    assert!(!transparent.was_clamped);
    assert_eq!(transparent.quality_band, RatioQualityBand::Transparent);

    let audible = policy.clamp_ratio(1.8)?;
    assert!(!audible.was_clamped);
    assert_eq!(audible.quality_band, RatioQualityBand::AudibleArtifact);

    let clamped_low = policy.clamp_ratio(0.1)?;
    assert!(clamped_low.was_clamped);
    assert_eq!(clamped_low.applied_ratio, policy.min_ratio);
    assert_eq!(
        clamped_low.quality_band,
        RatioQualityBand::ClampedToSafeBound
    );

    let clamped_high = policy.clamp_ratio(9.0)?;
    assert!(clamped_high.was_clamped);
    assert_eq!(clamped_high.applied_ratio, policy.max_ratio);
    assert_eq!(
        clamped_high.quality_band,
        RatioQualityBand::ClampedToSafeBound
    );

    assert_eq!(
        policy.clamp_ratio(f64::NAN),
        Err(ElasticMarkerError::NonFiniteRatio)
    );
    assert_eq!(
        policy.compute_segment_ratio(0, 100),
        Err(ElasticMarkerError::SegmentDurationZero)
    );

    let mut state = build_default_state(20_000)?;
    let mid_id = state.insert_transient(10_000, 10_000)?;
    let outcome = state.move_marker_target(mid_id, 19_500)?;
    assert!(outcome.was_clamped);
    assert_eq!(outcome.quality_band, RatioQualityBand::ClampedToSafeBound);
    let moved = state.markers()[1].target_sample;
    assert_eq!(moved, 15_000);

    let segments = state.evaluate_segments()?;
    assert_eq!(segments.len(), 2);
    assert_eq!(segments[0].start_marker_id, 1);
    assert_eq!(segments[0].end_marker_id, mid_id);
    assert_eq!(segments[0].source_span_samples, 10_000);
    assert_eq!(segments[0].target_span_samples, 15_000);
    assert!(!segments[0].was_clamped);
    Ok(())
}

#[test]
fn snapshot_undo_redo_contract_and_schema_guard() -> Result<(), ElasticMarkerError> {
    let mut state = build_default_state(16_000)?;
    let mut history = ElasticSnapshotHistory::new(2);
    assert!(!history.can_undo());
    assert!(!history.can_redo());
    assert_eq!(
        history.undo(&mut state),
        Err(ElasticMarkerError::UndoStackEmpty)
    );
    assert_eq!(
        history.redo(&mut state),
        Err(ElasticMarkerError::RedoStackEmpty)
    );

    history.record_before_edit(state.create_snapshot());
    let m1 = state.insert_transient(4_000, 4_000)?;
    history.record_before_edit(state.create_snapshot());
    let m2 = state.insert_transient(8_000, 8_000)?;
    history.record_before_edit(state.create_snapshot());
    let m3 = state.insert_transient(12_000, 12_000)?;

    assert_eq!(history.undo_len(), 2);
    assert_eq!(state.markers().len(), 5);

    history.undo(&mut state)?;
    assert_eq!(state.markers().len(), 4);
    assert!(history.can_redo());
    assert_eq!(history.redo_len(), 1);

    history.redo(&mut state)?;
    assert_eq!(state.markers().len(), 5);

    state.remove_marker(m3)?;
    assert_eq!(state.markers().len(), 4);
    assert_eq!(m1, 3);
    assert_eq!(m2, 4);

    let bad_snapshot = ElasticClipSnapshot {
        schema_version: 99,
        revision: 0,
        clip_length_samples: 16_000,
        next_marker_id: 3,
        markers: Vec::new(),
    };
    let err = state.restore_snapshot(&bad_snapshot);
    assert_eq!(
        err,
        Err(ElasticMarkerError::InvalidSchemaVersion {
            expected: 1,
            actual: 99
        })
    );
    assert_eq!(state.markers().len(), 4);

    let dup_snapshot = ElasticClipSnapshot {
        schema_version: SPEC_SCHEMA_VERSION,
        revision: 0,
        clip_length_samples: 16_000,
        next_marker_id: 3,
        markers: vec![
            ElasticMarker {
                id: 1,
                source_sample: 0,
                target_sample: 0,
                kind: MarkerKind::StartAnchor,
                locked: true,
            },
            ElasticMarker {
                id: 1,
                source_sample: 16_000,
                target_sample: 16_000,
                kind: MarkerKind::EndAnchor,
                locked: true,
            },
        ],
    };
    assert_eq!(
        state.restore_snapshot(&dup_snapshot),
        Err(ElasticMarkerError::DuplicateMarkerId { id: 1 })
    );
    Ok(())
}

#[test]
fn all_error_messages_are_chinese_and_non_empty() {
    let errors = [
        ElasticMarkerError::EmptyClipRange,
        ElasticMarkerError::InvalidSpacingConstraint,
        ElasticMarkerError::InvalidStretchRatioBounds,
        ElasticMarkerError::InvalidMarkerLimit,
        ElasticMarkerError::InvalidSchemaVersion {
            expected: 1,
            actual: 2,
        },
        ElasticMarkerError::NonFiniteRatio,
        ElasticMarkerError::NonMonotonicMarkerOrder {
            index: 1,
            previous_sample: 500,
            current_sample: 400,
        },
        ElasticMarkerError::MarkerSpacingViolation {
            index: 1,
            gap_samples: 10,
            min_spacing_samples: 128,
        },
        ElasticMarkerError::MarkerOutOfClipBounds {
            index: 1,
            sample: 900,
            clip_length_samples: 500,
        },
        ElasticMarkerError::MarkerLimitExceeded {
            count: 9,
            max_count: 8,
        },
        ElasticMarkerError::DuplicateMarkerId { id: 1 },
        ElasticMarkerError::MarkerNotFound { id: 99 },
        ElasticMarkerError::AnchorLocked { id: 1 },
        ElasticMarkerError::MissingBoundaryAnchor,
        ElasticMarkerError::InvalidBoundaryAnchorPosition,
        ElasticMarkerError::SegmentDurationZero,
        ElasticMarkerError::UndoStackEmpty,
        ElasticMarkerError::RedoStackEmpty,
        ElasticMarkerError::InfeasibleTargetRange,
    ];
    for err in errors {
        let rendered = err.to_string();
        assert!(!rendered.is_empty());
        assert!(
            rendered
                .chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
    }
}
