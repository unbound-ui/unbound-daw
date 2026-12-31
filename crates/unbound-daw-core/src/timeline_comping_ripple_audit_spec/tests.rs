use super::{
    AuditCompSlice, AuditEditMode, AuditError, AuditFindingKind, AuditFindingSeverity,
    AuditGroupId, AuditRippleScope, AuditSeamAnchor, AuditSeamCurveKind, AuditSeamKey,
    AuditSliceId, AuditTakeLaneId, AuditTrackId, AuditTrackState, DEFAULT_COMP_CROSSFADE_MS,
    RippleEditRequest, apply_ripple_preview, audit_timeline_comping_ripple, fnv1a_64_hash,
    format_digest_hex,
};

fn sample_slice(id: u64, lane: u64, start: u64, end: u64) -> AuditCompSlice {
    AuditCompSlice {
        slice_id: AuditSliceId(id),
        take_lane_id: AuditTakeLaneId(lane),
        start_tick: start,
        end_tick: end,
        source_offset_frames: 0,
        fade_in_frames: 64,
        fade_out_frames: 64,
    }
}

fn sample_seam(key: u64, left: u64, right: u64, anchor: u64, duration_ms: f64) -> AuditSeamAnchor {
    AuditSeamAnchor {
        seam_key: AuditSeamKey(key),
        left_slice_id: AuditSliceId(left),
        right_slice_id: AuditSliceId(right),
        anchor_tick: anchor,
        duration_ms,
        center_bias: 0.0,
        curve: AuditSeamCurveKind::EqualPower,
        zero_cross_snap: true,
    }
}

fn default_request(
    scope: AuditRippleScope,
    anchor_tick: u64,
    delta_ticks: i64,
) -> RippleEditRequest {
    RippleEditRequest {
        edit_mode: AuditEditMode::Ripple,
        scope,
        anchor_tick,
        delta_ticks,
        ticks_per_ms: 2.0,
        sample_rate_hz: 48_000,
    }
}

#[test]
fn aligned_group_ripple_produces_clean_deterministic_report() -> Result<(), AuditError> {
    let before = vec![
        AuditTrackState {
            track_id: AuditTrackId(1),
            group_id: Some(AuditGroupId(10)),
            locked: false,
            slices: vec![
                sample_slice(1, 1, 0, 480),
                sample_slice(2, 2, 480, 960),
                sample_slice(3, 3, 960, 1440),
            ],
            seams: vec![sample_seam(100, 2, 3, 960, DEFAULT_COMP_CROSSFADE_MS)],
        },
        AuditTrackState {
            track_id: AuditTrackId(2),
            group_id: Some(AuditGroupId(10)),
            locked: false,
            slices: vec![
                sample_slice(11, 1, 0, 480),
                sample_slice(12, 2, 480, 960),
                sample_slice(13, 3, 960, 1440),
            ],
            seams: vec![sample_seam(101, 12, 13, 960, DEFAULT_COMP_CROSSFADE_MS)],
        },
    ];

    let req = default_request(AuditRippleScope::LockedGroup(AuditGroupId(10)), 480, 240);
    let after = apply_ripple_preview(&before, &req)?;
    let report_a = audit_timeline_comping_ripple(&before, &after, &req)?;

    let mut before_reversed = before.clone();
    before_reversed.reverse();
    let mut after_reversed = after.clone();
    after_reversed.reverse();
    let report_b = audit_timeline_comping_ripple(&before_reversed, &after_reversed, &req)?;

    assert_eq!(report_a.total_overlap_count, 0);
    assert_eq!(report_a.total_group_mismatch_count, 0);
    assert_eq!(report_a.total_ripple_mismatch_count, 0);
    assert_eq!(report_a.total_gap_count, 2);
    assert!(report_a.is_consistent());
    assert_eq!(report_a.digest_fnv1a64, report_b.digest_fnv1a64);
    assert_eq!(report_a.digest_hex, report_b.digest_hex);
    Ok(())
}

#[test]
fn detects_overlap_gap_and_crossfade_anchor_out_of_bounds() -> Result<(), AuditError> {
    let before = vec![AuditTrackState {
        track_id: AuditTrackId(1),
        group_id: None,
        locked: false,
        slices: vec![
            sample_slice(1, 1, 0, 200),
            sample_slice(2, 2, 180, 400),
            sample_slice(3, 3, 500, 700),
        ],
        seams: vec![
            sample_seam(1, 1, 2, 999, 10.0),
            sample_seam(2, 2, 3, 450, 80.0),
        ],
    }];

    let req = RippleEditRequest {
        edit_mode: AuditEditMode::Shuffle,
        scope: AuditRippleScope::SingleTrack,
        anchor_tick: 0,
        delta_ticks: 0,
        ticks_per_ms: 2.0,
        sample_rate_hz: 48_000,
    };

    let report = audit_timeline_comping_ripple(&before, &before, &req)?;
    assert_eq!(report.total_overlap_count, 1);
    assert_eq!(report.total_gap_count, 1);
    assert_eq!(report.total_crossfade_issue_count, 2);
    assert_eq!(
        report
            .finding_counts_by_kind
            .get(&AuditFindingKind::SliceOverlap)
            .copied(),
        Some(1)
    );
    assert_eq!(
        report
            .finding_counts_by_kind
            .get(&AuditFindingKind::SliceGap)
            .copied(),
        Some(1)
    );
    assert_eq!(
        report
            .finding_counts_by_kind
            .get(&AuditFindingKind::CrossfadeOutOfBounds)
            .copied(),
        Some(1)
    );
    assert_eq!(
        report
            .finding_counts_by_kind
            .get(&AuditFindingKind::CrossfadeDurationInvalid)
            .copied(),
        Some(1)
    );
    assert!(!report.is_consistent());
    Ok(())
}

#[test]
fn detects_cross_track_group_lock_mismatch_and_locked_track_mutation() -> Result<(), AuditError> {
    let before = vec![
        AuditTrackState {
            track_id: AuditTrackId(1),
            group_id: Some(AuditGroupId(7)),
            locked: false,
            slices: vec![sample_slice(1, 1, 100, 300)],
            seams: vec![],
        },
        AuditTrackState {
            track_id: AuditTrackId(2),
            group_id: Some(AuditGroupId(7)),
            locked: false,
            slices: vec![sample_slice(2, 1, 100, 300)],
            seams: vec![],
        },
        AuditTrackState {
            track_id: AuditTrackId(3),
            group_id: None,
            locked: true,
            slices: vec![sample_slice(3, 1, 100, 300)],
            seams: vec![],
        },
    ];

    let after = vec![
        AuditTrackState {
            track_id: AuditTrackId(1),
            group_id: Some(AuditGroupId(7)),
            locked: false,
            slices: vec![sample_slice(1, 1, 200, 400)],
            seams: vec![],
        },
        AuditTrackState {
            track_id: AuditTrackId(2),
            group_id: Some(AuditGroupId(7)),
            locked: false,
            slices: vec![sample_slice(2, 1, 160, 360)],
            seams: vec![],
        },
        AuditTrackState {
            track_id: AuditTrackId(3),
            group_id: None,
            locked: true,
            slices: vec![sample_slice(3, 1, 140, 340)],
            seams: vec![],
        },
    ];

    let req = default_request(AuditRippleScope::LockedGroup(AuditGroupId(7)), 100, 100);
    let report = audit_timeline_comping_ripple(&before, &after, &req)?;

    let group_summary = report.group_summaries.get(&AuditGroupId(7));
    assert!(group_summary.is_some());
    if let Some(summary) = group_summary {
        assert!(!summary.aligned);
        assert_eq!(summary.max_boundary_drift_ticks, 40);
    }
    assert!(report.total_group_mismatch_count >= 1);
    assert!(report.total_ripple_mismatch_count >= 2);
    assert!(report.findings.iter().any(|item| item.kind
        == AuditFindingKind::LockedGroupTrackMutated
        && item.severity == AuditFindingSeverity::Critical));
    Ok(())
}

#[test]
fn detects_crossfade_exceeding_half_clip_and_fnv_digest_vector() -> Result<(), AuditError> {
    let tracks = vec![AuditTrackState {
        track_id: AuditTrackId(5),
        group_id: None,
        locked: false,
        slices: vec![sample_slice(1, 1, 0, 40), sample_slice(2, 2, 40, 200)],
        seams: vec![sample_seam(55, 1, 2, 40, 15.0)],
    }];

    let req = RippleEditRequest {
        edit_mode: AuditEditMode::Slip,
        scope: AuditRippleScope::SingleTrack,
        anchor_tick: 0,
        delta_ticks: 0,
        ticks_per_ms: 2.0,
        sample_rate_hz: 48_000,
    };

    let report = audit_timeline_comping_ripple(&tracks, &tracks, &req)?;
    assert_eq!(
        report
            .finding_counts_by_kind
            .get(&AuditFindingKind::CrossfadeExceedsHalfClip)
            .copied(),
        Some(1)
    );

    let known = fnv1a_64_hash(b"");
    assert_eq!(known, 0xcbf2_9ce4_8422_2325);
    assert_eq!(format_digest_hex(known), "cbf29ce484222325");
    Ok(())
}

#[test]
fn ripple_underflow_returns_chinese_error() {
    let before = vec![AuditTrackState {
        track_id: AuditTrackId(1),
        group_id: Some(AuditGroupId(1)),
        locked: false,
        slices: vec![sample_slice(9, 1, 50, 120)],
        seams: vec![],
    }];
    let req = default_request(AuditRippleScope::LockedGroup(AuditGroupId(1)), 0, -100);
    let result = apply_ripple_preview(&before, &req);
    assert!(result.is_err());
    if let Err(err) = result {
        assert_eq!(
            err,
            AuditError::RippleTickUnderflow {
                track_id: 1,
                slice_id: 9,
            }
        );
        let msg = err.to_string();
        assert!(msg.contains("负向时刻下溢"));
    }
}
