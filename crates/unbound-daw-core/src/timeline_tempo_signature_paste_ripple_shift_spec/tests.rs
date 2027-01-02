use super::{
    IncompleteMeasurePolicy, PasteMode, PasteOptions, PasteSession, SignaturePoint, TempoCurveKind,
    TempoPoint, TempoSignaturePasteError, TempoSignatureTimeline, TickRange, TimeSignature,
    TrackSelection,
};

#[test]
fn copy_and_ripple_insert_both_tracks_shifts_downstream() -> Result<(), TempoSignaturePasteError> {
    let mut timeline = TempoSignatureTimeline::new(960)?;
    let bar = TimeSignature::new(4, 4)?.measure_ticks(960)?;
    assert_eq!(bar, 3840);

    timeline.set_tempo(TempoPoint::new(bar, 140_000, TempoCurveKind::Linear)?)?;
    timeline.set_signature(SignaturePoint::new(bar, TimeSignature::new(3, 4)?)?)?;
    timeline.set_tempo(TempoPoint::new(bar * 3, 96_000, TempoCurveKind::Step)?)?;
    timeline.set_signature(SignaturePoint::new(bar * 3, TimeSignature::new(4, 4)?)?)?;

    let clip_range = TickRange::new(bar, bar * 2)?;
    let clipboard = timeline.copy_range(clip_range, TrackSelection::Both)?;
    assert_eq!(clipboard.duration_ticks, bar);
    assert_eq!(clipboard.tempo_points.len(), 1);
    assert_eq!(clipboard.signature_points.len(), 1);

    let options = PasteOptions {
        target_tick: bar * 2,
        selection: TrackSelection::Both,
        mode: PasteMode::RippleInsert,
        incomplete_policy: IncompleteMeasurePolicy::PadTailWithCurrentSignature,
        preserve_tick_zero_anchor: true,
        preserve_outgoing_tempo_after_paste: true,
        expected_revision: Some(timeline.revision()),
    };

    let mut session = PasteSession::with_default_depth(timeline);
    let report = session.apply_paste(&clipboard, &options)?;
    assert_eq!(report.preview.leading_pad_ticks, 0);
    assert_eq!(report.preview.trailing_pad_ticks, 1920);
    assert_eq!(report.preview.total_shift_ticks, 5760);
    assert_eq!(report.preview.shifted_tempo_count, 1);
    assert_eq!(report.preview.shifted_signature_count, 1);
    assert_eq!(
        session.timeline().active_tempo_at(bar * 2).milli_bpm,
        140_000
    );
    assert_eq!(
        session
            .timeline()
            .active_signature_at(bar * 2)
            .signature
            .numerator,
        3
    );
    assert_eq!(
        session.timeline().active_tempo_at(bar * 3 + 5760).milli_bpm,
        96_000
    );
    assert!(report.audit_tags.contains("尾部小节自动补齐"));
    Ok(())
}

#[test]
fn pad_both_head_and_tail_aligns_measure_boundaries() -> Result<(), TempoSignaturePasteError> {
    let timeline = TempoSignatureTimeline::new(960)?;
    let range = TickRange::new(0, 1920)?;
    let clipboard = timeline.copy_range(range, TrackSelection::Both)?;

    let options = PasteOptions {
        target_tick: 960,
        selection: TrackSelection::Both,
        mode: PasteMode::RippleInsert,
        incomplete_policy: IncompleteMeasurePolicy::PadBothHeadAndTail,
        preserve_tick_zero_anchor: true,
        preserve_outgoing_tempo_after_paste: false,
        expected_revision: None,
    };

    let mut session = PasteSession::with_default_depth(timeline);
    let report = session.apply_paste(&clipboard, &options)?;
    assert_eq!(report.preview.leading_pad_ticks, 2880);
    assert_eq!(report.preview.effective_start_tick, 3840);
    assert_eq!(report.preview.trailing_pad_ticks, 1920);
    assert_eq!(report.preview.effective_end_tick, 7680);
    assert_eq!(report.preview.padding_records.len(), 2);
    assert!(report.preview.padding_records[0].is_leading);
    assert!(!report.preview.padding_records[1].is_leading);
    assert!(report.audit_tags.contains("前导小节自动补齐"));
    assert!(report.audit_tags.contains("尾部小节自动补齐"));
    Ok(())
}

#[test]
fn reject_incomplete_measure_reports_chinese_error() -> Result<(), TempoSignaturePasteError> {
    let timeline = TempoSignatureTimeline::new(960)?;
    let clipboard = timeline.copy_range(TickRange::new(0, 1920)?, TrackSelection::TempoOnly)?;

    let bad_head = PasteOptions {
        target_tick: 480,
        selection: TrackSelection::TempoOnly,
        mode: PasteMode::RippleInsert,
        incomplete_policy: IncompleteMeasurePolicy::RejectIncomplete,
        preserve_tick_zero_anchor: true,
        preserve_outgoing_tempo_after_paste: false,
        expected_revision: None,
    };

    let err_head = timeline.simulate_paste(&clipboard, &bad_head);
    assert!(matches!(
        err_head,
        Err(TempoSignaturePasteError::IncompleteMeasureRejected { at_head: true, .. })
    ));
    if let Err(err) = err_head {
        assert!(err.to_string().contains("起点"));
        assert!(err.to_string().contains("不完整小节"));
    }

    let bad_tail = PasteOptions {
        target_tick: 3840,
        ..bad_head
    };
    let err_tail = timeline.simulate_paste(&clipboard, &bad_tail);
    assert!(matches!(
        err_tail,
        Err(TempoSignaturePasteError::IncompleteMeasureRejected { at_head: false, .. })
    ));
    Ok(())
}

#[test]
fn overwrite_and_merge_keep_target_behave_accurately() -> Result<(), TempoSignaturePasteError> {
    let mut timeline = TempoSignatureTimeline::new(960)?;
    timeline.set_tempo(TempoPoint::new(0, 110_000, TempoCurveKind::Step)?)?;
    timeline.set_tempo(TempoPoint::new(3840, 150_000, TempoCurveKind::Step)?)?;
    timeline.set_tempo(TempoPoint::new(4800, 160_000, TempoCurveKind::Step)?)?;

    let mut src = TempoSignatureTimeline::new(960)?;
    src.set_tempo(TempoPoint::new(0, 125_000, TempoCurveKind::Bezier)?)?;
    src.set_tempo(TempoPoint::new(1920, 132_000, TempoCurveKind::Linear)?)?;
    let clipboard = src.copy_range(TickRange::new(0, 3840)?, TrackSelection::TempoOnly)?;

    let merge_opts = PasteOptions {
        target_tick: 3840,
        selection: TrackSelection::TempoOnly,
        mode: PasteMode::MergeKeepTarget,
        incomplete_policy: IncompleteMeasurePolicy::AllowIncomplete,
        preserve_tick_zero_anchor: true,
        preserve_outgoing_tempo_after_paste: false,
        expected_revision: None,
    };
    let (merged, merged_preview, _) = timeline.simulate_paste(&clipboard, &merge_opts)?;
    assert_eq!(merged_preview.inserted_tempo_count, 1);
    assert_eq!(merged.active_tempo_at(3840).milli_bpm, 150_000);
    assert_eq!(merged.active_tempo_at(4800).milli_bpm, 160_000);
    assert_eq!(merged.active_tempo_at(5760).milli_bpm, 132_000);

    let overwrite_opts = PasteOptions {
        mode: PasteMode::Overwrite,
        preserve_outgoing_tempo_after_paste: true,
        ..merge_opts
    };
    let (overwritten, overwrite_preview, _) =
        timeline.simulate_paste(&clipboard, &overwrite_opts)?;
    assert_eq!(overwrite_preview.inserted_tempo_count, 2);
    assert_eq!(overwritten.active_tempo_at(3840).milli_bpm, 125_000);
    assert_eq!(overwritten.active_tempo_at(5760).milli_bpm, 132_000);
    assert_eq!(overwritten.active_tempo_at(7680).milli_bpm, 150_000);
    Ok(())
}

#[test]
fn preserve_tick_zero_anchor_and_undo_redo_roundtrip() -> Result<(), TempoSignaturePasteError> {
    let mut timeline = TempoSignatureTimeline::new(960)?;
    timeline.set_tempo(TempoPoint::new(0, 100_000, TempoCurveKind::Step)?)?;
    timeline.set_signature(SignaturePoint::new(0, TimeSignature::new(4, 4)?)?)?;

    let mut src = TempoSignatureTimeline::new(960)?;
    src.set_tempo(TempoPoint::new(0, 180_000, TempoCurveKind::Step)?)?;
    src.set_tempo(TempoPoint::new(1920, 165_000, TempoCurveKind::Linear)?)?;
    src.set_signature(SignaturePoint::new(0, TimeSignature::new(7, 8)?)?)?;
    let clipboard = src.copy_range(TickRange::new(0, 3840)?, TrackSelection::Both)?;

    let before_fp = timeline.fingerprint_fnv1a64();
    let mut session = PasteSession::new(timeline, 4)?;
    let options = PasteOptions {
        target_tick: 0,
        selection: TrackSelection::Both,
        mode: PasteMode::RippleInsert,
        incomplete_policy: IncompleteMeasurePolicy::AllowIncomplete,
        preserve_tick_zero_anchor: true,
        preserve_outgoing_tempo_after_paste: false,
        expected_revision: None,
    };

    let report = session.apply_paste(&clipboard, &options)?;
    assert!(report.preview.protected_anchor_kept);
    assert_eq!(session.timeline().active_tempo_at(0).milli_bpm, 100_000);
    assert_eq!(session.timeline().active_tempo_at(1920).milli_bpm, 165_000);
    assert_eq!(
        session
            .timeline()
            .active_signature_at(0)
            .signature
            .numerator,
        4
    );
    let after_fp = session.timeline().fingerprint_fnv1a64();
    assert_ne!(before_fp, after_fp);

    assert!(session.undo());
    assert_eq!(session.timeline().fingerprint_fnv1a64(), before_fp);
    assert!(session.redo());
    assert_eq!(session.timeline().fingerprint_fnv1a64(), after_fp);
    Ok(())
}

#[test]
fn revision_conflict_and_selection_mismatch_and_overflow_guards()
-> Result<(), TempoSignaturePasteError> {
    let timeline = TempoSignatureTimeline::new(960)?;
    let clipboard = timeline.copy_range(TickRange::new(0, 3840)?, TrackSelection::TempoOnly)?;

    let conflict_opts = PasteOptions {
        expected_revision: Some(99),
        ..PasteOptions::default()
    };
    assert!(matches!(
        timeline.simulate_paste(&clipboard, &conflict_opts),
        Err(TempoSignaturePasteError::RevisionConflict {
            expected: 99,
            actual: 0
        })
    ));

    let mismatch_opts = PasteOptions {
        selection: TrackSelection::Both,
        ..PasteOptions::default()
    };
    assert!(matches!(
        timeline.simulate_paste(&clipboard, &mismatch_opts),
        Err(TempoSignaturePasteError::SelectionMismatch { .. })
    ));

    let overflow_opts = PasteOptions {
        target_tick: u64::MAX - 10,
        selection: TrackSelection::TempoOnly,
        incomplete_policy: IncompleteMeasurePolicy::AllowIncomplete,
        ..PasteOptions::default()
    };
    assert!(matches!(
        timeline.simulate_paste(&clipboard, &overflow_opts),
        Err(TempoSignaturePasteError::TickOverflow { .. })
    ));
    Ok(())
}

#[test]
fn validation_helpers_reject_invalid_inputs() {
    assert!(matches!(
        TempoSignatureTimeline::new(0),
        Err(TempoSignaturePasteError::InvalidPpq { ppq: 0 })
    ));
    assert!(matches!(
        TempoSignatureTimeline::new(100),
        Err(TempoSignaturePasteError::InvalidPpq { ppq: 100 })
    ));
    assert!(matches!(
        TickRange::new(100, 100),
        Err(TempoSignaturePasteError::InvalidRange {
            start_tick: 100,
            end_tick: 100
        })
    ));
    assert!(matches!(
        TempoPoint::new(0, 5_000, TempoCurveKind::Step),
        Err(TempoSignaturePasteError::InvalidTempoMilliBpm { milli_bpm: 5_000 })
    ));
    assert!(matches!(
        TimeSignature::new(4, 3),
        Err(TempoSignaturePasteError::InvalidTimeSignature {
            numerator: 4,
            denominator: 3
        })
    ));
    let timeline = TempoSignatureTimeline::with_default_ppq();
    assert!(matches!(
        PasteSession::new(timeline, 0),
        Err(TempoSignaturePasteError::InvalidUndoDepth { depth: 0 })
    ));
}
