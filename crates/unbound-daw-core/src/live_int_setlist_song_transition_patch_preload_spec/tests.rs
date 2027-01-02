use super::*;

fn sample_spec(
    id: u64,
    name: &str,
    size_bytes: u64,
    checksum: u64,
) -> TransitionResult<SampleAssetSpec> {
    SampleAssetSpec::new(SampleId(id), name, size_bytes, checksum)
}

fn patch_spec(
    id: u64,
    name: &str,
    dsp_bytes: u64,
    warmup_steps: u32,
    samples: &[u64],
) -> TransitionResult<PatchSpec> {
    let mut spec = PatchSpec::new(PatchId(id), name, dsp_bytes, warmup_steps)?;
    for &sid in samples {
        spec.required_samples.insert(SampleId(sid));
    }
    Ok(spec)
}

fn build_demo_preload() -> TransitionResult<PreloadEngine> {
    let budget = MemoryBudget::new(16 * 1024 * 1024, 10 * 1024 * 1024, 2 * 1024 * 1024, 2)?;
    let mut engine = PreloadEngine::new(budget, 2);
    engine.register_sample(sample_spec(1, "钢琴主采样", 2 * 1024 * 1024, 0x1111)?)?;
    engine.register_sample(sample_spec(2, "铺底合成采样", 2 * 1024 * 1024, 0x2222)?)?;
    engine.register_sample(sample_spec(3, "吉他失真采样", 2 * 1024 * 1024, 0x3333)?)?;
    engine.register_sample(sample_spec(4, "安可弦乐采样", 2 * 1024 * 1024, 0x4444)?)?;
    engine.register_sample(sample_spec(5, "兜底电钢采样", 1024 * 1024, 0x5555)?)?;

    engine.register_patch(patch_spec(10, "开场大钢琴", 512 * 1024, 2, &[1])?)?;
    engine.register_patch(patch_spec(20, "迷幻铺底", 512 * 1024, 2, &[2])?)?;
    engine.register_patch(patch_spec(30, "重型主音吉他", 512 * 1024, 3, &[3])?)?;
    engine.register_patch(patch_spec(40, "终章弦乐合奏", 512 * 1024, 2, &[4])?)?;
    let mut fallback = patch_spec(99, "安全兜底电钢", 256 * 1024, 1, &[5])?;
    fallback.pinned = true;
    engine.register_patch(fallback)?;
    Ok(engine)
}

fn build_demo_setlist() -> TransitionResult<SetlistCatalog> {
    let mut setlist = SetlistCatalog::new(SetlistId(1), "巡演上海站")?;
    setlist.set_fallback_patch(PatchId(99))?;

    let mut s1 = SongEntry::new(SongId(101), "序曲：星海", 120.0, PatchId(10))?;
    s1.sample_ids.insert(SampleId(1));
    s1.transition_mode = TransitionMode::PatchRemain;
    s1.tail_profile.reverb_tail_ms = 2_400;
    s1.tail_profile.delay_tail_ms = 1_200;
    s1.add_section(SongSection::new(0, "前奏", 1, 8, PatchId(10))?)?;

    let mut s2 = SongEntry::new(SongId(102), "霓虹慢步", 96.0, PatchId(20))?;
    s2.sample_ids.insert(SampleId(2));
    s2.transition_mode = TransitionMode::Crossfade;
    s2.crossfade_ms = 350;

    let mut s3 = SongEntry::new(SongId(103), "破晓风暴", 140.0, PatchId(30))?;
    s3.sample_ids.insert(SampleId(3));
    s3.transition_mode = TransitionMode::PatchRemain;
    s3.tail_profile.reverb_tail_ms = 3_000;

    let mut s4 = SongEntry::new(SongId(104), "安可：晚风", 82.0, PatchId(40))?;
    s4.sample_ids.insert(SampleId(4));
    s4.is_encore = true;
    s4.transition_mode = TransitionMode::ImmediateCut;

    setlist.push_song(s1)?;
    setlist.push_song(s2)?;
    setlist.push_song(s3)?;
    setlist.push_song(s4)?;
    Ok(setlist)
}

fn build_demo_pedals() -> TransitionResult<PedalGuard> {
    let mut guard = PedalGuard::new(300);
    guard.register_pedal(PedalConfig::standard(PedalId(1), PedalRole::NextSong)?)?;
    guard.register_pedal(PedalConfig::standard(PedalId(2), PedalRole::PrevSong)?)?;
    guard.register_pedal(PedalConfig::standard(PedalId(3), PedalRole::EmergencySkip)?)?;
    guard.register_pedal(PedalConfig::standard(PedalId(4), PedalRole::PanicTailKill)?)?;
    guard.register_pedal(PedalConfig::standard(PedalId(5), PedalRole::ConfirmJump)?)?;
    guard.register_pedal(PedalConfig::standard(PedalId(6), PedalRole::CancelPending)?)?;
    Ok(guard)
}

fn build_demo_coordinator(now_ms: u64) -> TransitionResult<TransitionCoordinator> {
    let config = CoordinatorConfig::default_live();
    let setlist = build_demo_setlist()?;
    let preload = build_demo_preload()?;
    let tails = TailRemainEngine::new(4, 150)?;
    let pedals = build_demo_pedals()?;
    TransitionCoordinator::bootstrap(config, setlist, preload, tails, pedals, now_ms)
}

#[test]
fn identifier_and_basic_validators_work() -> TransitionResult<()> {
    assert!(SetlistId(0).validate().is_err());
    assert!(SongId(0).validate().is_err());
    assert!(PatchId(0).validate().is_err());
    assert!(SampleId(0).validate().is_err());
    assert!(BusId(0).validate().is_err());
    assert!(PedalId(0).validate().is_err());

    assert_eq!(SetlistId(7).validate()?.0, 7);
    assert_eq!(validate_non_empty_name("  主歌  ", "段落")?, "主歌");
    assert!(validate_non_empty_name("   ", "段落").is_err());
    assert!(validate_unit_ratio(-0.1, "增益").is_err());
    assert!(validate_unit_ratio(1.2, "增益").is_err());
    assert!(validate_tempo_bpm(15.0).is_err());
    assert!(validate_tempo_bpm(450.0).is_err());
    assert_eq!(validate_sample_rate(48_000)?, 48_000);
    assert!(validate_sample_rate(12_345).is_err());

    assert_eq!(compute_ms_to_frames(1_000, 48_000), 48_000);
    assert!(db_to_linear(-120.0) == 0.0);
    assert!((linear_to_db(1.0) - 0.0).abs() < 1e-4);
    assert!(!TransitionError::fatal(TransitionErrorCode::EmptyName, "空").recoverable);
    assert!(TransitionError::recoverable(TransitionErrorCode::SlotBusy, "忙").recoverable);
    let err_text = TransitionError::fatal(TransitionErrorCode::SongNotFound, "缺失").to_string();
    assert!(err_text.contains("未找到指定曲目"));
    Ok(())
}

#[test]
fn decay_curves_and_tail_profile_behave_monotonically() -> TransitionResult<()> {
    let profile = TailProfile::default_live();
    profile.validate()?;
    assert_eq!(profile.effective_duration_ms(), 2_800);

    for curve in [
        DecayCurve::Linear,
        DecayCurve::Exponential,
        DecayCurve::Logarithmic,
        DecayCurve::SmoothStep,
    ] {
        let start = curve.evaluate(0.0);
        let mid = curve.evaluate(0.5);
        let end = curve.evaluate(1.0);
        assert!(start >= mid && mid >= end);
        assert!((start - 1.0).abs() < 1e-6);
        assert!(end.abs() < 1e-6);
    }

    let mut bad = profile;
    bad.floor_db = -3.0;
    assert!(bad.validate().is_err());
    Ok(())
}

#[test]
fn setlist_crud_move_and_lookahead_work() -> TransitionResult<()> {
    let mut setlist = build_demo_setlist()?;
    assert_eq!(setlist.len(), 4);
    assert!(!setlist.is_empty());
    assert_eq!(setlist.index_of(SongId(102)), Some(1));
    assert_eq!(setlist.order().len(), 4);

    let ahead = setlist.lookahead_songs(0, 2);
    assert_eq!(ahead.len(), 2);
    assert_eq!(ahead[0].id, SongId(102));
    assert_eq!(ahead[1].id, SongId(103));
    assert!(setlist.prev_song_before(0).is_none());
    assert_eq!(setlist.prev_song_before(2).map(|s| s.id), Some(SongId(102)));

    let dup = SongEntry::new(SongId(101), "重复曲目", 120.0, PatchId(10))?;
    assert!(setlist.push_song(dup).is_err());

    let extra = SongEntry::new(SongId(105), "加演曲目", 128.0, PatchId(20))?;
    setlist.insert_song_at(1, extra)?;
    assert_eq!(setlist.song_at(1).map(|s| s.id), Some(SongId(105)));
    assert_eq!(setlist.len(), 5);

    setlist.move_song(SongId(105), 4)?;
    assert_eq!(setlist.song_at(4).map(|s| s.id), Some(SongId(105)));

    let removed = setlist.remove_song(SongId(105))?;
    assert_eq!(removed.id, SongId(105));
    assert_eq!(setlist.len(), 4);

    if let Some(song) = setlist.song(SongId(101)) {
        assert_eq!(song.beat_duration_ms(), 500);
        assert_eq!(song.bar_duration_ms(), 2_000);
        assert!(song.all_patch_ids().contains(&PatchId(10)));
    }
    Ok(())
}

#[test]
fn preload_engine_loads_verifies_checksum_and_retries() -> TransitionResult<()> {
    let mut engine = build_demo_preload()?;
    engine.verify_sample_checksum(SampleId(1), 0x1111)?;
    let bad_cs = engine.verify_sample_checksum(SampleId(1), 0x9999);
    assert!(bad_cs.is_err());

    let st = engine.request_preload(PatchId(10), PreloadPriority::NextSong, 100)?;
    assert_eq!(st, PreloadSlotState::Queued);
    assert_eq!(engine.queue_len(), 1);
    assert!(!engine.is_patch_ready(PatchId(10)));

    let _ = engine.advance_loads(512 * 1024, 1, 200);
    if let Some(slot) = engine.slot(PatchId(10)) {
        assert!(slot.progress_percent() > 0 && slot.progress_percent() < 100);
    }

    let retry_st = engine.report_load_failure(PatchId(10), "磁盘瞬时抖动", 300)?;
    assert_eq!(retry_st, PreloadSlotState::Queued);
    assert_eq!(engine.stats().retries_triggered, 1);

    let mut done = Vec::new();
    for step in 1..=6u64 {
        done.extend(engine.advance_loads(1024 * 1024, 2, 300 + step * 50));
    }
    assert!(done.contains(&PatchId(10)));
    assert!(engine.is_patch_ready(PatchId(10)));
    assert_eq!(engine.ready_patch_ids().len(), 1);

    let hit = engine.request_preload(PatchId(10), PreloadPriority::CriticalActive, 700)?;
    assert_eq!(hit, PreloadSlotState::Ready);
    assert_eq!(engine.stats().cache_hits, 1);

    let prev = engine.mark_active(PatchId(10), 800)?;
    assert_eq!(prev, None);
    assert_eq!(
        engine.slot(PatchId(10)).map(|s| s.state),
        Some(PreloadSlotState::Active)
    );
    Ok(())
}

#[test]
fn preload_engine_lru_eviction_protects_pinned_and_active() -> TransitionResult<()> {
    let budget = MemoryBudget::new(3 * 1024 * 1024, 2 * 1024 * 1024, 512 * 1024, 2)?;
    let mut engine = PreloadEngine::new(budget, 1);
    let mut p1 = PatchSpec::new(PatchId(1), "固定音色", 1024 * 1024, 1)?;
    p1.pinned = true;
    let p2 = PatchSpec::new(PatchId(2), "临时音色甲", 1024 * 1024, 1)?;
    let p3 = PatchSpec::new(PatchId(3), "临时音色乙", 1024 * 1024, 1)?;
    engine.register_patch(p1)?;
    engine.register_patch(p2)?;
    engine.register_patch(p3)?;

    engine.request_preload(PatchId(1), PreloadPriority::FallbackPinned, 10)?;
    engine.request_preload(PatchId(2), PreloadPriority::BackgroundWarm, 20)?;
    for t in 1..=4u64 {
        let _ = engine.advance_loads(1024 * 1024, 2, 20 + t * 10);
    }
    assert!(engine.is_patch_ready(PatchId(1)));
    assert!(engine.is_patch_ready(PatchId(2)));

    engine.request_preload(PatchId(3), PreloadPriority::NextSong, 100)?;
    assert_eq!(engine.stats().evictions, 1);
    assert!(engine.slot(PatchId(1)).is_some());
    assert!(engine.slot(PatchId(2)).is_none());
    assert!(engine.slot(PatchId(3)).is_some());
    Ok(())
}

#[test]
fn preload_retry_exhaustion_marks_slot_failed() -> TransitionResult<()> {
    let budget = MemoryBudget::new(4 * 1024 * 1024, 2 * 1024 * 1024, 512 * 1024, 1)?;
    let mut engine = PreloadEngine::new(budget, 1);
    engine.register_patch(PatchSpec::new(PatchId(77), "易错音色", 512 * 1024, 1)?)?;
    engine.request_preload(PatchId(77), PreloadPriority::NextSong, 10)?;

    let first = engine.report_load_failure(PatchId(77), "读盘超时", 20)?;
    assert_eq!(first, PreloadSlotState::Queued);
    let second = engine.report_load_failure(PatchId(77), "校验持续失败", 30);
    assert!(second.is_err());
    if let Some(err) = second.err() {
        assert_eq!(err.code, TransitionErrorCode::PreloadRetryExhausted);
    }
    assert_eq!(
        engine.slot(PatchId(77)).map(|s| s.state),
        Some(PreloadSlotState::Failed)
    );
    Ok(())
}

#[test]
fn tail_remain_engine_drains_steals_and_panic_fades() -> TransitionResult<()> {
    let mut tails = TailRemainEngine::new(2, 100)?;
    let profile = TailProfile {
        reverb_tail_ms: 1_000,
        delay_tail_ms: 500,
        max_total_tail_ms: 2_000,
        floor_db: -60.0,
        curve: DecayCurve::Linear,
        isolate_wet_bus: true,
    };

    let b1 = tails.start_tail(SongId(1), PatchId(10), &profile, 0.8, 100)?;
    let b2 = tails.start_tail(SongId(2), PatchId(20), &profile, 0.4, 110)?;
    assert_eq!(tails.active_count(), 2);
    assert!(b1 != b2);
    assert!(!tails.has_isolated_bus_conflict(PatchId(10)));

    let _b3 = tails.start_tail(SongId(3), PatchId(30), &profile, 0.9, 120)?;
    assert_eq!(tails.active_count(), 2);
    assert_eq!(tails.total_stolen(), 1);
    assert!(!tails.active_tails().contains_key(&b2));

    let finished = tails.update(600);
    assert!(finished.is_empty());
    assert!(tails.peak_gain() < 0.9);

    let killed = tails.trigger_panic_fade_all(700);
    assert_eq!(killed, 2);
    assert_eq!(tails.total_panic_killed(), 2);

    let done = tails.update(820);
    assert_eq!(done.len(), 2);
    assert_eq!(tails.active_count(), 0);
    Ok(())
}

#[test]
fn pedal_guard_debounces_double_tap_lockout_and_long_press() -> TransitionResult<()> {
    let mut guard = build_demo_pedals()?;
    let ev1 = PedalRawEvent {
        pedal_id: PedalId(1),
        kind: PedalRawEventKind::Press,
        timestamp_ms: 1_000,
    };
    assert_eq!(
        guard.process_event(ev1)?,
        PedalEvalOutcome::Accepted(PedalRole::NextSong)
    );

    let bounce = PedalRawEvent {
        pedal_id: PedalId(1),
        kind: PedalRawEventKind::Release,
        timestamp_ms: 1_010,
    };
    assert_eq!(
        guard.process_event(bounce)?,
        PedalEvalOutcome::Rejected(PedalRejectReason::DebounceBounce)
    );

    let release_ok = PedalRawEvent {
        pedal_id: PedalId(1),
        kind: PedalRawEventKind::Release,
        timestamp_ms: 1_080,
    };
    assert_eq!(guard.process_event(release_ok)?, PedalEvalOutcome::Released);

    let double_tap = PedalRawEvent {
        pedal_id: PedalId(1),
        kind: PedalRawEventKind::Press,
        timestamp_ms: 1_180,
    };
    assert_eq!(
        guard.process_event(double_tap)?,
        PedalEvalOutcome::Rejected(PedalRejectReason::DoubleTapSuppressed)
    );

    guard.arm_post_transition_lockout(1_200);
    assert!(guard.is_locked_out(1_400));
    let locked = PedalRawEvent {
        pedal_id: PedalId(2),
        kind: PedalRawEventKind::Press,
        timestamp_ms: 1_400,
    };
    assert_eq!(
        guard.process_event(locked)?,
        PedalEvalOutcome::Rejected(PedalRejectReason::PostTransitionLockout)
    );

    let panic_down = PedalRawEvent {
        pedal_id: PedalId(4),
        kind: PedalRawEventKind::Press,
        timestamp_ms: 1_450,
    };
    assert_eq!(
        guard.process_event(panic_down)?,
        PedalEvalOutcome::PendingHold
    );
    assert!(guard.poll_long_press(1_700).is_empty());
    assert_eq!(guard.poll_long_press(2_200), vec![PedalRole::PanicTailKill]);

    let regress = PedalRawEvent {
        pedal_id: PedalId(1),
        kind: PedalRawEventKind::Press,
        timestamp_ms: 1_000,
    };
    assert!(guard.process_event(regress).is_err());
    Ok(())
}

#[test]
fn coordinator_seamless_transition_keeps_tail_and_preloads_next() -> TransitionResult<()> {
    let mut coord = build_demo_coordinator(0)?;
    assert_eq!(coord.current_index(), 0);
    assert_eq!(coord.active_patch_id(), PatchId(10));

    for step in 1..=8u64 {
        let _ = coord.tick(step * 100)?;
    }
    assert!(coord.is_next_song_ready());
    assert_eq!(coord.state(), CoordinatorState::Idle);

    let record = coord.transition_next(1_000)?;
    assert_eq!(record.outcome, TransitionOutcomeKind::Committed);
    assert!(record.kept_tail);
    assert_eq!(coord.current_index(), 1);
    assert_eq!(coord.active_patch_id(), PatchId(20));
    assert_eq!(coord.state(), CoordinatorState::TailDraining);
    assert_eq!(coord.tail_engine().active_count(), 1);

    let _ = coord.tick(4_500)?;
    assert_eq!(coord.tail_engine().active_count(), 0);
    assert_eq!(coord.state(), CoordinatorState::Idle);
    Ok(())
}

#[test]
fn coordinator_armed_cancel_and_emergency_fallback_work() -> TransitionResult<()> {
    let mut coord = build_demo_coordinator(0)?;
    for step in 1..=8u64 {
        let _ = coord.tick(step * 100)?;
    }

    coord.arm_transition_to(1, 2_000, 900)?;
    assert_eq!(coord.state(), CoordinatorState::ArmedForTransition);
    assert!(coord.cancel_armed_transition(1_100));
    assert_eq!(coord.state(), CoordinatorState::Idle);
    assert_eq!(coord.current_index(), 0);

    let record = coord.emergency_jump_to(3, 1_500)?;
    assert_eq!(record.outcome, TransitionOutcomeKind::EmergencyFallback);
    assert!(record.emergency);
    assert_eq!(coord.state(), CoordinatorState::SafeFallback);
    assert_eq!(coord.active_patch_id(), PatchId(99));
    assert_eq!(coord.current_index(), 3);

    let report = coord.health_report();
    assert!(report.underrun_risk_score > 0);
    let summary = export_summary_lines(&report);
    assert!(summary.iter().any(|l| l.contains("安全兜底")));
    let telemetry = coord.build_telemetry_map();
    assert_eq!(
        telemetry.get("active_patch_id").map(String::as_str),
        Some("99")
    );
    Ok(())
}

#[test]
fn coordinator_pedal_triggers_and_panic_mute_work() -> TransitionResult<()> {
    let mut coord = build_demo_coordinator(0)?;
    for step in 1..=8u64 {
        let _ = coord.tick(step * 100)?;
    }

    let next_ev = PedalRawEvent {
        pedal_id: PedalId(1),
        kind: PedalRawEventKind::Press,
        timestamp_ms: 1_000,
    };
    let out = coord.handle_pedal_event(next_ev)?;
    assert_eq!(out, PedalEvalOutcome::Accepted(PedalRole::NextSong));
    assert_eq!(coord.current_index(), 1);
    assert_eq!(coord.tail_engine().active_count(), 1);

    let panic_down = PedalRawEvent {
        pedal_id: PedalId(4),
        kind: PedalRawEventKind::Press,
        timestamp_ms: 1_100,
    };
    assert_eq!(
        coord.handle_pedal_event(panic_down)?,
        PedalEvalOutcome::PendingHold
    );
    let roles = coord.tick(1_900)?;
    assert_eq!(roles, vec![PedalRole::PanicTailKill]);
    assert_eq!(coord.state(), CoordinatorState::PanicMuted);

    let blocked_next = coord.transition_next(1_950);
    assert!(blocked_next.is_err());

    let _ = coord.tick(2_200)?;
    assert_eq!(coord.state(), CoordinatorState::Idle);
    assert_eq!(coord.tail_engine().active_count(), 0);
    assert!(coord.history().len() >= 2);
    Ok(())
}
