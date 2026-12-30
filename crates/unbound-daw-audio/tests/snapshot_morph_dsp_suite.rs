#[path = "../src/snapshot_morph_dsp/mod.rs"]
mod snapshot_morph_dsp;

use core::f32::consts::FRAC_1_SQRT_2;
use snapshot_morph_dsp::{
    AbCrossfader, CrossfadeCurve, CrossfadeGains, CrossfadeSlot, DEFAULT_CROSSFADE_MS,
    DEFAULT_MORPH_DURATION_MS, DEFAULT_SAMPLE_RATE_HZ, DENORMAL_THRESHOLD, MAX_SAMPLE_RATE_HZ,
    MIN_SAMPLE_RATE_HZ, MorphCurve, MorphError, MorphStatus, OnePoleSmoother, ParameterSnapshot,
    SanitizeStats, SnapshotMorpher, compute_crossfade_gains, ms_to_frames, sanitize_param,
    sanitize_sample, sanitize_sample_rate, sanitize_unit,
};

fn assert_copy<T: Copy>() {}

fn approx_eq(a: f32, b: f32, eps: f32) -> bool {
    (a - b).abs() <= eps
}

fn is_clean_finite(v: f32) -> bool {
    v.is_finite() && (v == 0.0 || v.abs() >= DENORMAL_THRESHOLD)
}

#[test]
fn suite_copy_and_const_contract_check() {
    assert_copy::<MorphError>();
    assert_copy::<SanitizeStats>();
    assert_copy::<MorphCurve>();
    assert_copy::<CrossfadeCurve>();
    assert_copy::<CrossfadeGains>();
    assert_copy::<ParameterSnapshot<0>>();
    assert_copy::<ParameterSnapshot<8>>();
    assert_copy::<MorphStatus>();
    assert_copy::<SnapshotMorpher<8>>();
    assert_copy::<OnePoleSmoother>();
    assert_copy::<CrossfadeSlot>();
    assert_copy::<AbCrossfader>();

    assert!(MIN_SAMPLE_RATE_HZ > 0.0);
    assert!(DEFAULT_SAMPLE_RATE_HZ >= MIN_SAMPLE_RATE_HZ);
    assert!(DEFAULT_SAMPLE_RATE_HZ <= MAX_SAMPLE_RATE_HZ);
    assert!(DENORMAL_THRESHOLD > 0.0 && DENORMAL_THRESHOLD < 1.0e-12);
    assert!(DEFAULT_MORPH_DURATION_MS > 0.0);
    assert!(DEFAULT_CROSSFADE_MS > 0.0);

    let errors = [
        MorphError::InvalidSampleRate,
        MorphError::InvalidParamIndex,
        MorphError::InvalidDuration,
        MorphError::InvalidMix,
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
    }

    assert_eq!(SanitizeStats::default(), SanitizeStats::new());
    assert_eq!(MorphCurve::default(), MorphCurve::EqualPower);
    assert_eq!(CrossfadeCurve::default(), CrossfadeCurve::EqualPower);
    assert_eq!(MorphStatus::default(), MorphStatus::Idle);
    assert_eq!(CrossfadeSlot::default(), CrossfadeSlot::A);
    assert_eq!(
        ParameterSnapshot::<4>::default(),
        ParameterSnapshot::zeros()
    );
    assert_eq!(SnapshotMorpher::<4>::default().status(), MorphStatus::Idle);
    assert_eq!(AbCrossfader::default().current_mix(), 0.0);
    assert_eq!(
        AbCrossfader::default().current_gains(),
        CrossfadeGains::FULL_A
    );
}

#[test]
fn suite_equal_power_gain_invariants_across_curves() {
    let ep_curves = [
        CrossfadeCurve::EqualPower,
        CrossfadeCurve::EqualPowerSqrt,
        CrossfadeCurve::RaisedCosineEqualPower,
    ];
    for curve in ep_curves {
        assert_eq!(compute_crossfade_gains(0.0, curve), CrossfadeGains::FULL_A);
        assert_eq!(compute_crossfade_gains(-0.0, curve), CrossfadeGains::FULL_A);
        assert_eq!(compute_crossfade_gains(1.0, curve), CrossfadeGains::FULL_B);
        assert_eq!(compute_crossfade_gains(-3.5, curve), CrossfadeGains::FULL_A);
        assert_eq!(compute_crossfade_gains(9.0, curve), CrossfadeGains::FULL_B);
        assert_eq!(
            compute_crossfade_gains(f32::NAN, curve),
            CrossfadeGains::FULL_A
        );
        assert_eq!(
            compute_crossfade_gains(f32::INFINITY, curve),
            CrossfadeGains::FULL_A
        );
        assert_eq!(
            compute_crossfade_gains(f32::NEG_INFINITY, curve),
            CrossfadeGains::FULL_A
        );

        let mid = compute_crossfade_gains(0.5, curve);
        assert!(approx_eq(mid.gain_a, FRAC_1_SQRT_2, 1.0e-5));
        assert!(approx_eq(mid.gain_b, FRAC_1_SQRT_2, 1.0e-5));
        assert!(approx_eq(mid.power_sum(), 1.0, 1.0e-5));

        let mut prev_a = 1.0_f32;
        let mut prev_b = 0.0_f32;
        let mut step = 0_u32;
        while step <= 1000 {
            let mix = step as f32 / 1000.0;
            let gains = compute_crossfade_gains(mix, curve);
            assert!(gains.gain_a.is_finite() && gains.gain_b.is_finite());
            assert!(gains.gain_a >= 0.0 && gains.gain_a <= 1.0);
            assert!(gains.gain_b >= 0.0 && gains.gain_b <= 1.0);
            assert!(gains.gain_a <= prev_a + 1.0e-6);
            assert!(gains.gain_b + 1.0e-6 >= prev_b);
            assert!(approx_eq(gains.power_sum(), 1.0, 1.0e-5));
            prev_a = gains.gain_a;
            prev_b = gains.gain_b;
            step += 1;
        }
    }

    let mut step = 0_u32;
    while step <= 200 {
        let mix = step as f32 / 200.0;
        let lin = compute_crossfade_gains(mix, CrossfadeCurve::Linear);
        assert!(approx_eq(lin.amplitude_sum(), 1.0, 1.0e-6));
        assert!(approx_eq(lin.gain_a, 1.0 - mix, 1.0e-6));
        assert!(approx_eq(lin.gain_b, mix, 1.0e-6));
        step += 1;
    }
    let lin_mid = compute_crossfade_gains(0.5, CrossfadeCurve::Linear);
    assert!(approx_eq(lin_mid.power_sum(), 0.5, 1.0e-6));
}

#[test]
fn suite_equal_power_rms_energy_preservation_in_ab_crossfader() {
    let total = 2048_usize;
    let mut a = [0.0_f32; 2048];
    let mut b = [0.0_f32; 2048];
    let mut i = 0_usize;
    while i < total {
        let phase_a = i as f32 * 0.05;
        let phase_b = i as f32 * 0.05;
        a[i] = phase_a.sin();
        b[i] = phase_b.cos();
        i += 1;
    }

    let ep_curves = [
        CrossfadeCurve::EqualPower,
        CrossfadeCurve::EqualPowerSqrt,
        CrossfadeCurve::RaisedCosineEqualPower,
    ];
    for curve in ep_curves {
        let mut fader = AbCrossfader::new(CrossfadeSlot::A, curve, total as u64);
        fader.select_slot(CrossfadeSlot::B);
        let mut out = [0.0_f32; 2048];
        assert_eq!(fader.process_mono_block(&a, &b, &mut out), total);

        let mut energy_sum = 0.0_f64;
        let mut k = 0_usize;
        while k < total {
            assert!(is_clean_finite(out[k]));
            energy_sum += (out[k] as f64) * (out[k] as f64);
            k += 1;
        }
        let rms = (energy_sum / total as f64).sqrt() as f32;
        assert!(approx_eq(rms, FRAC_1_SQRT_2, 0.06));
        assert!(approx_eq(fader.current_gains().power_sum(), 1.0, 1.0e-5));
        assert!(!fader.is_fading());
    }

    let mut fader_ctrl = AbCrossfader::new(CrossfadeSlot::A, CrossfadeCurve::EqualPower, 32);
    fader_ctrl.snap_to_slot(CrossfadeSlot::B);
    assert_eq!(fader_ctrl.current_mix(), 1.0);
    assert_eq!(fader_ctrl.target_mix(), 1.0);
    assert!(!fader_ctrl.is_fading());
    fader_ctrl.snap_to_mix(0.25);
    assert_eq!(fader_ctrl.current_mix(), 0.25);
    assert!(approx_eq(
        fader_ctrl.current_gains().power_sum(),
        1.0,
        1.0e-5
    ));
    fader_ctrl.toggle_slot();
    assert_eq!(fader_ctrl.target_mix(), 1.0);
    assert!(fader_ctrl.is_fading());
}

#[test]
fn suite_sanitize_nan_inf_denormal_samples_and_params() {
    let mut stats = SanitizeStats::new();
    let subnormal_pos = f32::from_bits(1);
    let subnormal_neg = f32::from_bits(0x8000_0001);
    let below_thresh_pos = DENORMAL_THRESHOLD * 0.5;
    let below_thresh_neg = -DENORMAL_THRESHOLD * 0.5;

    let zero_bits = 0.0_f32.to_bits();
    assert_eq!(sanitize_sample(f32::NAN, &mut stats).to_bits(), zero_bits);
    assert_eq!(
        sanitize_sample(f32::INFINITY, &mut stats).to_bits(),
        zero_bits
    );
    assert_eq!(
        sanitize_sample(f32::NEG_INFINITY, &mut stats).to_bits(),
        zero_bits
    );
    assert_eq!(
        sanitize_sample(subnormal_pos, &mut stats).to_bits(),
        zero_bits
    );
    assert_eq!(
        sanitize_sample(subnormal_neg, &mut stats).to_bits(),
        zero_bits
    );
    assert_eq!(
        sanitize_sample(below_thresh_pos, &mut stats).to_bits(),
        zero_bits
    );
    assert_eq!(
        sanitize_sample(below_thresh_neg, &mut stats).to_bits(),
        zero_bits
    );
    assert_eq!(sanitize_sample(-0.0_f32, &mut stats).to_bits(), zero_bits);
    assert_eq!(
        sanitize_sample(DENORMAL_THRESHOLD, &mut stats),
        DENORMAL_THRESHOLD
    );
    assert_eq!(
        sanitize_sample(-DENORMAL_THRESHOLD, &mut stats),
        -DENORMAL_THRESHOLD
    );
    assert_eq!(sanitize_sample(0.625, &mut stats), 0.625);
    assert_eq!(sanitize_sample(-0.875, &mut stats), -0.875);

    assert_eq!(stats.nan_count, 1);
    assert_eq!(stats.inf_count, 2);
    assert_eq!(stats.denormal_count, 4);
    assert_eq!(stats.total(), 7);

    assert_eq!(sanitize_param(f32::NAN, 0.3, &mut stats), 0.3);
    assert_eq!(sanitize_param(f32::INFINITY, -0.4, &mut stats), -0.4);
    assert_eq!(sanitize_param(f32::NEG_INFINITY, 0.8, &mut stats), 0.8);
    assert_eq!(
        sanitize_param(below_thresh_pos, 0.9, &mut stats).to_bits(),
        zero_bits
    );
    assert_eq!(
        sanitize_param(-0.0_f32, 0.9, &mut stats).to_bits(),
        zero_bits
    );
    assert_eq!(sanitize_param(0.5, 0.9, &mut stats), 0.5);

    assert_eq!(sanitize_unit(f32::NAN, &mut stats), 0.0);
    assert_eq!(sanitize_unit(f32::INFINITY, &mut stats), 0.0);
    assert_eq!(sanitize_unit(f32::NEG_INFINITY, &mut stats), 0.0);
    assert_eq!(sanitize_unit(below_thresh_neg, &mut stats), 0.0);
    assert_eq!(sanitize_unit(-0.5, &mut stats), 0.0);
    assert_eq!(sanitize_unit(1.5, &mut stats), 1.0);
    assert_eq!(sanitize_unit(0.35, &mut stats), 0.35);

    assert_eq!(stats.nan_count, 3);
    assert_eq!(stats.inf_count, 6);
    assert_eq!(stats.denormal_count, 6);
    assert_eq!(stats.total(), 15);
    stats.reset();
    assert_eq!(stats.total(), 0);

    assert_eq!(sanitize_sample_rate(0.0), DEFAULT_SAMPLE_RATE_HZ);
    assert_eq!(sanitize_sample_rate(0.5), DEFAULT_SAMPLE_RATE_HZ);
    assert_eq!(sanitize_sample_rate(-48_000.0), DEFAULT_SAMPLE_RATE_HZ);
    assert_eq!(sanitize_sample_rate(f32::NAN), DEFAULT_SAMPLE_RATE_HZ);
    assert_eq!(sanitize_sample_rate(f32::INFINITY), DEFAULT_SAMPLE_RATE_HZ);
    assert_eq!(
        sanitize_sample_rate(f32::NEG_INFINITY),
        DEFAULT_SAMPLE_RATE_HZ
    );
    assert_eq!(sanitize_sample_rate(1_000_000.0), MAX_SAMPLE_RATE_HZ);
    assert_eq!(sanitize_sample_rate(44_100.0), 44_100.0);

    assert_eq!(ms_to_frames(0.0, 48_000.0), 0);
    assert_eq!(ms_to_frames(-5.0, 48_000.0), 0);
    assert_eq!(ms_to_frames(f32::NAN, 48_000.0), 0);
    assert_eq!(ms_to_frames(f32::INFINITY, 48_000.0), 0);
    assert_eq!(ms_to_frames(f32::NEG_INFINITY, 48_000.0), 0);
    assert_eq!(ms_to_frames(f32::MAX, 768_000.0), u64::MAX);
    assert_eq!(ms_to_frames(50.0, 48_000.0), 2_400);
    assert_eq!(ms_to_frames(50.0, f32::NAN), 2_400);
}

#[test]
fn suite_morph_curves_and_snapshot_sanitization_boundaries() {
    let curves = [
        MorphCurve::Linear,
        MorphCurve::EqualPower,
        MorphCurve::SCurve,
        MorphCurve::RaisedCosine,
        MorphCurve::Exponential,
    ];
    for curve in curves {
        assert!(approx_eq(curve.shape(0.0), 0.0, 1.0e-6));
        assert!(approx_eq(curve.shape(1.0), 1.0, 1.0e-6));
        assert_eq!(curve.shape(f32::NAN), 0.0);
        assert_eq!(curve.shape(f32::INFINITY), 0.0);
        assert_eq!(curve.shape(f32::NEG_INFINITY), 0.0);
        assert_eq!(curve.shape(-2.0), 0.0);
        assert!(approx_eq(curve.shape(2.0), 1.0, 1.0e-6));

        let mut prev = 0.0_f32;
        let mut step = 1_u32;
        while step <= 256 {
            let t = step as f32 / 256.0;
            let v = curve.shape(t);
            assert!(v.is_finite());
            assert!(v + 1.0e-6 >= prev);
            assert!(v <= 1.0 + 1.0e-6);
            prev = v;
            step += 1;
        }
    }

    assert_eq!(
        ParameterSnapshot::<4>::splat(f32::NAN),
        ParameterSnapshot::zeros()
    );
    assert_eq!(
        ParameterSnapshot::<4>::splat(f32::INFINITY),
        ParameterSnapshot::zeros()
    );
    assert_eq!(
        ParameterSnapshot::<4>::splat(0.5).as_slice(),
        &[0.5, 0.5, 0.5, 0.5]
    );

    let mut stats = SanitizeStats::new();
    let mut snap = ParameterSnapshot::from_array(
        [0.25, f32::NAN, f32::NEG_INFINITY, DENORMAL_THRESHOLD * 0.25],
        &mut stats,
    );
    assert_eq!(stats.nan_count, 1);
    assert_eq!(stats.inf_count, 1);
    assert_eq!(stats.denormal_count, 1);
    assert_eq!(snap.as_slice(), &[0.25, 0.0, 0.0, 0.0]);

    assert_eq!(snap.set(0, 0.75, &mut stats), Ok(()));
    assert_eq!(snap.set(0, f32::NAN, &mut stats), Ok(()));
    assert_eq!(snap.get(0), Some(0.75));
    assert_eq!(snap.set(0, f32::INFINITY, &mut stats), Ok(()));
    assert_eq!(snap.get(0), Some(0.75));
    assert_eq!(snap.set(0, DENORMAL_THRESHOLD * 0.1, &mut stats), Ok(()));
    assert_eq!(snap.get(0), Some(0.0));
    assert_eq!(
        snap.set(4, 1.0, &mut stats),
        Err(MorphError::InvalidParamIndex)
    );

    let target = ParameterSnapshot::from_array([1.0, 2.0, -4.0, 0.5], &mut stats);
    let mut base = ParameterSnapshot::from_array([0.0, 0.0, 0.0, 0.5], &mut stats);
    assert_eq!(base.interpolate(&target, 0.0), base);
    assert_eq!(base.interpolate(&target, f32::NAN), base);
    assert_eq!(base.interpolate(&target, 1.0), target);
    let mid = base.interpolate(&target, 0.5);
    assert_eq!(mid.as_slice(), &[0.5, 1.0, -2.0, 0.5]);
    assert_eq!(base.interpolate_param(&target, 1, 0.5), Some(1.0));
    assert_eq!(base.interpolate_param(&target, 1, 0.0), Some(0.0));
    assert_eq!(base.interpolate_param(&target, 1, 1.0), Some(2.0));
    assert_eq!(base.interpolate_param(&target, 9, 0.5), None);
    base.reset();
    assert_eq!(base, ParameterSnapshot::zeros());
}

#[test]
fn suite_snapshot_morpher_bitwise_determinism_retarget_and_errors() {
    let mut stats = SanitizeStats::new();
    let src = ParameterSnapshot::from_array([0.0, 1.0, -6.0, 0.2], &mut stats);
    let dst = ParameterSnapshot::from_array([1.0, -1.0, 6.0, 0.8], &mut stats);
    let dirty = ParameterSnapshot::from_array(
        [f32::NAN, f32::INFINITY, DENORMAL_THRESHOLD * 0.2, 0.5],
        &mut stats,
    );

    let mut m_frame = SnapshotMorpher::new(src, MorphCurve::RaisedCosine);
    let mut m_block = SnapshotMorpher::new(src, MorphCurve::RaisedCosine);
    m_frame.start_morph(src, dst, 192);
    m_block.start_morph(src, dst, 192);

    let mut step = 0_usize;
    while step < 73 {
        m_frame.advance_frame();
        step += 1;
    }
    let snap_frame = *m_frame.current();
    let snap_block = m_block.advance_block(73);
    let mut p = 0_usize;
    while p < 4 {
        assert_eq!(
            snap_frame.as_array()[p].to_bits(),
            snap_block.as_array()[p].to_bits()
        );
        p += 1;
    }
    assert!(approx_eq(m_frame.progress(), 73.0 / 192.0, 1.0e-6));
    assert!(m_frame.shaped_progress() > 0.0 && m_frame.shaped_progress() < 1.0);

    m_block.set_curve(MorphCurve::Linear);
    assert_eq!(m_block.curve(), MorphCurve::Linear);
    let retarget_start = *m_block.current();
    m_block.retarget_ms(dirty, 10.0, 4_800.0);
    assert_eq!(m_block.duration_frames(), 48);
    assert_eq!(m_block.elapsed_frames(), 0);
    assert_eq!(m_block.source(), &retarget_start);
    assert_eq!(stats.nan_count, 1);
    assert_eq!(stats.inf_count, 1);
    assert_eq!(stats.denormal_count, 1);
    assert_eq!(m_block.sanitize_stats().total(), 0);
    m_block.set_progress(f32::NAN);
    assert_eq!(m_block.sanitize_stats().nan_count, 1);
    m_block.reset_sanitize_stats();
    assert_eq!(m_block.sanitize_stats().total(), 0);
    m_block.retarget_ms(dirty, 10.0, 4_800.0);

    let mut curve_buf = [0.0_f32; 64];
    assert_eq!(
        m_block.render_parameter_curve(4, &mut curve_buf),
        Err(MorphError::InvalidParamIndex)
    );
    assert_eq!(m_block.render_parameter_curve(3, &mut curve_buf), Ok(64));
    assert_eq!(m_block.status(), MorphStatus::Completed);
    assert!(approx_eq(curve_buf[47], 0.5, 1.0e-6));
    assert!(approx_eq(curve_buf[63], 0.5, 1.0e-6));

    m_block.start_morph_ms(src, dst, 0.0, 48_000.0);
    assert_eq!(m_block.status(), MorphStatus::Completed);
    assert_eq!(m_block.current(), &dst);

    m_block.start_morph(src, dst, 100);
    m_block.set_progress(0.5);
    assert_eq!(m_block.elapsed_frames(), 50);
    assert_eq!(m_block.status(), MorphStatus::Morphing);
    m_block.set_progress(1.0);
    assert_eq!(m_block.status(), MorphStatus::Completed);
    m_block.snap_to_target();
    assert_eq!(m_block.current(), &dst);
    m_block.reset(src);
    assert_eq!(m_block.status(), MorphStatus::Idle);
    assert_eq!(m_block.duration_frames(), 0);
    assert_eq!(m_block.elapsed_frames(), 0);
}

#[test]
fn suite_one_pole_smoother_sanitization_and_convergence() {
    let mut s = OnePoleSmoother::new(f32::NAN, 5.0, 48_000.0);
    assert_eq!(s.current(), 0.0);
    assert_eq!(s.target(), 0.0);
    assert_eq!(s.sanitize_stats().nan_count, 1);

    s.set_target(1.0);
    s.set_target(f32::INFINITY);
    assert_eq!(s.target(), 1.0);
    assert_eq!(s.sanitize_stats().inf_count, 1);

    let mut s_copy = s;
    let mut out_single = [0.0_f32; 128];
    let mut out_block = [0.0_f32; 128];
    let mut i = 0_usize;
    while i < 128 {
        out_single[i] = s.next_sample();
        i += 1;
    }
    assert_eq!(s_copy.process_block(&mut out_block), 128);
    let mut k = 0_usize;
    while k < 128 {
        assert_eq!(out_single[k].to_bits(), out_block[k].to_bits());
        assert!(is_clean_finite(out_single[k]));
        if k > 0 {
            assert!(out_single[k] >= out_single[k - 1]);
        }
        k += 1;
    }

    s.snap_to(DENORMAL_THRESHOLD * 0.25);
    assert_eq!(s.current(), 0.0);
    assert_eq!(s.target(), 0.0);
    assert!(s.sanitize_stats().denormal_count >= 1);

    s.set_time_constant_ms(0.0);
    s.set_target(0.75);
    assert_eq!(s.next_sample(), 0.75);

    s.set_sample_rate(f32::NAN, f32::NAN);
    s.set_target(-0.25);
    assert_eq!(s.next_sample(), -0.25);
}

#[test]
fn suite_ab_crossfader_sanitization_and_bypass_freeze() {
    let mut fader = AbCrossfader::new(CrossfadeSlot::A, CrossfadeCurve::EqualPower, 16);
    fader.set_target_mix(f32::NAN);
    assert_eq!(fader.target_mix(), 0.0);
    fader.set_target_mix(f32::INFINITY);
    assert_eq!(fader.target_mix(), 0.0);
    fader.set_target_mix(f32::NEG_INFINITY);
    assert_eq!(fader.target_mix(), 0.0);
    fader.set_target_mix(1.0);
    assert!(fader.is_fading());

    let subnormal = f32::from_bits(1);
    let mut a = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        subnormal,
        -subnormal,
        0.5,
        -0.5,
        0.25,
    ];
    let b = [
        0.8,
        f32::NAN,
        DENORMAL_THRESHOLD * 0.5,
        f32::INFINITY,
        f32::NEG_INFINITY,
        -0.4,
        0.4,
        -0.25,
    ];
    let mut out = [0.0_f32; 8];
    assert_eq!(fader.process_mono_block(&a, &b, &mut out), 8);
    for sample in out {
        assert!(is_clean_finite(sample));
    }
    let stats = fader.sanitize_stats();
    assert_eq!(stats.nan_count, 3);
    assert_eq!(stats.inf_count, 6);
    assert_eq!(stats.denormal_count, 3);

    fader.reset_sanitize_stats();
    assert_eq!(fader.sanitize_stats().total(), 0);
    assert_eq!(fader.process_mono_inplace(&mut a, &b), 8);
    for sample in a {
        assert!(is_clean_finite(sample));
    }
    assert!(fader.sanitize_stats().total() > 0);

    let mut stereo = AbCrossfader::new(CrossfadeSlot::A, CrossfadeCurve::EqualPowerSqrt, 32);
    stereo.select_slot(CrossfadeSlot::B);
    let mut a_l = [0.3_f32; 8];
    let mut a_r = [-0.3_f32; 8];
    let b_l = [0.9_f32; 8];
    let b_r = [-0.9_f32; 8];
    a_l[0] = f32::NAN;
    a_r[1] = f32::INFINITY;
    a_l[2] = DENORMAL_THRESHOLD * 0.25;
    assert_eq!(
        stereo.process_stereo_inplace(&mut a_l, &mut a_r, &b_l, &b_r),
        8
    );
    let mut i = 0_usize;
    while i < 8 {
        assert!(is_clean_finite(a_l[i]));
        assert!(is_clean_finite(a_r[i]));
        i += 1;
    }

    let mix_before = stereo.current_mix();
    stereo.set_bypass(true);
    assert!(stereo.is_bypassed());
    assert_eq!(stereo.process_sample(f32::NAN, 1.0), 0.0);
    assert_eq!(stereo.process_sample(0.4, 1.0), 0.4);
    let (bl, br) = stereo.process_stereo_frame(f32::INFINITY, -0.2, 0.9, -0.9);
    assert_eq!(bl, 0.0);
    assert_eq!(br, -0.2);
    assert_eq!(stereo.current_mix(), mix_before);
}

#[test]
fn suite_mismatched_slice_lengths_mono_and_stereo_boundaries() {
    let sentinel = -123.5_f32;
    let mut fader = AbCrossfader::new(CrossfadeSlot::A, CrossfadeCurve::EqualPower, 32);
    fader.select_slot(CrossfadeSlot::B);

    let a8 = [0.5_f32; 8];
    let b3 = [0.8_f32; 3];
    let mut out10 = [sentinel; 10];
    assert_eq!(fader.process_mono_block(&a8, &b3, &mut out10), 3);
    assert!(is_clean_finite(out10[2]));
    assert_eq!(out10[3], sentinel);
    assert_eq!(out10[9], sentinel);

    let mut out2 = [sentinel; 2];
    assert_eq!(fader.process_mono_block(&a8, &b3, &mut out2), 2);
    assert!(is_clean_finite(out2[0]) && is_clean_finite(out2[1]));

    let empty: [f32; 0] = [];
    let mut out_keep = [sentinel; 4];
    assert_eq!(fader.process_mono_block(&empty, &b3, &mut out_keep), 0);
    assert_eq!(fader.process_mono_block(&a8, &empty, &mut out_keep), 0);
    assert_eq!(fader.process_mono_block(&a8, &b3, &mut []), 0);
    assert_eq!(out_keep, [sentinel; 4]);

    let mut inplace5 = [0.2_f32, 0.2, 0.2, sentinel, sentinel];
    assert_eq!(fader.process_mono_inplace(&mut inplace5, &b3), 3);
    assert_eq!(inplace5[3], sentinel);
    assert_eq!(inplace5[4], sentinel);
    let mut inplace_short = [0.2_f32; 2];
    assert_eq!(fader.process_mono_inplace(&mut inplace_short, &a8), 2);
    assert_eq!(fader.process_mono_inplace(&mut [], &a8), 0);
    assert_eq!(fader.process_mono_inplace(&mut inplace5, &empty), 0);

    let s8 = [0.4_f32; 8];
    let s6 = [0.4_f32; 6];
    let s5 = [0.4_f32; 5];
    let s4 = [0.4_f32; 4];
    let mut out_l = [sentinel; 8];
    let mut out_r = [sentinel; 8];
    assert_eq!(
        fader.process_stereo_block(&s8, &s6, &s5, &s4, &mut out_l, &mut out_r),
        4
    );
    assert_eq!(out_l[4], sentinel);
    assert_eq!(out_r[4], sentinel);
    assert_eq!(
        fader.process_stereo_block(&s8, &s8, &s8, &s8, &mut out_l[..2], &mut out_r),
        2
    );
    assert_eq!(
        fader.process_stereo_block(&s8, &s8, &s8, &s8, &mut out_l, &mut out_r[..1]),
        1
    );
    assert_eq!(
        fader.process_stereo_block(&empty, &s8, &s8, &s8, &mut out_l, &mut out_r),
        0
    );

    let mut in_l = [0.1_f32; 6];
    let mut in_r = [0.2_f32; 5];
    in_l[3] = sentinel;
    in_l[4] = sentinel;
    in_l[5] = sentinel;
    in_r[3] = sentinel;
    in_r[4] = sentinel;
    assert_eq!(
        fader.process_stereo_inplace(&mut in_l, &mut in_r, &s8, &b3),
        3
    );
    assert_eq!(in_l[3], sentinel);
    assert_eq!(in_r[3], sentinel);
    assert_eq!(
        fader.process_stereo_inplace(&mut in_l, &mut in_r, &empty, &s8),
        0
    );

    let mut morpher = SnapshotMorpher::new(ParameterSnapshot::<2>::zeros(), MorphCurve::Linear);
    morpher.start_morph(
        ParameterSnapshot::splat(0.0),
        ParameterSnapshot::splat(1.0),
        10,
    );
    assert_eq!(morpher.render_parameter_curve(0, &mut []), Ok(0));
    assert_eq!(morpher.elapsed_frames(), 0);
    let mut short_curve = [0.0_f32; 4];
    assert_eq!(morpher.render_parameter_curve(0, &mut short_curve), Ok(4));
    assert_eq!(morpher.status(), MorphStatus::Morphing);
    assert_eq!(morpher.elapsed_frames(), 4);

    let mut smoother = OnePoleSmoother::new(0.0, 10.0, 48_000.0);
    smoother.set_target(1.0);
    assert_eq!(smoother.process_block(&mut []), 0);
    assert_eq!(smoother.current(), 0.0);

    let mut stats = SanitizeStats::new();
    let mut empty_snap = ParameterSnapshot::<0>::zeros();
    assert!(empty_snap.is_empty());
    assert_eq!(empty_snap.len(), 0);
    assert_eq!(empty_snap.get(0), None);
    assert_eq!(
        empty_snap.set(0, 1.0, &mut stats),
        Err(MorphError::InvalidParamIndex)
    );
}

#[test]
fn suite_ab_crossfader_fade_retarget_and_duration_edge_cases() {
    let mut fader =
        AbCrossfader::with_duration_ms(CrossfadeSlot::A, CrossfadeCurve::EqualPower, 10.0, 1_000.0);
    assert_eq!(fader.fade_frames(), 10);
    assert!(!fader.is_fading());

    fader.set_target_mix(0.0);
    assert!(!fader.is_fading());

    fader.select_slot(CrossfadeSlot::B);
    assert!(fader.is_fading());
    let mut step = 0_usize;
    while step < 5 {
        fader.advance_mix();
        step += 1;
    }
    let mid_mix = fader.current_mix();
    assert!(approx_eq(mid_mix, 0.5, 1.0e-6));

    fader.set_curve(CrossfadeCurve::RaisedCosineEqualPower);
    assert_eq!(fader.curve(), CrossfadeCurve::RaisedCosineEqualPower);
    assert!(approx_eq(fader.current_gains().power_sum(), 1.0, 1.0e-5));

    fader.set_target_mix(0.2);
    assert_eq!(fader.current_mix(), mid_mix);
    assert_eq!(fader.target_mix(), 0.2);
    assert!(fader.is_fading());

    fader.set_fade_frames(2);
    assert!(fader.is_fading());
    fader.advance_mix();
    assert_eq!(fader.advance_mix(), 0.2);
    assert!(!fader.is_fading());

    fader.select_slot(CrossfadeSlot::B);
    fader.set_fade_frames(10);
    let mut k = 0_usize;
    while k < 5 {
        fader.advance_mix();
        k += 1;
    }
    assert!(fader.is_fading());
    fader.set_fade_frames(3);
    assert!(!fader.is_fading());

    fader.set_fade_ms(0.0, 48_000.0);
    assert_eq!(fader.fade_frames(), 0);
    fader.select_slot(CrossfadeSlot::A);
    assert_eq!(fader.current_mix(), 0.0);
    assert!(!fader.is_fading());
    fader.select_slot(CrossfadeSlot::B);
    assert_eq!(fader.current_mix(), 1.0);
    assert!(!fader.is_fading());
}
