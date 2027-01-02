use super::*;

fn sample_section(id: u64, name: &str, start: u64, end: u64, locked: bool) -> ArrangerSection {
    ArrangerSection {
        id,
        name: String::from(name),
        start_tick: start,
        end_tick: end,
        color_slot: 1,
        locked,
        repeat_count: 1,
        key_root: 0,
    }
}

fn sample_chord(id: u64, start: u64, end: u64, root: u8, quality: ChordQuality) -> ChordEvent {
    ChordEvent {
        id,
        start_tick: start,
        end_tick: end,
        symbol: ChordSymbol {
            root,
            quality,
            bass: None,
            degree: None,
        },
        pinned: false,
    }
}

#[test]
fn reorder_sections_moves_and_transposes_chords() {
    let sections = vec![
        sample_section(1, "主歌", 0, 1920, false),
        sample_section(2, "副歌", 1920, 3840, false),
    ];
    let chords = vec![
        sample_chord(10, 0, 960, 0, ChordQuality::Major),
        sample_chord(11, 960, 1920, 5, ChordQuality::Major),
        sample_chord(12, 1920, 3840, 7, ChordQuality::Dominant7),
    ];
    let plan = vec![
        RearrangeStep {
            section_id: 2,
            repeat_index: 0,
            transpose_semitones: 2,
            mute_chords: false,
        },
        RearrangeStep {
            section_id: 1,
            repeat_index: 0,
            transpose_semitones: -2,
            mute_chords: false,
        },
    ];
    let result = apply_linked_rearrangement(&sections, &chords, &plan, &LinkSpecConfig::default());
    assert!(result.is_ok());
    let Ok(out) = result else {
        return;
    };
    assert_eq!(out.total_duration_ticks, 3840);
    assert_eq!(out.sections.len(), 2);
    assert_eq!(out.chords.len(), 3);
    assert_eq!(out.chords[0].source_chord_id, 12);
    assert_eq!(out.chords[0].start_tick, 0);
    assert_eq!(out.chords[0].end_tick, 1920);
    assert_eq!(out.chords[0].symbol.root, 9);
    assert_eq!(out.chords[1].source_chord_id, 10);
    assert_eq!(out.chords[1].start_tick, 1920);
    assert_eq!(out.chords[1].symbol.root, 10);
    assert_eq!(out.chords[2].source_chord_id, 11);
    assert_eq!(out.chords[2].start_tick, 2880);
    assert_eq!(out.chords[2].symbol.root, 3);
}

#[test]
fn strict_split_slices_cross_boundary_chord() {
    let sections = vec![
        sample_section(1, "前奏", 0, 1000, false),
        sample_section(2, "主歌", 1000, 2000, false),
    ];
    let chords = vec![sample_chord(20, 600, 1400, 4, ChordQuality::Minor)];
    let plan = vec![
        RearrangeStep {
            section_id: 2,
            repeat_index: 0,
            transpose_semitones: 0,
            mute_chords: false,
        },
        RearrangeStep {
            section_id: 1,
            repeat_index: 0,
            transpose_semitones: 0,
            mute_chords: false,
        },
    ];
    let config = LinkSpecConfig {
        link_mode: ChordLinkMode::SliceAndFollow,
        boundary_rule: BoundaryRule::StrictSplit,
        ..LinkSpecConfig::default()
    };
    let Ok(out) = apply_linked_rearrangement(&sections, &chords, &plan, &config) else {
        assert!(false);
        return;
    };
    assert_eq!(out.chords.len(), 2);
    assert!(out.chords[0].was_sliced);
    assert_eq!(out.chords[0].start_tick, 0);
    assert_eq!(out.chords[0].end_tick, 400);
    assert!(out.chords[1].was_sliced);
    assert_eq!(out.chords[1].start_tick, 1600);
    assert_eq!(out.chords[1].end_tick, 2000);
    let stats = build_summary_stats(chords.len(), &out);
    assert_eq!(stats.sliced_chord_count, 2);
}

#[test]
fn assign_by_majority_overlap_chooses_larger_section() {
    let sections = vec![
        sample_section(1, "甲段", 0, 1000, false),
        sample_section(2, "乙段", 1000, 2000, false),
    ];
    let chords = vec![sample_chord(30, 800, 1700, 2, ChordQuality::Minor7)];
    let config = LinkSpecConfig {
        link_mode: ChordLinkMode::ClampToBoundary,
        boundary_rule: BoundaryRule::AssignByMajorityOverlap,
        ..LinkSpecConfig::default()
    };
    let Ok((bindings, _, _)) = bind_chords_to_sections(&sections, &chords, &config) else {
        assert!(false);
        return;
    };
    let sec1 = match bindings.get(&1) {
        Some(v) => v.len(),
        None => 99,
    };
    let sec2 = match bindings.get(&2) {
        Some(v) => v.len(),
        None => 99,
    };
    assert_eq!(sec1, 0);
    assert_eq!(sec2, 1);
    if let Some(list) = bindings.get(&2) {
        assert!(list[0].was_clamped);
        assert_eq!(list[0].offset_start, 0);
        assert_eq!(list[0].offset_end, 700);
    }
}

#[test]
fn keep_absolute_position_preserves_original_ticks() {
    let sections = vec![
        sample_section(1, "甲段", 0, 1000, false),
        sample_section(2, "乙段", 1000, 2000, false),
    ];
    let chords = vec![sample_chord(40, 200, 800, 9, ChordQuality::Major7)];
    let plan = vec![
        RearrangeStep {
            section_id: 2,
            repeat_index: 0,
            transpose_semitones: 5,
            mute_chords: false,
        },
        RearrangeStep {
            section_id: 1,
            repeat_index: 0,
            transpose_semitones: 5,
            mute_chords: false,
        },
    ];
    let config = LinkSpecConfig {
        link_mode: ChordLinkMode::KeepAbsolutePosition,
        ..LinkSpecConfig::default()
    };
    let Ok(out) = apply_linked_rearrangement(&sections, &chords, &plan, &config) else {
        assert!(false);
        return;
    };
    assert_eq!(out.chords.len(), 1);
    assert!(out.chords[0].kept_absolute);
    assert_eq!(out.chords[0].start_tick, 200);
    assert_eq!(out.chords[0].end_tick, 800);
    assert_eq!(out.chords[0].symbol.root, 9);
}

#[test]
fn pinned_chord_stays_put_unless_allowed() {
    let sections = vec![
        sample_section(1, "甲段", 0, 1000, false),
        sample_section(2, "乙段", 1000, 2000, false),
    ];
    let mut chord = sample_chord(50, 100, 500, 0, ChordQuality::Suspended4);
    chord.pinned = true;
    let plan = vec![
        RearrangeStep {
            section_id: 2,
            repeat_index: 0,
            transpose_semitones: 0,
            mute_chords: false,
        },
        RearrangeStep {
            section_id: 1,
            repeat_index: 0,
            transpose_semitones: 3,
            mute_chords: false,
        },
    ];
    let Ok(out) =
        apply_linked_rearrangement(&sections, &[chord], &plan, &LinkSpecConfig::default())
    else {
        assert!(false);
        return;
    };
    assert_eq!(out.chords.len(), 1);
    assert!(out.chords[0].kept_absolute);
    assert_eq!(out.chords[0].start_tick, 100);
    assert_eq!(out.chords[0].symbol.root, 0);
}

#[test]
fn merge_adjacent_identical_chords_combines_repeats() {
    let sections = vec![sample_section(1, "循环", 0, 960, false)];
    let chords = vec![sample_chord(60, 0, 960, 0, ChordQuality::Major)];
    let plan = vec![
        RearrangeStep {
            section_id: 1,
            repeat_index: 0,
            transpose_semitones: 0,
            mute_chords: false,
        },
        RearrangeStep {
            section_id: 1,
            repeat_index: 1,
            transpose_semitones: 0,
            mute_chords: false,
        },
    ];
    let config = LinkSpecConfig {
        merge_adjacent_identical_chords: true,
        ..LinkSpecConfig::default()
    };
    let Ok(out) = apply_linked_rearrangement(&sections, &chords, &plan, &config) else {
        assert!(false);
        return;
    };
    assert_eq!(out.chords.len(), 1);
    assert_eq!(out.chords[0].start_tick, 0);
    assert_eq!(out.chords[0].end_tick, 1920);
    assert_eq!(out.merged_chord_count, 1);
}

#[test]
fn orphan_chord_preservation_and_drop_rules() {
    let sections = vec![sample_section(1, "主歌", 1000, 2000, false)];
    let chords = vec![sample_chord(70, 0, 500, 7, ChordQuality::Major)];
    let plan = vec![RearrangeStep {
        section_id: 1,
        repeat_index: 0,
        transpose_semitones: 0,
        mute_chords: false,
    }];
    let Ok(kept) =
        apply_linked_rearrangement(&sections, &chords, &plan, &LinkSpecConfig::default())
    else {
        assert!(false);
        return;
    };
    assert_eq!(kept.orphan_chords.len(), 1);

    let drop_cfg = LinkSpecConfig {
        preserve_orphan_chords: false,
        boundary_rule: BoundaryRule::DropOrphanChords,
        ..LinkSpecConfig::default()
    };
    let Ok(dropped) = apply_linked_rearrangement(&sections, &chords, &plan, &drop_cfg) else {
        assert!(false);
        return;
    };
    assert_eq!(dropped.orphan_chords.len(), 0);
}

#[test]
fn forward_and_backward_tick_remapping_round_trips() {
    let sections = vec![
        sample_section(1, "甲段", 0, 1000, false),
        sample_section(2, "乙段", 1000, 2500, false),
    ];
    let plan = vec![
        RearrangeStep {
            section_id: 2,
            repeat_index: 0,
            transpose_semitones: 4,
            mute_chords: false,
        },
        RearrangeStep {
            section_id: 1,
            repeat_index: 0,
            transpose_semitones: 0,
            mute_chords: false,
        },
        RearrangeStep {
            section_id: 1,
            repeat_index: 1,
            transpose_semitones: 2,
            mute_chords: false,
        },
    ];
    let Ok(out) = apply_linked_rearrangement(&sections, &[], &plan, &LinkSpecConfig::default())
    else {
        assert!(false);
        return;
    };
    let fwd = remap_tick_forward(&out.remap_segments, 250);
    assert_eq!(fwd, vec![(1750, 1, 0), (2750, 1, 2)]);
    assert_eq!(
        remap_tick_backward(&out.remap_segments, 1750),
        Some((250, 1, 0))
    );
    assert_eq!(
        remap_tick_backward(&out.remap_segments, 2750),
        Some((250, 1, 2))
    );
}

#[test]
fn validation_errors_are_simplified_chinese() {
    let empty_err = apply_linked_rearrangement(&[], &[], &[], &LinkSpecConfig::default());
    assert!(empty_err.is_err());
    if let Err(err) = empty_err {
        assert!(err.to_string().contains("不能为空"));
    }

    let locked_sections = vec![sample_section(1, "锁定段", 0, 1000, true)];
    let locked_plan = vec![RearrangeStep {
        section_id: 1,
        repeat_index: 0,
        transpose_semitones: 0,
        mute_chords: false,
    }];
    let lock_err = apply_linked_rearrangement(
        &locked_sections,
        &[],
        &locked_plan,
        &LinkSpecConfig::default(),
    );
    assert!(lock_err.is_err());
    if let Err(err) = lock_err {
        assert!(err.to_string().contains("已锁定"));
    }

    let bad_symbol = ChordSymbol::new(12, ChordQuality::Major, None, None);
    assert!(bad_symbol.is_err());
    if let Err(err) = bad_symbol {
        assert!(err.to_string().contains("超出有效范围"));
    }

    let overlap = vec![
        sample_section(1, "一", 0, 1200, false),
        sample_section(2, "二", 1000, 2000, false),
    ];
    let overlap_err = validate_sections(&overlap);
    assert!(overlap_err.is_err());
    if let Err(err) = overlap_err {
        assert!(err.to_string().contains("重叠"));
    }
}

#[test]
fn mute_chords_and_insert_gap_ticks() {
    let sections = vec![
        sample_section(1, "甲段", 0, 1000, false),
        sample_section(2, "乙段", 1000, 2000, false),
    ];
    let chords = vec![
        sample_chord(80, 0, 1000, 0, ChordQuality::Major),
        sample_chord(81, 1000, 2000, 5, ChordQuality::Major),
    ];
    let plan = vec![
        RearrangeStep {
            section_id: 1,
            repeat_index: 0,
            transpose_semitones: 0,
            mute_chords: true,
        },
        RearrangeStep {
            section_id: 2,
            repeat_index: 0,
            transpose_semitones: 0,
            mute_chords: false,
        },
    ];
    let config = LinkSpecConfig {
        insert_gap_ticks: 240,
        ..LinkSpecConfig::default()
    };
    let Ok(out) = apply_linked_rearrangement(&sections, &chords, &plan, &config) else {
        assert!(false);
        return;
    };
    assert_eq!(out.chords.len(), 1);
    assert_eq!(out.chords[0].source_chord_id, 81);
    assert_eq!(out.chords[0].start_tick, 1240);
    assert_eq!(out.chords[0].end_tick, 2240);
    assert_eq!(out.total_duration_ticks, 2240);
}
