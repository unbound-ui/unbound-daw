use super::*;

fn sample_timing() -> TimingContext {
    TimingContext {
        ticks_per_quarter: 960,
        bpm_millesimal: 120_000,
    }
}

fn sample_sections() -> BTreeMap<SectionId, ArrangerSection> {
    let mut map = BTreeMap::new();

    let mut intro_chords = BTreeMap::new();
    intro_chords.insert(
        0,
        ChordAnchor {
            offset_ticks: 0,
            root_pitch_class: 0,
            quality: ChordQuality::Major,
            bass_pitch_class: None,
            symbol: "C".to_string(),
        },
    );
    map.insert(
        SectionId(1),
        ArrangerSection {
            id: SectionId(1),
            name_zh: "前奏".to_string(),
            start_tick: 0,
            end_tick: 1920,
            chords: intro_chords,
        },
    );

    let mut verse_chords = BTreeMap::new();
    verse_chords.insert(
        0,
        ChordAnchor {
            offset_ticks: 0,
            root_pitch_class: 9,
            quality: ChordQuality::Minor,
            bass_pitch_class: None,
            symbol: "Am".to_string(),
        },
    );
    verse_chords.insert(
        960,
        ChordAnchor {
            offset_ticks: 960,
            root_pitch_class: 5,
            quality: ChordQuality::Major7,
            bass_pitch_class: None,
            symbol: "Fmaj7".to_string(),
        },
    );
    map.insert(
        SectionId(2),
        ArrangerSection {
            id: SectionId(2),
            name_zh: "主歌".to_string(),
            start_tick: 1920,
            end_tick: 5760,
            chords: verse_chords,
        },
    );

    let mut chorus_chords = BTreeMap::new();
    chorus_chords.insert(
        0,
        ChordAnchor {
            offset_ticks: 0,
            root_pitch_class: 7,
            quality: ChordQuality::Dominant7,
            bass_pitch_class: Some(11),
            symbol: "G7/B".to_string(),
        },
    );
    map.insert(
        SectionId(3),
        ArrangerSection {
            id: SectionId(3),
            name_zh: "副歌".to_string(),
            start_tick: 5760,
            end_tick: 9600,
            chords: chorus_chords,
        },
    );

    map
}

fn entry(
    id: u64,
    section_id: u64,
    repeat_mode: ChainRepeatMode,
    jump_rule: JumpRule,
) -> ChainEntry {
    ChainEntry {
        entry_id: ChainEntryId(id),
        section_id: SectionId(section_id),
        repeat_mode,
        jump_rule,
        entry_crossfade: BoundaryCrossfadeSpec::default(),
        muted: false,
    }
}

fn base_chain() -> ArrangerChain {
    ArrangerChain {
        id: ChainId(1),
        label_zh: "编曲链主版本".to_string(),
        revision: 1,
        entries: vec![
            entry(10, 1, ChainRepeatMode::Fixed(1), JumpRule::Sequential),
            entry(20, 2, ChainRepeatMode::Fixed(2), JumpRule::Sequential),
            entry(30, 3, ChainRepeatMode::Fixed(1), JumpRule::Sequential),
        ],
        max_expanded_segments: 64,
        max_tail_repeats: 2,
    }
}

#[test]
fn flatten_preserves_source_and_expands_repeats_with_chords() {
    let sections = sample_sections();
    let sections_snapshot = sections.clone();
    let chain = base_chain();
    let chain_snapshot = chain.clone();

    let plan = match flatten_chain_to_linear(&chain, &sections, sample_timing()) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外错误：{}", err);
            return;
        }
    };

    assert_eq!(sections, sections_snapshot);
    assert_eq!(chain, chain_snapshot);
    assert_eq!(plan.segments.len(), 4);
    assert_eq!(plan.total_duration_ticks, 1920 + 3840 * 2 + 3840);
    assert_eq!(plan.skipped_entry_count, 0);
    assert_eq!(plan.jump_transition_count, 0);
    assert!(!plan.stopped_early);

    assert_eq!(plan.segments[0].linear_start_tick, 0);
    assert_eq!(plan.segments[0].linear_end_tick, 1920);
    assert!(plan.segments[0].crossfade_in.is_none());

    assert_eq!(plan.segments[1].repeat_iteration, 0);
    assert_eq!(plan.segments[1].linear_start_tick, 1920);
    assert_eq!(plan.segments[1].chord_events[1].linear_tick, 2880);
    assert!(plan.segments[1].crossfade_in.is_some());

    assert_eq!(plan.segments[2].repeat_iteration, 1);
    assert_eq!(plan.segments[2].linear_start_tick, 5760);
    assert_eq!(plan.segments[3].source_section_id, SectionId(3));
    assert_eq!(plan.segments[3].linear_start_tick, 9600);
}

#[test]
fn nonlinear_jump_skip_and_stop_work_deterministically() {
    let sections = sample_sections();
    let mut e1 = entry(
        1,
        1,
        ChainRepeatMode::Fixed(1),
        JumpRule::JumpToEntry(ChainEntryId(3)),
    );
    e1.muted = false;
    let e2 = entry(2, 2, ChainRepeatMode::Skip, JumpRule::Sequential);
    let e3 = entry(3, 3, ChainRepeatMode::Fixed(1), JumpRule::StopChain);
    let chain = ArrangerChain {
        id: ChainId(2),
        label_zh: "紧凑演示版".to_string(),
        revision: 3,
        entries: vec![e1, e2, e3],
        max_expanded_segments: 16,
        max_tail_repeats: 1,
    };

    let plan = match flatten_chain_to_linear(&chain, &sections, sample_timing()) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外错误：{}", err);
            return;
        }
    };

    assert_eq!(plan.segments.len(), 2);
    assert_eq!(plan.jump_transition_count, 1);
    assert!(plan.stopped_early);
    assert_eq!(plan.total_duration_ticks, 1920 + 3840);
}

#[test]
fn jump_cycle_is_rejected_with_chinese_error() {
    let sections = sample_sections();
    let chain = ArrangerChain {
        id: ChainId(3),
        label_zh: "循环测试".to_string(),
        revision: 1,
        entries: vec![
            entry(
                1,
                1,
                ChainRepeatMode::Fixed(1),
                JumpRule::JumpToEntry(ChainEntryId(2)),
            ),
            entry(
                2,
                2,
                ChainRepeatMode::Fixed(1),
                JumpRule::JumpToEntry(ChainEntryId(1)),
            ),
        ],
        max_expanded_segments: 16,
        max_tail_repeats: 1,
    };

    let err = match flatten_chain_to_linear(&chain, &sections, sample_timing()) {
        Ok(_) => {
            assert!(false, "应当检测到死循环");
            return;
        }
        Err(e) => e,
    };
    assert_eq!(
        err,
        ArrangerSpecError::JumpCycleDetected {
            entry_id: ChainEntryId(1)
        }
    );
    assert!(err.to_string().contains("死循环"));
}

#[test]
fn crossfade_validation_clamping_and_equal_power_curve() {
    let invalid_nan = BoundaryCrossfadeSpec {
        duration_ms: f64::NAN,
        ..BoundaryCrossfadeSpec::default()
    };
    assert_eq!(
        invalid_nan.validate(),
        Err(ArrangerSpecError::NonFiniteCrossfadeParameter)
    );

    let too_long = BoundaryCrossfadeSpec {
        duration_ms: 80.0,
        ..BoundaryCrossfadeSpec::default()
    };
    assert!(matches!(
        too_long.validate(),
        Err(ArrangerSpecError::CrossfadeOutOfRange { .. })
    ));

    let valid = BoundaryCrossfadeSpec {
        duration_ms: 40.0,
        ..BoundaryCrossfadeSpec::default()
    };
    let clamped = match valid.clamped_to_neighbors(20.0, 100.0) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "钳位失败：{}", err);
            return;
        }
    };
    assert!((clamped.duration_ms - 10.0).abs() <= 1e-9);

    for step in 0..=10 {
        let progress = step as f64 / 10.0;
        let (out_gain, in_gain) =
            match evaluate_crossfade_gains(CrossfadeCurveKind::EqualPower, progress) {
                Ok(val) => val,
                Err(err) => {
                    assert!(false, "增益计算失败：{}", err);
                    return;
                }
            };
        let energy = out_gain * out_gain + in_gain * in_gain;
        assert!((energy - 1.0).abs() <= 1e-6);
    }

    assert_eq!(
        evaluate_crossfade_gains(CrossfadeCurveKind::Linear, 1.5),
        Err(ArrangerSpecError::InvalidFadeProgress)
    );
}

#[test]
fn reorder_and_move_enforce_strict_permutations() {
    let chain = base_chain();
    let reordered = match reorder_chain_entries(
        &chain,
        &[ChainEntryId(30), ChainEntryId(10), ChainEntryId(20)],
    ) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "合法重排失败：{}", err);
            return;
        }
    };
    assert_eq!(reordered.revision, 2);
    assert_eq!(reordered.entries[0].entry_id, ChainEntryId(30));
    assert_eq!(reordered.entries[1].entry_id, ChainEntryId(10));
    assert_eq!(reordered.entries[2].entry_id, ChainEntryId(20));

    let dup_err = reorder_chain_entries(
        &chain,
        &[ChainEntryId(10), ChainEntryId(10), ChainEntryId(30)],
    );
    assert_eq!(dup_err, Err(ArrangerSpecError::InvalidReorderPermutation));

    let moved = match move_chain_entry(&chain, 2, 0) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "移动条目失败：{}", err);
            return;
        }
    };
    assert_eq!(moved.entries[0].entry_id, ChainEntryId(30));
    assert_eq!(
        move_chain_entry(&chain, 5, 0),
        Err(ArrangerSpecError::IndexOutOfBounds { index: 5, len: 3 })
    );
}

#[test]
fn compare_chain_versions_detects_identical_and_deltas() {
    let sections = sample_sections();
    let timing = sample_timing();
    let base = base_chain();

    let identical = match compare_chain_versions(&base, &base, &sections, timing) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "对比失败：{}", err);
            return;
        }
    };
    assert!(identical.is_identical);
    assert_eq!(identical.linear_duration_delta_ticks, 0);

    let mut candidate = base.clone();
    candidate.id = ChainId(99);
    candidate.entries[1].repeat_mode = ChainRepeatMode::Fixed(3);
    candidate.entries.push(entry(
        40,
        1,
        ChainRepeatMode::Fixed(1),
        JumpRule::Sequential,
    ));
    let candidate = match move_chain_entry(&candidate, 3, 0) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "移动失败：{}", err);
            return;
        }
    };

    let diff = match compare_chain_versions(&base, &candidate, &sections, timing) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "版本对比失败：{}", err);
            return;
        }
    };
    assert!(!diff.is_identical);
    assert!(diff.added_entries.contains(&ChainEntryId(40)));
    assert!(diff.removed_entries.is_empty());
    assert_eq!(diff.modified_entries.len(), 1);
    assert!(diff.modified_entries[0].repeat_changed);
    assert_eq!(diff.moved_entries.len(), 3);
    assert_eq!(diff.base_segment_count, 4);
    assert_eq!(diff.candidate_segment_count, 6);
    assert_eq!(diff.linear_duration_delta_ticks, 3840 + 1920);
}

#[test]
fn infinite_tail_respects_max_tail_repeats_and_limit() {
    let sections = sample_sections();
    let chain = ArrangerChain {
        id: ChainId(7),
        label_zh: "尾部循环".to_string(),
        revision: 1,
        entries: vec![entry(
            1,
            3,
            ChainRepeatMode::InfiniteTail,
            JumpRule::Sequential,
        )],
        max_expanded_segments: 10,
        max_tail_repeats: 3,
    };
    let plan = match flatten_chain_to_linear(&chain, &sections, sample_timing()) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "展平失败：{}", err);
            return;
        }
    };
    assert_eq!(plan.segments.len(), 3);
    assert_eq!(plan.total_duration_ticks, 3840 * 3);

    let limited = ArrangerChain {
        max_expanded_segments: 2,
        ..chain
    };
    assert_eq!(
        flatten_chain_to_linear(&limited, &sections, sample_timing()),
        Err(ArrangerSpecError::ExpansionLimitExceeded { limit: 2 })
    );
}
