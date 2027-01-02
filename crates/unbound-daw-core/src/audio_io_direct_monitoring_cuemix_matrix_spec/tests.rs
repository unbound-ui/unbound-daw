use super::*;

fn setup_studio_matrix() -> DirectMonitoringCueMixMatrix {
    let mut matrix = DirectMonitoringCueMixMatrix::new();
    assert!(
        matrix
            .add_channel(InputChannelId(1), "主唱麦克风", ChannelFormat::Mono)
            .is_ok()
    );
    assert!(
        matrix
            .add_channel(InputChannelId(2), "木吉他", ChannelFormat::Mono)
            .is_ok()
    );
    assert!(
        matrix
            .add_channel(InputChannelId(3), "电钢琴左", ChannelFormat::Mono)
            .is_ok()
    );
    assert!(
        matrix
            .add_channel(InputChannelId(4), "电钢琴右", ChannelFormat::Mono)
            .is_ok()
    );
    assert!(
        matrix
            .link_stereo_pair(InputChannelId(3), InputChannelId(4))
            .is_ok()
    );
    assert!(matrix.add_cue_bus(CueBusId(1), "主唱耳机", 1).is_ok());
    assert!(matrix.add_cue_bus(CueBusId(2), "鼓手耳机", 3).is_ok());
    assert!(matrix.add_cue_bus(CueBusId(3), "吉他手耳机", 5).is_ok());
    matrix
}

#[test]
fn latency_profile_calculations_and_validation() {
    let profile = LatencyProfile {
        device_id: DeviceId(7),
        sample_rate_hz: 48_000,
        driver_buffer_samples: 128,
        converter_ad_samples: 24,
        converter_da_samples: 24,
        hardware_dsp_samples: 6,
        safety_margin_samples: 16,
    };
    assert!(profile.validate().is_ok());
    assert_eq!(profile.hardware_direct_samples(), 54);
    assert_eq!(profile.software_roundtrip_samples(), 320);
    assert!((profile.hardware_direct_ms() - 1.125).abs() < 1e-4);
    assert!((profile.hardware_direct_us() - 1125.0).abs() < 1e-2);
    assert!((profile.software_roundtrip_ms() - 6.6666).abs() < 1e-2);
    assert!(profile.echo_delay_diff_ms() > 5.0);

    let bad_sr = LatencyProfile {
        sample_rate_hz: 8_000,
        ..profile.clone()
    };
    assert!(matches!(
        bad_sr.validate(),
        Err(CueMatrixError::InvalidSampleRate(8_000))
    ));

    let bad_buf = LatencyProfile {
        driver_buffer_samples: 0,
        ..profile.clone()
    };
    assert!(matches!(
        bad_buf.validate(),
        Err(CueMatrixError::InvalidBufferSize(0))
    ));

    let bad_dsp = LatencyProfile {
        hardware_dsp_samples: 4096,
        ..profile
    };
    assert!(matches!(
        bad_dsp.validate(),
        Err(CueMatrixError::InvalidHardwareLatency(4096))
    ));
}

#[test]
fn audio_math_helpers_and_pan_laws() {
    assert!((db_to_linear(0.0) - 1.0).abs() < 1e-6);
    assert!((db_to_linear(-6.0206) - 0.5).abs() < 1e-3);
    assert_eq!(db_to_linear(MIN_GAIN_DB), 0.0);
    assert_eq!(db_to_linear(f64::NAN), 0.0);

    assert!((linear_to_db(1.0) - 0.0).abs() < 1e-5);
    assert_eq!(linear_to_db(0.0), MIN_GAIN_DB);
    assert_eq!(clamp_gain_db(99.0), MAX_GAIN_DB);
    assert_eq!(clamp_gain_db(f64::INFINITY), MIN_GAIN_DB);
    assert_eq!(clamp_pan(-5.0), -1.0);
    assert_eq!(clamp_pan(5.0), 1.0);
    assert_eq!(clamp_pan(f64::NAN), 0.0);

    let (l_lin, r_lin) = compute_pan_gains(0.0, PanLaw::Linear);
    assert!((l_lin - 0.5).abs() < 1e-6);
    assert!((r_lin - 0.5).abs() < 1e-6);

    let (l_eq, r_eq) = compute_pan_gains(0.0, PanLaw::EqualPowerMinus3Db);
    assert!((l_eq - r_eq).abs() < 1e-6);
    assert!((l_eq * l_eq + r_eq * r_eq - 1.0).abs() < 1e-6);

    let (l_cp, r_cp) = compute_pan_gains(0.0, PanLaw::ConstantPowerMinus45Db);
    assert!((l_cp - r_cp).abs() < 1e-6);
    assert!(l_cp > 0.5 && l_cp < 0.75);

    let (l_6, r_6) = compute_pan_gains(0.0, PanLaw::Minus6Db);
    assert!((l_6 - r_6).abs() < 1e-6);

    assert_eq!(samples_to_ms(480, 48_000), 10.0);
    assert_eq!(samples_to_us(48, 48_000), 1000.0);
    assert_eq!(ms_to_samples(10.0, 48_000), 480);
    assert_eq!(samples_to_ms(100, 0), 0.0);
    assert_eq!(ms_to_samples(-1.0, 48_000), 0);

    assert_eq!(headroom_offset_db(HeadroomMode::Standard), 0.0);
    assert_eq!(headroom_offset_db(HeadroomMode::SafeMinus3Db), -3.0);
    assert_eq!(headroom_offset_db(HeadroomMode::StrictMinus6Db), -6.0);

    let (lim, red) = soft_limit_peak(db_to_linear(3.0), -0.3);
    assert!(linear_to_db(lim) <= -0.29);
    assert!(red > 2.5);
    let (clean, no_red) = soft_limit_peak(db_to_linear(-12.0), -0.3);
    assert!((linear_to_db(clean) + 12.0).abs() < 1e-4);
    assert_eq!(no_red, 0.0);
}

#[test]
fn channel_and_stereo_pair_lifecycle() {
    let mut matrix = setup_studio_matrix();
    assert_eq!(matrix.channels().count(), 4);
    assert!(matches!(
        matrix.add_channel(InputChannelId(0), "非法", ChannelFormat::Mono),
        Err(CueMatrixError::InvalidChannelId(0))
    ));
    assert!(matches!(
        matrix.add_channel(InputChannelId(1), "重复", ChannelFormat::Mono),
        Err(CueMatrixError::ChannelAlreadyExists(InputChannelId(1)))
    ));
    assert!(matches!(
        matrix.add_channel(InputChannelId(99), "   ", ChannelFormat::Mono),
        Err(CueMatrixError::InvalidName(_))
    ));

    assert!(
        matrix
            .set_channel_record_arm(InputChannelId(3), true)
            .is_ok()
    );
    if let Some(ch4) = matrix.channel(InputChannelId(4)) {
        assert!(ch4.record_armed);
        assert_eq!(ch4.paired_channel, Some(InputChannelId(3)));
    } else {
        assert!(false);
    }

    assert!(matrix.unlink_stereo_pair(InputChannelId(3)).is_ok());
    if let Some(ch3) = matrix.channel(InputChannelId(3)) {
        assert_eq!(ch3.format, ChannelFormat::Mono);
        assert_eq!(ch3.paired_channel, None);
    } else {
        assert!(false);
    }

    assert!(
        matrix
            .set_channel_input_trim(InputChannelId(1), 3.0)
            .is_ok()
    );
    assert!(
        matrix
            .set_channel_peak_dbfs(InputChannelId(1), -6.0)
            .is_ok()
    );
    assert!(matrix.remove_channel(InputChannelId(4)).is_ok());
    assert_eq!(matrix.channels().count(), 3);
}

#[test]
fn direct_monitor_modes_and_echo_interlock() {
    let mut matrix = setup_studio_matrix();
    assert!(
        matrix
            .set_cell_gain_db(InputChannelId(1), CueBusId(1), 0.0)
            .is_ok()
    );
    assert!(
        matrix
            .set_channel_direct_monitor_mode(InputChannelId(1), DirectMonitorMode::HardwareDirect)
            .is_ok()
    );
    assert!(
        matrix
            .set_channel_record_arm(InputChannelId(1), true)
            .is_ok()
    );

    if let Some(ch) = matrix.channel(InputChannelId(1)) {
        assert_eq!(ch.effective_path, EffectiveMonitorPath::HardwareDirect);
        assert!(ch.software_monitor_muted_by_interlock);
        assert_eq!(ch.mute_source, MonitorMuteSource::RecordArmDirectInterlock);
    } else {
        assert!(false);
    }
    assert_eq!(
        matrix.effective_software_monitor_enabled(InputChannelId(1)),
        Some(false)
    );
    assert_eq!(
        matrix.effective_hardware_direct_enabled(InputChannelId(1)),
        Some(true)
    );
    assert!(matrix.detect_echo_risks().is_empty());

    matrix.set_echo_policy(EchoMitigationPolicy::WarnOnly);
    assert!(
        matrix
            .set_channel_direct_monitor_mode(InputChannelId(1), DirectMonitorMode::Blend)
            .is_ok()
    );
    let risks = matrix.detect_echo_risks();
    assert_eq!(risks.len(), 1);
    assert_eq!(risks[0].severity, HealthSeverity::Critical);

    matrix.set_echo_policy(EchoMitigationPolicy::AdaptiveByRoundtrip);
    assert!(matrix.detect_echo_risks().is_empty());

    let low_latency = LatencyProfile {
        device_id: DeviceId(1),
        sample_rate_hz: 96_000,
        driver_buffer_samples: 32,
        converter_ad_samples: 12,
        converter_da_samples: 12,
        hardware_dsp_samples: 4,
        safety_margin_samples: 4,
    };
    assert!(matrix.set_latency_profile(low_latency).is_ok());
    assert!(
        matrix
            .set_channel_direct_monitor_mode(InputChannelId(2), DirectMonitorMode::AutoByLatency)
            .is_ok()
    );
    if let Some(ch2) = matrix.channel(InputChannelId(2)) {
        assert_eq!(ch2.effective_path, EffectiveMonitorPath::SoftwareOnly);
    } else {
        assert!(false);
    }
}

#[test]
fn auto_by_latency_hysteresis_prevents_chatter() {
    let mut matrix = DirectMonitoringCueMixMatrix::new();
    assert!(
        matrix
            .add_channel(InputChannelId(1), "吉他", ChannelFormat::Mono)
            .is_ok()
    );
    let cfg = DirectMonitorConfig {
        mode: DirectMonitorMode::AutoByLatency,
        blend_ratio: 0.5,
        auto_threshold_ms: 5.0,
        hysteresis_ms: 1.0,
        soft_fade_ms: 6.0,
        hardware_dsp_available: true,
        allow_software_fallback: true,
        prefer_pre_dsp_tap: true,
    };
    assert!(
        matrix
            .set_channel_direct_monitor_config(InputChannelId(1), cfg)
            .is_ok()
    );

    let high = LatencyProfile {
        device_id: DeviceId(1),
        sample_rate_hz: 48_000,
        driver_buffer_samples: 128,
        converter_ad_samples: 24,
        converter_da_samples: 24,
        hardware_dsp_samples: 4,
        safety_margin_samples: 0,
    };
    assert!(matrix.set_latency_profile(high).is_ok());
    assert_eq!(
        matrix.effective_hardware_direct_enabled(InputChannelId(1)),
        Some(true)
    );

    let mid = LatencyProfile {
        driver_buffer_samples: 88,
        ..LatencyProfile::default()
    };
    assert!(matrix.set_latency_profile(mid).is_ok());
    assert_eq!(
        matrix.effective_hardware_direct_enabled(InputChannelId(1)),
        Some(true)
    );

    let low = LatencyProfile {
        driver_buffer_samples: 48,
        converter_ad_samples: 12,
        converter_da_samples: 12,
        safety_margin_samples: 0,
        ..LatencyProfile::default()
    };
    assert!(matrix.set_latency_profile(low).is_ok());
    assert_eq!(
        matrix.effective_hardware_direct_enabled(InputChannelId(1)),
        Some(false)
    );
}

#[test]
fn hardware_dsp_unavailable_fallback_and_rejection() {
    let mut matrix = setup_studio_matrix();
    let no_dsp_strict = DirectMonitorConfig {
        mode: DirectMonitorMode::HardwareDirect,
        blend_ratio: 1.0,
        auto_threshold_ms: 4.0,
        hysteresis_ms: 0.5,
        soft_fade_ms: 5.0,
        hardware_dsp_available: false,
        allow_software_fallback: false,
        prefer_pre_dsp_tap: false,
    };
    assert!(matches!(
        matrix.set_channel_direct_monitor_config(InputChannelId(1), no_dsp_strict),
        Err(CueMatrixError::HardwareDspUnavailable(_))
    ));

    let no_dsp_fallback = DirectMonitorConfig {
        mode: DirectMonitorMode::HardwareDirect,
        blend_ratio: 1.0,
        auto_threshold_ms: 4.0,
        hysteresis_ms: 0.5,
        soft_fade_ms: 5.0,
        hardware_dsp_available: false,
        allow_software_fallback: true,
        prefer_pre_dsp_tap: false,
    };
    assert!(
        matrix
            .set_channel_direct_monitor_config(InputChannelId(1), no_dsp_fallback)
            .is_ok()
    );
    if let Some(ch) = matrix.channel(InputChannelId(1)) {
        assert_eq!(ch.effective_path, EffectiveMonitorPath::SoftwareOnly);
    } else {
        assert!(false);
    }
}

#[test]
fn cue_bus_matrix_pan_mute_solo_copy_and_normalize() {
    let mut matrix = setup_studio_matrix();
    assert!(
        matrix
            .set_cell_gain_db(InputChannelId(1), CueBusId(1), 0.0)
            .is_ok()
    );
    assert!(
        matrix
            .set_cell_pan(InputChannelId(1), CueBusId(1), -0.8)
            .is_ok()
    );
    assert!(
        matrix
            .set_cell_gain_db(InputChannelId(2), CueBusId(1), -6.0)
            .is_ok()
    );
    assert!(
        matrix
            .set_cell_pan(InputChannelId(2), CueBusId(1), 0.6)
            .is_ok()
    );
    assert!(
        matrix
            .set_cell_tap_point(
                InputChannelId(1),
                CueBusId(1),
                SendTapPoint::HardwareDirectPreDsp
            )
            .is_ok()
    );
    assert!(
        matrix
            .set_cell_phase_invert(InputChannelId(2), CueBusId(1), true)
            .is_ok()
    );

    if let Some(cell1) = matrix.cell(InputChannelId(1), CueBusId(1)) {
        assert!(cell1.effective_left_gain > cell1.effective_right_gain);
    } else {
        assert!(false);
    }

    assert!(
        matrix
            .set_cell_solo(InputChannelId(1), CueBusId(1), true)
            .is_ok()
    );
    if let Some(cell2) = matrix.cell(InputChannelId(2), CueBusId(1)) {
        assert_eq!(cell2.effective_left_gain, 0.0);
        assert_eq!(
            cell2.effective_mute_source,
            MonitorMuteSource::CueSoloExclusion
        );
    } else {
        assert!(false);
    }
    assert!(
        matrix
            .set_cell_solo(InputChannelId(1), CueBusId(1), false)
            .is_ok()
    );

    let copied = matrix.copy_bus_mix(CueBusId(1), CueBusId(2));
    assert!(matches!(copied, Ok(4)));
    let frame1 = matrix.evaluate_bus_frame(CueBusId(1));
    let frame2 = matrix.evaluate_bus_frame(CueBusId(2));
    if let (Ok(f1), Ok(f2)) = (frame1, frame2) {
        assert_eq!(f1.active_send_count, f2.active_send_count);
    } else {
        assert!(false);
    }

    assert!(
        matrix
            .build_more_me_mix(CueBusId(3), InputChannelId(2), 0.0, -9.0)
            .is_ok()
    );
    if let Some(focus) = matrix.cell(InputChannelId(2), CueBusId(3)) {
        assert_eq!(focus.gain_db, 0.0);
        assert_eq!(focus.tap_point, SendTapPoint::HardwareDirectPreDsp);
    } else {
        assert!(false);
    }

    let delta = matrix.normalize_bus_sends(CueBusId(3), -6.0);
    assert!(delta.is_ok());
    assert!(
        matrix
            .set_cue_bus_headroom(CueBusId(3), HeadroomMode::SoftLimit, -1.0)
            .is_ok()
    );
    assert!(matrix.set_cue_bus_mono_fold(CueBusId(3), true).is_ok());
    assert!(
        matrix
            .set_cue_bus_polarity_invert(CueBusId(3), true)
            .is_ok()
    );
    assert!(
        matrix
            .set_cue_bus_pan_law(CueBusId(3), PanLaw::ConstantPowerMinus45Db)
            .is_ok()
    );
    assert!(matrix.set_cue_bus_master_gain(CueBusId(3), 3.0).is_ok());
    assert!(matrix.set_cue_bus_master_pan(CueBusId(3), 0.0).is_ok());

    let reset_count = matrix.reset_bus_sends(CueBusId(3));
    assert!(matches!(reset_count, Ok(4)));
}

#[test]
fn metronome_click_routing_and_talkback_dim_interlock() {
    let mut matrix = setup_studio_matrix();
    let mut custom_mask = BTreeSet::new();
    custom_mask.insert(1);
    custom_mask.insert(3);
    let metro = MetronomeConfig {
        enabled: true,
        tempo_bpm: 128.0,
        beats_per_bar: 4,
        beat_unit: 4,
        subdivision: ClickSubdivision::Eighth,
        accent_pattern: ClickAccentPattern::Custom,
        accent_gain_db: -3.0,
        normal_gain_db: -12.0,
        subdivision_gain_db: -18.0,
        count_in_bars: 2,
        pre_roll_bars: 1,
        custom_accent_mask: custom_mask,
    };
    assert!(matrix.set_metronome_config(metro).is_ok());
    assert_eq!(matrix.click_accent_gain_db_for_beat(1), -3.0);
    assert_eq!(matrix.click_accent_gain_db_for_beat(2), -12.0);
    assert_eq!(matrix.click_accent_gain_db_for_beat(3), -3.0);

    let route_drummer = BusClickRoute {
        cue_bus_id: CueBusId(2),
        mode: ClickRoutingMode::CountInAndRecord,
        gain_db: 0.0,
        pan: 0.0,
        accent_boost_db: 0.0,
        duck_during_talkback: true,
        muted: false,
    };
    assert!(matrix.set_bus_click_route(route_drummer).is_ok());
    assert!(!matrix.is_click_active_on_bus(CueBusId(2)));

    matrix.set_transport_state(TransportState {
        playing: true,
        recording: false,
        in_count_in: true,
        in_pre_roll: false,
        current_bar: 1,
        current_beat: 1,
    });
    assert!(matrix.is_click_active_on_bus(CueBusId(2)));
    let (cl_normal, _) = matrix.compute_click_gains_for_bus(CueBusId(2));
    assert!(cl_normal > 0.0);

    let mut targets = BTreeSet::new();
    targets.insert(CueBusId(2));
    let tb = TalkbackConfig {
        mode: TalkbackMode::Momentary,
        active: false,
        source_channel_id: Some(InputChannelId(1)),
        gain_db: 0.0,
        dim_amount_db: -18.0,
        mute_on_record: true,
        auto_engage_on_stop: true,
        target_buses: targets,
    };
    assert!(matrix.set_talkback_config(tb).is_ok());
    assert!(matches!(matrix.trigger_talkback(), Ok(true)));
    assert!(matrix.is_talkback_active_for_bus(CueBusId(2)));
    assert!(!matrix.is_talkback_active_for_bus(CueBusId(1)));
    let (cl_ducked, _) = matrix.compute_click_gains_for_bus(CueBusId(2));
    assert!(cl_ducked < cl_normal);

    matrix.set_transport_state(TransportState {
        playing: true,
        recording: true,
        in_count_in: false,
        in_pre_roll: false,
        current_bar: 2,
        current_beat: 1,
    });
    assert!(!matrix.is_talkback_active_for_bus(CueBusId(2)));
    assert!(matches!(matrix.trigger_talkback(), Ok(false)));

    matrix.set_transport_state(TransportState {
        playing: false,
        recording: false,
        in_count_in: false,
        in_pre_roll: false,
        current_bar: 2,
        current_beat: 1,
    });
    assert!(matrix.is_talkback_active_for_bus(CueBusId(2)));
    matrix.release_talkback();
    assert!(!matrix.is_talkback_active_for_bus(CueBusId(2)));
}

#[test]
fn dsp_plan_snapshots_diagnostics_and_bulk_controls() {
    let mut matrix = setup_studio_matrix();
    assert!(
        matrix
            .set_cell_gain_db(InputChannelId(1), CueBusId(1), -3.0)
            .is_ok()
    );
    assert!(
        matrix
            .set_cell_direct_mirror(InputChannelId(1), CueBusId(1), true)
            .is_ok()
    );
    assert!(
        matrix
            .set_channel_direct_monitor_mode(InputChannelId(1), DirectMonitorMode::HardwareDirect)
            .is_ok()
    );
    assert!(
        matrix
            .set_channel_record_arm(InputChannelId(1), true)
            .is_ok()
    );

    let plan = matrix.build_hardware_dsp_plan();
    assert_eq!(plan.active_crosspoints, 1);
    assert!(plan.estimated_dsp_load_pct > 0.0);
    assert!(plan.worst_case_latency_us > 0.0);
    assert!(plan.patches[0].direct_bypass_soft);

    let snap_id = match matrix.capture_snapshot("副歌监听预设") {
        Ok(id) => id,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(matches!(
        matrix.capture_snapshot("副歌监听预设"),
        Err(CueMatrixError::SnapshotNameDuplicate(_))
    ));
    assert!(matrix.rename_snapshot(snap_id, "主歌监听预设").is_ok());
    assert_eq!(matrix.list_snapshots().len(), 1);

    assert!(matrix.set_cue_bus_mute(CueBusId(1), true).is_ok());
    assert!(matrix.recall_snapshot(snap_id).is_ok());
    if let Some(bus1) = matrix.cue_bus(CueBusId(1)) {
        assert!(!bus1.muted);
    } else {
        assert!(false);
    }

    let diag = matrix.diagnostics();
    assert_eq!(diag.channel_summaries.len(), 4);
    assert_eq!(diag.bus_summaries.len(), 3);
    assert_eq!(diag.health.armed_channels, 1);
    assert_eq!(diag.health.interlocked_channels, 1);
    assert_eq!(diag.snapshot_count, 1);
    assert!(diag.audit_count > 0);

    matrix.mute_all_buses(true);
    matrix.reset_all_mutes_and_solos();
    matrix.disarm_all_channels();
    assert_eq!(matrix.generate_health_report().armed_channels, 0);
    assert!(matrix.delete_snapshot(snap_id).is_ok());
    matrix.clear_audit_log();
    assert!(matrix.audit_log().is_empty());
}

#[test]
fn error_messages_are_chinese_and_validation_catches_invalid_values() {
    let err = CueMatrixError::EchoInterlockViolation(InputChannelId(3));
    assert!(err.to_string().contains("防双耳回声"));
    let err2 = CueMatrixError::HardwareDspUnavailable(DeviceId(9));
    assert!(err2.to_string().contains("硬件 DSP"));
    let err3 = CueMatrixError::InternalInvariantViolation("状态不一致".to_string());
    assert!(err3.to_string().contains("不变量"));

    let mut matrix = setup_studio_matrix();
    assert!(
        matrix
            .set_cell_gain_db(InputChannelId(1), CueBusId(1), 50.0)
            .is_err()
    );
    assert!(
        matrix
            .set_cell_pan(InputChannelId(1), CueBusId(1), -2.0)
            .is_err()
    );
    assert!(matrix.set_cue_bus_master_gain(CueBusId(99), 0.0).is_err());
    assert!(matrix.set_cue_bus_dim(CueBusId(1), true, 3.0).is_err());
    assert!(
        matrix
            .set_cue_bus_talkback_receive(CueBusId(1), false)
            .is_ok()
    );
    assert!(
        matrix
            .set_channel_manual_mute(InputChannelId(1), true)
            .is_ok()
    );
    assert!(matrix.set_channel_solo(InputChannelId(2), true).is_ok());
    assert!(matrix.set_cue_bus_solo(CueBusId(1), true).is_ok());
    assert!(matrix.remove_cue_bus(CueBusId(3)).is_ok());
    assert_eq!(matrix.cue_buses().count(), 2);
}
