use super::{
    TransientShaperDsp, TransientShaperError, TransientShaperParams, db_to_linear, linear_to_db,
    tanh_f32,
};

fn build_dsp(params: TransientShaperParams) -> TransientShaperDsp {
    match TransientShaperDsp::new(48_000.0, params) {
        Ok(dsp) => dsp,
        Err(err) => {
            assert!(false, "初始化失败: {}", err);
            loop {}
        }
    }
}

#[test]
fn test_math_helpers_round_trip() {
    let db_values = [-24.0_f32, -12.0, -6.0, 0.0, 6.0, 12.0, 24.0];
    for db in db_values {
        let lin = db_to_linear(db);
        let back = linear_to_db(lin);
        assert!(
            (back - db).abs() < 1e-4,
            "db round-trip mismatch: {} vs {}",
            db,
            back
        );
    }
    assert!((db_to_linear(0.0) - 1.0).abs() < 1e-6);
    assert!((db_to_linear(6.0206) - 2.0).abs() < 1e-3);
    assert!((tanh_f32(0.0)).abs() < 1e-6);
    assert!((tanh_f32(10.0) - 1.0).abs() < 1e-5);
    assert!((tanh_f32(-10.0) + 1.0).abs() < 1e-5);
}

#[test]
fn test_validation_and_chinese_messages() {
    let err = TransientShaperDsp::new(4000.0, TransientShaperParams::default());
    assert_eq!(err.err(), Some(TransientShaperError::InvalidSampleRate));
    assert!(
        TransientShaperError::InvalidSampleRate
            .message()
            .contains("采样率")
    );

    let mut params = TransientShaperParams::default();
    params.attack_gain_db = 30.0;
    assert_eq!(
        params.validate(),
        Err(TransientShaperError::InvalidAttackGain)
    );
    assert!(
        TransientShaperError::InvalidAttackGain
            .message()
            .contains("起音增益")
    );

    params = TransientShaperParams::default();
    params.sustain_gain_db = -30.0;
    assert_eq!(
        params.validate(),
        Err(TransientShaperError::InvalidSustainGain)
    );
    assert!(
        TransientShaperError::InvalidSustainGain
            .message()
            .contains("延音增益")
    );

    params = TransientShaperParams::default();
    params.output_gain_db = f32::NAN;
    assert_eq!(
        params.validate(),
        Err(TransientShaperError::InvalidOutputGain)
    );

    params = TransientShaperParams::default();
    params.fast_attack_ms = 10.0;
    params.slow_attack_ms = 10.0;
    assert_eq!(
        params.validate(),
        Err(TransientShaperError::EnvelopeOrderViolation)
    );
    assert!(
        TransientShaperError::EnvelopeOrderViolation
            .message()
            .contains("快包络")
    );

    params = TransientShaperParams::default();
    params.fast_release_ms = 50.0;
    params.slow_release_ms = 40.0;
    assert_eq!(
        params.validate(),
        Err(TransientShaperError::EnvelopeOrderViolation)
    );

    params = TransientShaperParams::default();
    params.mix = 1.5;
    assert_eq!(params.validate(), Err(TransientShaperError::InvalidMix));

    params = TransientShaperParams::default();
    params.stereo_link = -0.1;
    assert_eq!(
        params.validate(),
        Err(TransientShaperError::InvalidStereoLink)
    );

    params = TransientShaperParams::default();
    params.sensitivity_db = 1.0;
    assert_eq!(
        params.validate(),
        Err(TransientShaperError::InvalidSensitivityDb)
    );

    params = TransientShaperParams::default();
    params.gain_smooth_ms = 100.0;
    assert_eq!(
        params.validate(),
        Err(TransientShaperError::InvalidGainSmoothMs)
    );
}

#[test]
fn test_neutral_settings_are_transparent() {
    let mut dsp = build_dsp(TransientShaperParams::default());
    let mut buf = [0.0_f32; 512];
    for (i, sample) in buf.iter_mut().enumerate() {
        *sample = if i >= 64 && i < 128 { 0.8 } else { 0.05 };
    }
    let original = buf;
    dsp.process_mono_block(&mut buf);
    for (a, b) in original.iter().zip(buf.iter()) {
        assert!((a - b).abs() < 1e-6);
    }
    let snap = dsp.snapshot();
    assert!((snap.gain_db_l).abs() < 1e-6);
}

#[test]
fn test_attack_boost_enhances_transient_onset() {
    let mut params = TransientShaperParams::default();
    params.attack_gain_db = 12.0;
    let mut dsp = build_dsp(params);

    for _ in 0..480 {
        let _ = dsp.process_mono_sample(0.05);
    }
    let mut max_out = 0.0_f32;
    for _ in 0..64 {
        let out = dsp.process_mono_sample(0.5);
        if out > max_out {
            max_out = out;
        }
    }
    assert!(max_out > 0.75, "expected boosted onset, got {}", max_out);
    let snap = dsp.snapshot();
    assert!(snap.peak_gain_boost_db > 4.0);
    assert!(snap.attack_activity_l > 0.0);
}

#[test]
fn test_attack_cut_attenuates_transient_onset() {
    let mut params = TransientShaperParams::default();
    params.attack_gain_db = -12.0;
    let mut dsp = build_dsp(params);

    for _ in 0..480 {
        let _ = dsp.process_mono_sample(0.05);
    }
    let mut min_out = 1.0_f32;
    for _ in 0..64 {
        let out = dsp.process_mono_sample(0.5);
        if out < min_out {
            min_out = out;
        }
    }
    assert!(min_out < 0.35, "expected attenuated onset, got {}", min_out);
    let snap = dsp.snapshot();
    assert!(snap.peak_gain_reduction_db < -4.0);
}

#[test]
fn test_sustain_boost_and_cut_affect_decay_tail() {
    let mut boost_params = TransientShaperParams::default();
    boost_params.sustain_gain_db = 12.0;
    let mut boost_dsp = build_dsp(boost_params);

    let mut cut_params = TransientShaperParams::default();
    cut_params.sustain_gain_db = -12.0;
    let mut cut_dsp = build_dsp(cut_params);

    for _ in 0..2400 {
        let _ = boost_dsp.process_mono_sample(0.6);
        let _ = cut_dsp.process_mono_sample(0.6);
    }
    let mut boost_tail = 0.0_f32;
    let mut cut_tail = 0.0_f32;
    for _ in 0..1200 {
        boost_tail = boost_dsp.process_mono_sample(0.05);
        cut_tail = cut_dsp.process_mono_sample(0.05);
    }
    assert!(
        boost_tail > cut_tail * 2.0,
        "expected sustain boost > 2x cut, got {} vs {}",
        boost_tail,
        cut_tail
    );
    assert!(boost_dsp.snapshot().sustain_activity_l > 0.0);
    assert!(cut_dsp.snapshot().sustain_activity_l > 0.0);
}

#[test]
fn test_stereo_link_vs_unlinked() {
    let mut linked_params = TransientShaperParams::default();
    linked_params.attack_gain_db = 12.0;
    linked_params.stereo_link = 1.0;
    let mut linked = build_dsp(linked_params);

    let mut unlinked_params = linked_params;
    unlinked_params.stereo_link = 0.0;
    let mut unlinked = build_dsp(unlinked_params);

    for _ in 0..480 {
        let _ = linked.process_stereo_sample(0.05, 0.05);
        let _ = unlinked.process_stereo_sample(0.05, 0.05);
    }
    for _ in 0..120 {
        let _ = linked.process_stereo_sample(0.8, 0.05);
        let _ = unlinked.process_stereo_sample(0.8, 0.05);
    }
    let linked_snap = linked.snapshot();
    let unlinked_snap = unlinked.snapshot();
    assert!((linked_snap.gain_db_l - linked_snap.gain_db_r).abs() < 1e-4);
    assert!((unlinked_snap.gain_db_l - unlinked_snap.gain_db_r).abs() > 1.0);
}

#[test]
fn test_stereo_buffer_mismatch_and_non_finite_sanitization() {
    let mut params = TransientShaperParams::default();
    params.attack_gain_db = 12.0;
    params.soft_clip = true;
    let mut dsp = build_dsp(params);

    let mut left = [0.5_f32; 4];
    let mut right = [0.5_f32; 3];
    let res = dsp.process_stereo_block(&mut left, &mut right);
    assert_eq!(res, Err(TransientShaperError::BufferLengthMismatch));
    assert!(
        TransientShaperError::BufferLengthMismatch
            .message()
            .contains("长度")
    );

    let out = dsp.process_mono_sample(f32::NAN);
    assert!(out.is_finite());
    let out_inf = dsp.process_mono_sample(f32::INFINITY);
    assert!(out_inf.is_finite());
}

#[test]
fn test_dry_mix_and_reset() {
    let mut params = TransientShaperParams::default();
    params.attack_gain_db = 18.0;
    params.mix = 0.0;
    let mut dsp = build_dsp(params);
    for _ in 0..64 {
        let out = dsp.process_mono_sample(0.5);
        assert!((out - 0.5).abs() < 1e-6);
    }
    dsp.reset();
    let snap = dsp.snapshot();
    assert_eq!(snap.env_fast_l, 0.0);
    assert_eq!(snap.env_slow_l, 0.0);
    assert_eq!(snap.peak_gain_boost_db, 0.0);
    assert_eq!(snap.peak_gain_reduction_db, 0.0);
}
