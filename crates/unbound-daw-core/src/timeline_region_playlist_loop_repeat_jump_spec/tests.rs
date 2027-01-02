use super::{
    FlattenPolicy, InfiniteHandling, JumpKind, JumpRule, JumpTarget, PlaylistEntry,
    PlaylistEntryId, PlaylistLoopMode, PlaylistSpecError, PlaylistTransportState, QuantizeBoundary,
    RegionId, RegionPlaylist, RegionSpec, RepeatMode, TimeSignature, flatten_playlist,
};

fn build_sample_playlist() -> Result<RegionPlaylist, PlaylistSpecError> {
    let mut playlist = RegionPlaylist::new(960, 120.0)?;
    let sig = TimeSignature::four_four();
    playlist.register_region(RegionSpec::new(RegionId(1), "前奏", 0, 3840, sig)?)?;
    playlist.register_region(
        RegionSpec::new(RegionId(2), "主歌", 3840, 11520, sig)?
            .with_tempo_bpm(120.0)?
            .with_color_tag("蓝色"),
    )?;
    playlist.register_region(RegionSpec::new(RegionId(3), "副歌", 11520, 19200, sig)?)?;

    playlist.push_entry(PlaylistEntry::new(
        PlaylistEntryId(101),
        RegionId(1),
        "开场前奏",
        RepeatMode::Count(1),
    )?)?;
    playlist.push_entry(PlaylistEntry::new(
        PlaylistEntryId(102),
        RegionId(2),
        "第一段主歌",
        RepeatMode::Count(2),
    )?)?;
    playlist.push_entry(PlaylistEntry::new(
        PlaylistEntryId(103),
        RegionId(3),
        "第一段副歌",
        RepeatMode::Count(1),
    )?)?;
    Ok(playlist)
}

#[test]
fn region_and_entry_crud_lifecycle() -> Result<(), PlaylistSpecError> {
    let mut playlist = build_sample_playlist()?;
    assert_eq!(playlist.regions().len(), 3);
    assert_eq!(playlist.entries().len(), 3);

    let err_in_use = playlist.remove_region(RegionId(2));
    assert!(matches!(
        err_in_use,
        Err(PlaylistSpecError::RegionInUse {
            region_id: RegionId(2),
            reference_count: 1
        })
    ));

    playlist.register_region(RegionSpec::new(
        RegionId(4),
        "尾奏",
        19200,
        23040,
        TimeSignature::new(3, 4)?,
    )?)?;
    assert!(playlist.unreferenced_region_ids().contains(&RegionId(4)));

    let dup_idx = playlist.duplicate_entry(
        PlaylistEntryId(103),
        PlaylistEntryId(104),
        Some("重复副歌".to_string()),
    )?;
    assert_eq!(dup_idx, 3);
    playlist.move_entry(PlaylistEntryId(104), 1)?;
    assert_eq!(playlist.entries()[1].id, PlaylistEntryId(104));

    playlist.set_entry_enabled(PlaylistEntryId(104), false)?;
    assert!(!playlist.entries()[1].enabled);

    playlist.remove_entry(PlaylistEntryId(104))?;
    assert_eq!(playlist.entries().len(), 3);

    let removed = playlist.remove_region(RegionId(4))?;
    assert_eq!(removed.id, RegionId(4));
    assert!(playlist.unreferenced_region_ids().is_empty());
    Ok(())
}

#[test]
fn validation_errors_use_simplified_chinese() {
    let bad_ppq = RegionPlaylist::new(0, 120.0);
    assert!(bad_ppq.is_err());
    if let Err(err) = bad_ppq {
        assert!(err.to_string().contains("PPQ"));
    }

    let bad_tempo = RegionPlaylist::new(960, 5.0);
    assert!(bad_tempo.is_err());
    if let Err(err) = bad_tempo {
        assert!(err.to_string().contains("速度值"));
    }

    let bad_sig = TimeSignature::new(4, 3);
    assert!(bad_sig.is_err());
    if let Err(err) = bad_sig {
        assert!(err.to_string().contains("拍号"));
    }

    let bad_repeat = PlaylistEntry::new(
        PlaylistEntryId(1),
        RegionId(1),
        "空循环",
        RepeatMode::Count(0),
    );
    assert!(bad_repeat.is_err());
    if let Err(err) = bad_repeat {
        assert!(err.to_string().contains("重复次数"));
    }

    let bad_range = RegionSpec::new(RegionId(1), "倒置", 1000, 1000, TimeSignature::four_four());
    assert!(bad_range.is_err());
    if let Err(err) = bad_range {
        assert!(err.to_string().contains("起止范围"));
    }

    let bad_subdiv = QuantizeBoundary::Subdivision { divisor: 0 }.validate();
    assert!(bad_subdiv.is_err());
    if let Err(err) = bad_subdiv {
        assert!(err.to_string().contains("量化细分除数"));
    }
}

#[test]
fn locked_region_rejects_mutation_and_removal() -> Result<(), PlaylistSpecError> {
    let mut playlist = RegionPlaylist::new(960, 120.0)?;
    let locked = RegionSpec::new(
        RegionId(10),
        "锁定母带",
        0,
        7680,
        TimeSignature::four_four(),
    )?
    .with_locked(true);
    playlist.register_region(locked)?;

    let modify_err = playlist.update_region(
        RegionSpec::new(
            RegionId(10),
            "尝试改名",
            0,
            7680,
            TimeSignature::four_four(),
        )?
        .with_locked(true),
    );
    assert!(matches!(
        modify_err,
        Err(PlaylistSpecError::RegionLocked {
            region_id: RegionId(10)
        })
    ));

    let remove_err = playlist.remove_region(RegionId(10));
    assert!(matches!(
        remove_err,
        Err(PlaylistSpecError::RegionLocked {
            region_id: RegionId(10)
        })
    ));

    playlist.update_region(
        RegionSpec::new(
            RegionId(10),
            "解锁母带",
            0,
            7680,
            TimeSignature::four_four(),
        )?
        .with_locked(false),
    )?;
    let removed = playlist.remove_region(RegionId(10))?;
    assert_eq!(removed.name, "解锁母带");
    Ok(())
}

#[test]
fn quantized_boundary_calculations_are_exact() -> Result<(), PlaylistSpecError> {
    let sig = TimeSignature::four_four();
    let ppq = 960;
    let duration = 15_360;

    assert_eq!(
        QuantizeBoundary::Immediate.compute_trigger_tick(123, duration, ppq, sig)?,
        123
    );
    assert_eq!(
        QuantizeBoundary::Beat.compute_trigger_tick(123, duration, ppq, sig)?,
        960
    );
    assert_eq!(
        QuantizeBoundary::Beat.compute_trigger_tick(960, duration, ppq, sig)?,
        960
    );
    assert_eq!(
        QuantizeBoundary::Bar.compute_trigger_tick(1000, duration, ppq, sig)?,
        3840
    );
    assert_eq!(
        QuantizeBoundary::RegionEnd.compute_trigger_tick(1000, duration, ppq, sig)?,
        15_360
    );
    assert_eq!(
        QuantizeBoundary::Subdivision { divisor: 4 }
            .compute_trigger_tick(100, duration, ppq, sig)?,
        240
    );
    Ok(())
}

#[test]
fn transport_handles_repeats_and_quantized_manual_jump() -> Result<(), PlaylistSpecError> {
    let playlist = build_sample_playlist()?;
    let mut transport = PlaylistTransportState::new(&playlist)?;

    let first = transport.advance(&playlist, 500, 16)?;
    assert_eq!(first.advanced_ticks, 500);
    assert_eq!(transport.current_entry_index, Some(0));
    assert_eq!(transport.offset_in_region, 500);

    let plan = transport.schedule_jump(
        &playlist,
        JumpTarget::EntryId(PlaylistEntryId(103)),
        QuantizeBoundary::Beat,
        120,
        64,
    )?;
    assert_eq!(plan.trigger_offset_in_region, 960);
    assert_eq!(plan.target_entry_id, Some(PlaylistEntryId(103)));
    assert_eq!(plan.crossfade_ticks, 64);

    let jumped = transport.advance(&playlist, 1000, 16)?;
    assert_eq!(jumped.advanced_ticks, 1000);
    assert_eq!(jumped.jumps.len(), 1);
    assert_eq!(jumped.jumps[0].kind, JumpKind::ManualQuantized);
    assert_eq!(jumped.jumps[0].from_entry_id, PlaylistEntryId(101));
    assert_eq!(jumped.jumps[0].to_entry_id, Some(PlaylistEntryId(103)));
    assert_eq!(jumped.jumps[0].crossfade_ticks, 64);
    assert_eq!(transport.current_entry_index, Some(2));
    assert_eq!(transport.offset_in_region, 540);

    let finish = transport.advance(&playlist, 10_000, 16)?;
    assert!(finish.stopped);
    assert_eq!(finish.advanced_ticks, 7140);
    Ok(())
}

#[test]
fn transport_executes_repeat_iterations_and_playlist_loop() -> Result<(), PlaylistSpecError> {
    let mut playlist = build_sample_playlist()?;
    playlist.set_loop_mode(PlaylistLoopMode::RepeatAll(2))?;
    let mut transport = PlaylistTransportState::new(&playlist)?;

    let report = transport.advance(&playlist, 60_000, 64)?;
    assert!(report.stopped);
    assert_eq!(report.advanced_ticks, 53_760);
    assert!(
        report
            .jumps
            .iter()
            .any(|j| j.kind == JumpKind::RepeatIteration)
    );
    assert!(
        report
            .jumps
            .iter()
            .any(|j| j.kind == JumpKind::PlaylistLoopWrap)
    );
    assert_eq!(transport.playlist_pass, 2);
    Ok(())
}

#[test]
fn flatten_linear_timeline_and_coordinate_mapping() -> Result<(), PlaylistSpecError> {
    let playlist = build_sample_playlist()?;
    let policy = FlattenPolicy {
        crossfade_ticks: 120,
        ..FlattenPolicy::default()
    };
    let linear = flatten_playlist(&playlist, &policy)?;

    assert_eq!(linear.segments.len(), 4);
    assert_eq!(linear.total_duration_ticks, 26_880);
    assert!(!linear.truncated_by_cap);
    assert_eq!(linear.region_usage_counts.get(&RegionId(2)), Some(&2));
    assert_eq!(
        linear.entry_usage_counts.get(&PlaylistEntryId(102)),
        Some(&2)
    );
    assert_eq!(linear.segments[0].crossfade_in_ticks, 0);
    assert_eq!(linear.segments[1].crossfade_in_ticks, 120);
    assert_eq!(
        linear.segments[2].jump_from_prev,
        Some(JumpKind::RepeatIteration)
    );

    let pos = linear.map_linear_to_source(12_000);
    assert!(pos.is_some());
    if let Some(p) = pos {
        assert_eq!(p.region_id, RegionId(2));
        assert_eq!(p.repeat_iteration, 2);
        assert_eq!(p.source_tick, 4320);
    }

    let back = linear.map_source_to_linear(RegionId(2), 4320);
    assert_eq!(back, vec![4320, 12_000]);

    let seconds = linear.total_duration_seconds();
    assert!((seconds - 14.0).abs() < 1e-6);

    let fp1 = linear.checksum_fingerprint();
    let fp2 = flatten_playlist(&playlist, &policy)?.checksum_fingerprint();
    assert_eq!(fp1, fp2);
    assert!(fp1.starts_with("rpl-v1:"));
    Ok(())
}

#[test]
fn flatten_infinite_loop_modes_and_caps() -> Result<(), PlaylistSpecError> {
    let mut playlist = build_sample_playlist()?;
    playlist.set_entry_repeat_mode(PlaylistEntryId(102), RepeatMode::Infinite)?;

    let err_policy = FlattenPolicy {
        infinite_handling: InfiniteHandling::Error,
        ..FlattenPolicy::default()
    };
    assert!(matches!(
        flatten_playlist(&playlist, &err_policy),
        Err(PlaylistSpecError::InfiniteLoopCannotFlatten {
            entry_id: PlaylistEntryId(102)
        })
    ));

    let expand_policy = FlattenPolicy {
        infinite_handling: InfiniteHandling::ExpandTimes(3),
        ..FlattenPolicy::default()
    };
    let expanded = flatten_playlist(&playlist, &expand_policy)?;
    assert_eq!(expanded.segments.len(), 5);
    assert_eq!(expanded.region_usage_counts.get(&RegionId(2)), Some(&3));

    let skip_policy = FlattenPolicy {
        infinite_handling: InfiniteHandling::Skip,
        ..FlattenPolicy::default()
    };
    let skipped = flatten_playlist(&playlist, &skip_policy)?;
    assert_eq!(skipped.segments.len(), 2);
    assert!(!skipped.region_usage_counts.contains_key(&RegionId(2)));

    let cap_policy = FlattenPolicy {
        infinite_handling: InfiniteHandling::ExpandTimes(10),
        max_segments: 4,
        ..FlattenPolicy::default()
    };
    let capped = flatten_playlist(&playlist, &cap_policy)?;
    assert_eq!(capped.segments.len(), 4);
    assert!(capped.truncated_by_cap);
    Ok(())
}

#[test]
fn auto_jump_rules_and_cycle_guard() -> Result<(), PlaylistSpecError> {
    let mut playlist = RegionPlaylist::new(960, 120.0)?;
    let sig = TimeSignature::four_four();
    playlist.register_region(RegionSpec::new(RegionId(1), "A段", 0, 1920, sig)?)?;
    playlist.register_region(RegionSpec::new(RegionId(2), "B段", 1920, 3840, sig)?)?;
    playlist.push_entry(
        PlaylistEntry::new(PlaylistEntryId(1), RegionId(1), "A", RepeatMode::Count(1))?
            .with_jump_rule(JumpRule::JumpTo(JumpTarget::EntryId(PlaylistEntryId(2)))),
    )?;
    playlist.push_entry(
        PlaylistEntry::new(PlaylistEntryId(2), RegionId(2), "B", RepeatMode::Count(1))?
            .with_jump_rule(JumpRule::StopAfter),
    )?;

    let linear = flatten_playlist(&playlist, &FlattenPolicy::default())?;
    assert_eq!(linear.segments.len(), 2);
    assert_eq!(linear.segments[1].jump_from_prev, Some(JumpKind::AutoRule));

    playlist.set_entry_jump_rule(
        PlaylistEntryId(2),
        JumpRule::JumpTo(JumpTarget::EntryId(PlaylistEntryId(1))),
    )?;
    let capped = flatten_playlist(
        &playlist,
        &FlattenPolicy {
            max_segments: 5,
            ..FlattenPolicy::default()
        },
    )?;
    assert_eq!(capped.segments.len(), 5);
    assert!(capped.truncated_by_cap);

    let mut transport = PlaylistTransportState::new(&playlist)?;
    let guard_err = transport.advance(&playlist, 2000, 0);
    assert!(matches!(
        guard_err,
        Err(PlaylistSpecError::InvalidJumpGuard {
            max_consecutive_jumps: 0
        })
    ));

    let pending_cancel =
        transport.schedule_jump(&playlist, JumpTarget::Stop, QuantizeBoundary::Bar, 0, 0)?;
    assert_eq!(pending_cancel.target_entry_id, None);
    assert!(transport.cancel_pending_jump().is_some());
    assert!(transport.pending_jump.is_none());
    Ok(())
}
