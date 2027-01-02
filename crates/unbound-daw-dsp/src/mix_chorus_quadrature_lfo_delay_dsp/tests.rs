use super::*;

fn assert_close(actual: f32, target: f32, tol: f32) {
    let diff = abs_f32(actual - target);
    assert!(
        diff <= tol,
        "期望 {target}，实际 {actual}，误差 {diff} 超出容差 {tol}"
    );
}

#[test]
fn sin_turns_matches_cardinal_points_and_symmetry() {
    assert_close(sin_turns(0.0), 0.0, 1.0e-5);
    assert_close(sin_turns(0.25), 1.0, 1.0e-5);
    assert_close(sin_turns(0.5), 0.0, 1.0e-5);
    assert_close(sin_turns(0.75), -1.0, 1.0e-5);
    assert_close(sin_turns(1.0), 0.0, 1.0e-5);
    assert_close(sin_turns(0.125), 0.70710677, 1.0e-4);
    assert_close(sin_turns(-0.125), -0.70710677, 1.0e-4);
    assert_close(sin_turns(1.25), 1.0, 1.0e-5);
}

#[test]
fn quadrature_lfo_orthogonality_holds() {
    let mut step = 0;
    while step < 64 {
        let phase = (step as f32) / 64.0;
        let q = quadrature_lfo_values(phase, 1.0);
        assert_close(q[0] + q[2], 0.0, 1.0e-4);
        assert_close(q[1] + q[3], 0.0, 1.0e-4);
        assert_close(q[0] * q[0] + q[1] * q[1], 1.0, 1.0e-3);
        assert_close(q[2] * q[2] + q[3] * q[3], 1.0, 1.0e-3);
        step += 1;
    }
}

#[test]
fn quadrature_lfo_zero_spread_collapses_phases() {
    let q = quadrature_lfo_values(0.125, 0.0);
    assert_close(q[0], q[1], 1.0e-6);
    assert_close(q[0], q[2], 1.0e-6);
    assert_close(q[0], q[3], 1.0e-6);
}

#[test]
fn linear_delay_interpolation_handles_fractional_and_wrap() {
    let mut buf = [0.0; MAX_DELAY_SAMPLES];
    buf[MAX_DELAY_SAMPLES - 1] = 10.0;
    buf[0] = 20.0;
    buf[1] = 30.0;

    assert_close(read_linear_delay(&buf, 1, 0.0), 30.0, 1.0e-5);
    assert_close(read_linear_delay(&buf, 1, 1.0), 20.0, 1.0e-5);
    assert_close(read_linear_delay(&buf, 1, 1.5), 15.0, 1.0e-5);
    assert_close(read_linear_delay(&buf, 1, 0.25), 27.5, 1.0e-5);
}

#[test]
fn one_pole_damping_and_exp_neg_are_monotonic() {
    assert_close(exp_neg(0.0), 1.0, 1.0e-6);
    assert!(exp_neg(0.5) > exp_neg(1.0));
    assert!(exp_neg(1.0) > exp_neg(4.0));
    assert!(exp_neg(16.0) == 0.0);

    let low = compute_one_pole_coeff(500.0, 48000.0);
    let mid = compute_one_pole_coeff(3000.0, 48000.0);
    let high = compute_one_pole_coeff(12000.0, 48000.0);
    assert!(low > 0.0 && low < mid && mid < high && high <= 1.0);
}

#[test]
fn tanh_soft_clip_bounds_and_preserves_sign() {
    assert_close(tanh_soft_clip(0.0), 0.0, 1.0e-6);
    assert!(tanh_soft_clip(0.5) > 0.0);
    assert!(tanh_soft_clip(-0.5) < 0.0);
    assert_close(tanh_soft_clip(10.0), 1.0, 1.0e-6);
    assert_close(tanh_soft_clip(-10.0), -1.0, 1.0e-6);
    assert_close(tanh_soft_clip(f32::NAN), 0.0, 1.0e-6);
}

#[test]
fn config_validation_rejects_invalid_ranges() {
    let base = QuadratureChorusConfig::default();

    assert_eq!(
        QuadratureChorusDsp::new(4000.0, base).err(),
        Some(ChorusError::InvalidSampleRate)
    );
    assert_eq!(
        QuadratureChorusDsp::new(
            48000.0,
            QuadratureChorusConfig {
                rate_hz: 0.01,
                ..base
            }
        )
        .err(),
        Some(ChorusError::InvalidRateHz)
    );
    assert_eq!(
        QuadratureChorusDsp::new(
            48000.0,
            QuadratureChorusConfig {
                depth_ms: 25.0,
                ..base
            }
        )
        .err(),
        Some(ChorusError::InvalidDepthMs)
    );
    assert_eq!(
        QuadratureChorusDsp::new(
            48000.0,
            QuadratureChorusConfig {
                feedback: 0.99,
                ..base
            }
        )
        .err(),
        Some(ChorusError::InvalidFeedback)
    );
    assert_eq!(
        QuadratureChorusDsp::new(
            48000.0,
            QuadratureChorusConfig {
                damping_hz: 50.0,
                ..base
            }
        )
        .err(),
        Some(ChorusError::InvalidDampingHz)
    );
    assert_eq!(
        QuadratureChorusDsp::new(
            192000.0,
            QuadratureChorusConfig {
                base_delay_ms: 50.0,
                depth_ms: 10.0,
                ..base
            }
        )
        .err(),
        Some(ChorusError::DelayOverflow)
    );
    assert!(ChorusError::InvalidFeedback.message().contains("反馈"));
}

#[test]
fn dry_only_mode_passes_audio_transparently() {
    let cfg = QuadratureChorusConfig {
        wet_mix: 0.0,
        output_gain: 1.0,
        ..QuadratureChorusConfig::default()
    };
    let result = QuadratureChorusDsp::new(48000.0, cfg);
    assert!(result.is_ok());
    if let Ok(mut dsp) = result {
        let (l, r) = dsp.process_frame(0.42, -0.37);
        assert_close(l, 0.42, 1.0e-6);
        assert_close(r, -0.37, 1.0e-6);
    }
}

#[test]
fn stereo_chorus_remains_stable_with_high_feedback_and_creates_width() {
    let cfg = QuadratureChorusConfig {
        rate_hz: 1.2,
        depth_ms: 5.0,
        base_delay_ms: 12.0,
        feedback: 0.92,
        damping_hz: 3200.0,
        wet_mix: 0.8,
        stereo_width: 1.25,
        output_gain: 1.0,
        phase_spread: 1.0,
        cross_feed: 0.3,
    };
    let result = QuadratureChorusDsp::new(48000.0, cfg);
    assert!(result.is_ok());
    if let Ok(mut dsp) = result {
        let mut stereo_diff = 0.0_f32;
        let mut i = 0;
        while i < 4096 {
            let phase = (i as f32) * 220.0 / 48000.0;
            let sample = 0.35 * sin_turns(phase);
            let (l, r) = dsp.process_frame(sample, sample);
            assert!(l.is_finite());
            assert!(r.is_finite());
            assert!(abs_f32(l) < 4.0);
            assert!(abs_f32(r) < 4.0);
            stereo_diff += abs_f32(l - r);
            i += 1;
        }
        assert!(stereo_diff > 1.0);
        let snap = dsp.snapshot();
        assert_eq!(snap.processed_frames, 4096);
        assert!(snap.peak_wet > 0.0);
        assert!(snap.peak_out > 0.0);
    }
}

#[test]
fn slice_and_interleaved_apis_match_and_check_lengths() {
    let result_a = QuadratureChorusDsp::with_defaults(48000.0);
    let result_b = QuadratureChorusDsp::with_defaults(48000.0);
    assert!(result_a.is_ok() && result_b.is_ok());
    if let (Ok(mut a), Ok(mut b)) = (result_a, result_b) {
        let in_l = [0.5, -0.25, 0.1, 0.0, -0.4, 0.2];
        let in_r = [-0.2, 0.3, 0.0, 0.15, 0.1, -0.35];
        let mut out_l = [0.0; 6];
        let mut out_r = [0.0; 6];
        assert!(
            a.process_stereo_slices(&in_l, &in_r, &mut out_l, &mut out_r)
                .is_ok()
        );

        let mut interleaved = [
            0.5, -0.2, -0.25, 0.3, 0.1, 0.0, 0.0, 0.15, -0.4, 0.1, 0.2, -0.35,
        ];
        assert!(b.process_interleaved(&mut interleaved).is_ok());

        let mut i = 0;
        while i < 6 {
            assert_close(out_l[i], interleaved[i * 2], 1.0e-6);
            assert_close(out_r[i], interleaved[i * 2 + 1], 1.0e-6);
            i += 1;
        }

        let mut bad_out = [0.0; 5];
        assert_eq!(
            a.process_stereo_slices(&in_l, &in_r, &mut bad_out, &mut out_r)
                .err(),
            Some(ChorusError::BufferLengthMismatch)
        );
        let mut odd_buf = [0.0; 3];
        assert_eq!(
            b.process_interleaved(&mut odd_buf).err(),
            Some(ChorusError::BufferLengthMismatch)
        );
    }
}

#[test]
fn reset_clears_delay_state_and_metrics() {
    let result = QuadratureChorusDsp::with_defaults(48000.0);
    assert!(result.is_ok());
    if let Ok(mut dsp) = result {
        let mut i = 0;
        while i < 1200 {
            let _ = dsp.process_frame(0.5, -0.5);
            i += 1;
        }
        dsp.reset();
        let snap = dsp.snapshot();
        assert_eq!(snap.processed_frames, 0);
        assert_close(snap.phase_norm, 0.0, 1.0e-6);
        assert_close(snap.peak_wet, 0.0, 1.0e-6);
        assert_close(snap.peak_out, 0.0, 1.0e-6);
        assert_close(snap.feedback_energy, 0.0, 1.0e-6);
        let (l, r) = dsp.process_frame(0.0, 0.0);
        assert_close(l, 0.0, 1.0e-6);
        assert_close(r, 0.0, 1.0e-6);
    }
}
