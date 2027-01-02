use super::{
    ArpConfig, ArpDirection, ArpError, GateClass, GateSpec, HeldNote, OctaveOverflowPolicy,
    OctaveSpan, audit_overlap_pairs, build_base_cycle, compute_gate_ticks_for_ratio,
    emit_arp_sequence, normalize_held_notes, summarize_direction_cycle_lengths,
};

fn make_triad() -> Result<Vec<HeldNote>, ArpError> {
    Ok(vec![
        HeldNote::new(64, 96, 1)?,
        HeldNote::new(60, 108, 2)?,
        HeldNote::new(67, 84, 3)?,
    ])
}

fn default_config(direction: ArpDirection) -> Result<ArpConfig, ArpError> {
    Ok(ArpConfig {
        direction,
        octave_span: OctaveSpan::new(1, false, OctaveOverflowPolicy::Error)?,
        gate: GateSpec::new(8_000, 1, 0)?,
        step_duration_ticks: 240,
        repeats_per_note: 1,
        random_seed: 42,
        avoid_immediate_repeat_in_random: true,
        deduplicate_pitches: true,
    })
}

fn collect_pitches(events: &[super::ArpStepEvent]) -> Vec<u8> {
    events.iter().map(|ev| ev.note_pitch).collect()
}

#[test]
fn up_and_down_modes_match_expected_order() -> Result<(), ArpError> {
    let triad = make_triad()?;
    let (up_events, _) = emit_arp_sequence(&triad, &default_config(ArpDirection::Up)?, 6)?;
    assert_eq!(collect_pitches(&up_events), vec![60, 64, 67, 60, 64, 67]);

    let (down_events, _) = emit_arp_sequence(&triad, &default_config(ArpDirection::Down)?, 6)?;
    assert_eq!(collect_pitches(&down_events), vec![67, 64, 60, 67, 64, 60]);
    Ok(())
}

#[test]
fn bounce_modes_inclusive_and_exclusive_endpoints() -> Result<(), ArpError> {
    let triad = make_triad()?;
    let (up_down_excl, _) =
        emit_arp_sequence(&triad, &default_config(ArpDirection::UpDownExclusive)?, 8)?;
    assert_eq!(
        collect_pitches(&up_down_excl),
        vec![60, 64, 67, 64, 60, 64, 67, 64]
    );

    let (up_down_incl, _) =
        emit_arp_sequence(&triad, &default_config(ArpDirection::UpDownInclusive)?, 6)?;
    assert_eq!(collect_pitches(&up_down_incl), vec![60, 64, 67, 67, 64, 60]);

    let (down_up_excl, _) =
        emit_arp_sequence(&triad, &default_config(ArpDirection::DownUpExclusive)?, 4)?;
    assert_eq!(collect_pitches(&down_up_excl), vec![67, 64, 60, 64]);

    let (down_up_incl, _) =
        emit_arp_sequence(&triad, &default_config(ArpDirection::DownUpInclusive)?, 6)?;
    assert_eq!(collect_pitches(&down_up_incl), vec![67, 64, 60, 60, 64, 67]);
    Ok(())
}

#[test]
fn played_order_preserves_press_sequence() -> Result<(), ArpError> {
    let triad = make_triad()?;
    let (events, _) = emit_arp_sequence(&triad, &default_config(ArpDirection::PlayedOrder)?, 6)?;
    assert_eq!(collect_pitches(&events), vec![64, 60, 67, 64, 60, 67]);
    assert!(ArpDirection::PlayedOrder.preserves_input_order());
    Ok(())
}

#[test]
fn converge_and_diverge_modes_cover_all_notes() -> Result<(), ArpError> {
    let chord = vec![
        HeldNote::new(60, 90, 1)?,
        HeldNote::new(64, 90, 2)?,
        HeldNote::new(67, 90, 3)?,
        HeldNote::new(71, 90, 4)?,
    ];
    let (conv, _) = emit_arp_sequence(&chord, &default_config(ArpDirection::Converge)?, 4)?;
    assert_eq!(collect_pitches(&conv), vec![60, 71, 64, 67]);

    let (div, _) = emit_arp_sequence(&chord, &default_config(ArpDirection::Diverge)?, 4)?;
    assert_eq!(collect_pitches(&div), vec![67, 64, 71, 60]);
    Ok(())
}

#[test]
fn random_mode_is_deterministic_and_avoids_immediate_repeat() -> Result<(), ArpError> {
    let triad = make_triad()?;
    let cfg = default_config(ArpDirection::Random)?;
    let (first, _) = emit_arp_sequence(&triad, &cfg, 16)?;
    let (second, _) = emit_arp_sequence(&triad, &cfg, 16)?;
    assert_eq!(first, second);

    for pair in first.windows(2) {
        assert_ne!(pair[0].note_pitch, pair[1].note_pitch);
    }

    let mut bad_cfg = cfg;
    bad_cfg.random_seed = 0;
    assert_eq!(
        emit_arp_sequence(&triad, &bad_cfg, 4),
        Err(ArpError::ZeroRandomSeed)
    );
    Ok(())
}

#[test]
fn multi_octave_span_layered_and_alternating() -> Result<(), ArpError> {
    let notes = vec![HeldNote::new(60, 100, 1)?, HeldNote::new(64, 100, 2)?];
    let layered = OctaveSpan::new(2, false, OctaveOverflowPolicy::Error)?;
    let (cycle_layered, skipped) =
        build_base_cycle(&notes, ArpDirection::PlayedOrder, layered, true)?;
    assert_eq!(skipped, 0);
    let layered_pitches: Vec<u8> = cycle_layered.iter().map(|e| e.pitch).collect();
    assert_eq!(layered_pitches, vec![60, 64, 72, 76]);

    let alternating = OctaveSpan::new(2, true, OctaveOverflowPolicy::Error)?;
    let (cycle_alt, _) = build_base_cycle(&notes, ArpDirection::PlayedOrder, alternating, true)?;
    let alt_pitches: Vec<u8> = cycle_alt.iter().map(|e| e.pitch).collect();
    assert_eq!(alt_pitches, vec![60, 72, 64, 76]);
    Ok(())
}

#[test]
fn octave_overflow_policies_behave_as_specified() -> Result<(), ArpError> {
    let high_note = vec![HeldNote::new(120, 100, 1)?];
    let err_span = OctaveSpan::new(2, false, OctaveOverflowPolicy::Error)?;
    assert_eq!(
        build_base_cycle(&high_note, ArpDirection::Up, err_span, true),
        Err(ArpError::PitchOverflowAfterOctave {
            base_pitch: 120,
            octave_offset: 1,
        })
    );

    let clamp_span = OctaveSpan::new(2, false, OctaveOverflowPolicy::Clamp)?;
    let (clamped, _) = build_base_cycle(&high_note, ArpDirection::Up, clamp_span, true)?;
    assert_eq!(clamped[0].pitch, 120);
    assert_eq!(clamped[1].pitch, 127);

    let fold_span = OctaveSpan::new(2, false, OctaveOverflowPolicy::FoldDown)?;
    let (folded, _) = build_base_cycle(&high_note, ArpDirection::Up, fold_span, true)?;
    assert_eq!(folded[0].pitch, 120);
    assert_eq!(folded[1].pitch, 120);

    let skip_span = OctaveSpan::new(2, false, OctaveOverflowPolicy::Skip)?;
    let (kept, skipped) = build_base_cycle(&high_note, ArpDirection::Up, skip_span, true)?;
    assert_eq!(kept.len(), 1);
    assert_eq!(skipped, 1);
    Ok(())
}

#[test]
fn gate_ratio_classification_retrigger_and_overlap_audit() -> Result<(), ArpError> {
    assert_eq!(GateSpec::new(2_500, 1, 0)?.classify(), GateClass::Staccato);
    assert_eq!(GateSpec::new(7_500, 1, 0)?.classify(), GateClass::Standard);
    assert_eq!(GateSpec::new(10_000, 1, 0)?.classify(), GateClass::Legato);
    assert_eq!(GateSpec::new(15_000, 1, 0)?.classify(), GateClass::Overlap);

    assert_eq!(compute_gate_ticks_for_ratio(480, 5_000)?, 240);
    let trimmed = GateSpec::new(10_000, 1, 30)?.compute_gate_ticks(240)?;
    assert_eq!(trimmed, 210);

    let triad = make_triad()?;
    let mut overlap_cfg = default_config(ArpDirection::Up)?;
    overlap_cfg.gate = GateSpec::new(15_000, 1, 0)?;
    let (events, summary) = emit_arp_sequence(&triad, &overlap_cfg, 4)?;
    let overlaps = audit_overlap_pairs(&events);
    assert_eq!(overlaps, vec![(0, 1), (1, 2), (2, 3)]);
    assert_eq!(summary.total_gate_ticks, 4 * 360);
    Ok(())
}

#[test]
fn validation_errors_use_chinese_messages_and_deduplicate_notes() -> Result<(), ArpError> {
    let dup = vec![
        HeldNote::new(60, 80, 1)?,
        HeldNote::new(60, 110, 2)?,
        HeldNote::new(64, 95, 3)?,
    ];
    let normalized = normalize_held_notes(&dup, true)?;
    assert_eq!(normalized.len(), 2);
    assert_eq!(normalized[0].velocity, 110);

    let empty_err = format!("{}", ArpError::EmptyHeldNotes);
    assert!(empty_err.contains("保持音符"));

    assert_eq!(
        OctaveSpan::new(0, false, OctaveOverflowPolicy::Error),
        Err(ArpError::InvalidOctaveSpan { octaves: 0 })
    );
    assert_eq!(
        GateSpec::new(50, 1, 0),
        Err(ArpError::InvalidGateRatio { ratio_bps: 50 })
    );
    assert_eq!(
        HeldNote::new(128, 100, 1),
        Err(ArpError::InvalidNotePitch { pitch: 128 })
    );
    assert_eq!(
        HeldNote::new(60, 0, 1),
        Err(ArpError::InvalidVelocity { velocity: 0 })
    );
    Ok(())
}

#[test]
fn repeats_per_note_and_direction_summary_work() -> Result<(), ArpError> {
    let triad = make_triad()?;
    let mut cfg = default_config(ArpDirection::Up)?;
    cfg.repeats_per_note = 2;
    let (events, summary) = emit_arp_sequence(&triad, &cfg, 6)?;
    assert_eq!(collect_pitches(&events), vec![60, 60, 64, 64, 67, 67]);
    assert_eq!(summary.min_pitch, 60);
    assert_eq!(summary.max_pitch, 67);
    assert_eq!(summary.total_duration_ticks, 1440);

    let span = OctaveSpan::new(1, false, OctaveOverflowPolicy::Error)?;
    let map = summarize_direction_cycle_lengths(&triad, span)?;
    assert_eq!(map.get(&ArpDirection::Up), Some(&3));
    assert_eq!(map.get(&ArpDirection::UpDownExclusive), Some(&4));
    assert_eq!(map.get(&ArpDirection::UpDownInclusive), Some(&6));
    Ok(())
}
