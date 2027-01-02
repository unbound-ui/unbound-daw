use super::*;
use std::collections::BTreeSet;

fn stereo_channels() -> BTreeSet<ChannelRole> {
    let mut set = BTreeSet::new();
    set.insert(ChannelRole::Left);
    set.insert(ChannelRole::Right);
    set
}

#[test]
fn policy_validation_accepts_broadcast_default_and_rejects_bad_values() {
    let valid = TruePeakPolicy::broadcast_default(48_000);
    assert!(valid.validate().is_ok());

    let mut bad_factor = valid.clone();
    bad_factor.oversample_factor = 2;
    assert_eq!(
        bad_factor.validate(),
        Err(TruePeakError::InvalidOversampleFactor(2))
    );

    let mut bad_rate = valid.clone();
    bad_rate.sample_rate_hz = 22_050;
    assert_eq!(
        bad_rate.validate(),
        Err(TruePeakError::InvalidSampleRate(22_050))
    );

    let mut bad_taps = valid.clone();
    bad_taps.fir_taps_per_phase = 8;
    assert_eq!(bad_taps.validate(), Err(TruePeakError::InvalidTapCount(8)));

    let mut bad_threshold = valid.clone();
    bad_threshold.warn_threshold_dbtp = 0.0;
    bad_threshold.clip_threshold_dbtp = -1.0;
    assert!(matches!(
        bad_threshold.validate(),
        Err(TruePeakError::InvalidThresholdRange(_))
    ));

    let mut bad_hysteresis = valid.clone();
    bad_hysteresis.hysteresis_db = 9.0;
    assert!(matches!(
        bad_hysteresis.validate(),
        Err(TruePeakError::InvalidHysteresis(_))
    ));

    let mut bad_hold = valid.clone();
    bad_hold.hold_duration_ms = 50;
    assert_eq!(
        bad_hold.validate(),
        Err(TruePeakError::InvalidHoldDuration(50))
    );
}

#[test]
fn polyphase_filter_dc_gain_is_unity_across_all_four_phases() {
    let spec = PolyphaseFilterSpec::bs1770_4x();
    assert!(spec.is_ok());
    if let Ok(filter) = spec {
        assert!(filter.validate_dc_gain().is_ok());
    }
}

#[test]
fn detects_inter_sample_peak_above_sample_peak() {
    let policy = TruePeakPolicy::broadcast_default(48_000);
    let monitor_res = MasterTruePeakMonitor::new(policy, stereo_channels());
    assert!(monitor_res.is_ok());
    let Ok(mut monitor) = monitor_res else {
        return;
    };

    let isp_wave = [
        0.0, 0.0, 0.0, 0.0, 0.92, 0.92, -0.92, -0.92, 0.92, 0.92, 0.0, 0.0, 0.0, 0.0,
    ];
    let report_res = monitor.process_channel_block(ChannelRole::Left, 100, &isp_wave);
    assert!(report_res.is_ok());
    let Ok(report) = report_res else {
        return;
    };

    assert!(report.sample_peak_dbfs < 0.0);
    assert!(report.true_peak_dbtp > report.sample_peak_dbfs);
    assert!(report.isp_delta_db > 0.0);
    assert!(report.is_inter_sample_exceedance);

    let state = monitor.channel_state(ChannelRole::Left);
    assert!(state.is_some());
    if let Some(left) = state {
        assert_eq!(left.severity, AlertSeverity::InterSampleClip);
        assert!(left.latched_clip);
        assert_eq!(left.isp_event_count, 1);
    }
    assert!(monitor.validate_invariants().is_ok());
}

#[test]
fn rejects_non_finite_samples_and_timestamp_regression() {
    let policy = TruePeakPolicy::broadcast_default(48_000);
    let Ok(mut monitor) = MasterTruePeakMonitor::new(policy, stereo_channels()) else {
        return;
    };

    let bad_samples = [0.1, f64::NAN, 0.2];
    assert_eq!(
        monitor.process_channel_block(ChannelRole::Left, 200, &bad_samples),
        Err(TruePeakError::NonFiniteSample {
            channel: ChannelRole::Left,
            index: 1,
        })
    );

    assert_eq!(
        monitor.process_channel_block(ChannelRole::Left, 150, &[0.1, 0.2]),
        Err(TruePeakError::TimestampRegression {
            previous_ms: 200,
            current_ms: 150,
        })
    );
}

#[test]
fn latched_clip_blocks_unacknowledged_reset_and_allows_manual_ack() {
    let policy = TruePeakPolicy::broadcast_default(48_000);
    let Ok(mut monitor) = MasterTruePeakMonitor::new(policy, stereo_channels()) else {
        return;
    };

    let loud_isp = [
        0.0, 0.0, 0.0, 0.0, 0.95, 0.95, -0.95, -0.95, 0.95, 0.95, 0.0, 0.0, 0.0, 0.0,
    ];
    assert!(
        monitor
            .process_channel_block(ChannelRole::Left, 100, &loud_isp)
            .is_ok()
    );
    assert!(
        monitor
            .process_channel_block(ChannelRole::Right, 110, &[0.1, 0.1, -0.1])
            .is_ok()
    );

    let blocked_res = monitor.reset_all(ResetReason::TransportRestart, 200, false);
    assert!(blocked_res.is_ok());
    if let Ok(receipt) = blocked_res {
        assert!(receipt.cleared_channels.contains(&ChannelRole::Right));
        assert!(receipt.blocked_channels.contains_key(&ChannelRole::Left));
    }

    let cleared_res =
        monitor.reset_channel(ChannelRole::Left, ResetReason::ManualOperator, 300, true);
    assert!(cleared_res.is_ok());
    if let Ok(receipt) = cleared_res {
        assert!(receipt.cleared_channels.contains(&ChannelRole::Left));
        assert!(receipt.blocked_channels.is_empty());
    }

    let snap = monitor.audit_snapshot();
    assert_eq!(snap.clip_channels, 0);
    assert!(snap.latched_channels.is_empty());
    assert!(monitor.validate_invariants().is_ok());
}

#[test]
fn auto_hold_expiration_clears_warning_when_enabled() {
    let mut policy = TruePeakPolicy::broadcast_default(48_000);
    policy.auto_reset_enabled = true;
    policy.hold_duration_ms = 500;
    policy.warn_threshold_dbtp = -6.0;
    policy.clip_threshold_dbtp = 0.0;

    let Ok(mut monitor) = MasterTruePeakMonitor::new(policy, stereo_channels()) else {
        return;
    };

    let warn_samples = [0.0, 0.0, 0.0, 0.0, 0.6, 0.6, -0.6, -0.6, 0.0, 0.0];
    assert!(
        monitor
            .process_channel_block(ChannelRole::Left, 1000, &warn_samples)
            .is_ok()
    );
    if let Some(left) = monitor.channel_state(ChannelRole::Left) {
        assert_eq!(left.severity, AlertSeverity::Warning);
    }

    let before = monitor.tick_hold_expiration(1400);
    assert_eq!(before, Ok(Vec::new()));

    let after = monitor.tick_hold_expiration(1600);
    assert_eq!(after, Ok(vec![ChannelRole::Left]));
    if let Some(left) = monitor.channel_state(ChannelRole::Left) {
        assert_eq!(left.severity, AlertSeverity::Normal);
        assert!(left.hold_started_ms.is_none());
    }
    assert!(monitor.validate_invariants().is_ok());
}
