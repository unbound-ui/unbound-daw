use super::*;

fn sample_config() -> ElasticClipConfig {
    ElasticClipConfig {
        algorithm: ElasticAlgorithmKind::Rhythmic,
        sample_rate_hz: 48_000,
        ppq: 960,
        bpm: 120.0,
        min_ratio: 0.25,
        max_ratio: 4.0,
        pitch_shift_semitones: 0.0,
        formant_shift_semitones: 0.0,
        preserve_transient_attack_ms: 8.0,
        snap_mode: AnchorSnapMode::TransientThenGrid,
        snap_radius_frames: 2_048,
        max_markers: 64,
        max_transients: 128,
    }
}

fn build_registry_with_clip()
-> Result<(ElasticAnchorSpecRegistry, ElasticClipId), ElasticStretchError> {
    let mut registry = ElasticAnchorSpecRegistry::default();
    let clip_id = ElasticClipId(10);
    let map = ElasticClipAnchorMap::new_with_boundaries(
        clip_id,
        ElasticTrackId(1),
        96_000,
        1_920,
        StretchMarkerId(1),
        StretchMarkerId(2),
        sample_config(),
    )?;
    registry.insert_clip(map)?;
    Ok((registry, clip_id))
}

#[test]
fn enum_labels_are_simplified_chinese() {
    assert_eq!(ElasticAlgorithmKind::Polyphonic.label_zh(), "复音弹性");
    assert_eq!(ElasticAlgorithmKind::Rhythmic.label_zh(), "节奏鼓组");
    assert_eq!(ElasticAlgorithmKind::Monophonic.label_zh(), "单音旋律");
    assert_eq!(ElasticAlgorithmKind::Varispeed.label_zh(), "变速变调");
    assert_eq!(ElasticAlgorithmKind::XFormOffline.label_zh(), "离线母带");

    assert_eq!(StretchMarkerLockMode::Unlocked.label_zh(), "未锁定");
    assert_eq!(
        StretchMarkerLockMode::TransientLocked.label_zh(),
        "瞬态锁定"
    );
    assert_eq!(StretchMarkerLockMode::GridPinned.label_zh(), "网格锚定");
    assert_eq!(StretchMarkerLockMode::Frozen.label_zh(), "完全冻结");

    assert_eq!(AnchorSnapMode::Off.label_zh(), "关闭吸附");
    assert_eq!(AnchorSnapMode::TransientOnly.label_zh(), "仅吸附瞬态");
    assert_eq!(AnchorSnapMode::GridOnly.label_zh(), "仅吸附网格");
    assert_eq!(
        AnchorSnapMode::TransientThenGrid.label_zh(),
        "优先瞬态再吸附网格"
    );
}

#[test]
fn creates_boundary_anchors_with_unity_ratio() -> Result<(), ElasticStretchError> {
    let (registry, clip_id) = build_registry_with_clip()?;
    let clip = registry.get_clip(clip_id)?;
    let segments = clip.compute_segments()?;
    assert_eq!(segments.len(), 1);
    assert_eq!(segments[0].source_start_frame, 0);
    assert_eq!(segments[0].source_end_frame, 96_000);
    assert_eq!(segments[0].timeline_start_tick, 1_920);
    assert_eq!(segments[0].timeline_end_tick, 5_760);
    assert!((segments[0].stretch_ratio - 1.0).abs() < 1e-6);
    Ok(())
}

#[test]
fn rejects_invalid_config_and_sensitivity() {
    let mut cfg = sample_config();
    cfg.sample_rate_hz = 0;
    assert!(matches!(
        validate_config(&cfg),
        Err(ElasticStretchError::InvalidSampleRate { .. })
    ));

    let mut cfg_bpm = sample_config();
    cfg_bpm.bpm = f64::NAN;
    assert!(matches!(
        validate_config(&cfg_bpm),
        Err(ElasticStretchError::InvalidBpm { .. })
    ));

    let mut cfg_ratio = sample_config();
    cfg_ratio.min_ratio = 2.0;
    cfg_ratio.max_ratio = 1.0;
    assert!(matches!(
        validate_config(&cfg_ratio),
        Err(ElasticStretchError::InvalidRatioBounds { .. })
    ));

    let mut cfg_formant = sample_config();
    cfg_formant.formant_shift_semitones = 18.0;
    assert!(matches!(
        validate_config(&cfg_formant),
        Err(ElasticStretchError::FormantShiftOutOfRange { .. })
    ));

    let sens = TransientDetectionSensitivity {
        threshold_db: -70.0,
        min_gap_frames: 512,
        high_pass_hz: 80.0,
    };
    assert!(matches!(
        validate_sensitivity(&sens),
        Err(ElasticStretchError::InvalidDetectionThreshold { .. })
    ));
}

#[test]
fn snaps_new_marker_to_transient_and_locks_both() -> Result<(), ElasticStretchError> {
    let (mut registry, clip_id) = build_registry_with_clip()?;
    let r1 = registry.register_transient(
        clip_id,
        TransientCandidate {
            id: TransientId(100),
            source_frame: 48_000,
            strength: 0.9,
            confidence: 0.95,
            is_locked: false,
            linked_marker_id: None,
        },
    )?;
    let r2 = registry.add_marker(AddMarkerRequest {
        clip_id,
        expected_revision: r1,
        marker_id: StretchMarkerId(3),
        source_frame: 48_600,
        timeline_tick: 4_080,
        grid_ticks: Some(480),
        lock_mode: StretchMarkerLockMode::Unlocked,
    })?;
    assert_eq!(r2, 2);

    let clip = registry.get_clip(clip_id)?;
    let marker = clip
        .markers
        .get(&StretchMarkerId(3))
        .ok_or(ElasticStretchError::MarkerNotFound { marker_id: 3 })?;
    assert_eq!(marker.source_frame, 48_000);
    assert_eq!(marker.linked_transient_id, Some(TransientId(100)));
    assert_eq!(marker.lock_mode, StretchMarkerLockMode::TransientLocked);

    let err = registry.move_marker(clip_id, r2, StretchMarkerId(3), 3_840, None);
    assert!(matches!(
        err,
        Err(ElasticStretchError::MarkerLocked { marker_id: 3 })
    ));

    let r3 = registry.unlock_transient(clip_id, StretchMarkerId(3))?;
    let r4 = registry.move_marker(clip_id, r3, StretchMarkerId(3), 3_840, Some(240))?;
    assert!(r4 > r3);
    Ok(())
}

#[test]
fn protects_boundary_anchors_and_checks_monotonicity() -> Result<(), ElasticStretchError> {
    let (mut registry, clip_id) = build_registry_with_clip()?;
    let err = registry.remove_marker(clip_id, StretchMarkerId(1));
    assert!(matches!(
        err,
        Err(ElasticStretchError::BoundaryAnchorProtected { marker_id: 1 })
    ));

    let err_order = registry.add_marker(AddMarkerRequest {
        clip_id,
        expected_revision: 0,
        marker_id: StretchMarkerId(9),
        source_frame: 48_000,
        timeline_tick: 5_760,
        grid_ticks: None,
        lock_mode: StretchMarkerLockMode::Unlocked,
    });
    assert!(matches!(
        err_order,
        Err(ElasticStretchError::MonotonicOrderViolated { .. })
    ));
    Ok(())
}

#[test]
fn maps_source_frames_and_timeline_ticks_round_trip() -> Result<(), ElasticStretchError> {
    let (mut registry, clip_id) = build_registry_with_clip()?;
    registry.add_marker(AddMarkerRequest {
        clip_id,
        expected_revision: 0,
        marker_id: StretchMarkerId(3),
        source_frame: 48_000,
        timeline_tick: 4_320,
        grid_ticks: None,
        lock_mode: StretchMarkerLockMode::Unlocked,
    })?;
    let clip = registry.get_clip(clip_id)?;
    let tick = clip.map_source_frame_to_timeline_tick(24_000)?;
    assert_eq!(tick, 3_120);
    let back_frame = clip.map_timeline_tick_to_source_frame(tick)?;
    assert_eq!(back_frame, 24_000);
    Ok(())
}

#[test]
fn quantizes_unlocked_markers_and_supports_full_undo_redo() -> Result<(), ElasticStretchError> {
    let (mut registry, clip_id) = build_registry_with_clip()?;
    let r1 = registry.add_marker(AddMarkerRequest {
        clip_id,
        expected_revision: 0,
        marker_id: StretchMarkerId(3),
        source_frame: 48_000,
        timeline_tick: 3_950,
        grid_ticks: None,
        lock_mode: StretchMarkerLockMode::Unlocked,
    })?;
    let before_quantize = registry.get_clip(clip_id)?.clone();
    let adjusted = registry.quantize_markers_to_grid(clip_id, 480, 1.0)?;
    assert_eq!(adjusted, 1);
    let after_clip = registry.get_clip(clip_id)?;
    let tick = after_clip
        .markers
        .get(&StretchMarkerId(3))
        .ok_or(ElasticStretchError::MarkerNotFound { marker_id: 3 })?
        .timeline_tick;
    assert_eq!(tick, 3_840);
    assert_eq!(after_clip.revision, r1 + 1);

    let undo_label = registry.undo()?;
    assert_eq!(undo_label, "量化弹性锚点到网格");
    assert_eq!(registry.get_clip(clip_id)?, &before_quantize);

    let redo_label = registry.redo()?;
    assert_eq!(redo_label, "量化弹性锚点到网格");
    let replayed_tick = registry
        .get_clip(clip_id)?
        .markers
        .get(&StretchMarkerId(3))
        .ok_or(ElasticStretchError::MarkerNotFound { marker_id: 3 })?
        .timeline_tick;
    assert_eq!(replayed_tick, 3_840);
    Ok(())
}

#[test]
fn detects_overstretched_segments_and_resets_unity() -> Result<(), ElasticStretchError> {
    let (mut registry, clip_id) = build_registry_with_clip()?;
    registry.add_marker(AddMarkerRequest {
        clip_id,
        expected_revision: 0,
        marker_id: StretchMarkerId(3),
        source_frame: 48_000,
        timeline_tick: 4_800,
        grid_ticks: None,
        lock_mode: StretchMarkerLockMode::Unlocked,
    })?;
    let clip = registry.get_clip(clip_id)?;
    let over = clip.detect_overstretched_segments(0.8, 1.25)?;
    assert_eq!(over.len(), 2);

    let summary = clip.audit_summary()?;
    assert_eq!(summary.marker_count, 3);
    assert_eq!(summary.segment_count, 2);
    assert_eq!(summary.total_timeline_ticks, 3_840);

    let r_reset = registry.reset_clip_to_unity(clip_id)?;
    assert!(r_reset >= 2);
    let over_after = registry
        .get_clip(clip_id)?
        .detect_overstretched_segments(0.95, 1.05)?;
    assert!(over_after.is_empty());
    Ok(())
}

#[test]
fn lock_transient_explicitly_and_query_window() -> Result<(), ElasticStretchError> {
    let (mut registry, clip_id) = build_registry_with_clip()?;
    let r1 = registry.register_transient(
        clip_id,
        TransientCandidate {
            id: TransientId(7),
            source_frame: 24_000,
            strength: 0.75,
            confidence: 0.85,
            is_locked: false,
            linked_marker_id: None,
        },
    )?;
    let _r2 = registry.add_marker(AddMarkerRequest {
        clip_id,
        expected_revision: r1,
        marker_id: StretchMarkerId(5),
        source_frame: 24_000,
        timeline_tick: 2_880,
        grid_ticks: None,
        lock_mode: StretchMarkerLockMode::Unlocked,
    })?;
    let _r3 = registry.lock_transient_to_marker(clip_id, StretchMarkerId(5), TransientId(7))?;
    let clip = registry.get_clip(clip_id)?;
    let ids = clip.markers_in_source_window(10_000, 50_000)?;
    assert_eq!(ids, vec![StretchMarkerId(5)]);

    let summary = clip.audit_summary()?;
    assert_eq!(summary.locked_marker_count, 1);
    assert_eq!(summary.locked_transient_count, 1);
    Ok(())
}

#[test]
fn error_display_messages_are_chinese() {
    let err = ElasticStretchError::OutOfRangeRatio {
        ratio: 5.5,
        min_ratio: 0.25,
        max_ratio: 4.0,
    };
    let text = format!("{err}");
    assert!(text.contains("局部拉伸倍率"));
    assert!(text.contains("超出允许范围"));

    let rev_err = ElasticStretchError::RevisionConflict {
        expected: 2,
        actual: 5,
    };
    assert!(format!("{rev_err}").contains("弹性编辑修订号冲突"));
}
