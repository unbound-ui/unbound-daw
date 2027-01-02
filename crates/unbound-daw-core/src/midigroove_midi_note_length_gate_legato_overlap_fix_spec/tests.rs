use super::*;

fn make_note(
    id: u64,
    channel: u8,
    pitch: u8,
    start: u64,
    duration: u64,
    velocity: u8,
) -> MidiNoteEvent {
    MidiNoteEvent {
        note_id: id,
        channel,
        pitch,
        start_tick: start,
        duration_ticks: duration,
        velocity,
    }
}

#[test]
fn canonical_ppq_matches_timebase() {
    assert_eq!(canonical_ppq(), 960);
    let cfg = default_pipeline_config();
    assert_eq!(cfg.ppq, 960);
    assert!(validate_pipeline_config(&cfg).is_ok());
}

#[test]
fn rejects_legacy_ppq_and_invalid_gate_bps() {
    let mut cfg = default_pipeline_config();
    cfg.ppq = 480;
    assert_eq!(
        validate_pipeline_config(&cfg),
        Err(NoteLengthSpecError::InvalidPpq {
            actual: 480,
            expected: 960
        })
    );

    let mut gate = default_gate_config();
    gate.gate_bps = 100;
    assert!(matches!(
        validate_gate_config(&gate),
        Err(NoteLengthSpecError::InvalidGateBps { .. })
    ));
}

#[test]
fn gate_scaling_and_clamping_work_accurately() {
    let scaled = scale_duration_by_gate_bps(480, 7_500, 30, 960);
    assert_eq!(scaled, Ok((360, AdjustmentKind::GateScaled)));

    let clamped_min = scale_duration_by_gate_bps(40, 2_500, 30, 960);
    assert_eq!(clamped_min, Ok((30, AdjustmentKind::GateClampedMin)));

    let clamped_max = scale_duration_by_gate_bps(800, 15_000, 30, 960);
    assert_eq!(clamped_max, Ok((960, AdjustmentKind::GateClampedMax)));
}

#[test]
fn legato_extends_same_pitch_notes_with_gap() {
    let notes = vec![
        make_note(1, 0, 60, 0, 240, 100),
        make_note(2, 0, 60, 480, 240, 100),
        make_note(3, 0, 64, 240, 120, 90),
    ];
    let cfg = LegatoPolicyConfig {
        mode: LegatoMode::ExtendToNextSamePitch,
        gap_ticks: 10,
        respect_channel: true,
        max_extension_ticks: 960,
        shorten_if_longer: false,
    };
    let result = apply_legato_fill(&notes, &cfg, 1);
    assert!(result.is_ok());
    if let Ok((out, records)) = result {
        assert_eq!(out[0].note_id, 1);
        assert_eq!(out[0].duration_ticks, 470);
        assert_eq!(out[1].note_id, 3);
        assert_eq!(out[1].duration_ticks, 120);
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].kind, AdjustmentKind::LegatoExtended);
    }
}

#[test]
fn legato_any_pitch_and_shorten_if_longer() {
    let notes = vec![
        make_note(1, 0, 60, 0, 600, 100),
        make_note(2, 0, 64, 480, 240, 100),
    ];
    let cfg = LegatoPolicyConfig {
        mode: LegatoMode::ExtendToNextAnyPitch,
        gap_ticks: 20,
        respect_channel: true,
        max_extension_ticks: 960,
        shorten_if_longer: true,
    };
    let result = apply_legato_fill(&notes, &cfg, 1);
    assert!(result.is_ok());
    if let Ok((out, records)) = result {
        assert_eq!(out[0].duration_ticks, 460);
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].kind, AdjustmentKind::LegatoShortened);
    }
}

#[test]
fn overlap_truncate_earlier_clears_same_pitch_collision() {
    let notes = vec![
        make_note(1, 0, 60, 0, 600, 100),
        make_note(2, 0, 60, 480, 240, 90),
    ];
    let detected = detect_same_pitch_overlaps(&notes, 0);
    assert_eq!(detected, Ok(vec![(1, 2, 120)]));

    let fixed = fix_same_pitch_overlaps(&notes, OverlapFixPolicy::TruncateEarlier, 10, 15);
    assert!(fixed.is_ok());
    if let Ok((out, records)) = fixed {
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].duration_ticks, 470);
        assert_eq!(out[1].duration_ticks, 240);
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].kind, AdjustmentKind::OverlapTruncated);
    }
}

#[test]
fn overlap_drop_earlier_when_collapsed() {
    let notes = vec![
        make_note(1, 0, 60, 0, 300, 100),
        make_note(2, 0, 60, 10, 240, 90),
    ];
    let fixed = fix_same_pitch_overlaps(&notes, OverlapFixPolicy::DropEarlierIfCollapsed, 5, 20);
    assert!(fixed.is_ok());
    if let Ok((out, records)) = fixed {
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].note_id, 2);
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].kind, AdjustmentKind::OverlapDropped);
    }
}

#[test]
fn overlap_keep_higher_velocity_selects_louder_note() {
    let notes = vec![
        make_note(1, 0, 60, 0, 480, 110),
        make_note(2, 0, 60, 240, 240, 80),
    ];
    let fixed = fix_same_pitch_overlaps(&notes, OverlapFixPolicy::KeepHigherVelocity, 0, 1);
    assert!(fixed.is_ok());
    if let Ok((out, records)) = fixed {
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].note_id, 1);
        assert_eq!(records[0].note_id, 2);
        assert_eq!(records[0].kind, AdjustmentKind::OverlapDropped);
    }
}

#[test]
fn overlap_merge_same_pitch_keeps_max_end_and_velocity() {
    let notes = vec![
        make_note(1, 0, 62, 0, 480, 85),
        make_note(2, 0, 62, 240, 480, 115),
    ];
    let fixed = fix_same_pitch_overlaps(&notes, OverlapFixPolicy::MergeSamePitch, 0, 1);
    assert!(fixed.is_ok());
    if let Ok((out, records)) = fixed {
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].note_id, 1);
        assert_eq!(out[0].duration_ticks, 720);
        assert_eq!(out[0].velocity, 115);
        assert_eq!(records[0].kind, AdjustmentKind::OverlapMerged);
    }
}

#[test]
fn full_pipeline_and_gate_stats_are_deterministic() {
    let notes = vec![
        make_note(10, 0, 60, 0, 500, 100),
        make_note(11, 0, 60, 480, 480, 95),
        make_note(12, 0, 67, 240, 240, 90),
    ];
    let mut cfg = default_pipeline_config();
    cfg.gate.gate_bps = 12_000;
    cfg.legato.mode = LegatoMode::ExtendToNextSamePitch;
    cfg.legato.gap_ticks = 10;
    cfg.overlap = OverlapFixPolicy::TruncateEarlier;
    cfg.min_gap_ticks = 10;

    let report_a = run_note_length_pipeline(&notes, &cfg);
    let report_b = run_note_length_pipeline(&notes, &cfg);
    assert_eq!(report_a, report_b);
    assert!(report_a.is_ok());
    if let Ok(report) = report_a {
        assert_eq!(report.summary.input_count, 3);
        assert_eq!(report.summary.output_count, 3);
        assert_eq!(report.summary.gate_adjusted_count, 3);
        assert!(report.summary.affected_pitches.contains(&60));
        let overlaps = detect_same_pitch_overlaps(&report.notes, cfg.min_gap_ticks);
        assert_eq!(overlaps, Ok(Vec::new()));
        let stats = compute_gate_stats_by_pitch(&report.notes, 480);
        assert!(stats.is_ok());
    }
}

#[test]
fn rejects_empty_or_duplicate_note_batch() {
    let cfg = default_pipeline_config();
    assert_eq!(
        run_note_length_pipeline(&[], &cfg),
        Err(NoteLengthSpecError::EmptyBatch)
    );
    let dup = vec![
        make_note(7, 0, 60, 0, 240, 100),
        make_note(7, 0, 64, 240, 240, 100),
    ];
    assert_eq!(
        validate_note_batch(&dup),
        Err(NoteLengthSpecError::DuplicateNoteId { note_id: 7 })
    );
}
