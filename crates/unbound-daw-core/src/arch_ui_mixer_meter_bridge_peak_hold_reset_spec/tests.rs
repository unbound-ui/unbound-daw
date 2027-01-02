use super::{
    BridgeColumnLayout, ChannelMeterState, ChannelRole, ClipSeverity, MeterBridgeError,
    MeterBridgeSpec, MeterBridgeViewport, MeterReading, MeterRect, MeterScaleSpec,
    MeterScaleStandard, MeterZoneColor, PeakHoldConfig, PeakHoldMode, ResetScope,
};

fn build_demo_bridge(bank_size: usize) -> MeterBridgeSpec {
    let columns = vec![
        BridgeColumnLayout {
            group_id: "tracks".to_string(),
            title_zh: "分轨区".to_string(),
            ordered_roles: vec![ChannelRole::Audio, ChannelRole::Instrument],
            column_width_px: 20.0,
            column_gap_px: 4.0,
            show_ruler_left: true,
            show_ruler_right: false,
        },
        BridgeColumnLayout {
            group_id: "master".to_string(),
            title_zh: "母带区".to_string(),
            ordered_roles: vec![ChannelRole::Bus, ChannelRole::Master],
            column_width_px: 24.0,
            column_gap_px: 6.0,
            show_ruler_left: false,
            show_ruler_right: true,
        },
    ];
    let viewport = MeterBridgeViewport::default_desktop(bank_size);
    assert!(viewport.is_ok());
    let viewport = match viewport {
        Ok(v) => v,
        Err(e) => return dummy_bridge_after_err(e),
    };
    let mut bridge = match MeterBridgeSpec::new(
        "主混音台电平表桥",
        PeakHoldConfig::default_studio(),
        MeterScaleSpec::for_standard(MeterScaleStandard::DigitalPeak),
        viewport,
        columns,
    ) {
        Ok(b) => b,
        Err(e) => return dummy_bridge_after_err(e),
    };
    let ch1 = ChannelMeterState::new("kick", "底鼓", ChannelRole::Audio, "tracks", 1, -60.0);
    let ch2 = ChannelMeterState::new("snare", "军鼓", ChannelRole::Audio, "tracks", 1, -60.0);
    let ch3 = ChannelMeterState::new(
        "synth",
        "合成器",
        ChannelRole::Instrument,
        "tracks",
        2,
        -60.0,
    );
    let ch4 = ChannelMeterState::new("main", "主输出", ChannelRole::Master, "master", 2, -60.0);
    for res in [ch1, ch2, ch3, ch4] {
        assert!(res.is_ok());
        if let Ok(ch) = res {
            assert!(bridge.add_channel(ch).is_ok());
        }
    }
    bridge
}

fn dummy_bridge_after_err(_err: MeterBridgeError) -> MeterBridgeSpec {
    let fallback_col = BridgeColumnLayout {
        group_id: "fallback".to_string(),
        title_zh: "回退".to_string(),
        ordered_roles: vec![ChannelRole::Master],
        column_width_px: 20.0,
        column_gap_px: 0.0,
        show_ruler_left: false,
        show_ruler_right: false,
    };
    let vp = MeterBridgeViewport {
        total_width_px: 100.0,
        total_height_px: 100.0,
        ruler_width_px: 0.0,
        group_gap_px: 0.0,
        bank_size: 1,
        active_bank_index: 0,
    };
    match MeterBridgeSpec::new(
        "回退",
        PeakHoldConfig::default_studio(),
        MeterScaleSpec::for_standard(MeterScaleStandard::DigitalPeak),
        vp,
        vec![fallback_col],
    ) {
        Ok(b) => b,
        Err(_) => loop {},
    }
}

#[test]
fn test_multi_column_layout_and_bank_paging() {
    let mut bridge = build_demo_bridge(2);
    assert_eq!(bridge.total_banks(), 2);

    let snap0 = bridge.build_snapshot();
    assert_eq!(snap0.active_bank_index, 0);
    assert_eq!(snap0.total_banks, 2);
    assert_eq!(snap0.columns.len(), 1);
    assert_eq!(snap0.columns[0].group_id, "tracks");
    assert_eq!(snap0.columns[0].slots.len(), 2);
    assert!(!snap0.columns[0].left_ruler_ticks.is_empty());
    assert!(snap0.columns[0].right_ruler_ticks.is_empty());

    assert!(bridge.set_active_bank(1).is_ok());
    let snap1 = bridge.build_snapshot();
    assert_eq!(snap1.active_bank_index, 1);
    assert_eq!(snap1.columns.len(), 2);
    assert_eq!(snap1.columns[0].group_id, "tracks");
    assert_eq!(snap1.columns[0].slots.len(), 1);
    assert_eq!(snap1.columns[1].group_id, "master");
    assert_eq!(snap1.columns[1].slots.len(), 1);
    assert!(!snap1.columns[1].right_ruler_ticks.is_empty());

    assert!(bridge.set_active_bank(99).is_ok());
    assert_eq!(bridge.build_snapshot().active_bank_index, 1);
}

#[test]
fn test_peak_hold_timer_and_decay_rate() {
    let mut bridge = build_demo_bridge(8);
    let r1 = MeterReading {
        timestamp_ms: 1000,
        instant_db: -6.0,
        rms_db: -12.0,
        true_peak_db: -5.8,
        sample_clip_count: 0,
    };
    assert!(bridge.push_reading("kick", &r1).is_ok());
    let ch = bridge.channel("kick");
    assert!(ch.is_some());
    if let Some(c) = ch {
        assert!((c.peak_hold_db - (-5.8)).abs() < 1e-4);
        assert_eq!(c.peak_hold_remaining_ms, 1500);
    }

    assert!(bridge.advance_all_idle(2000).is_ok());
    if let Some(c) = bridge.channel("kick") {
        assert!((c.peak_hold_db - (-5.8)).abs() < 1e-4);
        assert_eq!(c.peak_hold_remaining_ms, 500);
    }

    assert!(bridge.advance_all_idle(3000).is_ok());
    if let Some(c) = bridge.channel("kick") {
        assert_eq!(c.peak_hold_remaining_ms, 0);
        assert!((c.peak_hold_db - (-14.8)).abs() < 1e-4);
    }
}

#[test]
fn test_infinite_peak_hold_mode_locks_until_reset() {
    let mut bridge = build_demo_bridge(8);
    assert!(bridge.set_peak_hold_mode(PeakHoldMode::Infinite).is_ok());

    let r1 = MeterReading {
        timestamp_ms: 100,
        instant_db: -3.0,
        rms_db: -9.0,
        true_peak_db: -2.5,
        sample_clip_count: 0,
    };
    assert!(bridge.push_reading("snare", &r1).is_ok());
    assert!(bridge.advance_all_idle(10_000).is_ok());

    if let Some(c) = bridge.channel("snare") {
        assert!(c.peak_hold_locked_infinite);
        assert!((c.peak_hold_db - (-2.5)).abs() < 1e-4);
        assert!(c.instant_db < -50.0);
    }

    assert!(bridge.reset_channel("snare", ResetScope::PeakOnly).is_ok());
    if let Some(c) = bridge.channel("snare") {
        assert!((c.peak_hold_db - (-60.0)).abs() < 1e-4);
        assert!(!c.peak_hold_locked_infinite);
    }
}

#[test]
fn test_clip_latch_distinguishes_sample_and_true_peak() {
    let mut bridge = build_demo_bridge(8);
    let sample_clip = MeterReading {
        timestamp_ms: 500,
        instant_db: 0.4,
        rms_db: -8.0,
        true_peak_db: 0.6,
        sample_clip_count: 3,
    };
    let true_peak_only = MeterReading {
        timestamp_ms: 600,
        instant_db: -0.3,
        rms_db: -9.0,
        true_peak_db: 0.2,
        sample_clip_count: 0,
    };
    assert!(bridge.push_reading("kick", &sample_clip).is_ok());
    assert!(bridge.push_reading("main", &true_peak_only).is_ok());
    assert_eq!(
        bridge.alarm_summary().highest_peak_channel_id.as_deref(),
        Some("kick")
    );
    assert!(bridge.advance_all_idle(5000).is_ok());

    let summary = bridge.alarm_summary();
    assert_eq!(summary.active_clip_channels.len(), 2);
    assert!(summary.sample_clip_channels.contains("kick"));
    assert!(summary.true_peak_channels.contains("main"));
    assert_eq!(summary.total_clip_events, 4);

    if let Some(kick) = bridge.channel("kick") {
        assert_eq!(kick.clip_latch.severity, Some(ClipSeverity::SampleClip));
        assert!(kick.clip_latch.latched);
    }
    if let Some(main) = bridge.channel("main") {
        assert_eq!(main.clip_latch.severity, Some(ClipSeverity::TruePeakOver));
        assert!(main.clip_latch.latched);
    }
}

#[test]
fn test_single_group_and_global_reset_audit() {
    let mut bridge = build_demo_bridge(8);
    let hot = MeterReading {
        timestamp_ms: 200,
        instant_db: 0.5,
        rms_db: -7.0,
        true_peak_db: 0.8,
        sample_clip_count: 2,
    };
    assert!(bridge.push_reading("kick", &hot).is_ok());
    assert!(bridge.push_reading("snare", &hot).is_ok());
    assert!(bridge.push_reading("main", &hot).is_ok());

    assert!(bridge.reset_channel("kick", ResetScope::ClipOnly).is_ok());
    if let Some(kick) = bridge.channel("kick") {
        assert!(!kick.clip_latch.latched);
        assert!((kick.peak_hold_db - 0.8).abs() < 1e-4);
    }

    let group_reset = bridge.reset_group("tracks", ResetScope::PeakAndClip);
    assert_eq!(group_reset, Ok(3));
    if let Some(snare) = bridge.channel("snare") {
        assert!(!snare.clip_latch.latched);
        assert!((snare.peak_hold_db - (-60.0)).abs() < 1e-4);
    }
    if let Some(main) = bridge.channel("main") {
        assert!(main.clip_latch.latched);
    }

    let all_reset = bridge.reset_all(ResetScope::PeakAndClip);
    assert_eq!(all_reset, 4);
    assert!(bridge.alarm_summary().active_clip_channels.is_empty());
    assert_eq!(bridge.reset_log().len(), 3);
}

#[test]
fn test_scale_ruler_mapping_and_zone_colors() {
    let rect = MeterRect {
        x: 0.0,
        y: 0.0,
        width: 30.0,
        height: 200.0,
    };
    for standard in [
        MeterScaleStandard::DigitalPeak,
        MeterScaleStandard::K14,
        MeterScaleStandard::K20,
        MeterScaleStandard::BroadcastEbu,
        MeterScaleStandard::Linear,
    ] {
        let spec = MeterScaleSpec::for_standard(standard);
        assert!(spec.validate().is_ok());
        for db in [spec.min_db, -18.0, -6.0, 0.0] {
            let norm = spec.db_to_normalized(db);
            assert!((0.0..=1.0).contains(&norm));
            let recovered = spec.normalized_to_db(norm);
            assert!((recovered - db).abs() < 0.05);
        }
        let ticks = spec.build_ruler_ticks(rect);
        assert!(!ticks.is_empty());
    }

    let digital = MeterScaleSpec::for_standard(MeterScaleStandard::DigitalPeak);
    assert_eq!(digital.classify_zone(-60.0, false), MeterZoneColor::Silent);
    assert_eq!(
        digital.classify_zone(-30.0, false),
        MeterZoneColor::SafeGreen
    );
    assert_eq!(
        digital.classify_zone(-12.0, false),
        MeterZoneColor::NominalYellow
    );
    assert_eq!(
        digital.classify_zone(-3.0, false),
        MeterZoneColor::HeadroomOrange
    );
    assert_eq!(
        digital.classify_zone(-0.5, false),
        MeterZoneColor::DangerRed
    );
    assert_eq!(
        digital.classify_zone(-24.0, true),
        MeterZoneColor::ClipAlert
    );
}

#[test]
fn test_error_messages_are_chinese_and_validation_rejects_bad_inputs() {
    let bad_vp = MeterBridgeViewport::default_desktop(0);
    assert!(bad_vp.is_err());
    if let Err(err) = bad_vp {
        assert!(err.to_string().contains("单页通道数"));
    }

    let bad_cfg = PeakHoldConfig {
        mode: PeakHoldMode::Timed,
        hold_duration_ms: 0,
        decay_rate_db_per_sec: 12.0,
        ballistic_fall_db_per_sec: 12.0,
        clip_threshold_db: 0.0,
        true_peak_alert_enabled: true,
    };
    assert!(bad_cfg.validate().is_err());
    if let Err(err) = bad_cfg.validate() {
        assert!(err.to_string().contains("峰值保持时长"));
    }

    let mut bridge = build_demo_bridge(4);
    let out_of_order_first = MeterReading {
        timestamp_ms: 1000,
        instant_db: -10.0,
        rms_db: -14.0,
        true_peak_db: -9.5,
        sample_clip_count: 0,
    };
    let out_of_order_second = MeterReading {
        timestamp_ms: 500,
        instant_db: -8.0,
        rms_db: -12.0,
        true_peak_db: -7.5,
        sample_clip_count: 0,
    };
    assert!(bridge.push_reading("kick", &out_of_order_first).is_ok());
    let err = bridge.push_reading("kick", &out_of_order_second);
    assert!(err.is_err());
    if let Err(e) = err {
        assert!(e.to_string().contains("时间戳顺序错误"));
    }
    assert!(bridge.channel("missing").is_none());
    let missing_err = bridge.reset_channel("missing", ResetScope::PeakAndClip);
    assert!(missing_err.is_err());
    if let Err(e) = missing_err {
        assert!(e.to_string().contains("未找到指定通道"));
    }
}
