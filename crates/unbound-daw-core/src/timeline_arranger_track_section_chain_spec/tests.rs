use super::{
    ArrangerError, ArrangerSection, ArrangerTrackSpec, ChainEntryId, FlattenLimits, SectionId,
    SectionTransitionMode, build_chain_signature, map_linear_to_source, map_source_to_linear_all,
    section_occurrence_counts, slice_plan_by_linear_range, total_ticks_by_section,
};

fn make_song() -> (ArrangerTrackSpec, SectionId, SectionId, SectionId) {
    let mut spec = ArrangerTrackSpec::new();
    let intro = spec
        .register_section("Intro".to_string(), 0, 960, 0, false)
        .ok()
        .unwrap_or(SectionId(0));
    let verse = spec
        .register_section("Verse".to_string(), 960, 1920, 1, false)
        .ok()
        .unwrap_or(SectionId(0));
    let chorus = spec
        .register_section("Chorus".to_string(), 2880, 1920, 2, false)
        .ok()
        .unwrap_or(SectionId(0));
    (spec, intro, verse, chorus)
}

#[test]
fn register_and_reject_invalid_or_overlapping_sections() {
    let (mut spec, intro, _verse, _chorus) = make_song();
    assert_eq!(intro, SectionId(1));

    assert_eq!(
        spec.register_section("   ".to_string(), 5000, 960, 0, false),
        Err(ArrangerError::EmptySectionName)
    );
    assert_eq!(
        spec.register_section("Zero".to_string(), 5000, 0, 0, false),
        Err(ArrangerError::InvalidSectionLength {
            section_id: SectionId(4),
            length_ticks: 0,
        })
    );
    assert_eq!(
        spec.register_section("Overlap".to_string(), 480, 960, 0, false),
        Err(ArrangerError::SectionOverlap {
            existing_id: SectionId(1),
            start_tick: 480,
            end_tick: 1440,
        })
    );
    assert_eq!(
        spec.insert_section(ArrangerSection {
            id: SectionId(1),
            name: "Dup".to_string(),
            start_tick: 8000,
            length_ticks: 480,
            color_index: 3,
            locked: false,
        }),
        Err(ArrangerError::DuplicateSectionId {
            section_id: SectionId(1),
        })
    );
}

#[test]
fn chain_reorder_swap_duplicate_and_remove() {
    let (mut spec, intro, verse, chorus) = make_song();
    let e1 = spec.append_entry(intro, 1).ok().unwrap_or(ChainEntryId(0));
    let e2 = spec.append_entry(verse, 2).ok().unwrap_or(ChainEntryId(0));
    let e3 = spec.append_entry(chorus, 1).ok().unwrap_or(ChainEntryId(0));

    let moved = spec.move_entry(e3, 0);
    assert!(moved.is_ok());
    assert_eq!(
        spec.chain().iter().map(|e| e.entry_id).collect::<Vec<_>>(),
        vec![e3, e1, e2]
    );

    assert!(spec.swap_entries(e1, e2).is_ok());
    assert_eq!(
        spec.chain().iter().map(|e| e.entry_id).collect::<Vec<_>>(),
        vec![e3, e2, e1]
    );

    assert_eq!(
        spec.reorder_by_ids(&[e1, e1, e2]),
        Err(ArrangerError::DuplicateReorderId { entry_id: e1 })
    );
    assert_eq!(spec.chain().len(), 3);

    assert!(spec.reorder_by_ids(&[e1, e2, e3]).is_ok());
    assert_eq!(
        spec.chain().iter().map(|e| e.entry_id).collect::<Vec<_>>(),
        vec![e1, e2, e3]
    );

    let e2_dup = spec.duplicate_entry(e2).ok().unwrap_or(ChainEntryId(0));
    assert_eq!(spec.chain().len(), 4);
    assert_eq!(spec.chain()[2].entry_id, e2_dup);
    assert_eq!(spec.chain()[2].repeat_count, 2);

    assert!(
        spec.set_transition(e3, SectionTransitionMode::JumpTo(e2_dup))
            .is_ok()
    );
    assert!(spec.remove_entry(e2_dup).is_ok());
    assert_eq!(
        spec.chain()[2].transition,
        SectionTransitionMode::ContinueNext
    );
}

#[test]
fn repeat_count_and_flatten_with_muted_entries() {
    let (mut spec, intro, verse, chorus) = make_song();
    let e1 = spec.append_entry(intro, 1).ok().unwrap_or(ChainEntryId(0));
    let e2 = spec.append_entry(verse, 2).ok().unwrap_or(ChainEntryId(0));
    let e3 = spec.append_entry(chorus, 3).ok().unwrap_or(ChainEntryId(0));

    assert_eq!(
        spec.set_repeat_count(e2, 0),
        Err(ArrangerError::InvalidRepeatCount {
            entry_id: e2,
            repeat_count: 0
        })
    );
    assert_eq!(spec.increment_repeat(e1, 1), Ok(2));
    assert_eq!(spec.set_entry_muted(e2, true), Ok(false));

    let plan = spec.flatten(&FlattenLimits::default());
    assert!(plan.is_ok());
    let plan = match plan {
        Ok(value) => value,
        Err(_) => return,
    };
    assert_eq!(plan.skipped_muted_entries, 1);
    assert_eq!(plan.spans.len(), 5);
    assert_eq!(plan.total_linear_ticks, 2 * 960 + 3 * 1920);
    assert_eq!(spec.unreferenced_section_ids().len(), 0);

    let sig = build_chain_signature(&plan);
    assert!(sig.contains("S1:1of2:0..960"));
    assert!(sig.contains("S3:3of3:5760..7680"));

    let mut include_muted_limits = FlattenLimits::default();
    include_muted_limits.include_muted = true;
    let full_plan = spec.flatten(&include_muted_limits);
    assert!(full_plan.is_ok());
    if let Ok(full) = full_plan {
        assert_eq!(full.skipped_muted_entries, 0);
        assert_eq!(full.spans.len(), 7);
        assert_eq!(full.total_linear_ticks, 2 * 960 + 2 * 1920 + 3 * 1920);
    }

    assert_eq!(spec.set_entry_muted(e3, false), Ok(false));
}

#[test]
fn transition_stop_jump_and_cycle_guard() {
    let (mut spec, intro, verse, chorus) = make_song();
    let e1 = spec.append_entry(intro, 1).ok().unwrap_or(ChainEntryId(0));
    let e2 = spec.append_entry(verse, 1).ok().unwrap_or(ChainEntryId(0));
    let e3 = spec.append_entry(chorus, 1).ok().unwrap_or(ChainEntryId(0));

    assert!(
        spec.set_transition(e2, SectionTransitionMode::StopAtEnd)
            .is_ok()
    );
    let stopped = spec.flatten(&FlattenLimits::default());
    assert!(stopped.is_ok());
    if let Ok(plan) = stopped {
        assert!(plan.terminated_early);
        assert_eq!(plan.spans.len(), 2);
        assert_eq!(plan.total_linear_ticks, 960 + 1920);
    }

    assert!(
        spec.set_transition(e2, SectionTransitionMode::ContinueNext)
            .is_ok()
    );
    assert!(
        spec.set_transition(e3, SectionTransitionMode::JumpTo(e1))
            .is_ok()
    );
    let mut limits = FlattenLimits::default();
    limits.max_transition_jumps = 2;
    assert_eq!(
        spec.flatten(&limits),
        Err(ArrangerError::TransitionJumpLimitExceeded { limit: 2 })
    );
}

#[test]
fn linear_mapping_slicing_and_stats() {
    let (mut spec, intro, verse, chorus) = make_song();
    let _ = spec.append_entry(intro, 1);
    let _ = spec.append_entry(verse, 2);
    let _ = spec.append_entry(chorus, 1);

    let plan = match spec.flatten(&FlattenLimits::default()) {
        Ok(value) => value,
        Err(_) => return,
    };

    let mapped = map_linear_to_source(&plan, 960 + 1920 + 500);
    assert!(mapped.is_some());
    if let Some(item) = mapped {
        assert_eq!(item.section_id, verse);
        assert_eq!(item.repeat_iteration, 2);
        assert_eq!(item.source_tick, 960 + 500);
    }

    let reverse = map_source_to_linear_all(&plan, 960 + 500);
    assert_eq!(reverse.len(), 2);
    assert_eq!(reverse[0].linear_tick, 960 + 500);
    assert_eq!(reverse[1].linear_tick, 960 + 1920 + 500);

    let sliced = slice_plan_by_linear_range(&plan, 500, 3000);
    assert!(sliced.is_ok());
    if let Ok(items) = sliced {
        assert_eq!(items.len(), 3);
        assert_eq!(items[0].source_start_tick, 500);
        assert_eq!(items[0].length_ticks, 460);
        assert_eq!(items[2].linear_end_tick, 3000);
        assert_eq!(items[2].length_ticks, 120);
    }

    assert_eq!(
        slice_plan_by_linear_range(&plan, 2000, 2000),
        Err(ArrangerError::FlattenRegionOutOfBounds {
            start_tick: 2000,
            end_tick: 2000,
            total_ticks: plan.total_linear_ticks,
        })
    );

    let counts = section_occurrence_counts(&plan);
    assert_eq!(counts.get(&intro), Some(&1));
    assert_eq!(counts.get(&verse), Some(&2));
    assert_eq!(counts.get(&chorus), Some(&1));

    let totals = total_ticks_by_section(&plan);
    assert_eq!(totals.get(&verse), Some(&3840));
}

#[test]
fn flatten_limits_and_chinese_error_messages() {
    let mut empty_spec = ArrangerTrackSpec::new();
    assert_eq!(
        empty_spec.flatten(&FlattenLimits::default()),
        Err(ArrangerError::EmptyChain)
    );
    let msg = ArrangerError::EmptyChain.to_string();
    assert!(msg.contains("编曲链"));

    let section_id = empty_spec
        .register_section("Loop".to_string(), 0, 1000, 0, true)
        .ok()
        .unwrap_or(SectionId(0));
    let _ = empty_spec.append_entry(section_id, 5);

    let mut span_limit = FlattenLimits::default();
    span_limit.max_expanded_spans = 3;
    assert_eq!(
        empty_spec.flatten(&span_limit),
        Err(ArrangerError::MaxExpandedSpansExceeded {
            span_count: 4,
            limit_spans: 3,
        })
    );

    let mut tick_limit = FlattenLimits::default();
    tick_limit.max_expanded_ticks = 4500;
    assert_eq!(
        empty_spec.flatten(&tick_limit),
        Err(ArrangerError::MaxExpandedLengthExceeded {
            total_ticks: 5000,
            limit_ticks: 4500,
        })
    );
}
