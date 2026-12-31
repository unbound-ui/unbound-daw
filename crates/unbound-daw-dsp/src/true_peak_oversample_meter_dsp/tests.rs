use super::{
    TruePeakConfig, TruePeakError, TruePeakOversampleMeter, dbtp_to_linear, linear_to_dbtp,
};

fn sine_sample(phase: f64) -> f64 {
    let two_pi = core::f64::consts::TAU;
    let mut x = phase % two_pi;
    if x > core::f64::consts::PI {
        x -= two_pi;
    } else if x < -core::f64::consts::PI {
        x += two_pi;
    }
    let x2 = x * x;
    let mut term = x;
    let mut sum = x;
    let mut i = 1.0;
    while i <= 10.0 {
        term *= -x2 / ((2.0 * i) * (2.0 * i + 1.0));
        sum += term;
        i += 1.0;
    }
    sum
}

#[test]
fn config_validation_rejects_invalid_values() {
    let mut cfg = TruePeakConfig::default();
    assert_eq!(cfg.validate(), Ok(()));

    cfg.sample_rate_hz = 4_000.0;
    assert_eq!(
        TruePeakOversampleMeter::new(cfg).err(),
        Some(TruePeakError::InvalidSampleRate)
    );
    cfg.sample_rate_hz = f64::NAN;
    assert_eq!(
        TruePeakOversampleMeter::new(cfg).err(),
        Some(TruePeakError::InvalidSampleRate)
    );

    cfg = TruePeakConfig::default();
    cfg.channel_count = 0;
    assert_eq!(
        TruePeakOversampleMeter::new(cfg).err(),
        Some(TruePeakError::InvalidChannelCount)
    );
    cfg.channel_count = 9;
    assert_eq!(
        TruePeakOversampleMeter::new(cfg).err(),
        Some(TruePeakError::InvalidChannelCount)
    );

    cfg = TruePeakConfig::default();
    cfg.hold_time_ms = -1.0;
    assert_eq!(
        TruePeakOversampleMeter::new(cfg).err(),
        Some(TruePeakError::InvalidHoldTime)
    );

    cfg = TruePeakConfig::default();
    cfg.release_db_per_sec = 0.0;
    assert_eq!(
        TruePeakOversampleMeter::new(cfg).err(),
        Some(TruePeakError::InvalidReleaseRate)
    );

    cfg = TruePeakConfig::default();
    cfg.clip_threshold_dbtp = f64::INFINITY;
    assert_eq!(
        TruePeakOversampleMeter::new(cfg).err(),
        Some(TruePeakError::InvalidAlertThreshold)
    );
    cfg.clip_threshold_dbtp = 0.0;
    cfg.isp_alert_threshold_dbtp = f64::NAN;
    assert_eq!(
        TruePeakOversampleMeter::new(cfg).err(),
        Some(TruePeakError::InvalidAlertThreshold)
    );
}

#[test]
fn error_messages_are_chinese_and_non_empty() {
    let errors = [
        TruePeakError::InvalidSampleRate,
        TruePeakError::InvalidChannelCount,
        TruePeakError::InvalidHoldTime,
        TruePeakError::InvalidReleaseRate,
        TruePeakError::InvalidAlertThreshold,
        TruePeakError::ChannelIndexOutOfRange,
        TruePeakError::BufferLengthMismatch,
        TruePeakError::EmptyInputBuffer,
    ];
    for err in errors {
        let text = err.as_str();
        assert!(!text.is_empty());
        assert!(!text.is_ascii());
    }
}

#[test]
fn dc_full_scale_reads_zero_dbtp() {
    let mut meter = TruePeakOversampleMeter::default_stereo_48k();
    assert_eq!(meter.oversample_factor(), 4);
    assert_eq!(meter.latency_samples(), 6);
    for _ in 0..32 {
        assert!(meter.process_frame(&[1.0, -1.0]).is_ok());
    }
    meter.reset_hold();
    for _ in 0..32 {
        assert!(meter.process_frame(&[1.0, -1.0]).is_ok());
    }
    let left = meter.channel_snapshot(0);
    assert!(left.is_ok());
    if let Ok(snap) = left {
        assert!((snap.true_peak_dbtp - 0.0).abs() < 1.0e-6);
        assert!((snap.sample_peak_dbtp - 0.0).abs() < 1.0e-6);
        assert!(!snap.is_clipped);
        assert!(!snap.is_isp_alert);
    }
    let summary = meter.summary();
    assert_eq!(summary.processed_frames, 64);
    assert!((summary.max_true_peak_dbtp - 0.0).abs() < 1.0e-6);
}

#[test]
fn detects_intersample_peak_on_quarter_sample_rate_sine() {
    let cfg = TruePeakConfig {
        sample_rate_hz: 48_000.0,
        channel_count: 1,
        hold_time_ms: 500.0,
        release_db_per_sec: 12.0,
        clip_threshold_dbtp: 0.0,
        isp_alert_threshold_dbtp: -1.0,
    };
    let mut meter = match TruePeakOversampleMeter::new(cfg) {
        Ok(m) => m,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let amp = 1.414_213_562_373_095_1;
    let quarter_turn = core::f64::consts::FRAC_PI_2;
    let offset = core::f64::consts::FRAC_PI_4;
    for n in 0..256usize {
        let x = amp * sine_sample((n as f64) * quarter_turn + offset);
        let res = meter.process_sample(0, x);
        assert!(res.is_ok());
    }
    let snap = match meter.channel_snapshot(0) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(snap.max_sample_peak_linear <= 1.000_01);
    assert!(snap.max_true_peak_dbtp > 2.5);
    assert!(snap.max_true_peak_dbtp < 3.15);
    assert!(snap.inter_sample_delta_db > 2.5);
    assert!(snap.is_clipped);
    assert!(snap.is_isp_alert);
    assert!(snap.clip_count > 0);
    assert!(snap.isp_count > 0);
}

#[test]
fn hold_and_release_decay_behave_deterministically() {
    let cfg = TruePeakConfig {
        sample_rate_hz: 48_000.0,
        channel_count: 1,
        hold_time_ms: 1.0,
        release_db_per_sec: 100.0,
        clip_threshold_dbtp: 0.0,
        isp_alert_threshold_dbtp: -1.0,
    };
    let mut meter = match TruePeakOversampleMeter::new(cfg) {
        Ok(m) => m,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(meter.process_sample(0, 1.0).is_ok());
    let after_impulse = match meter.channel_snapshot(0) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let held_peak = after_impulse.held_true_peak_linear;
    assert!(held_peak > 0.99);
    for _ in 0..40 {
        assert!(meter.process_sample(0, 0.0).is_ok());
    }
    let during_hold = match meter.channel_snapshot(0) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!((during_hold.held_true_peak_linear - held_peak).abs() < 1.0e-12);
    for _ in 0..480 {
        assert!(meter.process_sample(0, 0.0).is_ok());
    }
    let after_release = match meter.channel_snapshot(0) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(after_release.held_true_peak_linear < held_peak);
    meter.reset_hold();
    let after_reset_hold = match meter.channel_snapshot(0) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(after_reset_hold.held_true_peak_linear, 0.0);
    assert_eq!(after_reset_hold.clip_count, 0);
}

#[test]
fn sanitizes_non_finite_and_denormal_samples() {
    let mut meter = TruePeakOversampleMeter::default_stereo_48k();
    assert!(meter.process_sample(0, f64::NAN).is_ok());
    assert!(meter.process_sample(0, f64::INFINITY).is_ok());
    assert!(meter.process_sample(0, f64::NEG_INFINITY).is_ok());
    assert!(meter.process_sample(0, 1.0e-308).is_ok());
    assert!(meter.process_sample(0, -0.0).is_ok());
    let snap = match meter.channel_snapshot(0) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(snap.sanitized_count, 3);
    assert_eq!(snap.true_peak_linear, 0.0);
    assert_eq!(snap.true_peak_dbtp, -144.0);
    assert_eq!(snap.true_peak_linear.to_bits(), 0.0_f64.to_bits());
}

#[test]
fn interleaved_and_planar_stereo_and_reconfigure_work() {
    let mut meter = TruePeakOversampleMeter::default_stereo_48k();
    assert_eq!(
        meter.process_interleaved(&[]),
        Err(TruePeakError::EmptyInputBuffer)
    );
    assert_eq!(
        meter.process_interleaved(&[0.5, 0.5, 0.5]),
        Err(TruePeakError::BufferLengthMismatch)
    );
    assert_eq!(
        meter.process_planar_stereo(&[0.5], &[0.5, 0.2]),
        Err(TruePeakError::BufferLengthMismatch)
    );
    assert_eq!(
        meter.process_frame(&[0.5]),
        Err(TruePeakError::BufferLengthMismatch)
    );
    assert_eq!(
        meter.process_sample(2, 0.5),
        Err(TruePeakError::ChannelIndexOutOfRange)
    );
    assert_eq!(
        meter.channel_snapshot(2),
        Err(TruePeakError::ChannelIndexOutOfRange)
    );

    let interleaved = [0.25, 0.5, 0.25, 0.5, 0.25, 0.5, 0.25, 0.5];
    let s1 = meter.process_interleaved(&interleaved);
    assert!(s1.is_ok());
    let left = [0.5; 4];
    let right = [0.75; 4];
    let s2 = meter.process_planar_stereo(&left, &right);
    assert!(s2.is_ok());
    if let Ok(summary) = s2 {
        assert_eq!(summary.channel_count, 2);
        assert_eq!(summary.processed_frames, 8);
    }

    let mono_cfg = TruePeakConfig {
        channel_count: 1,
        ..TruePeakConfig::default()
    };
    assert_eq!(meter.reconfigure(mono_cfg), Ok(()));
    assert_eq!(meter.config().channel_count, 1);
    assert_eq!(meter.summary().processed_frames, 0);
    assert_eq!(
        meter.process_planar_stereo(&[0.1], &[0.1]),
        Err(TruePeakError::BufferLengthMismatch)
    );
}

#[test]
fn db_linear_conversion_roundtrip_is_accurate() {
    let levels = [-60.0, -24.0, -12.0, -6.0, -1.0, 0.0, 3.0, 6.0];
    for db in levels {
        let lin = dbtp_to_linear(db);
        let back = linear_to_dbtp(lin);
        assert!((back - db).abs() < 1.0e-7);
    }
    assert_eq!(linear_to_dbtp(0.0), -144.0);
    assert_eq!(linear_to_dbtp(-1.0), -144.0);
    assert_eq!(dbtp_to_linear(-200.0), 0.0);
    assert_eq!(dbtp_to_linear(f64::NAN), 0.0);
}
