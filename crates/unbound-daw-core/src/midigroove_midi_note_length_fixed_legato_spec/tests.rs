use super::{
    GateClampSpec, LengthTransformMode, MidiNoteEvent, NoteLengthBatchSpec, NoteLengthError,
    OverlapPolicy, OverlapScope, apply_note_length_batch, canonical_ppq, compute_scaled_duration,
    detect_overlaps, scale_tick_to_ppq,
};

fn note(
    note_id: u64,
    channel: u8,
    pitch: u8,
    start_tick: u64,
    duration_ticks: u64,
) -> MidiNoteEvent {
    MidiNoteEvent {
        note_id,
        channel,
        pitch,
        velocity: 100,
        start_tick,
        duration_ticks,
    }
}

#[test]
fn canonical_ppq_is_960_and_scales_legacy_480() {
    assert_eq!(canonical_ppq(), 960);
    assert_eq!(scale_tick_to_ppq(240, 480, 960), Ok(480));
    assert_eq!(scale_tick_to_ppq(1, 960, 480), Ok(1));
    assert_eq!(scale_tick_to_ppq(320, 960, 960), Ok(320));
    assert_eq!(
        scale_tick_to_ppq(100, 0, 960),
        Err(NoteLengthError::InvalidPpq { ppq: 0 })
    );
}

#[test]
fn fixed_length_with_anti_overlap_trim_same_pitch() {
    let notes = vec![
        note(1, 0, 60, 0, 240),
        note(2, 0, 60, 480, 120),
        note(3, 0, 64, 120, 240),
    ];
    let spec = NoteLengthBatchSpec::default_fixed_960(600);
    let out = apply_note_length_batch(&notes, &spec);
    assert!(out.is_ok());
    if let Ok(result) = out {
        assert_eq!(result.summary.total_notes, 3);
        assert_eq!(result.summary.overlap_trims, 1);
        assert!(result.remaining_overlap_ids.is_empty());
        assert_eq!(result.items[0].note.note_id, 1);
        assert_eq!(result.items[0].note.duration_ticks, 479);
        assert!(result.items[0].trimmed_for_overlap);
        assert_eq!(result.items[1].note.note_id, 3);
        assert_eq!(result.items[1].note.duration_ticks, 600);
        assert_eq!(result.items[2].note.note_id, 2);
        assert_eq!(result.items[2].note.duration_ticks, 600);
    }
}

#[test]
fn scale_ratio_with_min_and_max_gate_clamp() {
    let notes = vec![
        note(10, 0, 60, 0, 40),
        note(11, 0, 62, 500, 800),
        note(12, 0, 64, 1500, 200),
    ];
    let spec = NoteLengthBatchSpec {
        ppq: 960,
        mode: LengthTransformMode::ScaleRatio {
            numerator: 3,
            denominator: 2,
        },
        gate_clamp: GateClampSpec {
            min_ticks: 120,
            max_ticks: Some(1000),
        },
        overlap_policy: OverlapPolicy::Allow,
        overlap_scope: OverlapScope::SameChannelAndPitch,
    };
    let out = apply_note_length_batch(&notes, &spec);
    assert!(out.is_ok());
    if let Ok(result) = out {
        assert_eq!(result.items[0].note.duration_ticks, 120);
        assert!(result.items[0].clamped_by_min_gate);
        assert_eq!(result.items[1].note.duration_ticks, 1000);
        assert!(result.items[1].clamped_by_max_gate);
        assert_eq!(result.items[2].note.duration_ticks, 300);
        assert_eq!(result.summary.min_gate_clamps, 1);
        assert_eq!(result.summary.max_gate_clamps, 1);
        assert_eq!(result.summary.total_duration_before, 1040);
        assert_eq!(result.summary.total_duration_after, 1420);
    }
}

#[test]
fn legato_extends_notes_to_next_onset_with_gap() {
    let notes = vec![note(21, 1, 60, 0, 120), note(22, 1, 64, 960, 200)];
    let spec = NoteLengthBatchSpec {
        ppq: 960,
        mode: LengthTransformMode::LegatoToNext {
            gap_ticks: 10,
            fallback_ticks: 480,
        },
        gate_clamp: GateClampSpec {
            min_ticks: 30,
            max_ticks: Some(1920),
        },
        overlap_policy: OverlapPolicy::TrimOrError { gap_ticks: 10 },
        overlap_scope: OverlapScope::MonophonicPerChannel,
    };
    let out = apply_note_length_batch(&notes, &spec);
    assert!(out.is_ok());
    if let Ok(result) = out {
        assert_eq!(result.items[0].note.duration_ticks, 950);
        assert!(result.items[0].extended_for_legato);
        assert_eq!(result.items[1].note.duration_ticks, 480);
        assert_eq!(result.summary.legato_extensions, 1);
        assert!(result.remaining_overlap_ids.is_empty());
        assert_eq!(result.group_counts.get(&(1, 0)).copied(), Some(2));
    }
}

#[test]
fn trim_or_error_rejects_unresolvable_overlap() {
    let notes = vec![note(1, 0, 60, 0, 400), note(2, 0, 60, 50, 400)];
    let spec = NoteLengthBatchSpec {
        ppq: 960,
        mode: LengthTransformMode::Fixed { target_ticks: 400 },
        gate_clamp: GateClampSpec {
            min_ticks: 100,
            max_ticks: None,
        },
        overlap_policy: OverlapPolicy::TrimOrError { gap_ticks: 10 },
        overlap_scope: OverlapScope::SameChannelAndPitch,
    };
    assert_eq!(
        apply_note_length_batch(&notes, &spec),
        Err(NoteLengthError::UnresolvableOverlap {
            note_id: 1,
            next_start_tick: 50,
        })
    );
}

#[test]
fn validation_errors_use_simplified_chinese_messages() {
    let err = compute_scaled_duration(100, 1, 0);
    assert_eq!(
        err,
        Err(NoteLengthError::InvalidScaleRatio {
            numerator: 1,
            denominator: 0,
        })
    );
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("比例缩放因子无效"));
    }

    let dup_notes = vec![note(7, 0, 60, 0, 120), note(7, 0, 62, 240, 120)];
    let spec = NoteLengthBatchSpec::default_fixed_960(240);
    let dup_err = apply_note_length_batch(&dup_notes, &spec);
    assert_eq!(
        dup_err,
        Err(NoteLengthError::DuplicateNoteId { note_id: 7 })
    );
    if let Err(e) = dup_err {
        assert!(e.to_string().contains("重复的音符标识"));
    }
}

#[test]
fn allow_policy_records_remaining_overlaps_and_detect_overlaps_matches() {
    let notes = vec![
        note(101, 0, 60, 0, 500),
        note(102, 0, 60, 300, 200),
        note(103, 0, 67, 100, 250),
    ];
    let spec = NoteLengthBatchSpec {
        ppq: 960,
        mode: LengthTransformMode::Fixed { target_ticks: 500 },
        gate_clamp: GateClampSpec {
            min_ticks: 1,
            max_ticks: None,
        },
        overlap_policy: OverlapPolicy::Allow,
        overlap_scope: OverlapScope::SameChannelAndPitch,
    };
    let out = apply_note_length_batch(&notes, &spec);
    assert!(out.is_ok());
    if let Ok(result) = out {
        assert!(result.remaining_overlap_ids.contains(&101));
        assert_eq!(result.remaining_overlap_ids.len(), 1);
    }

    let mono_overlaps = detect_overlaps(&notes, OverlapScope::MonophonicPerChannel);
    assert!(mono_overlaps.contains(&101));
    assert!(mono_overlaps.contains(&103));
}
