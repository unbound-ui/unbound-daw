use super::*;

fn sample_chorus() -> Result<SectionTemplate, ScratchpadCloneError> {
    let mut clips = BTreeMap::new();
    clips.insert(
        "clip-vox".to_string(),
        ClipSnapshot {
            clip_id: "clip-vox".to_string(),
            track_id: "track-vox".to_string(),
            range: TickRange::new(1920, 3840)?,
            gain_db: -3.0,
            muted: false,
            pitch_semitones: 0,
            version: 1,
        },
    );
    clips.insert(
        "clip-pad".to_string(),
        ClipSnapshot {
            clip_id: "clip-pad".to_string(),
            track_id: "track-pad".to_string(),
            range: TickRange::new(1920, 3840)?,
            gain_db: -6.0,
            muted: true,
            pitch_semitones: 0,
            version: 1,
        },
    );

    let mut automation_lanes = BTreeMap::new();
    automation_lanes.insert(
        "lane-vol".to_string(),
        AutomationLaneSnapshot {
            lane_id: "lane-vol".to_string(),
            track_id: "track-vox".to_string(),
            parameter_name: "volume".to_string(),
            points: vec![
                AutomationPoint {
                    tick_offset: 0,
                    value: 0.75,
                },
                AutomationPoint {
                    tick_offset: 1920,
                    value: 0.9,
                },
            ],
        },
    );

    let mut markers = BTreeSet::new();
    markers.insert(0);
    markers.insert(960);

    Ok(SectionTemplate {
        section_id: "sec-chorus".to_string(),
        title: "副歌 A".to_string(),
        range: TickRange::new(1920, 3840)?,
        clips,
        automation_lanes,
        tempo_bpm: 120.0,
        time_sig_num: 4,
        time_sig_den: 4,
        markers,
        revision: 1,
    })
}

fn sample_outro() -> Result<SectionTemplate, ScratchpadCloneError> {
    let mut clips = BTreeMap::new();
    clips.insert(
        "clip-outro".to_string(),
        ClipSnapshot {
            clip_id: "clip-outro".to_string(),
            track_id: "track-vox".to_string(),
            range: TickRange::new(3840, 5760)?,
            gain_db: -4.0,
            muted: false,
            pitch_semitones: 0,
            version: 1,
        },
    );
    Ok(SectionTemplate {
        section_id: "sec-outro".to_string(),
        title: "尾声".to_string(),
        range: TickRange::new(3840, 5760)?,
        clips,
        automation_lanes: BTreeMap::new(),
        tempo_bpm: 120.0,
        time_sig_num: 4,
        time_sig_den: 4,
        markers: BTreeSet::new(),
        revision: 1,
    })
}

#[test]
fn clone_deep_copy_and_filter_tracks() -> Result<(), ScratchpadCloneError> {
    let mut ws = ScratchpadWorkspace::new(4);
    ws.register_main_section(sample_chorus()?)?;

    let mut options = CloneOptions::default();
    options.include_muted_clips = false;
    options.track_filter.insert("track-vox".to_string());
    options.crossfade_ticks = 120;

    let slot = ws.clone_section_to_scratchpad("sec-chorus", "pad-1", "副歌实验版", &options)?;
    assert_eq!(slot.clips.len(), 1);
    assert!(slot.clips.contains_key("clip-vox"));
    assert!(!slot.clips.contains_key("clip-pad"));
    assert_eq!(slot.automation_lanes.len(), 1);
    assert_eq!(slot.markers.len(), 2);
    assert_eq!(slot.status, ScratchpadStatus::Draft);
    assert_eq!(slot.crossfade_ticks, 120);
    assert_eq!(ws.scratchpad("pad-1").map(|s| s.revision), Some(1));
    Ok(())
}

#[test]
fn clone_tempo_scale_and_error_display_chinese() -> Result<(), ScratchpadCloneError> {
    let mut ws = ScratchpadWorkspace::new(2);
    ws.register_main_section(sample_chorus()?)?;

    let mut opts = CloneOptions::default();
    opts.mode = CloneMode::ClipsOnly;
    opts.tempo_scale = 2.0;
    opts.include_markers = false;
    opts.preserve_relative_offsets = false;

    let slot = ws.clone_section_to_scratchpad("sec-chorus", "pad-fast", "倍速草稿", &opts)?;
    assert_eq!(slot.range.len(), 960);
    assert_eq!(slot.range.start_tick, 0);
    assert!(slot.automation_lanes.is_empty());
    assert!(slot.markers.is_empty());

    let mut bad_opts = CloneOptions::default();
    bad_opts.crossfade_ticks = 1200;
    let err = ws.clone_section_to_scratchpad("sec-chorus", "pad-bad", "无效交叉", &bad_opts);
    assert_eq!(err, Err(ScratchpadCloneError::InvalidCrossfadeTicks));
    let msg = format!("{}", ScratchpadCloneError::InvalidCrossfadeTicks);
    assert!(msg.contains("交叉淡化"));
    Ok(())
}

#[test]
fn linked_mirror_sync_tracks_main_revision() -> Result<(), ScratchpadCloneError> {
    let mut ws = ScratchpadWorkspace::new(4);
    let mut chorus = sample_chorus()?;
    ws.register_main_section(chorus.clone())?;

    let mut opts = CloneOptions::default();
    opts.mode = CloneMode::LinkedMirror;
    ws.clone_section_to_scratchpad("sec-chorus", "pad-link", "镜像槽位", &opts)?;

    chorus.revision = 2;
    if let Some(clip) = chorus.clips.get_mut("clip-vox") {
        clip.gain_db = -1.5;
    }
    ws.register_main_section(chorus)?;

    let synced = ws.sync_linked_scratchpads("sec-chorus")?;
    assert_eq!(synced, 1);
    let slot = ws
        .scratchpad("pad-link")
        .ok_or_else(|| ScratchpadCloneError::ScratchpadNotFound("pad-link".to_string()))?;
    assert_eq!(slot.source_revision, 2);
    assert_eq!(slot.clips.get("clip-vox").map(|c| c.gain_db), Some(-1.5));
    Ok(())
}

#[test]
fn ab_audition_quantized_switch_and_stop() -> Result<(), ScratchpadCloneError> {
    let mut ws = ScratchpadWorkspace::new(4);
    let chorus = sample_chorus()?;
    ws.register_main_section(chorus.clone())?;
    ws.clone_section_to_scratchpad(
        "sec-chorus",
        "pad-ab",
        "AB 试听版",
        &CloneOptions::default(),
    )?;
    ws.modify_scratchpad_clip_gain("pad-ab", "clip-vox", -2.0)?;

    let pad = ws
        .scratchpad("pad-ab")
        .ok_or_else(|| ScratchpadCloneError::ScratchpadNotFound("pad-ab".to_string()))?;
    let match_db = recommend_loudness_match_db(&chorus, pad);
    assert!((match_db - 2.0).abs() < 1e-6);

    let session = ws.start_ab_audition(
        "sec-chorus",
        "pad-ab",
        AuditionSwitchPolicy::QuantizedBar(480),
        match_db,
        true,
    )?;
    assert_eq!(session.active_side, AuditionSide::MainA);
    assert!(ws.audition_session().is_some());

    let switched = ws.switch_ab_side(AuditionSide::ScratchpadB, 2100)?;
    assert_eq!(switched.active_side, AuditionSide::ScratchpadB);
    assert_eq!(switched.playhead_tick, 2400);
    assert_eq!(switched.switch_count, 1);

    ws.stop_ab_audition()?;
    assert!(ws.audition_session().is_none());
    assert_eq!(
        ws.scratchpad("pad-ab").map(|s| s.status),
        Some(ScratchpadStatus::ReadyToMerge)
    );
    Ok(())
}

#[test]
fn merge_conflict_abort_and_replace_with_undo() -> Result<(), ScratchpadCloneError> {
    let mut ws = ScratchpadWorkspace::new(4);
    ws.register_main_section(sample_chorus()?)?;
    ws.clone_section_to_scratchpad(
        "sec-chorus",
        "pad-merge",
        "待合入版本",
        &CloneOptions::default(),
    )?;
    ws.modify_scratchpad_clip_gain("pad-merge", "clip-vox", 1.5)?;

    let diff = ws.diff_scratchpad_vs_main("pad-merge", "sec-chorus")?;
    assert!(diff.modified_clips.contains("clip-vox"));
    assert!(diff.added_clips.is_empty());

    let abort_plan = ws.plan_merge(
        "pad-merge",
        "sec-chorus",
        MergeStrategy::ReplaceInPlace,
        ConflictResolution::AbortOnConflict,
        64,
    )?;
    assert_eq!(abort_plan.conflicts.len(), 1);
    assert_eq!(
        ws.commit_merge(&abort_plan),
        Err(ScratchpadCloneError::ConflictDetected(1))
    );

    let replace_plan = ws.plan_merge(
        "pad-merge",
        "sec-chorus",
        MergeStrategy::ReplaceInPlace,
        ConflictResolution::PreferScratchpad,
        64,
    )?;
    let receipt = ws.commit_merge(&replace_plan)?;
    assert_eq!(receipt.new_main_revision, 2);
    assert_eq!(ws.merge_history().len(), 1);
    assert_eq!(
        ws.main_section("sec-chorus")
            .and_then(|s| s.clips.get("clip-vox"))
            .map(|c| c.gain_db),
        Some(-1.5)
    );

    let restored = ws.undo_last_merge()?;
    assert_eq!(restored, "sec-chorus");
    assert_eq!(
        ws.main_section("sec-chorus")
            .and_then(|s| s.clips.get("clip-vox"))
            .map(|c| c.gain_db),
        Some(-3.0)
    );
    Ok(())
}

#[test]
fn ripple_insert_shifts_following_sections_and_undoes() -> Result<(), ScratchpadCloneError> {
    let mut ws = ScratchpadWorkspace::new(4);
    ws.register_main_section(sample_chorus()?)?;
    ws.register_main_section(sample_outro()?)?;
    ws.clone_section_to_scratchpad(
        "sec-chorus",
        "pad-ripple",
        "波纹插入版",
        &CloneOptions::default(),
    )?;

    let plan = ws.plan_merge(
        "pad-ripple",
        "sec-chorus",
        MergeStrategy::RippleInsert,
        ConflictResolution::PreferScratchpad,
        0,
    )?;
    assert_eq!(plan.ripple_shift_ticks, 1920);
    let receipt = ws.commit_merge(&plan)?;
    assert_eq!(receipt.ripple_shift_ticks, 1920);
    assert_eq!(
        ws.main_section("sec-outro").map(|s| s.range.start_tick),
        Some(5760)
    );

    ws.undo_last_merge()?;
    assert_eq!(
        ws.main_section("sec-outro").map(|s| s.range.start_tick),
        Some(3840)
    );
    Ok(())
}

#[test]
fn lock_guard_archive_and_capacity_limits() -> Result<(), ScratchpadCloneError> {
    let mut ws = ScratchpadWorkspace::new(1);
    ws.register_main_section(sample_chorus()?)?;
    ws.clone_section_to_scratchpad(
        "sec-chorus",
        "pad-only",
        "唯一槽位",
        &CloneOptions::default(),
    )?;

    let cap_err =
        ws.clone_section_to_scratchpad("sec-chorus", "pad-extra", "超限", &CloneOptions::default());
    assert_eq!(cap_err, Err(ScratchpadCloneError::CapacityExceeded(1)));

    ws.set_section_locked("sec-chorus", true)?;
    let lock_err = ws.plan_merge(
        "pad-only",
        "sec-chorus",
        MergeStrategy::LayerMerge,
        ConflictResolution::PreferMain,
        0,
    );
    assert_eq!(lock_err, Err(ScratchpadCloneError::LockedMainTimeline));

    ws.set_section_locked("sec-chorus", false)?;
    ws.start_ab_audition(
        "sec-chorus",
        "pad-only",
        AuditionSwitchPolicy::Immediate,
        0.0,
        false,
    )?;
    ws.archive_scratchpad("pad-only")?;
    assert_eq!(
        ws.scratchpad("pad-only").map(|s| s.status),
        Some(ScratchpadStatus::Archived)
    );
    assert!(ws.audition_session().is_none());
    Ok(())
}

#[test]
fn tick_range_helpers_and_revision_mismatch() -> Result<(), ScratchpadCloneError> {
    let a = TickRange::new(100, 300)?;
    let b = TickRange::new(200, 400)?;
    assert!(a.overlaps(b));
    assert!(!a.contains(b));
    assert_eq!(a.shifted_by(50).end_tick, 350);

    let mut ws = ScratchpadWorkspace::new(2);
    let mut chorus = sample_chorus()?;
    ws.register_main_section(chorus.clone())?;
    ws.clone_section_to_scratchpad(
        "sec-chorus",
        "pad-rev",
        "版本校验",
        &CloneOptions::default(),
    )?;
    let plan = ws.plan_merge(
        "pad-rev",
        "sec-chorus",
        MergeStrategy::LayerMerge,
        ConflictResolution::PreferScratchpad,
        0,
    )?;

    chorus.revision = 5;
    ws.register_main_section(chorus)?;
    assert_eq!(
        ws.commit_merge(&plan),
        Err(ScratchpadCloneError::RevisionMismatch {
            expected: 1,
            actual: 5
        })
    );
    Ok(())
}
