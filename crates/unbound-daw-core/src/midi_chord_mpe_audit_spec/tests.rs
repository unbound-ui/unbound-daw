use super::{
    AuditError, AuditIssueKind, AuditPolicy, ChordTrackSegment, ExpressionLaneKind,
    FollowConstraintMode, InterpolationMode, MAX_KEYFRAMES_PER_LANE, MidiNoteEvent, MpeKeyframe,
    MpeNoteLaneRecord, PPQ, audit_chord_mpe_batch, compute_fnv1a64, lookup_active_segment,
    normalize_legacy_tick, pitch_class_allowed,
};

fn sample_c_major_segment(segment_id: u64, start_tick: u64, end_tick: u64) -> ChordTrackSegment {
    ChordTrackSegment {
        segment_id,
        start_tick,
        end_tick,
        root_pc: 0,
        bass_pc: 0,
        chord_mask: 0b0000_1001_0001,
        scale_mask: 0b1010_1011_0101,
        label: "Cmaj".to_string(),
    }
}

fn sample_note(
    note_id: u64,
    channel: u8,
    pitch: u8,
    start_tick: u64,
    duration_ticks: u64,
    quantized_start_tick: u64,
    snapped_pitch: u8,
) -> MidiNoteEvent {
    MidiNoteEvent {
        note_id,
        channel,
        pitch,
        velocity: 96,
        start_tick,
        duration_ticks,
        quantized_start_tick,
        snapped_pitch,
    }
}

fn sample_lane(
    note_id: u64,
    channel: u8,
    lane: ExpressionLaneKind,
    keyframes: Vec<MpeKeyframe>,
) -> MpeNoteLaneRecord {
    MpeNoteLaneRecord {
        note_id,
        channel,
        lane,
        pitch_bend_range_semitones: 48.0,
        keyframes,
    }
}

#[test]
fn legacy_ppq_conversion_rounds_exact() -> Result<(), String> {
    let doubled = normalize_legacy_tick(480, 480).map_err(|err| err.to_string())?;
    assert_eq!(doubled, 960);

    let negative = normalize_legacy_tick(-120, 480).map_err(|err| err.to_string())?;
    assert_eq!(negative, -240);

    let invalid = normalize_legacy_tick(100, 0);
    assert!(matches!(
        invalid,
        Err(AuditError::UnsupportedLegacyPpq { actual: 0 })
    ));
    if let Err(err) = invalid {
        assert!(err.to_string().contains("不支持的历史时间基准"));
    }
    Ok(())
}

#[test]
fn segment_lookup_and_pitch_constraints() {
    let segments = vec![
        sample_c_major_segment(1, 0, PPQ * 4),
        ChordTrackSegment {
            segment_id: 2,
            start_tick: PPQ * 4,
            end_tick: PPQ * 8,
            root_pc: 7,
            bass_pc: 7,
            chord_mask: 0b1000_1000_0100,
            scale_mask: 0b1010_1011_0101,
            label: "G".to_string(),
        },
    ];
    assert_eq!(
        lookup_active_segment(&segments, 0).map(|s| s.segment_id),
        Some(1)
    );
    assert_eq!(
        lookup_active_segment(&segments, PPQ * 4).map(|s| s.segment_id),
        Some(2)
    );
    assert!(lookup_active_segment(&segments, PPQ * 8).is_none());

    let seg = &segments[0];
    assert!(pitch_class_allowed(
        seg,
        60,
        FollowConstraintMode::ChordToneFollow
    ));
    assert!(!pitch_class_allowed(
        seg,
        62,
        FollowConstraintMode::ChordToneFollow
    ));
    assert!(pitch_class_allowed(
        seg,
        62,
        FollowConstraintMode::SnapToScale
    ));
    assert!(!pitch_class_allowed(
        seg,
        61,
        FollowConstraintMode::SnapToScale
    ));
    assert!(pitch_class_allowed(
        seg,
        61,
        FollowConstraintMode::HighlightOnly
    ));
    assert!(pitch_class_allowed(seg, 61, FollowConstraintMode::Off));
}

#[test]
fn clean_batch_passes_and_is_deterministic() -> Result<(), String> {
    let segments = vec![sample_c_major_segment(10, 0, PPQ * 4)];
    let notes = vec![
        sample_note(1, 1, 60, 0, PPQ, 0, 60),
        sample_note(2, 2, 64, PPQ, PPQ, PPQ + 30, 64),
        sample_note(3, 3, 67, PPQ * 2, PPQ, PPQ * 2 - 20, 67),
    ];
    let lanes = vec![
        sample_lane(
            1,
            1,
            ExpressionLaneKind::PitchBend,
            vec![
                MpeKeyframe {
                    time_norm: 0.0,
                    tick_offset: 0,
                    value: 0.0,
                    interpolation: InterpolationMode::Linear,
                },
                MpeKeyframe {
                    time_norm: 0.5,
                    tick_offset: PPQ / 2,
                    value: 1.25,
                    interpolation: InterpolationMode::SCurve,
                },
                MpeKeyframe {
                    time_norm: 1.0,
                    tick_offset: PPQ,
                    value: 0.0,
                    interpolation: InterpolationMode::Linear,
                },
            ],
        ),
        sample_lane(
            2,
            2,
            ExpressionLaneKind::Slide,
            vec![MpeKeyframe {
                time_norm: 0.0,
                tick_offset: 0,
                value: 0.5,
                interpolation: InterpolationMode::Step,
            }],
        ),
        sample_lane(
            3,
            3,
            ExpressionLaneKind::Pressure,
            vec![MpeKeyframe {
                time_norm: 0.25,
                tick_offset: PPQ / 4,
                value: 0.8,
                interpolation: InterpolationMode::Exponential,
            }],
        ),
    ];
    let policy = AuditPolicy::default();
    let report_a =
        audit_chord_mpe_batch(&segments, &notes, &lanes, &policy).map_err(|err| err.to_string())?;
    let report_b =
        audit_chord_mpe_batch(&segments, &notes, &lanes, &policy).map_err(|err| err.to_string())?;

    assert_eq!(report_a.error_count, 0);
    assert_eq!(report_a.warning_count, 0);
    assert_eq!(report_a.info_count, 0);
    assert_eq!(report_a.digest_fnv1a64, report_b.digest_fnv1a64);
    assert_eq!(report_a.per_segment_note_counts.get(&10), Some(&3));
    assert_eq!(report_a.quantize_summary.shifted_notes, 2);
    assert_eq!(report_a.quantize_summary.max_abs_offset_ticks, 30);
    assert_eq!(report_a.pitch_snap_summary.snapped_notes, 0);
    assert_ne!(report_a.digest_fnv1a64, compute_fnv1a64(b""));
    Ok(())
}

#[test]
fn detects_out_of_range_out_of_order_and_overlap() -> Result<(), String> {
    let segments = vec![
        sample_c_major_segment(1, PPQ * 2, PPQ * 6),
        sample_c_major_segment(2, PPQ, PPQ * 4),
    ];
    let notes = vec![
        sample_note(100, 1, 60, PPQ * 2, PPQ * 2, PPQ * 2, 60),
        sample_note(101, 1, 60, PPQ * 3, PPQ, PPQ * 3, 61),
        sample_note(102, 16, 128, PPQ, 0, PPQ, 129),
    ];
    let lanes = vec![
        sample_lane(
            100,
            2,
            ExpressionLaneKind::PitchBend,
            vec![
                MpeKeyframe {
                    time_norm: 0.8,
                    tick_offset: PPQ,
                    value: 100.0,
                    interpolation: InterpolationMode::Linear,
                },
                MpeKeyframe {
                    time_norm: 0.2,
                    tick_offset: 100,
                    value: f64::NAN,
                    interpolation: InterpolationMode::Linear,
                },
            ],
        ),
        sample_lane(
            999,
            1,
            ExpressionLaneKind::Pressure,
            vec![MpeKeyframe {
                time_norm: 1.5,
                tick_offset: 0,
                value: -0.1,
                interpolation: InterpolationMode::Step,
            }],
        ),
    ];
    let policy = AuditPolicy {
        constraint_mode: FollowConstraintMode::ChordToneFollow,
        ..AuditPolicy::default()
    };
    let report =
        audit_chord_mpe_batch(&segments, &notes, &lanes, &policy).map_err(|err| err.to_string())?;

    assert!(
        report
            .findings_by_kind
            .contains_key(&AuditIssueKind::SegmentOutOfOrder)
    );
    assert!(
        report
            .findings_by_kind
            .contains_key(&AuditIssueKind::SegmentOverlap)
    );
    assert!(
        report
            .findings_by_kind
            .contains_key(&AuditIssueKind::NoteOverlapSameChannelPitch)
    );
    assert!(
        report
            .findings_by_kind
            .contains_key(&AuditIssueKind::NoteOutOfRange)
    );
    assert!(
        report
            .findings_by_kind
            .contains_key(&AuditIssueKind::NoteOutOfOrder)
    );
    assert!(
        report
            .findings_by_kind
            .contains_key(&AuditIssueKind::ChordToneViolation)
    );
    assert!(
        report
            .findings_by_kind
            .contains_key(&AuditIssueKind::MpeChannelMismatch)
    );
    assert!(
        report
            .findings_by_kind
            .contains_key(&AuditIssueKind::MpeKeyframeOutOfOrder)
    );
    assert!(
        report
            .findings_by_kind
            .contains_key(&AuditIssueKind::MpeValueOutOfRange)
    );
    assert!(
        report
            .findings_by_kind
            .contains_key(&AuditIssueKind::MpeKeyframeOutOfRange)
    );
    assert!(
        report
            .findings_by_kind
            .contains_key(&AuditIssueKind::MpeMissingNote)
    );
    Ok(())
}

#[test]
fn detects_lane_overflow_and_policy_errors() -> Result<(), String> {
    let segments = vec![sample_c_major_segment(1, 0, PPQ * 4)];
    let notes = vec![sample_note(1, 0, 60, 0, PPQ * 2, 0, 60)];
    let mut keyframes = Vec::with_capacity(MAX_KEYFRAMES_PER_LANE + 1);
    for idx in 0..=MAX_KEYFRAMES_PER_LANE {
        keyframes.push(MpeKeyframe {
            time_norm: idx as f64 / MAX_KEYFRAMES_PER_LANE as f64,
            tick_offset: idx as u64,
            value: 0.5,
            interpolation: InterpolationMode::Linear,
        });
    }
    let lanes = vec![sample_lane(1, 0, ExpressionLaneKind::Slide, keyframes)];
    let policy = AuditPolicy::default();
    let report =
        audit_chord_mpe_batch(&segments, &notes, &lanes, &policy).map_err(|err| err.to_string())?;
    assert_eq!(
        report
            .findings_by_kind
            .get(&AuditIssueKind::MpeLaneOverflow),
        Some(&1)
    );

    let bad_policy = AuditPolicy {
        ppq: 480,
        ..AuditPolicy::default()
    };
    let err = audit_chord_mpe_batch(&segments, &notes, &lanes, &bad_policy);
    assert!(matches!(
        err,
        Err(AuditError::UnsupportedPpq { actual: 480 })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("仅允许 960"));
    }
    Ok(())
}

#[test]
fn quantize_and_pitch_snap_summary_statistics() -> Result<(), String> {
    let segments = vec![sample_c_major_segment(1, 0, PPQ * 8)];
    let notes = vec![
        sample_note(1, 0, 60, 0, PPQ, 50, 60),
        sample_note(2, 0, 61, PPQ, PPQ, PPQ + 600, 60),
        sample_note(3, 0, 63, PPQ * 2, PPQ, PPQ * 2 + 120, 64),
    ];
    let policy = AuditPolicy {
        max_quantize_offset_ticks: 480,
        max_pitch_snap_semitones: 0,
        ..AuditPolicy::default()
    };
    let report =
        audit_chord_mpe_batch(&segments, &notes, &[], &policy).map_err(|err| err.to_string())?;

    assert_eq!(report.quantize_summary.total_notes, 3);
    assert_eq!(report.quantize_summary.shifted_notes, 3);
    assert_eq!(report.quantize_summary.max_abs_offset_ticks, 600);
    assert_eq!(report.quantize_summary.sum_abs_offset_ticks, 770);
    assert_eq!(
        report
            .findings_by_kind
            .get(&AuditIssueKind::QuantizeOffsetExceeded),
        Some(&1)
    );
    assert_eq!(
        report
            .findings_by_kind
            .get(&AuditIssueKind::PitchSnapExceeded),
        Some(&2)
    );
    assert_eq!(
        report.pitch_snap_summary.distribution_by_delta.get(&-1),
        Some(&1)
    );
    assert_eq!(
        report.pitch_snap_summary.distribution_by_delta.get(&1),
        Some(&1)
    );
    assert_eq!(
        report.pitch_snap_summary.distribution_by_delta.get(&0),
        Some(&1)
    );
    Ok(())
}
