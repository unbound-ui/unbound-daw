use super::*;

fn sin_approx(x: f64) -> f64 {
    let mut t = x % TAU;
    if t > core::f64::consts::PI {
        t -= TAU;
    } else if t < -core::f64::consts::PI {
        t += TAU;
    }
    let t2 = t * t;
    let t3 = t2 * t;
    let t5 = t3 * t2;
    let t7 = t5 * t2;
    let t9 = t7 * t2;
    let t11 = t9 * t2;
    t - t3 / 6.0 + t5 / 120.0 - t7 / 5_040.0 + t9 / 362_880.0 - t11 / 39_916_800.0
}

fn cos_approx(x: f64) -> f64 {
    sin_approx(x + core::f64::consts::FRAC_PI_2)
}

fn alias_energy_ratio(sample_rate: f64, freq_hz: f64, mode: AntialiasMode, drive_db: f64) -> f64 {
    let params = SoftClipParams {
        sample_rate_hz: sample_rate,
        mode,
        drive_db,
        output_trim_db: 0.0,
        mix: 1.0,
        bias: 0.0,
        asymmetry: 0.0,
        ceiling: 1.0,
        dc_block_hz: 0.0,
        smoothing_ms: 0.0,
        compensate_bias_dc: false,
        normalize_output: false,
    };
    let mut ch = CubicSoftClipAdaaChannel::new(params).ok();
    let total = 1024usize;
    let warmup = 64usize;
    let mut buf = [0.0f64; 1024];
    for (i, slot) in buf.iter_mut().enumerate() {
        let x = sin_approx(TAU * freq_hz * (i as f64) / sample_rate);
        if let Some(ref mut proc_ch) = ch {
            *slot = proc_ch.process_sample(x);
        }
    }
    let len = total - warmup;
    let mut high_diff = 0.0;
    let mut total_energy = 0.0;
    for i in warmup..(total - 1) {
        let d = buf[i + 1] - buf[i];
        high_diff += d * d;
        total_energy += buf[i] * buf[i];
    }
    let _ = cos_approx(0.0);
    if total_energy <= 1.0e-18 || len == 0 {
        0.0
    } else {
        high_diff / total_energy
    }
}

#[test]
fn canonical_cubic_transfer_properties() {
    assert!((CubicSoftClipKernel::eval_f(0.0)).abs() < 1.0e-15);
    assert!((CubicSoftClipKernel::eval_f(1.0) - TWO_THIRDS).abs() < 1.0e-15);
    assert!((CubicSoftClipKernel::eval_f(-1.0) + TWO_THIRDS).abs() < 1.0e-15);
    assert!((CubicSoftClipKernel::eval_f(3.0) - TWO_THIRDS).abs() < 1.0e-15);
    assert!((CubicSoftClipKernel::eval_f(-3.0) + TWO_THIRDS).abs() < 1.0e-15);
    assert!((CubicSoftClipKernel::eval_derivative(0.0) - 1.0).abs() < 1.0e-15);
    assert!(CubicSoftClipKernel::eval_derivative(1.0).abs() < 1.0e-15);
    assert!(CubicSoftClipKernel::eval_derivative(-1.0).abs() < 1.0e-15);
    assert!(CubicSoftClipKernel::eval_derivative(2.5).abs() < 1.0e-15);
    for step in -20..=20 {
        let x = (step as f64) * 0.1;
        assert!((CubicSoftClipKernel::eval_f(x) + CubicSoftClipKernel::eval_f(-x)).abs() < 1.0e-15);
    }
}

#[test]
fn antiderivative_consistency_via_finite_difference() {
    let h = 1.0e-6;
    let points = [-2.5, -1.5, -1.0, -0.7, -0.25, 0.0, 0.3, 0.85, 1.0, 1.4, 2.8];
    for &x in &points {
        let num_f =
            (CubicSoftClipKernel::eval_f1(x + h) - CubicSoftClipKernel::eval_f1(x - h)) / (2.0 * h);
        let exact_f = CubicSoftClipKernel::eval_f(x);
        assert!((num_f - exact_f).abs() < 1.0e-6);

        let num_f1 =
            (CubicSoftClipKernel::eval_f2(x + h) - CubicSoftClipKernel::eval_f2(x - h)) / (2.0 * h);
        let exact_f1 = CubicSoftClipKernel::eval_f1(x);
        assert!((num_f1 - exact_f1).abs() < 1.0e-6);
    }
}

#[test]
fn antiderivative_parity_and_continuity() {
    let boundary = 1.0;
    let eps = 1.0e-9;
    assert!(
        (CubicSoftClipKernel::eval_f1(boundary - eps)
            - CubicSoftClipKernel::eval_f1(boundary + eps))
        .abs()
            < 1.0e-7
    );
    assert!(
        (CubicSoftClipKernel::eval_f1(-boundary - eps)
            - CubicSoftClipKernel::eval_f1(-boundary + eps))
        .abs()
            < 1.0e-7
    );
    assert!(
        (CubicSoftClipKernel::eval_f2(boundary - eps)
            - CubicSoftClipKernel::eval_f2(boundary + eps))
        .abs()
            < 1.0e-7
    );
    assert!(
        (CubicSoftClipKernel::eval_f2(-boundary - eps)
            - CubicSoftClipKernel::eval_f2(-boundary + eps))
        .abs()
            < 1.0e-7
    );

    for step in -30..=30 {
        let x = (step as f64) * 0.1;
        assert!(
            (CubicSoftClipKernel::eval_f1(x) - CubicSoftClipKernel::eval_f1(-x)).abs() < 1.0e-14
        );
        assert!(
            (CubicSoftClipKernel::eval_f2(x) + CubicSoftClipKernel::eval_f2(-x)).abs() < 1.0e-14
        );
    }
}

#[test]
fn adaa1_and_adaa2_ill_conditioned_fallbacks() {
    let (y1, fb1) = CubicSoftClipKernel::eval_adaa1(0.4, 0.4, DEFAULT_EPSILON_1);
    assert!(fb1);
    assert!((y1 - CubicSoftClipKernel::eval_f(0.4)).abs() < 1.0e-12);

    let (y1_near, fb1_near) = CubicSoftClipKernel::eval_adaa1(0.4 + 1.0e-7, 0.4, DEFAULT_EPSILON_1);
    assert!(fb1_near);
    assert!((y1_near - CubicSoftClipKernel::eval_f(0.4)).abs() < 1.0e-6);

    let (y2_same, fb2_same) = CubicSoftClipKernel::eval_adaa2(0.5, 0.5, 0.5, DEFAULT_EPSILON_2);
    assert!(fb2_same);
    assert!((y2_same - CubicSoftClipKernel::eval_f(0.5)).abs() < 1.0e-12);

    let (y2_loop, fb2_loop) =
        CubicSoftClipKernel::eval_adaa2(0.6, 0.2, 0.6 + 1.0e-6, DEFAULT_EPSILON_2);
    assert!(fb2_loop);
    assert!(y2_loop.is_finite());
    assert!(y2_loop > 0.2 && y2_loop < 0.6);

    let (y2_norm, fb2_norm) = CubicSoftClipKernel::eval_adaa2(0.9, 0.2, -0.5, DEFAULT_EPSILON_2);
    assert!(!fb2_norm);
    assert!(y2_norm.is_finite());
}

#[test]
fn adaa2_matches_constant_and_linear_segments() {
    let x = 0.35;
    let (y1, _) = CubicSoftClipKernel::eval_adaa1(x, x, DEFAULT_EPSILON_1);
    let (y2, _) = CubicSoftClipKernel::eval_adaa2(x, x, x, DEFAULT_EPSILON_2);
    let direct = CubicSoftClipKernel::eval_f(x);
    assert!((y1 - direct).abs() < 1.0e-12);
    assert!((y2 - direct).abs() < 1.0e-12);
}

#[test]
fn validation_rejects_invalid_params_with_chinese_messages() {
    let base = SoftClipParams::default();
    let cases = [
        (
            SoftClipParams {
                sample_rate_hz: 100.0,
                ..base
            },
            WaveshaperError::InvalidSampleRate,
        ),
        (
            SoftClipParams {
                sample_rate_hz: f64::NAN,
                ..base
            },
            WaveshaperError::InvalidSampleRate,
        ),
        (
            SoftClipParams {
                drive_db: 50.0,
                ..base
            },
            WaveshaperError::InvalidDriveDb,
        ),
        (
            SoftClipParams {
                output_trim_db: -60.0,
                ..base
            },
            WaveshaperError::InvalidOutputTrimDb,
        ),
        (
            SoftClipParams { mix: 1.5, ..base },
            WaveshaperError::InvalidMix,
        ),
        (
            SoftClipParams { bias: 0.9, ..base },
            WaveshaperError::InvalidBias,
        ),
        (
            SoftClipParams {
                asymmetry: -1.5,
                ..base
            },
            WaveshaperError::InvalidAsymmetry,
        ),
        (
            SoftClipParams {
                ceiling: 0.0,
                ..base
            },
            WaveshaperError::InvalidCeiling,
        ),
        (
            SoftClipParams {
                dc_block_hz: 500.0,
                ..base
            },
            WaveshaperError::InvalidDcBlockHz,
        ),
        (
            SoftClipParams {
                smoothing_ms: -1.0,
                ..base
            },
            WaveshaperError::InvalidSmoothingMs,
        ),
    ];
    for (params, want_err) in cases {
        let res = params.validate();
        assert_eq!(res, Err(want_err));
        assert!(!want_err.message().is_empty());
        assert!(!want_err.message().is_ascii());
    }
}

#[test]
fn exp_and_db_conversion_accuracy() {
    assert!((db_to_linear(0.0) - 1.0).abs() < 1.0e-9);
    assert!((db_to_linear(20.0) - 10.0).abs() < 1.0e-8);
    assert!((db_to_linear(-20.0) - 0.1).abs() < 1.0e-9);
    assert!((db_to_linear(6.020599913279624) - 2.0).abs() < 1.0e-8);
}

#[test]
fn channel_process_and_metrics_tracking() {
    let params = SoftClipParams::default()
        .with_drive_db(12.0)
        .with_mode(AntialiasMode::Adaa2)
        .with_dc_block_hz(0.0)
        .with_smoothing_ms(0.0);
    let mut ch = match CubicSoftClipAdaaChannel::new(params) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let input = [0.0, 0.25, 0.8, 1.2, f64::NAN, -0.9, -1.5, 0.0];
    let mut output = [0.0; 8];
    assert_eq!(ch.process_block(&input, &mut output), Ok(()));
    for &y in &output {
        assert!(y.is_finite());
        assert!(y.abs() <= 1.0001);
    }
    let m = ch.metrics();
    assert_eq!(m.processed_samples, 8);
    assert_eq!(m.non_finite_sanitized, 1);
    assert!(m.clip_samples > 0);
    assert!(m.clip_ratio() > 0.0);
    assert!(m.peak_output > 0.5);

    let mut short_out = [0.0; 4];
    assert_eq!(
        ch.process_block(&input, &mut short_out),
        Err(WaveshaperError::MismatchedBufferLength)
    );
}

#[test]
fn stereo_linked_processing_and_reset() {
    let params = SoftClipParams::default()
        .with_drive_db(6.0)
        .with_mode(AntialiasMode::Adaa1)
        .with_smoothing_ms(0.0);
    let mut stereo = match CubicSoftClipAdaaStereo::new(params) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!((stereo.latency_samples() - 0.5).abs() < 1.0e-12);
    let left_in = [0.0, 0.3, 0.6, -0.4];
    let right_in = [0.0, -0.3, -0.6, 0.4];
    let mut left_out = [0.0; 4];
    let mut right_out = [0.0; 4];
    assert_eq!(
        stereo.process_block(&left_in, &right_in, &mut left_out, &mut right_out),
        Ok(())
    );
    for i in 0..4 {
        assert!((left_out[i] + right_out[i]).abs() < 1.0e-12);
    }
    let combined = stereo.combined_metrics();
    assert_eq!(combined.processed_samples, 8);
    stereo.reset();
    assert_eq!(stereo.combined_metrics().processed_samples, 0);
}

#[test]
fn adaa_reduces_high_frequency_aliasing_energy() {
    let sr = 48_000.0;
    let freq = 9_700.0;
    let drive = 18.0;
    let e_direct = alias_energy_ratio(sr, freq, AntialiasMode::Direct, drive);
    let e_adaa1 = alias_energy_ratio(sr, freq, AntialiasMode::Adaa1, drive);
    let e_adaa2 = alias_energy_ratio(sr, freq, AntialiasMode::Adaa2, drive);
    assert!(e_adaa1 <= e_direct);
    assert!(e_adaa2 <= e_adaa1 + 1.0e-4);
}
