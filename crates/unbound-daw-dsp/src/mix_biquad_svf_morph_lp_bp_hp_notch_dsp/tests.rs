use super::{
    SvfMorphConfig, SvfMorphCore, SvfMorphError, SvfMorphStereo, SvfResponseMode, compute_coeffs,
    compute_morph_weights, exp_neg_approx, soft_clip_c1, tan_approx,
};
use core::f64::consts::PI;

fn sine_sample(sample_rate_hz: f64, freq_hz: f64, n: usize) -> f64 {
    (2.0 * PI * freq_hz * (n as f64) / sample_rate_hz).sin()
}

fn measure_steady_rms(core: &mut SvfMorphCore, freq_hz: f64, warmup: usize, measure: usize) -> f64 {
    let sr = core.config().sample_rate_hz;
    for n in 0..warmup {
        let _ = core.process_sample(sine_sample(sr, freq_hz, n));
    }
    let mut sum_sq = 0.0;
    for n in warmup..(warmup + measure) {
        let y = core.process_sample(sine_sample(sr, freq_hz, n));
        sum_sq += y * y;
    }
    (sum_sq / (measure as f64)).sqrt()
}

#[test]
fn tan_and_exp_approximations_match_std_reference() {
    let angles = [0.0005, 0.01, 0.1, 0.4, 0.8, 1.2, 1.48];
    for x in angles {
        let err = (tan_approx(x) - x.tan()).abs();
        let rel = err / x.tan().abs().max(1.0);
        assert!(rel < 1.0e-5);
    }
    let decays = [0.0, 0.001, 0.05, 0.25, 1.0, 3.0, 8.0];
    for x in decays {
        let err = (exp_neg_approx(x) - (-x).exp()).abs();
        assert!(err < 1.0e-5);
    }
}

#[test]
fn soft_clip_c1_is_odd_bounded_and_smooth() {
    assert!((soft_clip_c1(0.0)).abs() < 1.0e-12);
    assert!((soft_clip_c1(3.0) - 1.0).abs() < 1.0e-12);
    assert!((soft_clip_c1(-3.0) + 1.0).abs() < 1.0e-12);
    assert!((soft_clip_c1(10.0) - 1.0).abs() < 1.0e-12);
    assert!((soft_clip_c1(-10.0) + 1.0).abs() < 1.0e-12);
    assert!((soft_clip_c1(1.25) + soft_clip_c1(-1.25)).abs() < 1.0e-12);
}

#[test]
fn validate_rejects_invalid_config_with_chinese_errors() {
    let cases = [
        (
            SvfMorphConfig {
                sample_rate_hz: 1_000.0,
                ..SvfMorphConfig::default()
            },
            SvfMorphError::InvalidSampleRate,
        ),
        (
            SvfMorphConfig {
                cutoff_hz: 30_000.0,
                ..SvfMorphConfig::default()
            },
            SvfMorphError::InvalidCutoff,
        ),
        (
            SvfMorphConfig {
                q: 0.01,
                ..SvfMorphConfig::default()
            },
            SvfMorphError::InvalidQ,
        ),
        (
            SvfMorphConfig {
                morph: 1.5,
                ..SvfMorphConfig::default()
            },
            SvfMorphError::InvalidMorph,
        ),
        (
            SvfMorphConfig {
                clamp_ceiling: 0.1,
                ..SvfMorphConfig::default()
            },
            SvfMorphError::InvalidClampCeiling,
        ),
        (
            SvfMorphConfig {
                drive: 0.0,
                ..SvfMorphConfig::default()
            },
            SvfMorphError::InvalidDrive,
        ),
        (
            SvfMorphConfig {
                dry_wet: -0.1,
                ..SvfMorphConfig::default()
            },
            SvfMorphError::InvalidDryWet,
        ),
        (
            SvfMorphConfig {
                smooth_ms: 900.0,
                ..SvfMorphConfig::default()
            },
            SvfMorphError::InvalidSmoothMs,
        ),
    ];

    for (cfg, expected) in cases {
        let err = match SvfMorphCore::new(cfg) {
            Ok(_) => {
                assert!(false);
                return;
            }
            Err(e) => e,
        };
        assert_eq!(err, expected);
        assert!(!err.as_str().is_empty());
        assert!(
            err.as_str()
                .chars()
                .any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
        );
    }
}

#[test]
fn morph_weights_are_continuous_and_partition_unity() {
    for i in 0..=300 {
        let m = (i as f64) / 300.0;
        let (wl, wb, wh, wn) = compute_morph_weights(m);
        assert!(wl >= 0.0 && wb >= 0.0 && wh >= 0.0 && wn >= 0.0);
        assert!((wl + wb + wh + wn - 1.0).abs() < 1.0e-12);
    }
    assert_eq!(compute_morph_weights(0.0), (1.0, 0.0, 0.0, 0.0));
    assert!((compute_morph_weights(1.0 / 3.0).1 - 1.0).abs() < 1.0e-12);
    assert!((compute_morph_weights(2.0 / 3.0).2 - 1.0).abs() < 1.0e-12);
    assert_eq!(compute_morph_weights(1.0), (0.0, 0.0, 0.0, 1.0));
}

#[test]
fn lowpass_bandpass_highpass_and_notch_frequency_responses_hold() {
    let base = SvfMorphConfig {
        sample_rate_hz: 48_000.0,
        cutoff_hz: 2_000.0,
        q: 1.5,
        smooth_ms: 0.0,
        self_osc_clamp: false,
        ..SvfMorphConfig::default()
    };

    let mut lp = match SvfMorphCore::new(SvfMorphConfig {
        mode: SvfResponseMode::LowPass,
        ..base
    }) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let lp_low = measure_steady_rms(&mut lp, 200.0, 1024, 2048);
    lp.reset();
    let lp_high = measure_steady_rms(&mut lp, 12_000.0, 1024, 2048);
    assert!(lp_low > 0.65);
    assert!(lp_high < 0.05);

    let mut hp = match SvfMorphCore::new(SvfMorphConfig {
        mode: SvfResponseMode::HighPass,
        ..base
    }) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let hp_low = measure_steady_rms(&mut hp, 200.0, 1024, 2048);
    hp.reset();
    let hp_high = measure_steady_rms(&mut hp, 12_000.0, 1024, 2048);
    assert!(hp_low < 0.05);
    assert!(hp_high > 0.65);

    let mut bp = match SvfMorphCore::new(SvfMorphConfig {
        mode: SvfResponseMode::BandPass,
        ..base
    }) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let bp_center = measure_steady_rms(&mut bp, 2_000.0, 1024, 2048);
    bp.reset();
    let bp_low = measure_steady_rms(&mut bp, 200.0, 1024, 2048);
    assert!(bp_center > 0.65);
    assert!(bp_low < 0.15);

    let mut notch = match SvfMorphCore::new(SvfMorphConfig {
        mode: SvfResponseMode::Notch,
        ..base
    }) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let notch_center = measure_steady_rms(&mut notch, 2_000.0, 2048, 2048);
    notch.reset();
    let notch_low = measure_steady_rms(&mut notch, 200.0, 1024, 2048);
    assert!(notch_center < 0.05);
    assert!(notch_low > 0.65);
}

#[test]
fn self_oscillation_clamp_keeps_extreme_q_bounded() {
    let cfg = SvfMorphConfig {
        sample_rate_hz: 48_000.0,
        cutoff_hz: 1_000.0,
        q: 100.0,
        mode: SvfResponseMode::BandPass,
        bp_normalized: false,
        self_osc_clamp: true,
        clamp_ceiling: 1.5,
        smooth_ms: 0.0,
        ..SvfMorphConfig::default()
    };
    let mut core = match SvfMorphCore::new(cfg) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    core.prime_impulse(2.0);
    let mut max_abs = 0.0;
    for n in 0..8192 {
        let drive = if n % 128 == 0 { 1.2 } else { 0.0 };
        let y = core.process_sample(drive);
        assert!(y.is_finite());
        let a = y.abs();
        if a > max_abs {
            max_abs = a;
        }
    }
    assert!(max_abs <= 1.51);
    assert!(core.metrics().clamp_events > 0);
}

#[test]
fn nan_and_inf_inputs_are_sanitized_without_poisoning_state() {
    let mut core = match SvfMorphCore::new(SvfMorphConfig::default()) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let y1 = core.process_sample(f64::NAN);
    let y2 = core.process_sample(f64::INFINITY);
    let y3 = core.process_sample(f64::NEG_INFINITY);
    let y4 = core.process_sample(0.25);
    assert!(y1.is_finite() && y2.is_finite() && y3.is_finite() && y4.is_finite());
    assert_eq!(core.metrics().sanitized_events, 3);
}

#[test]
fn stereo_processor_handles_buffer_mismatch_and_matches_mono() {
    let cfg = SvfMorphConfig {
        morph: 0.42,
        smooth_ms: 0.0,
        ..SvfMorphConfig::default()
    };
    let mut stereo = match SvfMorphStereo::new(cfg) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut l_bad = [0.1, 0.2, 0.3];
    let mut r_bad = [0.1, 0.2];
    let err = stereo.process_buffers(&mut l_bad, &mut r_bad);
    assert_eq!(err, Err(SvfMorphError::BufferLengthMismatch));

    let mut l = [0.5, -0.3, 0.2, 0.0];
    let mut r = [0.5, -0.3, 0.2, 0.0];
    assert_eq!(stereo.process_buffers(&mut l, &mut r), Ok(()));
    assert!((l[0] - r[0]).abs() < 1.0e-12);
    assert!((l[3] - r[3]).abs() < 1.0e-12);

    let coeffs = compute_coeffs(48_000.0, 1_000.0, 0.707_1, 0.5);
    assert!(coeffs.g.is_finite() && coeffs.a1.is_finite() && coeffs.a2.is_finite());
}

#[test]
fn parameter_smoothing_transitions_without_step_discontinuity() {
    let mut core = match SvfMorphCore::new(SvfMorphConfig {
        cutoff_hz: 400.0,
        morph: 0.0,
        smooth_ms: 15.0,
        ..SvfMorphConfig::default()
    }) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let prev = core.process_sample(0.4);
    assert_eq!(core.set_cutoff_hz(4_000.0), Ok(()));
    assert_eq!(core.set_morph(0.65), Ok(()));
    let mut last = prev;
    let mut max_jump = 0.0;
    for _ in 0..512 {
        let cur = core.process_sample(0.4);
        let jump = (cur - last).abs();
        if jump > max_jump {
            max_jump = jump;
        }
        last = cur;
    }
    assert!(max_jump < 0.5);
}
