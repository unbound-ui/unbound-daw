use super::{
    ClockDomainId, ClockDomainPair, DeviceDriftTracker, DriftConfig, DriftRegistry, DriftSpecError,
    ResamplerSyncMode, TimestampSample,
};

#[test]
fn same_domain_locked_passthrough() {
    let pair = match ClockDomainPair::new(ClockDomainId(7), ClockDomainId(7), 48_000.0, 48_000.0) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(pair.is_same_known_domain());

    let mut tracker = match DeviceDriftTracker::new(pair, DriftConfig::default()) {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    let s0 = TimestampSample {
        host_time_ns: 1_000_000_000,
        input_frames: 0,
        output_frames: 0,
    };
    let s1 = TimestampSample {
        host_time_ns: 1_100_000_000,
        input_frames: 4_800,
        output_frames: 4_800,
    };
    assert_eq!(tracker.push_sample(s0), Ok(None));
    let est = match tracker.push_sample(s1) {
        Ok(Some(v)) => v,
        other => {
            assert!(false, "{other:?}");
            return;
        }
    };
    assert_eq!(est.sync_mode, ResamplerSyncMode::LockedPassthrough);
    assert!(est.drift_ppm.abs() < 1e-6);
    assert!((est.ratio - 1.0).abs() < 1e-9);
}

#[test]
fn cross_domain_drift_estimation_and_smoothing() {
    let pair =
        match ClockDomainPair::new(ClockDomainId(101), ClockDomainId(202), 48_000.0, 48_000.0) {
            Ok(p) => p,
            Err(e) => {
                assert!(false, "{e}");
                return;
            }
        };
    assert!(!pair.is_same_known_domain());

    let mut config = DriftConfig::default();
    config.ema_alpha = 0.5;
    let mut tracker = match DeviceDriftTracker::new(pair, config) {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    let s0 = TimestampSample {
        host_time_ns: 0,
        input_frames: 0,
        output_frames: 0,
    };
    let s1 = TimestampSample {
        host_time_ns: 1_000_000_000,
        input_frames: 48_005,
        output_frames: 48_000,
    };
    assert_eq!(tracker.push_sample(s0), Ok(None));
    let est = match tracker.push_sample(s1) {
        Ok(Some(v)) => v,
        other => {
            assert!(false, "{other:?}");
            return;
        }
    };
    assert_eq!(est.sync_mode, ResamplerSyncMode::AdaptivePllTrack);
    let expected_ppm = (5.0 / 48_000.0) * 1_000_000.0;
    assert!((est.drift_ppm - expected_ppm).abs() < 0.01);
}

#[test]
fn nominal_ratio_conversion_44100_to_48000() {
    let pair = match ClockDomainPair::new(ClockDomainId(1), ClockDomainId(2), 44_100.0, 48_000.0) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let mut tracker = match DeviceDriftTracker::new(pair, DriftConfig::default()) {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(
        tracker
            .push_sample(TimestampSample {
                host_time_ns: 0,
                input_frames: 0,
                output_frames: 0,
            })
            .is_ok()
    );
    let est = match tracker.push_sample(TimestampSample {
        host_time_ns: 1_000_000_000,
        input_frames: 44_100,
        output_frames: 48_000,
    }) {
        Ok(Some(v)) => v,
        other => {
            assert!(false, "{other:?}");
            return;
        }
    };
    assert!((est.ratio - (44_100.0 / 48_000.0)).abs() < 1e-9);
    assert!(est.drift_ppm.abs() < 1e-6);
}

#[test]
fn rejects_non_monotonic_timestamps_and_counters() {
    let pair = match ClockDomainPair::new(ClockDomainId(1), ClockDomainId(2), 48_000.0, 48_000.0) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let mut tracker = match DeviceDriftTracker::new(pair, DriftConfig::default()) {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(
        tracker
            .push_sample(TimestampSample {
                host_time_ns: 500_000_000,
                input_frames: 24_000,
                output_frames: 24_000,
            })
            .is_ok()
    );

    let ts_err = tracker.push_sample(TimestampSample {
        host_time_ns: 400_000_000,
        input_frames: 24_100,
        output_frames: 24_100,
    });
    assert!(matches!(
        ts_err,
        Err(DriftSpecError::NonMonotonicTimestamp { .. })
    ));

    let in_err = tracker.push_sample(TimestampSample {
        host_time_ns: 600_000_000,
        input_frames: 23_999,
        output_frames: 24_100,
    });
    assert!(matches!(
        in_err,
        Err(DriftSpecError::NonMonotonicSampleCount {
            channel: "输入",
            ..
        })
    ));

    let out_err = tracker.push_sample(TimestampSample {
        host_time_ns: 600_000_000,
        input_frames: 24_100,
        output_frames: 23_000,
    });
    assert!(matches!(
        out_err,
        Err(DriftSpecError::NonMonotonicSampleCount {
            channel: "输出",
            ..
        })
    ));
    assert_eq!(tracker.hold_count(), 3);
}

#[test]
fn rejects_excessive_drift_out_of_bounds() {
    let pair = match ClockDomainPair::new(ClockDomainId(1), ClockDomainId(2), 48_000.0, 48_000.0) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let mut tracker = match DeviceDriftTracker::new(pair, DriftConfig::default()) {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(
        tracker
            .push_sample(TimestampSample {
                host_time_ns: 0,
                input_frames: 0,
                output_frames: 0,
            })
            .is_ok()
    );
    let err = tracker.push_sample(TimestampSample {
        host_time_ns: 1_000_000_000,
        input_frames: 48_500,
        output_frames: 48_000,
    });
    assert!(matches!(err, Err(DriftSpecError::DriftOutOfBounds { .. })));
}

#[test]
fn resampler_control_modes_and_flush() {
    let pair = match ClockDomainPair::new(ClockDomainId(1), ClockDomainId(2), 48_000.0, 48_000.0) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let mut tracker = match DeviceDriftTracker::new(pair, DriftConfig::default()) {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    let hold = match tracker.compute_resampler_control(128.0) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(hold.sync_mode, ResamplerSyncMode::HoldLastRatio);
    assert!(!hold.requires_flush);

    assert!(
        tracker
            .push_sample(TimestampSample {
                host_time_ns: 0,
                input_frames: 0,
                output_frames: 0,
            })
            .is_ok()
    );
    assert!(
        tracker
            .push_sample(TimestampSample {
                host_time_ns: 1_000_000_000,
                input_frames: 48_000,
                output_frames: 48_000,
            })
            .is_ok()
    );

    let locked = match tracker.compute_resampler_control(128.0) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(locked.sync_mode, ResamplerSyncMode::LockedPassthrough);

    let recenter = match tracker.compute_resampler_control(180.0) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(recenter.sync_mode, ResamplerSyncMode::FastRecenter);
    assert!(!recenter.requires_flush);

    let flush = match tracker.compute_resampler_control(400.0) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(flush.sync_mode, ResamplerSyncMode::FastRecenter);
    assert!(flush.requires_flush);
}

#[test]
fn registry_tracks_multiple_devices_and_domains() {
    let mut registry = DriftRegistry::new();
    let p1 = match ClockDomainPair::new(ClockDomainId(10), ClockDomainId(20), 48_000.0, 48_000.0) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let p2 = match ClockDomainPair::new(ClockDomainId(20), ClockDomainId(30), 96_000.0, 48_000.0) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(
        registry
            .register_device(1, p1, DriftConfig::default())
            .is_ok()
    );
    assert!(
        registry
            .register_device(2, p2, DriftConfig::default())
            .is_ok()
    );
    assert_eq!(registry.device_count(), 2);

    let domains = registry.active_domain_ids();
    assert_eq!(domains.len(), 3);
    assert!(domains.contains(&10));
    assert!(domains.contains(&20));
    assert!(domains.contains(&30));

    let err = registry.record_timestamp(
        99,
        TimestampSample {
            host_time_ns: 0,
            input_frames: 0,
            output_frames: 0,
        },
    );
    assert_eq!(err, Err(DriftSpecError::UnknownDevice(99)));

    assert!(
        registry
            .record_timestamp(
                1,
                TimestampSample {
                    host_time_ns: 0,
                    input_frames: 0,
                    output_frames: 0,
                },
            )
            .is_ok()
    );
    assert!(
        registry
            .record_timestamp(
                1,
                TimestampSample {
                    host_time_ns: 200_000_000,
                    input_frames: 9_600,
                    output_frames: 9_600,
                },
            )
            .is_ok()
    );

    let snap = registry.summary_snapshot();
    assert_eq!(snap.get(&1), Some(&ResamplerSyncMode::LockedPassthrough));
    assert_eq!(snap.get(&2), Some(&ResamplerSyncMode::HoldLastRatio));

    assert!(registry.remove_device(2));
    assert_eq!(registry.device_count(), 1);
}

#[test]
fn invalid_config_and_fill_rejected_in_chinese() {
    let mut cfg = DriftConfig::default();
    cfg.ema_alpha = 0.0;
    let err = cfg.validate();
    assert!(matches!(err, Err(DriftSpecError::InvalidConfig(_))));
    if let Err(e) = err {
        assert!(e.to_string().contains("ema_alpha"));
    }

    let pair = match ClockDomainPair::new(ClockDomainId(1), ClockDomainId(2), 48_000.0, 48_000.0) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let mut tracker = match DeviceDriftTracker::new(pair, DriftConfig::default()) {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let fill_err = tracker.compute_resampler_control(-1.0);
    assert!(matches!(fill_err, Err(DriftSpecError::InvalidFillLevel(_))));
}
