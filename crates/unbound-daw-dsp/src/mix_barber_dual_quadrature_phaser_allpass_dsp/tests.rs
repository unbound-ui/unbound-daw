use super::{
    AllpassStageCount, BarberDualQuadraturePhaser, FeedbackLimiterMode, MixPolarity,
    ModulationWaveform, PhaserConfig, PhaserError, PhaserPreset, allpass_coeff_from_cutoff,
    allpass_stage_phase_rad, apply_feedback_limiter, evaluate_lfo, map_modulation_to_cutoff,
};

fn assert_ok<T, E: core::fmt::Display>(res: Result<T, E>) -> T {
    match res {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "预期成功但返回错误：{e}");
            loop {}
        }
    }
}

fn assert_err<T, E>(res: Result<T, E>) -> E {
    match res {
        Ok(_) => {
            assert!(false, "预期返回错误但执行成功");
            loop {}
        }
        Err(e) => e,
    }
}

#[test]
fn config_validation_rejects_invalid_values() {
    let err = assert_err(PhaserConfig::new(4000.0));
    assert!(matches!(err, PhaserError::InvalidSampleRate { .. }));
    assert!(format!("{err}").contains("采样率"));

    let mut cfg = assert_ok(PhaserConfig::new(48000.0));
    cfg.feedback = 0.99;
    let err_fb = assert_err(cfg.validate());
    assert!(matches!(err_fb, PhaserError::InvalidFeedback { .. }));
    assert!(format!("{err_fb}").contains("反馈增益"));

    cfg.feedback = 0.5;
    cfg.min_freq_hz = 2000.0;
    cfg.max_freq_hz = 500.0;
    let err_rng = assert_err(cfg.validate());
    assert!(matches!(err_rng, PhaserError::InvalidFreqRange { .. }));
    assert!(format!("{err_rng}").contains("扫频频率范围"));

    cfg.min_freq_hz = 180.0;
    cfg.max_freq_hz = 2800.0;
    cfg.mix = 1.2;
    let err_mix = assert_err(cfg.validate());
    assert!(matches!(err_mix, PhaserError::InvalidMix { .. }));
    assert!(format!("{err_mix}").contains("干湿比"));
}

#[test]
fn all_stage_counts_compile_and_process_finitely() {
    let counts = [
        AllpassStageCount::Stages2,
        AllpassStageCount::Stages4,
        AllpassStageCount::Stages6,
        AllpassStageCount::Stages8,
        AllpassStageCount::Stages12,
    ];
    for stage in counts {
        let mut cfg = assert_ok(PhaserConfig::new(48000.0));
        cfg.stages = stage;
        cfg.feedback = 0.6;
        let mut phaser = assert_ok(BarberDualQuadraturePhaser::new(cfg));
        let mut max_abs = 0.0_f64;
        for i in 0..512 {
            let x = if i == 0 {
                1.0
            } else {
                0.25 * ((i as f64) * 0.17).sin()
            };
            let (l, r) = assert_ok(phaser.process_stereo_frame(x, x));
            assert!(l.is_finite());
            assert!(r.is_finite());
            let m = l.abs().max(r.abs());
            if m > max_abs {
                max_abs = m;
            }
        }
        assert!(max_abs > 0.0);
        assert!(max_abs < 8.0);
        assert_eq!(phaser.telemetry().processed_frames, 512);
        assert_eq!(stage.max_theoretical_notches(), stage.as_usize() / 2);
    }
}

#[test]
fn quadrature_offset_decorrelates_left_and_right_channels() {
    let mut cfg = assert_ok(PhaserConfig::new(48000.0));
    cfg.stages = AllpassStageCount::Stages6;
    cfg.stereo_phase_offset_deg = 90.0;
    cfg.lfo_rate_hz = 1.5;
    cfg.depth = 0.9;
    cfg.feedback = 0.5;
    cfg.mix = 0.8;
    let mut phaser = assert_ok(BarberDualQuadraturePhaser::new(cfg));
    let mut diff_energy = 0.0_f64;
    for i in 0..1024 {
        let x = 0.4 * ((i as f64) * 0.09).sin();
        let (l, r) = assert_ok(phaser.process_stereo_frame(x, x));
        diff_energy += (l - r).abs();
    }
    assert!(diff_energy > 1.0);
    let tel = phaser.telemetry();
    let delta_phase = (tel.lfo_phase_right - tel.lfo_phase_left).rem_euclid(1.0);
    assert!((delta_phase - 0.25).abs() < 1.0e-9);
}

#[test]
fn feedback_limiters_bound_extreme_input() {
    let modes = [
        FeedbackLimiterMode::SoftTanh,
        FeedbackLimiterMode::CubicSoftClip,
        FeedbackLimiterMode::AlgebraicSigmoid,
    ];
    for mode in modes {
        let pos = apply_feedback_limiter(25.0, 1.0, mode);
        let neg = apply_feedback_limiter(-25.0, 1.0, mode);
        assert!(pos.is_finite());
        assert!(neg.is_finite());
        assert!(pos <= 1.0001);
        assert!(neg >= -1.0001);
        assert!(pos > 0.5);
        assert!(neg < -0.5);
    }
}

#[test]
fn high_feedback_remains_stable_with_damping() {
    let mut cfg = assert_ok(PhaserConfig::new(48000.0));
    cfg.stages = AllpassStageCount::Stages12;
    cfg.feedback = 0.97;
    cfg.feedback_limit = 0.85;
    cfg.damping_freq_hz = 2500.0;
    cfg.mix = 1.0;
    let mut phaser = assert_ok(BarberDualQuadraturePhaser::new(cfg));
    for i in 0..4096 {
        let x = if i < 64 { 0.8 } else { 0.0 };
        let (l, r) = assert_ok(phaser.process_stereo_frame(x, -x));
        assert!(l.is_finite());
        assert!(r.is_finite());
        assert!(l.abs() < 4.0);
        assert!(r.abs() < 4.0);
    }
    assert!(phaser.telemetry().peak_feedback <= 0.8501);
}

#[test]
fn presets_and_waveforms_are_valid() {
    let presets = [
        PhaserPreset::SubtleStereo2,
        PhaserPreset::Classic4Stage,
        PhaserPreset::DeepNotch6,
        PhaserPreset::Lush8Stage,
        PhaserPreset::BarberPoleUp12,
        PhaserPreset::BarberPoleDown12,
    ];
    for preset in presets {
        let mut phaser = assert_ok(BarberDualQuadraturePhaser::from_preset(preset, 44100.0));
        let (l, r) = assert_ok(phaser.process_stereo_frame(0.3, -0.3));
        assert!(l.is_finite());
        assert!(r.is_finite());
    }

    let up0 = evaluate_lfo(ModulationWaveform::BarberUp, 0.2);
    let up1 = evaluate_lfo(ModulationWaveform::BarberUp, 0.8);
    assert!(up1 > up0);
    let down0 = evaluate_lfo(ModulationWaveform::BarberDown, 0.2);
    let down1 = evaluate_lfo(ModulationWaveform::BarberDown, 0.8);
    assert!(down1 < down0);
    let tri_peak = evaluate_lfo(ModulationWaveform::Triangle, 0.5);
    assert!((tri_peak - 1.0).abs() < 1.0e-12);
    let fc = map_modulation_to_cutoff(0.5, 1.0, 200.0, 3200.0, 48000.0);
    assert!((fc - 800.0).abs() < 2.0);
}

#[test]
fn planar_and_interleaved_buffers_match_frame_processing() {
    let cfg = assert_ok(PhaserConfig::from_preset(
        PhaserPreset::Classic4Stage,
        48000.0,
    ));
    let mut p_frame = assert_ok(BarberDualQuadraturePhaser::new(cfg));
    let mut p_planar = assert_ok(BarberDualQuadraturePhaser::new(cfg));
    let mut p_inter = assert_ok(BarberDualQuadraturePhaser::new(cfg));

    let mut left = [0.1, -0.2, 0.35, -0.4, 0.25, 0.0, -0.15, 0.3];
    let mut right = [-0.1, 0.22, -0.3, 0.42, -0.2, 0.05, 0.12, -0.28];
    let mut inter = [
        0.1, -0.1, -0.2, 0.22, 0.35, -0.3, -0.4, 0.42, 0.25, -0.2, 0.0, 0.05, -0.15, 0.12, 0.3,
        -0.28,
    ];
    let mut ref_l = [0.0; 8];
    let mut ref_r = [0.0; 8];
    for i in 0..8 {
        let (l, r) = assert_ok(p_frame.process_stereo_frame(left[i], right[i]));
        ref_l[i] = l;
        ref_r[i] = r;
    }
    assert_ok(p_planar.process_stereo_planar(&mut left, &mut right));
    assert_ok(p_inter.process_stereo_interleaved(&mut inter));

    for i in 0..8 {
        assert!((left[i] - ref_l[i]).abs() < 1.0e-12);
        assert!((right[i] - ref_r[i]).abs() < 1.0e-12);
        assert!((inter[i * 2] - ref_l[i]).abs() < 1.0e-12);
        assert!((inter[i * 2 + 1] - ref_r[i]).abs() < 1.0e-12);
    }

    let mut short = [0.0; 3];
    let err_len = assert_err(p_planar.process_stereo_planar(&mut left, &mut short));
    assert!(matches!(err_len, PhaserError::InvalidBufferLength { .. }));
    assert!(format!("{err_len}").contains("缓冲区长度不一致"));
}

#[test]
fn non_finite_input_sanitized_or_rejected() {
    let mut cfg = assert_ok(PhaserConfig::new(48000.0));
    cfg.strict_input_check = false;
    let mut phaser = assert_ok(BarberDualQuadraturePhaser::new(cfg));
    let (l, r) = assert_ok(phaser.process_stereo_frame(f64::NAN, f64::INFINITY));
    assert!(l.is_finite());
    assert!(r.is_finite());
    assert_eq!(phaser.telemetry().sanitized_samples, 2);

    cfg.strict_input_check = true;
    assert_ok(phaser.set_config(cfg));
    let err = assert_err(phaser.process_mono_sample(f64::NEG_INFINITY));
    assert!(matches!(err, PhaserError::NonFiniteInput { .. }));
    assert!(format!("{err}").contains("非有限输入样本"));
}

#[test]
fn dry_wet_mix_and_frequency_response() {
    let mut cfg = assert_ok(PhaserConfig::new(48000.0));
    cfg.mix = 0.0;
    cfg.output_trim = 1.0;
    cfg.polarity = MixPolarity::InPhase;
    let mut phaser = assert_ok(BarberDualQuadraturePhaser::new(cfg));
    let (l, r) = assert_ok(phaser.process_stereo_frame(0.42, -0.31));
    assert!((l - 0.42).abs() < 1.0e-12);
    assert!((r + 0.31).abs() < 1.0e-12);

    let coeff = allpass_coeff_from_cutoff(1000.0, 48000.0);
    let phase_dc = allpass_stage_phase_rad(0.0, 48000.0, coeff);
    assert!(phase_dc.abs() < 1.0e-6);

    cfg.mix = 0.5;
    cfg.feedback = 0.0;
    assert_ok(phaser.set_config(cfg));
    let resp = phaser.current_response_at(1000.0, false);
    assert!(resp.magnitude_linear.is_finite());
    assert!(resp.magnitude_db.is_finite());
    assert!(resp.magnitude_linear <= 1.0001);
}

#[test]
fn reset_and_dynamic_setters_work() {
    let cfg = assert_ok(PhaserConfig::new(48000.0));
    let mut phaser = assert_ok(BarberDualQuadraturePhaser::new(cfg));
    assert_ok(phaser.set_lfo_rate_hz(1.2));
    assert_ok(phaser.set_feedback(-0.6));
    assert_ok(phaser.set_mix(0.7));
    assert_ok(phaser.set_depth(0.65));
    assert_ok(phaser.set_stereo_phase_offset_deg(-90.0));
    assert_ok(phaser.set_damping_freq_hz(3200.0));
    phaser.set_stages(AllpassStageCount::Stages8);
    assert_ok(phaser.process_stereo_frame(0.5, -0.5));
    assert_eq!(phaser.telemetry().processed_frames, 1);

    phaser.reset();
    assert_eq!(phaser.telemetry().processed_frames, 0);
    assert_eq!(phaser.telemetry().lfo_phase_left, 0.0);
    assert_eq!(phaser.telemetry().peak_left, 0.0);

    let err = assert_err(phaser.set_lfo_rate_hz(50.0));
    assert!(matches!(err, PhaserError::InvalidLfoRate { .. }));
    assert!(format!("{err}").contains("低频振荡器速率"));
}
