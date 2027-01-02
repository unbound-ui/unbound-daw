use super::*;

#[test]
fn identifier_and_text_validation_rejects_invalid_inputs() -> RouterResult<()> {
    assert!(BusId::new("").is_err());
    assert!(BusId::new("   ").is_err());
    assert!(BusId::new("foh/main").is_err());
    assert!(BusId::new(&"a".repeat(65)).is_err());
    let valid_bus = BusId::new("iem_drummer-1.L")?;
    assert_eq!(valid_bus.as_str(), "iem_drummer-1.L");

    assert!(CuePhraseId::new("bad space").is_err());
    let valid_cue = CuePhraseId::new("chorus_2")?;
    assert_eq!(valid_cue.as_str(), "chorus_2");

    assert!(SongId::new("song@1").is_err());
    let valid_song = SongId::new("song_01")?;
    assert_eq!(valid_song.as_str(), "song_01");

    let err = match BusId::new("无效总线") {
        Ok(_) => return Err(RouterError::InvalidStateTransition("预期失败".to_string())),
        Err(e) => e,
    };
    let msg = err.to_string();
    assert!(msg.contains("非法字符"));

    let empty_text = CuePhrase::new(
        CuePhraseId::new("empty_lbl")?,
        "   ",
        "测试",
        CueLanguage::ZhCn,
        CuePriority::Normal,
        CueDeliveryMode::OneShot,
        0,
        300,
        0.0,
        false,
    );
    assert!(empty_text.is_err());

    let bad_dur = CuePhrase::new(
        CuePhraseId::new("bad_dur")?,
        "时长测试",
        "测试",
        CueLanguage::ZhCn,
        CuePriority::Normal,
        CueDeliveryMode::OneShot,
        0,
        0,
        0.0,
        false,
    );
    assert!(bad_dur.is_err());
    Ok(())
}

#[test]
fn sample_rate_tempo_time_signature_and_gain_bounds() -> RouterResult<()> {
    assert!(
        LiveCueRouter::new(
            4_000,
            120.0,
            TimeSignature::common_4_4(),
            IsolationPolicy::StrictNoGuideLeak,
        )
        .is_err()
    );

    assert!(
        LiveCueRouter::new(
            48_000,
            10.0,
            TimeSignature::common_4_4(),
            IsolationPolicy::StrictNoGuideLeak,
        )
        .is_err()
    );

    assert!(
        LiveCueRouter::new(
            48_000,
            f64::NAN,
            TimeSignature::common_4_4(),
            IsolationPolicy::StrictNoGuideLeak,
        )
        .is_err()
    );

    assert!(TimeSignature::new(0, 4).is_err());
    assert!(TimeSignature::new(4, 3).is_err());
    assert!(TimeSignature::new(33, 4).is_err());

    let six_eight = TimeSignature::new(6, 8)?;
    assert!(six_eight.is_compound());
    assert_eq!(six_eight.beats_per_bar(), 2);
    assert_eq!(six_eight.default_beat_kind(0), ClickBeatKind::Downbeat);
    assert_eq!(
        six_eight.default_beat_kind(3),
        ClickBeatKind::SecondaryAccent
    );
    assert_eq!(six_eight.default_beat_kind(2), ClickBeatKind::Normal);

    let seven_eight = TimeSignature::new(7, 8)?;
    assert!(!seven_eight.is_compound());
    assert_eq!(seven_eight.beats_per_bar(), 7);
    assert_eq!(
        seven_eight.default_beat_kind(3),
        ClickBeatKind::SecondaryAccent
    );
    assert_eq!(
        seven_eight.default_beat_kind(5),
        ClickBeatKind::SecondaryAccent
    );

    let mut cfg = ClickPatternConfig::default_live();
    cfg.swing_percent = 80;
    assert!(cfg.validate().is_err());
    cfg.swing_percent = 50;
    cfg.accent_gain_db = 30.0;
    assert!(cfg.validate().is_err());
    cfg.accent_gain_db = 0.0;
    assert!(cfg.validate().is_ok());

    let router = LiveCueRouter::default_stage_live_router()?;
    assert_eq!(router.frames_per_beat(), 24_000);
    Ok(())
}

#[test]
fn click_bar_event_generation_subdivisions_and_swing() -> RouterResult<()> {
    let mut router = LiveCueRouter::default_stage_live_router()?;
    let mut cfg = ClickPatternConfig::default_live();
    cfg.subdivision = SubdivisionMode::Eighth;
    cfg.swing_percent = 66;
    cfg.beat_overrides.insert(1, ClickBeatKind::SecondaryAccent);
    router.set_click_config(cfg)?;

    let events = router.generate_bar_events(0, 0);
    assert_eq!(events.len(), 8);
    assert_eq!(events[0].beat_kind, ClickBeatKind::Downbeat);
    assert_eq!(events[0].frame_offset, 0);
    assert_eq!(events[1].beat_kind, ClickBeatKind::Subdivision);
    assert_eq!(events[1].frame_offset, (24_000.0_f64 * 0.66).round() as u64);
    assert_eq!(events[2].beat_kind, ClickBeatKind::SecondaryAccent);
    assert_eq!(events[2].source_kind, SignalSourceKind::ClickAccent);

    let mut triplet_cfg = router.click_config().clone();
    triplet_cfg.subdivision = SubdivisionMode::TripletEighth;
    router.set_click_config(triplet_cfg)?;
    let triplet_events = router.generate_bar_events(1, 96_000);
    assert_eq!(triplet_events.len(), 12);
    assert_eq!(triplet_events[0].frame_offset, 96_000);
    assert_eq!(triplet_events[1].frame_offset, 104_000);
    assert_eq!(triplet_events[2].frame_offset, 112_000);

    router.set_click_muted(true);
    assert!(router.generate_bar_events(2, 192_000).is_empty());
    Ok(())
}

#[test]
fn cue_voice_bank_registration_priority_and_interrupt() -> RouterResult<()> {
    let mut router = LiveCueRouter::default_stage_live_router()?;
    let initial_len = router.cue_bank().len();
    assert!(initial_len >= 13);

    let dup = CuePhrase::new(
        CuePhraseId::new("chorus")?,
        "重复副歌",
        "副歌",
        CueLanguage::ZhCn,
        CuePriority::Normal,
        CueDeliveryMode::OneShot,
        1,
        400,
        0.0,
        false,
    )?;
    assert!(router.cue_bank_mut().register(dup).is_err());

    let low_cue = CuePhrase::new(
        CuePhraseId::new("adlib_hint")?,
        "即兴提示",
        "自由即兴",
        CueLanguage::ZhCn,
        CuePriority::Low,
        CueDeliveryMode::OneShot,
        0,
        1_000,
        -2.0,
        false,
    )?;
    let urgent_cue = CuePhrase::new(
        CuePhraseId::new("stop_now")?,
        "紧急停拍",
        "立刻收音",
        CueLanguage::ZhCn,
        CuePriority::Critical,
        CueDeliveryMode::InterruptCurrent,
        0,
        500,
        2.0,
        false,
    )?;
    router.cue_bank_mut().register(low_cue)?;
    router.cue_bank_mut().register(urgent_cue)?;

    let low_id = CuePhraseId::new("adlib_hint")?;
    let urgent_id = CuePhraseId::new("stop_now")?;
    let chorus_id = CuePhraseId::new("chorus")?;

    let _ = router.trigger_cue(&low_id, 0)?;
    let _ = router.trigger_cue(&chorus_id, 1_000)?;
    assert_eq!(router.active_cue_count(), 2);

    let active = router.trigger_cue(&urgent_id, 2_000)?;
    assert_eq!(active.priority, CuePriority::Critical);
    assert_eq!(router.active_cue_count(), 1);

    router.prune_expired_cues(active.end_frame);
    assert_eq!(router.active_cue_count(), 0);
    assert!(
        router
            .trigger_cue(&CuePhraseId::new("missing")?, 3_000)
            .is_err()
    );
    Ok(())
}

#[test]
fn count_off_state_machine_and_tempo_switch() -> RouterResult<()> {
    let mut router = LiveCueRouter::default_stage_live_router()?;
    assert_eq!(router.count_off_progress().state, CountOffState::Idle);
    assert!(router.step_count_off().is_err());

    let armed = router.arm_count_off(10_000)?;
    assert_eq!(armed.state, CountOffState::Armed);
    assert_eq!(armed.total_beats, 8);
    assert_eq!(armed.remaining_beats(), 8);
    assert_eq!(armed.target_start_frame, 10_000 + 8 * 24_000);

    for step in 1..=7 {
        let progress = router.step_count_off()?;
        assert_eq!(progress.state, CountOffState::Counting);
        assert_eq!(progress.elapsed_beats, step);
        assert_eq!(progress.remaining_beats(), 8 - step);
    }
    let done = router.step_count_off()?;
    assert_eq!(done.state, CountOffState::Completed);
    assert_eq!(done.remaining_beats(), 0);

    let mut one_bar = CountOffConfig::default_two_bar();
    one_bar.mode = CountOffMode::FixedBeats(3);
    router.set_count_off_config(one_bar)?;
    let _ = router.arm_count_off(0)?;
    router.cancel_count_off();
    assert_eq!(router.count_off_progress().state, CountOffState::Cancelled);

    let mut disabled = CountOffConfig::default_two_bar();
    disabled.mode = CountOffMode::Disabled;
    router.set_count_off_config(disabled)?;
    assert!(router.arm_count_off(0).is_err());

    let song2 = SongId::new("song_02")?;
    router.switch_song_tempo(song2.clone(), 150.0, TimeSignature::new(3, 4)?)?;
    assert_eq!(router.active_song_id(), Some(&song2));
    assert_eq!(router.bpm(), 150.0);
    assert_eq!(router.frames_per_beat(), 19_200);
    assert_eq!(router.count_off_progress().state, CountOffState::Idle);
    Ok(())
}

#[test]
fn strict_foh_isolation_blocks_guide_leaks_and_audits() -> RouterResult<()> {
    let mut router = LiveCueRouter::default_stage_live_router()?;
    let foh = BusId::new("foh_main")?;
    let broadcast = BusId::new("broadcast_feed")?;

    for src in [
        SignalSourceKind::ClickAccent,
        SignalSourceKind::ClickNormal,
        SignalSourceKind::ClickSubdivision,
        SignalSourceKind::CueVoice,
        SignalSourceKind::CountOffClick,
        SignalSourceKind::CountOffVoice,
        SignalSourceKind::Talkback,
    ] {
        let res = router.set_route(RouteEntry::new(src, foh.clone(), 0.0, 0.0)?);
        assert!(matches!(res, Err(RouterError::FohLeakBlocked { .. })));
        let res_bc = router.set_route(RouteEntry::new(src, broadcast.clone(), 0.0, 0.0)?);
        assert!(matches!(res_bc, Err(RouterError::FohLeakBlocked { .. })));
    }

    let clean_audit = router.audit_isolation();
    assert!(clean_audit.is_clean);
    assert!(clean_audit.violations.is_empty());
    assert!(clean_audit.active_guide_routes >= 14);

    router.set_isolation_policy(IsolationPolicy::AllowTalkbackOnly);
    assert!(
        router
            .set_route(RouteEntry::new(
                SignalSourceKind::Talkback,
                foh.clone(),
                -6.0,
                0.0,
            )?)
            .is_ok()
    );
    assert!(
        router
            .set_route(RouteEntry::new(
                SignalSourceKind::ClickAccent,
                foh.clone(),
                0.0,
                0.0,
            )?)
            .is_err()
    );

    let leaky_audit = router.audit_isolation();
    assert!(!leaky_audit.is_clean);
    assert_eq!(leaky_audit.violations.len(), 1);
    assert_eq!(leaky_audit.violations[0].source, SignalSourceKind::Talkback);
    assert!(leaky_audit.violations[0].message.contains("观众侧总线"));

    let drummer = BusId::new("iem_drummer")?;
    let _ = router.remove_bus(&drummer)?;
    assert!(router.bus(&drummer).is_none());
    Ok(())
}

#[test]
fn ducking_rules_apply_when_cue_or_countoff_voice_active() -> RouterResult<()> {
    let mut router = LiveCueRouter::default_stage_live_router()?;
    let drummer = BusId::new("iem_drummer")?;
    let vocalist = BusId::new("iem_vocalist")?;

    let gains_idle = router.evaluate_bus_gains(0);
    let drummer_click_idle = gains_idle
        .iter()
        .find(|g| g.bus_id == drummer && g.source == SignalSourceKind::ClickNormal);
    assert!(drummer_click_idle.is_some());
    if let Some(g) = drummer_click_idle {
        assert_eq!(g.ducking_applied_db, 0.0);
        assert!(!g.muted_or_blocked);
        assert!((g.effective_gain_db - 0.0).abs() < 1e-6);
    }

    let chorus_id = CuePhraseId::new("chorus")?;
    let cue = router.trigger_cue(&chorus_id, 1_000)?;
    let gains_ducked = router.evaluate_bus_gains(1_500);
    let drummer_click_ducked = gains_ducked
        .iter()
        .find(|g| g.bus_id == drummer && g.source == SignalSourceKind::ClickNormal);
    if let Some(g) = drummer_click_ducked {
        assert_eq!(g.ducking_applied_db, -6.0);
        assert!((g.effective_gain_db - (-6.0)).abs() < 1e-6);
        assert!(g.effective_linear < 0.6 && g.effective_linear > 0.4);
    }

    let vocal_bg_ducked = gains_ducked
        .iter()
        .find(|g| g.bus_id == vocalist && g.source == SignalSourceKind::BackingTrack);
    if let Some(g) = vocal_bg_ducked {
        assert_eq!(g.ducking_applied_db, -4.0);
        assert!((g.effective_gain_db - (-8.0)).abs() < 1e-6);
    }

    let gains_after = router.evaluate_bus_gains(cue.end_frame + 10);
    let drummer_click_after = gains_after
        .iter()
        .find(|g| g.bus_id == drummer && g.source == SignalSourceKind::ClickNormal);
    if let Some(g) = drummer_click_after {
        assert_eq!(g.ducking_applied_db, 0.0);
    }

    assert!(
        DuckingRule::new(
            SignalSourceKind::CueVoice,
            SignalSourceKind::CueVoice,
            -6.0,
            10,
            100,
            200,
        )
        .is_err()
    );
    assert!(
        DuckingRule::new(
            SignalSourceKind::CueVoice,
            SignalSourceKind::ClickNormal,
            3.0,
            10,
            100,
            200,
        )
        .is_err()
    );
    Ok(())
}

#[test]
fn mute_controls_emergency_silence_and_bus_trim() -> RouterResult<()> {
    let mut router = LiveCueRouter::default_stage_live_router()?;
    let drummer = BusId::new("iem_drummer")?;
    router.set_bus_trim_db(&drummer, -3.0)?;
    let _ = router.arm_count_off(0)?;

    router.set_click_muted(true);
    let click_muted_gains = router.evaluate_bus_gains(0);
    for g in &click_muted_gains {
        if g.source.is_click_family() {
            assert!(g.muted_or_blocked);
            assert_eq!(g.effective_linear, 0.0);
        }
    }

    router.set_cue_muted(true);
    assert!(
        router
            .trigger_cue(&CuePhraseId::new("verse")?, 100)
            .is_err()
    );

    router.set_click_muted(false);
    router.set_cue_muted(false);
    router.set_emergency_silence(true);
    assert_eq!(router.count_off_progress().state, CountOffState::Cancelled);
    assert!(router.arm_count_off(500).is_err());
    let silent_gains = router.evaluate_bus_gains(500);
    assert!(silent_gains.iter().all(|g| g.muted_or_blocked));

    router.set_emergency_silence(false);
    let audit = router.audit_isolation();
    assert!(audit.is_clean);
    Ok(())
}

#[test]
fn snapshot_capture_restore_and_fingerprint_determinism() -> RouterResult<()> {
    let mut router = LiveCueRouter::default_stage_live_router()?;
    let base_fp = router.state_fingerprint();
    let snap = router.capture_snapshot();
    assert_eq!(snap.version, 1);
    assert_eq!(snap.fingerprint, base_fp);

    let vocalist = BusId::new("iem_vocalist")?;
    router.set_bus_mute(&vocalist, true)?;
    let changed_fp = router.state_fingerprint();
    assert_ne!(changed_fp, base_fp);

    router.restore_snapshot(&snap)?;
    assert_eq!(router.state_fingerprint(), base_fp);
    assert_eq!(router.bus(&vocalist).map(|b| b.muted), Some(false));

    let mut tampered = snap.clone();
    tampered.fingerprint = tampered.fingerprint.wrapping_add(1);
    assert!(matches!(
        router.restore_snapshot(&tampered),
        Err(RouterError::SnapshotMismatch(_))
    ));

    let mut bad_ver = snap;
    bad_ver.version = 99;
    assert!(matches!(
        router.restore_snapshot(&bad_ver),
        Err(RouterError::SnapshotMismatch(_))
    ));
    Ok(())
}

#[test]
fn diagnostic_summary_and_drummer_warning_reporting() -> RouterResult<()> {
    let mut router = LiveCueRouter::default_stage_live_router()?;
    let summary = router.format_diagnostic_summary();
    assert!(summary.contains("隔离正常"));
    assert!(summary.contains("120.0 BPM"));
    assert!(summary.contains("4/4"));

    let drummer = BusId::new("iem_drummer")?;
    for src in [
        SignalSourceKind::ClickAccent,
        SignalSourceKind::ClickNormal,
        SignalSourceKind::ClickSubdivision,
        SignalSourceKind::CountOffClick,
    ] {
        let _ = router.remove_route(src, &drummer);
    }
    let audit = router.audit_isolation();
    assert!(audit.is_clean);
    assert!(audit.warnings.iter().any(|w| w.contains("鼓手耳返总线")));
    Ok(())
}

#[test]
fn bus_registration_limits_and_route_updates() -> RouterResult<()> {
    let mut router = LiveCueRouter::new(
        96_000,
        140.0,
        TimeSignature::new(4, 4)?,
        IsolationPolicy::StrictNoGuideLeak,
    )?;
    let aux_id = BusId::new("aux_monitor_1")?;
    let aux = OutputBus::new(
        aux_id.clone(),
        "辅助返听一路",
        OutputBusKind::UtilityAux,
        0.0,
        false,
        12,
    )?;
    router.register_bus(aux.clone())?;
    assert!(matches!(
        router.register_bus(aux),
        Err(RouterError::DuplicateBus(_))
    ));

    let bad_pan = RouteEntry::new(SignalSourceKind::ClickNormal, aux_id.clone(), 0.0, 1.5);
    assert!(bad_pan.is_err());

    let entry = RouteEntry::new(SignalSourceKind::ClickNormal, aux_id.clone(), -2.0, -0.5)?;
    router.set_route(entry)?;
    assert_eq!(router.route_count(), 1);
    assert_eq!(
        router
            .route(SignalSourceKind::ClickNormal, &aux_id)
            .map(|r| r.pan),
        Some(-0.5)
    );

    let removed = router.remove_route(SignalSourceKind::ClickNormal, &aux_id);
    assert!(removed.is_some());
    assert_eq!(router.route_count(), 0);
    Ok(())
}
