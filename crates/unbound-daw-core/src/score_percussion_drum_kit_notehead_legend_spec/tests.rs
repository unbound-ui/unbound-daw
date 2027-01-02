use super::*;

#[test]
fn standard_pas_drum_kit_is_valid_and_collision_free() {
    let spec = PercussionDrumKitLegendSpec::standard_pas_drum_kit();
    assert_eq!(spec.validate(), Ok(()));
    assert!(spec.audit_collisions().is_empty());
    assert!(spec.entries.len() >= 14);
    assert_eq!(spec.staff_line_count, 5);
}

#[test]
fn jazz_combo_compact_kit_is_valid() {
    let spec = PercussionDrumKitLegendSpec::jazz_combo_compact_kit();
    assert_eq!(spec.validate(), Ok(()));
    assert_eq!(spec.entries.len(), 5);
    assert_eq!(
        spec.layout.orientation,
        PercussionLegendOrientation::CompactHeaderStrip
    );
}

#[test]
fn midi_lookup_and_alternate_midi_mapping() {
    let spec = PercussionDrumKitLegendSpec::standard_pas_drum_kit();
    let kick_primary = spec.resolve_midi_to_notation(36);
    assert!(kick_primary.is_ok());
    if let Ok(mapping) = kick_primary {
        assert_eq!(mapping.code, "kick_acoustic");
        assert_eq!(mapping.staff_position_step, -3);
        assert!(!mapping.stem_up);
        assert_eq!(mapping.voice_lane, PercussionVoiceLane::FeetLower);
    }

    let kick_alt = spec.resolve_midi_to_notation(35);
    assert!(kick_alt.is_ok());
    if let Ok(mapping) = kick_alt {
        assert_eq!(mapping.code, "kick_acoustic");
        assert_eq!(mapping.midi_note, 35);
    }

    let missing = spec.resolve_midi_to_notation(127);
    assert!(matches!(
        missing,
        Err(PercussionLegendError::UnknownMidiNote { midi_note: 127 })
    ));
}

#[test]
fn staff_slot_reverse_lookup_distinguishes_notehead_shapes() {
    let spec = PercussionDrumKitLegendSpec::standard_pas_drum_kit();
    let snare_oval = spec.resolve_staff_slot_to_midis(1, PercussionNoteheadShape::NormalOval);
    assert_eq!(snare_oval, vec![38, 40]);

    let snare_cross = spec.resolve_staff_slot_to_midis(1, PercussionNoteheadShape::Cross);
    assert_eq!(snare_cross, vec![37]);

    let snare_ghost =
        spec.resolve_staff_slot_to_midis(1, PercussionNoteheadShape::GhostParenthesizedOval);
    assert_eq!(snare_ghost, vec![39]);

    let ride_bell = spec.resolve_staff_slot_to_midis(4, PercussionNoteheadShape::Diamond);
    assert_eq!(ride_bell, vec![53]);
}

#[test]
fn ledger_line_counts_and_stem_policy_behave_correctly() {
    let spec = PercussionDrumKitLegendSpec::standard_pas_drum_kit();
    let crash = spec.lookup_by_code("crash_cymbal_1");
    assert!(crash.is_some());
    if let Some(entry) = crash {
        assert_eq!(entry.ledger_line_count(), 1);
        assert!(entry.resolved_stem_up());
    }

    let hh_pedal = spec.lookup_by_code("hi_hat_pedal");
    assert!(hh_pedal.is_some());
    if let Some(entry) = hh_pedal {
        assert_eq!(entry.ledger_line_count(), 0);
        assert!(!entry.resolved_stem_up());
    }

    let ghost = spec.lookup_by_code("snare_ghost");
    assert!(ghost.is_some());
    if let Some(entry) = ghost {
        assert!(entry.parenthesized);
        assert_eq!(entry.articulation, PercussionArticulation::GhostNote);
    }
}

#[test]
fn duplicate_and_slot_conflict_validation_returns_chinese_errors() {
    let mut spec = PercussionDrumKitLegendSpec::standard_pas_drum_kit();
    let dup_code = make_entry(
        "kick_acoustic",
        "重复底鼓",
        "BD2",
        PercussionKitCategory::BassAndPedal,
        90,
        -6,
        PercussionNoteheadShape::NormalOval,
        PercussionArticulation::Normal,
        PercussionVoiceLane::FeetLower,
        PercussionStemPolicy::ByVoiceLane,
        false,
        &[],
    );
    let err = spec.register_entry(dup_code);
    assert!(matches!(
        err,
        Err(PercussionLegendError::DuplicateInstrumentCode { .. })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("重复的打击乐器编码"));
    }

    let dup_midi = make_entry(
        "extra_kick",
        "额外底鼓",
        "EB",
        PercussionKitCategory::BassAndPedal,
        36,
        -6,
        PercussionNoteheadShape::Square,
        PercussionArticulation::Normal,
        PercussionVoiceLane::FeetLower,
        PercussionStemPolicy::ByVoiceLane,
        false,
        &[],
    );
    let err_midi = spec.register_entry(dup_midi);
    assert!(matches!(
        err_midi,
        Err(PercussionLegendError::DuplicateMidiNote { midi_note: 36 })
    ));

    let slot_conflict = make_entry(
        "snare_duplicate_slot",
        "冲突军鼓",
        "SDC",
        PercussionKitCategory::SnareAndRim,
        88,
        1,
        PercussionNoteheadShape::NormalOval,
        PercussionArticulation::Rimshot,
        PercussionVoiceLane::HandsUpper,
        PercussionStemPolicy::ByVoiceLane,
        false,
        &[],
    );
    let err_slot = spec.register_entry(slot_conflict);
    assert!(matches!(
        err_slot,
        Err(PercussionLegendError::ConflictingSlotMapping { .. })
    ));
    if let Err(e) = err_slot {
        assert!(e.to_string().contains("发生映射冲突"));
    }
}

#[test]
fn legend_layout_plans_are_non_overlapping_and_deterministic() {
    let spec = PercussionDrumKitLegendSpec::standard_pas_drum_kit();
    let plan1 = spec.compute_legend_layout();
    let plan2 = spec.compute_legend_layout();
    assert_eq!(plan1, plan2);
    assert!(plan1.is_ok());

    if let Ok(plan) = plan1 {
        assert_eq!(plan.cells.len(), spec.entries.len());
        assert_eq!(plan.column_count, 4);
        assert_eq!(plan.row_count, 4);
        assert!(plan.total_width_sp > 30.0);
        assert!(plan.total_height_sp > 25.0);

        for i in 0..plan.cells.len() {
            for j in (i + 1)..plan.cells.len() {
                let a = &plan.cells[i];
                let b = &plan.cells[j];
                let overlap_x = a.origin_x_sp < b.origin_x_sp + b.width_sp
                    && a.origin_x_sp + a.width_sp > b.origin_x_sp;
                let overlap_y = a.origin_y_sp < b.origin_y_sp + b.height_sp
                    && a.origin_y_sp + a.height_sp > b.origin_y_sp;
                assert!(!(overlap_x && overlap_y));
            }
        }
    }
}

#[test]
fn vertical_and_compact_orientations_compute_expected_dimensions() {
    let mut vertical = PercussionDrumKitLegendSpec::jazz_combo_compact_kit();
    vertical.layout.orientation = PercussionLegendOrientation::VerticalList;
    let plan_v = vertical.compute_legend_layout();
    assert!(plan_v.is_ok());
    if let Ok(plan) = plan_v {
        assert_eq!(plan.column_count, 1);
        assert_eq!(plan.row_count, 5);
    }

    let compact = PercussionDrumKitLegendSpec::jazz_combo_compact_kit();
    let plan_c = compact.compute_legend_layout();
    assert!(plan_c.is_ok());
    if let Ok(plan) = plan_c {
        assert_eq!(plan.column_count, 5);
        assert_eq!(plan.row_count, 1);
    }
}

#[test]
fn category_queries_and_summary_output() {
    let spec = PercussionDrumKitLegendSpec::standard_pas_drum_kit();
    let counts = spec.category_counts();
    assert_eq!(counts.get(&PercussionKitCategory::BassAndPedal), Some(&2));
    assert_eq!(counts.get(&PercussionKitCategory::SnareAndRim), Some(&3));
    assert_eq!(counts.get(&PercussionKitCategory::TomTom), Some(&3));
    assert_eq!(counts.get(&PercussionKitCategory::HiHat), Some(&2));
    assert_eq!(counts.get(&PercussionKitCategory::Cymbal), Some(&3));
    assert_eq!(counts.get(&PercussionKitCategory::CowbellAndWood), Some(&1));

    let cymbals = spec.entries_in_category(PercussionKitCategory::Cymbal);
    assert_eq!(cymbals.len(), 3);

    let step_four = spec.entries_at_staff_position(4);
    assert_eq!(step_four.len(), 3);

    let summary = spec.export_legend_summary();
    assert!(summary.contains("标准爵士鼓与打击乐图例"));
    assert!(summary.contains("14件乐器"));
}

#[test]
fn validation_rejects_invalid_config_and_staff_lines() {
    let mut bad_lines = PercussionDrumKitLegendSpec::jazz_combo_compact_kit();
    bad_lines.staff_line_count = 4;
    assert!(matches!(
        bad_lines.validate(),
        Err(PercussionLegendError::InvalidStaffLineCount { count: 4 })
    ));

    let mut bad_cols = PercussionDrumKitLegendSpec::jazz_combo_compact_kit();
    bad_cols.layout.columns = 0;
    assert!(matches!(
        bad_cols.validate(),
        Err(PercussionLegendError::InvalidLegendColumns { columns: 0 })
    ));

    let mut bad_spacing = PercussionDrumKitLegendSpec::jazz_combo_compact_kit();
    bad_spacing.layout.entry_horizontal_spacing_sp = -1.0;
    assert!(matches!(
        bad_spacing.validate(),
        Err(PercussionLegendError::InvalidLegendSpacing { .. })
    ));
}
