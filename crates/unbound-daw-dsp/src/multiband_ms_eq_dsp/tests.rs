use super::*;
use core::f64::consts::PI;

fn make_neutral_config() -> MultibandMsEqConfig {
    let mut cfg = MultibandMsEqConfig::default();
    let mut idx = 0;
    while idx < BAND_COUNT {
        cfg.bands[idx].mid.ratio = 1.0;
        cfg.bands[idx].mid.static_gain_db = 0.0;
        cfg.bands[idx].side.ratio = 1.0;
        cfg.bands[idx].side.static_gain_db = 0.0;
        idx += 1;
    }
    cfg
}

fn measure_rms_db(samples: &[f32]) -> f32 {
    let mut acc = 0.0_f64;
    let mut idx = 0;
    while idx < samples.len() {
        let v = f64::from(samples[idx]);
        acc += v * v;
        idx += 1;
    }
    let rms = (acc / samples.len().max(1) as f64).sqrt() as f32;
    linear_to_db(rms)
}

#[test]
fn crossover_reconstruction_is_flat_across_spectrum() {
    let sr = 48_000.0;
    let cfg = make_neutral_config();
    let test_freqs = [40.0, 120.0, 440.0, 1_200.0, 3_000.0, 6_500.0, 12_000.0];
    let mut fi = 0;
    while fi < test_freqs.len() {
        let freq = test_freqs[fi];
        let Ok(mut proc) = MultibandMsEqProcessor::new(sr, cfg) else {
            assert!(false);
            return;
        };
        let total = 8_192;
        let skip = 4_096;
        let mut input = [0.0_f32; 4_096];
        let mut output = [0.0_f32; 4_096];
        let mut frame = 0;
        while frame < total {
            let x = (2.0 * PI * freq * frame as f64 / sr).sin() as f32 * 0.5;
            let (out_l, _) = proc.process_frame(x, x);
            if frame >= skip {
                input[frame - skip] = x;
                output[frame - skip] = out_l;
            }
            frame += 1;
        }
        let in_db = measure_rms_db(&input);
        let out_db = measure_rms_db(&output);
        let diff = (out_db - in_db).abs();
        assert!(diff < 0.15);
        fi += 1;
    }
}

#[test]
fn mid_and_side_processing_are_independent() {
    let sr = 48_000.0;
    let mut cfg = make_neutral_config();
    cfg.bands[2].mid.static_gain_db = -12.0;
    cfg.bands[2].mid.gain_smooth_ms = 0.2;
    cfg.bands[2].side.static_gain_db = 0.0;
    cfg.bands[2].side.gain_smooth_ms = 0.2;

    let Ok(mut proc) = MultibandMsEqProcessor::new(sr, cfg) else {
        assert!(false);
        return;
    };

    let freq = 2_500.0;
    let mut mid_out_sum = 0.0_f64;
    let mut side_out_sum = 0.0_f64;
    let mut frame = 0;
    while frame < 4_096 {
        let s = (2.0 * PI * freq * frame as f64 / sr).sin() as f32 * 0.5;
        let (out_l, out_r) = proc.process_frame(s, -s);
        if frame >= 2_048 {
            let (m, sd) = ms_encode(out_l, out_r);
            mid_out_sum += f64::from(m * m);
            side_out_sum += f64::from(sd * sd);
        }
        frame += 1;
    }
    assert!(mid_out_sum < 1.0e-8);
    assert!(side_out_sum > 100.0);

    proc.reset();
    let mut mid_only_sum = 0.0_f64;
    let mut side_only_sum = 0.0_f64;
    frame = 0;
    while frame < 4_096 {
        let s = (2.0 * PI * freq * frame as f64 / sr).sin() as f32 * 0.5;
        let (out_l, out_r) = proc.process_frame(s, s);
        if frame >= 2_048 {
            let (m, sd) = ms_encode(out_l, out_r);
            mid_only_sum += f64::from(m * m);
            side_only_sum += f64::from(sd * sd);
        }
        frame += 1;
    }
    assert!(side_only_sum < 1.0e-8);
    assert!(mid_only_sum > 1.0);
    assert!(mid_only_sum < side_out_sum * 0.25);
}

#[test]
fn soft_knee_curve_is_monotonic_continuous_and_bounded() {
    let threshold = -18.0;
    let ratio = 4.0;
    let knee = 8.0;
    let max_gr = 10.0;

    let below = soft_knee_gain_reduction_db(-22.0, threshold, ratio, knee, max_gr);
    let edge_low = soft_knee_gain_reduction_db(-21.9, threshold, ratio, knee, max_gr);
    let center = soft_knee_gain_reduction_db(-18.0, threshold, ratio, knee, max_gr);
    let edge_high = soft_knee_gain_reduction_db(-14.0, threshold, ratio, knee, max_gr);
    let above = soft_knee_gain_reduction_db(-6.0, threshold, ratio, knee, max_gr);
    let clamped = soft_knee_gain_reduction_db(20.0, threshold, ratio, knee, max_gr);

    assert!(below == 0.0);
    assert!(edge_low > 0.0 && edge_low < 0.01);
    assert!((center - 0.75).abs() < 1.0e-4);
    assert!((edge_high - 3.0).abs() < 1.0e-4);
    assert!((above - 9.0).abs() < 1.0e-4);
    assert!((clamped - max_gr).abs() < 1.0e-4);
}

#[test]
fn dynamic_gain_smoothing_prevents_step_discontinuity() {
    let sr = 48_000.0;
    let mut cfg = make_neutral_config();
    cfg.bands[1].mid.threshold_db = -24.0;
    cfg.bands[1].mid.ratio = 8.0;
    cfg.bands[1].mid.knee_db = 4.0;
    cfg.bands[1].mid.attack_ms = 5.0;
    cfg.bands[1].mid.release_ms = 80.0;
    cfg.bands[1].mid.gain_smooth_ms = 15.0;

    let Ok(mut proc) = MultibandMsEqProcessor::new(sr, cfg) else {
        assert!(false);
        return;
    };

    let mut prev_gr = 0.0_f32;
    let mut max_step = 0.0_f32;
    let mut frame = 0;
    while frame < 1_500 {
        let s = (2.0 * PI * 400.0 * frame as f64 / sr).sin() as f32 * 0.9;
        let _ = proc.process_frame(s, s);
        let gr = proc.telemetry().mid_gain_reduction_db[1];
        let step = (gr - prev_gr).abs();
        if step > max_step {
            max_step = step;
        }
        prev_gr = gr;
        frame += 1;
    }
    assert!(prev_gr > 4.0);
    assert!(max_step < 0.5);
}

#[test]
fn sanitizes_nan_inf_and_subnormal_samples() {
    let sr = 48_000.0;
    let cfg = MultibandMsEqConfig::default();
    let Ok(mut proc) = MultibandMsEqProcessor::new(sr, cfg) else {
        assert!(false);
        return;
    };

    let mut left = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        1.0e-40_f32,
        -0.0_f32,
        0.25,
    ];
    let mut right = [
        f32::NEG_INFINITY,
        f32::NAN,
        1.0e-38_f32,
        f32::INFINITY,
        -1.0e-25_f32,
        -0.25,
    ];
    assert!(proc.process_stereo_in_place(&mut left, &mut right).is_ok());

    let mut idx = 0;
    while idx < left.len() {
        assert!(left[idx].is_finite());
        assert!(right[idx].is_finite());
        assert!(!left[idx].is_subnormal());
        assert!(!right[idx].is_subnormal());
        idx += 1;
    }
    assert!(proc.telemetry().sanitized_sample_count >= 6);
}

#[test]
fn multirate_fnv1a_digest_is_deterministic_and_distinct() {
    let cfg = MultibandMsEqConfig::default();
    let Ok(run1) = compute_multirate_digest(cfg, 512) else {
        assert!(false);
        return;
    };
    let Ok(run2) = compute_multirate_digest(cfg, 512) else {
        assert!(false);
        return;
    };
    assert_eq!(run1, run2);

    let mut i = 0;
    while i < run1.len() {
        let mut j = i + 1;
        while j < run1.len() {
            assert_ne!(run1[i], run1[j]);
            j += 1;
        }
        i += 1;
    }
}

#[test]
fn stereo_buffer_digest_and_mismatch_error_are_chinese() {
    let left = [0.0_f32, 0.5, -0.5, 0.0];
    let right = [-0.0_f32, 0.5, -0.5, 0.0];
    let Ok(h1) = fnv1a_digest_stereo(&left, &right) else {
        assert!(false);
        return;
    };
    let Ok(h2) = fnv1a_digest_stereo(&left, &right) else {
        assert!(false);
        return;
    };
    assert_eq!(h1, h2);

    let err = fnv1a_digest_stereo(&left[..3], &right);
    let Err(e) = err else {
        assert!(false);
        return;
    };
    assert_eq!(e, MultibandMsEqError::MismatchedChannelLength);
    assert!(e.message_zh().contains("声道"));
}

#[test]
fn validation_rejects_invalid_configs_with_chinese_errors() {
    let base = MultibandMsEqConfig::default();

    let err_sr = MultibandMsEqProcessor::new(1_000.0, base);
    assert!(matches!(err_sr, Err(MultibandMsEqError::InvalidSampleRate)));

    let mut bad_order = base;
    bad_order.crossover_hz = [500.0, 400.0, 2_000.0];
    assert!(matches!(
        bad_order.validate(48_000.0),
        Err(MultibandMsEqError::CrossoverNotStrictlyAscending)
    ));

    let mut bad_nyq = base;
    bad_nyq.crossover_hz = [100.0, 1_000.0, 22_000.0];
    assert!(matches!(
        bad_nyq.validate(48_000.0),
        Err(MultibandMsEqError::CrossoverAboveNyquistLimit)
    ));

    let mut bad_ratio = base;
    bad_ratio.bands[0].side.ratio = 25.0;
    assert!(matches!(
        bad_ratio.validate(48_000.0),
        Err(MultibandMsEqError::InvalidRatio)
    ));

    let all_errors = [
        MultibandMsEqError::InvalidSampleRate,
        MultibandMsEqError::InvalidCrossoverFrequency,
        MultibandMsEqError::CrossoverNotStrictlyAscending,
        MultibandMsEqError::CrossoverAboveNyquistLimit,
        MultibandMsEqError::InvalidStaticGainDb,
        MultibandMsEqError::InvalidThresholdDb,
        MultibandMsEqError::InvalidRatio,
        MultibandMsEqError::InvalidKneeDb,
        MultibandMsEqError::InvalidAttackMs,
        MultibandMsEqError::InvalidReleaseMs,
        MultibandMsEqError::InvalidGainSmoothMs,
        MultibandMsEqError::InvalidMaxReductionDb,
        MultibandMsEqError::MismatchedChannelLength,
        MultibandMsEqError::InvalidBandIndex,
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
fn set_band_config_and_set_sample_rate_work_cleanly() {
    let Ok(mut proc) = MultibandMsEqProcessor::new(44_100.0, MultibandMsEqConfig::default()) else {
        assert!(false);
        return;
    };
    let mut band = BandConfig::default();
    band.mid.static_gain_db = 3.0;
    assert!(proc.set_band_config(0, band).is_ok());
    assert!(matches!(
        proc.set_band_config(BAND_COUNT, band),
        Err(MultibandMsEqError::InvalidBandIndex)
    ));
    assert!(proc.set_sample_rate(96_000.0).is_ok());
    assert_eq!(proc.sample_rate_hz(), 96_000.0);
    assert_eq!(proc.config().bands[0].mid.static_gain_db, 3.0);

    let mut cfg = *proc.config();
    cfg.bypass = true;
    assert!(proc.set_config(cfg).is_ok());
    let (l, r) = proc.process_frame(0.3, -0.4);
    assert_eq!(l, 0.3);
    assert_eq!(r, -0.4);
}
