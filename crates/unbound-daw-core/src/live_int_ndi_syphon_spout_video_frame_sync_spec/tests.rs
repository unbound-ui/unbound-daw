use super::*;

fn has_cjk(text: &str) -> bool {
    text.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c))
}

fn make_channel_config(
    id: &str,
    protocol: VideoTransportProtocol,
    resolution: VideoResolution,
    frame_rate: FrameRateSpec,
) -> OutputChannelConfig {
    OutputChannelConfig {
        channel_id: id.to_string(),
        display_name: format!("通道-{}", id),
        protocol,
        resolution,
        color_format: match protocol {
            VideoTransportProtocol::Ndi => VideoColorFormat::Uyvy,
            VideoTransportProtocol::Syphon | VideoTransportProtocol::Spout => {
                VideoColorFormat::Bgra
            }
        },
        alpha_mode: AlphaChannelMode::Premultiplied,
        color_space: ColorSpaceTag::Rec709,
        hdr_transfer: HdrTransferTag::Sdr,
        frame_rate,
        encode_latency_ms: match protocol {
            VideoTransportProtocol::Ndi => 6.0,
            VideoTransportProtocol::Syphon | VideoTransportProtocol::Spout => 1.0,
        },
        display_latency_ms: 8.0,
        queue_capacity: 8,
        max_consecutive_faults: 3,
        network_endpoint: match protocol {
            VideoTransportProtocol::Ndi => Some("ndi://stage-main/feed1".to_string()),
            VideoTransportProtocol::Syphon | VideoTransportProtocol::Spout => None,
        },
    }
}

fn make_cue(
    id: &str,
    category: CueCategory,
    priority: CuePriority,
    target_frame: u64,
    duration_frames: u64,
    channel: &str,
) -> CueEvent {
    let mut target_channels = BTreeSet::new();
    target_channels.insert(channel.to_string());
    CueEvent {
        cue_id: id.to_string(),
        category,
        priority,
        delivery_mode: CueDeliveryMode::FrameExact,
        target_frame,
        duration_frames,
        extra_lead_frames: 0,
        target_channels,
        payload_text: format!("内容-{}", id),
        state: CueTriggerState::Pending,
    }
}

#[test]
fn frame_rate_preset_and_rational_mapping() {
    let fps30 = VideoFrameRatePreset::Fps30.to_spec();
    assert_eq!(fps30.nominal_fps(), 30);
    assert_eq!(fps30.sample_to_frame_floor(48_000, 48_000), Ok(30));
    assert_eq!(fps30.frame_to_sample_exact(30, 48_000), Ok(48_000));

    let fps2997 = VideoFrameRatePreset::Fps29_97Ndf.to_spec();
    let frame_at_1001_sec = fps2997.sample_to_frame_nearest(48_000 * 1_001, 48_000);
    assert_eq!(frame_at_1001_sec, Ok(30_000));
    assert_eq!(
        fps2997.frame_to_sample_exact(30_000, 48_000),
        Ok(48_000 * 1_001)
    );

    let spf = fps2997.samples_per_frame_f64(48_000);
    assert!(spf.is_ok());
    if let Ok(v) = spf {
        assert!((v - 1_601.6).abs() < 1e-6);
    }

    let phase = fps30.sample_phase_error_us(1_600, 48_000);
    assert_eq!(phase, Ok(0.0));
}

#[test]
fn frame_rate_and_sample_rate_validation_errors_are_chinese() {
    let err_zero = FrameRateSpec::new(0, 1, false);
    assert!(err_zero.is_err());
    if let Err(e) = err_zero {
        assert!(has_cjk(&e.to_string()));
    }

    let err_df = FrameRateSpec::new(25, 1, true);
    assert!(err_df.is_err());
    if let Err(e) = err_df {
        assert!(has_cjk(&e.to_string()));
    }

    let err_sr = validate_sample_rate(12_345);
    assert!(err_sr.is_err());
    if let Err(e) = err_sr {
        assert!(has_cjk(&e.to_string()));
    }
}

#[test]
fn timecode_ndf_and_df_roundtrip_and_minute_boundary() {
    let ndf30 = VideoFrameRatePreset::Fps30.to_spec();
    let tc = TimecodeValue::from_frame_index(30 * 3_661 + 15, ndf30);
    assert_eq!(tc.format_standard(), "01:01:01:15");
    assert_eq!(tc.to_frame_index(ndf30), Ok(30 * 3_661 + 15));
    assert_eq!(TimecodeValue::parse("01:01:01:15", ndf30), Ok(tc));

    let df = VideoFrameRatePreset::Fps29_97Df.to_spec();
    let before_drop = TimecodeValue::from_frame_index(1_799, df);
    let after_drop = TimecodeValue::from_frame_index(1_800, df);
    assert_eq!(before_drop.format_standard(), "00:00:59;29");
    assert_eq!(after_drop.format_standard(), "00:01:00;02");
    assert_eq!(after_drop.to_frame_index(df), Ok(1_800));

    let ten_min = TimecodeValue::from_frame_index(17_982, df);
    assert_eq!(ten_min.format_standard(), "00:10:00;00");
    assert_eq!(ten_min.to_frame_index(df), Ok(17_982));

    let invalid_df = TimecodeValue::parse("00:01:00;00", df);
    assert!(invalid_df.is_err());
    if let Err(e) = invalid_df {
        assert!(has_cjk(&e.to_string()));
    }

    let wrong_sep = TimecodeValue::parse("00:01:00;05", ndf30);
    assert!(wrong_sep.is_err());
}

#[test]
fn genlock_state_machine_lock_holdover_alert_and_resync() {
    let fps30 = VideoFrameRatePreset::Fps30.to_spec();
    let cfg = DriftFilterConfig {
        acquire_required_frames: 4,
        holdover_limit_frames: 2,
        lock_threshold_us: 1_500.0,
        resync_threshold_us: 20_000.0,
        ..DriftFilterConfig::default()
    };
    let engine_res = DriftAlignmentEngine::new(48_000, fps30, cfg);
    assert!(engine_res.is_ok());
    let Ok(mut engine) = engine_res else {
        return;
    };
    assert_eq!(engine.status(), GenlockStatus::FreeRun);

    for i in 0..3_u64 {
        let state = engine.update_anchor(ClockSampleAnchor {
            audio_sample_pos: i * 1_600,
            external_video_frame: i,
            measured_phase_us: 200.0,
            has_genlock_reference: true,
        });
        assert!(state.is_ok());
        if let Ok(s) = state {
            assert_eq!(s.status, GenlockStatus::Acquiring);
        }
    }

    let locked = engine.update_anchor(ClockSampleAnchor {
        audio_sample_pos: 3 * 1_600,
        external_video_frame: 3,
        measured_phase_us: 200.0,
        has_genlock_reference: true,
    });
    assert!(locked.is_ok());
    if let Ok(s) = locked {
        assert_eq!(s.status, GenlockStatus::Locked);
        assert_eq!(s.correction, PllCorrectionAction::Hold);
    }

    for i in 4..6_u64 {
        let hold = engine.update_anchor(ClockSampleAnchor {
            audio_sample_pos: i * 1_600,
            external_video_frame: i,
            measured_phase_us: 150.0,
            has_genlock_reference: false,
        });
        assert!(hold.is_ok());
        if let Ok(s) = hold {
            assert_eq!(s.status, GenlockStatus::Holdover);
        }
    }

    let alert = engine.update_anchor(ClockSampleAnchor {
        audio_sample_pos: 6 * 1_600,
        external_video_frame: 6,
        measured_phase_us: 150.0,
        has_genlock_reference: false,
    });
    assert!(alert.is_ok());
    if let Ok(s) = alert {
        assert_eq!(s.status, GenlockStatus::UnlockedAlert);
    }

    let resync = engine.update_anchor(ClockSampleAnchor {
        audio_sample_pos: 7 * 1_600,
        external_video_frame: 12,
        measured_phase_us: 40_000.0,
        has_genlock_reference: true,
    });
    assert!(resync.is_ok());
    if let Ok(s) = resync {
        assert_eq!(engine.resync_count(), 1);
        assert_eq!(s.video_frame_index, 12);
        assert!(matches!(
            s.correction,
            PllCorrectionAction::HardResync { .. }
        ));
    }
}

#[test]
fn drift_engine_detects_regression_and_computes_ppm_and_jitter() {
    let fps60 = VideoFrameRatePreset::Fps60.to_spec();
    let Ok(mut engine) = DriftAlignmentEngine::new(48_000, fps60, DriftFilterConfig::default())
    else {
        return;
    };

    for i in 0..10_u64 {
        let res = engine.update_anchor(ClockSampleAnchor {
            audio_sample_pos: i * 800,
            external_video_frame: i,
            measured_phase_us: (i as f64) * 350.0,
            has_genlock_reference: true,
        });
        assert!(res.is_ok());
    }
    assert!(engine.estimated_ppm() > 0.0);

    let stats = engine.jitter_statistics();
    assert_eq!(stats.sample_count, 10);
    assert!(stats.max_us >= stats.min_us);
    assert!(stats.p95_abs_us >= stats.mean_us.abs());

    let reg = engine.update_anchor(ClockSampleAnchor {
        audio_sample_pos: 100,
        external_video_frame: 10,
        measured_phase_us: 0.0,
        has_genlock_reference: true,
    });
    assert!(reg.is_err());
    if let Err(e) = reg {
        assert!(has_cjk(&e.to_string()));
    }

    let nan_res = engine.update_anchor(ClockSampleAnchor {
        audio_sample_pos: 12_000,
        external_video_frame: 15,
        measured_phase_us: f64::NAN,
        has_genlock_reference: true,
    });
    assert!(nan_res.is_err());
}

#[test]
fn channel_lifecycle_transitions_backpressure_and_failover() {
    let fps60 = VideoFrameRatePreset::Fps60.to_spec();
    let mut reg = OutputChannelRegistry::new();

    let primary_cfg = make_channel_config(
        "ndi-main",
        VideoTransportProtocol::Ndi,
        VideoResolution::fhd_1080p(),
        fps60,
    );
    let backup_cfg = make_channel_config(
        "spout-backup",
        VideoTransportProtocol::Spout,
        VideoResolution::fhd_1080p(),
        fps60,
    );
    assert!(reg.register(primary_cfg).is_ok());
    assert!(reg.register(backup_cfg).is_ok());
    assert!(reg.bind_backup("ndi-main", "spout-backup").is_ok());

    let invalid_jump = reg.transition("ndi-main", ChannelLifecycleState::Streaming, 0, "非法跳转");
    assert!(invalid_jump.is_err());
    if let Err(e) = invalid_jump {
        assert!(has_cjk(&e.to_string()));
    }

    assert!(
        reg.transition("ndi-main", ChannelLifecycleState::Initializing, 0, "初始化")
            .is_ok()
    );
    assert!(
        reg.transition("ndi-main", ChannelLifecycleState::Ready, 1, "就绪")
            .is_ok()
    );
    assert!(
        reg.transition("ndi-main", ChannelLifecycleState::Streaming, 2, "开播")
            .is_ok()
    );

    assert!(
        reg.transition(
            "spout-backup",
            ChannelLifecycleState::Initializing,
            0,
            "备机初始化"
        )
        .is_ok()
    );
    assert!(
        reg.transition("spout-backup", ChannelLifecycleState::Ready, 1, "备机就绪")
            .is_ok()
    );

    assert!(reg.record_frame_submitted("ndi-main", 3, 7).is_ok());
    if let Some(ch) = reg.get("ndi-main") {
        assert_eq!(ch.state, ChannelLifecycleState::Degraded);
    }

    assert!(reg.record_frame_submitted("ndi-main", 4, 2).is_ok());
    if let Some(ch) = reg.get("ndi-main") {
        assert_eq!(ch.state, ChannelLifecycleState::Streaming);
    }

    assert_eq!(reg.record_frame_dropped("ndi-main", 5), Ok(None));
    assert_eq!(reg.record_frame_dropped("ndi-main", 6), Ok(None));
    let failover = reg.record_frame_dropped("ndi-main", 7);
    assert_eq!(failover, Ok(Some("spout-backup".to_string())));

    if let Some(main_ch) = reg.get("ndi-main") {
        assert_eq!(main_ch.state, ChannelLifecycleState::Faulted);
        assert_eq!(main_ch.failover_triggered_count, 1);
    }
    if let Some(backup_ch) = reg.get("spout-backup") {
        assert_eq!(backup_ch.state, ChannelLifecycleState::Streaming);
    }
    assert!(!reg.audit_log().is_empty());
}

#[test]
fn channel_bandwidth_and_duplicate_or_self_backup_rejected() {
    let fps30 = VideoFrameRatePreset::Fps30.to_spec();
    let ndi = make_channel_config(
        "ndi-1",
        VideoTransportProtocol::Ndi,
        VideoResolution::fhd_1080p(),
        fps30,
    );
    let syphon = make_channel_config(
        "syphon-1",
        VideoTransportProtocol::Syphon,
        VideoResolution::fhd_1080p(),
        fps30,
    );
    assert!(ndi.estimated_bandwidth_mbps() < syphon.estimated_bandwidth_mbps());
    assert!(ndi.total_latency_ms() > syphon.total_latency_ms());

    let mut reg = OutputChannelRegistry::new();
    assert!(reg.register(ndi.clone()).is_ok());
    let dup = reg.register(ndi);
    assert!(dup.is_err());

    let self_backup = reg.bind_backup("ndi-1", "ndi-1");
    assert!(self_backup.is_err());
    if let Err(e) = self_backup {
        assert!(has_cjk(&e.to_string()));
    }
}

#[test]
fn cue_preroll_arm_fire_expire_and_lead_frames() {
    let fps30 = VideoFrameRatePreset::Fps30.to_spec();
    let mut engine = CueDispatchEngine::new();
    let cue = make_cue(
        "lyric-01",
        CueCategory::LyricLine,
        CuePriority::High,
        50,
        10,
        "ndi-main",
    );
    let lead = cue.effective_lead_frames(fps30, 30.0);
    assert!(lead >= 6);
    assert!(engine.schedule(cue).is_ok());

    let no_drop = CompensationDecision {
        strategy: DropCompensationStrategy::DropNone,
        late_frames: 0,
        should_degrade_resolution: false,
        suppress_low_priority: false,
        suppress_normal_priority: false,
        coalesce_redundant_cues: false,
        hold_last_frame: false,
        note_zh: "正常",
    };

    let make_clock = |frame: u64| FrameClockState {
        audio_sample_pos: frame * 1_600,
        video_frame_index: frame,
        timecode: TimecodeValue::from_frame_index(frame, fps30),
        phase_error_us: 0.0,
        filtered_phase_us: 0.0,
        estimated_ppm: 0.0,
        status: GenlockStatus::Locked,
        correction: PllCorrectionAction::Hold,
        sample_rate_hz: 48_000,
        frame_rate: fps30,
    };

    let a_pre = engine.tick(&make_clock(50 - lead), 30.0, &no_drop);
    assert!(
        a_pre.iter().any(
            |a| matches!(a, CueDispatchAction::PreRoll { cue_id, .. } if cue_id == "lyric-01")
        )
    );

    let a_arm = engine.tick(&make_clock(48), 30.0, &no_drop);
    assert!(
        a_arm
            .iter()
            .any(|a| matches!(a, CueDispatchAction::Arm { cue_id, .. } if cue_id == "lyric-01"))
    );

    let a_fire = engine.tick(&make_clock(50), 30.0, &no_drop);
    assert!(
        a_fire
            .iter()
            .any(|a| matches!(a, CueDispatchAction::Fire { cue_id, .. } if cue_id == "lyric-01"))
    );

    let a_exp = engine.tick(&make_clock(60), 30.0, &no_drop);
    assert!(
        a_exp
            .iter()
            .any(|a| matches!(a, CueDispatchAction::Expire { cue_id, .. } if cue_id == "lyric-01"))
    );

    assert_eq!(engine.fired_total(), 1);
    assert_eq!(engine.prune_terminal(), 1);
    assert!(engine.is_empty());
}

#[test]
fn drop_compensation_protects_critical_skips_low_and_coalesces() {
    let fps30 = VideoFrameRatePreset::Fps30.to_spec();
    let Ok(mut comp) = FrameDropCompensator::new(CompensationConfig::default()) else {
        return;
    };
    let decision = comp.evaluate(3, 0.01, GenlockStatus::Locked);
    assert_eq!(
        decision.strategy,
        DropCompensationStrategy::CoalesceRedundant
    );
    assert!(decision.suppress_low_priority);
    assert!(decision.coalesce_redundant_cues);

    let mut cues = CueDispatchEngine::new();
    assert!(
        cues.schedule(make_cue(
            "crit-1",
            CueCategory::CountdownBanner,
            CuePriority::Critical,
            10,
            20,
            "ndi-main"
        ))
        .is_ok()
    );
    assert!(
        cues.schedule(make_cue(
            "low-1",
            CueCategory::StageNote,
            CuePriority::Low,
            10,
            20,
            "ndi-main"
        ))
        .is_ok()
    );
    assert!(
        cues.schedule(make_cue(
            "bg-old",
            CueCategory::VisualBackground,
            CuePriority::Normal,
            10,
            20,
            "ndi-main"
        ))
        .is_ok()
    );
    assert!(
        cues.schedule(make_cue(
            "bg-new",
            CueCategory::VisualBackground,
            CuePriority::Normal,
            12,
            20,
            "ndi-main"
        ))
        .is_ok()
    );

    let clock = FrameClockState {
        audio_sample_pos: 13 * 1_600,
        video_frame_index: 13,
        timecode: TimecodeValue::from_frame_index(13, fps30),
        phase_error_us: 0.0,
        filtered_phase_us: 0.0,
        estimated_ppm: 0.0,
        status: GenlockStatus::Locked,
        correction: PllCorrectionAction::Hold,
        sample_rate_hz: 48_000,
        frame_rate: fps30,
    };

    let actions = cues.tick(&clock, 20.0, &decision);
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, CueDispatchAction::Fire { cue_id, .. } if cue_id == "crit-1"))
    );
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, CueDispatchAction::Suppress { cue_id, .. } if cue_id == "low-1"))
    );
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, CueDispatchAction::Suppress { cue_id, .. } if cue_id == "bg-old"))
    );
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, CueDispatchAction::Fire { cue_id, .. } if cue_id == "bg-new"))
    );
    assert_eq!(cues.coalesced_total(), 1);
    assert_eq!(cues.fired_total(), 2);
    assert_eq!(cues.suppressed_total(), 2);
}

#[test]
fn end_to_end_coordinator_simulation_and_diagnostics_snapshot() {
    let fps30 = VideoFrameRatePreset::Fps30.to_spec();
    let drift_cfg = DriftFilterConfig {
        acquire_required_frames: 3,
        ..DriftFilterConfig::default()
    };
    let Ok(mut coord) =
        LiveVideoSyncCoordinator::new(48_000, fps30, drift_cfg, CompensationConfig::default())
    else {
        return;
    };

    let ndi_cfg = make_channel_config(
        "ndi-stage",
        VideoTransportProtocol::Ndi,
        VideoResolution::fhd_1080p(),
        fps30,
    );
    assert!(coord.channels.register(ndi_cfg).is_ok());
    assert!(
        coord
            .channels
            .transition("ndi-stage", ChannelLifecycleState::Initializing, 0, "启动")
            .is_ok()
    );
    assert!(
        coord
            .channels
            .transition("ndi-stage", ChannelLifecycleState::Ready, 0, "就绪")
            .is_ok()
    );
    assert!(
        coord
            .channels
            .transition("ndi-stage", ChannelLifecycleState::Streaming, 0, "推流")
            .is_ok()
    );

    assert!(
        coord
            .cues
            .schedule(make_cue(
                "lyric-intro",
                CueCategory::LyricLine,
                CuePriority::High,
                20,
                15,
                "ndi-stage"
            ))
            .is_ok()
    );
    assert!(
        coord
            .cues
            .schedule(make_cue(
                "strobe-drop",
                CueCategory::VisualStrobe,
                CuePriority::Critical,
                25,
                4,
                "ndi-stage"
            ))
            .is_ok()
    );

    let mut fired_ids = BTreeSet::new();
    for frame in 0..=40_u64 {
        let report_res = coord.step_audio_block(
            ClockSampleAnchor {
                audio_sample_pos: frame * 1_600,
                external_video_frame: frame,
                measured_phase_us: 120.0,
                has_genlock_reference: true,
            },
            frame,
        );
        assert!(report_res.is_ok());
        if let Ok(report) = report_res {
            for act in report.cue_actions {
                if let CueDispatchAction::Fire { cue_id, .. } = act {
                    fired_ids.insert(cue_id);
                }
            }
            if frame >= 2 {
                assert_eq!(report.health, SyncHealthVerdict::Healthy);
            }
        }
    }

    assert!(fired_ids.contains("lyric-intro"));
    assert!(fired_ids.contains("strobe-drop"));
    assert_eq!(coord.last_video_frame(), Some(40));

    let snap = coord.export_diagnostics_snapshot();
    assert_eq!(snap.verdict, SyncHealthVerdict::Healthy);
    assert_eq!(snap.fired_cues, 2);
    assert_eq!(snap.missed_cues, 0);
    let encoded = snap.encode_text();
    assert!(encoded.contains("verdict=健康"));
    assert!(encoded.contains("fired_cues=2"));
}
