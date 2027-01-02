use super::*;

fn build_demo_snapshot() -> Result<SourceTimelineSnapshot, ArrangerSpecError> {
    let mut snap = SourceTimelineSnapshot::empty()?;
    let bar = u64::from(DEFAULT_PPQ) * 4;
    let intro = ArrangerSection::new(
        SectionId(1),
        "前奏".to_string(),
        SectionRole::Intro,
        0,
        bar * 2,
    )?;
    let mut verse = ArrangerSection::new(
        SectionId(2),
        "主歌".to_string(),
        SectionRole::Verse,
        bar * 2,
        bar * 6,
    )?;
    verse.tail_budget_ticks = u64::from(DEFAULT_PPQ);
    let pre = ArrangerSection::new(
        SectionId(3),
        "导歌".to_string(),
        SectionRole::PreChorus,
        bar * 6,
        bar * 8,
    )?;
    let chorus = ArrangerSection::new(
        SectionId(4),
        "副歌".to_string(),
        SectionRole::Chorus,
        bar * 8,
        bar * 12,
    )?;
    let bridge = ArrangerSection::new(
        SectionId(5),
        "桥段".to_string(),
        SectionRole::Bridge,
        bar * 12,
        bar * 14,
    )?;
    let outro = ArrangerSection::new(
        SectionId(6),
        "尾奏".to_string(),
        SectionRole::Outro,
        bar * 14,
        bar * 16,
    )?;
    for s in [intro, verse, pre, chorus, bridge, outro] {
        snap.add_section(s)?;
    }
    snap.add_chain(ArrangerChain::new(
        ChainId(10),
        "主版本".to_string(),
        vec![
            ChainEntry::new(ChainEntryId(1), SectionId(1), 1),
            ChainEntry::new(ChainEntryId(2), SectionId(2), 1),
            ChainEntry::new(ChainEntryId(3), SectionId(3), 1),
            ChainEntry::new(ChainEntryId(4), SectionId(4), 2),
            ChainEntry::new(ChainEntryId(5), SectionId(5), 1),
            ChainEntry::new(ChainEntryId(6), SectionId(4), 1),
            ChainEntry::new(ChainEntryId(7), SectionId(6), 1),
        ],
    ))?;
    snap.add_chain(ArrangerChain::new(
        ChainId(20),
        "精简版".to_string(),
        vec![
            ChainEntry::new(ChainEntryId(11), SectionId(1), 1),
            ChainEntry::new(ChainEntryId(12), SectionId(4), 1),
            ChainEntry::new(ChainEntryId(13), SectionId(2), 1),
            ChainEntry::new(ChainEntryId(14), SectionId(4), 2),
            ChainEntry::new(ChainEntryId(15), SectionId(6), 1),
        ],
    ))?;
    Ok(snap)
}

#[test]
fn error_display_is_simplified_chinese() {
    let cases = [
        ArrangerSpecError::InvalidPpq(0),
        ArrangerSpecError::InvalidSampleRate(0),
        ArrangerSpecError::SectionNotFound(SectionId(9)),
        ArrangerSpecError::SectionLocked(SectionId(2)),
        ArrangerSpecError::ChainNotFound(ChainId(7)),
        ArrangerSpecError::NothingToUndo,
        ArrangerSpecError::NothingToRedo,
        ArrangerSpecError::InvalidTempoBpm,
        ArrangerSpecError::InvalidCrossfadeDuration,
        ArrangerSpecError::NonDestructiveInvariantViolated,
        ArrangerSpecError::EmptyChain(ChainId(1)),
    ];
    for err in cases {
        let msg = format!("{err}");
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}

#[test]
fn section_roles_return_chinese_labels() {
    assert_eq!(SectionRole::Intro.label_zh(), "前奏");
    assert_eq!(SectionRole::Verse.label_zh(), "主歌");
    assert_eq!(SectionRole::PreChorus.label_zh(), "导歌");
    assert_eq!(SectionRole::Chorus.label_zh(), "副歌");
    assert_eq!(SectionRole::Bridge.label_zh(), "桥段");
    assert_eq!(SectionRole::Outro.label_zh(), "尾奏");
    assert_eq!(SectionRole::Custom.label_zh(), "自定义段落");
}

#[test]
fn time_map_conversions_and_validation() -> Result<(), ArrangerSpecError> {
    let map = TimeMap::new_uniform(960, 48_000, 4, 4, 120.0)?;
    assert_eq!(
        map.tick_to_meter_position(0)?,
        MeterPosition {
            bar: 1,
            beat: 1,
            tick_in_beat: 0
        }
    );
    assert_eq!(
        map.tick_to_meter_position(3840)?,
        MeterPosition {
            bar: 2,
            beat: 1,
            tick_in_beat: 0
        }
    );
    assert_eq!(
        map.tick_to_meter_position(960 * 5 + 240)?,
        MeterPosition {
            bar: 2,
            beat: 2,
            tick_in_beat: 240
        }
    );
    assert!((map.tick_to_seconds(960 * 2)? - 1.0).abs() < 1e-9);
    assert_eq!(map.tick_to_frames(960 * 2)?, 48_000);
    assert_eq!(map.ms_to_frames(10.0)?, 480);
    assert!(TimeMap::new_uniform(0, 48_000, 4, 4, 120.0).is_err());
    assert!(TimeMap::new_uniform(960, 0, 4, 4, 120.0).is_err());
    assert!(TimeMap::new_uniform(960, 48_000, 4, 3, 120.0).is_err());
    assert!(TimeMap::new_uniform(960, 48_000, 4, 4, 500.0).is_err());
    Ok(())
}

#[test]
fn boundary_alignment_and_overlap_resolution() -> Result<(), ArrangerSpecError> {
    let map = TimeMap::new_uniform(960, 48_000, 4, 4, 120.0)?;
    assert_eq!(
        align_tick_to_mode(&map, 3700, BoundaryAlignMode::Bar)?,
        3840
    );
    assert_eq!(
        align_tick_to_mode(&map, 1000, BoundaryAlignMode::Beat)?,
        960
    );
    assert_eq!(
        align_tick_to_mode(&map, 500, BoundaryAlignMode::GridTicks(480))?,
        480
    );
    assert_eq!(
        align_tick_to_mode(&map, 123, BoundaryAlignMode::FreeTick)?,
        123
    );
    assert!(align_tick_to_mode(&map, 123, BoundaryAlignMode::GridTicks(0)).is_err());
    let mut sections = BTreeMap::new();
    sections.insert(
        SectionId(1),
        ArrangerSection::new(SectionId(1), "甲".to_string(), SectionRole::Intro, 0, 6000)?,
    );
    sections.insert(
        SectionId(2),
        ArrangerSection::new(
            SectionId(2),
            "乙".to_string(),
            SectionRole::Verse,
            3500,
            7600,
        )?,
    );
    assert_eq!(detect_section_overlaps(&sections).len(), 1);
    assert!(
        align_section_boundaries(
            &mut sections,
            &map,
            BoundaryAlignMode::Bar,
            OverlapResolution::Reject
        )
        .is_err()
    );
    let mut trim_map = sections.clone();
    assert!(
        align_section_boundaries(
            &mut trim_map,
            &map,
            BoundaryAlignMode::Bar,
            OverlapResolution::TrimOutgoing
        )? > 0
    );
    assert!(detect_section_overlaps(&trim_map).is_empty());
    let mut shift_map = sections.clone();
    align_section_boundaries(
        &mut shift_map,
        &map,
        BoundaryAlignMode::Bar,
        OverlapResolution::ShiftFollowing,
    )?;
    assert!(detect_section_overlaps(&shift_map).is_empty());
    Ok(())
}

#[test]
fn split_and_merge_sections() -> Result<(), ArrangerSpecError> {
    let mut sections = BTreeMap::new();
    sections.insert(
        SectionId(1),
        ArrangerSection::new(
            SectionId(1),
            "主歌".to_string(),
            SectionRole::Verse,
            0,
            7680,
        )?,
    );
    assert!(
        split_section_at_tick(
            &mut sections,
            SectionId(1),
            SectionId(2),
            "  ".to_string(),
            3840
        )
        .is_err()
    );
    assert!(
        split_section_at_tick(
            &mut sections,
            SectionId(1),
            SectionId(2),
            "下半".to_string(),
            0
        )
        .is_err()
    );
    let (left, right) = split_section_at_tick(
        &mut sections,
        SectionId(1),
        SectionId(2),
        "主歌后".to_string(),
        3840,
    )?;
    assert_eq!(left.end_tick, 3840);
    assert_eq!(right.start_tick, 3840);
    assert!(detect_section_gaps(&sections).is_empty());
    let merged = merge_adjacent_sections(&mut sections, SectionId(1), SectionId(2))?;
    assert_eq!(merged.end_tick, 7680);
    assert_eq!(sections.len(), 1);
    Ok(())
}

#[test]
fn non_destructive_edit_session_undo_redo() -> Result<(), ArrangerSpecError> {
    let snap = build_demo_snapshot()?;
    let orig_digest = snap.digest_fnv1a64();
    let mut session = ArrangerEditSession::from_snapshot(&snap);
    assert!(session.undo().is_err());
    assert!(session.redo().is_err());
    let before = session.working_chains.get(&ChainId(10)).cloned();
    session.apply(
        &snap.sections,
        ArrangerEditCommand::MoveChainEntry {
            chain_id: ChainId(10),
            from_index: 3,
            to_index: 1,
        },
    )?;
    session.apply(
        &snap.sections,
        ArrangerEditCommand::SetEntryRepeat {
            chain_id: ChainId(10),
            entry_id: ChainEntryId(4),
            repeat_count: 3,
        },
    )?;
    assert_eq!(session.undo_len(), 2);
    session.undo()?;
    session.undo()?;
    assert_eq!(session.working_chains.get(&ChainId(10)).cloned(), before);
    session.redo()?;
    session.redo()?;
    if let Some(c) = session.working_chains.get(&ChainId(10)) {
        assert_eq!(c.entries[1].entry_id, ChainEntryId(4));
        assert_eq!(c.entries[1].repeat_count, 3);
    }
    assert_eq!(snap.digest_fnv1a64(), orig_digest);
    Ok(())
}

#[test]
fn chain_expansion_jumps_loops_and_guards() -> Result<(), ArrangerSpecError> {
    let snap = build_demo_snapshot()?;
    let mut chain = ArrangerChain::new(
        ChainId(30),
        "跳转链".to_string(),
        vec![
            ChainEntry::new(ChainEntryId(1), SectionId(1), 1),
            ChainEntry::new(ChainEntryId(2), SectionId(2), 1),
            ChainEntry::new(ChainEntryId(3), SectionId(4), 1),
            ChainEntry::new(ChainEntryId(4), SectionId(6), 1),
        ],
    );
    chain.entries[1].muted = true;
    chain.entries[2].jump_rule = JumpRule::LoopToIndex {
        target_index: 0,
        max_loops: 1,
    };
    let exp = expand_chain(&chain, &snap.sections)?;
    assert_eq!(exp.skipped_muted_entries, 2);
    assert_eq!(exp.steps.len(), 5);
    assert_eq!(exp.steps[2].section_id, SectionId(1));
    let mut stop_chain = chain.clone();
    stop_chain.entries[0].jump_rule = JumpRule::Stop;
    assert!(expand_chain(&stop_chain, &snap.sections)?.stopped_early);
    let mut inf_chain = ArrangerChain::new(
        ChainId(31),
        "死循环".to_string(),
        vec![ChainEntry::new(ChainEntryId(1), SectionId(1), 1)],
    );
    inf_chain.max_expansion_steps = 8;
    inf_chain.entries[0].jump_rule = JumpRule::JumpToIndex(0);
    assert!(matches!(
        expand_chain(&inf_chain, &snap.sections),
        Err(ArrangerSpecError::ExpansionStepLimitExceeded(_, 8))
    ));
    Ok(())
}

#[test]
fn chain_diff_detects_reorder_and_repeat_changes() -> Result<(), ArrangerSpecError> {
    let snap = build_demo_snapshot()?;
    let base = snap
        .chains
        .get(&ChainId(10))
        .cloned()
        .ok_or(ArrangerSpecError::ChainNotFound(ChainId(10)))?;
    let mut cand = base.clone();
    cand.entries.swap(1, 2);
    cand.entries[3].repeat_count = 4;
    cand.entries
        .push(ChainEntry::new(ChainEntryId(99), SectionId(5), 1));
    cand.entries.remove(0);
    let diff = compare_chains(&base, &cand);
    assert_eq!(diff.added_entries, vec![ChainEntryId(99)]);
    assert_eq!(diff.removed_entries, vec![ChainEntryId(1)]);
    assert_eq!(diff.repeat_changed, vec![(ChainEntryId(4), 2, 4)]);
    assert!(diff.reordered);
    Ok(())
}

#[test]
fn crossfade_curves_and_window_clamping() -> Result<(), ArrangerSpecError> {
    assert!(verify_equal_power_continuity(256) < 1e-12);
    let (lo, li) = CrossfadeCurveKind::Linear.gain_pair(0.25);
    assert!((lo - 0.75).abs() < 1e-9 && (li - 0.25).abs() < 1e-9);
    let (so, si) = CrossfadeCurveKind::SCurve.gain_pair(0.5);
    assert!((so - 0.5).abs() < 1e-9 && (si - 0.5).abs() < 1e-9);
    let map = TimeMap::new_uniform(960, 48_000, 4, 4, 120.0)?;
    let w = plan_crossfade_window(&map, 3840, 20, 20, 50.0, CrossfadeCurveKind::EqualPower)?;
    assert!(w.clamped_by_neighbor && w.duration_ticks == 10);
    assert!(
        plan_crossfade_window(&map, 3840, 1000, 1000, 0.2, CrossfadeCurveKind::EqualPower).is_err()
    );
    Ok(())
}

#[test]
fn flatten_audio_tail_and_crossfade_seams() -> Result<(), ArrangerSpecError> {
    let mut snap = build_demo_snapshot()?;
    let bar = u64::from(DEFAULT_PPQ) * 4;
    snap.audio_clips.push(SourceAudioClip {
        clip_id: ClipId(1),
        track_id: TrackId(1),
        start_tick: bar,
        end_tick: bar * 9,
        muted: false,
    });
    let plan = flatten_arranger_chain(&snap, ChainId(10), &FlattenOptions::default())?;
    verify_non_destructive_invariant(&snap, &plan)?;
    assert!(plan.audio_clips.len() >= 4 && !plan.audio_seams.is_empty());
    let carry_plan = flatten_arranger_chain(
        &snap,
        ChainId(10),
        &FlattenOptions {
            audio_mode: AudioBoundaryMode::CarryTailIntoNext,
            ..FlattenOptions::default()
        },
    )?;
    assert!(carry_plan.audio_clips.iter().any(|c| c.is_carried_tail));
    Ok(())
}

#[test]
fn flatten_midi_sustain_notes_and_cc_carry() -> Result<(), ArrangerSpecError> {
    let mut snap = build_demo_snapshot()?;
    let bar = u64::from(DEFAULT_PPQ) * 4;
    snap.midi_notes.push(SourceMidiNote {
        track_id: TrackId(2),
        channel: 0,
        start_tick: bar * 5,
        end_tick: bar * 9,
    });
    snap.midi_cc_events.push(SourceMidiCcEvent {
        track_id: TrackId(2),
        channel: 0,
        controller: MIDI_CC_SUSTAIN,
        value: 127,
        tick: bar * 5,
    });
    let plan = flatten_arranger_chain(&snap, ChainId(10), &FlattenOptions::default())?;
    assert!(plan.midi_notes.iter().any(|n| n.truncated));
    assert!(plan.midi_notes.iter().any(|n| n.retriggered));
    assert!(
        plan.midi_seam_actions
            .iter()
            .any(|a| a.action_kind == MidiSeamActionKind::SustainPedalReleased)
    );
    let drop_plan = flatten_arranger_chain(
        &snap,
        ChainId(10),
        &FlattenOptions {
            midi_mode: MidiBoundaryMode::DropOverflow,
            ..FlattenOptions::default()
        },
    )?;
    assert!(
        drop_plan
            .midi_seam_actions
            .iter()
            .any(|a| a.action_kind == MidiSeamActionKind::DroppedOverflow)
    );
    Ok(())
}

#[test]
fn flatten_automation_and_meter_warnings() -> Result<(), ArrangerSpecError> {
    let mut snap = build_demo_snapshot()?;
    let bar = u64::from(DEFAULT_PPQ) * 4;
    snap.time_map.time_signatures.push(TimeSignatureEvent {
        tick: bar * 8,
        numerator: 3,
        denominator: 4,
    });
    snap.automation_lanes.push(AutomationLane {
        lane_id: AutomationLaneId(1),
        track_id: TrackId(1),
        min_value: 0.0,
        max_value: 1.0,
        default_value: 0.5,
        points: vec![
            AutomationPoint {
                point_id: AutomationPointId(1),
                tick: 0,
                value: 0.1,
                curve: AutomationCurveKind::Linear,
            },
            AutomationPoint {
                point_id: AutomationPointId(2),
                tick: bar * 8,
                value: 0.9,
                curve: AutomationCurveKind::SmoothStep,
            },
            AutomationPoint {
                point_id: AutomationPointId(3),
                tick: bar * 12,
                value: 0.3,
                curve: AutomationCurveKind::Step,
            },
        ],
    });
    let plan = flatten_arranger_chain(&snap, ChainId(10), &FlattenOptions::default())?;
    assert!(plan.automation_points.iter().any(|p| p.is_boundary_anchor));
    assert!(plan.warnings.iter().any(|w| w.code == "ARR_METER_CHANGE"));
    assert!(plan.meter_events.len() >= 2);
    Ok(())
}

#[test]
fn compiled_schedule_binary_search_and_determinism() -> Result<(), ArrangerSpecError> {
    let snap = build_demo_snapshot()?;
    let plan_a = flatten_arranger_chain(&snap, ChainId(10), &FlattenOptions::default())?;
    let plan_b = flatten_arranger_chain(&snap, ChainId(10), &FlattenOptions::default())?;
    assert_eq!(plan_a.plan_digest_fnv1a64, plan_b.plan_digest_fnv1a64);
    let schedule = CompiledArrangerSchedule::compile_from_plan(&plan_a);
    assert_eq!(schedule.span_count(), plan_a.segment_mappings.len());
    assert_eq!(schedule.total_ticks(), plan_a.total_ticks);
    assert_eq!(schedule.total_frames(), plan_a.total_frames);
    assert_eq!(schedule.source_tick_for_target_tick(960), Some(960));
    assert!(schedule.lookup_tick(plan_a.total_ticks).is_none());
    assert!(schedule.lookup_frame(0).is_some());
    assert!(schedule.lookup_frame(plan_a.total_frames).is_none());
    Ok(())
}

#[test]
fn muted_tracks_and_locked_sections() -> Result<(), ArrangerSpecError> {
    let mut snap = build_demo_snapshot()?;
    let bar = u64::from(DEFAULT_PPQ) * 4;
    snap.muted_tracks.insert(TrackId(1));
    snap.audio_clips.push(SourceAudioClip {
        clip_id: ClipId(55),
        track_id: TrackId(1),
        start_tick: 0,
        end_tick: bar * 2,
        muted: false,
    });
    assert!(
        flatten_arranger_chain(&snap, ChainId(20), &FlattenOptions::default())?
            .audio_clips
            .is_empty()
    );
    let inc = flatten_arranger_chain(
        &snap,
        ChainId(20),
        &FlattenOptions {
            include_muted_tracks: true,
            ..FlattenOptions::default()
        },
    )?;
    assert_eq!(inc.audio_clips.len(), 1);
    let mut sections = BTreeMap::new();
    let mut s1 = ArrangerSection::new(
        SectionId(1),
        "锁定".to_string(),
        SectionRole::Intro,
        0,
        6000,
    )?;
    s1.locked = true;
    sections.insert(SectionId(1), s1);
    sections.insert(
        SectionId(2),
        ArrangerSection::new(
            SectionId(2),
            "后续".to_string(),
            SectionRole::Verse,
            3840,
            7680,
        )?,
    );
    assert!(
        split_section_at_tick(
            &mut sections,
            SectionId(1),
            SectionId(3),
            "切".to_string(),
            2000
        )
        .is_err()
    );
    assert!(merge_adjacent_sections(&mut sections, SectionId(1), SectionId(2)).is_err());
    let map = TimeMap::new_uniform(960, 48_000, 4, 4, 120.0)?;
    assert!(
        align_section_boundaries(
            &mut sections,
            &map,
            BoundaryAlignMode::Bar,
            OverlapResolution::TrimOutgoing
        )
        .is_err()
    );
    Ok(())
}
