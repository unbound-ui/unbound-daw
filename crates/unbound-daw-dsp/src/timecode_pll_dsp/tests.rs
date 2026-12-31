use super::{
    FrameRate, PllConfig, PllLockState, SmpteTimecode, TimecodeObservation, TimecodePllDsp,
    TimecodePllError, TimecodeSource,
};

fn build_obs(
    sample_index: u64,
    total_frames: u64,
    frame_rate: FrameRate,
    source: TimecodeSource,
) -> TimecodeObservation {
    TimecodeObservation {
        source,
        sample_index,
        total_frames,
        frame_rate,
        valid: true,
    }
}

#[test]
fn smpte_timecode_drop_frame_roundtrip_and_rules() {
    let rate = FrameRate::Fps2997Drop;
    let legal = SmpteTimecode::new(0, 0, 59, 29, rate);
    assert!(legal.is_ok());
    let legal_val = match legal {
        Ok(v) => v,
        Err(_) => return,
    };
    let f1 = match legal_val.to_total_frames(rate) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(f1, 1799);

    let next = SmpteTimecode::from_total_frames(f1 + 1, rate);
    assert_eq!(next.hours, 0);
    assert_eq!(next.minutes, 1);
    assert_eq!(next.seconds, 0);
    assert_eq!(next.frames, 2);
    assert!(next.drop_frame);

    let illegal = SmpteTimecode::new(0, 1, 0, 0, rate);
    assert_eq!(illegal, Err(TimecodePllError::IllegalDropFrameNumber));
    let illegal_one = SmpteTimecode::new(0, 1, 0, 1, rate);
    assert_eq!(illegal_one, Err(TimecodePllError::IllegalDropFrameNumber));

    let tenth_minute = SmpteTimecode::new(0, 10, 0, 0, rate);
    assert!(tenth_minute.is_ok());
    let tenth_frames = match tenth_minute.and_then(|tc| tc.to_total_frames(rate)) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(tenth_frames, 17_982);
    assert_eq!(
        SmpteTimecode::from_total_frames(tenth_frames, rate),
        SmpteTimecode {
            hours: 0,
            minutes: 10,
            seconds: 0,
            frames: 0,
            drop_frame: true,
        }
    );
}

#[test]
fn smpte_timecode_all_supported_rates_roundtrip() {
    let rates = [
        FrameRate::Fps24,
        FrameRate::Fps25,
        FrameRate::Fps2997Drop,
        FrameRate::Fps2997NonDrop,
        FrameRate::Fps30,
    ];
    for rate in rates {
        for frame_idx in [0_u64, 1, 29, 1799, 1800, 17_981, 17_982, 54_000] {
            let tc = SmpteTimecode::from_total_frames(frame_idx, rate);
            let back = tc.to_total_frames(rate);
            assert_eq!(back, Ok(frame_idx));
        }
    }
}

#[test]
fn config_validation_reports_chinese_errors() {
    let mut cfg = PllConfig::default();
    cfg.sample_rate_hz = 100.0;
    let err = TimecodePllDsp::new(cfg);
    assert_eq!(err.err(), Some(TimecodePllError::InvalidSampleRate));
    let msg = format!("{}", TimecodePllError::InvalidSampleRate);
    assert!(msg.contains("采样率"));

    cfg = PllConfig::default();
    cfg.jitter_median_window = 4;
    assert_eq!(
        TimecodePllDsp::new(cfg).err(),
        Some(TimecodePllError::InvalidWindowSize)
    );

    cfg = PllConfig::default();
    cfg.unlock_phase_error_ms = 0.1;
    cfg.lock_phase_error_ms = 1.0;
    assert_eq!(
        TimecodePllDsp::new(cfg).err(),
        Some(TimecodePllError::InvalidThreshold)
    );
}

#[test]
fn pll_locks_and_tracks_rate_drift_across_all_fps() {
    let rates = [
        FrameRate::Fps24,
        FrameRate::Fps25,
        FrameRate::Fps2997Drop,
        FrameRate::Fps2997NonDrop,
        FrameRate::Fps30,
    ];
    for rate in rates {
        let cfg = PllConfig {
            sample_rate_hz: 48_000.0,
            frame_rate: rate,
            source: TimecodeSource::Ltc,
            loop_bandwidth_hz: 3.0,
            lock_confirm_frames: 6,
            ..PllConfig::default()
        };
        let mut pll = match TimecodePllDsp::new(cfg) {
            Ok(p) => p,
            Err(_) => {
                assert!(false);
                return;
            }
        };
        let drift_ppm = 180.0_f64;
        let drift_ratio = 1.0 + drift_ppm * 1.0e-6;
        let period_samples = rate.frame_period_samples(cfg.sample_rate_hz) / drift_ratio;

        let mut last_snap = pll.snapshot();
        for frame in 0..80_u64 {
            let sample_index = ((frame as f64) * period_samples).round() as u64;
            last_snap = match pll.push_observation(build_obs(
                sample_index,
                frame,
                rate,
                TimecodeSource::Ltc,
            )) {
                Ok(s) => s,
                Err(_) => {
                    assert!(false);
                    return;
                }
            };
        }
        assert_eq!(last_snap.lock_state, PllLockState::Locked);
        assert!(!last_snap.alarms.unlock_alarm);
        assert!(
            (last_snap.rate_deviation_ppm - drift_ppm).abs() < 40.0,
            "rate={rate:?} dev={} target={drift_ppm}",
            last_snap.rate_deviation_ppm
        );
    }
}

#[test]
fn jitter_median_filter_suppresses_single_frame_spike() {
    let cfg = PllConfig {
        sample_rate_hz: 48_000.0,
        frame_rate: FrameRate::Fps25,
        source: TimecodeSource::Mtc,
        jitter_median_window: 5,
        lock_confirm_frames: 5,
        ..PllConfig::default()
    };
    let mut pll = match TimecodePllDsp::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let period = FrameRate::Fps25.frame_period_samples(48_000.0);
    for frame in 0..20_u64 {
        let sample = ((frame as f64) * period).round() as u64;
        assert!(
            pll.push_observation(build_obs(
                sample,
                frame,
                FrameRate::Fps25,
                TimecodeSource::Mtc
            ))
            .is_ok()
        );
    }
    let before = pll.snapshot();
    assert_eq!(before.lock_state, PllLockState::Locked);

    let spike_sample = ((20.0_f64) * period).round() as u64 + 720;
    let during = match pll.push_observation(build_obs(
        spike_sample,
        20,
        FrameRate::Fps25,
        TimecodeSource::Mtc,
    )) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(during.alarms.jitter_spike);
    assert!(during.rate_deviation_ppm.abs() < 100.0);
}

#[test]
fn drop_frame_compensation_and_flywheel_timeout_alarm() {
    let cfg = PllConfig {
        sample_rate_hz: 48_000.0,
        frame_rate: FrameRate::Fps30,
        flywheel_timeout_frames: 5,
        lock_confirm_frames: 4,
        ..PllConfig::default()
    };
    let mut pll = match TimecodePllDsp::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let period = 1_600_u64;
    for frame in 0..10_u64 {
        assert!(
            pll.push_observation(build_obs(
                frame * period,
                frame,
                FrameRate::Fps30,
                TimecodeSource::Ltc
            ))
            .is_ok()
        );
    }

    let gap_snap = match pll.push_observation(build_obs(
        13 * period,
        13,
        FrameRate::Fps30,
        TimecodeSource::Ltc,
    )) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(gap_snap.alarms.drop_frame_detected);
    assert!(gap_snap.alarms.flywheel_active);
    assert_eq!(gap_snap.dropped_frames_compensated, 3);

    let miss_1 = pll.push_observation(TimecodeObservation {
        source: TimecodeSource::Ltc,
        sample_index: 14 * period,
        total_frames: 14,
        frame_rate: FrameRate::Fps30,
        valid: false,
    });
    assert!(miss_1.is_ok());
    if let Ok(s) = miss_1 {
        assert_eq!(s.lock_state, PllLockState::FlywheelHold);
        assert!(s.alarms.flywheel_active);
    }

    let timeout_snap = pll.advance_samples(10 * period);
    assert_eq!(timeout_snap.lock_state, PllLockState::Unlocked);
    assert!(timeout_snap.alarms.unlock_alarm);
    assert!(!timeout_snap.alarms.flywheel_active);
}

#[test]
fn block_sample_clock_advances_monotonically_and_checks_lengths() {
    let mut pll = match TimecodePllDsp::new(PllConfig::default()) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(
        pll.push_observation(build_obs(0, 0, FrameRate::Fps2997Drop, TimecodeSource::Ltc))
            .is_ok()
    );
    let mut pos = [0.0_f64; 128];
    let mut rates = [0.0_f64; 128];
    let err = pll.process_sample_clock(129, &mut pos, &mut rates);
    assert_eq!(err.err(), Some(TimecodePllError::BufferLengthMismatch));

    let res = pll.process_sample_clock(128, &mut pos, &mut rates);
    assert!(res.is_ok());
    for i in 1..128 {
        assert!(pos[i] > pos[i - 1]);
        assert!(rates[i].is_finite());
        assert!(rates[i] > 0.99 && rates[i] < 1.01);
    }
}

#[test]
fn regression_and_discontinuity_resync() {
    let mut pll = match TimecodePllDsp::new(PllConfig::default()) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(
        pll.push_observation(build_obs(
            1_600,
            10,
            FrameRate::Fps2997Drop,
            TimecodeSource::Ltc
        ))
        .is_ok()
    );
    let reg = pll.push_observation(build_obs(
        800,
        11,
        FrameRate::Fps2997Drop,
        TimecodeSource::Ltc,
    ));
    assert_eq!(reg.err(), Some(TimecodePllError::FrameOrderRegression));

    let disc = match pll.push_observation(build_obs(
        3_200,
        500,
        FrameRate::Fps2997Drop,
        TimecodeSource::Ltc,
    )) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(disc.alarms.discontinuity);
    assert!(disc.alarms.resync_required);
    assert!(disc.alarms.unlock_alarm);
    assert_eq!(disc.total_resyncs, 1);
    assert_eq!(disc.lock_state, PllLockState::Acquiring);
}
