use super::{
    DEFAULT_SAMPLE_RATE_HZ, DeEsserConfig, DeEsserError, DeEsserMode, DeEsserSibilanceDsp,
    DetectorMode, FLOOR_DB, SanitizeStats, compute_gain_reduction_db, db_to_linear, linear_to_db,
    sanitize_sample,
};

fn make_sine_sample(sample_idx: usize, freq_hz: f32, sample_rate_hz: f32, amp: f32) -> f32 {
    let phase = 2.0 * core::f32::consts::PI * freq_hz * (sample_idx as f32) / sample_rate_hz;
    amp * approx_sin(phase)
}

fn approx_sin(theta: f32) -> f32 {
    let two_pi = 2.0 * core::f32::consts::PI;
    let pi = core::f32::consts::PI;
    let mut x = theta % two_pi;
    if x > pi {
        x -= two_pi;
    } else if x < -pi {
        x += two_pi;
    }
    let y = if x > core::f32::consts::FRAC_PI_2 {
        pi - x
    } else if x < -core::f32::consts::FRAC_PI_2 {
        -pi - x
    } else {
        x
    };
    let y2 = y * y;
    y * (1.0
        + y2 * (-1.0 / 6.0 + y2 * (1.0 / 120.0 + y2 * (-1.0 / 5_040.0 + y2 * (1.0 / 362_880.0)))))
}

fn rms(samples: &[f32]) -> f32 {
    let mut sum_sq = 0.0_f32;
    for s in samples {
        sum_sq += (*s) * (*s);
    }
    let mean = sum_sq / (samples.len().max(1) as f32);
    let mut est = if mean > 0.0 { mean.max(1.0e-6) } else { 0.0 };
    if est > 0.0 {
        for _ in 0..12 {
            est = 0.5 * (est + mean / est);
        }
    }
    est
}

#[test]
fn config_validation_and_chinese_errors() {
    let default_cfg = DeEsserConfig::default();
    assert!(default_cfg.validate().is_ok());
    assert_eq!(DeEsserMode::SplitBand.label_zh(), "分频衰减");
    assert_eq!(DeEsserMode::WideBand.label_zh(), "宽带衰减");
    assert_eq!(DetectorMode::Peak.label_zh(), "峰值检测");
    assert_eq!(DetectorMode::Rms.label_zh(), "均方根检测");

    let cases: &[(DeEsserConfig, DeEsserError)] = &[
        (
            DeEsserConfig {
                sample_rate_hz: 4_000.0,
                ..default_cfg
            },
            DeEsserError::InvalidSampleRate,
        ),
        (
            DeEsserConfig {
                frequency_hz: 500.0,
                ..default_cfg
            },
            DeEsserError::InvalidFrequency,
        ),
        (
            DeEsserConfig {
                sample_rate_hz: 16_000.0,
                frequency_hz: 10_000.0,
                ..default_cfg
            },
            DeEsserError::FrequencyExceedsNyquistLimit,
        ),
        (
            DeEsserConfig {
                q_factor: 0.1,
                ..default_cfg
            },
            DeEsserError::InvalidQFactor,
        ),
        (
            DeEsserConfig {
                threshold_db: 3.0,
                ..default_cfg
            },
            DeEsserError::InvalidThresholdDb,
        ),
        (
            DeEsserConfig {
                ratio: 0.5,
                ..default_cfg
            },
            DeEsserError::InvalidRatio,
        ),
        (
            DeEsserConfig {
                max_reduction_db: 40.0,
                ..default_cfg
            },
            DeEsserError::InvalidMaxReductionDb,
        ),
        (
            DeEsserConfig {
                knee_db: -1.0,
                ..default_cfg
            },
            DeEsserError::InvalidKneeDb,
        ),
        (
            DeEsserConfig {
                attack_ms: 0.01,
                ..default_cfg
            },
            DeEsserError::InvalidAttackMs,
        ),
        (
            DeEsserConfig {
                release_ms: 900.0,
                ..default_cfg
            },
            DeEsserError::InvalidReleaseMs,
        ),
        (
            DeEsserConfig {
                bypass_smoothing_ms: 0.1,
                ..default_cfg
            },
            DeEsserError::InvalidBypassSmoothingMs,
        ),
    ];

    for (cfg, expected) in cases {
        assert_eq!(cfg.validate(), Err(*expected));
        let msg = expected.message_zh();
        assert!(!msg.is_empty());
        assert!(
            msg.chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
    }
    assert!(
        DeEsserError::BufferLengthMismatch
            .message_zh()
            .contains("长度不一致")
    );
}

#[test]
fn db_linear_and_gain_curve_accuracy() {
    assert!((db_to_linear(0.0) - 1.0).abs() < 1.0e-4);
    assert!((db_to_linear(-6.0) - 0.501_187).abs() < 2.0e-3);
    assert!((db_to_linear(-20.0) - 0.1).abs() < 1.0e-3);
    assert_eq!(db_to_linear(f32::NAN), 0.0);
    assert_eq!(linear_to_db(0.0), FLOOR_DB);
    assert!((linear_to_db(1.0) - 0.0).abs() < 1.0e-3);
    assert!((linear_to_db(0.1) - (-20.0)).abs() < 0.05);

    assert_eq!(compute_gain_reduction_db(-30.0, -20.0, 4.0, 0.0, 12.0), 0.0);
    let hard_gr = compute_gain_reduction_db(-10.0, -20.0, 4.0, 0.0, 12.0);
    assert!((hard_gr - 7.5).abs() < 1.0e-4);
    let clamped_gr = compute_gain_reduction_db(0.0, -20.0, 10.0, 0.0, 6.0);
    assert!((clamped_gr - 6.0).abs() < 1.0e-4);
    let knee_gr = compute_gain_reduction_db(-20.0, -20.0, 4.0, 6.0, 12.0);
    assert!(knee_gr > 0.0 && knee_gr < 2.0);
}

#[test]
fn split_band_attenuates_sibilance_and_preserves_low_band() {
    let cfg = DeEsserConfig {
        sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
        frequency_hz: 6_500.0,
        q_factor: 2.0,
        threshold_db: -24.0,
        ratio: 8.0,
        max_reduction_db: 18.0,
        knee_db: 2.0,
        attack_ms: 1.0,
        release_ms: 40.0,
        mode: DeEsserMode::SplitBand,
        detector_mode: DetectorMode::Rms,
        ..DeEsserConfig::default()
    };
    let Ok(mut dsp) = DeEsserSibilanceDsp::new(cfg) else {
        assert!(false);
        return;
    };

    let mut sib_in = [0.0_f32; 2048];
    let mut sib_out = [0.0_f32; 2048];
    for idx in 0..sib_in.len() {
        sib_in[idx] = make_sine_sample(idx, 6_500.0, DEFAULT_SAMPLE_RATE_HZ, 0.7);
        sib_out[idx] = dsp.process_sample(sib_in[idx]);
    }
    let sib_in_rms = rms(&sib_in[1024..]);
    let sib_out_rms = rms(&sib_out[1024..]);
    assert!(sib_out_rms < sib_in_rms * 0.45);
    assert!(dsp.telemetry().current_gain_reduction_db > 4.0);

    dsp.reset();
    let mut low_in = [0.0_f32; 2048];
    let mut low_out = [0.0_f32; 2048];
    for idx in 0..low_in.len() {
        low_in[idx] = make_sine_sample(idx, 300.0, DEFAULT_SAMPLE_RATE_HZ, 0.7);
        low_out[idx] = dsp.process_sample(low_in[idx]);
    }
    let low_in_rms = rms(&low_in[1024..]);
    let low_out_rms = rms(&low_out[1024..]);
    assert!((low_out_rms - low_in_rms).abs() < low_in_rms * 0.08);
    assert!(dsp.telemetry().current_gain_reduction_db < 0.5);
}

#[test]
fn wide_band_and_listen_mode_behave_as_expected() {
    let cfg = DeEsserConfig {
        sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
        frequency_hz: 7_000.0,
        q_factor: 1.5,
        threshold_db: -26.0,
        ratio: 8.0,
        max_reduction_db: 18.0,
        mode: DeEsserMode::WideBand,
        detector_mode: DetectorMode::Peak,
        ..DeEsserConfig::default()
    };
    let Ok(mut dsp) = DeEsserSibilanceDsp::new(cfg) else {
        assert!(false);
        return;
    };

    let mut out_wide = [0.0_f32; 1536];
    let mut sc_buf = [0.0_f32; 1536];
    for idx in 0..out_wide.len() {
        let low = make_sine_sample(idx, 400.0, DEFAULT_SAMPLE_RATE_HZ, 0.5);
        sc_buf[idx] = make_sine_sample(idx, 7_000.0, DEFAULT_SAMPLE_RATE_HZ, 0.6);
        out_wide[idx] = dsp.process_sample_with_sidechain(low, sc_buf[idx]);
    }
    let wide_rms = rms(&out_wide[1024..]);
    let dry_low_rms = 0.5 * 0.707_106_77;
    assert!(wide_rms < dry_low_rms * 0.5);

    dsp.reset();
    dsp.set_listen_mode(true);
    let mut listen_sib = [0.0_f32; 1024];
    let mut listen_low = [0.0_f32; 1024];
    for idx in 0..listen_sib.len() {
        listen_sib[idx] =
            dsp.process_sample(make_sine_sample(idx, 7_000.0, DEFAULT_SAMPLE_RATE_HZ, 0.5));
    }
    dsp.reset();
    dsp.set_listen_mode(true);
    for idx in 0..listen_low.len() {
        listen_low[idx] =
            dsp.process_sample(make_sine_sample(idx, 250.0, DEFAULT_SAMPLE_RATE_HZ, 0.5));
    }
    assert!(rms(&listen_sib[512..]) > rms(&listen_low[512..]) * 5.0);
}

#[test]
fn bypass_smoothing_transitions_without_steps() {
    let cfg = DeEsserConfig {
        sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
        frequency_hz: 6_500.0,
        threshold_db: -30.0,
        ratio: 10.0,
        max_reduction_db: 24.0,
        bypass_smoothing_ms: 5.0,
        mode: DeEsserMode::WideBand,
        ..DeEsserConfig::default()
    };
    let Ok(mut dsp) = DeEsserSibilanceDsp::new(cfg) else {
        assert!(false);
        return;
    };

    for idx in 0..512 {
        let _ = dsp.process_sample(make_sine_sample(idx, 6_500.0, DEFAULT_SAMPLE_RATE_HZ, 0.8));
    }
    assert_eq!(dsp.telemetry().bypass_mix, 0.0);

    dsp.set_bypassed(true);
    let first = dsp.process_sample(0.8);
    let mid_mix = dsp.telemetry().bypass_mix;
    assert!(mid_mix > 0.0 && mid_mix < 0.05);
    assert!(first < 0.8);

    for idx in 0..512 {
        let _ = dsp.process_sample(make_sine_sample(idx, 6_500.0, DEFAULT_SAMPLE_RATE_HZ, 0.8));
    }
    assert_eq!(dsp.telemetry().bypass_mix, 1.0);
    let bypassed_sample = dsp.process_sample(0.35);
    assert!((bypassed_sample - 0.35).abs() < 1.0e-5);
}

#[test]
fn sanitize_guards_nan_inf_and_subnormals_with_counters() {
    let mut stats = SanitizeStats::default();
    assert_eq!(sanitize_sample(f32::NAN, &mut stats), 0.0);
    assert_eq!(sanitize_sample(f32::INFINITY, &mut stats), 0.0);
    assert_eq!(sanitize_sample(f32::NEG_INFINITY, &mut stats), 0.0);
    assert_eq!(sanitize_sample(1.0e-40, &mut stats), 0.0);
    assert_eq!(stats.nan_count, 1);
    assert_eq!(stats.inf_count, 2);
    assert_eq!(stats.subnormal_count, 1);
    assert_eq!(stats.total_count(), 4);

    let Ok(mut dsp) = DeEsserSibilanceDsp::new(DeEsserConfig::default()) else {
        assert!(false);
        return;
    };
    let mut buf = [0.2_f32, f32::NAN, f32::INFINITY, 1.0e-40, -0.3_f32, 0.1_f32];
    dsp.process_mono_in_place(&mut buf);
    for sample in buf {
        assert!(sample.is_finite());
    }
    let stats_after = dsp.telemetry().sanitize_stats;
    assert!(stats_after.nan_count >= 1);
    assert!(stats_after.inf_count >= 1);
    assert!(stats_after.subnormal_count >= 1);
}

#[test]
fn stereo_processing_and_buffer_validation() {
    let cfg = DeEsserConfig {
        mode: DeEsserMode::SplitBand,
        detector_mode: DetectorMode::Rms,
        threshold_db: -24.0,
        ratio: 6.0,
        max_reduction_db: 12.0,
        ..DeEsserConfig::default()
    };
    let Ok(mut dsp) = DeEsserSibilanceDsp::new(cfg) else {
        assert!(false);
        return;
    };

    let mut left = [0.0_f32; 512];
    let mut right = [0.0_f32; 512];
    let mut short = [0.0_f32; 128];
    assert_eq!(
        dsp.process_stereo_in_place(&mut left, &mut short),
        Err(DeEsserError::BufferLengthMismatch)
    );
    for idx in 0..left.len() {
        let s = make_sine_sample(idx, 6_500.0, DEFAULT_SAMPLE_RATE_HZ, 0.6);
        left[idx] = s;
        right[idx] = s * 0.5;
    }
    assert!(dsp.process_stereo_in_place(&mut left, &mut right).is_ok());
    assert_eq!(dsp.telemetry().processed_frames, 512);
    assert!(dsp.telemetry().peak_gain_reduction_db > 0.0);

    dsp.reset_peak_hold();
    assert_eq!(
        dsp.telemetry().peak_gain_reduction_db,
        dsp.telemetry().current_gain_reduction_db
    );
    dsp.set_mode(DeEsserMode::WideBand);
    assert_eq!(dsp.config().mode, DeEsserMode::WideBand);
    assert!(dsp.update_config(DeEsserConfig::default()).is_ok());
    let sc = [0.1_f32; 512];
    assert!(
        dsp.process_stereo_sidechain_in_place(&mut left, &mut right, &sc, &sc)
            .is_ok()
    );
}
