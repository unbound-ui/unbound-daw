use super::*;

fn build_demo_engine() -> ArrangerEngine {
    let mut engine = match ArrangerEngine::with_defaults("演示编曲链") {
        Ok(e) => e,
        Err(_) => std::process::abort(),
    };
    let intro = ArrangerSection::new(
        SectionId(1),
        "前奏".to_string(),
        SectionRole::Intro,
        0,
        3840,
    );
    let verse = ArrangerSection::new(
        SectionId(2),
        "主歌".to_string(),
        SectionRole::Verse,
        3840,
        11520,
    );
    let chorus = ArrangerSection::new(
        SectionId(3),
        "副歌".to_string(),
        SectionRole::Chorus,
        11520,
        19200,
    );
    let bridge = ArrangerSection::new(
        SectionId(4),
        "桥段".to_string(),
        SectionRole::Bridge,
        19200,
        23040,
    );
    let outro = ArrangerSection::new(
        SectionId(5),
        "尾奏".to_string(),
        SectionRole::Outro,
        23040,
        26880,
    );
    for section_res in [intro, verse, chorus, bridge, outro] {
        if let Ok(mut section) = section_res {
            section.tail_ticks = 240;
            section.transition_fade_ticks = 120;
            let _ = section.attach_clip(ClipRefId(section.id.get() * 10));
            let _ = section.add_tag("基础");
            let _ = engine.registry.insert(section);
        }
    }
    engine
}

fn must_engine() -> ArrangerEngine {
    let mut engine = build_demo_engine();
    let entries = [
        (PlaylistEntryId(101), SectionId(1), RepeatPolicy::Once),
        (PlaylistEntryId(102), SectionId(2), RepeatPolicy::Count(2)),
        (PlaylistEntryId(103), SectionId(3), RepeatPolicy::Once),
        (PlaylistEntryId(104), SectionId(4), RepeatPolicy::Once),
        (PlaylistEntryId(105), SectionId(5), RepeatPolicy::Once),
    ];
    for (eid, sid, policy) in entries {
        if let Ok(entry) = PlaylistEntry::new(eid, sid, policy) {
            let _ = engine.chain.append(entry);
        }
    }
    engine
}

#[test]
fn test_id_types_and_display() {
    assert_eq!(SectionId(7).get(), 7);
    assert_eq!(format!("{}", SectionId(7)), "S7");
    assert_eq!(PlaylistEntryId(42).get(), 42);
    assert_eq!(format!("{}", PlaylistEntryId(42)), "E42");
    assert_eq!(ClipRefId(9).get(), 9);
    assert_eq!(MarkerId(11).get(), 11);
    assert_eq!(JumpRequestId(15).get(), 15);
    assert_eq!(SnapshotId(3).get(), 3);
}

#[test]
fn test_section_role_and_color_helpers() {
    assert_eq!(SectionRole::Intro.display_name(), "前奏");
    assert_eq!(SectionRole::Chorus.display_name(), "副歌");
    assert!(SectionRole::Chorus.is_structural_anchor());
    assert!(!SectionRole::Verse.is_structural_anchor());
    assert!(SectionColor::new(0, 0, 0).is_err());
    let color = SectionColor::default_for_role(SectionRole::Drop);
    assert_eq!(color.to_hex(), "#F44848");
    assert!(color.luminance_per_mille() > 50);
    let custom = SectionColor::new(255, 255, 255);
    assert!(custom.is_ok());
    if let Ok(c) = custom {
        assert_eq!(c.luminance_per_mille(), 255);
    }
}

#[test]
fn test_time_signature_and_tempo_validation() {
    assert!(TimeSignature::new(0, 4).is_err());
    assert!(TimeSignature::new(4, 3).is_err());
    let ts = TimeSignature::new(6, 8);
    assert!(ts.is_ok());
    if let Ok(sig) = ts {
        assert_eq!(sig.label(), "6/8");
        assert_eq!(sig.ticks_per_beat(960), Ok(480));
        assert_eq!(sig.ticks_per_bar(960), Ok(2880));
        assert!(sig.ticks_per_beat(0).is_err());
    }
    assert!(SectionTempoSpec::constant(10_000).is_err());
    assert!(SectionTempoSpec::constant(500_000).is_err());
    assert!(SectionTempoSpec::ramp(120_000, 10_000).is_err());
    let ramp = SectionTempoSpec::ramp(100_000, 140_000);
    assert!(ramp.is_ok());
    if let Ok(t) = ramp {
        assert!(!t.is_constant());
        assert_eq!(t.average_bpm_milli(), 120_000);
        assert_eq!(t.estimate_duration_ms(960, 960), Ok(500));
        assert!(t.estimate_duration_ms(960, 0).is_err());
    }
}

#[test]
fn test_section_registry_crud_overlap_and_gaps() {
    let mut registry = SectionRegistry::with_default_ppq();
    let s1 = ArrangerSection::new(
        SectionId(1),
        "前奏".to_string(),
        SectionRole::Intro,
        3840,
        7680,
    );
    let s2 = ArrangerSection::new(
        SectionId(2),
        "主歌".to_string(),
        SectionRole::Verse,
        11520,
        15360,
    );
    assert!(s1.is_ok());
    assert!(s2.is_ok());
    if let (Ok(sec1), Ok(sec2)) = (s1, s2) {
        assert!(registry.insert(sec1).is_ok());
        assert!(registry.insert(sec2).is_ok());
    }
    assert_eq!(registry.len(), 2);
    assert!(!registry.is_empty());
    assert_eq!(registry.total_span_ticks(), 15360);
    assert_eq!(registry.total_content_ticks(), 7680);

    let gaps = registry.detect_gaps();
    assert_eq!(gaps.len(), 2);
    assert_eq!(gaps[0].start_tick, 0);
    assert_eq!(gaps[0].end_tick, 3840);
    assert_eq!(gaps[0].length_ticks(), 3840);
    assert_eq!(gaps[1].start_tick, 7680);
    assert_eq!(gaps[1].end_tick, 11520);

    let overlap = ArrangerSection::new(
        SectionId(3),
        "重叠".to_string(),
        SectionRole::Drop,
        5000,
        9000,
    );
    if let Ok(sec3) = overlap {
        let err = registry.insert(sec3.clone());
        assert!(matches!(err, Err(ArrangerSpecError::SectionOverlap { .. })));
        registry.set_allow_overlap(true);
        assert!(registry.allow_overlap());
        assert!(registry.insert(sec3).is_ok());
        assert_eq!(registry.detect_overlaps().len(), 1);
    }

    assert!(registry.set_locked(SectionId(1), true).is_ok());
    assert!(matches!(
        registry.rename(SectionId(1), "新前奏"),
        Err(ArrangerSpecError::SectionLocked(1))
    ));
    assert!(matches!(
        registry.remove(SectionId(1)),
        Err(ArrangerSpecError::SectionLocked(1))
    ));
    assert!(registry.set_locked(SectionId(1), false).is_ok());
    assert!(registry.rename(SectionId(1), "新前奏").is_ok());
    assert!(registry.resize_range(SectionId(1), 0, 3840).is_ok());
    assert_eq!(registry.find_at_tick(100).len(), 1);
    assert_eq!(registry.filter_by_role(SectionRole::Verse).len(), 1);
    assert!(registry.remove(SectionId(3)).is_ok());
}

#[test]
fn test_section_tags_clips_metadata_and_coords() {
    let sec_res = ArrangerSection::new(
        SectionId(10),
        "副歌".to_string(),
        SectionRole::Chorus,
        3840,
        7680,
    );
    assert!(sec_res.is_ok());
    if let Ok(mut sec) = sec_res {
        assert!(sec.is_bar_aligned(960).unwrap_or(false));
        assert_eq!(sec.bar_count_ceil(960), Ok(1));
        assert!(sec.add_tag("高潮").is_ok());
        assert!(sec.add_tag("   ").is_err());
        assert!(sec.remove_tag("高潮"));
        assert!(sec.attach_clip(ClipRefId(99)));
        assert!(sec.detach_clip(ClipRefId(99)));
        assert!(sec.set_metadata("风格", "流行").is_ok());
        assert!(sec.set_metadata("", "值").is_err());
        assert_eq!(sec.local_tick_to_global(960), Ok(4800));
        assert!(sec.local_tick_to_global(9999).is_err());
        assert_eq!(sec.global_tick_to_local(4800), Ok(960));
        assert!(sec.global_tick_to_local(100).is_err());
        sec.transition_fade_ticks = 9999;
        assert!(sec.validate(960).is_err());
    }
}

#[test]
fn test_repeat_policy_and_entry_validation() {
    assert!(RepeatPolicy::Once.validate().is_ok());
    assert!(RepeatPolicy::Count(0).validate().is_err());
    assert!(RepeatPolicy::Count(9999).validate().is_err());
    assert!(RepeatPolicy::Infinite.is_infinite());
    assert!(RepeatPolicy::Skip.is_skipped());
    assert_eq!(RepeatPolicy::Count(4).finite_repeats(), Some(4));
    assert_eq!(RepeatPolicy::Infinite.finite_repeats(), None);
    assert_eq!(RepeatPolicy::Infinite.display_label(), "无限循环");
    assert!(LoopExitCondition::ManualEscape.requires_manual_action());
    assert!(!LoopExitCondition::AfterRepeats.requires_manual_action());

    let entry_res = PlaylistEntry::new(PlaylistEntryId(1), SectionId(1), RepeatPolicy::Once);
    assert!(entry_res.is_ok());
    if let Ok(mut entry) = entry_res {
        entry.transpose_semitones = 60;
        assert!(entry.validate().is_err());
        entry.transpose_semitones = 0;
        entry.gain_db_milli = 50_000;
        assert!(entry.validate().is_err());
        entry.gain_db_milli = 0;
        entry.exit_condition = LoopExitCondition::FadeOutAfterBars(0);
        assert!(entry.validate().is_err());
        entry.exit_condition = LoopExitCondition::AfterRepeats;
        assert!(entry.validate().is_ok());
        assert!(entry.is_effectively_muted(true));
        entry.mute_override = Some(false);
        assert!(!entry.is_effectively_muted(true));
    }
}

#[test]
fn test_playlist_chain_operations_and_validation() {
    let mut engine = must_engine();
    assert_eq!(engine.chain.len(), 5);
    assert_eq!(engine.chain.active_index(), Some(0));
    let finite_ticks = engine.chain.compute_finite_total_ticks(&engine.registry);
    assert_eq!(finite_ticks, Ok(3840 + 7680 * 2 + 7680 + 3840 + 3840));

    assert!(
        engine
            .chain
            .duplicate_entry(PlaylistEntryId(103), PlaylistEntryId(106))
            .is_ok()
    );
    assert!(engine.chain.move_entry(PlaylistEntryId(106), 1).is_ok());
    assert_eq!(
        engine.chain.get_at(1).map(|e| e.id),
        Some(PlaylistEntryId(106))
    );
    assert!(
        engine
            .chain
            .set_enabled(PlaylistEntryId(106), false)
            .is_ok()
    );
    assert!(
        engine
            .chain
            .set_repeat_policy(PlaylistEntryId(104), RepeatPolicy::Infinite)
            .is_ok()
    );
    assert!(engine.chain.has_infinite_entry());
    assert!(matches!(
        engine.chain.compute_finite_total_ticks(&engine.registry),
        Err(ArrangerSpecError::InfiniteLoopUnbounded(104))
    ));

    let rule = ChainJumpRule::new(
        ChainJumpAction::JumpToEntry(PlaylistEntryId(102)),
        5,
        "回主歌",
    );
    assert!(
        engine
            .chain
            .set_jump_rule(PlaylistEntryId(103), Some(rule))
            .is_ok()
    );
    assert!(engine.chain.detect_jump_cycle());

    let report = engine.validate();
    assert!(report.is_valid);
    assert!(report.has_infinite_loop);
    assert!(report.has_cycle);
    assert_eq!(report.disabled_entry_count, 1);
    assert!(report.unreachable_entries.contains(&PlaylistEntryId(104)));
}

#[test]
fn test_jump_quantize_grid_boundaries() {
    let sec_res = ArrangerSection::new(
        SectionId(1),
        "主歌".to_string(),
        SectionRole::Verse,
        0,
        15360,
    );
    assert!(sec_res.is_ok());
    if let Ok(sec) = sec_res {
        assert_eq!(
            JumpQuantizeGrid::Immediate.compute_boundary_local_tick(123, &sec, 960),
            Ok(123)
        );
        assert_eq!(
            JumpQuantizeGrid::Quarter.compute_boundary_local_tick(100, &sec, 960),
            Ok(960)
        );
        assert_eq!(
            JumpQuantizeGrid::HalfBar.compute_boundary_local_tick(100, &sec, 960),
            Ok(1920)
        );
        assert_eq!(
            JumpQuantizeGrid::Bar.compute_boundary_local_tick(100, &sec, 960),
            Ok(3840)
        );
        assert_eq!(
            JumpQuantizeGrid::Bar.compute_boundary_local_tick(3840, &sec, 960),
            Ok(3840)
        );
        assert_eq!(
            JumpQuantizeGrid::SectionEnd.compute_boundary_local_tick(100, &sec, 960),
            Ok(15360)
        );
        assert!(
            JumpQuantizeGrid::Tick(0)
                .compute_boundary_local_tick(10, &sec, 960)
                .is_err()
        );
        assert_eq!(
            JumpQuantizeGrid::CustomBeats {
                numerator: 3,
                denominator: 2
            }
            .compute_boundary_local_tick(100, &sec, 960),
            Ok(1440)
        );
    }
}

#[test]
fn test_seamless_jump_scheduler_enqueue_cancel_and_execute() {
    let mut engine = must_engine();
    assert!(engine.scheduler.reset_at_chain_start(&engine.chain).is_ok());
    assert!(
        engine
            .scheduler
            .advance_ticks(&engine.chain, &engine.registry, 500)
            .is_ok()
    );

    let preview = engine.scheduler.preview_jump(
        &engine.chain,
        &engine.registry,
        PlaylistEntryId(103),
        JumpQuantizeGrid::Bar,
        JumpTransitionMode::CrossfadeTicks(240),
    );
    assert!(preview.is_ok());
    if let Ok(plan) = preview {
        assert_eq!(plan.current_local_tick, 500);
        assert_eq!(plan.trigger_local_tick, 3840);
        assert_eq!(plan.wait_ticks, 3340);
        assert_eq!(plan.fade_duration_ticks, 240);
    }

    let req1 = engine.scheduler.enqueue_jump(
        &engine.chain,
        &engine.registry,
        PlaylistEntryId(104),
        Some(JumpQuantizeGrid::Bar),
        Some(JumpTransitionMode::HardCut),
        1,
        true,
        "试跳桥段",
    );
    assert!(req1.is_ok());
    if let Ok(r) = req1 {
        assert!(engine.scheduler.cancel_pending_jump(r.request_id).is_ok());
        assert!(engine.scheduler.pending_jump().is_none());
    }

    let req2 = engine.scheduler.enqueue_jump(
        &engine.chain,
        &engine.registry,
        PlaylistEntryId(103),
        Some(JumpQuantizeGrid::Quarter),
        Some(JumpTransitionMode::OverlapTail),
        10,
        false,
        "锁定跳转副歌",
    );
    assert!(req2.is_ok());
    if let Ok(r) = req2 {
        assert!(engine.scheduler.cancel_pending_jump(r.request_id).is_err());
        assert!(
            engine
                .scheduler
                .enqueue_jump(
                    &engine.chain,
                    &engine.registry,
                    PlaylistEntryId(105),
                    None,
                    None,
                    5,
                    true,
                    "低优先级覆盖"
                )
                .is_err()
        );
    }

    let events = engine
        .scheduler
        .advance_ticks(&engine.chain, &engine.registry, 1000);
    assert!(events.is_ok());
    if let Ok(evts) = events {
        assert_eq!(evts.len(), 1);
        assert_eq!(evts[0].to_entry_id, PlaylistEntryId(103));
        assert_eq!(evts[0].from_local_tick, 960);
        assert_eq!(evts[0].fade_ticks, 240);
    }
    assert_eq!(
        engine.scheduler.cursor().map(|c| c.entry_id),
        Some(PlaylistEntryId(103))
    );
    assert_eq!(engine.scheduler.cursor().map(|c| c.local_tick), Some(540));
}

#[test]
fn test_scheduler_infinite_loop_and_manual_escape() {
    let mut engine = must_engine();
    assert!(
        engine
            .chain
            .set_repeat_policy(PlaylistEntryId(101), RepeatPolicy::Infinite)
            .is_ok()
    );
    assert!(engine.scheduler.reset_at_chain_start(&engine.chain).is_ok());
    let first_pass = engine
        .scheduler
        .advance_ticks(&engine.chain, &engine.registry, 3840 * 3);
    assert!(first_pass.is_ok());
    if let Ok(evts) = first_pass {
        assert_eq!(evts.len(), 3);
    }
    assert_eq!(
        engine
            .scheduler
            .cursor()
            .map(|c| (c.entry_id, c.repeat_index)),
        Some((PlaylistEntryId(101), 3))
    );
    assert!(engine.scheduler.request_escape_infinite_loop().is_ok());
    let escape_events = engine
        .scheduler
        .advance_ticks(&engine.chain, &engine.registry, 3840);
    assert!(escape_events.is_ok());
    assert_eq!(
        engine
            .scheduler
            .cursor()
            .map(|c| (c.entry_id, c.repeat_index)),
        Some((PlaylistEntryId(102), 0))
    );
}

#[test]
fn test_flatten_strict_linear_preserve_tails_and_consolidate() {
    let engine = must_engine();
    let strict_opts = FlattenOptions::default();
    let strict = engine.flatten(&strict_opts);
    assert!(strict.is_ok());
    if let Ok(tl) = strict {
        assert_eq!(tl.segments.len(), 6);
        assert_eq!(tl.total_ticks, 34560);
        assert!(tl.verify_contiguous());
        assert!(!tl.truncated_by_budget);
        assert_eq!(tl.clip_instances.len(), 6);
        let counts = tl.section_occurrence_counts();
        assert_eq!(counts.get(&SectionId(2)), Some(&2));
        let remapped = tl.remap_linear_tick(3840 + 7680 + 500);
        assert_eq!(
            remapped,
            Some(RemappedSourcePosition {
                entry_id: PlaylistEntryId(102),
                section_id: SectionId(2),
                repeat_index: 1,
                source_tick: 3840 + 500,
            })
        );
    }

    let tail_opts = FlattenOptions {
        mode: FlattenMode::PreserveTails,
        ..FlattenOptions::default()
    };
    if let Ok(tl) = engine.flatten(&tail_opts) {
        assert_eq!(tl.segments[0].tail_overlap_ticks, 240);
    }

    let merge_opts = FlattenOptions {
        mode: FlattenMode::ConsolidateAdjacent,
        ..FlattenOptions::default()
    };
    if let Ok(tl) = engine.flatten(&merge_opts) {
        assert_eq!(tl.segments.len(), 5);
        assert_eq!(tl.segments[1].linear_length_ticks(), 7680 * 2);
        assert!(tl.verify_contiguous());
    }
}

#[test]
fn test_flatten_bounded_infinite_and_diff_and_snapshots() {
    let mut engine = must_engine();
    let snap = engine.save_snapshot("初始线性链");
    assert_eq!(engine.snapshot_count(), 1);
    let baseline = engine.flatten(&FlattenOptions::default());
    assert!(baseline.is_ok());

    assert!(
        engine
            .chain
            .set_repeat_policy(PlaylistEntryId(103), RepeatPolicy::Infinite)
            .is_ok()
    );
    assert!(matches!(
        engine.flatten(&FlattenOptions::default()),
        Err(ArrangerSpecError::InfiniteLoopUnbounded(103))
    ));
    assert!(FlattenOptions::bounded(0, 1000).is_err());
    assert!(FlattenOptions::bounded(2, 0).is_err());
    let bounded_opts = FlattenOptions::bounded(3, 100_000);
    assert!(bounded_opts.is_ok());
    if let (Ok(base), Ok(opts)) = (baseline, bounded_opts) {
        let expanded = engine.flatten(&opts);
        assert!(expanded.is_ok());
        if let Ok(tl) = expanded {
            assert_eq!(tl.infinite_entries_capped, 1);
            assert_eq!(tl.segments.len(), 8);
            let diff = base.diff(&tl);
            assert_eq!(diff.segment_count_delta, 2);
            assert_eq!(diff.total_ticks_delta, i128::from(7680 * 2));
            assert!(diff.digest_changed);
        }
    }

    assert!(engine.restore_snapshot(snap).is_ok());
    assert!(!engine.chain.has_infinite_entry());
    let summary = engine.summary();
    assert_eq!(summary.section_count, 5);
    assert_eq!(summary.playlist_entry_count, 5);
    assert!(engine.remove_snapshot(snap).is_ok());
    assert!(engine.restore_snapshot(snap).is_err());
}
