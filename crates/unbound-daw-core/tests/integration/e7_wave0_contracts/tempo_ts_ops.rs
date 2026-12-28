use unbound_daw_core::{
    AudioStretchMode, BeatUnit, MAX_BPM_MILLI, PPQ, TEMPO_WRITE_MAX_BPM_MILLI,
    TEMPO_WRITE_MIN_BPM_MILLI, TIME_SIGNATURE_ALLOWED_DENOMINATORS, TIME_SIGNATURE_MAX_NUMERATOR,
    TIME_SIGNATURE_MIN_NUMERATOR, TempoCurve, TempoMap, TempoMapWriteSummary, TempoPoint,
    TempoWriteError, TempoWriteOp, Tick, TimeSignaturePoint, TimeSignatureWriteOp, Timebase,
    apply_tempo_ops_to_project, apply_tempo_write_batch, apply_tempo_write_op,
    apply_time_signature_write_op, validate_write_bpm, validate_write_time_signature,
};

use super::{base_project, bpm, roundtrip, ts};

#[test]
fn stretch_mode_constants_and_beat_unit_denominators() {
    assert_eq!(TEMPO_WRITE_MIN_BPM_MILLI, 20_000);
    assert_eq!(TEMPO_WRITE_MAX_BPM_MILLI, 300_000);
    assert_eq!(MAX_BPM_MILLI, 400_000);
    assert_eq!(TIME_SIGNATURE_MIN_NUMERATOR, 1);
    assert_eq!(TIME_SIGNATURE_MAX_NUMERATOR, 32);
    assert_eq!(TIME_SIGNATURE_ALLOWED_DENOMINATORS, [1, 2, 4, 8, 16, 32]);

    let pv_json = serde_json::to_string(&AudioStretchMode::TransientPhaseVocoder).unwrap();
    assert_eq!(pv_json, "\"transient_phase_vocoder\"");
    roundtrip(&AudioStretchMode::Off);
    roundtrip(&AudioStretchMode::Wsola);
    roundtrip(&AudioStretchMode::TransientPhaseVocoder);

    for denom in TIME_SIGNATURE_ALLOWED_DENOMINATORS {
        let unit = BeatUnit::from_denominator(denom).unwrap();
        assert_eq!(unit.denominator(), denom);
        assert!(unit.ticks_per_beat() > 0);
    }
    assert!(BeatUnit::from_denominator(3).is_none());
    assert!(BeatUnit::from_denominator(64).is_none());
}

#[test]
fn tempo_write_ops_validation_diff_and_atomic_batch() {
    assert!(validate_write_bpm(bpm(20_000)).is_ok());
    assert!(validate_write_bpm(bpm(300_000)).is_ok());
    assert!(matches!(
        validate_write_bpm(bpm(300_001)),
        Err(TempoWriteError::BpmOutOfRange {
            bpm_milli: 300_001,
            ..
        })
    ));
    assert!(validate_write_time_signature(ts(1, BeatUnit::Whole)).is_ok());
    assert!(validate_write_time_signature(ts(32, BeatUnit::ThirtySecond)).is_ok());
    assert!(matches!(
        validate_write_time_signature(ts(33, BeatUnit::Quarter)),
        Err(TempoWriteError::TimeSignatureNumeratorOutOfRange { numerator: 33, .. })
    ));

    let initial = TempoMap::constant(Timebase::new(bpm(120_000), ts(4, BeatUnit::Quarter)));
    let op_upsert = TempoWriteOp::UpsertPoint {
        tick: Tick::new(PPQ * 4),
        bpm_milli: bpm(140_000),
        curve: TempoCurve::Linear,
    };
    let roundtrip: TempoWriteOp =
        serde_json::from_str(&serde_json::to_string(&op_upsert).unwrap()).unwrap();
    assert_eq!(roundtrip, op_upsert);

    let (after_upsert, diff) = apply_tempo_write_op(&initial, &op_upsert).unwrap();
    assert!(!diff.is_empty());
    assert_eq!(diff.tempo_points_added.len(), 1);
    let inv = diff.inverse();
    assert_eq!(inv.before, after_upsert);
    assert_eq!(inv.after, initial);
    assert_eq!(
        apply_tempo_write_op(
            &after_upsert,
            &TempoWriteOp::RemovePoint { tick: Tick::ZERO }
        ),
        Err(TempoWriteError::CannotRemoveInitialPoint)
    );

    let (after_curve, _) = apply_tempo_write_op(
        &after_upsert,
        &TempoWriteOp::SetCurve {
            tick: Tick::ZERO,
            curve: TempoCurve::Linear,
        },
    )
    .unwrap();
    assert_eq!(after_curve.tempo_points[0].curve, TempoCurve::Linear);

    let (after_smooth, _) = apply_tempo_write_op(
        &after_curve,
        &TempoWriteOp::SmoothRange {
            start_tick: Tick::ZERO,
            end_tick: Tick::new(PPQ * 8),
            start_bpm_milli: bpm(100_000),
            end_bpm_milli: bpm(160_000),
        },
    )
    .unwrap();
    assert_eq!(after_smooth.tempo_points.len(), 2);
    assert_eq!(after_smooth.tempo_points[1].tick, Tick::new(PPQ * 8));

    let bad_range = TempoWriteOp::SmoothRange {
        start_tick: Tick::new(PPQ * 4),
        end_tick: Tick::new(PPQ * 4),
        start_bpm_milli: bpm(100_000),
        end_bpm_milli: bpm(120_000),
    };
    assert!(matches!(
        apply_tempo_write_op(&after_smooth, &bad_range),
        Err(TempoWriteError::InvalidTickRange { .. })
    ));

    let mut project = base_project();
    let before = project.clone();
    let bad_batch = apply_tempo_ops_to_project(
        &mut project,
        &[
            TempoWriteOp::UpsertPoint {
                tick: Tick::new(PPQ * 4),
                bpm_milli: bpm(135_000),
                curve: TempoCurve::Step,
            },
            TempoWriteOp::RemovePoint { tick: Tick::ZERO },
        ],
        &[],
    );
    assert_eq!(bad_batch, Err(TempoWriteError::CannotRemoveInitialPoint));
    assert_eq!(project, before);
}

#[test]
fn time_signature_write_ops_bar_alignment_and_summary() {
    let initial = TempoMap::constant(Timebase::new(bpm(120_000), ts(4, BeatUnit::Quarter)));
    let (after_bar2, diff) = apply_time_signature_write_op(
        &initial,
        &TimeSignatureWriteOp::UpsertAtBar {
            bar: 2,
            time_signature: ts(3, BeatUnit::Quarter),
        },
    )
    .unwrap();
    assert_eq!(diff.time_signatures_added.len(), 1);
    assert_eq!(after_bar2.time_signature_points[1].tick, Tick::new(PPQ * 4));

    assert_eq!(
        apply_time_signature_write_op(
            &after_bar2,
            &TimeSignatureWriteOp::UpsertAtBar {
                bar: 0,
                time_signature: ts(3, BeatUnit::Quarter),
            },
        ),
        Err(TempoWriteError::InvalidBarNumber(0))
    );
    assert_eq!(
        apply_time_signature_write_op(
            &after_bar2,
            &TimeSignatureWriteOp::RemovePoint { tick: Tick::ZERO },
        ),
        Err(TempoWriteError::CannotRemoveInitialPoint)
    );
    assert!(matches!(
        apply_time_signature_write_op(
            &after_bar2,
            &TimeSignatureWriteOp::UpsertPoint {
                tick: Tick::new(PPQ),
                time_signature: ts(6, BeatUnit::Eighth),
            },
        ),
        Err(TempoWriteError::UnalignedBarBoundary { .. })
    ));

    let (with_bar3, _) = apply_time_signature_write_op(
        &after_bar2,
        &TimeSignatureWriteOp::UpsertAtBar {
            bar: 3,
            time_signature: ts(5, BeatUnit::Eighth),
        },
    )
    .unwrap();
    assert!(matches!(
        apply_time_signature_write_op(
            &with_bar3,
            &TimeSignatureWriteOp::RemovePoint {
                tick: Tick::new(PPQ * 4),
            },
        ),
        Err(TempoWriteError::DownstreamBarAlignmentConflict { .. })
    ));

    let (replaced, rep_diff) = apply_tempo_write_batch(
        &initial,
        &[TempoWriteOp::ReplaceAll {
            points: vec![
                TempoPoint {
                    tick: Tick::ZERO,
                    bpm_milli: bpm(95_000),
                    curve: TempoCurve::Step,
                },
                TempoPoint {
                    tick: Tick::new(PPQ * 4),
                    bpm_milli: bpm(150_000),
                    curve: TempoCurve::Linear,
                },
            ],
        }],
        &[TimeSignatureWriteOp::ReplaceAll {
            points: vec![
                TimeSignaturePoint {
                    tick: Tick::ZERO,
                    time_signature: ts(4, BeatUnit::Quarter),
                },
                TimeSignaturePoint {
                    tick: Tick::new(PPQ * 4),
                    time_signature: ts(7, BeatUnit::ThirtySecond),
                },
            ],
        }],
    )
    .unwrap();
    assert!(!rep_diff.is_empty());
    assert_eq!(replaced.tempo_points.len(), 2);
    assert_eq!(replaced.time_signature_points.len(), 2);

    let mut project = base_project();
    apply_tempo_ops_to_project(
        &mut project,
        &[TempoWriteOp::UpsertPoint {
            tick: Tick::new(PPQ * 4),
            bpm_milli: bpm(145_000),
            curve: TempoCurve::Step,
        }],
        &[TimeSignatureWriteOp::UpsertAtBar {
            bar: 2,
            time_signature: ts(3, BeatUnit::Quarter),
        }],
    )
    .unwrap();
    let summary = TempoMapWriteSummary::from_project(&project);
    assert_eq!(summary.tempo_point_count, 2);
    assert_eq!(summary.time_signature_count, 2);
    assert_eq!(
        (summary.min_bpm_milli, summary.max_bpm_milli),
        (120_000, 145_000)
    );
    assert_eq!(summary.affected_audio_clip_count, 0);
}
