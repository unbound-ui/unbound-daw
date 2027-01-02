use super::*;

#[test]
fn tap_point_metadata_and_stage_selection() -> Result<(), MeterTapError> {
    assert!(!MeterTapPoint::PreFx.includes_fx());
    assert!(!MeterTapPoint::PreFx.includes_fader());
    assert!(!MeterTapPoint::PreFx.includes_mute());

    assert!(MeterTapPoint::PreFader.includes_fx());
    assert!(!MeterTapPoint::PreFader.includes_fader());
    assert!(!MeterTapPoint::PreFader.includes_mute());

    assert!(MeterTapPoint::PostFader.includes_fx());
    assert!(MeterTapPoint::PostFader.includes_fader());
    assert!(MeterTapPoint::PostFader.includes_mute());

    let stages = ChannelSignalStages {
        pre_fx_linear: 0.25,
        pre_fader_linear: 0.5,
        post_fader_linear: 0.9,
        post_fader_muted: true,
        fx_bypassed: true,
        duration_samples: 480,
    };
    stages.validate()?;
    assert!((stages.select_linear(MeterTapPoint::PreFx) - 0.25).abs() < 1e-9);
    assert!((stages.select_linear(MeterTapPoint::PreFader) - 0.25).abs() < 1e-9);
    assert!((stages.select_linear(MeterTapPoint::PostFader) - 0.0).abs() < 1e-9);

    let active_stages = ChannelSignalStages {
        fx_bypassed: false,
        post_fader_muted: false,
        ..stages
    };
    assert!((active_stages.select_linear(MeterTapPoint::PreFader) - 0.5).abs() < 1e-9);
    assert!((active_stages.select_linear(MeterTapPoint::PostFader) - 0.9).abs() < 1e-9);
    Ok(())
}

#[test]
fn config_validation_rejects_invalid_values() {
    let mut cfg = default_ballistics_config();
    cfg.sample_rate_hz = 8_000;
    assert!(matches!(
        cfg.validate(),
        Err(MeterTapError::InvalidConfig(_))
    ));

    let mut cfg = default_ballistics_config();
    cfg.peak_decay_db_per_sec = f64::NAN;
    assert!(matches!(
        cfg.validate(),
        Err(MeterTapError::InvalidConfig(_))
    ));

    let mut cfg = default_ballistics_config();
    cfg.min_display_db = -20.0;
    cfg.max_display_db = -30.0;
    assert!(matches!(
        cfg.validate(),
        Err(MeterTapError::InvalidConfig(_))
    ));

    let mut cfg = default_ballistics_config();
    cfg.clip_reset_mode = ClipResetMode::AutoAfterHoldMs(50);
    assert!(matches!(
        cfg.validate(),
        Err(MeterTapError::InvalidConfig(_))
    ));
}

#[test]
fn peak_hold_and_decay_ballistics() -> Result<(), MeterTapError> {
    let mut cfg = default_ballistics_config();
    cfg.sample_rate_hz = 48_000;
    cfg.peak_hold_ms = 1_000;
    cfg.peak_decay_db_per_sec = 20.0;

    let mut bank = MixerMeterTapBank::new(cfg)?;
    bank.register_channel(1, "主唱".to_string(), Some(MeterTapPoint::PostFader))?;

    let hot = ChannelSignalStages {
        pre_fx_linear: 0.5,
        pre_fader_linear: 0.5,
        post_fader_linear: 0.5,
        post_fader_muted: false,
        fx_bypassed: false,
        duration_samples: 4_800,
    };
    let s1 = bank.ingest_block(1, &hot)?;
    let expected_peak = linear_to_db(0.5, -96.0, 12.0);
    assert!((s1.peak_hold_db - expected_peak).abs() < 1e-6);
    assert!((s1.peak_hold_remaining_ms - 1_000.0).abs() < 1e-6);

    let quiet = ChannelSignalStages {
        pre_fx_linear: 0.0,
        pre_fader_linear: 0.0,
        post_fader_linear: 0.0,
        post_fader_muted: false,
        fx_bypassed: false,
        duration_samples: 24_000,
    };
    let s2 = bank.ingest_block(1, &quiet)?;
    assert!((s2.peak_hold_db - expected_peak).abs() < 1e-6);
    assert!((s2.peak_hold_remaining_ms - 500.0).abs() < 1e-6);

    let s3 = bank.ingest_block(1, &quiet)?;
    assert!((s3.peak_hold_db - expected_peak).abs() < 1e-6);
    assert!((s3.peak_hold_remaining_ms - 0.0).abs() < 1e-6);

    let s4 = bank.ingest_block(1, &quiet)?;
    assert!((s4.peak_hold_db - (expected_peak - 10.0)).abs() < 1e-6);
    Ok(())
}

#[test]
fn tap_switching_records_history_and_clears_when_requested() -> Result<(), MeterTapError> {
    let mut bank = MixerMeterTapBank::new(default_ballistics_config())?;
    bank.register_channel(10, "吉他".to_string(), Some(MeterTapPoint::PreFx))?;

    let clip_block = ChannelSignalStages {
        pre_fx_linear: 1.5,
        pre_fader_linear: 0.5,
        post_fader_linear: 0.5,
        post_fader_muted: false,
        fx_bypassed: false,
        duration_samples: 480,
    };
    let state = bank.ingest_block(10, &clip_block)?;
    assert!(state.clip_latched);

    let blocked = bank.switch_tap(10, MeterTapPoint::PreFx, false, false);
    assert!(matches!(
        blocked,
        Err(MeterTapError::TapTransitionBlocked { channel_id: 10, .. })
    ));

    let ev = bank.switch_tap(10, MeterTapPoint::PreFader, true, true)?;
    assert_eq!(ev.from_tap, MeterTapPoint::PreFx);
    assert_eq!(ev.to_tap, MeterTapPoint::PreFader);
    assert!(ev.cleared_peak_hold);
    assert!(ev.cleared_clip_latch);

    let after = bank.channel_state(10)?;
    assert!(!after.clip_latched);
    assert!((after.peak_hold_db - -96.0).abs() < 1e-6);
    assert_eq!(bank.switch_history().len(), 1);
    Ok(())
}

#[test]
fn clip_latch_reset_modes_and_snapshot() -> Result<(), MeterTapError> {
    let mut cfg = default_ballistics_config();
    cfg.clip_reset_mode = ClipResetMode::ManualAndTransportStart;
    cfg.clip_latch_min_samples = 60;
    let mut bank = MixerMeterTapBank::new(cfg)?;
    bank.register_channel(1, "鼓组".to_string(), Some(MeterTapPoint::PreFader))?;
    bank.register_channel(2, "贝斯".to_string(), Some(MeterTapPoint::PostFader))?;

    let short_over = ChannelSignalStages {
        pre_fx_linear: 1.2,
        pre_fader_linear: 1.2,
        post_fader_linear: 1.2,
        post_fader_muted: false,
        fx_bypassed: false,
        duration_samples: 30,
    };
    assert!(!bank.ingest_block(1, &short_over)?.clip_latched);
    assert!(bank.ingest_block(1, &short_over)?.clip_latched);
    assert_eq!(bank.latched_channels().len(), 1);

    let report = bank.notify_transport_start();
    assert_eq!(report.cleared_clip_count, 1);
    assert_eq!(report.reset_channel_ids, vec![1]);
    assert!(bank.latched_channels().is_empty());

    let mut auto_cfg = default_ballistics_config();
    auto_cfg.sample_rate_hz = 48_000;
    auto_cfg.clip_reset_mode = ClipResetMode::AutoAfterHoldMs(500);
    let mut auto_bank = MixerMeterTapBank::new(auto_cfg)?;
    auto_bank.register_channel(7, "合成器".to_string(), None)?;
    auto_bank.ingest_block(7, &short_over)?;
    assert!(auto_bank.channel_state(7)?.clip_latched);

    let quiet_300ms = ChannelSignalStages {
        pre_fx_linear: 0.1,
        pre_fader_linear: 0.1,
        post_fader_linear: 0.1,
        post_fader_muted: false,
        fx_bypassed: false,
        duration_samples: 14_400,
    };
    assert!(auto_bank.ingest_block(7, &quiet_300ms)?.clip_latched);
    assert!(!auto_bank.ingest_block(7, &quiet_300ms)?.clip_latched);

    let snap = bank.snapshot();
    assert_eq!(snap.active_clip_count, 0);
    assert_eq!(snap.tap_distribution.get("pre_fader"), Some(&1));
    assert_eq!(snap.tap_distribution.get("post_fader"), Some(&1));
    Ok(())
}

#[test]
fn reset_all_and_switch_all_cover_every_channel() -> Result<(), MeterTapError> {
    let mut bank = MixerMeterTapBank::new(default_ballistics_config())?;
    bank.register_channel(1, "轨道一".to_string(), Some(MeterTapPoint::PreFx))?;
    bank.register_channel(2, "轨道二".to_string(), Some(MeterTapPoint::PostFader))?;

    let hot = ChannelSignalStages {
        pre_fx_linear: 2.0,
        pre_fader_linear: 2.0,
        post_fader_linear: 2.0,
        post_fader_muted: false,
        fx_bypassed: false,
        duration_samples: 240,
    };
    bank.ingest_block(1, &hot)?;
    bank.ingest_block(2, &hot)?;
    assert_eq!(bank.latched_channels().len(), 2);

    let events = bank.switch_all_taps(MeterTapPoint::PreFader, false, false);
    assert_eq!(events.len(), 2);

    let report = bank.reset_all_clips(true);
    assert_eq!(report.cleared_clip_count, 2);
    assert_eq!(report.cleared_peak_count, 2);
    assert!(bank.latched_channels().is_empty());

    let removed = bank.remove_channel(1)?;
    assert_eq!(removed.channel_id, 1);
    assert!(matches!(
        bank.channel_state(1),
        Err(MeterTapError::ChannelNotFound(1))
    ));
    Ok(())
}

#[test]
fn error_messages_are_chinese() {
    let e1 = MeterTapError::ChannelNotFound(42).to_string();
    assert!(e1.contains("未找到通道"));
    let e2 = MeterTapError::DuplicateChannel(3).to_string();
    assert!(e2.contains("已存在"));
    let e3 = MeterTapError::TapTransitionBlocked {
        channel_id: 5,
        reason: "原因".to_string(),
    }
    .to_string();
    assert!(e3.contains("切换采样点被阻止"));
}
