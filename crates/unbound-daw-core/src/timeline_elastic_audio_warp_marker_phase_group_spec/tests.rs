use super::{
    DrumMicRole, DrumPhaseGroup, DrumTrackSpec, ElasticPhaseGroupError, StretchAlertLevel,
    StretchPolicy, TransientCandidate, WarpMarker,
};

fn build_standard_drum_group() -> Result<DrumPhaseGroup, ElasticPhaseGroupError> {
    let mut group = DrumPhaseGroup::new("主鼓组".to_string(), 48_000, StretchPolicy::default())?;
    group.add_track(DrumTrackSpec::new(
        1,
        "底鼓".to_string(),
        DrumMicRole::Kick,
        true,
    ))?;
    group.add_track(DrumTrackSpec::new(
        2,
        "军鼓上麦".to_string(),
        DrumMicRole::SnareTop,
        true,
    ))?;
    group.add_track(DrumTrackSpec::new(
        3,
        "左吊麦".to_string(),
        DrumMicRole::OverheadLeft,
        false,
    ))?;
    group.add_track(DrumTrackSpec::new(
        4,
        "左房间麦".to_string(),
        DrumMicRole::RoomLeft,
        false,
    ))?;
    Ok(group)
}

#[test]
fn q_reference_priority_weighting_anchors_cluster() -> Result<(), ElasticPhaseGroupError> {
    let group = build_standard_drum_group()?;
    let candidates = vec![
        TransientCandidate {
            track_id: 1,
            sample_frame: 48_000,
            strength_milli: 950,
            confidence_milli: 980,
            sharpness_milli: 900,
        },
        TransientCandidate {
            track_id: 3,
            sample_frame: 48_120,
            strength_milli: 700,
            confidence_milli: 850,
            sharpness_milli: 650,
        },
        TransientCandidate {
            track_id: 4,
            sample_frame: 48_240,
            strength_milli: 500,
            confidence_milli: 700,
            sharpness_milli: 400,
        },
    ];

    let clusters = group.fuse_transients(&candidates)?;
    assert_eq!(clusters.len(), 1);
    let cluster = &clusters[0];
    assert_eq!(cluster.anchor_sample_frame, 48_000);
    assert!(cluster.reference_present);
    assert_eq!(cluster.dominant_track_id, 1);
    assert_eq!(cluster.contributing_tracks.len(), 3);
    Ok(())
}

#[test]
fn low_confidence_transients_are_filtered_out() -> Result<(), ElasticPhaseGroupError> {
    let group = build_standard_drum_group()?;
    let candidates = vec![
        TransientCandidate {
            track_id: 4,
            sample_frame: 10_000,
            strength_milli: 900,
            confidence_milli: 200,
            sharpness_milli: 500,
        },
        TransientCandidate {
            track_id: 2,
            sample_frame: 24_000,
            strength_milli: 880,
            confidence_milli: 900,
            sharpness_milli: 850,
        },
    ];

    let clusters = group.fuse_transients(&candidates)?;
    assert_eq!(clusters.len(), 1);
    assert_eq!(clusters[0].anchor_sample_frame, 24_000);
    assert_eq!(clusters[0].dominant_track_id, 2);
    Ok(())
}

#[test]
fn locked_warp_marker_prevents_bleed_phase_drift() -> Result<(), ElasticPhaseGroupError> {
    let mut group = build_standard_drum_group()?;
    group.add_warp_marker(WarpMarker {
        marker_id: 10,
        source_frame: 24_000,
        target_frame: 24_000,
        locked_to_group: true,
        is_q_reference_origin: true,
        confidence_milli: 950,
        label: "第一拍".to_string(),
    })?;
    group.add_warp_marker(WarpMarker {
        marker_id: 11,
        source_frame: 48_000,
        target_frame: 48_000,
        locked_to_group: true,
        is_q_reference_origin: true,
        confidence_milli: 960,
        label: "第二拍".to_string(),
    })?;

    group.record_track_marker_frame(3, 11, 48_006)?;
    let drift = group.audit_phase_drift()?;
    assert_eq!(drift.len(), 1);
    assert_eq!(drift[0].track_id, 3);
    assert_eq!(drift[0].drift_samples, 6);
    assert!(drift[0].phase_risk);

    let synced = group.sync_locked_targets_globally()?;
    assert_eq!(synced, 1);
    assert!(group.audit_phase_drift()?.is_empty());
    Ok(())
}

#[test]
fn stretch_ratio_warning_and_hard_limit_enforced() -> Result<(), ElasticPhaseGroupError> {
    let mut group = build_standard_drum_group()?;
    group.add_warp_marker(WarpMarker {
        marker_id: 1,
        source_frame: 10_000,
        target_frame: 10_000,
        locked_to_group: true,
        is_q_reference_origin: true,
        confidence_milli: 900,
        label: "起点".to_string(),
    })?;
    group.add_warp_marker(WarpMarker {
        marker_id: 2,
        source_frame: 20_000,
        target_frame: 20_000,
        locked_to_group: true,
        is_q_reference_origin: true,
        confidence_milli: 900,
        label: "终点".to_string(),
    })?;

    group.move_warp_marker_locked(2, 24_000)?;
    let segments = group.analyze_segments()?;
    assert_eq!(segments.len(), 1);
    assert_eq!(segments[0].alert_level, StretchAlertLevel::Warning);
    assert!(segments[0].message.contains("告警阈值"));

    let err = group.move_warp_marker_locked(2, 30_000);
    assert!(matches!(
        err,
        Err(ElasticPhaseGroupError::StretchRatioExceedsHardLimit { .. })
    ));
    Ok(())
}

#[test]
fn guard_window_blocks_destructive_slice_cuts() -> Result<(), ElasticPhaseGroupError> {
    let mut group = build_standard_drum_group()?;
    group.add_warp_marker(WarpMarker {
        marker_id: 100,
        source_frame: 48_000,
        target_frame: 48_000,
        locked_to_group: true,
        is_q_reference_origin: true,
        confidence_milli: 920,
        label: "重音".to_string(),
    })?;

    let windows = group.build_guard_windows()?;
    assert_eq!(windows.len(), 1);
    assert_eq!(windows[0].pre_samples, 192);
    assert_eq!(windows[0].post_samples, 576);

    let err = group.validate_slice_cut(48_100);
    assert!(matches!(
        err,
        Err(ElasticPhaseGroupError::SliceInsideGuardWindow { .. })
    ));
    group.validate_slice_cut(47_800)?;
    group.validate_slice_cut(48_600)?;
    Ok(())
}

#[test]
fn generate_audit_report_summarizes_slices_and_coherence() -> Result<(), ElasticPhaseGroupError> {
    let mut group = build_standard_drum_group()?;
    let clusters = group.fuse_transients(&[
        TransientCandidate {
            track_id: 1,
            sample_frame: 12_000,
            strength_milli: 900,
            confidence_milli: 950,
            sharpness_milli: 880,
        },
        TransientCandidate {
            track_id: 2,
            sample_frame: 36_000,
            strength_milli: 920,
            confidence_milli: 930,
            sharpness_milli: 860,
        },
    ])?;
    let ids = group.promote_clusters_to_markers(&clusters, 1)?;
    assert_eq!(ids, vec![1, 2]);

    group.move_warp_marker_locked(2, 38_400)?;
    let report = group.generate_audit_report(60_000)?;
    assert!(report.phase_coherent);
    assert_eq!(report.locked_marker_count, 2);
    assert_eq!(report.reference_track_ids.len(), 2);
    assert_eq!(report.guard_windows.len(), 2);
    assert_eq!(report.segments.len(), 1);
    assert_eq!(report.slices.len(), 3);
    assert_eq!(report.worst_alert, StretchAlertLevel::Normal);
    Ok(())
}

#[test]
fn error_messages_are_chinese_and_reference_track_required() -> Result<(), ElasticPhaseGroupError> {
    let mut group =
        DrumPhaseGroup::new("无参考轨鼓组".to_string(), 44_100, StretchPolicy::default())?;
    group.add_track(DrumTrackSpec::new(
        10,
        "踩镲".to_string(),
        DrumMicRole::HiHat,
        false,
    ))?;
    let err = group.validate_reference_tracks();
    assert!(matches!(err, Err(ElasticPhaseGroupError::NoReferenceTrack)));
    if let Err(detail) = err {
        assert!(detail.to_string().contains("主参考轨"));
    }
    Ok(())
}
