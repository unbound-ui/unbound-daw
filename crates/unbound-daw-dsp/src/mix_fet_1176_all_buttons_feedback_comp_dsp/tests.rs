use super::*;

fn sine_sample(freq_hz: f64, sr_hz: f64, idx: usize, amp: f64) -> f64 {
    amp * f64_sin(TAU * freq_hz * idx as f64 / sr_hz)
}

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    f64_abs(a - b) <= tol
}

#[test]
fn pure_math_exp_ln_sqrt_trig_accuracy() {
    assert!(approx_eq(f64_sqrt(2.0), core::f64::consts::SQRT_2, 1.0e-12));
    assert!(approx_eq(f64_sqrt(0.0), 0.0, 1.0e-15));
    assert!(approx_eq(f64_sqrt(-4.0), 0.0, 1.0e-15));

    assert!(approx_eq(f64_exp(0.0), 1.0, 1.0e-12));
    assert!(approx_eq(f64_exp(1.0), core::f64::consts::E, 1.0e-7));
    assert!(approx_eq(
        f64_exp(-2.0),
        1.0 / (core::f64::consts::E * core::f64::consts::E),
        1.0e-7
    ));

    assert!(approx_eq(f64_ln(1.0), 0.0, 1.0e-12));
    assert!(approx_eq(f64_ln(core::f64::consts::E), 1.0, 1.0e-10));
    assert!(approx_eq(f64_log10(1000.0), 3.0, 1.0e-9));
    assert!(approx_eq(f64_pow10(2.0), 100.0, 1.0e-5));
    assert!(approx_eq(f64_powf(4.0, 0.5), 2.0, 1.0e-7));

    assert!(approx_eq(f64_sin(0.0), 0.0, 1.0e-12));
    assert!(approx_eq(f64_sin(0.5 * PI), 1.0, 1.0e-10));
    assert!(approx_eq(f64_cos(0.0), 1.0, 1.0e-10));
    assert!(approx_eq(f64_cos(PI), -1.0, 1.0e-10));
    assert!(approx_eq(f64_tanh(0.0), 0.0, 1.0e-12));
    assert!(approx_eq(f64_tanh(20.0), 1.0, 1.0e-12));
    assert!(approx_eq(f64_tanh(-20.0), -1.0, 1.0e-12));
}

#[test]
fn db_linear_roundtrip_and_helpers() {
    let levels = [-36.0, -18.0, -6.0, 0.0, 6.0, 12.0, 24.0];
    for &db in levels.iter() {
        let lin = db_to_lin(db);
        let back = lin_to_db(lin);
        assert!(approx_eq(db, back, 1.0e-5));
    }
    assert!(approx_eq(f64_sign(-3.0), -1.0, 1.0e-12));
    assert!(approx_eq(f64_sign(0.0), 0.0, 1.0e-12));
    assert!(approx_eq(f64_sign(5.0), 1.0, 1.0e-12));
    assert!(approx_eq(sanitize_f64(f64::NAN), 0.0, 1.0e-12));
    assert!(approx_eq(sanitize_f32(f32::INFINITY) as f64, 0.0, 1.0e-12));
}

#[test]
fn config_validation_rejects_invalid_ranges_with_chinese_messages() {
    let base = Fet1176Config::default();
    assert!(base.validate().is_ok());

    let mut bad = base;
    bad.sample_rate_hz = 1000.0;
    let err = bad.validate().err();
    assert_eq!(err, Some(Fet1176Error::InvalidSampleRate));
    assert!(Fet1176Error::InvalidSampleRate.message().contains("采样率"));

    let mut bad = base;
    bad.input_gain_db = 99.0;
    assert_eq!(bad.validate().err(), Some(Fet1176Error::InvalidInputGain));
    assert!(
        Fet1176Error::InvalidInputGain
            .message()
            .contains("输入增益")
    );

    let mut bad = base;
    bad.output_gain_db = -99.0;
    assert_eq!(bad.validate().err(), Some(Fet1176Error::InvalidOutputGain));
    assert!(
        Fet1176Error::InvalidOutputGain
            .message()
            .contains("输出增益")
    );

    let mut bad = base;
    bad.attack_us = 5.0;
    assert_eq!(bad.validate().err(), Some(Fet1176Error::InvalidAttackUs));
    assert!(Fet1176Error::InvalidAttackUs.message().contains("启动时间"));

    let mut bad = base;
    bad.release_ms = 2000.0;
    assert_eq!(bad.validate().err(), Some(Fet1176Error::InvalidReleaseMs));
    assert!(
        Fet1176Error::InvalidReleaseMs
            .message()
            .contains("释放时间")
    );

    let mut bad = base;
    bad.mix = 1.5;
    assert_eq!(bad.validate().err(), Some(Fet1176Error::InvalidMix));
    assert!(Fet1176Error::InvalidMix.message().contains("干湿比"));

    let mut bad = base;
    bad.sidechain_hpf_hz = 900.0;
    assert_eq!(
        bad.validate().err(),
        Some(Fet1176Error::InvalidSidechainHpfHz)
    );
    assert!(
        Fet1176Error::InvalidSidechainHpfHz
            .message()
            .contains("侧链高通")
    );

    let mut bad = base;
    bad.bias_trim = 2.0;
    assert_eq!(bad.validate().err(), Some(Fet1176Error::InvalidBiasTrim));
    assert!(Fet1176Error::InvalidBiasTrim.message().contains("偏置微调"));

    let mut bad = base;
    bad.transformer_drive = -0.1;
    assert_eq!(
        bad.validate().err(),
        Some(Fet1176Error::InvalidTransformerDrive)
    );
    assert!(
        Fet1176Error::InvalidTransformerDrive
            .message()
            .contains("变压器驱动")
    );

    let mut bad = base;
    bad.calibration_db = 3.0;
    assert_eq!(
        bad.validate().err(),
        Some(Fet1176Error::InvalidCalibrationDb)
    );
    assert!(
        Fet1176Error::InvalidCalibrationDb
            .message()
            .contains("校准")
    );

    let mut bad = base;
    bad.stereo_link = -0.2;
    assert_eq!(bad.validate().err(), Some(Fet1176Error::InvalidStereoLink));
    assert!(
        Fet1176Error::InvalidStereoLink
            .message()
            .contains("立体声耦合")
    );
}

#[test]
fn ratio_mode_button_mask_and_metadata() {
    assert_eq!(RatioMode::from_button_mask(0b0001), RatioMode::Ratio4To1);
    assert_eq!(RatioMode::from_button_mask(0b0010), RatioMode::Ratio8To1);
    assert_eq!(RatioMode::from_button_mask(0b0100), RatioMode::Ratio12To1);
    assert_eq!(RatioMode::from_button_mask(0b1000), RatioMode::Ratio20To1);
    assert_eq!(RatioMode::from_button_mask(0b1111), RatioMode::AllButtons);
    assert_eq!(RatioMode::from_button_mask(0b0110), RatioMode::AllButtons);

    assert_eq!(RatioMode::Ratio4To1.button_mask(), 0b0001);
    assert_eq!(RatioMode::AllButtons.button_mask(), 0b1111);
    assert!(RatioMode::AllButtons.all_buttons_active());
    assert!(!RatioMode::Ratio20To1.all_buttons_active());
    assert!(RatioMode::AllButtons.ratio_value() > RatioMode::Ratio20To1.ratio_value());
    assert!(RatioMode::AllButtons.harmonic_boost() > RatioMode::Ratio20To1.harmonic_boost());
    assert!(RatioMode::Ratio4To1.label_zh().contains("4:1"));
    assert!(RevisionModel::RevABlueStripe.label_zh().contains("蓝条纹"));
}

#[test]
fn bias_curve_monotonic_and_all_buttons_deeper_compression() {
    let modes = [
        RatioMode::Ratio4To1,
        RatioMode::Ratio8To1,
        RatioMode::Ratio12To1,
        RatioMode::Ratio20To1,
        RatioMode::AllButtons,
    ];
    let mut prev_gr_at_0db = -1.0;
    for &mode in modes.iter() {
        let cfg = Fet1176Config::default().with_ratio(mode);
        let mut curve = [BiasCurvePoint {
            input_db: 0.0,
            output_db: 0.0,
            gain_reduction_db: 0.0,
            fet_control_v: 0.0,
            normalized_conductance: 0.0,
            harmonic_drive: 0.0,
        }; 17];
        assert!(evaluate_static_transfer_curve(&cfg, -48.0, 0.0, &mut curve).is_ok());
        let mut prev_gr = -1.0;
        for pt in curve.iter() {
            assert!(pt.gain_reduction_db >= prev_gr - 1.0e-9);
            assert!(pt.fet_control_v >= 0.0 && pt.fet_control_v <= 1.35);
            prev_gr = pt.gain_reduction_db;
        }
        let gr_0db = curve[16].gain_reduction_db;
        assert!(gr_0db > prev_gr_at_0db);
        prev_gr_at_0db = gr_0db;
    }

    let eff_4 = effective_ratio_between(
        &Fet1176Config::default().with_ratio(RatioMode::Ratio4To1),
        -10.0,
        0.0,
    );
    let eff_20 = effective_ratio_between(
        &Fet1176Config::default().with_ratio(RatioMode::Ratio20To1),
        -10.0,
        0.0,
    );
    assert!(eff_4.is_ok() && eff_20.is_ok());
    if let (Ok(r4), Ok(r20)) = (eff_4, eff_20) {
        assert!(r4 > 3.2 && r4 < 4.8);
        assert!(r20 > 14.0 && r20 < 26.0);
    }
}

#[test]
fn ultra_fast_microsecond_attack_tracks_knob() {
    let fast_cfg = Fet1176Config::default()
        .with_input_gain_db(18.0)
        .with_attack_us(20.0)
        .with_release_ms(200.0)
        .with_ratio(RatioMode::Ratio20To1);
    let slow_cfg = fast_cfg.with_attack_us(800.0);

    let fast_us = measure_attack_time_us(&fast_cfg, 0.7, 2_048);
    let slow_us = measure_attack_time_us(&slow_cfg, 0.7, 4_096);
    assert!(fast_us.is_ok() && slow_us.is_ok());
    if let (Ok(t_fast), Ok(t_slow)) = (fast_us, slow_us) {
        assert!(t_fast > 0.0 && t_fast < 1_000.0);
        assert!(t_slow > t_fast);
    }
}

#[test]
fn release_time_tracks_setting_and_recovers() {
    let short_cfg = Fet1176Config::default()
        .with_input_gain_db(16.0)
        .with_attack_us(80.0)
        .with_release_ms(50.0)
        .with_ratio(RatioMode::Ratio8To1);
    let long_cfg = short_cfg.with_release_ms(800.0);

    let short_ms = measure_release_time_ms(&short_cfg, 0.6, 2_400, 48_000);
    let long_ms = measure_release_time_ms(&long_cfg, 0.6, 2_400, 96_000);
    assert!(short_ms.is_ok() && long_ms.is_ok());
    if let (Ok(r_short), Ok(r_long)) = (short_ms, long_ms) {
        assert!(r_short > 5.0);
        assert!(r_long > r_short);
    }
}

#[test]
fn feedback_feedforward_and_hybrid_topologies_differ_and_stay_stable() {
    let sr = 48_000.0;
    let mut base = Fet1176Config::default_for_sample_rate(sr)
        .with_input_gain_db(18.0)
        .with_ratio(RatioMode::Ratio12To1)
        .with_attack_us(120.0)
        .with_release_ms(160.0);
    base.oversampling = OversampleFactor::X1;

    let mut fb_cfg = base;
    fb_cfg.topology = DetectorTopology::Feedback;
    let mut ff_cfg = base;
    ff_cfg.topology = DetectorTopology::Feedforward;
    let mut hy_cfg = base;
    hy_cfg.topology = DetectorTopology::Hybrid;

    let fb = Fet1176Channel::new(fb_cfg);
    let ff = Fet1176Channel::new(ff_cfg);
    let hy = Fet1176Channel::new(hy_cfg);
    assert!(fb.is_ok() && ff.is_ok() && hy.is_ok());
    if let (Ok(mut c_fb), Ok(mut c_ff), Ok(mut c_hy)) = (fb, ff, hy) {
        let mut i = 0;
        while i < 2_000 {
            let x = sine_sample(1_000.0, sr, i, 0.65);
            assert!(c_fb.process_sample(x).is_ok());
            assert!(c_ff.process_sample(x).is_ok());
            assert!(c_hy.process_sample(x).is_ok());
            i += 1;
        }
        let gr_fb = c_fb.telemetry().gain_reduction_db;
        let gr_ff = c_ff.telemetry().gain_reduction_db;
        let gr_hy = c_hy.telemetry().gain_reduction_db;
        assert!(gr_fb > 1.0 && gr_ff > gr_fb);
        assert!(gr_hy >= gr_fb && gr_hy <= gr_ff);
        assert!(c_fb.telemetry().solver_iterations_avg >= 1.0);
        assert!(approx_eq(
            c_ff.telemetry().solver_iterations_avg,
            1.0,
            1.0e-6
        ));
    }
}

#[test]
fn output_stage_and_revision_harmonic_coloration() {
    let mut rev_a_cfg = Fet1176Config::default()
        .with_revision(RevisionModel::RevABlueStripe)
        .with_ratio(RatioMode::AllButtons)
        .with_input_gain_db(18.0);
    rev_a_cfg.transformer_drive = 1.6;
    rev_a_cfg.oversampling = OversampleFactor::X2;

    let mut rev_g_cfg = rev_a_cfg
        .with_revision(RevisionModel::RevGLn)
        .with_ratio(RatioMode::Ratio4To1);
    rev_g_cfg.transformer_drive = 0.2;

    let mut clean_cfg = rev_g_cfg;
    clean_cfg.harmonic_stage_enabled = false;

    let prof_a = estimate_harmonic_profile_sine(&rev_a_cfg, 1_000.0, 0.4, 2_048, 4_096);
    let prof_g = estimate_harmonic_profile_sine(&rev_g_cfg, 1_000.0, 0.4, 2_048, 4_096);
    let prof_c = estimate_harmonic_profile_sine(&clean_cfg, 1_000.0, 0.4, 2_048, 4_096);
    assert!(prof_a.is_ok() && prof_g.is_ok() && prof_c.is_ok());
    if let (Ok(pa), Ok(pg), Ok(pc)) = (prof_a, prof_g, prof_c) {
        assert!(pa.thd_pct > pg.thd_pct);
        assert!(pg.thd_pct >= pc.thd_pct * 0.5);
        assert!(pa.thd_pct > 0.5);
    }
}

#[test]
fn sidechain_hpf_reduces_low_frequency_pumping() {
    let sr = 48_000.0;
    let mut no_hpf = Fet1176Config::default_for_sample_rate(sr)
        .with_input_gain_db(18.0)
        .with_ratio(RatioMode::Ratio8To1);
    no_hpf.sidechain_hpf_hz = 0.0;

    let mut with_hpf = no_hpf;
    with_hpf.sidechain_hpf_hz = 320.0;

    if let (Ok(mut c0), Ok(mut c1)) = (Fet1176Channel::new(no_hpf), Fet1176Channel::new(with_hpf)) {
        let mut i = 0;
        while i < 4_000 {
            let x = sine_sample(55.0, sr, i, 0.65);
            let _ = c0.process_sample(x);
            let _ = c1.process_sample(x);
            i += 1;
        }
        assert!(c1.telemetry().gain_reduction_db < c0.telemetry().gain_reduction_db);
    }
}

#[test]
fn oversampling_latency_and_silence_stability() {
    let mut cfg = Fet1176Config::default();
    cfg.oversampling = OversampleFactor::X1;
    assert_eq!(cfg.oversampling.latency_samples(), 0);
    if let Ok(mut ch) = Fet1176Channel::new(cfg) {
        assert_eq!(ch.latency_samples(), 0);
        let mut buf = [0.0_f64; 128];
        assert!(ch.process_block(&mut buf).is_ok());
        for &s in buf.iter() {
            assert!(approx_eq(s, 0.0, 1.0e-12));
        }
    }

    cfg.oversampling = OversampleFactor::X2;
    assert_eq!(cfg.oversampling.latency_samples(), HALF_BAND_CENTER);
    cfg.oversampling = OversampleFactor::X4;
    assert_eq!(cfg.oversampling.latency_samples(), HALF_BAND_CENTER * 2);
}

#[test]
fn bypass_and_parallel_mix_behavior() {
    let mut cfg = Fet1176Config::default()
        .with_input_gain_db(24.0)
        .with_ratio(RatioMode::AllButtons);
    cfg.bypass = true;

    if let Ok(mut ch) = Fet1176Channel::new(cfg) {
        let out = ch.process_sample(0.42);
        assert!(out.is_ok());
        if let Ok(v) = out {
            assert!(approx_eq(v, 0.42, 1.0e-12));
        }
    }

    cfg.bypass = false;
    cfg.mix = 0.0;
    if let Ok(mut ch) = Fet1176Channel::new(cfg) {
        let out = ch.process_sample(0.42);
        assert!(out.is_ok());
        if let Ok(v) = out {
            assert!(approx_eq(v, 0.42, 1.0e-12));
        }
    }
}

#[test]
fn stereo_link_and_mid_side_processing() {
    let sr = 48_000.0;
    let mut cfg = Fet1176Config::default_for_sample_rate(sr)
        .with_input_gain_db(18.0)
        .with_ratio(RatioMode::Ratio8To1);
    cfg.stereo_link = 1.0;

    if let Ok(mut st) = Fet1176StereoProcessor::new(cfg) {
        let mut left = [0.0_f64; 256];
        let mut right = [0.0_f64; 256];
        let mut i = 0;
        while i < 256 {
            left[i] = sine_sample(1_000.0, sr, i, 0.7);
            right[i] = sine_sample(1_000.0, sr, i, 0.05);
            i += 1;
        }
        assert!(st.process_block_stereo(&mut left, &mut right).is_ok());
        let gr_l = st.telemetry_left().gain_reduction_db;
        let gr_r = st.telemetry_right().gain_reduction_db;
        assert!(gr_l > 2.0);
        assert!(approx_eq(gr_l, gr_r, 0.5));

        st.reset();
        let mut m_l = [0.0_f64; 128];
        let mut m_r = [0.0_f64; 128];
        let mut j = 0;
        while j < 128 {
            m_l[j] = sine_sample(500.0, sr, j, 0.5);
            m_r[j] = sine_sample(500.0, sr, j, 0.5);
            j += 1;
        }
        assert!(st.process_block_mid_side(&mut m_l, &mut m_r).is_ok());
        for j in 0..128 {
            assert!(approx_eq(m_l[j], m_r[j], 1.0e-5));
        }
    }
}

#[test]
fn presets_validate_and_apply_cleanly() {
    let count = Fet1176Preset::count();
    assert_eq!(count, 8);
    let mut i = 0;
    while i < count {
        let preset = Fet1176Preset::from_index(i);
        assert!(preset.is_ok());
        if let Ok(p) = preset {
            assert!(!p.label_zh().is_empty());
            let cfg = p.to_config(48_000.0);
            assert!(cfg.validate().is_ok());
            assert!(Fet1176Channel::from_preset(p, 48_000.0).is_ok());
            assert!(Fet1176StereoProcessor::from_preset(p, 48_000.0).is_ok());
        }
        i += 1;
    }
    assert_eq!(
        Fet1176Preset::from_index(count).err(),
        Some(Fet1176Error::InvalidPresetIndex)
    );
}

#[test]
fn dc_blocker_and_nan_inf_buffer_guards() {
    let mut cfg = Fet1176Config::default()
        .with_input_gain_db(16.0)
        .with_ratio(RatioMode::AllButtons);
    cfg.oversampling = OversampleFactor::X1;
    if let Ok(mut ch) = Fet1176Channel::new(cfg) {
        assert_eq!(
            ch.process_sample(f64::NAN).err(),
            Some(Fet1176Error::InvalidParameterValue)
        );
        assert_eq!(
            ch.process_sample(f64::INFINITY).err(),
            Some(Fet1176Error::InvalidParameterValue)
        );
        let mut empty: [f64; 0] = [];
        assert_eq!(
            ch.process_block(&mut empty).err(),
            Some(Fet1176Error::InvalidInputBuffer)
        );

        let mut i = 0;
        while i < 8_000 {
            let _ = ch.process_sample(0.45);
            i += 1;
        }
        assert!(f64_abs(ch.telemetry().dc_offset_estimate) < 0.05);
    }

    if let Ok(mut st) = Fet1176StereoProcessor::new(cfg) {
        let mut a = [0.1_f64; 8];
        let mut b = [0.1_f64; 4];
        assert_eq!(
            st.process_block_stereo(&mut a, &mut b).err(),
            Some(Fet1176Error::InvalidInputBuffer)
        );
        assert_eq!(
            st.process_block_mid_side(&mut a, &mut b).err(),
            Some(Fet1176Error::InvalidInputBuffer)
        );
    }
}

#[test]
fn f32_block_processing_and_crest_factor_reduction() {
    let sr = 48_000.0;
    let cfg = Fet1176Config::default_for_sample_rate(sr)
        .with_input_gain_db(18.0)
        .with_attack_us(40.0)
        .with_release_ms(120.0)
        .with_ratio(RatioMode::Ratio20To1);

    if let Ok(mut ch) = Fet1176Channel::new(cfg) {
        let mut dry = [0.0_f64; 1_024];
        let mut wet = [0.0_f64; 1_024];
        let mut f32_buf = [0.0_f32; 128];
        let mut i = 0;
        while i < dry.len() {
            let env = if (i % 128) < 16 { 0.85 } else { 0.12 };
            let s = sine_sample(880.0, sr, i, env);
            dry[i] = s;
            wet[i] = s;
            if i < f32_buf.len() {
                f32_buf[i] = s as f32;
            }
            i += 1;
        }
        assert!(ch.process_block(&mut wet).is_ok());
        assert!(ch.process_block_f32(&mut f32_buf).is_ok());

        let cf_dry = compute_crest_factor_db(&dry);
        let cf_wet = compute_crest_factor_db(&wet);
        assert!(cf_dry.is_ok() && cf_wet.is_ok());
        if let (Ok(d), Ok(w)) = (cf_dry, cf_wet) {
            assert!(w < d);
        }
        let tel = ch.telemetry();
        assert!(tel.max_gain_reduction_db > 3.0);
        assert!(tel.processed_samples >= 1_024);
        ch.reset_meters();
        assert_eq!(ch.telemetry().processed_samples, 0);
    }
}

#[test]
fn meter_modes_and_auto_makeup_update_telemetry() {
    let mut cfg = Fet1176Config::default()
        .with_input_gain_db(18.0)
        .with_ratio(RatioMode::AllButtons);
    cfg.auto_makeup = true;
    cfg.meter_mode = MeterMode::Plus4Vu;
    assert!(cfg.estimated_makeup_db() > 5.0);

    if let Ok(mut ch) = Fet1176Channel::new(cfg) {
        let mut i = 0;
        while i < 2_000 {
            let _ = ch.process_sample(sine_sample(1_000.0, 48_000.0, i, 0.4));
            i += 1;
        }
        let tel = ch.telemetry();
        assert!(tel.all_buttons_sag > 0.01);
        assert!(tel.fet_control_voltage > 0.1);
        assert!(f64_is_finite(tel.vu_reading_db));
    }
}
