use super::*;

fn sample_clip(track_id: u64, clip_id: u64, markers: Vec<WarpMarker>) -> ElasticWarpClipSpec {
    let mut warp_markers = BTreeMap::new();
    for m in markers {
        warp_markers.insert(m.id, m);
    }
    let mut transients = BTreeMap::new();
    transients.insert(
        TransientId(10),
        TransientMarker {
            id: TransientId(10),
            source_frame: 24_000,
            confidence: 0.95,
            energy_db: -3.2,
            lock_mode: TransientLockMode::HardPhaseLock,
            phase_group: Some(PhaseLockGroupId(1)),
            is_downbeat: true,
        },
    );
    transients.insert(
        TransientId(20),
        TransientMarker {
            id: TransientId(20),
            source_frame: 48_000,
            confidence: 0.88,
            energy_db: -6.0,
            lock_mode: TransientLockMode::SoftSnap,
            phase_group: Some(PhaseLockGroupId(1)),
            is_downbeat: false,
        },
    );
    ElasticWarpClipSpec {
        track_id: TrackId(track_id),
        clip_id: ClipId(clip_id),
        sample_rate_hz: 48_000,
        source_length_frames: 96_000,
        timeline_origin_frame: 0,
        algorithm: ElasticAlgorithm::Rhythmic,
        min_stretch_ratio: 0.5,
        max_stretch_ratio: 2.0,
        track_frozen: false,
        transients,
        warp_markers,
    }
}

fn marker(id: u64, source: u64, target: u64, locked: bool) -> WarpMarker {
    WarpMarker {
        id: WarpMarkerId(id),
        source_frame: source,
        target_timeline_frame: target,
        bound_transient: None,
        locked,
        curve_tension: 0.0,
    }
}

#[test]
fn register_and_validate_segment_metrics() {
    let mut registry = ElasticWarpRegistry::new();
    let clip = sample_clip(
        1,
        100,
        vec![
            marker(1, 0, 0, true),
            marker(2, 48_000, 72_000, false),
            marker(3, 96_000, 96_000, true),
        ],
    );
    assert!(registry.register_clip(clip).is_ok());

    let segments = registry.validate_clip(TrackId(1), ClipId(100));
    assert!(segments.is_ok());
    if let Ok(segs) = segments {
        assert_eq!(segs.len(), 2);
        assert!((segs[0].stretch_ratio - 1.5).abs() < 1e-9);
        assert!((segs[1].stretch_ratio - 0.5).abs() < 1e-9);
    }

    let report = registry.build_clip_report(TrackId(1), ClipId(100));
    assert!(report.is_ok());
    if let Ok(rep) = report {
        assert_eq!(rep.segment_count, 2);
        assert_eq!(rep.locked_marker_count, 2);
        assert_eq!(rep.algorithm_label_zh, "节奏瞬态保持");
        assert!(rep.is_compliant);
    }
}

#[test]
fn rejects_non_monotonic_and_out_of_range_stretch() {
    let mut registry = ElasticWarpRegistry::new();
    let bad_order = sample_clip(
        1,
        1,
        vec![marker(1, 0, 0, false), marker(2, 24_000, 0, false)],
    );
    assert!(matches!(
        registry.register_clip(bad_order),
        Err(ElasticWarpError::NonMonotonicTimelineOrder(_, _))
    ));

    let too_stretched = sample_clip(
        1,
        2,
        vec![marker(1, 0, 0, false), marker(2, 10_000, 30_000, false)],
    );
    assert!(matches!(
        registry.register_clip(too_stretched),
        Err(ElasticWarpError::StretchRatioOutOfRange { .. })
    ));
}

#[test]
fn undo_redo_roundtrip_preserves_canonical_digest() {
    let mut registry = ElasticWarpRegistry::new();
    let clip = sample_clip(
        1,
        10,
        vec![marker(1, 0, 0, true), marker(2, 96_000, 96_000, true)],
    );
    assert!(registry.register_clip(clip).is_ok());
    let initial_digest = registry.canonical_digest();
    assert_eq!(registry.revision(), 0);

    let insert_res = registry.insert_or_move_warp_marker(
        TrackId(1),
        ClipId(10),
        marker(3, 48_000, 52_000, false),
    );
    assert!(insert_res.is_ok());
    assert_eq!(registry.revision(), 1);
    assert_eq!(registry.undo_depth(), 1);
    assert_ne!(registry.canonical_digest(), initial_digest);

    let bind_res =
        registry.bind_marker_to_transient(TrackId(1), ClipId(10), WarpMarkerId(3), TransientId(20));
    assert!(bind_res.is_ok());
    assert_eq!(registry.revision(), 2);

    assert!(registry.undo().is_ok());
    assert!(registry.undo().is_ok());
    assert_eq!(registry.revision(), 0);
    assert_eq!(registry.canonical_digest(), initial_digest);
    assert_eq!(registry.redo_depth(), 2);

    assert!(registry.redo().is_ok());
    assert!(registry.redo().is_ok());
    assert_eq!(registry.revision(), 2);
}

#[test]
fn locked_marker_and_frozen_track_protection() {
    let mut registry = ElasticWarpRegistry::new();
    let clip = sample_clip(
        2,
        20,
        vec![marker(1, 0, 0, true), marker(2, 96_000, 96_000, false)],
    );
    assert!(registry.register_clip(clip).is_ok());

    assert!(matches!(
        registry.remove_warp_marker(TrackId(2), ClipId(20), WarpMarkerId(1)),
        Err(ElasticWarpError::MarkerLocked(WarpMarkerId(1)))
    ));

    let mut frozen = sample_clip(
        3,
        30,
        vec![marker(1, 0, 0, false), marker(2, 96_000, 96_000, false)],
    );
    frozen.track_frozen = true;
    assert!(registry.register_clip(frozen).is_ok());
    assert!(matches!(
        registry.insert_or_move_warp_marker(
            TrackId(3),
            ClipId(30),
            marker(3, 48_000, 48_000, false)
        ),
        Err(ElasticWarpError::TrackFrozen(TrackId(3)))
    ));
}

#[test]
fn snap_markers_to_nearby_transients() {
    let mut registry = ElasticWarpRegistry::new();
    let clip = sample_clip(
        1,
        50,
        vec![
            marker(1, 0, 0, true),
            marker(2, 24_120, 24_120, false),
            marker(3, 47_850, 47_850, false),
            marker(4, 96_000, 96_000, true),
        ],
    );
    assert!(registry.register_clip(clip).is_ok());

    let snapped = registry.snap_markers_to_transients(TrackId(1), ClipId(50), 200);
    assert_eq!(snapped, Ok(2));

    let stored = registry.clip(TrackId(1), ClipId(50));
    assert!(stored.is_some());
    if let Some(c) = stored {
        assert_eq!(c.warp_markers[&WarpMarkerId(2)].source_frame, 24_000);
        assert_eq!(
            c.warp_markers[&WarpMarkerId(2)].bound_transient,
            Some(TransientId(10))
        );
        assert_eq!(c.warp_markers[&WarpMarkerId(3)].source_frame, 48_000);
        assert_eq!(
            c.warp_markers[&WarpMarkerId(3)].bound_transient,
            Some(TransientId(20))
        );
    }
}

#[test]
fn source_timeline_bidirectional_mapping() {
    let mut registry = ElasticWarpRegistry::new();
    let clip = sample_clip(
        1,
        60,
        vec![
            marker(1, 0, 0, true),
            marker(2, 48_000, 72_000, false),
            marker(3, 96_000, 96_000, true),
        ],
    );
    assert!(registry.register_clip(clip).is_ok());

    assert_eq!(
        registry.map_source_to_timeline(TrackId(1), ClipId(60), 24_000),
        Ok(36_000)
    );
    assert_eq!(
        registry.map_timeline_to_source(TrackId(1), ClipId(60), 36_000),
        Ok(24_000)
    );
    assert!(matches!(
        registry.map_timeline_to_source(TrackId(1), ClipId(60), 120_000),
        Err(ElasticWarpError::TimelinePositionOutOfRange)
    ));
}

#[test]
fn phase_lock_audit_detects_cross_track_drift() {
    let mut registry = ElasticWarpRegistry::new();
    let mut members = BTreeSet::new();
    members.insert(TrackId(10));
    members.insert(TrackId(11));

    let group = PhaseLockConstraint {
        group_id: PhaseLockGroupId(1),
        reference_track_id: TrackId(10),
        member_tracks: members,
        max_phase_drift_frames: 64,
        min_transient_confidence: 0.7,
        enforce_sub_sample_alignment: true,
    };
    assert!(registry.register_phase_group(group).is_ok());

    let ref_clip = sample_clip(
        10,
        1,
        vec![marker(1, 0, 0, true), marker(2, 96_000, 96_000, true)],
    );
    let drifted_clip = sample_clip(
        11,
        1,
        vec![
            marker(1, 0, 0, true),
            marker(2, 24_000, 24_300, false),
            marker(3, 96_000, 96_000, true),
        ],
    );
    assert!(registry.register_clip(ref_clip).is_ok());
    assert!(registry.register_clip(drifted_clip).is_ok());

    let audit = registry.audit_phase_lock(PhaseLockGroupId(1));
    assert!(audit.is_ok());
    if let Ok(items) = audit {
        assert!(!items.is_empty());
        assert_eq!(items[0].transient_id, TransientId(10));
        assert_eq!(items[0].drift_frames, 300);
        assert_eq!(items[0].severity, ViolationSeverity::Critical);
        assert!(items[0].message_zh.contains("偏移"));
    }
}

#[test]
fn error_messages_and_labels_are_simplified_chinese() {
    assert_eq!(ElasticAlgorithm::Polyphonic.label_zh(), "复音自适应");
    assert_eq!(
        TransientLockMode::MultiMicCoherent.label_zh(),
        "多话筒相位一致"
    );
    assert_eq!(ViolationSeverity::Critical.label_zh(), "严重");

    let msg = ElasticWarpError::NothingToUndo.to_string();
    assert!(msg.contains("撤销栈为空"));
    let msg2 = ElasticWarpError::InvalidSampleRate(0).to_string();
    assert!(msg2.contains("采样率无效"));
}
