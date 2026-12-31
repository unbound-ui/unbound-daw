use super::{
    BandStereoParams, DENORMAL_FLUSH_THRESHOLD, MAX_CORRELATION_WINDOW_SAMPLES, StereoBandIndex,
    StereoImagerConfig, StereoImagerError, StereoImagerMsDsp, sanitize_sample,
};
use core::f64::consts::PI;

fn must_ok<T, E: core::fmt::Display>(result: Result<T, E>) -> T {
    match result {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            loop {}
        }
    }
}

fn contains_ascii_letter_word(text: &str, forbidden: &str) -> bool {
    text.split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .any(|token| token.eq_ignore_ascii_case(forbidden))
}

fn rms(samples: &[f32]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum: f64 = samples
        .iter()
        .map(|&s| {
            let v = f64::from(s);
            v * v
        })
        .sum();
    (sum / (samples.len() as f64)).sqrt()
}

fn sine_sample(freq_hz: f32, sample_rate_hz: f32, frame: usize) -> f32 {
    (2.0 * PI * f64::from(freq_hz) * (frame as f64) / f64::from(sample_rate_hz)).sin() as f32
}

#[test]
fn unity_config_preserves_stereo_energy_across_frequencies() {
    let sample_rate = 48_000.0;
    let config = StereoImagerConfig {
        sample_rate_hz: sample_rate,
        low_mono_maker_enabled: false,
        smoothing_ms: 0.0,
        ..StereoImagerConfig::default()
    };
    let mut dsp = must_ok(StereoImagerMsDsp::new(config));

    for &freq in &[60.0_f32, 250.0, 1_000.0, 4_000.0, 12_000.0] {
        dsp.reset();
        let mut in_l = [0.0_f32; 2_048];
        let mut in_r = [0.0_f32; 2_048];
        let mut out_l = [0.0_f32; 2_048];
        let mut out_r = [0.0_f32; 2_048];

        for i in 0..2_048 {
            let s_l = sine_sample(freq, sample_rate, i) * 0.5;
            let s_r = sine_sample(freq, sample_rate, i + 7) * 0.35;
            in_l[i] = s_l;
            in_r[i] = s_r;
            let (ol, or) = dsp.process_frame(s_l, s_r);
            out_l[i] = ol;
            out_r[i] = or;
        }

        let err_l = (rms(&out_l[512..]) - rms(&in_l[512..])).abs();
        let err_r = (rms(&out_r[512..]) - rms(&in_r[512..])).abs();
        assert!(err_l < 0.015, "freq={freq} err_l={err_l}");
        assert!(err_r < 0.015, "freq={freq} err_r={err_r}");
    }
}

#[test]
fn low_mono_maker_collapses_sub_bass_side_and_keeps_high_stereo() {
    let sample_rate = 48_000.0;
    let config = StereoImagerConfig {
        sample_rate_hz: sample_rate,
        low_mono_maker_enabled: true,
        low_mono_maker_hz: 150.0,
        smoothing_ms: 0.0,
        ..StereoImagerConfig::default()
    };
    let mut dsp = must_ok(StereoImagerMsDsp::new(config));

    let mut sub_diff = 0.0_f64;
    for i in 0..4_096 {
        let s = sine_sample(50.0, sample_rate, i) * 0.6;
        let (ol, or) = dsp.process_frame(s, -s);
        if i >= 2_048 {
            let diff = f64::from(ol - or);
            sub_diff += diff * diff;
        }
    }
    let sub_side_rms = (sub_diff / 2_048.0).sqrt();
    assert!(sub_side_rms < 0.02, "sub_side_rms={sub_side_rms}");

    dsp.reset();
    let mut high_diff = 0.0_f64;
    for i in 0..4_096 {
        let s = sine_sample(6_000.0, sample_rate, i) * 0.6;
        let (ol, or) = dsp.process_frame(s, -s);
        if i >= 1_024 {
            let diff = f64::from(ol - or);
            high_diff += diff * diff;
        }
    }
    let high_side_rms = (high_diff / 3_072.0).sqrt();
    assert!(high_side_rms > 0.7, "high_side_rms={high_side_rms}");
}

#[test]
fn per_band_width_zero_forces_mono_and_wide_boosts_side() {
    let sample_rate = 48_000.0;
    let mut config = StereoImagerConfig {
        sample_rate_hz: sample_rate,
        low_mono_maker_enabled: false,
        smoothing_ms: 0.0,
        ..StereoImagerConfig::default()
    };
    config.bands[StereoBandIndex::Mid.as_usize()].width = 0.0;
    let mut dsp = must_ok(StereoImagerMsDsp::new(config));

    for i in 0..2_048 {
        let s = sine_sample(1_000.0, sample_rate, i) * 0.5;
        let _ = dsp.process_frame(s, -s);
    }
    let mono_tel = dsp.telemetry();
    assert!(mono_tel.output_side_rms < 0.03);
    assert!(mono_tel.output_correlation > 0.9 || mono_tel.output_mid_rms < 0.05);

    config.bands[StereoBandIndex::Mid.as_usize()].width = 2.0;
    must_ok(dsp.set_config(config));
    dsp.snap_parameters();
    dsp.reset();

    for i in 0..2_048 {
        let s_l = sine_sample(1_000.0, sample_rate, i) * 0.4;
        let s_r = sine_sample(1_000.0, sample_rate, i) * 0.1;
        let _ = dsp.process_frame(s_l, s_r);
    }
    let wide_tel = dsp.telemetry();
    assert!(wide_tel.bands[StereoBandIndex::Mid.as_usize()].side_rms > 0.15);
    assert!(wide_tel.bands[StereoBandIndex::Mid.as_usize()].width_ratio > 0.25);
}

#[test]
fn sliding_window_correlation_tracks_in_phase_and_anti_phase() {
    let sample_rate = 48_000.0;
    let config = StereoImagerConfig {
        sample_rate_hz: sample_rate,
        low_mono_maker_enabled: false,
        correlation_window_samples: 128,
        smoothing_ms: 0.0,
        ..StereoImagerConfig::default()
    };
    let mut dsp = must_ok(StereoImagerMsDsp::new(config));

    for i in 0..1_024 {
        let s = sine_sample(1_000.0, sample_rate, i) * 0.5;
        let _ = dsp.process_frame(s, s);
    }
    let in_phase = dsp.telemetry();
    assert!(in_phase.output_correlation > 0.99);
    assert!(in_phase.bands[StereoBandIndex::Mid.as_usize()].correlation > 0.99);

    for i in 0..1_024 {
        let s = sine_sample(1_000.0, sample_rate, i) * 0.5;
        let _ = dsp.process_frame(s, -s);
    }
    let anti_phase = dsp.telemetry();
    assert!(anti_phase.output_correlation < -0.99);
    assert!(anti_phase.bands[StereoBandIndex::Mid.as_usize()].correlation < -0.99);
}

#[test]
fn sanitizes_nan_inf_and_subnormal_samples() {
    let (z_nan, f_nan) = sanitize_sample(f32::NAN);
    assert_eq!(z_nan, 0.0);
    assert!(f_nan);

    let (z_inf, f_inf) = sanitize_sample(f32::INFINITY);
    assert_eq!(z_inf, 0.0);
    assert!(f_inf);

    let (z_sub, f_sub) = sanitize_sample(DENORMAL_FLUSH_THRESHOLD * 0.1);
    assert_eq!(z_sub, 0.0);
    assert!(f_sub);

    let mut dsp = must_ok(StereoImagerMsDsp::new(StereoImagerConfig::default()));
    let mut left = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        DENORMAL_FLUSH_THRESHOLD * 0.01,
        0.25,
    ];
    let mut right = [
        f32::NEG_INFINITY,
        f32::NAN,
        DENORMAL_FLUSH_THRESHOLD * 0.05,
        0.0,
        -0.25,
    ];
    must_ok(dsp.process_block(&mut left, &mut right));
    for s in left.iter().chain(right.iter()) {
        assert!(s.is_finite());
        assert!(*s == 0.0 || s.abs() >= DENORMAL_FLUSH_THRESHOLD);
    }
    let tel = dsp.telemetry();
    assert!(tel.sanitized_sample_count >= 6);
    assert!(tel.output_correlation.is_finite());
}

#[test]
fn solo_and_bypass_behave_deterministically() {
    let sample_rate = 48_000.0;
    let mut config = StereoImagerConfig {
        sample_rate_hz: sample_rate,
        low_mono_maker_enabled: false,
        smoothing_ms: 0.0,
        ..StereoImagerConfig::default()
    };
    config.bands[StereoBandIndex::High.as_usize()].solo = true;
    let mut dsp = must_ok(StereoImagerMsDsp::new(config));

    let mut low_out = [0.0_f32; 1_024];
    for i in 0..1_024 {
        let s = sine_sample(60.0, sample_rate, i) * 0.5;
        let (ol, _) = dsp.process_frame(s, s);
        low_out[i] = ol;
    }
    assert!(rms(&low_out[512..]) < 0.02);

    config.bypass = true;
    must_ok(dsp.set_config(config));
    let (ol, or) = dsp.process_frame(0.3, -0.4);
    assert_eq!(ol, 0.3);
    assert_eq!(or, -0.4);
}

#[test]
fn validation_errors_are_simplified_chinese() {
    let invalid_cases = [
        StereoImagerConfig {
            sample_rate_hz: 1_000.0,
            ..StereoImagerConfig::default()
        },
        StereoImagerConfig {
            low_mid_crossover_hz: 5_000.0,
            mid_high_crossover_hz: 3_000.0,
            ..StereoImagerConfig::default()
        },
        StereoImagerConfig {
            low_mono_maker_hz: f32::NAN,
            ..StereoImagerConfig::default()
        },
        StereoImagerConfig {
            correlation_window_samples: MAX_CORRELATION_WINDOW_SAMPLES + 1,
            ..StereoImagerConfig::default()
        },
        StereoImagerConfig {
            smoothing_ms: -1.0,
            ..StereoImagerConfig::default()
        },
        StereoImagerConfig {
            bands: [
                BandStereoParams {
                    width: 4.0,
                    ..BandStereoParams::default()
                },
                BandStereoParams::default(),
                BandStereoParams::default(),
            ],
            ..StereoImagerConfig::default()
        },
        StereoImagerConfig {
            bands: [
                BandStereoParams::default(),
                BandStereoParams {
                    mid_gain_db: 30.0,
                    ..BandStereoParams::default()
                },
                BandStereoParams::default(),
            ],
            ..StereoImagerConfig::default()
        },
    ];

    for cfg in invalid_cases {
        let err = match StereoImagerMsDsp::new(cfg) {
            Ok(_) => {
                assert!(false, "expected validation error");
                continue;
            }
            Err(e) => e,
        };
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
        assert!(!contains_ascii_letter_word(&msg, "invalid"));
        assert!(!contains_ascii_letter_word(&msg, "error"));
    }

    let mut dsp = must_ok(StereoImagerMsDsp::new(StereoImagerConfig::default()));
    let mut left = [0.0_f32; 4];
    let mut right = [0.0_f32; 3];
    let err = match dsp.process_block(&mut left, &mut right) {
        Ok(()) => {
            assert!(false, "expected buffer mismatch error");
            StereoImagerError::BufferLengthMismatch {
                left_len: 4,
                right_len: 3,
            }
        }
        Err(e) => e,
    };
    let msg = err.to_string();
    assert!(msg.contains("立体声缓冲长度不一致"));
}

#[test]
fn set_band_params_and_recompute_window_stay_stable() {
    let mut dsp = must_ok(StereoImagerMsDsp::new(StereoImagerConfig::default()));
    must_ok(dsp.set_band_params(
        StereoBandIndex::High,
        BandStereoParams {
            width: 1.8,
            mid_gain_db: -1.5,
            side_gain_db: 2.0,
            solo: false,
            bypass: false,
        },
    ));
    dsp.snap_parameters();

    for i in 0..2_500 {
        let s_l = sine_sample(8_000.0, 48_000.0, i) * 0.3;
        let s_r = sine_sample(8_000.0, 48_000.0, i + 3) * 0.3;
        let (ol, or) = dsp.process_frame(s_l, s_r);
        assert!(ol.is_finite());
        assert!(or.is_finite());
    }
    let tel = dsp.telemetry();
    assert!(tel.output_correlation.is_finite());
    assert!(tel.output_correlation >= -1.0 && tel.output_correlation <= 1.0);
    assert!(tel.bands[StereoBandIndex::High.as_usize()].correlation >= -1.0);
    assert!(tel.bands[StereoBandIndex::High.as_usize()].correlation <= 1.0);
}
