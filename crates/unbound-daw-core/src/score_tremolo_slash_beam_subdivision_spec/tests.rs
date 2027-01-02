use super::*;

fn default_single_request(
    primary_value: WrittenNoteValue,
    slash_spec: TremoloSlashSpec,
) -> TremoloRequest {
    TremoloRequest {
        kind: TremoloKind::SingleNote,
        primary_value,
        secondary_value: None,
        slash_spec,
        stem_direction: StemDirection::Up,
        stem_length_milli: 3500,
        horizontal_stem_gap_milli: 0,
        primary_pitch: 60,
        secondary_pitch: None,
        velocity: 96,
        ppq: 960,
        tuplet_actual: 1,
        tuplet_normal: 1,
    }
}

fn default_two_note_request(
    primary_value: WrittenNoteValue,
    slash_spec: TremoloSlashSpec,
) -> TremoloRequest {
    TremoloRequest {
        kind: TremoloKind::TwoNoteAlternating,
        primary_value,
        secondary_value: Some(primary_value),
        slash_spec,
        stem_direction: StemDirection::Up,
        stem_length_milli: 3500,
        horizontal_stem_gap_milli: 3000,
        primary_pitch: 60,
        secondary_pitch: Some(64),
        velocity: 88,
        ppq: 960,
        tuplet_actual: 1,
        tuplet_normal: 1,
    }
}

#[test]
fn single_quarter_with_two_slashes_subdivides_to_sixteenth() {
    let rules = TremoloClearanceRules::default();
    let req = default_single_request(WrittenNoteValue::Quarter, TremoloSlashSpec::Two);
    let spec = resolve_tremolo_spec(&req, &rules);
    assert!(spec.is_ok());
    if let Ok(resolved) = spec {
        assert_eq!(resolved.placement.slash_count, 2);
        assert_eq!(resolved.placement.beam_count, 0);
        assert_eq!(resolved.placement.effective_beam_count, 2);
        assert!(resolved.placement.avoided_primary_beams);
        assert!(resolved.placement.horizontal_gap_sufficient);
        assert_eq!(resolved.playback.total_duration_ticks, 960);
        assert_eq!(resolved.playback.subdivision_step_ticks, 240);
        assert_eq!(resolved.playback.events.len(), 4);
        assert_eq!(resolved.playback.unique_offsets().len(), 4);
        let hist = resolved.playback.pitch_histogram();
        assert_eq!(hist.get(&60).copied(), Some(4));
    }
}

#[test]
fn single_eighth_with_two_slashes_avoids_beam_and_hits_thirty_second() {
    let rules = TremoloClearanceRules::default();
    let mut req = default_single_request(WrittenNoteValue::Eighth, TremoloSlashSpec::Two);
    req.stem_length_milli = 2600;
    let spec = resolve_tremolo_spec(&req, &rules);
    assert!(spec.is_ok());
    if let Ok(resolved) = spec {
        assert_eq!(resolved.placement.beam_count, 1);
        assert_eq!(resolved.placement.slash_count, 2);
        assert_eq!(resolved.placement.effective_beam_count, 3);
        assert!(resolved.placement.stem_extension_milli > 0);
        assert!(resolved.placement.avoided_primary_beams);
        assert_eq!(resolved.playback.total_duration_ticks, 480);
        assert_eq!(resolved.playback.subdivision_step_ticks, 120);
        assert_eq!(resolved.playback.events.len(), 4);
    }
}

#[test]
fn single_note_exceeding_four_effective_beams_is_rejected() {
    let rules = TremoloClearanceRules::default();
    let req = default_single_request(WrittenNoteValue::Sixteenth, TremoloSlashSpec::Three);
    let result = resolve_tremolo_spec(&req, &rules);
    assert_eq!(
        result,
        Err(TremoloSpecError::EffectiveBeamCountExceeded {
            beam_count: 2,
            slash_count: 3,
            limit: 4,
        })
    );
    if let Err(err) = result {
        let msg = err.to_string();
        assert!(msg.contains("超出上限"));
    }
}

#[test]
fn two_note_half_alternates_sixteenth_notes() {
    let rules = TremoloClearanceRules::default();
    let req = default_two_note_request(WrittenNoteValue::Half, TremoloSlashSpec::Two);
    let result = resolve_tremolo_spec(&req, &rules);
    assert!(result.is_ok());
    if let Ok(resolved) = result {
        assert_eq!(resolved.playback.total_duration_ticks, 1920);
        assert_eq!(resolved.playback.subdivision_step_ticks, 240);
        assert_eq!(resolved.playback.events.len(), 8);
        assert_eq!(resolved.playback.events[0].pitch, 60);
        assert_eq!(resolved.playback.events[1].pitch, 64);
        assert_eq!(resolved.playback.events[2].pitch, 60);
        let hist = resolved.playback.pitch_histogram();
        assert_eq!(hist.get(&60).copied(), Some(4));
        assert_eq!(hist.get(&64).copied(), Some(4));
    }
}

#[test]
fn two_note_rejects_narrow_horizontal_gap() {
    let rules = TremoloClearanceRules::default();
    let mut req = default_two_note_request(WrittenNoteValue::Quarter, TremoloSlashSpec::Two);
    req.horizontal_stem_gap_milli = 1200;
    let result = resolve_slash_placement(&req, &rules);
    assert_eq!(
        result,
        Err(TremoloSpecError::TwoNoteGapTooNarrow {
            gap_milli: 1200,
            min_milli: 2400,
        })
    );
}

#[test]
fn two_note_rejects_mismatched_durations_and_same_pitch() {
    let rules = TremoloClearanceRules::default();
    let mut req = default_two_note_request(WrittenNoteValue::Half, TremoloSlashSpec::Two);
    req.secondary_value = Some(WrittenNoteValue::Quarter);
    assert_eq!(
        resolve_tremolo_spec(&req, &rules),
        Err(TremoloSpecError::MismatchedTwoNoteDurations {
            primary: WrittenNoteValue::Half,
            secondary: WrittenNoteValue::Quarter,
        })
    );

    req.secondary_value = Some(WrittenNoteValue::Half);
    req.secondary_pitch = Some(60);
    assert_eq!(
        resolve_tremolo_spec(&req, &rules),
        Err(TremoloSpecError::IdenticalTwoNotePitches { pitch: 60 })
    );
}

#[test]
fn unmeasured_buzz_allows_sixteenth_note_and_marks_unmeasured() {
    let rules = TremoloClearanceRules::default();
    let req = default_single_request(
        WrittenNoteValue::Sixteenth,
        TremoloSlashSpec::UnmeasuredBuzz,
    );
    let result = resolve_tremolo_spec(&req, &rules);
    assert!(result.is_ok());
    if let Ok(resolved) = result {
        assert!(resolved.playback.is_unmeasured);
        assert_eq!(resolved.placement.slash_count, 3);
        assert_eq!(resolved.playback.total_duration_ticks, 240);
        assert_eq!(resolved.playback.events.len(), 2);
    }
}

#[test]
fn tuplet_scaling_preserves_total_duration() {
    let rules = TremoloClearanceRules::default();
    let mut req = default_single_request(WrittenNoteValue::Quarter, TremoloSlashSpec::Two);
    req.tuplet_actual = 3;
    req.tuplet_normal = 2;
    let result = build_playback_plan(&req, &rules);
    assert!(result.is_ok());
    if let Ok(plan) = result {
        assert_eq!(plan.total_duration_ticks, 640);
        let sum: u32 = plan.events.iter().map(|e| e.duration_tick).sum();
        assert_eq!(sum, plan.total_duration_ticks);
    }
}

#[test]
fn batch_audit_collects_distribution_and_issues() {
    let rules = TremoloClearanceRules::default();
    let items = vec![
        TremoloMeasureItem {
            measure_index: 1,
            beat_index: 1,
            request: default_single_request(WrittenNoteValue::Quarter, TremoloSlashSpec::One),
        },
        TremoloMeasureItem {
            measure_index: 1,
            beat_index: 2,
            request: default_two_note_request(WrittenNoteValue::Half, TremoloSlashSpec::Three),
        },
        TremoloMeasureItem {
            measure_index: 2,
            beat_index: 1,
            request: default_single_request(WrittenNoteValue::SixtyFourth, TremoloSlashSpec::One),
        },
    ];
    let audit = audit_tremolo_batch(&items, &rules);
    assert_eq!(audit.resolved.len(), 2);
    assert_eq!(audit.issues.len(), 1);
    assert_eq!(audit.issues[0].measure_index, 2);
    assert_eq!(audit.slash_count_distribution.get(&1).copied(), Some(1));
    assert_eq!(audit.slash_count_distribution.get(&3).copied(), Some(1));
    assert!(audit.affected_measures.contains(&1));
    assert!(audit.affected_measures.contains(&2));
}

#[test]
fn whole_note_single_tremolo_has_stem_clearance_without_beam() {
    let rules = TremoloClearanceRules::default();
    let mut req = default_single_request(WrittenNoteValue::Whole, TremoloSlashSpec::Three);
    req.stem_direction = StemDirection::None;
    req.stem_length_milli = 0;
    let result = resolve_slash_placement(&req, &rules);
    assert!(result.is_ok());
    if let Ok(placement) = result {
        assert_eq!(placement.beam_count, 0);
        assert_eq!(placement.slash_count, 3);
        assert_eq!(placement.slash_offsets_from_notehead_milli.len(), 3);
        assert!(placement.avoided_primary_beams);
    }
}
