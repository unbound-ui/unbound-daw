use super::{
    ArrangerChainPlan, ArrangerChainSpecError, ArrangerSectionSpec, ChainReorderHistory,
    ChainStepId, ChainStepSpec, ChainValidationConfig, ReorderPolicy, SectionId, SectionKind,
    diff_expanded_arrangements,
};

fn sample_sections() -> Vec<ArrangerSectionSpec> {
    vec![
        ArrangerSectionSpec {
            id: SectionId::new(1),
            name: "前奏".to_string(),
            kind: SectionKind::Intro,
            start_tick: 0,
            duration_ticks: 1920,
            color_index: 0,
            locked: true,
        },
        ArrangerSectionSpec {
            id: SectionId::new(2),
            name: "主歌".to_string(),
            kind: SectionKind::Verse,
            start_tick: 1920,
            duration_ticks: 3840,
            color_index: 2,
            locked: false,
        },
        ArrangerSectionSpec {
            id: SectionId::new(3),
            name: "副歌".to_string(),
            kind: SectionKind::Chorus,
            start_tick: 5760,
            duration_ticks: 3840,
            color_index: 5,
            locked: false,
        },
    ]
}

fn sample_steps() -> Vec<ChainStepSpec> {
    vec![
        ChainStepSpec {
            step_id: ChainStepId::new(10),
            section_id: SectionId::new(1),
            repeat_count: 1,
            enabled: true,
            label_override: None,
        },
        ChainStepSpec {
            step_id: ChainStepId::new(20),
            section_id: SectionId::new(2),
            repeat_count: 2,
            enabled: true,
            label_override: Some("主歌循环".to_string()),
        },
        ChainStepSpec {
            step_id: ChainStepId::new(30),
            section_id: SectionId::new(3),
            repeat_count: 2,
            enabled: true,
            label_override: None,
        },
        ChainStepSpec {
            step_id: ChainStepId::new(40),
            section_id: SectionId::new(2),
            repeat_count: 3,
            enabled: false,
            label_override: None,
        },
    ]
}

#[test]
fn expand_and_verify_lossless_mapping() {
    let plan = match ArrangerChainPlan::from_parts(
        sample_sections(),
        sample_steps(),
        ChainValidationConfig::default(),
    ) {
        Ok(value) => value,
        Err(err) => {
            assert!(err.to_string().is_empty(), "创建编排计划失败: {}", err);
            return;
        }
    };

    let expanded = match plan.expand() {
        Ok(value) => value,
        Err(err) => {
            assert!(err.to_string().is_empty(), "展开编排链失败: {}", err);
            return;
        }
    };

    assert_eq!(expanded.active_step_count, 3);
    assert_eq!(expanded.skipped_step_count, 1);
    assert_eq!(expanded.instances.len(), 5);
    assert_eq!(expanded.total_duration_ticks, 1920 + 3840 * 2 + 3840 * 2);

    let mapping = expanded.build_reorder_mapping();
    assert!(mapping.verify_lossless_coverage());
    assert_eq!(mapping.instance_count(), 5);

    let mapped_intro = mapping.map_dest_tick_to_source(500);
    assert!(mapped_intro.is_some());
    if let Some(hit) = mapped_intro {
        assert_eq!(hit.section_id, SectionId::new(1));
        assert_eq!(hit.source_tick, 500);
        assert_eq!(hit.repeat_index, 0);
    }

    let mapped_second_verse = mapping.map_dest_tick_to_source(1920 + 3840 + 100);
    assert!(mapped_second_verse.is_some());
    if let Some(hit) = mapped_second_verse {
        assert_eq!(hit.section_id, SectionId::new(2));
        assert_eq!(hit.source_tick, 1920 + 100);
        assert_eq!(hit.repeat_index, 1);
    }

    assert!(
        mapping
            .map_dest_tick_to_source(expanded.total_duration_ticks)
            .is_none()
    );

    let forward_hits = mapping.map_source_tick_to_dest(SectionId::new(2), 2000);
    assert_eq!(forward_hits.len(), 2);
    assert_eq!(forward_hits[0].dest_tick, 2000);
    assert_eq!(forward_hits[1].dest_tick, 2000 + 3840);
}

#[test]
fn dest_range_splits_across_section_boundaries() {
    let plan = match ArrangerChainPlan::from_parts(
        sample_sections(),
        sample_steps(),
        ChainValidationConfig::default(),
    ) {
        Ok(value) => value,
        Err(err) => {
            assert!(err.to_string().is_empty(), "创建编排计划失败: {}", err);
            return;
        }
    };
    let expanded = match plan.expand() {
        Ok(value) => value,
        Err(err) => {
            assert!(err.to_string().is_empty(), "展开编排链失败: {}", err);
            return;
        }
    };
    let mapping = expanded.build_reorder_mapping();

    let segments = match mapping.map_dest_range_to_source_segments(1000, 6000) {
        Ok(value) => value,
        Err(err) => {
            assert!(err.to_string().is_empty(), "映射区间失败: {}", err);
            return;
        }
    };
    assert_eq!(segments.len(), 3);
    assert_eq!(segments[0].section_id, SectionId::new(1));
    assert_eq!(segments[0].source_start_tick, 1000);
    assert_eq!(segments[0].source_end_tick, 1920);
    assert_eq!(segments[1].section_id, SectionId::new(2));
    assert_eq!(segments[1].source_start_tick, 1920);
    assert_eq!(segments[1].source_end_tick, 5760);
    assert_eq!(segments[2].section_id, SectionId::new(2));
    assert_eq!(segments[2].repeat_index, 1);
    assert_eq!(segments[2].source_start_tick, 1920);
    assert_eq!(segments[2].source_end_tick, 2160);

    let err = mapping.map_dest_range_to_source_segments(500, 500);
    assert!(matches!(
        err,
        Err(ArrangerChainSpecError::InvalidQueryRange { .. })
    ));
}

#[test]
fn reorder_diff_locked_policy_and_undo_redo() {
    let mut plan = match ArrangerChainPlan::from_parts(
        sample_sections(),
        sample_steps(),
        ChainValidationConfig::default(),
    ) {
        Ok(value) => value,
        Err(err) => {
            assert!(err.to_string().is_empty(), "创建编排计划失败: {}", err);
            return;
        }
    };
    let before = match plan.expand() {
        Ok(value) => value,
        Err(err) => {
            assert!(err.to_string().is_empty(), "展开编排链失败: {}", err);
            return;
        }
    };

    let locked_err = plan.reorder_step(ChainStepId::new(10), 2, ReorderPolicy::RejectLocked);
    assert!(matches!(
        locked_err,
        Err(ArrangerChainSpecError::LockedSectionReorderForbidden { .. })
    ));

    let mut history = ChainReorderHistory::default();
    history.record_before_edit(plan.clone());
    let summary = match plan.reorder_step(ChainStepId::new(30), 1, ReorderPolicy::AllowLocked) {
        Ok(value) => value,
        Err(err) => {
            assert!(err.to_string().is_empty(), "重排失败: {}", err);
            return;
        }
    };
    assert_eq!(summary.from_index, 2);
    assert_eq!(summary.to_index, 1);
    assert_eq!(summary.shifted_step_count, 1);

    let after = match plan.expand() {
        Ok(value) => value,
        Err(err) => {
            assert!(err.to_string().is_empty(), "重排后展开失败: {}", err);
            return;
        }
    };
    let diff = diff_expanded_arrangements(&before, &after);
    assert_eq!(
        diff.before_total_duration_ticks,
        diff.after_total_duration_ticks
    );
    assert_eq!(diff.before_instance_count, diff.after_instance_count);
    assert_eq!(
        diff.moved_step_ids,
        vec![ChainStepId::new(20), ChainStepId::new(30)]
    );
    assert!(diff.added_step_ids.is_empty());
    assert!(diff.removed_step_ids.is_empty());

    let restored = match history.undo(plan.clone()) {
        Ok(value) => value,
        Err(err) => {
            assert!(err.to_string().is_empty(), "撤销失败: {}", err);
            return;
        }
    };
    assert_eq!(restored.steps[1].step_id, ChainStepId::new(20));

    let reapplied = match history.redo(restored) {
        Ok(value) => value,
        Err(err) => {
            assert!(err.to_string().is_empty(), "重做失败: {}", err);
            return;
        }
    };
    assert_eq!(reapplied.steps[1].step_id, ChainStepId::new(30));
    assert_eq!(history.undo_len(), 1);
    assert_eq!(history.redo_len(), 0);
}

#[test]
fn validation_rejects_overlap_invalid_repeat_and_overflow_limits() {
    let mut sections = sample_sections();
    sections[1].start_tick = 1000;
    let overlap_err =
        ArrangerChainPlan::from_parts(sections, sample_steps(), ChainValidationConfig::default());
    assert!(matches!(
        overlap_err,
        Err(ArrangerChainSpecError::OverlappingSections { .. })
    ));

    let mut plan = match ArrangerChainPlan::from_parts(
        sample_sections(),
        sample_steps(),
        ChainValidationConfig {
            max_sections: 8,
            max_chain_steps: 8,
            max_repeat_per_step: 4,
            max_expanded_instances: 6,
        },
    ) {
        Ok(value) => value,
        Err(err) => {
            assert!(err.to_string().is_empty(), "创建编排计划失败: {}", err);
            return;
        }
    };

    let repeat_err = plan.set_step_repeat(ChainStepId::new(20), 0);
    assert!(matches!(
        repeat_err,
        Err(ArrangerChainSpecError::InvalidRepeatCount { .. })
    ));

    let limit_err = plan.set_step_repeat(ChainStepId::new(20), 4);
    assert!(matches!(
        limit_err,
        Err(ArrangerChainSpecError::TooManyExpandedInstances { .. })
    ));
    assert_eq!(plan.steps[1].repeat_count, 2);

    assert_eq!(SectionKind::Chorus.label_zh(), "副歌");
    if let Err(err) = repeat_err {
        assert!(err.to_string().contains("重复次数"));
    }
}
