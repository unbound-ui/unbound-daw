use std::collections::{BTreeMap, BTreeSet};

use super::{
    BallisticsProfile, ChannelMeterConfig, ChannelMeterSample, ChannelMeterState, ConsoleMeterBank,
    KSystemScale, MeterSpecError, MeterTapPoint, MeterZone, TapSwitchPolicy,
};

fn approx_eq(a: f64, b: f64, eps: f64) -> bool {
    (a - b).abs() <= eps
}

#[test]
fn k_system_offsets_and_zones() {
    assert!(approx_eq(KSystemScale::K12.reference_dbfs(), -12.0, 1e-9));
    assert!(approx_eq(KSystemScale::K14.reference_dbfs(), -14.0, 1e-9));
    assert!(approx_eq(KSystemScale::K20.reference_dbfs(), -20.0, 1e-9));

    assert!(approx_eq(KSystemScale::K14.dbfs_to_k(-14.0), 0.0, 1e-9));
    assert!(approx_eq(KSystemScale::K14.k_to_dbfs(0.0), -14.0, 1e-9));
    assert!(approx_eq(KSystemScale::K20.dbfs_to_k(-16.0), 4.0, 1e-9));
    assert!(approx_eq(KSystemScale::K12.headroom_db(), 12.0, 1e-9));

    assert_eq!(
        KSystemScale::K14.classify_zone(-15.0, 0.0),
        MeterZone::Green
    );
    assert_eq!(
        KSystemScale::K14.classify_zone(-12.0, 0.0),
        MeterZone::Amber
    );
    assert_eq!(KSystemScale::K14.classify_zone(-8.0, 0.0), MeterZone::Red);
    assert_eq!(KSystemScale::K14.classify_zone(0.0, 0.0), MeterZone::Over);
}

#[test]
fn pre_fader_vs_post_fader_and_mute() -> Result<(), MeterSpecError> {
    let mut cfg = ChannelMeterConfig::new("ch_vocal", KSystemScale::K14);
    cfg.fader_gain_db = -6.0;
    cfg.tap_point = MeterTapPoint::PreFader;
    let mut state = ChannelMeterState::new(cfg)?;

    let sample = ChannelMeterSample {
        pre_fader_peak_dbfs: -10.0,
        pre_fader_rms_dbfs: -18.0,
        dt_ms: 20.0,
    };

    let pre_frame = state.apply_sample(&sample)?;
    assert_eq!(pre_frame.tap_point, MeterTapPoint::PreFader);
    assert!(approx_eq(pre_frame.instant_peak_dbfs, -10.0, 1e-9));
    assert!(approx_eq(pre_frame.instant_peak_k, 4.0, 1e-9));

    state.set_switch_policy(TapSwitchPolicy::ClearPeakHold);
    assert!(state.switch_tap_point(MeterTapPoint::PostFader));
    let post_frame = state.apply_sample(&sample)?;
    assert!(approx_eq(post_frame.instant_peak_dbfs, -16.0, 1e-9));
    assert!(approx_eq(post_frame.peak_hold_dbfs, -16.0, 1e-9));

    state.set_muted(true);
    let muted_frame = state.apply_sample(&sample)?;
    assert!(approx_eq(muted_frame.instant_peak_dbfs, -72.0, 1e-9));
    Ok(())
}

#[test]
fn switch_policy_preserve_and_release() -> Result<(), MeterSpecError> {
    let mut cfg = ChannelMeterConfig::new("ch_drum", KSystemScale::K20);
    cfg.fader_gain_db = -10.0;
    cfg.tap_point = MeterTapPoint::PreFader;
    cfg.switch_policy = TapSwitchPolicy::PreservePeakHold;
    let mut state = ChannelMeterState::new(cfg)?;

    let loud = ChannelMeterSample {
        pre_fader_peak_dbfs: -6.0,
        pre_fader_rms_dbfs: -16.0,
        dt_ms: 10.0,
    };
    let quiet = ChannelMeterSample {
        pre_fader_peak_dbfs: -30.0,
        pre_fader_rms_dbfs: -36.0,
        dt_ms: 100.0,
    };

    state.apply_sample(&loud)?;
    assert!(state.switch_tap_point(MeterTapPoint::PostFader));
    let after_preserve = state.apply_sample(&quiet)?;
    assert!(approx_eq(after_preserve.peak_hold_dbfs, -6.0, 1e-9));
    assert!(after_preserve.hold_remaining_ms > 1000.0);

    state.set_switch_policy(TapSwitchPolicy::ReleasePeakHold);
    assert!(state.switch_tap_point(MeterTapPoint::PreFader));
    let after_release = state.apply_sample(&quiet)?;
    assert!(approx_eq(after_release.hold_remaining_ms, 0.0, 1e-9));
    assert!(after_release.peak_hold_dbfs < -6.0);
    Ok(())
}

#[test]
fn peak_hold_and_decay_ballistics() -> Result<(), MeterSpecError> {
    let mut cfg = ChannelMeterConfig::new("ch_bass", KSystemScale::K12);
    cfg.ballistics = BallisticsProfile {
        peak_attack_ms: 0.0,
        peak_decay_db_per_sec: 10.0,
        peak_hold_ms: 500.0,
        rms_window_ms: 600.0,
        clip_threshold_dbfs: 0.0,
    };
    let mut state = ChannelMeterState::new(cfg)?;

    let spike = ChannelMeterSample {
        pre_fader_peak_dbfs: -4.0,
        pre_fader_rms_dbfs: -14.0,
        dt_ms: 10.0,
    };
    let drop = ChannelMeterSample {
        pre_fader_peak_dbfs: -40.0,
        pre_fader_rms_dbfs: -46.0,
        dt_ms: 500.0,
    };

    let f1 = state.apply_sample(&spike)?;
    assert!(approx_eq(f1.peak_hold_dbfs, -4.0, 1e-9));
    assert!(approx_eq(f1.hold_remaining_ms, 500.0, 1e-9));

    let f2 = state.apply_sample(&drop)?;
    assert!(approx_eq(f2.peak_hold_dbfs, -4.0, 1e-9));
    assert!(approx_eq(f2.hold_remaining_ms, 0.0, 1e-9));
    assert!(approx_eq(f2.ballistic_peak_dbfs, -9.0, 1e-9));

    let f3 = state.apply_sample(&drop)?;
    assert!(approx_eq(f3.peak_hold_dbfs, -9.0, 1e-9));
    assert!(approx_eq(f3.ballistic_peak_dbfs, -14.0, 1e-9));
    Ok(())
}

#[test]
fn validation_rejects_bad_inputs_in_chinese() {
    let empty_cfg = ChannelMeterConfig::new("   ", KSystemScale::K14);
    match ChannelMeterState::new(empty_cfg) {
        Err(err) => assert!(err.to_string().contains("通道标识不能为空")),
        Ok(_) => assert!(false, "应当拒绝空通道标识"),
    }

    let mut bad_ballistics = ChannelMeterConfig::new("ch_1", KSystemScale::K14);
    bad_ballistics.ballistics.peak_decay_db_per_sec = 0.0;
    match ChannelMeterState::new(bad_ballistics) {
        Err(err) => assert!(err.to_string().contains("峰值衰减速率")),
        Ok(_) => assert!(false, "应当拒绝非法衰减速率"),
    }

    let cfg = ChannelMeterConfig::new("ch_1", KSystemScale::K14);
    if let Ok(mut state) = ChannelMeterState::new(cfg) {
        let inverted = ChannelMeterSample {
            pre_fader_peak_dbfs: -20.0,
            pre_fader_rms_dbfs: -10.0,
            dt_ms: 10.0,
        };
        match state.apply_sample(&inverted) {
            Err(err) => assert!(err.to_string().contains("RMS 电平不能高于瞬时峰值电平")),
            Ok(_) => assert!(false, "应当拒绝 RMS 高于峰值"),
        }
    } else {
        assert!(false, "合法配置不应初始化失败");
    }
}

#[test]
fn console_bank_routing_clip_and_summary() -> Result<(), MeterSpecError> {
    let mut bank = ConsoleMeterBank::new();
    match bank.summary() {
        Err(MeterSpecError::EmptyBank) => {}
        _ => assert!(false, "空表头组应当返回 EmptyBank"),
    }

    let mut ch1 = ChannelMeterConfig::new("01_kick", KSystemScale::K14);
    ch1.tap_point = MeterTapPoint::PreFader;
    let mut ch2 = ChannelMeterConfig::new("02_snare", KSystemScale::K14);
    ch2.tap_point = MeterTapPoint::PostFader;

    bank.register_channel(ch1)?;
    bank.register_channel(ch2)?;

    let mut samples = BTreeMap::new();
    samples.insert(
        "01_kick".to_owned(),
        ChannelMeterSample {
            pre_fader_peak_dbfs: -18.0,
            pre_fader_rms_dbfs: -24.0,
            dt_ms: 20.0,
        },
    );
    samples.insert(
        "02_snare".to_owned(),
        ChannelMeterSample {
            pre_fader_peak_dbfs: 0.5,
            pre_fader_rms_dbfs: -10.0,
            dt_ms: 20.0,
        },
    );

    let frames = bank.process_frame(&samples)?;
    assert_eq!(frames.len(), 2);

    let mut expected_clips = BTreeSet::new();
    expected_clips.insert("02_snare".to_owned());
    assert_eq!(bank.clipped_channels(), expected_clips);
    assert_eq!(bank.channels_in_zone(MeterZone::Over), expected_clips);

    let summary = bank.summary()?;
    assert_eq!(summary.channel_count, 2);
    assert_eq!(summary.pre_fader_count, 1);
    assert_eq!(summary.post_fader_count, 1);
    assert_eq!(summary.loudest_channel_id, "02_snare");

    let changed = bank.switch_all_taps(MeterTapPoint::PreFader);
    assert_eq!(changed, 1);
    bank.set_global_scale(KSystemScale::K20);
    if let Some(snare) = bank.channel("02_snare") {
        assert_eq!(snare.config().scale, KSystemScale::K20);
    } else {
        assert!(false, "应当找到 02_snare");
    }

    bank.clear_all_clips();
    assert!(bank.clipped_channels().is_empty());
    Ok(())
}
