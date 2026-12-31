use super::{
    AbCrossfader, CrossfadeCurve, CrossfadeGains, CrossfadeSlot, DEFAULT_SAMPLE_RATE_HZ,
    DENORMAL_THRESHOLD, MorphCurve, MorphError, MorphStatus, OnePoleSmoother, ParameterSnapshot,
    SanitizeStats, SnapshotMorpher, compute_crossfade_gains, ms_to_frames, sanitize_param,
    sanitize_sample, sanitize_sample_rate, sanitize_unit,
};

fn assert_copy<T: Copy>() {}

fn approx_eq(a: f32, b: f32, eps: f32) -> bool {
    (a - b).abs() <= eps
}

#[test]
fn core_types_are_copy_zero_alloc() {
    assert_copy::<SanitizeStats>();
    assert_copy::<CrossfadeGains>();
    assert_copy::<ParameterSnapshot<16>>();
    assert_copy::<SnapshotMorpher<16>>();
    assert_copy::<OnePoleSmoother>();
    assert_copy::<AbCrossfader>();
}

#[test]
fn sanitize_handles_nan_inf_denormal_and_counts() {
    let mut stats = SanitizeStats::new();
    assert_eq!(
        sanitize_sample(f32::NAN, &mut stats).to_bits(),
        0.0_f32.to_bits()
    );
    assert_eq!(
        sanitize_sample(f32::INFINITY, &mut stats).to_bits(),
        0.0_f32.to_bits()
    );
    assert_eq!(
        sanitize_sample(f32::NEG_INFINITY, &mut stats).to_bits(),
        0.0_f32.to_bits()
    );
    assert_eq!(
        sanitize_sample(DENORMAL_THRESHOLD * 0.5, &mut stats).to_bits(),
        0.0_f32.to_bits()
    );
    assert_eq!(
        sanitize_sample(-0.0_f32, &mut stats).to_bits(),
        0.0_f32.to_bits()
    );
    assert_eq!(sanitize_sample(0.42, &mut stats), 0.42);
    assert_eq!(stats.nan_count, 1);
    assert_eq!(stats.inf_count, 2);
    assert_eq!(stats.denormal_count, 1);
    assert_eq!(stats.total(), 4);

    assert_eq!(sanitize_param(f32::NAN, 0.75, &mut stats), 0.75);
    assert_eq!(sanitize_param(f32::INFINITY, -0.5, &mut stats), -0.5);
    assert_eq!(sanitize_unit(-2.0, &mut stats), 0.0);
    assert_eq!(sanitize_unit(2.0, &mut stats), 1.0);
    assert_eq!(sanitize_unit(f32::NAN, &mut stats), 0.0);
    assert_eq!(stats.nan_count, 3);
    assert_eq!(stats.inf_count, 3);
    stats.reset();
    assert_eq!(stats.total(), 0);
}

#[test]
fn sanitize_sample_rate_and_ms_conversion() {
    assert_eq!(sanitize_sample_rate(0.0), DEFAULT_SAMPLE_RATE_HZ);
    assert_eq!(sanitize_sample_rate(-44_100.0), DEFAULT_SAMPLE_RATE_HZ);
    assert_eq!(sanitize_sample_rate(f32::NAN), DEFAULT_SAMPLE_RATE_HZ);
    assert_eq!(sanitize_sample_rate(f32::INFINITY), DEFAULT_SAMPLE_RATE_HZ);
    assert_eq!(sanitize_sample_rate(96_000.0), 96_000.0);

    assert_eq!(ms_to_frames(0.0, 48_000.0), 0);
    assert_eq!(ms_to_frames(-10.0, 48_000.0), 0);
    assert_eq!(ms_to_frames(f32::NAN, 48_000.0), 0);
    assert_eq!(ms_to_frames(100.0, 48_000.0), 4_800);
    assert_eq!(ms_to_frames(25.0, 44_100.0), 1_103);
}

#[test]
fn equal_power_crossfade_preserves_unit_power() {
    let curves = [
        CrossfadeCurve::EqualPower,
        CrossfadeCurve::EqualPowerSqrt,
        CrossfadeCurve::RaisedCosineEqualPower,
    ];
    let mut curve_idx = 0;
    while curve_idx < curves.len() {
        let curve = curves[curve_idx];
        assert_eq!(compute_crossfade_gains(0.0, curve), CrossfadeGains::FULL_A);
        assert_eq!(compute_crossfade_gains(1.0, curve), CrossfadeGains::FULL_B);
        assert_eq!(compute_crossfade_gains(-1.0, curve), CrossfadeGains::FULL_A);
        assert_eq!(compute_crossfade_gains(2.5, curve), CrossfadeGains::FULL_B);
        assert_eq!(
            compute_crossfade_gains(f32::NAN, curve),
            CrossfadeGains::FULL_A
        );

        let mut step = 0;
        while step <= 100 {
            let mix = step as f32 / 100.0;
            let gains = compute_crossfade_gains(mix, curve);
            assert!(approx_eq(gains.power_sum(), 1.0, 1.0e-5));
            assert!(gains.gain_a >= 0.0 && gains.gain_a <= 1.0);
            assert!(gains.gain_b >= 0.0 && gains.gain_b <= 1.0);
            step += 1;
        }
        curve_idx += 1;
    }

    let lin_mid = compute_crossfade_gains(0.5, CrossfadeCurve::Linear);
    assert!(approx_eq(lin_mid.gain_a, 0.5, 1.0e-6));
    assert!(approx_eq(lin_mid.gain_b, 0.5, 1.0e-6));
    assert!(approx_eq(lin_mid.amplitude_sum(), 1.0, 1.0e-6));
}

#[test]
fn morph_curves_endpoints_and_monotonicity() {
    let curves = [
        MorphCurve::Linear,
        MorphCurve::EqualPower,
        MorphCurve::SCurve,
        MorphCurve::RaisedCosine,
        MorphCurve::Exponential,
    ];
    let mut idx = 0;
    while idx < curves.len() {
        let curve = curves[idx];
        assert!(approx_eq(curve.shape(0.0), 0.0, 1.0e-6));
        assert!(approx_eq(curve.shape(1.0), 1.0, 1.0e-6));
        assert_eq!(curve.shape(f32::NAN), 0.0);
        let mut prev = 0.0;
        let mut step = 1;
        while step <= 64 {
            let t = step as f32 / 64.0;
            let val = curve.shape(t);
            assert!(val >= prev - 1.0e-6);
            assert!(val <= 1.0 + 1.0e-6);
            prev = val;
            step += 1;
        }
        idx += 1;
    }
    assert!(approx_eq(MorphCurve::SCurve.shape(0.5), 0.5, 1.0e-6));
    assert!(approx_eq(MorphCurve::RaisedCosine.shape(0.5), 0.5, 1.0e-6));
}

#[test]
fn parameter_snapshot_sanitizes_and_bounds_checks() {
    let mut stats = SanitizeStats::new();
    let mut snap = ParameterSnapshot::from_array([1.0, f32::NAN, f32::INFINITY, -0.25], &mut stats);
    assert_eq!(snap.len(), 4);
    assert!(!snap.is_empty());
    assert_eq!(snap.get(0), Some(1.0));
    assert_eq!(snap.get(1), Some(0.0));
    assert_eq!(snap.get(2), Some(0.0));
    assert_eq!(snap.get(3), Some(-0.25));
    assert_eq!(snap.get(4), None);

    let err = snap.set(4, 0.5, &mut stats);
    assert_eq!(err, Err(MorphError::InvalidParamIndex));
    assert_eq!(snap.set(1, 0.75, &mut stats), Ok(()));
    assert_eq!(snap.get(1), Some(0.75));
    assert_eq!(snap.set(1, f32::NAN, &mut stats), Ok(()));
    assert_eq!(snap.get(1), Some(0.75));
}

#[test]
fn snapshot_morpher_single_frame_matches_block_bitwise() {
    let mut stats = SanitizeStats::new();
    let src = ParameterSnapshot::from_array([0.0, 1.0, -10.0, 0.25], &mut stats);
    let dst = ParameterSnapshot::from_array([1.0, -1.0, 10.0, 0.75], &mut stats);

    let mut m_frame = SnapshotMorpher::new(src, MorphCurve::SCurve);
    let mut m_block = SnapshotMorpher::new(src, MorphCurve::SCurve);

    m_frame.start_morph(src, dst, 256);
    m_block.start_morph(src, dst, 256);

    let mut i = 0;
    while i < 100 {
        m_frame.advance_frame();
        i += 1;
    }
    let frame_snap = *m_frame.current();
    let block_snap = m_block.advance_block(100);

    let mut p = 0;
    while p < 4 {
        assert_eq!(
            frame_snap.as_array()[p].to_bits(),
            block_snap.as_array()[p].to_bits()
        );
        p += 1;
    }

    let mut j = 0;
    while j < 156 {
        m_frame.advance_frame();
        j += 1;
    }
    m_block.advance_block(156);
    assert_eq!(m_frame.status(), MorphStatus::Completed);
    assert_eq!(m_block.status(), MorphStatus::Completed);
    assert_eq!(m_frame.current(), &dst);
    assert_eq!(m_block.current(), &dst);
}

#[test]
fn snapshot_morpher_retarget_and_error_handling() {
    let mut stats = SanitizeStats::new();
    let a = ParameterSnapshot::from_array([0.0, 0.0], &mut stats);
    let b = ParameterSnapshot::from_array([1.0, 10.0], &mut stats);
    let c = ParameterSnapshot::from_array([0.5, 2.0], &mut stats);

    let mut morpher = SnapshotMorpher::new(a, MorphCurve::Linear);
    morpher.start_morph(a, b, 100);
    let mid = morpher.advance_block(50);
    assert!(approx_eq(mid.as_array()[0], 0.5, 1.0e-6));
    assert!(approx_eq(mid.as_array()[1], 5.0, 1.0e-6));

    morpher.retarget(c, 50);
    assert_eq!(morpher.source(), &mid);
    assert_eq!(morpher.target(), &c);
    assert!(morpher.is_morphing());

    let mut out = [0.0_f32; 60];
    assert_eq!(
        morpher.render_parameter_curve(2, &mut out),
        Err(MorphError::InvalidParamIndex)
    );
    assert_eq!(morpher.render_parameter_curve(0, &mut out), Ok(60));
    assert!(approx_eq(out[49], 0.5, 1.0e-6));
    assert!(approx_eq(out[59], 0.5, 1.0e-6));
    assert_eq!(morpher.status(), MorphStatus::Completed);

    morpher.start_morph(a, b, 0);
    assert_eq!(morpher.status(), MorphStatus::Completed);
    assert_eq!(morpher.current(), &b);
}

#[test]
fn one_pole_smoother_determinism_and_sanitization() {
    let mut s_frame = OnePoleSmoother::new(0.0, 10.0, 48_000.0);
    let mut s_block = OnePoleSmoother::new(0.0, 10.0, 48_000.0);

    s_frame.set_target(1.0);
    s_block.set_target(1.0);
    s_frame.set_target(f32::NAN);
    s_block.set_target(f32::NAN);
    assert_eq!(s_frame.target(), 1.0);
    assert_eq!(s_frame.sanitize_stats().nan_count, 1);

    let mut frame_out = [0.0_f32; 64];
    let mut block_out = [0.0_f32; 64];
    let mut i = 0;
    while i < 64 {
        frame_out[i] = s_frame.next_sample();
        i += 1;
    }
    assert_eq!(s_block.process_block(&mut block_out), 64);

    let mut k = 0;
    while k < 64 {
        assert_eq!(frame_out[k].to_bits(), block_out[k].to_bits());
        k += 1;
    }
    assert!(frame_out[63] > frame_out[0]);
    assert!(frame_out[63] < 1.0);
}

#[test]
fn ab_crossfader_mono_single_frame_matches_block_and_inplace() {
    let mut a = [0.0_f32; 128];
    let mut b = [0.0_f32; 128];
    let mut i = 0;
    while i < 128 {
        a[i] = (i as f32 * 0.13).sin() * 0.8;
        b[i] = (i as f32 * 0.29).cos() * 0.6;
        i += 1;
    }

    let mut f_single = AbCrossfader::new(CrossfadeSlot::A, CrossfadeCurve::EqualPower, 100);
    let mut f_block = AbCrossfader::new(CrossfadeSlot::A, CrossfadeCurve::EqualPower, 100);
    let mut f_inplace = AbCrossfader::new(CrossfadeSlot::A, CrossfadeCurve::EqualPower, 100);

    f_single.select_slot(CrossfadeSlot::B);
    f_block.select_slot(CrossfadeSlot::B);
    f_inplace.select_slot(CrossfadeSlot::B);

    let mut out_single = [0.0_f32; 128];
    let mut out_block = [0.0_f32; 128];
    let mut inplace_buf = a;

    let mut k = 0;
    while k < 128 {
        out_single[k] = f_single.process_sample(a[k], b[k]);
        k += 1;
    }
    assert_eq!(f_block.process_mono_block(&a, &b, &mut out_block), 128);
    assert_eq!(f_inplace.process_mono_inplace(&mut inplace_buf, &b), 128);

    let mut m = 0;
    while m < 128 {
        assert_eq!(out_single[m].to_bits(), out_block[m].to_bits());
        assert_eq!(out_single[m].to_bits(), inplace_buf[m].to_bits());
        m += 1;
    }
    assert!(!f_single.is_fading());
    assert_eq!(out_single[127], b[127]);
}

#[test]
fn ab_crossfader_stereo_determinism_and_bypass() {
    let mut a_l = [0.5_f32; 64];
    let mut a_r = [-0.5_f32; 64];
    let b_l = [1.0_f32; 64];
    let b_r = [-1.0_f32; 64];
    a_l[5] = f32::NAN;
    a_r[9] = f32::INFINITY;

    let mut f_frame = AbCrossfader::new(CrossfadeSlot::A, CrossfadeCurve::EqualPower, 64);
    let mut f_block = AbCrossfader::new(CrossfadeSlot::A, CrossfadeCurve::EqualPower, 64);
    f_frame.toggle_slot();
    f_block.toggle_slot();

    let mut out_l_frame = [0.0_f32; 64];
    let mut out_r_frame = [0.0_f32; 64];
    let mut out_l_block = [0.0_f32; 64];
    let mut out_r_block = [0.0_f32; 64];

    let mut i = 0;
    while i < 64 {
        let (l, r) = f_frame.process_stereo_frame(a_l[i], a_r[i], b_l[i], b_r[i]);
        out_l_frame[i] = l;
        out_r_frame[i] = r;
        i += 1;
    }
    assert_eq!(
        f_block.process_stereo_block(&a_l, &a_r, &b_l, &b_r, &mut out_l_block, &mut out_r_block),
        64
    );

    let mut k = 0;
    while k < 64 {
        assert_eq!(out_l_frame[k].to_bits(), out_l_block[k].to_bits());
        assert_eq!(out_r_frame[k].to_bits(), out_r_block[k].to_bits());
        assert!(out_l_frame[k].is_finite());
        assert!(out_r_frame[k].is_finite());
        k += 1;
    }
    assert_eq!(f_block.sanitize_stats().nan_count, 1);
    assert_eq!(f_block.sanitize_stats().inf_count, 1);

    let mut f_bypass = AbCrossfader::new(CrossfadeSlot::A, CrossfadeCurve::EqualPower, 32);
    f_bypass.select_slot(CrossfadeSlot::B);
    f_bypass.set_bypass(true);
    let (bl, br) = f_bypass.process_stereo_frame(f32::NAN, 0.25, 0.9, -0.9);
    assert_eq!(bl, 0.0);
    assert_eq!(br, 0.25);
    assert!(f_bypass.is_fading());
    assert_eq!(f_bypass.current_mix(), 0.0);
}

#[test]
fn ab_crossfader_handles_mismatched_slice_lengths() {
    let mut fader = AbCrossfader::new(CrossfadeSlot::A, CrossfadeCurve::EqualPower, 16);
    let a = [0.25_f32; 8];
    let b = [0.75_f32; 4];
    let mut out = [0.0_f32; 12];
    assert_eq!(fader.process_mono_block(&a, &b, &mut out), 4);
}
