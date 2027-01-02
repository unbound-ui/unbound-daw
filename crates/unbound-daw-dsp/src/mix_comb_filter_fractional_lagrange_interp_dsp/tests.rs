use super::{
    CombFilterConfig, CombFilterError, CombTopology, FeedbackPolarity, FixedRingBuffer,
    LagrangeCombFilter, LagrangeOrder, StereoLagrangeCombFilter, damping_coeff_from_cutoff_hz,
    delay_samples_from_hz, delay_samples_from_ms, eval_lagrange3, eval_lagrange4,
    feedback_gain_from_rt60, lagrange3_weights, lagrange4_weights,
};

fn abs_diff(a: f64, b: f64) -> f64 {
    let d = a - b;
    if d < 0.0 { -d } else { d }
}

fn sin_approx(x: f64) -> f64 {
    let pi = 3.141_592_653_589_793;
    let two_pi = 6.283_185_307_179_586;
    let mut r = x;
    while r > pi {
        r -= two_pi;
    }
    while r < -pi {
        r += two_pi;
    }
    let r2 = r * r;
    let mut term = r;
    let mut sum = r;
    let mut k = 1.0;
    while k <= 8.0 {
        term = -term * r2 / ((2.0 * k) * (2.0 * k + 1.0));
        sum += term;
        k += 1.0;
    }
    sum
}

#[test]
fn lagrange3_partition_of_unity_and_cubic_exactness() {
    let mut step = 0;
    while step <= 20 {
        let t = 1.0 + (step as f64) * 0.05;
        let w = lagrange3_weights(t);
        let sum = w[0] + w[1] + w[2] + w[3];
        assert!(abs_diff(sum, 1.0) < 1.0e-12);

        let poly = |x: f64| 0.7 - 1.2 * x + 0.45 * x * x - 0.08 * x * x * x;
        let samples = [poly(0.0), poly(1.0), poly(2.0), poly(3.0)];
        let approx = eval_lagrange3(samples, t);
        assert!(abs_diff(approx, poly(t)) < 1.0e-11);
        step += 1;
    }
}

#[test]
fn lagrange4_partition_of_unity_and_quartic_exactness() {
    let mut step = 0;
    while step <= 20 {
        let t = 1.5 + (step as f64) * 0.05;
        let w = lagrange4_weights(t);
        let sum = w[0] + w[1] + w[2] + w[3] + w[4];
        assert!(abs_diff(sum, 1.0) < 1.0e-12);

        let poly =
            |x: f64| -0.3 + 0.9 * x - 0.25 * x * x + 0.07 * x * x * x - 0.015 * x * x * x * x;
        let samples = [poly(0.0), poly(1.0), poly(2.0), poly(3.0), poly(4.0)];
        let approx = eval_lagrange4(samples, t);
        assert!(abs_diff(approx, poly(t)) < 1.0e-11);
        step += 1;
    }
}

#[test]
fn ring_buffer_wrap_and_fractional_interpolation_accuracy() {
    let mut ring = match FixedRingBuffer::<32>::new() {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut n = 0;
    while n < 50 {
        let x = n as f64;
        let val = 0.25 * x * x - 0.5 * x + 1.0;
        ring.push(val);
        n += 1;
    }

    let latest_n = 49.0;
    let offset = 7.35;
    let target_x = latest_n - offset;
    let target_val = 0.25 * target_x * target_x - 0.5 * target_x + 1.0;

    let v3 = match ring.read_fractional(offset, LagrangeOrder::Third) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let v4 = match ring.read_fractional(offset, LagrangeOrder::Fourth) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(abs_diff(v3, target_val) < 1.0e-9);
    assert!(abs_diff(v4, target_val) < 1.0e-9);

    let boundary_low = ring.read_fractional(0.25, LagrangeOrder::Third);
    let boundary_high = ring.read_fractional(30.75, LagrangeOrder::Fourth);
    assert!(boundary_low.is_ok());
    assert!(boundary_high.is_ok());
    assert_eq!(
        ring.read_fractional(-0.1, LagrangeOrder::Third),
        Err(CombFilterError::DelayOutOfRange)
    );
    assert_eq!(
        ring.read_fractional(31.5, LagrangeOrder::Fourth),
        Err(CombFilterError::DelayOutOfRange)
    );
}

#[test]
fn feedforward_comb_integer_impulse_response() {
    let mut cfg = CombFilterConfig::default_for_sample_rate(48_000.0);
    cfg.topology = CombTopology::Feedforward;
    cfg.order = LagrangeOrder::Third;
    cfg.delay_samples = 6.0;
    cfg.feedforward_gain = 0.6;
    cfg.damping = 0.0;
    cfg.wet_mix = 1.0;
    cfg.smoothing_ms = 0.0;

    let mut comb = match LagrangeCombFilter::<64>::new(cfg) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut out = [0.0; 16];
    let mut i = 0;
    while i < 16 {
        let inp = if i == 0 { 1.0 } else { 0.0 };
        out[i] = comb.process_sample(inp);
        i += 1;
    }

    assert!(abs_diff(out[0], 1.0) < 1.0e-12);
    assert!(abs_diff(out[6], 0.6) < 1.0e-12);
    let mut k = 1;
    while k < 16 {
        if k != 6 {
            assert!(abs_diff(out[k], 0.0) < 1.0e-12);
        }
        k += 1;
    }
}

#[test]
fn feedback_comb_integer_decay_and_polarity() {
    let mut cfg = CombFilterConfig::default_for_sample_rate(48_000.0);
    cfg.topology = CombTopology::Feedback;
    cfg.order = LagrangeOrder::Fourth;
    cfg.polarity = FeedbackPolarity::Negative;
    cfg.delay_samples = 4.0;
    cfg.feedback_gain = 0.5;
    cfg.damping = 0.0;
    cfg.wet_mix = 1.0;
    cfg.smoothing_ms = 0.0;

    let mut comb = match LagrangeCombFilter::<64>::new(cfg) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut out = [0.0; 17];
    let mut i = 0;
    while i < 17 {
        let inp = if i == 0 { 1.0 } else { 0.0 };
        out[i] = comb.process_sample(inp);
        i += 1;
    }

    assert!(abs_diff(out[0], 1.0) < 1.0e-12);
    assert!(abs_diff(out[4], -0.5) < 1.0e-12);
    assert!(abs_diff(out[8], 0.25) < 1.0e-12);
    assert!(abs_diff(out[12], -0.125) < 1.0e-12);
    assert!(abs_diff(out[16], 0.0625) < 1.0e-12);
}

#[test]
fn damping_attenuates_high_frequency_energy_more_than_low_frequency() {
    let sr = 48_000.0;
    let mut cfg_low = CombFilterConfig::default_for_sample_rate(sr);
    cfg_low.topology = CombTopology::Feedback;
    cfg_low.delay_samples = 16.5;
    cfg_low.feedback_gain = 0.75;
    cfg_low.damping = 0.65;
    cfg_low.wet_mix = 1.0;
    cfg_low.smoothing_ms = 0.0;

    let mut comb_low = match LagrangeCombFilter::<128>::new(cfg_low) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut comb_high = match LagrangeCombFilter::<128>::new(cfg_low) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let two_pi = 6.283_185_307_179_586;
    let mut energy_low = 0.0;
    let mut energy_high = 0.0;
    let mut n = 0;
    while n < 400 {
        let nf = n as f64;
        let low_sig = sin_approx(two_pi * 200.0 * nf / sr);
        let high_sig = sin_approx(two_pi * 12_000.0 * nf / sr);
        let yl = comb_low.process_sample(low_sig);
        let yh = comb_high.process_sample(high_sig);
        if n >= 200 {
            energy_low += yl * yl;
            energy_high += yh * yh;
        }
        n += 1;
    }

    assert!(energy_low > energy_high * 2.0);
}

#[test]
fn fourth_order_tracks_fractional_sine_delay_more_accurately_than_third_order() {
    let sr = 48_000.0;
    let freq = 6_000.0;
    let delay = 12.42;
    let two_pi = 6.283_185_307_179_586;

    let mut cfg3 = CombFilterConfig::default_for_sample_rate(sr);
    cfg3.topology = CombTopology::Feedforward;
    cfg3.order = LagrangeOrder::Third;
    cfg3.delay_samples = delay;
    cfg3.feedforward_gain = 1.0;
    cfg3.damping = 0.0;
    cfg3.wet_mix = 1.0;
    cfg3.smoothing_ms = 0.0;

    let mut cfg4 = cfg3;
    cfg4.order = LagrangeOrder::Fourth;

    let mut comb3 = match LagrangeCombFilter::<128>::new(cfg3) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut comb4 = match LagrangeCombFilter::<128>::new(cfg4) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut err3 = 0.0;
    let mut err4 = 0.0;
    let mut n = 0;
    while n < 200 {
        let nf = n as f64;
        let x = sin_approx(two_pi * freq * nf / sr);
        let y3 = comb3.process_sample(x);
        let y4 = comb4.process_sample(x);
        if n >= 40 {
            let ideal_delayed = sin_approx(two_pi * freq * (nf - delay) / sr);
            let ideal_out = x + ideal_delayed;
            let d3 = y3 - ideal_out;
            let d4 = y4 - ideal_out;
            err3 += d3 * d3;
            err4 += d4 * d4;
        }
        n += 1;
    }

    assert!(err4 < err3);
    assert!(err4 < 0.05);
}

#[test]
fn universal_topology_and_wet_dry_mix_and_smoothing() {
    let mut cfg = CombFilterConfig::default_for_sample_rate(48_000.0);
    cfg.topology = CombTopology::Universal;
    cfg.order = LagrangeOrder::Third;
    cfg.delay_samples = 8.0;
    cfg.feedforward_gain = 0.3;
    cfg.feedback_gain = 0.4;
    cfg.damping = 0.0;
    cfg.wet_mix = 0.0;
    cfg.smoothing_ms = 2.0;

    let mut comb = match LagrangeCombFilter::<64>::new(cfg) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let dry_out = comb.process_sample(0.75);
    assert!(abs_diff(dry_out, 0.75) < 1.0e-12);

    assert!(comb.set_wet_mix(1.0).is_ok());
    assert!(comb.set_delay_samples(16.0).is_ok());
    let mut i = 0;
    while i < 10 {
        let _ = comb.process_sample(0.1);
        i += 1;
    }
    let mid_delay = comb.telemetry().current_delay_samples;
    assert!(mid_delay > 8.0 && mid_delay < 16.0);

    comb.snap_parameters();
    assert!(abs_diff(comb.telemetry().current_delay_samples, 16.0) < 1.0e-12);
}

#[test]
fn stereo_comb_filter_processing_and_non_finite_sanitization() {
    let mut cfg = CombFilterConfig::default_for_sample_rate(48_000.0);
    cfg.topology = CombTopology::Feedback;
    cfg.delay_samples = 10.0;
    cfg.feedback_gain = 0.5;
    cfg.damping = 0.1;
    cfg.wet_mix = 1.0;
    cfg.smoothing_ms = 0.0;

    let mut stereo = match StereoLagrangeCombFilter::<64>::new(cfg, 2.0) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let in_l = [
        1.0,
        0.0,
        f64::NAN,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
    ];
    let in_r = [
        1.0,
        0.0,
        f64::INFINITY,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
    ];
    let mut out_l = [0.0; 12];
    let mut out_r = [0.0; 12];

    assert!(
        stereo
            .process_stereo_block(&in_l, &in_r, &mut out_l, &mut out_r)
            .is_ok()
    );

    let mut i = 0;
    while i < 12 {
        assert!(out_l[i].is_finite());
        assert!(out_r[i].is_finite());
        i += 1;
    }

    assert!(abs_diff(out_l[9], 0.0) > 0.1);
    assert!(abs_diff(out_r[9], 0.0) < 1.0e-12);
    assert!(abs_diff(out_r[11], 0.0) > 0.1);

    let (tl, tr) = stereo.telemetry();
    assert_eq!(tl.samples_processed, 12);
    assert_eq!(tr.samples_processed, 12);
    assert_eq!(tl.sanitized_non_finite_count, 1);
    assert_eq!(tr.sanitized_non_finite_count, 1);
}

#[test]
fn helper_conversions_and_validation_errors_in_chinese() {
    let ms_samples = match delay_samples_from_ms(48_000.0, 2.5) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(abs_diff(ms_samples, 120.0) < 1.0e-12);

    let hz_samples = match delay_samples_from_hz(48_000.0, 480.0) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(abs_diff(hz_samples, 100.0) < 1.0e-12);

    let damp = match damping_coeff_from_cutoff_hz(48_000.0, 4_000.0) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(damp > 0.0 && damp < 1.0);

    let fb = match feedback_gain_from_rt60(48_000.0, 480.0, 1.0) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(fb > 0.9 && fb < 0.99);

    assert_eq!(
        FixedRingBuffer::<4>::new().err(),
        Some(CombFilterError::BufferCapacityTooSmall)
    );
    assert_eq!(
        delay_samples_from_ms(100.0, 1.0),
        Err(CombFilterError::InvalidSampleRate)
    );
    assert_eq!(
        delay_samples_from_hz(48_000.0, 25_000.0),
        Err(CombFilterError::InvalidFrequency)
    );
    assert_eq!(
        damping_coeff_from_cutoff_hz(48_000.0, 0.0),
        Err(CombFilterError::InvalidDampingCutoff)
    );
    assert_eq!(
        feedback_gain_from_rt60(48_000.0, 48.0, -1.0),
        Err(CombFilterError::InvalidRt60)
    );

    let all_errors = [
        CombFilterError::InvalidSampleRate,
        CombFilterError::BufferCapacityTooSmall,
        CombFilterError::DelayOutOfRange,
        CombFilterError::InvalidFeedbackGain,
        CombFilterError::InvalidFeedforwardGain,
        CombFilterError::InvalidDamping,
        CombFilterError::InvalidDampingCutoff,
        CombFilterError::InvalidMix,
        CombFilterError::InvalidSmoothingTime,
        CombFilterError::InvalidRt60,
        CombFilterError::InvalidFrequency,
        CombFilterError::InvalidStereoOffset,
        CombFilterError::MismatchedBlockLength,
    ];
    let mut idx = 0;
    while idx < all_errors.len() {
        let msg = all_errors[idx].message_zh();
        assert!(!msg.is_empty());
        assert!(!msg.is_ascii());
        idx += 1;
    }
}

#[test]
fn block_processing_and_in_place_equivalence_and_reset() {
    let mut cfg = CombFilterConfig::default_for_sample_rate(48_000.0);
    cfg.topology = CombTopology::Feedback;
    cfg.order = LagrangeOrder::Fourth;
    cfg.delay_samples = 7.75;
    cfg.feedback_gain = 0.65;
    cfg.damping = 0.25;
    cfg.wet_mix = 0.8;
    cfg.smoothing_ms = 0.0;

    let mut a = match LagrangeCombFilter::<64>::new(cfg) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut b = match LagrangeCombFilter::<64>::new(cfg) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let input = [
        1.0, -0.5, 0.25, 0.0, 0.3, -0.2, 0.1, 0.0, 0.0, 0.0, 0.0, 0.0,
    ];
    let mut out_a = [0.0; 12];
    let mut out_b = input;
    assert!(a.process_block(&input, &mut out_a).is_ok());
    b.process_block_in_place(&mut out_b);

    let mut i = 0;
    while i < 12 {
        assert!(abs_diff(out_a[i], out_b[i]) < 1.0e-12);
        i += 1;
    }

    let mut bad_out = [0.0; 4];
    assert_eq!(
        a.process_block(&input, &mut bad_out),
        Err(CombFilterError::MismatchedBlockLength)
    );

    a.reset();
    assert_eq!(a.telemetry().samples_processed, 0);
    assert!(abs_diff(a.telemetry().damping_filter_state, 0.0) < 1.0e-12);
}
