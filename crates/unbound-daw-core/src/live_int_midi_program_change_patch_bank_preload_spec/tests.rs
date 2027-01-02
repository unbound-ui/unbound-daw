use super::{
    MidiPatchMessage, MidiProgramAddress, PatchBankEntry, PatchPreloadError, PatchSlotState,
    PatchSwitchTiming, PreloadPolicy, ProgramChangePreloadManager, ZeroDropoutMode,
};

fn build_entry(
    slot_id: &str,
    song_id: &str,
    patch_name: &str,
    channel: u8,
    msb: u8,
    lsb: u8,
    program: u8,
    mem_mb: u32,
    tail_ms: u32,
    mode: ZeroDropoutMode,
    timing: PatchSwitchTiming,
) -> Result<PatchBankEntry, PatchPreloadError> {
    let addr = MidiProgramAddress::new(channel, msb, lsb, program)?;
    PatchBankEntry::new(
        slot_id.to_string(),
        song_id.to_string(),
        patch_name.to_string(),
        addr,
        mem_mb,
        400,
        tail_ms,
        mode,
        timing,
    )
}

#[test]
fn midi_address_validation_and_bank_index() -> Result<(), PatchPreloadError> {
    let addr = MidiProgramAddress::new(1, 3, 5, 42)?;
    assert_eq!(addr.bank_index(), (3u16 << 7) | 5u16);
    assert!(MidiProgramAddress::new(0, 0, 0, 0).is_err());
    assert!(MidiProgramAddress::new(17, 0, 0, 0).is_err());
    assert!(MidiProgramAddress::new(1, 128, 0, 0).is_err());
    assert!(MidiProgramAddress::new(1, 0, 128, 0).is_err());
    assert!(MidiProgramAddress::new(1, 0, 0, 128).is_err());
    Ok(())
}

#[test]
fn preload_lifecycle_and_ready_guard() -> Result<(), PatchPreloadError> {
    let mut mgr = ProgramChangePreloadManager::new(PreloadPolicy::commercial_default())?;
    mgr.register_patch(build_entry(
        "slot-a",
        "song-1",
        "大钢琴主音色",
        1,
        0,
        0,
        1,
        256,
        1800,
        ZeroDropoutMode::HoldSustainedVoices,
        PatchSwitchTiming::Immediate,
    )?)?;
    let blocked = mgr.plan_and_commit_switch("slot-a", 100, 120, 160, 200);
    assert!(matches!(blocked, Err(PatchPreloadError::SlotNotReady(_))));
    mgr.queue_preload("slot-a", 10)?;
    let mid = mgr.advance_preload("slot-a", 450, 20)?;
    assert_eq!(
        mid,
        PatchSlotState::Preloading {
            progress_permille: 450
        }
    );
    let ready = mgr.advance_preload("slot-a", 1000, 30)?;
    assert_eq!(ready, PatchSlotState::Ready);
    let plan = mgr.plan_and_commit_switch("slot-a", 100, 120, 160, 200)?;
    assert_eq!(plan.dropped_voices, 0);
    assert_eq!(plan.messages.len(), 3);
    assert_eq!(mgr.active_slot_id(), Some("slot-a"));
    Ok(())
}

#[test]
fn deduplicate_bank_select_cc_on_same_bank() -> Result<(), PatchPreloadError> {
    let mut mgr = ProgramChangePreloadManager::new(PreloadPolicy::commercial_default())?;
    mgr.register_patch(build_entry(
        "p1",
        "song-1",
        "温暖弦乐",
        2,
        10,
        2,
        5,
        128,
        1000,
        ZeroDropoutMode::CrossfadeTailMs { fade_ms: 20 },
        PatchSwitchTiming::NextBeat,
    )?)?;
    mgr.register_patch(build_entry(
        "p2",
        "song-1",
        "明亮铜管",
        2,
        10,
        2,
        8,
        128,
        1000,
        ZeroDropoutMode::CrossfadeTailMs { fade_ms: 20 },
        PatchSwitchTiming::NextBar,
    )?)?;
    mgr.queue_preload("p1", 1)?;
    mgr.advance_preload("p1", 1000, 2)?;
    mgr.queue_preload("p2", 3)?;
    mgr.advance_preload("p2", 1000, 4)?;

    let plan1 = mgr.plan_and_commit_switch("p1", 10, 50, 100, 200)?;
    assert_eq!(plan1.effective_tick, 50);
    assert_eq!(plan1.messages.len(), 3);

    let plan2 = mgr.plan_and_commit_switch("p2", 60, 80, 120, 240)?;
    assert_eq!(plan2.effective_tick, 120);
    assert_eq!(
        plan2.messages,
        vec![MidiPatchMessage::ProgramChange {
            channel: 2,
            program: 8
        }]
    );
    let telemetry = mgr.telemetry();
    assert_eq!(telemetry.deduplicated_cc_messages, 2);
    assert_eq!(telemetry.total_switches, 2);
    assert_eq!(telemetry.seamless_switches, 2);
    Ok(())
}

#[test]
fn drain_tail_preserves_voices_until_decay_complete() -> Result<(), PatchPreloadError> {
    let mut mgr = ProgramChangePreloadManager::new(PreloadPolicy::commercial_default())?;
    mgr.register_patch(build_entry(
        "s1",
        "song-1",
        "教堂混响风琴",
        1,
        1,
        0,
        19,
        300,
        1500,
        ZeroDropoutMode::HoldSustainedVoices,
        PatchSwitchTiming::Immediate,
    )?)?;
    mgr.register_patch(build_entry(
        "s2",
        "song-2",
        "模拟合成主音",
        1,
        2,
        0,
        80,
        200,
        800,
        ZeroDropoutMode::DualInstanceSwap,
        PatchSwitchTiming::EndOfSection,
    )?)?;
    mgr.queue_preload("s1", 1)?;
    mgr.advance_preload("s1", 1000, 2)?;
    mgr.queue_preload("s2", 3)?;
    mgr.advance_preload("s2", 1000, 4)?;
    mgr.plan_and_commit_switch("s1", 10, 10, 10, 10)?;
    mgr.update_active_voices("s1", 12)?;
    let plan = mgr.plan_and_commit_switch("s2", 50, 60, 70, 90)?;
    assert_eq!(plan.drain_tail_ms, 1500);
    assert_eq!(plan.crossfade_ms, 0);
    assert_eq!(
        mgr.slot("s1").map(|s| &s.state),
        Some(&PatchSlotState::Draining {
            remaining_tail_ms: 1500
        })
    );
    let done1 = mgr.tick_drain(1000, 1090);
    assert!(done1.is_empty());
    assert_eq!(
        mgr.slot("s1").map(|s| &s.state),
        Some(&PatchSlotState::Draining {
            remaining_tail_ms: 500
        })
    );
    let done2 = mgr.tick_drain(600, 1690);
    assert_eq!(done2, vec![String::from("s1")]);
    assert_eq!(
        mgr.slot("s1").map(|s| &s.state),
        Some(&PatchSlotState::Ready)
    );
    assert_eq!(mgr.slot("s1").map(|s| s.active_voice_count), Some(0));
    Ok(())
}

#[test]
fn lru_eviction_respects_pinned_and_budget() -> Result<(), PatchPreloadError> {
    let policy = PreloadPolicy {
        max_warm_slots: 3,
        max_memory_budget_mb: 500,
        lookahead_songs: 2,
        default_crossfade_ms: 10,
        default_drain_tail_ms: 1000,
        preload_timeout_ms: 5000,
        deduplicate_bank_select: true,
        require_ready_before_switch: true,
    };
    let mut mgr = ProgramChangePreloadManager::new(policy)?;
    mgr.register_patch(build_entry(
        "pinned",
        "song-1",
        "常驻钢琴",
        1,
        0,
        0,
        0,
        200,
        500,
        ZeroDropoutMode::HoldSustainedVoices,
        PatchSwitchTiming::Immediate,
    )?)?;
    mgr.register_patch(build_entry(
        "old",
        "song-2",
        "老音色",
        1,
        0,
        0,
        1,
        200,
        500,
        ZeroDropoutMode::HoldSustainedVoices,
        PatchSwitchTiming::Immediate,
    )?)?;
    mgr.register_patch(build_entry(
        "new",
        "song-3",
        "新音色",
        1,
        0,
        0,
        2,
        200,
        500,
        ZeroDropoutMode::HoldSustainedVoices,
        PatchSwitchTiming::Immediate,
    )?)?;
    mgr.set_pinned("pinned", true)?;
    mgr.queue_preload("pinned", 1)?;
    mgr.advance_preload("pinned", 1000, 2)?;
    mgr.queue_preload("old", 10)?;
    mgr.advance_preload("old", 1000, 11)?;
    mgr.queue_preload("new", 20)?;
    assert_eq!(
        mgr.slot("pinned").map(|s| &s.state),
        Some(&PatchSlotState::Ready)
    );
    assert_eq!(
        mgr.slot("old").map(|s| &s.state),
        Some(&PatchSlotState::Evicted)
    );
    assert_eq!(
        mgr.slot("new").map(|s| &s.state),
        Some(&PatchSlotState::Queued)
    );
    assert_eq!(mgr.telemetry().eviction_count, 1);
    Ok(())
}

#[test]
fn memory_budget_error_when_pinned_slots_cannot_evict() -> Result<(), PatchPreloadError> {
    let policy = PreloadPolicy {
        max_warm_slots: 4,
        max_memory_budget_mb: 300,
        lookahead_songs: 2,
        default_crossfade_ms: 10,
        default_drain_tail_ms: 500,
        preload_timeout_ms: 5000,
        deduplicate_bank_select: true,
        require_ready_before_switch: true,
    };
    let mut mgr = ProgramChangePreloadManager::new(policy)?;
    mgr.register_patch(build_entry(
        "a",
        "s1",
        "主音色",
        1,
        0,
        0,
        0,
        250,
        0,
        ZeroDropoutMode::HoldSustainedVoices,
        PatchSwitchTiming::Immediate,
    )?)?;
    mgr.register_patch(build_entry(
        "b",
        "s2",
        "大采样音色",
        1,
        0,
        0,
        1,
        150,
        0,
        ZeroDropoutMode::HoldSustainedVoices,
        PatchSwitchTiming::Immediate,
    )?)?;
    mgr.set_pinned("a", true)?;
    mgr.queue_preload("a", 1)?;
    let err = mgr.queue_preload("b", 2);
    assert!(matches!(
        err,
        Err(PatchPreloadError::MemoryBudgetExceeded {
            requested_mb: 150,
            available_mb: 50,
            budget_mb: 300
        })
    ));
    Ok(())
}

#[test]
fn lookahead_song_order_and_failure_handling() -> Result<(), PatchPreloadError> {
    let mut mgr = ProgramChangePreloadManager::new(PreloadPolicy::commercial_default())?;
    let songs = vec![
        String::from("s1"),
        String::from("s2"),
        String::from("s3"),
        String::from("s4"),
        String::from("s5"),
    ];
    for (idx, song) in songs.iter().enumerate() {
        let id = format!("slot-{}", idx + 1);
        mgr.register_patch(build_entry(
            &id,
            song,
            &format!("音色{}", idx + 1),
            1,
            0,
            0,
            idx as u8,
            100,
            500,
            ZeroDropoutMode::CrossfadeTailMs { fade_ms: 15 },
            PatchSwitchTiming::NextBar,
        )?)?;
    }
    let queued = mgr.preload_lookahead_song_order(&songs, 1, 50)?;
    assert_eq!(queued.len(), 3);
    assert_eq!(
        mgr.slot("slot-1").map(|s| &s.state),
        Some(&PatchSlotState::Empty)
    );
    assert_eq!(
        mgr.slot("slot-2").map(|s| &s.state),
        Some(&PatchSlotState::Queued)
    );
    assert_eq!(
        mgr.slot("slot-4").map(|s| &s.state),
        Some(&PatchSlotState::Queued)
    );
    assert_eq!(
        mgr.slot("slot-5").map(|s| &s.state),
        Some(&PatchSlotState::Empty)
    );

    mgr.mark_preload_failed("slot-3", 503, String::from("磁盘读取超时"), 80)?;
    assert_eq!(mgr.telemetry().failed_slots, 1);
    Ok(())
}

#[test]
fn snapshot_encode_decode_roundtrip() -> Result<(), PatchPreloadError> {
    let mut mgr = ProgramChangePreloadManager::new(PreloadPolicy::commercial_default())?;
    mgr.register_patch(build_entry(
        "k1",
        "song-a",
        "电钢琴经典",
        3,
        4,
        12,
        7,
        320,
        1200,
        ZeroDropoutMode::CrossfadeTailMs { fade_ms: 18 },
        PatchSwitchTiming::NextBar,
    )?)?;
    mgr.set_pinned("k1", true)?;
    let encoded = mgr.encode_snapshot_lines();
    let decoded = ProgramChangePreloadManager::decode_snapshot_lines(&encoded)?;
    assert_eq!(decoded.policy(), mgr.policy());
    let slot = decoded.slot("k1");
    assert!(slot.is_some());
    if let Some(entry) = slot {
        assert_eq!(entry.patch_name, "电钢琴经典");
        assert_eq!(entry.address, MidiProgramAddress::new(3, 4, 12, 7)?);
        assert!(entry.pinned);
    }
    Ok(())
}

#[test]
fn unregister_busy_slot_rejected_and_errors_are_chinese() -> Result<(), PatchPreloadError> {
    let mut mgr = ProgramChangePreloadManager::new(PreloadPolicy::commercial_default())?;
    mgr.register_patch(build_entry(
        "u1",
        "s1",
        "测试音色",
        1,
        0,
        0,
        1,
        64,
        0,
        ZeroDropoutMode::HoldSustainedVoices,
        PatchSwitchTiming::Immediate,
    )?)?;
    mgr.queue_preload("u1", 1)?;
    mgr.advance_preload("u1", 1000, 2)?;
    mgr.plan_and_commit_switch("u1", 3, 3, 3, 3)?;
    let busy_err = mgr.unregister_patch("u1");
    assert!(matches!(busy_err, Err(PatchPreloadError::SlotBusy(_))));
    if let Err(err) = busy_err {
        assert!(err.to_string().contains("尾音衰减中"));
    }
    Ok(())
}
