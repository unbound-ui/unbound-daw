use super::*;

fn default_config() -> GrooveConfig {
    GrooveConfig {
        ppq: 960,
        grid_ticks: 240,
        cycle_ticks: 960,
        capture_window_ticks: 120,
        timing_strength_pct: 100,
        velocity_strength_pct: 100,
        velocity_floor: 1,
        velocity_ceil: 127,
    }
}

#[test]
fn test_config_validation_rejects_bad_parameters() {
    let mut cfg = default_config();
    cfg.ppq = 0;
    assert!(matches!(
        cfg.validate(),
        Err(GrooveSpecError::InvalidPpq { .. })
    ));

    let mut cfg = default_config();
    cfg.grid_ticks = 0;
    assert!(matches!(
        cfg.validate(),
        Err(GrooveSpecError::InvalidGridTicks { .. })
    ));

    let mut cfg = default_config();
    cfg.cycle_ticks = 1000;
    assert!(matches!(
        cfg.validate(),
        Err(GrooveSpecError::InvalidCycleTicks { .. })
    ));

    let mut cfg = default_config();
    cfg.capture_window_ticks = 121;
    assert!(matches!(
        cfg.validate(),
        Err(GrooveSpecError::InvalidCaptureWindow { .. })
    ));

    let mut cfg = default_config();
    cfg.timing_strength_pct = 101;
    assert!(matches!(
        cfg.validate(),
        Err(GrooveSpecError::InvalidTimingStrength { .. })
    ));

    let mut cfg = default_config();
    cfg.velocity_strength_pct = 101;
    assert!(matches!(
        cfg.validate(),
        Err(GrooveSpecError::InvalidVelocityStrength { .. })
    ));

    let mut cfg = default_config();
    cfg.velocity_floor = 0;
    assert!(matches!(
        cfg.validate(),
        Err(GrooveSpecError::InvalidVelocityBounds { .. })
    ));

    let mut cfg = default_config();
    cfg.velocity_floor = 80;
    cfg.velocity_ceil = 40;
    assert!(matches!(
        cfg.validate(),
        Err(GrooveSpecError::InvalidVelocityBounds { .. })
    ));
}

#[test]
fn test_nearest_grid_slot_periodic_wrap() -> Result<(), GrooveSpecError> {
    let (cycle, slot, offset) = nearest_grid_slot(950, 240, 960)?;
    assert_eq!(cycle, 1);
    assert_eq!(slot, 0);
    assert_eq!(offset, -10);

    let (cycle_exact, slot_exact, offset_exact) = nearest_grid_slot(1215, 240, 960)?;
    assert_eq!(cycle_exact, 1);
    assert_eq!(slot_exact, 1);
    assert_eq!(offset_exact, 15);
    Ok(())
}

#[test]
fn test_extract_groove_averages_and_respects_window() -> Result<(), GrooveSpecError> {
    let mut cfg = default_config();
    cfg.capture_window_ticks = 60;
    let reference = vec![
        MidiNoteEvent {
            id: 1,
            tick: 260,
            velocity: 90,
        },
        MidiNoteEvent {
            id: 2,
            tick: 1240,
            velocity: 110,
        },
        MidiNoteEvent {
            id: 3,
            tick: 560,
            velocity: 120,
        },
    ];
    let tpl = extract_groove_template(&reference, &cfg, 100)?;
    assert_eq!(tpl.slot_count, 4);
    assert_eq!(tpl.slots.len(), 1);
    let slot1 = tpl.slots.get(&1);
    assert!(slot1.is_some());
    if let Some(s) = slot1 {
        assert_eq!(s.timing_offset_ticks, 30);
        assert_eq!(s.target_velocity, 100);
        assert_eq!(s.velocity_delta, 0);
        assert_eq!(s.sample_count, 2);
    }
    Ok(())
}

#[test]
fn test_apply_groove_strength_blending_and_multi_cycle() -> Result<(), GrooveSpecError> {
    let cfg_extract = default_config();
    let reference = vec![
        MidiNoteEvent {
            id: 1,
            tick: 0,
            velocity: 120,
        },
        MidiNoteEvent {
            id: 2,
            tick: 280,
            velocity: 60,
        },
    ];
    let tpl = extract_groove_template(&reference, &cfg_extract, 100)?;

    let mut cfg_apply = default_config();
    cfg_apply.timing_strength_pct = 50;
    cfg_apply.velocity_strength_pct = 50;

    let input = vec![
        MidiNoteEvent {
            id: 10,
            tick: 1200,
            velocity: 100,
        },
        MidiNoteEvent {
            id: 11,
            tick: 1440,
            velocity: 80,
        },
        MidiNoteEvent {
            id: 12,
            tick: 960,
            velocity: 80,
        },
    ];

    let report = apply_groove_template(&input, &tpl, &cfg_apply)?;
    assert_eq!(report.matched_count, 2);
    assert_eq!(report.unmatched_count, 1);
    assert_eq!(report.clamped_tick_zero_count, 0);
    assert_eq!(report.notes.len(), 3);

    assert_eq!(report.notes[0].id, 12);
    assert_eq!(report.notes[0].quantized_tick, 960);
    assert_eq!(report.notes[0].applied_velocity, 100);
    assert_eq!(report.notes[0].cycle_index, 1);
    assert_eq!(report.notes[0].slot_index, 0);
    assert!(report.notes[0].matched_slot);

    assert_eq!(report.notes[1].id, 10);
    assert_eq!(report.notes[1].quantized_tick, 1220);
    assert_eq!(report.notes[1].applied_velocity, 80);
    assert_eq!(report.notes[1].timing_delta_ticks, 20);
    assert_eq!(report.notes[1].velocity_delta, -20);
    assert!(report.notes[1].matched_slot);

    assert_eq!(report.notes[2].id, 11);
    assert_eq!(report.notes[2].quantized_tick, 1440);
    assert_eq!(report.notes[2].applied_velocity, 80);
    assert!(!report.notes[2].matched_slot);
    Ok(())
}

#[test]
fn test_apply_groove_unmatched_slot_and_clamping() -> Result<(), GrooveSpecError> {
    let mut tpl = GrooveTemplate::empty(960, 240, 960, 100)?;
    tpl.slots.insert(
        0,
        GrooveSlot {
            slot_index: 0,
            timing_offset_ticks: -50,
            velocity_delta: 20,
            target_velocity: 120,
            sample_count: 1,
        },
    );
    let mut cfg = default_config();
    cfg.velocity_floor = 40;
    cfg.velocity_ceil = 110;

    let notes = vec![
        MidiNoteEvent {
            id: 1,
            tick: 10,
            velocity: 90,
        },
        MidiNoteEvent {
            id: 2,
            tick: 480,
            velocity: 55,
        },
    ];
    let report = apply_groove_template(&notes, &tpl, &cfg)?;
    assert_eq!(report.matched_count, 1);
    assert_eq!(report.unmatched_count, 1);
    assert_eq!(report.clamped_tick_zero_count, 1);
    assert_eq!(report.clamped_velocity_count, 1);

    assert_eq!(report.notes[0].id, 1);
    assert_eq!(report.notes[0].quantized_tick, 0);
    assert_eq!(report.notes[0].timing_delta_ticks, -10);
    assert_eq!(report.notes[0].applied_velocity, 110);

    assert_eq!(report.notes[1].id, 2);
    assert_eq!(report.notes[1].quantized_tick, 480);
    assert_eq!(report.notes[1].applied_velocity, 55);
    assert!(!report.notes[1].matched_slot);
    Ok(())
}

#[test]
fn test_zero_strength_leaves_notes_unchanged() -> Result<(), GrooveSpecError> {
    let cfg_extract = default_config();
    let reference = vec![MidiNoteEvent {
        id: 1,
        tick: 275,
        velocity: 127,
    }];
    let tpl = extract_groove_template(&reference, &cfg_extract, 100)?;

    let mut cfg_zero = default_config();
    cfg_zero.timing_strength_pct = 0;
    cfg_zero.velocity_strength_pct = 0;

    let input = vec![MidiNoteEvent {
        id: 42,
        tick: 245,
        velocity: 50,
    }];
    let report = apply_groove_template(&input, &tpl, &cfg_zero)?;
    assert_eq!(report.notes[0].quantized_tick, 245);
    assert_eq!(report.notes[0].applied_velocity, 50);
    assert_eq!(report.max_abs_timing_shift_ticks, 0);
    Ok(())
}

#[test]
fn test_rebase_ppq_and_signature_determinism() -> Result<(), GrooveSpecError> {
    let cfg = default_config();
    let reference = vec![MidiNoteEvent {
        id: 1,
        tick: 260,
        velocity: 108,
    }];
    let tpl_960 = extract_groove_template(&reference, &cfg, 100)?;
    let tpl_480 = tpl_960.rebase_to_ppq(480)?;
    assert_eq!(tpl_480.ppq, 480);
    assert_eq!(tpl_480.grid_ticks, 120);
    assert_eq!(tpl_480.cycle_ticks, 480);
    let slot = tpl_480.slots.get(&1);
    assert!(slot.is_some());
    if let Some(s) = slot {
        assert_eq!(s.timing_offset_ticks, 10);
        assert_eq!(s.target_velocity, 108);
    }

    let tpl_same = tpl_960.rebase_to_ppq(960)?;
    assert_eq!(tpl_960.compute_signature(), tpl_same.compute_signature());
    assert_ne!(tpl_960.compute_signature(), tpl_480.compute_signature());
    Ok(())
}

#[test]
fn test_error_messages_are_chinese_and_duplicate_id_rejected() {
    let cfg = default_config();
    let dup_notes = vec![
        MidiNoteEvent {
            id: 7,
            tick: 0,
            velocity: 80,
        },
        MidiNoteEvent {
            id: 7,
            tick: 240,
            velocity: 90,
        },
    ];
    let err = extract_groove_template(&dup_notes, &cfg, 100);
    assert!(matches!(
        err,
        Err(GrooveSpecError::DuplicateNoteId { note_id: 7 })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("重复的音符标识"));
    }
}

#[test]
fn test_slot_for_tick_and_incompatible_config() -> Result<(), GrooveSpecError> {
    let cfg = default_config();
    let reference = vec![MidiNoteEvent {
        id: 1,
        tick: 495,
        velocity: 92,
    }];
    let tpl = extract_groove_template(&reference, &cfg, 100)?;
    let found = tpl.slot_for_tick(1440)?;
    assert!(found.is_some());
    if let Some((cycle, slot_index, slot)) = found {
        assert_eq!(cycle, 1);
        assert_eq!(slot_index, 2);
        assert_eq!(slot.timing_offset_ticks, 15);
    }
    assert!(tpl.slot_for_tick(240)?.is_none());

    let mut wrong_cfg = cfg;
    wrong_cfg.ppq = 480;
    let err = apply_groove_template(&reference, &tpl, &wrong_cfg);
    assert!(matches!(
        err,
        Err(GrooveSpecError::IncompatibleConfig { .. })
    ));
    Ok(())
}
