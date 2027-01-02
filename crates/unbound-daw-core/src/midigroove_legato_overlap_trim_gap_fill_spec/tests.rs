use super::*;

fn make_note(id: u64, channel: u8, pitch: u8, velocity: u8, start: u64, dur: u64) -> MidiNoteEvent {
    MidiNoteEvent {
        id,
        channel,
        pitch,
        velocity,
        start_tick: start,
        duration_ticks: dur,
    }
}

#[test]
fn test_normalize_tick_to_960_legacy_and_exact() {
    assert_eq!(normalize_tick_to_960(480, 480), Ok(960));
    assert_eq!(normalize_tick_to_960(240, 480), Ok(480));
    assert_eq!(normalize_tick_to_960(960, 960), Ok(960));
    assert_eq!(normalize_tick_to_960(100, 120), Ok(800));
    assert!(matches!(
        normalize_tick_to_960(100, 0),
        Err(LegatoSpecError::InvalidPpq { actual: 0 })
    ));
}

#[test]
fn test_trim_overlap_per_channel_pitch() -> Result<(), LegatoSpecError> {
    let notes = [
        make_note(1, 0, 60, 100, 0, 1200),
        make_note(2, 0, 60, 95, 960, 960),
    ];
    let config = LegatoConfig::default();
    let report = apply_legato(&notes, &config)?;
    assert_eq!(report.trimmed_count, 1);
    assert_eq!(report.gap_filled_count, 0);
    assert_eq!(report.total_trimmed_ticks, 240);
    assert_eq!(report.notes[0].duration_ticks, 960);
    assert_eq!(report.notes[1].duration_ticks, 960);
    assert_eq!(report.is_clean_legato(&config), Ok(true));
    Ok(())
}

#[test]
fn test_gap_fill_with_target_gap_and_max_threshold() -> Result<(), LegatoSpecError> {
    let notes = [
        make_note(1, 0, 64, 90, 0, 400),
        make_note(2, 0, 64, 90, 960, 480),
        make_note(3, 0, 64, 90, 4800, 480),
    ];
    let config = LegatoConfig {
        target_gap_ticks: 20,
        max_gap_ticks: 960,
        ..LegatoConfig::default()
    };
    let report = apply_legato(&notes, &config)?;
    assert_eq!(report.gap_filled_count, 1);
    assert_eq!(report.notes[0].duration_ticks, 940);
    assert_eq!(report.notes[1].duration_ticks, 480);
    assert_eq!(report.total_filled_ticks, 540);
    assert_eq!(report.is_clean_legato(&config), Ok(true));
    Ok(())
}

#[test]
fn test_bounded_gap_fill_limits_extension() -> Result<(), LegatoSpecError> {
    let notes = [
        make_note(1, 0, 62, 100, 0, 200),
        make_note(2, 0, 62, 100, 1000, 500),
    ];
    let config = LegatoConfig {
        gap_fill_policy: GapFillPolicy::ExtendToNextBounded {
            max_extension_ticks: 250,
        },
        max_gap_ticks: 1000,
        ..LegatoConfig::default()
    };
    let report = apply_legato(&notes, &config)?;
    assert_eq!(report.gap_filled_count, 1);
    assert_eq!(report.notes[0].duration_ticks, 450);
    assert_eq!(report.total_filled_ticks, 250);
    Ok(())
}

#[test]
fn test_monophonic_scope_trims_across_different_pitches() -> Result<(), LegatoSpecError> {
    let notes = [
        make_note(1, 0, 60, 100, 0, 1000),
        make_note(2, 1, 67, 100, 600, 800),
    ];
    let config = LegatoConfig {
        scope: LegatoScope::Monophonic,
        target_gap_ticks: 10,
        ..LegatoConfig::default()
    };
    let report = apply_legato(&notes, &config)?;
    assert_eq!(report.notes[0].duration_ticks, 590);
    assert_eq!(
        verify_monophonic_non_overlapping(&report.notes, LegatoScope::Monophonic, 10),
        Ok(true)
    );
    Ok(())
}

#[test]
fn test_remove_contained_policy() -> Result<(), LegatoSpecError> {
    let notes = [
        make_note(1, 0, 60, 100, 0, 2000),
        make_note(2, 0, 60, 80, 400, 300),
        make_note(3, 0, 60, 90, 2200, 400),
    ];
    let config = LegatoConfig {
        overlap_policy: OverlapPolicy::RemoveContained,
        gap_fill_policy: GapFillPolicy::Off,
        ..LegatoConfig::default()
    };
    let report = apply_legato(&notes, &config)?;
    assert_eq!(report.removed_count, 1);
    assert!(report.removed_note_ids.contains(&2));
    assert_eq!(report.notes.len(), 2);
    Ok(())
}

#[test]
fn test_clamp_min_duration_when_simultaneous_start() -> Result<(), LegatoSpecError> {
    let notes = [
        make_note(1, 0, 60, 90, 480, 960),
        make_note(2, 0, 60, 110, 480, 960),
    ];
    let config = LegatoConfig {
        overlap_policy: OverlapPolicy::TrimEarlierKeepMinDuration,
        min_duration_ticks: 60,
        gap_fill_policy: GapFillPolicy::Off,
        ..LegatoConfig::default()
    };
    let report = apply_legato(&notes, &config)?;
    assert_eq!(report.min_duration_clamped_count, 1);
    assert_eq!(report.notes[0].id, 1);
    assert_eq!(report.notes[0].duration_ticks, 60);
    assert_eq!(report.notes[1].id, 2);
    assert_eq!(report.notes[1].duration_ticks, 960);
    Ok(())
}

#[test]
fn test_boundary_policy_trim_and_extend() -> Result<(), LegatoSpecError> {
    let notes_trim = [make_note(1, 0, 60, 100, 960, 1200)];
    let config_trim = LegatoConfig {
        boundary_policy: BoundaryPolicy::TrimOrExtendToClipEnd {
            clip_end_tick: 1920,
        },
        ..LegatoConfig::default()
    };
    let report_trim = apply_legato(&notes_trim, &config_trim)?;
    assert_eq!(report_trim.boundary_adjusted_count, 1);
    assert_eq!(report_trim.notes[0].duration_ticks, 960);

    let notes_ext = [make_note(1, 0, 60, 100, 960, 480)];
    let report_ext = apply_legato(&notes_ext, &config_trim)?;
    assert_eq!(report_ext.boundary_adjusted_count, 1);
    assert_eq!(report_ext.notes[0].duration_ticks, 960);
    assert_eq!(report_ext.total_filled_ticks, 480);
    Ok(())
}

#[test]
fn test_preserve_overlap_policy_keeps_overlap() -> Result<(), LegatoSpecError> {
    let notes = [
        make_note(1, 0, 60, 100, 0, 1200),
        make_note(2, 0, 60, 100, 960, 960),
    ];
    let config = LegatoConfig {
        overlap_policy: OverlapPolicy::PreserveOverlap,
        gap_fill_policy: GapFillPolicy::Off,
        ..LegatoConfig::default()
    };
    let report = apply_legato(&notes, &config)?;
    assert_eq!(report.trimmed_count, 0);
    assert_eq!(report.unchanged_count, 2);
    assert_eq!(report.notes[0].duration_ticks, 1200);
    assert_eq!(
        verify_monophonic_non_overlapping(&report.notes, LegatoScope::PerChannelPitch, 0),
        Ok(false)
    );
    Ok(())
}

#[test]
fn test_validation_errors_are_simplified_chinese() {
    let bad_channel = [make_note(10, 16, 60, 100, 0, 480)];
    let err = apply_legato(&bad_channel, &LegatoConfig::default());
    assert!(matches!(
        err,
        Err(LegatoSpecError::InvalidChannel {
            note_id: 10,
            channel: 16
        })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("通道非法"));
    }

    let dup_notes = [
        make_note(5, 0, 60, 100, 0, 480),
        make_note(5, 0, 62, 100, 480, 480),
    ];
    let dup_err = apply_legato(&dup_notes, &LegatoConfig::default());
    assert!(matches!(
        dup_err,
        Err(LegatoSpecError::DuplicateNoteId { note_id: 5 })
    ));
    if let Err(e) = dup_err {
        assert!(e.to_string().contains("重复音符编号"));
    }

    let bad_cfg = LegatoConfig {
        target_gap_ticks: 500,
        max_gap_ticks: 200,
        ..LegatoConfig::default()
    };
    let cfg_err = bad_cfg.validate();
    assert!(matches!(
        cfg_err,
        Err(LegatoSpecError::TargetGapExceedsMax { .. })
    ));
    if let Err(e) = cfg_err {
        assert!(e.to_string().contains("不能大于"));
    }
}

#[test]
fn test_detect_overlaps_and_gaps_reports_both() -> Result<(), LegatoSpecError> {
    let notes = [
        make_note(1, 0, 60, 100, 0, 600),
        make_note(2, 0, 60, 100, 480, 240),
        make_note(3, 0, 60, 100, 960, 480),
    ];
    let diags = detect_overlaps_and_gaps(&notes, &LegatoConfig::default())?;
    assert_eq!(diags.len(), 2);
    assert_eq!(diags[0].overlap_ticks, 120);
    assert_eq!(diags[0].gap_ticks, 0);
    assert_eq!(diags[1].overlap_ticks, 0);
    assert_eq!(diags[1].gap_ticks, 240);
    Ok(())
}

#[test]
fn test_empty_notes_succeeds() -> Result<(), LegatoSpecError> {
    let report = apply_legato(&[], &LegatoConfig::default())?;
    assert!(report.notes.is_empty());
    assert_eq!(report.unchanged_count, 0);
    assert_eq!(report.trimmed_count, 0);
    assert_eq!(report.gap_filled_count, 0);
    Ok(())
}
