use super::{
    AlarmSeverity, ChannelCorrelationAlarmGuard, ChannelRole, CorrelationAlarmError,
    CorrelationBand, CorrelationSampleFrame, CorrelationThresholdConfig,
    compute_stereo_pair_measurement,
};

fn frame(
    timestamp_ms: u64,
    correlation: f64,
    level_dbfs: f64,
    mono_loss_db: f64,
    band: CorrelationBand,
) -> CorrelationSampleFrame {
    CorrelationSampleFrame {
        timestamp_ms,
        correlation,
        level_dbfs,
        mono_loss_db,
        band,
    }
}

#[test]
fn config_validation_rejects_invalid_thresholds_and_windows() {
    let mut cfg = CorrelationThresholdConfig::standard_mix();
    assert!(cfg.validate().is_ok());

    cfg.warning_enter = 0.10;
    cfg.warning_exit = 0.05;
    let err = cfg.validate();
    assert!(matches!(
        err,
        Err(CorrelationAlarmError::InvalidThresholdRange(_))
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("反相告警"));
    }

    let mut cfg2 = CorrelationThresholdConfig::mastering_strict();
    cfg2.attack_window_ms = 0;
    assert!(matches!(
        cfg2.validate(),
        Err(CorrelationAlarmError::InvalidHysteresisWindow(_))
    ));

    let mut cfg3 = CorrelationThresholdConfig::standard_mix();
    cfg3.critical_enter = -1.2;
    assert!(matches!(
        cfg3.validate(),
        Err(CorrelationAlarmError::CorrelationOutOfRange(_))
    ));
}

#[test]
fn stereo_pair_measurement_in_phase_and_inverted_phase() {
    let left = [0.5, -0.5, 0.5, -0.5];
    let right_same = [0.5, -0.5, 0.5, -0.5];
    let right_inv = [-0.5, 0.5, -0.5, 0.5];

    let in_phase = compute_stereo_pair_measurement(&left, &right_same);
    assert!(in_phase.is_ok());
    if let Ok(m) = in_phase {
        assert!((m.correlation - 1.0).abs() < 1e-9);
        assert!(m.mono_loss_db < 1e-6);
    }

    let out_phase = compute_stereo_pair_measurement(&left, &right_inv);
    assert!(out_phase.is_ok());
    if let Ok(m) = out_phase {
        assert!((m.correlation + 1.0).abs() < 1e-9);
        assert!(m.mono_loss_db > 100.0);
        assert!(m.side_to_mid_db > 100.0);
    }
}

#[test]
fn stereo_pair_measurement_validates_buffers() {
    assert!(matches!(
        compute_stereo_pair_measurement(&[], &[]),
        Err(CorrelationAlarmError::EmptySampleBuffer)
    ));
    assert!(matches!(
        compute_stereo_pair_measurement(&[0.1], &[0.1, 0.2]),
        Err(CorrelationAlarmError::MismatchedSampleLength {
            left_len: 1,
            right_len: 2
        })
    ));
    assert!(matches!(
        compute_stereo_pair_measurement(&[f64::NAN], &[0.1]),
        Err(CorrelationAlarmError::NonFiniteMeasurement(_))
    ));
}

#[test]
fn hysteresis_attack_hold_release_state_machine() {
    let cfg = CorrelationThresholdConfig {
        caution_enter: 0.20,
        caution_exit: 0.35,
        warning_enter: -0.10,
        warning_exit: 0.05,
        critical_enter: -0.50,
        critical_exit: -0.30,
        attack_window_ms: 50,
        hold_window_ms: 100,
        release_window_ms: 80,
        min_rms_floor_dbfs: -60.0,
        max_mono_loss_db: 3.0,
        low_band_strict_bias: 0.15,
    };

    let guard_res = ChannelCorrelationAlarmGuard::new(cfg);
    assert!(guard_res.is_ok());
    if let Ok(mut guard) = guard_res {
        assert!(
            guard
                .register_channel("ch_pad", ChannelRole::StereoTrack, None)
                .is_ok()
        );

        let ev0 = guard.ingest_frame(
            "ch_pad",
            frame(0, -0.60, -12.0, 6.0, CorrelationBand::FullBand),
        );
        assert!(matches!(ev0, Ok(None)));

        let ev1 = guard.ingest_frame(
            "ch_pad",
            frame(40, -0.60, -12.0, 6.0, CorrelationBand::FullBand),
        );
        assert!(matches!(ev1, Ok(None)));

        let ev2 = guard.ingest_frame(
            "ch_pad",
            frame(60, -0.60, -12.0, 6.0, CorrelationBand::FullBand),
        );
        assert!(matches!(ev2, Ok(Some(_))));
        assert_eq!(
            guard.channel_state("ch_pad").map(|s| s.current_severity),
            Some(AlarmSeverity::CriticalCancellation)
        );

        let ev3 = guard.ingest_frame(
            "ch_pad",
            frame(110, 0.80, -12.0, 0.2, CorrelationBand::FullBand),
        );
        assert!(matches!(ev3, Ok(None)));

        let ev4 = guard.ingest_frame(
            "ch_pad",
            frame(170, 0.80, -12.0, 0.2, CorrelationBand::FullBand),
        );
        assert!(matches!(ev4, Ok(None)));

        let ev5 = guard.ingest_frame(
            "ch_pad",
            frame(260, 0.80, -12.0, 0.2, CorrelationBand::FullBand),
        );
        assert!(matches!(ev5, Ok(Some(_))));
        assert_eq!(
            guard.channel_state("ch_pad").map(|s| s.current_severity),
            Some(AlarmSeverity::Healthy)
        );

        let report = guard.build_audit_report();
        assert_eq!(report.highest_severity, AlarmSeverity::CriticalCancellation);
        assert_eq!(report.total_critical_episodes, 1);
        assert_eq!(report.total_transitions, 2);
        assert!(report.incompatible_channels.contains("ch_pad"));
        assert!(report.active_alarms.is_empty());
        assert_ne!(report.fingerprint_fnv1a64, 0);
    }
}

#[test]
fn silence_gating_and_low_band_strict_bias() {
    let guard_res = ChannelCorrelationAlarmGuard::new(CorrelationThresholdConfig::standard_mix());
    assert!(guard_res.is_ok());
    if let Ok(mut guard) = guard_res {
        assert!(
            guard
                .register_channel("ch_sub", ChannelRole::SubBass, None)
                .is_ok()
        );

        let quiet = guard.ingest_frame(
            "ch_sub",
            frame(0, -1.0, -72.0, 12.0, CorrelationBand::LowBand),
        );
        assert!(matches!(quiet, Ok(None)));
        assert_eq!(
            guard
                .channel_state("ch_sub")
                .map(|s| s.gated_silence_frames),
            Some(1)
        );

        let ev_attack_start = guard.ingest_frame(
            "ch_sub",
            frame(40, 0.0, -18.0, 3.5, CorrelationBand::LowBand),
        );
        assert!(matches!(ev_attack_start, Ok(None)));

        let ev = guard.ingest_frame(
            "ch_sub",
            frame(110, 0.0, -18.0, 3.5, CorrelationBand::LowBand),
        );
        assert!(matches!(ev, Ok(Some(_))));
        assert_eq!(
            guard.channel_state("ch_sub").map(|s| s.current_severity),
            Some(AlarmSeverity::AntiPhaseWarning)
        );
    }
}

#[test]
fn audit_report_is_deterministic_and_rejects_bad_timestamps() {
    let build_guard = || {
        let mut g =
            match ChannelCorrelationAlarmGuard::new(CorrelationThresholdConfig::standard_mix()) {
                Ok(v) => v,
                Err(_) => return None,
            };
        let _ = g.register_channel("master", ChannelRole::Master, None);
        let _ = g.register_channel("bus_drums", ChannelRole::Bus, None);
        let _ = g.ingest_stereo_samples(
            "master",
            10,
            CorrelationBand::FullBand,
            &[0.5, 0.4, -0.3, -0.2],
            &[0.5, 0.4, -0.3, -0.2],
        );
        let _ = g.ingest_frame(
            "bus_drums",
            frame(20, 0.9, -10.0, 0.5, CorrelationBand::FullBand),
        );
        Some(g)
    };

    let g1 = build_guard();
    let g2 = build_guard();
    assert!(g1.is_some() && g2.is_some());
    if let (Some(mut a), Some(b)) = (g1, g2) {
        let r1 = a.build_audit_report();
        let r2 = b.build_audit_report();
        assert_eq!(r1.fingerprint_fnv1a64, r2.fingerprint_fnv1a64);
        assert_eq!(r1.highest_severity, AlarmSeverity::Healthy);
        assert!(r1.incompatible_channels.is_empty());

        let back_ts = a.ingest_frame(
            "bus_drums",
            frame(10, 0.9, -10.0, 0.5, CorrelationBand::FullBand),
        );
        assert!(matches!(
            back_ts,
            Err(CorrelationAlarmError::NonMonotonicTimestamp { .. })
        ));
    }
}
