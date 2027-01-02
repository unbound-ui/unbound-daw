use super::*;

fn setup_basic_studio() -> CommsCoordinator {
    let mut coord = CommsCoordinator::new(48_000)
        .ok()
        .unwrap_or_else(|| loop {});
    let cr_bus = HeadphoneBus::new(
        "cr_main",
        "控制室主监听",
        BusKind::ControlRoomMonitors,
        RoomZone::ControlRoom,
    )
    .ok()
    .unwrap_or_else(|| loop {});
    let cue_vocal = HeadphoneBus::new(
        "cue_vocal",
        "人声间耳机",
        BusKind::TalentHeadphones,
        RoomZone::VocalBooth,
    )
    .ok()
    .unwrap_or_else(|| loop {});
    let cue_live = HeadphoneBus::new(
        "cue_live",
        "大厅耳机",
        BusKind::TalentHeadphones,
        RoomZone::LiveRoom,
    )
    .ok()
    .unwrap_or_else(|| loop {});
    let ifb_bus = HeadphoneBus::new(
        "ifb_host",
        "主持IFB",
        BusKind::BroadcastIfb,
        RoomZone::LiveRoom,
    )
    .ok()
    .unwrap_or_else(|| loop {});

    let _ = coord.register_bus(cr_bus);
    let _ = coord.register_bus(cue_vocal);
    let _ = coord.register_bus(cue_live);
    let _ = coord.register_bus(ifb_bus);

    let mic_eng = TalkbackMicChannel::new("mic_eng", "主录音师麦", RoomZone::ControlRoom)
        .ok()
        .unwrap_or_else(|| loop {});
    let mic_dir = TalkbackMicChannel::new("mic_dir", "导演麦", RoomZone::DirectorSuite)
        .ok()
        .unwrap_or_else(|| loop {});
    let _ = coord.register_mic(mic_eng);
    let _ = coord.register_mic(mic_dir);

    let st_eng = TalkbackStation::new(
        "st_eng",
        "主录音师工位",
        StationRole::LeadEngineer,
        RoomZone::ControlRoom,
        "mic_eng",
        TalkbackMode::HybridMomentaryLatch,
    )
    .ok()
    .unwrap_or_else(|| loop {});
    let st_dir = TalkbackStation::new(
        "st_dir",
        "导演工位",
        StationRole::Director,
        RoomZone::DirectorSuite,
        "mic_dir",
        TalkbackMode::Momentary,
    )
    .ok()
    .unwrap_or_else(|| loop {});
    let _ = coord.register_station(st_eng);
    let _ = coord.register_station(st_dir);

    coord
}

#[test]
fn validation_and_chinese_error_messages() {
    let sr_err = CommsCoordinator::new(4000);
    assert!(sr_err.is_err());
    if let Err(err) = sr_err {
        assert!(err.to_string().contains("采样率"));
    }

    let id_err = TalkbackMicChannel::new("bad id!", "测试麦", RoomZone::ControlRoom);
    assert!(id_err.is_err());
    if let Err(err) = id_err {
        assert!(err.to_string().contains("非法字符"));
    }

    let empty_err = HeadphoneBus::new("", "总线", BusKind::TalentHeadphones, RoomZone::LiveRoom);
    assert!(empty_err.is_err());
    if let Err(err) = empty_err {
        assert!(err.to_string().contains("不能为空"));
    }

    let name_err = HeadphoneBus::new("b1", "   ", BusKind::TalentHeadphones, RoomZone::LiveRoom);
    assert!(name_err.is_err());

    let db_err = MatrixCrosspoint::new("m1", "b1", CrosspointMode::Active, 30.0);
    assert!(db_err.is_err());
    if let Err(err) = db_err {
        assert!(err.to_string().contains("电平值"));
    }

    let nan_err = MatrixCrosspoint::new("m1", "b1", CrosspointMode::Active, f64::NAN);
    assert!(nan_err.is_err());
    if let Err(err) = nan_err {
        assert!(err.to_string().contains("有限实数"));
    }

    let mut cp = MatrixCrosspoint::new("m1", "b1", CrosspointMode::Active, 0.0)
        .ok()
        .unwrap_or_else(|| loop {});
    cp.pan = 1.5;
    assert!(cp.validate().is_err());
    cp.pan = 0.0;
    cp.priority = 120;
    assert!(cp.validate().is_err());
}

#[test]
fn db_math_and_ramp_curves_are_monotonic() {
    assert!((db_to_linear(0.0) - 1.0).abs() < 1e-6);
    assert!((db_to_linear(-6.0205999) - 0.5).abs() < 1e-4);
    assert_eq!(db_to_linear(MIN_DB), 0.0);
    assert!((linear_to_db(1.0) - 0.0).abs() < 1e-6);
    assert_eq!(linear_to_db(0.0), MIN_DB);

    let sum = sum_levels_db(&[-6.0, -6.0]);
    assert!(sum > -3.2 && sum < -2.8);

    let curves = [
        RampCurve::Linear,
        RampCurve::EqualPower,
        RampCurve::Logarithmic,
        RampCurve::Exponential,
        RampCurve::SCurve,
    ];
    for curve in curves {
        assert!((curve.evaluate(0.0) - 0.0).abs() < 1e-9);
        assert!((curve.evaluate(1.0) - 1.0).abs() < 1e-9);
        let mut prev = -1.0;
        for step in 0..=20 {
            let t = step as f64 / 20.0;
            let v = curve.evaluate(t);
            assert!(v >= prev - 1e-12);
            prev = v;
        }
    }

    let mid = interpolate_db(0.0, -24.0, 0.5, RampCurve::Linear);
    assert!((mid - (-12.0)).abs() < 1e-6);
}

#[test]
fn talkback_hybrid_debounce_and_latch_timeout() {
    let mut coord = setup_basic_studio();
    assert!(
        coord
            .press_station("st_eng", TriggerSource::FrontPanelButton, 1000)
            .is_ok()
    );
    let debounced = coord.press_station("st_eng", TriggerSource::FrontPanelButton, 1010);
    assert_eq!(debounced, Ok(false));

    assert!(
        coord
            .release_station("st_eng", TriggerSource::FrontPanelButton, 1150)
            .is_ok()
    );
    assert_eq!(
        coord.stations.get("st_eng").map(|s| s.state),
        Some(TalkbackState::Latched)
    );

    assert!(
        coord
            .press_station("st_eng", TriggerSource::FrontPanelButton, 1500)
            .is_ok()
    );
    assert_eq!(
        coord.stations.get("st_eng").map(|s| s.state),
        Some(TalkbackState::Idle)
    );

    assert!(
        coord
            .press_station("st_eng", TriggerSource::FrontPanelButton, 2000)
            .is_ok()
    );
    assert!(
        coord
            .release_station("st_eng", TriggerSource::FrontPanelButton, 2500)
            .is_ok()
    );
    assert_eq!(
        coord.stations.get("st_eng").map(|s| s.state),
        Some(TalkbackState::Idle)
    );
    assert!(
        coord
            .stations
            .get("st_eng")
            .map(|s| s.is_open(2550))
            .unwrap_or(false)
    );
    coord.tick(2700);
    assert!(
        !coord
            .stations
            .get("st_eng")
            .map(|s| s.is_open(2700))
            .unwrap_or(true)
    );

    if let Some(st) = coord.stations.get_mut("st_eng") {
        st.mode = TalkbackMode::Latching;
        st.latch_config.max_latch_duration_ms = 5000;
    }
    assert!(
        coord
            .press_station("st_eng", TriggerSource::Footswitch, 3000)
            .is_ok()
    );
    assert_eq!(
        coord.stations.get("st_eng").map(|s| s.state),
        Some(TalkbackState::Latched)
    );
    coord.tick(8001);
    assert_eq!(
        coord.stations.get("st_eng").map(|s| s.state),
        Some(TalkbackState::Idle)
    );
}

#[test]
fn transport_auto_on_stop_recording_lock_and_emergency_override() {
    let mut coord = setup_basic_studio();
    if let Some(st) = coord.stations.get_mut("st_eng") {
        st.mode = TalkbackMode::AutoOnStopDelayed;
        st.latch_config.auto_stop_delay_ms = 300;
    }

    coord.set_transport(TransportState::Stopped, 1000);
    assert_eq!(
        coord.stations.get("st_eng").map(|s| s.state),
        Some(TalkbackState::AutoStopPending)
    );
    coord.tick(1200);
    assert_eq!(
        coord.stations.get("st_eng").map(|s| s.state),
        Some(TalkbackState::AutoStopPending)
    );
    coord.tick(1350);
    assert_eq!(
        coord.stations.get("st_eng").map(|s| s.state),
        Some(TalkbackState::AutoStopOpen)
    );

    coord.set_transport(TransportState::Playing, 1500);
    assert_eq!(
        coord.stations.get("st_eng").map(|s| s.state),
        Some(TalkbackState::Idle)
    );

    coord.set_transport(TransportState::Recording, 2000);
    assert_eq!(
        coord.stations.get("st_eng").map(|s| s.state),
        Some(TalkbackState::RecordingLocked)
    );
    let locked_err = coord.press_station("st_eng", TriggerSource::FrontPanelButton, 2100);
    assert!(matches!(
        locked_err,
        Err(CommsError::RecordingSafetyLock { .. })
    ));

    assert!(
        coord
            .press_station("st_eng", TriggerSource::EmergencyOverride, 2200)
            .is_ok()
    );
    assert_eq!(
        coord.stations.get("st_eng").map(|s| s.state),
        Some(TalkbackState::EmergencyOpen)
    );
    assert!(
        coord
            .release_station("st_eng", TriggerSource::EmergencyOverride, 2500)
            .is_ok()
    );
    assert_eq!(
        coord.stations.get("st_eng").map(|s| s.state),
        Some(TalkbackState::Idle)
    );
}

#[test]
fn mic_vad_hysteresis_and_output_level() {
    let mut mic = TalkbackMicChannel::new("mic_v", "VAD麦", RoomZone::ControlRoom)
        .ok()
        .unwrap_or_else(|| loop {});
    mic.vad_enabled = true;
    mic.vad_threshold_dbfs = -40.0;
    mic.vad_hysteresis_db = 4.0;
    mic.vad_open = false;

    assert_eq!(mic.update_input_level(-45.0), Ok(false));
    assert_eq!(mic.effective_output_dbfs(), MIN_DB);

    assert_eq!(mic.update_input_level(-39.0), Ok(true));
    assert!((mic.effective_output_dbfs() - (-39.0)).abs() < 1e-6);

    assert_eq!(mic.update_input_level(-43.0), Ok(true));
    assert_eq!(mic.update_input_level(-45.0), Ok(false));
}

#[test]
fn slate_tone_take_counter_and_broadcast_guard() {
    let mut coord = setup_basic_studio();
    coord.slate_config.beep_count = 3;
    coord.slate_config.beep_duration_ms = 200;
    coord.slate_config.beep_gap_ms = 100;
    assert_eq!(coord.slate_config.total_duration_ms(), 800);

    let blocked = coord.trigger_slate("st_eng", &["ifb_host"], 1000);
    assert!(matches!(
        blocked,
        Err(CommsError::BroadcastSlateBlocked { .. })
    ));

    let ev1 = coord.trigger_slate("st_eng", &["cue_vocal", "cue_live"], 1100);
    assert!(ev1.is_ok());
    if let Ok(e) = ev1 {
        assert_eq!(e.take_label, "S01_T001");
        assert_eq!(e.target_buses.len(), 2);
    }

    let ev2 = coord.trigger_slate("st_eng", &["cue_vocal"], 1200);
    assert!(ev2.is_ok());
    if let Ok(e) = ev2 {
        assert_eq!(e.take_label, "S01_T002");
    }

    assert_eq!(coord.slate_config.rewind_take(), Ok(2));
    assert_eq!(coord.slate_config.rewind_take(), Ok(1));
    assert!(matches!(
        coord.slate_config.rewind_take(),
        Err(CommsError::TakeCounterUnderflow)
    ));

    coord.slate_config.allow_broadcast_slate = true;
    assert!(coord.trigger_slate("st_dir", &["ifb_host"], 1300).is_ok());
}

#[test]
fn ducking_envelope_phases_and_priority_stacking() {
    let mut coord = setup_basic_studio();
    assert!(
        coord
            .route_station_to_zone("st_eng", RoomZone::VocalBooth, CrosspointMode::Active, 0.0)
            .is_ok()
    );
    if let Some(st) = coord.stations.get_mut("st_dir") {
        st.target_buses.insert("cue_vocal".to_string());
    }

    let mut rule_eng = DuckingRule::new(
        "duck_eng",
        "cue_vocal",
        -12.0,
        100,
        100,
        200,
        RampCurve::Linear,
    )
    .ok()
    .unwrap_or_else(|| loop {});
    rule_eng.trigger_station_id = Some("st_eng".to_string());
    rule_eng.priority = 50;

    let mut rule_dir = DuckingRule::new(
        "duck_dir",
        "cue_vocal",
        -24.0,
        50,
        100,
        200,
        RampCurve::Linear,
    )
    .ok()
    .unwrap_or_else(|| loop {});
    rule_dir.trigger_station_id = Some("st_dir".to_string());
    rule_dir.priority = 90;

    assert!(coord.register_ducking_rule(rule_eng).is_ok());
    assert!(coord.register_ducking_rule(rule_dir).is_ok());

    if let Some(st) = coord.stations.get_mut("st_eng") {
        st.mode = TalkbackMode::Momentary;
    }

    assert!(
        coord
            .press_station("st_eng", TriggerSource::FrontPanelButton, 1000)
            .is_ok()
    );
    coord.tick(1050);
    let mid_duck = coord
        .envelopes
        .get("cue_vocal")
        .map(|e| e.current_db)
        .unwrap_or(0.0);
    assert!(mid_duck < -5.0 && mid_duck > -7.0);

    coord.tick(1100);
    let full_eng = coord
        .envelopes
        .get("cue_vocal")
        .map(|e| e.current_db)
        .unwrap_or(0.0);
    assert!((full_eng - (-12.0)).abs() < 1e-4);

    assert!(
        coord
            .press_station("st_dir", TriggerSource::FrontPanelButton, 1200)
            .is_ok()
    );
    coord.tick(1250);
    let full_dir = coord
        .envelopes
        .get("cue_vocal")
        .map(|e| e.current_db)
        .unwrap_or(0.0);
    assert!((full_dir - (-24.0)).abs() < 1e-4);

    assert!(
        coord
            .release_station("st_dir", TriggerSource::FrontPanelButton, 1400)
            .is_ok()
    );
    coord.tick(1550);
    coord.tick(1700);
    let back_to_eng = coord
        .envelopes
        .get("cue_vocal")
        .map(|e| e.current_db)
        .unwrap_or(0.0);
    assert!((back_to_eng - (-12.0)).abs() < 1e-4);

    assert!(
        coord
            .release_station("st_eng", TriggerSource::FrontPanelButton, 1800)
            .is_ok()
    );
    coord.tick(1950);
    coord.tick(2500);
    let idle = coord
        .envelopes
        .get("cue_vocal")
        .map(|e| e.current_db)
        .unwrap_or(-99.0);
    assert!(idle.abs() < 1e-4);
}

#[test]
fn matrix_feedback_protection_lockout_and_mix_eval() {
    let mut coord = setup_basic_studio();
    let loop_cp = MatrixCrosspoint::new("mic_eng", "cr_main", CrosspointMode::Active, 0.0)
        .ok()
        .unwrap_or_else(|| loop {});
    assert!(matches!(
        coord.set_crosspoint(loop_cp),
        Err(CommsError::FeedbackLoopDetected { .. })
    ));

    let locked = MatrixCrosspoint::new("mic_eng", "cue_vocal", CrosspointMode::LockedOut, 0.0)
        .ok()
        .unwrap_or_else(|| loop {});
    assert!(coord.set_crosspoint(locked).is_ok());

    let reopen = MatrixCrosspoint::new("mic_eng", "cue_vocal", CrosspointMode::Active, 0.0)
        .ok()
        .unwrap_or_else(|| loop {});
    assert!(matches!(
        coord.set_crosspoint(reopen),
        Err(CommsError::CrosspointLockedOut { .. })
    ));
    assert!(
        coord
            .unlock_crosspoint("mic_eng", "cue_vocal", CrosspointMode::Active)
            .is_ok()
    );

    if let Some(mic) = coord.mics.get_mut("mic_eng") {
        assert!(mic.update_input_level(-2.0).is_ok());
    }
    if let Some(bus) = coord.buses.get_mut("cue_vocal") {
        bus.max_safe_gain_db = -6.0;
    }
    assert!(
        coord
            .press_station("st_eng", TriggerSource::FrontPanelButton, 1000)
            .is_ok()
    );
    let eval = coord.evaluate_bus_mix("cue_vocal", 1050);
    assert!(eval.is_ok());
    if let Ok(e) = eval {
        assert!(e.active_mics.contains("mic_eng"));
        assert!(e.safety_limit_exceeded);
    }
}

#[test]
fn snapshots_recall_and_diff() {
    let mut coord = setup_basic_studio();
    assert!(
        coord
            .route_station_to_zone("st_eng", RoomZone::VocalBooth, CrosspointMode::Active, 0.0)
            .is_ok()
    );
    let snap = coord.save_snapshot("snap_01", "初始快照");
    assert!(snap.is_ok());
    let original_checksum = coord.compute_checksum();

    let extra_cp = MatrixCrosspoint::new("mic_eng", "cue_live", CrosspointMode::Active, -3.0)
        .ok()
        .unwrap_or_else(|| loop {});
    assert!(coord.set_crosspoint(extra_cp).is_ok());
    coord.slate_config.scene_code = "S02".to_string();

    let diff = coord.diff_with_snapshot("snap_01");
    assert!(diff.is_ok());
    if let Ok(d) = diff {
        assert!(d.slate_changed);
        assert_eq!(d.added_crosspoints.len(), 1);
    }

    assert!(coord.recall_snapshot("snap_01", 2000).is_ok());
    assert_eq!(coord.compute_checksum(), original_checksum);
    assert_eq!(coord.slate_config.scene_code, "S01");
}

#[test]
fn all_presets_load_and_health_report_works() {
    let names = [
        "tracking_vocal",
        "full_band_live_room",
        "film_scoring_slate",
        "broadcast_ifb",
        "remote_overdub",
        "emergency_page_all",
    ];
    for name in names {
        let preset = StudioPreset::from_name(name)
            .ok()
            .unwrap_or_else(|| loop {});
        let mut coord = CommsCoordinator::new(48_000)
            .ok()
            .unwrap_or_else(|| loop {});
        assert!(coord.apply_preset(preset, 1000).is_ok());
        let report = coord.health_report(1000);
        assert_eq!(report.bus_count, 5);
        assert_eq!(report.station_count, 2);
        assert!(report.feedback_risks.is_empty());
        assert!(!report.summary_lines.is_empty());
    }
    assert!(StudioPreset::from_name("unknown_preset").is_err());
}
