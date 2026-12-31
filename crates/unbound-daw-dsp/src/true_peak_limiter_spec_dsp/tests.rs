use super::*;
use core::f32::consts::PI;

#[test]
fn polyphase_filter_dc_unity_gain() {
    let mut est = TruePeakEstimator4x::new();
    let mut peak = 0.0_f32;
    for _ in 0..64 {
        peak = est.process_sample(1.0);
    }
    assert!((peak - 1.0).abs() < 0.001);
    assert!((linear_to_db(peak) - 0.0).abs() < 0.01);
}

#[test]
fn estimator_detects_intersample_peak() {
    let mut est = TruePeakEstimator4x::new();
    let mut max_sample = 0.0_f32;
    for n in 0..128 {
        let phase = (n as f32) * (PI * 0.5) + (PI * 0.25);
        let sample = phase.sin();
        if sample.abs() > max_sample {
            max_sample = sample.abs();
        }
        est.process_sample(sample);
    }
    assert!(max_sample < 0.72);
    assert!(est.peak_linear() > 0.90);
    assert!(est.peak_dbtp() > -1.0);
}

#[test]
fn limiter_enforces_hard_ceiling_and_reports_gr() {
    let cfg = LimiterConfig {
        sample_rate_hz: 48_000,
        ceiling_dbtp: -1.0,
        input_gain_db: 6.0,
        lookahead_ms: 2.0,
        release_ms: 80.0,
        adaptive_release_strength: 0.5,
        stereo_link: 1.0,
    };
    let mut limiter = match TruePeakLimiterSpecDsp::new(cfg) {
        Ok(val) => val,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    let ceiling_lin = db_to_linear(-1.0);
    let mut max_out = 0.0_f32;
    let mut left = [0.0_f32; 512];
    let mut right = [0.0_f32; 512];
    for i in 0..512 {
        let t = (i as f32) / 48_000.0;
        let v = (2.0 * PI * 997.0 * t).sin();
        left[i] = v;
        right[i] = v * 0.5;
    }
    let telemetry = match limiter.process_stereo_in_place(&mut left, &mut right) {
        Ok(val) => val,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    for i in 0..512 {
        max_out = max_out.max(left[i].abs()).max(right[i].abs());
    }
    assert!(max_out <= ceiling_lin + 1.0e-6);
    assert!(telemetry.frames_processed == 512);
    assert!(telemetry.max_gain_reduction_db > 4.0);
    assert!(telemetry.max_input_true_peak_dbtp > 5.0);
}

#[test]
fn stereo_link_attenuates_quiet_channel_identically() {
    let mut linked = match TruePeakLimiterSpecDsp::new(LimiterConfig {
        sample_rate_hz: 48_000,
        ceiling_dbtp: -3.0,
        input_gain_db: 0.0,
        lookahead_ms: 1.0,
        release_ms: 50.0,
        adaptive_release_strength: 0.0,
        stereo_link: 1.0,
    }) {
        Ok(val) => val,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    let mut unlinked = match TruePeakLimiterSpecDsp::new(LimiterConfig {
        sample_rate_hz: 48_000,
        ceiling_dbtp: -3.0,
        input_gain_db: 0.0,
        lookahead_ms: 1.0,
        release_ms: 50.0,
        adaptive_release_strength: 0.0,
        stereo_link: 0.0,
    }) {
        Ok(val) => val,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    let mut linked_min_r = 1.0_f32;
    let mut unlinked_min_r = 1.0_f32;
    for i in 0..160 {
        let l = if i == 10 { 1.5 } else { 0.0 };
        let r = 0.25;
        let out_linked = linked.process_frame(l, r);
        let out_unlinked = unlinked.process_frame(l, r);
        if i >= 48 {
            linked_min_r = linked_min_r.min(out_linked[1].abs());
            unlinked_min_r = unlinked_min_r.min(out_unlinked[1].abs());
        }
    }
    assert!(linked_min_r < unlinked_min_r);
}

#[test]
fn adaptive_release_slows_under_sustained_reduction() {
    let mut fixed = match TruePeakLimiterSpecDsp::new(LimiterConfig {
        sample_rate_hz: 48_000,
        ceiling_dbtp: -6.0,
        input_gain_db: 0.0,
        lookahead_ms: 1.0,
        release_ms: 40.0,
        adaptive_release_strength: 0.0,
        stereo_link: 1.0,
    }) {
        Ok(val) => val,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    let mut adaptive = match TruePeakLimiterSpecDsp::new(LimiterConfig {
        sample_rate_hz: 48_000,
        ceiling_dbtp: -6.0,
        input_gain_db: 0.0,
        lookahead_ms: 1.0,
        release_ms: 40.0,
        adaptive_release_strength: 1.0,
        stereo_link: 1.0,
    }) {
        Ok(val) => val,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    for i in 0..2000 {
        let v = if i < 1200 { 1.0 } else { 0.0 };
        fixed.process_frame(v, v);
        adaptive.process_frame(v, v);
    }
    let t_fixed = fixed.telemetry();
    let t_adaptive = adaptive.telemetry();
    assert!(t_adaptive.current_gain_reduction_db > t_fixed.current_gain_reduction_db);
    assert!(t_adaptive.current_release_coeff > t_fixed.current_release_coeff);
}

#[test]
fn sanitizes_nan_inf_subnormal_and_negative_zero() {
    let mut limiter = match TruePeakLimiterSpecDsp::new(LimiterConfig::default_mastering(48_000)) {
        Ok(val) => val,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    let mut frames = [
        [f32::NAN, f32::INFINITY],
        [f32::NEG_INFINITY, 1.0e-38],
        [-0.0, -1.0e-38],
    ];
    let telemetry = limiter.process_interleaved_in_place(&mut frames);
    assert!(telemetry.sanitized_sample_count >= 5);
    for frame in frames {
        assert!(frame[0].is_finite() && !frame[0].is_sign_negative());
        assert!(frame[1].is_finite() && !frame[1].is_sign_negative());
    }
}

#[test]
fn rejects_out_of_range_params_with_chinese_messages() {
    let base = LimiterConfig::default_mastering(48_000);
    let cases = [
        LimiterConfig {
            sample_rate_hz: 1_000,
            ..base
        },
        LimiterConfig {
            ceiling_dbtp: 1.0,
            ..base
        },
        LimiterConfig {
            ceiling_dbtp: f32::NAN,
            ..base
        },
        LimiterConfig {
            input_gain_db: 30.0,
            ..base
        },
        LimiterConfig {
            lookahead_ms: 9.0,
            ..base
        },
        LimiterConfig {
            release_ms: 1.0,
            ..base
        },
        LimiterConfig {
            adaptive_release_strength: 1.5,
            ..base
        },
        LimiterConfig {
            stereo_link: -0.1,
            ..base
        },
    ];
    for cfg in cases {
        let err = match TruePeakLimiterSpecDsp::new(cfg) {
            Ok(_) => {
                assert!(false);
                return;
            }
            Err(e) => e,
        };
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
    let mismatch = compute_stereo_fnv1a64(&[0.0], &[0.0, 0.0]);
    assert!(matches!(
        mismatch,
        Err(LimiterError::BufferLengthMismatch { left: 1, right: 2 })
    ));
}

#[test]
fn multi_sample_rate_and_block_size_determinism() {
    let rates = [44_100u32, 48_000, 88_200, 96_000, 192_000];
    for sr in rates {
        let cfg = LimiterConfig::default_mastering(sr);
        let mut a = match TruePeakLimiterSpecDsp::new(cfg) {
            Ok(val) => val,
            Err(err) => {
                assert!(err.to_string().is_empty());
                return;
            }
        };
        let mut b = match TruePeakLimiterSpecDsp::new(cfg) {
            Ok(val) => val,
            Err(err) => {
                assert!(err.to_string().is_empty());
                return;
            }
        };
        let mut left_a = [0.0_f32; 256];
        let mut right_a = [0.0_f32; 256];
        let mut left_b = [0.0_f32; 256];
        let mut right_b = [0.0_f32; 256];
        for i in 0..256 {
            let phase = 2.0 * PI * 440.0 * (i as f32) / (sr as f32);
            left_a[i] = phase.sin() * 1.2;
            right_a[i] = (phase * 1.5).cos() * 1.1;
            left_b[i] = left_a[i];
            right_b[i] = right_a[i];
        }
        let tel_a = match a.process_stereo_in_place(&mut left_a, &mut right_a) {
            Ok(val) => val,
            Err(err) => {
                assert!(err.to_string().is_empty());
                return;
            }
        };
        let mut offset = 0usize;
        while offset < 256 {
            let end = (offset + 37).min(256);
            if let Err(err) =
                b.process_stereo_in_place(&mut left_b[offset..end], &mut right_b[offset..end])
            {
                assert!(err.to_string().is_empty());
                return;
            }
            offset = end;
        }
        let tel_b = b.telemetry();
        assert_eq!(tel_a.output_fnv1a64, tel_b.output_fnv1a64);
        assert_eq!(left_a, left_b);
        assert_eq!(right_a, right_b);
        let recomputed = match compute_stereo_fnv1a64(&left_a, &right_a) {
            Ok(val) => val,
            Err(err) => {
                assert!(err.to_string().is_empty());
                return;
            }
        };
        assert_eq!(tel_a.output_fnv1a64, recomputed);
        assert!(a.latency_samples() <= MAX_LOOKAHEAD_SAMPLES);
    }
}

#[test]
fn reconfigure_and_reset_restore_clean_state() {
    let mut limiter = match TruePeakLimiterSpecDsp::new(LimiterConfig::default_mastering(48_000)) {
        Ok(val) => val,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    let _ = limiter.process_frame(1.4, -1.4);
    assert!(limiter.config().ceiling_dbtp == -1.0);
    let next_cfg = LimiterConfig {
        ceiling_dbtp: -2.0,
        lookahead_ms: 0.0,
        ..LimiterConfig::default_mastering(48_000)
    };
    assert!(limiter.reconfigure(next_cfg).is_ok());
    assert_eq!(limiter.latency_samples(), 0);
    limiter.reset();
    let tel = limiter.telemetry();
    assert_eq!(tel.frames_processed, 0);
    assert_eq!(tel.output_fnv1a64, FNV1A_64_OFFSET_BASIS);
    assert_eq!(tel.max_output_true_peak_dbtp, FLOOR_DBTP);
}
