use super::*;

fn sample_triad_latch(mode: LatchMode) -> Result<LatchState, ArpConfigError> {
    let mut latch = LatchState::new(mode, 16)?;
    latch.note_on(60, 100)?;
    latch.note_on(64, 96)?;
    latch.note_on(67, 104)?;
    Ok(latch)
}

#[test]
fn latch_off_tracks_only_held_notes() -> Result<(), ArpConfigError> {
    let mut latch = sample_triad_latch(LatchMode::Off)?;
    assert_eq!(latch.active_count(), 3);
    latch.note_off(64);
    let pitches: Vec<u8> = latch.active_notes().into_iter().map(|n| n.note).collect();
    assert_eq!(pitches, vec![60, 67]);
    latch.note_off(60);
    latch.note_off(67);
    assert_eq!(latch.active_count(), 0);
    Ok(())
}

#[test]
fn latch_hold_keeps_chord_until_new_chord() -> Result<(), ArpConfigError> {
    let mut latch = sample_triad_latch(LatchMode::Hold)?;
    latch.note_off(60);
    latch.note_off(64);
    latch.note_off(67);
    assert_eq!(latch.active_count(), 3);
    latch.note_on(62, 110)?;
    let pitches: Vec<u8> = latch.active_notes().into_iter().map(|n| n.note).collect();
    assert_eq!(pitches, vec![62]);
    Ok(())
}

#[test]
fn latch_toggle_adds_and_removes_individual_notes() -> Result<(), ArpConfigError> {
    let mut latch = LatchState::new(LatchMode::Toggle, 8)?;
    latch.note_on(60, 90)?;
    latch.note_on(67, 90)?;
    latch.note_off(60);
    assert_eq!(latch.active_count(), 2);
    latch.note_on(60, 90)?;
    let pitches: Vec<u8> = latch.active_notes().into_iter().map(|n| n.note).collect();
    assert_eq!(pitches, vec![67]);
    latch.clear_latch();
    assert_eq!(latch.active_count(), 0);
    Ok(())
}

#[test]
fn latch_add_accumulates_without_replacing() -> Result<(), ArpConfigError> {
    let mut latch = LatchState::new(LatchMode::Add, 4)?;
    latch.note_on(60, 80)?;
    latch.note_off(60);
    latch.note_on(64, 80)?;
    latch.note_off(64);
    latch.note_on(67, 80)?;
    assert_eq!(latch.active_count(), 3);
    Ok(())
}

#[test]
fn latch_limit_rejects_overflow() -> Result<(), ArpConfigError> {
    let mut latch = LatchState::new(LatchMode::Add, 2)?;
    latch.note_on(60, 90)?;
    latch.note_on(64, 90)?;
    let err = latch.note_on(67, 90);
    assert_eq!(
        err,
        Err(ArpConfigError::LatchNoteLimitExceeded { count: 3, limit: 2 })
    );
    Ok(())
}

#[test]
fn step_order_variants_produce_expected_cycles() -> Result<(), ArpConfigError> {
    let mut latch = LatchState::new(LatchMode::Add, 8)?;
    latch.note_on(67, 100)?;
    latch.note_on(60, 100)?;
    latch.note_on(64, 100)?;

    let as_played = expand_octaves(&latch.active_as_played(), 1, 0)?;
    let as_played_pitches: Vec<u8> = build_ordered_cycle(&as_played, StepOrder::AsPlayed, 1)?
        .into_iter()
        .map(|(n, _)| n.note)
        .collect();
    assert_eq!(as_played_pitches, vec![67, 60, 64]);

    let sorted = expand_octaves(&latch.active_notes(), 1, 0)?;
    let up_pitches: Vec<u8> = build_ordered_cycle(&sorted, StepOrder::Up, 1)?
        .into_iter()
        .map(|(n, _)| n.note)
        .collect();
    assert_eq!(up_pitches, vec![60, 64, 67]);

    let down_pitches: Vec<u8> = build_ordered_cycle(&sorted, StepOrder::Down, 1)?
        .into_iter()
        .map(|(n, _)| n.note)
        .collect();
    assert_eq!(down_pitches, vec![67, 64, 60]);

    let up_down_inc: Vec<u8> = build_ordered_cycle(&sorted, StepOrder::UpDownInclusive, 1)?
        .into_iter()
        .map(|(n, _)| n.note)
        .collect();
    assert_eq!(up_down_inc, vec![60, 64, 67, 67, 64, 60]);

    let up_down_exc: Vec<u8> = build_ordered_cycle(&sorted, StepOrder::UpDownExclusive, 1)?
        .into_iter()
        .map(|(n, _)| n.note)
        .collect();
    assert_eq!(up_down_exc, vec![60, 64, 67, 64]);

    let down_up_inc: Vec<u8> = build_ordered_cycle(&sorted, StepOrder::DownUpInclusive, 1)?
        .into_iter()
        .map(|(n, _)| n.note)
        .collect();
    assert_eq!(down_up_inc, vec![67, 64, 60, 60, 64, 67]);

    let down_up_exc: Vec<u8> = build_ordered_cycle(&sorted, StepOrder::DownUpExclusive, 1)?
        .into_iter()
        .map(|(n, _)| n.note)
        .collect();
    assert_eq!(down_up_exc, vec![67, 64, 60, 64]);

    let converge: Vec<u8> = build_ordered_cycle(&sorted, StepOrder::Converge, 1)?
        .into_iter()
        .map(|(n, _)| n.note)
        .collect();
    assert_eq!(converge, vec![60, 67, 64]);

    let diverge: Vec<u8> = build_ordered_cycle(&sorted, StepOrder::Diverge, 1)?
        .into_iter()
        .map(|(n, _)| n.note)
        .collect();
    assert_eq!(diverge, vec![64, 67, 60]);

    Ok(())
}

#[test]
fn random_seeded_order_is_deterministic_and_rejects_zero_seed() -> Result<(), ArpConfigError> {
    let latch = sample_triad_latch(LatchMode::Hold)?;
    let expanded = expand_octaves(&latch.active_notes(), 2, 0)?;
    let err = build_ordered_cycle(&expanded, StepOrder::RandomSeeded, 0);
    assert_eq!(err, Err(ArpConfigError::ZeroSeedForRandom));

    let run_a = build_ordered_cycle(&expanded, StepOrder::RandomSeeded, 42)?;
    let run_b = build_ordered_cycle(&expanded, StepOrder::RandomSeeded, 42)?;
    assert_eq!(run_a, run_b);
    assert_eq!(run_a.len(), 6);
    Ok(())
}

#[test]
fn octave_expansion_and_bounds_check() -> Result<(), ArpConfigError> {
    let latch = sample_triad_latch(LatchMode::Hold)?;
    let expanded = expand_octaves(&latch.active_notes(), 2, 0)?;
    let pitches: Vec<u8> = expanded.into_iter().map(|(n, _)| n.note).collect();
    assert_eq!(pitches, vec![60, 64, 67, 72, 76, 79]);

    let mut high = LatchState::new(LatchMode::Hold, 4)?;
    high.note_on(120, 100)?;
    let err = expand_octaves(&high.active_notes(), 2, 0);
    assert_eq!(
        err,
        Err(ArpConfigError::OctaveOffsetOutOfRange {
            base_note: 120,
            octave_shift: 1
        })
    );
    Ok(())
}

#[test]
fn gate_ratio_and_legato_overlap_validation() -> Result<(), ArpConfigError> {
    assert_eq!(validate_gate_ratio(5_000, 100, 10_000), Ok(()));
    assert_eq!(
        validate_gate_ratio(5_000, 8_000, 6_000),
        Err(ArpConfigError::GateFloorExceedsCeiling {
            min_gate_bp: 8_000,
            max_gate_bp: 6_000
        })
    );
    assert_eq!(compute_gate_ticks(240, 7_500)?, 180);
    assert_eq!(compute_gate_ticks(240, 12_500)?, 300);

    let latch = sample_triad_latch(LatchMode::Hold)?;
    let spec = ArpSpec {
        gate_bp: 12_500,
        max_gate_bp: 15_000,
        octave_span: 2,
        step_order: StepOrder::UpDownExclusive,
        ..ArpSpec::default()
    };
    let report = validate_arp_state(&spec, &latch)?;
    assert_eq!(report.expanded_note_count, 6);
    assert_eq!(report.min_note, 60);
    assert_eq!(report.max_note, 79);
    assert_eq!(report.effective_gate_ticks, 300);
    assert!(report.is_legato_overlap);
    assert_eq!(report.unique_pitch_classes.len(), 3);
    assert_eq!(report.cycle_length, 10);
    Ok(())
}

#[test]
fn schedule_applies_swing_offset_and_chinese_errors() -> Result<(), ArpConfigError> {
    let latch = sample_triad_latch(LatchMode::Hold)?;
    let spec = ArpSpec {
        step_ticks: 240,
        gate_bp: 5_000,
        swing_bp: 1_000,
        ..ArpSpec::default()
    };
    let events = build_arp_schedule(&spec, &latch, 4)?;
    assert_eq!(events.len(), 4);
    assert_eq!(events[0].start_tick, 0);
    assert_eq!(events[1].start_tick, 264);
    assert_eq!(events[2].start_tick, 480);
    assert_eq!(events[3].start_tick, 744);
    assert_eq!(events[0].gate_ticks, 120);

    let err = ArpConfigError::ZeroSeedForRandom;
    assert_eq!(err.to_string(), "随机步进模式要求提供非零确定性种子");
    let invalid_swing = ArpSpec {
        swing_bp: 3_000,
        ..ArpSpec::default()
    };
    assert_eq!(
        validate_arp_spec(&invalid_swing),
        Err(ArpConfigError::InvalidSwingBp { swing_bp: 3_000 })
    );
    Ok(())
}
