use std::collections::BTreeSet;

use super::{
    AutoMuteError, AutoMutePolicy, ChannelMonitorConfig, LoopRecordMonitorController, MonitorMode,
    MuteReason, TransportPhase,
};

#[test]
fn default_policy_validates_and_converts_frames() {
    let policy = AutoMutePolicy::default();
    assert!(policy.validate().is_ok());
    assert_eq!(policy.ms_to_frames(5.0), 240);
    assert_eq!(policy.ms_to_frames(8.0), 384);
    assert_eq!(policy.ms_to_frames(0.0), 0);
}

#[test]
fn invalid_policy_returns_chinese_errors() {
    let bad_sr = AutoMutePolicy {
        sample_rate_hz: 16_000,
        ..AutoMutePolicy::default()
    };
    let err = bad_sr.validate().err();
    assert_eq!(
        err,
        Some(AutoMuteError::InvalidSampleRate { rate_hz: 16_000 })
    );
    if let Some(e) = err {
        assert!(e.to_string().contains("采样率"));
    }

    let bad_fade = AutoMutePolicy {
        fade_out_ms: 80.0,
        ..AutoMutePolicy::default()
    };
    let err_fade = bad_fade.validate().err();
    assert!(matches!(
        err_fade,
        Some(AutoMuteError::InvalidFadeDuration { .. })
    ));
    if let Some(e) = err_fade {
        assert!(e.to_string().contains("淡出时长"));
    }
}

#[test]
fn auto_mode_mutes_on_playback_and_unmutes_on_loop_record() {
    let mut ctrl = match LoopRecordMonitorController::new(AutoMutePolicy::default()) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };
    let mut ch = ChannelMonitorConfig::new(1, MonitorMode::Auto);
    ch.record_armed = true;
    assert!(ctrl.upsert_channel(ch).is_ok());

    let stop_map = ctrl.evaluate_all(0.0);
    assert!(stop_map.is_ok());
    assert_eq!(ctrl.active_monitor_ids(), BTreeSet::from([1]));
    assert!(ctrl.muted_channel_ids().is_empty());

    assert!(
        ctrl.set_transport_phase(TransportPhase::LoopPlaying, 100.0)
            .is_ok()
    );
    let play_res = ctrl.evaluate_all(100.0);
    assert!(play_res.is_ok());
    assert_eq!(ctrl.muted_channel_ids(), BTreeSet::from([1]));
    if let Ok(map) = play_res
        && let Some(dec) = map.get(&1)
    {
        assert_eq!(dec.reason, MuteReason::PlaybackAutoMute);
        assert_eq!(dec.target_gain, 0.0);
        assert_eq!(dec.ramp_frames, 240);
    }

    assert!(
        ctrl.set_transport_phase(TransportPhase::LoopRecording, 200.0)
            .is_ok()
    );
    let rec_res = ctrl.evaluate_all(200.0);
    assert!(rec_res.is_ok());
    assert_eq!(ctrl.active_monitor_ids(), BTreeSet::from([1]));
    assert_eq!(ctrl.transitions().len(), 2);
}

#[test]
fn loop_wrap_guard_and_hold_cooldown_protect_transitions() {
    let mut ctrl = match LoopRecordMonitorController::new(AutoMutePolicy::default()) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };
    let mut ch = ChannelMonitorConfig::new(7, MonitorMode::Auto);
    ch.record_armed = true;
    assert!(ctrl.upsert_channel(ch).is_ok());
    assert!(
        ctrl.set_transport_phase(TransportPhase::LoopRecording, 10.0)
            .is_ok()
    );

    let epoch = ctrl.notify_loop_wrap(100.0);
    assert_eq!(epoch, Ok(1));
    let during_wrap = ctrl.evaluate_channel(7, 102.0);
    if let Ok(dec) = during_wrap {
        assert!(dec.effective_muted);
        assert_eq!(dec.reason, MuteReason::LoopWrapGuard);
        assert_eq!(dec.loop_wrap_epoch, 1);
    } else {
        assert!(false, "评估回卷保护失败");
    }

    let after_wrap = ctrl.evaluate_channel(7, 107.0);
    if let Ok(dec) = after_wrap {
        assert!(!dec.effective_muted);
        assert_eq!(dec.reason, MuteReason::None);
    } else {
        assert!(false, "评估回卷结束失败");
    }

    assert!(
        ctrl.set_transport_phase(TransportPhase::Stopped, 200.0)
            .is_ok()
    );
    let cooldown = ctrl.evaluate_channel(7, 210.0);
    if let Ok(dec) = cooldown {
        assert!(dec.effective_muted);
        assert_eq!(dec.reason, MuteReason::HoldCooldown);
    } else {
        assert!(false, "评估冷却期失败");
    }

    let after_cooldown = ctrl.evaluate_channel(7, 225.0);
    if let Ok(dec) = after_cooldown {
        assert!(!dec.effective_muted);
        assert_eq!(dec.reason, MuteReason::None);
    } else {
        assert!(false, "评估冷却结束失败");
    }
}

#[test]
fn feedback_protection_and_existing_clip_priority() {
    let mut ctrl = match LoopRecordMonitorController::new(AutoMutePolicy::default()) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };
    let mut ch_fb = ChannelMonitorConfig::new(2, MonitorMode::InputOnly);
    ch_fb.input_level_db = -1.5;
    ch_fb.manual_override_unmute = true;
    assert!(ctrl.upsert_channel(ch_fb).is_ok());

    let mut ch_clip = ChannelMonitorConfig::new(3, MonitorMode::TapeStyle);
    ch_clip.record_armed = true;
    ch_clip.has_existing_clip_at_playhead = true;
    assert!(ctrl.upsert_channel(ch_clip).is_ok());

    assert!(
        ctrl.set_transport_phase(TransportPhase::LoopPlaying, 50.0)
            .is_ok()
    );
    let map = ctrl.evaluate_all(50.0);
    assert!(map.is_ok());
    if let Ok(m) = map {
        assert_eq!(
            m.get(&2).map(|d| d.reason),
            Some(MuteReason::FeedbackProtection)
        );
        assert_eq!(
            m.get(&3).map(|d| d.reason),
            Some(MuteReason::ExistingClipOverlap)
        );
    }
}

#[test]
fn non_monotonic_timestamp_and_missing_channel_error() {
    let mut ctrl = match LoopRecordMonitorController::new(AutoMutePolicy::default()) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };
    assert!(
        ctrl.set_transport_phase(TransportPhase::Playing, 100.0)
            .is_ok()
    );
    let err = ctrl.set_transport_phase(TransportPhase::Stopped, 99.0);
    assert!(matches!(
        err,
        Err(AutoMuteError::NonMonotonicTimestamp { .. })
    ));
    let missing = ctrl.evaluate_channel(999, 120.0);
    assert_eq!(
        missing,
        Err(AutoMuteError::ChannelNotFound { channel_id: 999 })
    );
}

#[test]
fn remove_channel_and_summary_counts() {
    let mut ctrl = match LoopRecordMonitorController::new(AutoMutePolicy::default()) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };
    let mut ch1 = ChannelMonitorConfig::new(10, MonitorMode::Auto);
    ch1.record_armed = true;
    let ch2 = ChannelMonitorConfig::new(11, MonitorMode::Off);
    assert!(ctrl.upsert_channel(ch1).is_ok());
    assert!(ctrl.upsert_channel(ch2).is_ok());
    assert!(ctrl.evaluate_all(0.0).is_ok());

    let sum = ctrl.summary();
    assert_eq!(sum.total_channels, 2);
    assert_eq!(sum.armed_channels, 1);
    assert_eq!(sum.active_monitor_channels, 1);
    assert_eq!(sum.muted_channels, 1);

    assert!(ctrl.remove_channel(11).is_ok());
    assert_eq!(ctrl.summary().total_channels, 1);
    assert!(ctrl.muted_channel_ids().is_empty());
}
