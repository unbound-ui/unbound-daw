use super::{
    DropReason, LegatoMode, MidiNote, OverlapPolicy, ShortNoteAction, SpecError, TrimLegatoConfig,
    compute_overlap_ticks, process_notes, validate_config, validate_notes,
};

fn note(id: u64, channel: u8, pitch: u8, start_tick: u64, duration_ticks: u64) -> MidiNote {
    MidiNote {
        id,
        channel,
        pitch,
        velocity: 100,
        start_tick,
        duration_ticks,
    }
}

#[test]
fn trim_earlier_resolves_overlap_and_drops_tiny_remainder() -> Result<(), SpecError> {
    let config = TrimLegatoConfig {
        min_gate_ticks: 20,
        overlap_policy: OverlapPolicy::TrimEarlier,
        short_note_action: ShortNoteAction::Drop,
        ..TrimLegatoConfig::default()
    };
    let notes = [
        note(1, 0, 60, 0, 200),
        note(2, 0, 60, 100, 150),
        note(3, 0, 60, 110, 120),
    ];
    let report = process_notes(&notes, &config)?;
    assert_eq!(report.notes.len(), 2);
    assert_eq!(report.notes[0].id, 1);
    assert_eq!(report.notes[0].duration_ticks, 100);
    assert_eq!(report.notes[1].id, 3);
    assert_eq!(report.notes[1].duration_ticks, 120);
    assert_eq!(report.dropped.len(), 1);
    assert_eq!(report.dropped[0].note_id, 2);
    assert_eq!(report.dropped[0].reason, DropReason::TrimmedBelowMinGate);
    assert_eq!(report.total_overlap_removed_ticks, 240);
    Ok(())
}

#[test]
fn keep_earlier_trim_later_start_and_drop_engulfed() -> Result<(), SpecError> {
    let config = TrimLegatoConfig {
        min_gate_ticks: 15,
        overlap_policy: OverlapPolicy::KeepEarlierTrimLaterStart,
        short_note_action: ShortNoteAction::Drop,
        ..TrimLegatoConfig::default()
    };
    let notes = [
        note(1, 0, 64, 0, 300),
        note(2, 0, 64, 100, 100),
        note(3, 0, 64, 200, 250),
    ];
    let report = process_notes(&notes, &config)?;
    assert_eq!(report.notes.len(), 2);
    assert_eq!(report.notes[0].id, 1);
    assert_eq!(report.notes[0].start_tick, 0);
    assert_eq!(report.notes[0].duration_ticks, 300);
    assert_eq!(report.notes[1].id, 3);
    assert_eq!(report.notes[1].start_tick, 300);
    assert_eq!(report.notes[1].duration_ticks, 150);
    assert_eq!(report.dropped.len(), 1);
    assert_eq!(report.dropped[0].note_id, 2);
    assert_eq!(report.dropped[0].reason, DropReason::OverlapDominated);
    Ok(())
}

#[test]
fn reject_overlap_reports_chinese_error() {
    let config = TrimLegatoConfig {
        overlap_policy: OverlapPolicy::RejectOverlap,
        ..TrimLegatoConfig::default()
    };
    let notes = [note(10, 1, 67, 0, 480), note(11, 1, 67, 240, 480)];
    let res = process_notes(&notes, &config);
    assert!(matches!(
        res,
        Err(SpecError::SamePitchOverlapConflict {
            earlier_id: 10,
            later_id: 11,
            channel: 1,
            pitch: 67,
            overlap_ticks: 240,
        })
    ));
    if let Err(err) = res {
        let msg = err.to_string();
        assert!(msg.contains("同音高重叠冲突"));
        assert!(msg.contains("240"));
    }
}

#[test]
fn keep_longest_preserves_dominant_note() -> Result<(), SpecError> {
    let config = TrimLegatoConfig {
        overlap_policy: OverlapPolicy::KeepLongest,
        ..TrimLegatoConfig::default()
    };
    let notes = [
        note(1, 0, 62, 0, 120),
        note(2, 0, 62, 50, 400),
        note(3, 0, 62, 200, 100),
    ];
    let report = process_notes(&notes, &config)?;
    assert_eq!(report.notes.len(), 1);
    assert_eq!(report.notes[0].id, 2);
    assert_eq!(report.dropped.len(), 2);
    assert!(
        report
            .dropped
            .iter()
            .all(|d| d.reason == DropReason::OverlapDominated)
    );
    Ok(())
}

#[test]
fn legato_same_pitch_extends_with_margin_and_gap_cap() -> Result<(), SpecError> {
    let config = TrimLegatoConfig {
        legato_mode: LegatoMode::SamePitch,
        legato_margin_ticks: 10,
        max_legato_gap_ticks: 200,
        ..TrimLegatoConfig::default()
    };
    let notes = [
        note(1, 0, 60, 0, 100),
        note(2, 0, 60, 250, 100),
        note(3, 0, 60, 800, 100),
    ];
    let report = process_notes(&notes, &config)?;
    assert_eq!(report.notes.len(), 3);
    assert_eq!(report.notes[0].duration_ticks, 240);
    assert_eq!(report.notes[1].duration_ticks, 100);
    assert_eq!(report.total_legato_added_ticks, 140);
    assert!(report.extended_note_ids.contains(&1));
    assert!(!report.extended_note_ids.contains(&2));
    Ok(())
}

#[test]
fn legato_same_channel_monophonic_extends_across_pitches() -> Result<(), SpecError> {
    let config = TrimLegatoConfig {
        legato_mode: LegatoMode::SameChannelMonophonic,
        legato_margin_ticks: 5,
        max_legato_gap_ticks: 500,
        ..TrimLegatoConfig::default()
    };
    let notes = [
        note(1, 2, 60, 0, 100),
        note(2, 2, 64, 200, 100),
        note(3, 3, 60, 250, 100),
    ];
    let report = process_notes(&notes, &config)?;
    assert_eq!(report.notes.len(), 3);
    let n1 = report.notes.iter().find(|n| n.id == 1);
    assert_eq!(n1.map(|n| n.duration_ticks), Some(195));
    assert!(report.extended_note_ids.contains(&1));
    assert_eq!(report.total_legato_added_ticks, 95);
    Ok(())
}

#[test]
fn min_gate_clamp_and_collision_drop() -> Result<(), SpecError> {
    let config = TrimLegatoConfig {
        min_gate_ticks: 30,
        short_note_action: ShortNoteAction::ClampToMinGate,
        ..TrimLegatoConfig::default()
    };
    let notes = [
        note(1, 0, 48, 0, 10),
        note(2, 0, 48, 20, 100),
        note(3, 0, 50, 0, 10),
    ];
    let report = process_notes(&notes, &config)?;
    assert_eq!(report.notes.len(), 2);
    assert_eq!(report.dropped.len(), 1);
    assert_eq!(report.dropped[0].note_id, 1);
    assert_eq!(report.dropped[0].reason, DropReason::ClampedCollision);
    assert!(report.clamped_note_ids.contains(&3));
    let n3 = report.notes.iter().find(|n| n.id == 3);
    assert_eq!(n3.map(|n| n.duration_ticks), Some(30));
    Ok(())
}

#[test]
fn min_gate_reject_returns_error() {
    let config = TrimLegatoConfig {
        min_gate_ticks: 24,
        short_note_action: ShortNoteAction::Reject,
        ..TrimLegatoConfig::default()
    };
    let notes = [note(7, 0, 60, 0, 12)];
    let res = process_notes(&notes, &config);
    assert!(matches!(
        res,
        Err(SpecError::BelowMinGateRejected {
            note_id: 7,
            duration_ticks: 12,
            min_gate_ticks: 24,
        })
    ));
}

#[test]
fn input_validation_catches_invalid_config_and_notes() {
    let bad_ppq = TrimLegatoConfig {
        ppq: 0,
        ..TrimLegatoConfig::default()
    };
    assert!(matches!(
        validate_config(&bad_ppq),
        Err(SpecError::InvalidPpq { ppq: 0 })
    ));

    let cfg = TrimLegatoConfig {
        reject_zero_duration_input: true,
        ..TrimLegatoConfig::default()
    };
    assert!(matches!(
        validate_notes(&[], &cfg),
        Err(SpecError::EmptyNoteList)
    ));
    assert!(matches!(
        validate_notes(&[note(1, 16, 60, 0, 100)], &cfg),
        Err(SpecError::InvalidChannel {
            note_id: 1,
            channel: 16
        })
    ));
    assert!(matches!(
        validate_notes(&[note(1, 0, 128, 0, 100)], &cfg),
        Err(SpecError::InvalidPitch {
            note_id: 1,
            pitch: 128
        })
    ));
    assert!(matches!(
        validate_notes(&[note(1, 0, 60, 0, 0)], &cfg),
        Err(SpecError::ZeroDurationNote { note_id: 1 })
    ));
    assert!(matches!(
        validate_notes(&[note(1, 0, 60, 0, 100), note(1, 0, 62, 0, 100)], &cfg),
        Err(SpecError::DuplicateNoteId { note_id: 1 })
    ));
    assert!(matches!(
        compute_overlap_ticks(&note(1, 0, 60, 0, 100), &note(2, 0, 61, 50, 100)),
        Ok(0)
    ));
}
