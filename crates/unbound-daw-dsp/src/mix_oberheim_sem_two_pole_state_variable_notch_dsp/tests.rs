use super::{
    SemChannelMode, SemFilterError, SemFilterParams, SemPreset, SemTwoPoleFilter, abs_f64,
    db_to_linear_f64, exp_f64, linear_to_db_f64, sin_cos_f64, sqrt_f64, tan_f64, tanh_f64,
};

fn build_filter(params: SemFilterParams) -> SemTwoPoleFilter {
    match SemTwoPoleFilter::new(params) {
        Ok(filter) => filter,
        Err(err) => {
            assert!(false, "初始化滤波器失败：{err}");
            loop {}
        }
    }
}

fn measure_rms_sine(filter: &mut SemTwoPoleFilter, freq_hz: f64, frames: usize) -> f64 {
    let sr = filter.params().sample_rate_hz;
    let settle = frames / 2;
    let mut sum_sq = 0.0;
    let mut count = 0usize;
    let mut i = 0usize;
    while i < frames {
        let phase = 6.28318530717958647692 * freq_hz * (i as f64) / sr;
        let (s, _) = sin_cos_f64(phase);
        let out = filter.process_mono_outputs(s * 0.5).morphed;
        if i >= settle {
            sum_sq += out * out;
            count += 1;
        }
        i += 1;
    }
    sqrt_f64(sum_sq / (count as f64))
}

#[test]
fn math_helpers_accuracy() {
    let (s, c) = sin_cos_f64(0.75);
    assert!(abs_f64(s * s + c * c - 1.0) < 1.0e-12);
    assert!(abs_f64(tan_f64(0.7853981633974483) - 1.0) < 1.0e-10);
    assert!(abs_f64(sqrt_f64(2.0) - 1.4142135623730951) < 1.0e-12);
    assert!(abs_f64(exp_f64(0.0) - 1.0) < 1.0e-12);
    assert!(abs_f64(tanh_f64(0.0)) < 1.0e-12);
    assert!(abs_f64(tanh_f64(30.0) - 1.0) < 1.0e-12);
    assert!(abs_f64(tanh_f64(-30.0) + 1.0) < 1.0e-12);
    assert!(abs_f64(linear_to_db_f64(db_to_linear_f64(-6.0)) + 6.0) < 1.0e-9);
}

#[test]
fn validation_rejects_invalid_params_with_chinese_messages() {
    let base = SemFilterParams::default();

    let bad_sr = SemFilterParams {
        sample_rate_hz: 1_000.0,
        ..base
    };
    match SemTwoPoleFilter::new(bad_sr) {
        Err(SemFilterError::InvalidSampleRate { .. }) => {}
        _ => assert!(false, "应当拒绝非法采样率"),
    }
    if let Err(err) = bad_sr.validate() {
        let msg = format!("{err}");
        assert!(msg.contains("采样率无效"));
    }

    let bad_cutoff = SemFilterParams {
        cutoff_hz: 24_000.0,
        ..base
    };
    if let Err(err) = bad_cutoff.validate() {
        let msg = format!("{err}");
        assert!(msg.contains("截止频率无效"));
    } else {
        assert!(false, "应当拒绝超过奈奎斯特比例的截止频率");
    }

    let bad_q = SemFilterParams { q: 0.1, ..base };
    if let Err(err) = bad_q.validate() {
        let msg = format!("{err}");
        assert!(msg.contains("品质因数"));
    } else {
        assert!(false, "应当拒绝非法 Q 值");
    }

    let bad_morph = SemFilterParams { morph: 1.5, ..base };
    if let Err(err) = bad_morph.validate() {
        let msg = format!("{err}");
        assert!(msg.contains("morph"));
    } else {
        assert!(false, "应当拒绝非法 morph");
    }

    let bad_bp = SemFilterParams {
        bp_mix: -0.1,
        ..base
    };
    if let Err(err) = bad_bp.validate() {
        let msg = format!("{err}");
        assert!(msg.contains("带通混合比例"));
    } else {
        assert!(false, "应当拒绝非法 bp_mix");
    }

    let bad_drive = SemFilterParams {
        drive_db: 30.0,
        ..base
    };
    if let Err(err) = bad_drive.validate() {
        let msg = format!("{err}");
        assert!(msg.contains("输入驱动增益无效"));
    } else {
        assert!(false, "应当拒绝非法 drive_db");
    }

    let bad_gain = SemFilterParams {
        output_gain_db: -30.0,
        ..base
    };
    if let Err(err) = bad_gain.validate() {
        let msg = format!("{err}");
        assert!(msg.contains("输出增益无效"));
    } else {
        assert!(false, "应当拒绝非法 output_gain_db");
    }

    let bad_wet = SemFilterParams {
        wet_dry: 1.2,
        ..base
    };
    if let Err(err) = bad_wet.validate() {
        let msg = format!("{err}");
        assert!(msg.contains("干湿比"));
    } else {
        assert!(false, "应当拒绝非法 wet_dry");
    }

    let bad_smooth = SemFilterParams {
        smoothing_ms: -1.0,
        ..base
    };
    if let Err(err) = bad_smooth.validate() {
        let msg = format!("{err}");
        assert!(msg.contains("参数平滑时间无效"));
    } else {
        assert!(false, "应当拒绝非法 smoothing_ms");
    }
}

#[test]
fn lowpass_notch_highpass_and_bandpass_responses() {
    let lp_params = SemFilterParams {
        sample_rate_hz: 48_000.0,
        cutoff_hz: 1_000.0,
        q: 0.707_106_781_186_547_6,
        morph: -1.0,
        bp_mix: 0.0,
        analog_saturation: false,
        smoothing_ms: 0.0,
        ..SemFilterParams::default()
    };
    let mut lp = build_filter(lp_params);
    let lp_low = measure_rms_sine(&mut lp, 100.0, 2_400);
    lp.reset();
    let lp_high = measure_rms_sine(&mut lp, 10_000.0, 2_400);
    assert!(lp_low > lp_high * 15.0);

    let notch_params = SemFilterParams {
        morph: 0.0,
        q: 5.0,
        ..lp_params
    };
    let mut notch = build_filter(notch_params);
    let notch_low = measure_rms_sine(&mut notch, 100.0, 2_400);
    notch.reset();
    let notch_mid = measure_rms_sine(&mut notch, 1_000.0, 4_800);
    notch.reset();
    let notch_high = measure_rms_sine(&mut notch, 10_000.0, 2_400);
    assert!(notch_low > notch_mid * 8.0);
    assert!(notch_high > notch_mid * 8.0);

    let hp_params = SemFilterParams {
        morph: 1.0,
        q: 0.707_106_781_186_547_6,
        ..lp_params
    };
    let mut hp = build_filter(hp_params);
    let hp_low = measure_rms_sine(&mut hp, 100.0, 2_400);
    hp.reset();
    let hp_high = measure_rms_sine(&mut hp, 10_000.0, 2_400);
    assert!(hp_high > hp_low * 15.0);

    let bp_params = SemFilterParams {
        morph: 0.0,
        bp_mix: 1.0,
        q: 4.0,
        ..lp_params
    };
    let mut bp = build_filter(bp_params);
    let bp_low = measure_rms_sine(&mut bp, 100.0, 2_400);
    bp.reset();
    let bp_mid = measure_rms_sine(&mut bp, 1_000.0, 4_800);
    bp.reset();
    let bp_high = measure_rms_sine(&mut bp, 10_000.0, 2_400);
    assert!(bp_mid > bp_low * 8.0);
    assert!(bp_mid > bp_high * 8.0);
}

#[test]
fn continuous_morph_transitions_smoothly() {
    let params = SemFilterParams {
        cutoff_hz: 1_200.0,
        q: 2.0,
        morph: -1.0,
        bp_mix: 0.0,
        analog_saturation: false,
        smoothing_ms: 0.0,
        ..SemFilterParams::default()
    };
    let mut filter = build_filter(params);
    let mut prev_db = filter.evaluate_frequency_response(200.0).magnitude_db;
    let steps = [-0.75, -0.5, -0.25, 0.0, 0.25, 0.5, 0.75, 1.0];
    for m in steps {
        assert!(filter.set_morph(m).is_ok());
        let cur_db = filter.evaluate_frequency_response(200.0).magnitude_db;
        assert!(cur_db.is_finite());
        assert!(cur_db <= prev_db + 0.5);
        prev_db = cur_db;
    }
    let notch_resp = SemFilterParams {
        morph: 0.0,
        q: 6.0,
        cutoff_hz: 1_200.0,
        analog_saturation: false,
        ..params
    };
    let nf = build_filter(notch_resp);
    let at_fc = nf.evaluate_frequency_response(1_200.0).magnitude_db;
    assert!(at_fc < -40.0);
}

#[test]
fn resonance_and_saturation_remain_stable() {
    let params = SemFilterParams {
        cutoff_hz: 2_500.0,
        q: 20.0,
        morph: -0.5,
        bp_mix: 0.25,
        drive_db: 18.0,
        analog_saturation: true,
        smoothing_ms: 0.0,
        ..SemFilterParams::default()
    };
    let mut filter = build_filter(params);
    let mut i = 0usize;
    while i < 8_000 {
        let inp = if i == 0 { 1.0 } else { 0.0 };
        let outs = filter.process_mono_outputs(inp);
        assert!(outs.morphed.is_finite());
        assert!(abs_f64(outs.morphed) < 32.0);
        i += 1;
    }
}

#[test]
fn smoothing_prevents_instant_jump() {
    let params = SemFilterParams {
        cutoff_hz: 500.0,
        smoothing_ms: 20.0,
        ..SemFilterParams::default()
    };
    let mut filter = build_filter(params);
    assert!(filter.set_cutoff_hz(5_000.0).is_ok());
    let _ = filter.process_mono_outputs(0.0);
    let t1 = filter.telemetry();
    assert!(t1.current_cutoff_hz > 500.0);
    assert!(t1.current_cutoff_hz < 5_000.0);
    let mut i = 0usize;
    while i < 20_000 {
        let _ = filter.process_mono_outputs(0.0);
        i += 1;
    }
    let t2 = filter.telemetry();
    assert!(abs_f64(t2.current_cutoff_hz - 5_000.0) < 1.0);
}

#[test]
fn channel_modes_stereo_mono_and_midside() {
    let base = SemFilterParams {
        cutoff_hz: 1_000.0,
        morph: -1.0,
        analog_saturation: false,
        smoothing_ms: 0.0,
        channel_mode: SemChannelMode::Stereo,
        ..SemFilterParams::default()
    };
    let mut stereo = build_filter(base);
    let (sl, sr) = stereo.process_frame(0.8, 0.0);
    assert!(abs_f64(sl) > 1.0e-5);
    assert!(abs_f64(sr) < 1.0e-12);

    let mut mono = build_filter(SemFilterParams {
        channel_mode: SemChannelMode::Mono,
        ..base
    });
    let (ml, mr) = mono.process_frame(0.8, 0.0);
    assert!(abs_f64(ml - mr) < 1.0e-12);

    let mut ms = build_filter(SemFilterParams {
        channel_mode: SemChannelMode::MidSide,
        ..base
    });
    let (msl, msr) = ms.process_frame(0.6, 0.6);
    assert!(abs_f64(msl - msr) < 1.0e-12);
    assert!(abs_f64(msl) > 1.0e-5);
}

#[test]
fn block_and_interleaved_processing_and_errors() {
    let mut filter = build_filter(SemFilterParams::default());
    let mut left = [0.1, 0.2, 0.3, 0.4];
    let mut right = [0.1, 0.2];
    match filter.process_stereo_block(&mut left, &mut right) {
        Err(SemFilterError::ChannelLengthMismatch { .. }) => {}
        _ => assert!(false, "应当返回声道长度不一致错误"),
    }

    let mut odd = [0.1, 0.2, 0.3];
    match filter.process_interleaved_stereo(&mut odd) {
        Err(SemFilterError::OddInterleavedLength { .. }) => {}
        _ => assert!(false, "应当返回交错长度必须为偶数错误"),
    }

    let mut mono_buf = [0.5, -0.5, 0.25, -0.25];
    filter.process_mono_block(&mut mono_buf);
    for s in mono_buf {
        assert!(s.is_finite());
    }

    let mut interleaved = [0.5, -0.5, 0.25, -0.25];
    assert!(filter.process_interleaved_stereo(&mut interleaved).is_ok());
    for s in interleaved {
        assert!(s.is_finite());
    }
}

#[test]
fn sanitizes_non_finite_samples_and_tracks_telemetry() {
    let mut filter = build_filter(SemFilterParams::default());
    let out1 = filter.process_mono_outputs(f64::NAN);
    let out2 = filter.process_mono_outputs(f64::INFINITY);
    let out3 = filter.process_mono_outputs(f64::NEG_INFINITY);
    assert!(out1.morphed.is_finite());
    assert!(out2.morphed.is_finite());
    assert!(out3.morphed.is_finite());
    let tel = filter.telemetry();
    assert_eq!(tel.processed_frames, 3);
    assert_eq!(tel.sanitized_samples, 3);
    filter.reset_telemetry();
    let tel2 = filter.telemetry();
    assert_eq!(tel2.processed_frames, 0);
    assert_eq!(tel2.sanitized_samples, 0);
}

#[test]
fn bypass_and_presets_work() {
    let mut filter = build_filter(SemFilterParams {
        bypass: true,
        smoothing_ms: 0.0,
        ..SemFilterParams::default()
    });
    let (l, r) = filter.process_frame(0.42, -0.17);
    assert!(abs_f64(l - 0.42) < 1.0e-12);
    assert!(abs_f64(r + 0.17) < 1.0e-12);

    let presets = [
        SemPreset::ClassicLowpass,
        SemPreset::DeepNotch,
        SemPreset::CrispHighpass,
        SemPreset::BandpassSynth,
        SemPreset::MorphSweep,
        SemPreset::WarmResonant,
    ];
    for preset in presets {
        assert!(filter.apply_preset(preset).is_ok());
        assert!(filter.params().validate().is_ok());
    }
}
