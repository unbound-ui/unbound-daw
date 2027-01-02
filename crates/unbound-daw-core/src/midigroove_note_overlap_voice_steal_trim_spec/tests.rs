use super::*;

fn note(note_id: u64, channel: u8, pitch: u8, start_tick: u64, end_tick: u64) -> RawNoteEvent {
    RawNoteEvent {
        note_id,
        channel,
        pitch,
        start_tick,
        end_tick,
        velocity: 100,
    }
}

fn pedal(event_id: u64, channel: u8, tick: u64, value: u8) -> SustainPedalEvent {
    SustainPedalEvent {
        event_id,
        channel,
        tick,
        value,
    }
}

#[test]
fn trims_overlapping_same_pitch_earlier_note() {
    let policy = OverlapTrimPolicy::default();
    let input = [note(1, 0, 60, 0, 960), note(2, 0, 60, 480, 1200)];
    let report = match normalize_and_trim_notes(&input, &[], &policy) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外错误：{err}");
            return;
        }
    };
    assert_eq!(report.notes.len(), 2);
    assert_eq!(report.notes[0].note_id, 1);
    assert_eq!(report.notes[0].end_tick, 480);
    assert!(report.notes[0].was_trimmed);
    assert_eq!(report.notes[0].trimmed_ticks, 480);
    assert_eq!(report.notes[1].note_id, 2);
    assert_eq!(report.notes[1].start_tick, 480);
    assert_eq!(report.notes[1].end_tick, 1200);
    assert_eq!(report.diagnostics.trimmed_note_count, 1);
    assert_eq!(report.diagnostics.total_trimmed_ticks, 480);
}

#[test]
fn filters_zero_duration_and_short_notes() {
    let policy = OverlapTrimPolicy {
        min_duration_ticks: 10,
        filter_zero_duration: true,
        ..OverlapTrimPolicy::default()
    };
    let input = [
        note(1, 0, 60, 0, 0),
        note(2, 0, 62, 100, 105),
        note(3, 0, 64, 200, 440),
    ];
    let report = match normalize_and_trim_notes(&input, &[], &policy) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外错误：{err}");
            return;
        }
    };
    assert_eq!(report.notes.len(), 1);
    assert_eq!(report.notes[0].note_id, 3);
    assert_eq!(report.diagnostics.zero_duration_dropped, 1);
    assert_eq!(report.diagnostics.below_min_duration_dropped, 1);
    assert_eq!(report.dropped[0].reason, DropReason::ZeroDuration);
    assert_eq!(report.dropped[1].reason, DropReason::BelowMinDuration);
}

#[test]
fn keeps_different_channels_and_pitches_independent() {
    let policy = OverlapTrimPolicy::default();
    let input = [
        note(1, 0, 60, 0, 960),
        note(2, 1, 60, 240, 1200),
        note(3, 0, 64, 240, 1200),
    ];
    let report = match normalize_and_trim_notes(&input, &[], &policy) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外错误：{err}");
            return;
        }
    };
    assert_eq!(report.notes.len(), 3);
    assert_eq!(report.diagnostics.trimmed_note_count, 0);
    assert_eq!(report.diagnostics.per_channel_counts.get(&0), Some(&2));
    assert_eq!(report.diagnostics.per_channel_counts.get(&1), Some(&1));
}

#[test]
fn reject_later_overlap_mode_preserves_first_note() {
    let policy = OverlapTrimPolicy {
        trim_mode: TrimMode::RejectLaterOverlap,
        ..OverlapTrimPolicy::default()
    };
    let input = [note(1, 0, 60, 0, 960), note(2, 0, 60, 480, 1440)];
    let report = match normalize_and_trim_notes(&input, &[], &policy) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外错误：{err}");
            return;
        }
    };
    assert_eq!(report.notes.len(), 1);
    assert_eq!(report.notes[0].note_id, 1);
    assert_eq!(report.notes[0].end_tick, 960);
    assert_eq!(report.diagnostics.overlap_dropped, 1);
    assert_eq!(report.dropped[0].reason, DropReason::OverlapRejected);
}

#[test]
fn keep_longest_mode_prefers_longer_note() {
    let policy = OverlapTrimPolicy {
        trim_mode: TrimMode::KeepLongest,
        ..OverlapTrimPolicy::default()
    };
    let input = [note(1, 0, 60, 0, 200), note(2, 0, 60, 100, 900)];
    let report = match normalize_and_trim_notes(&input, &[], &policy) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外错误：{err}");
            return;
        }
    };
    assert_eq!(report.notes.len(), 1);
    assert_eq!(report.notes[0].note_id, 2);
    assert_eq!(report.diagnostics.overlap_dropped, 1);
}

#[test]
fn same_channel_sustain_extends_and_clamps_before_retrigger() {
    let policy = OverlapTrimPolicy {
        sustain_mode: SustainBoundaryMode::ClampToPedalRelease,
        timeline_end_tick: Some(4000),
        ..OverlapTrimPolicy::default()
    };
    let input = [
        note(1, 0, 60, 0, 400),
        note(2, 0, 60, 800, 1000),
        note(3, 1, 60, 0, 400),
    ];
    let sustain = [pedal(1, 0, 200, 127), pedal(2, 0, 1500, 0)];
    let report = match normalize_and_trim_notes(&input, &sustain, &policy) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外错误：{err}");
            return;
        }
    };
    assert_eq!(report.notes.len(), 3);
    let n1 = report.notes.iter().find(|n| n.note_id == 1);
    let n2 = report.notes.iter().find(|n| n.note_id == 2);
    let n3 = report.notes.iter().find(|n| n.note_id == 3);
    assert_eq!(n1.map(|n| n.effective_end_tick), Some(800));
    assert_eq!(n1.map(|n| n.sustain_extended), Some(true));
    assert_eq!(n2.map(|n| n.effective_end_tick), Some(1500));
    assert_eq!(n2.map(|n| n.sustain_extended), Some(true));
    assert_eq!(n3.map(|n| n.effective_end_tick), Some(400));
    assert_eq!(n3.map(|n| n.sustain_extended), Some(false));
    assert_eq!(report.diagnostics.sustain_extended_count, 2);
}

#[test]
fn strict_sustain_release_stops_before_next_same_pitch() {
    let policy = OverlapTrimPolicy {
        sustain_mode: SustainBoundaryMode::StrictReleaseBeforeRetrigger,
        ..OverlapTrimPolicy::default()
    };
    let input = [note(1, 0, 60, 0, 400), note(2, 0, 60, 800, 1000)];
    let sustain = [pedal(1, 0, 200, 127), pedal(2, 0, 1200, 0)];
    let report = match normalize_and_trim_notes(&input, &sustain, &policy) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外错误：{err}");
            return;
        }
    };
    assert_eq!(report.notes[0].effective_end_tick, 799);
    assert!(report.notes[0].sustain_extended);
}

#[test]
fn rejects_invalid_inputs_with_chinese_errors() {
    let bad_policy = OverlapTrimPolicy {
        ppq: 0,
        ..OverlapTrimPolicy::default()
    };
    let err_ppq = validate_policy(&bad_policy).err();
    assert!(matches!(
        err_ppq,
        Some(OverlapTrimError::InvalidPpq { ppq: 0 })
    ));
    if let Some(err) = err_ppq {
        assert!(err.to_string().contains("时间分辨率"));
    }

    let policy = OverlapTrimPolicy::default();
    let bad_ch = [note(1, 16, 60, 0, 100)];
    assert_eq!(
        validate_notes(&bad_ch, &policy),
        Err(OverlapTrimError::InvalidChannel { channel: 16 })
    );

    let inverted = [note(9, 0, 60, 500, 200)];
    assert_eq!(
        validate_notes(&inverted, &policy),
        Err(OverlapTrimError::InvertedNoteRange {
            note_id: 9,
            start_tick: 500,
            end_tick: 200,
        })
    );

    let dup = [note(7, 0, 60, 0, 100), note(7, 0, 62, 100, 200)];
    assert_eq!(
        validate_notes(&dup, &policy),
        Err(OverlapTrimError::DuplicateNoteId { note_id: 7 })
    );
}
