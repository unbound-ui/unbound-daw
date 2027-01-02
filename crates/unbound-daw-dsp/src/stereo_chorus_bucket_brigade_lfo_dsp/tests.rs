use super::{
    BbdChorusConfig, BbdChorusError, BbdStageModel, LfoWaveform, QuadraturePhaseMode,
    StereoBbdChorusProcessor, StereoFrame, evaluate_cubic_hermite, evaluate_lfo_sample,
    max_delay_ms_for_sample_rate,
};

fn build_processor(config: BbdChorusConfig) -> StereoBbdChorusProcessor {
    match StereoBbdChorusProcessor::new(config) {
        Ok(proc_inst) => proc_inst,
        Err(err) => {
            assert!(false, "初始化处理器失败：{}", err.message());
            loop {}
        }
    }
}

fn step_frame(proc_inst: &mut StereoBbdChorusProcessor, left: f64, right: f64) -> StereoFrame {
    match proc_inst.process_frame(left, right) {
        Ok(frame) => frame,
        Err(err) => {
            assert!(false, "单帧处理失败：{}", err.message());
            StereoFrame::silence()
        }
    }
}

fn sine_wave(index: usize, freq_hz: f64, sample_rate_hz: f64) -> f64 {
    let phase = ((index as f64) * freq_hz / sample_rate_hz) % 1.0;
    evaluate_lfo_sample(phase, LfoWaveform::Sine)
}

fn rms_energy(samples: &[f64]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut sum = 0.0;
    let mut idx = 0;
    while idx < samples.len() {
        sum += samples[idx] * samples[idx];
        idx += 1;
    }
    let mean = sum / (samples.len() as f64);
    if mean <= 0.0 {
        return 0.0;
    }
    let mut guess = mean;
    let mut iter = 0;
    while iter < 16 {
        guess = 0.5 * (guess + mean / guess);
        iter += 1;
    }
    guess
}

#[test]
fn presets_validate_across_standard_sample_rates() {
    let rates = [8000.0, 44100.0, 48000.0, 96000.0, 192000.0];
    let mut idx = 0;
    while idx < rates.len() {
        let sr = rates[idx];
        let juno = BbdChorusConfig::vintage_juno_60(sr);
        let dim = BbdChorusConfig::dimension_quadrature(sr);
        let ens = BbdChorusConfig::deep_mn3005_ensemble(sr);
        assert_eq!(juno.validate(), Ok(()));
        assert_eq!(dim.validate(), Ok(()));
        assert_eq!(ens.validate(), Ok(()));
        idx += 1;
    }
}

#[test]
fn config_validation_rejects_all_out_of_range_parameters_with_chinese_messages() {
    let base = BbdChorusConfig::vintage_juno_60(48000.0);

    let mut bad_sr = base;
    bad_sr.sample_rate_hz = 4000.0;
    assert_eq!(bad_sr.validate(), Err(BbdChorusError::InvalidSampleRate));
    assert!(
        BbdChorusError::InvalidSampleRate
            .message()
            .contains("采样率")
    );

    let mut bad_delay = base;
    bad_delay.base_delay_ms = 0.1;
    assert_eq!(
        bad_delay.validate(),
        Err(BbdChorusError::InvalidBaseDelayMs)
    );
    assert!(
        BbdChorusError::InvalidBaseDelayMs
            .message()
            .contains("基础延迟")
    );

    let mut bad_depth = base;
    bad_depth.mod_depth_ms = 20.0;
    assert_eq!(bad_depth.validate(), Err(BbdChorusError::InvalidModDepthMs));
    assert!(
        BbdChorusError::InvalidModDepthMs
            .message()
            .contains("调制深度")
    );

    let mut bad_span = base;
    bad_span.base_delay_ms = 2.0;
    bad_span.mod_depth_ms = 2.0;
    assert_eq!(bad_span.validate(), Err(BbdChorusError::InvalidDelaySpan));
    assert!(
        BbdChorusError::InvalidDelaySpan
            .message()
            .contains("延迟总跨度")
    );

    let mut bad_lfo = base;
    bad_lfo.lfo_rate_hz = 25.0;
    assert_eq!(bad_lfo.validate(), Err(BbdChorusError::InvalidLfoRateHz));
    assert!(
        BbdChorusError::InvalidLfoRateHz
            .message()
            .contains("低频振荡器")
    );

    let mut bad_fb = base;
    bad_fb.feedback = 0.7;
    bad_fb.cross_feedback = -0.3;
    assert_eq!(bad_fb.validate(), Err(BbdChorusError::InvalidFeedback));
    assert!(
        BbdChorusError::InvalidFeedback
            .message()
            .contains("反馈系数")
    );

    let mut bad_fc = base;
    bad_fc.reconstruct_cutoff_hz = 24000.0;
    assert_eq!(bad_fc.validate(), Err(BbdChorusError::InvalidCutoffHz));
    assert!(
        BbdChorusError::InvalidCutoffHz
            .message()
            .contains("截止频率")
    );

    let mut bad_pre = base;
    bad_pre.pre_emphasis_db = 15.0;
    assert_eq!(
        bad_pre.validate(),
        Err(BbdChorusError::InvalidPreEmphasisDb)
    );
    assert!(
        BbdChorusError::InvalidPreEmphasisDb
            .message()
            .contains("预加重")
    );

    let mut bad_drive = base;
    bad_drive.saturation_drive = 0.05;
    assert_eq!(bad_drive.validate(), Err(BbdChorusError::InvalidDrive));
    assert!(BbdChorusError::InvalidDrive.message().contains("软饱和"));

    let mut bad_width = base;
    bad_width.stereo_width = 2.5;
    assert_eq!(
        bad_width.validate(),
        Err(BbdChorusError::InvalidStereoWidth)
    );
    assert!(
        BbdChorusError::InvalidStereoWidth
            .message()
            .contains("立体声宽度")
    );

    let mut bad_mix = base;
    bad_mix.wet_mix = -0.1;
    assert_eq!(bad_mix.validate(), Err(BbdChorusError::InvalidWetMix));
    assert!(BbdChorusError::InvalidWetMix.message().contains("干湿混合"));

    let mut bad_trim = base;
    bad_trim.output_trim_db = 18.0;
    assert_eq!(
        bad_trim.validate(),
        Err(BbdChorusError::InvalidOutputTrimDb)
    );
    assert!(
        BbdChorusError::InvalidOutputTrimDb
            .message()
            .contains("输出微调")
    );

    let mut bad_clk = base;
    bad_clk.bbd_clock_ratio = 0.1;
    assert_eq!(
        bad_clk.validate(),
        Err(BbdChorusError::InvalidBbdClockRatio)
    );
    assert!(
        BbdChorusError::InvalidBbdClockRatio
            .message()
            .contains("斗链时钟")
    );

    let mut bad_comp = base;
    bad_comp.compander_amount = 1.2;
    assert_eq!(
        bad_comp.validate(),
        Err(BbdChorusError::InvalidCompanderAmount)
    );
    assert!(
        BbdChorusError::InvalidCompanderAmount
            .message()
            .contains("压扩器")
    );
}

#[test]
fn cubic_hermite_interpolator_matches_exact_polynomial_and_endpoints() {
    let f = |x: f64| 0.25 * x * x * x - 0.5 * x * x + 1.2 * x - 0.7;
    let ym1 = f(-1.0);
    let y0 = f(0.0);
    let y1 = f(1.0);
    let y2 = f(2.0);

    let at_zero = evaluate_cubic_hermite(ym1, y0, y1, y2, 0.0);
    let at_one = evaluate_cubic_hermite(ym1, y0, y1, y2, 1.0);
    assert!((at_zero - y0).abs() < 1.0e-12);
    assert!((at_one - y1).abs() < 1.0e-12);

    let quad = |x: f64| 0.4 * x * x - 0.3 * x + 0.8;
    let mid = evaluate_cubic_hermite(quad(-1.0), quad(0.0), quad(1.0), quad(2.0), 0.37);
    assert!((mid - quad(0.37)).abs() < 1.0e-11);
}

#[test]
fn lfo_waveforms_respect_bounds_and_symmetry() {
    let mut step = 0;
    while step < 400 {
        let phase = (step as f64) / 400.0;
        let s = evaluate_lfo_sample(phase, LfoWaveform::Sine);
        let t = evaluate_lfo_sample(phase, LfoWaveform::Triangle);
        let b = evaluate_lfo_sample(phase, LfoWaveform::BlendedSineTriangle);
        assert!(s >= -1.000001 && s <= 1.000001);
        assert!(t >= -1.000001 && t <= 1.000001);
        assert!(b >= -1.000001 && b <= 1.000001);
        step += 1;
    }

    assert!(evaluate_lfo_sample(0.0, LfoWaveform::Sine).abs() < 1.0e-10);
    assert!((evaluate_lfo_sample(0.25, LfoWaveform::Sine) - 1.0).abs() < 1.0e-10);
    assert!((evaluate_lfo_sample(0.75, LfoWaveform::Sine) + 1.0).abs() < 1.0e-10);
    assert!(evaluate_lfo_sample(0.0, LfoWaveform::Triangle).abs() < 1.0e-10);
    assert!((evaluate_lfo_sample(0.25, LfoWaveform::Triangle) - 1.0).abs() < 1.0e-10);
    assert!((evaluate_lfo_sample(0.75, LfoWaveform::Triangle) + 1.0).abs() < 1.0e-10);
}

#[test]
fn quadrature_90_and_inverted_180_produce_distinct_lr_delay_trajectories() {
    let mut cfg90 = BbdChorusConfig::dimension_quadrature(48000.0);
    cfg90.lfo_rate_hz = 2.0;
    cfg90.waveform = LfoWaveform::Sine;
    cfg90.phase_mode = QuadraturePhaseMode::Quadrature90;
    let mut proc90 = build_processor(cfg90);

    let mut idx = 0;
    let mut max_quad_diff = 0.0_f64;
    while idx < 12000 {
        let _ = step_frame(&mut proc90, 0.0, 0.0);
        let snap = proc90.snapshot();
        let diff = (snap.left_delay_ms - snap.right_delay_ms).abs();
        if diff > max_quad_diff {
            max_quad_diff = diff;
        }
        idx += 1;
    }
    assert!(max_quad_diff > cfg90.mod_depth_ms * 1.2);

    let mut cfg180 = cfg90;
    cfg180.phase_mode = QuadraturePhaseMode::Inverted180;
    let mut proc180 = build_processor(cfg180);
    let mut j = 0;
    while j < 4000 {
        let _ = step_frame(&mut proc180, 0.0, 0.0);
        let snap = proc180.snapshot();
        assert!((snap.left_mod_value + snap.right_mod_value).abs() < 1.0e-9);
        j += 1;
    }
}

#[test]
fn dry_only_mix_passes_input_transparently() {
    let mut cfg = BbdChorusConfig::vintage_juno_60(48000.0);
    cfg.wet_mix = 0.0;
    cfg.output_trim_db = 0.0;
    let mut proc_inst = build_processor(cfg);

    let mut idx = 0;
    while idx < 256 {
        let x_l = sine_wave(idx, 440.0, 48000.0) * 0.6;
        let x_r = sine_wave(idx, 660.0, 48000.0) * 0.4;
        let out = step_frame(&mut proc_inst, x_l, x_r);
        assert!((out.left - x_l).abs() < 1.0e-12);
        assert!((out.right - x_r).abs() < 1.0e-12);
        idx += 1;
    }
}

#[test]
fn stereo_width_zero_collapses_wet_signal_to_mono() {
    let mut cfg = BbdChorusConfig::dimension_quadrature(48000.0);
    cfg.wet_mix = 1.0;
    cfg.stereo_width = 0.0;
    let mut proc_inst = build_processor(cfg);

    let mut idx = 0;
    while idx < 2048 {
        let sig = sine_wave(idx, 330.0, 48000.0) * 0.5;
        let out = step_frame(&mut proc_inst, sig, sig);
        assert!((out.left - out.right).abs() < 1.0e-12);
        idx += 1;
    }
}

#[test]
fn stereo_width_expands_lr_decorrelation_on_mono_input() {
    let mut cfg = BbdChorusConfig::dimension_quadrature(48000.0);
    cfg.wet_mix = 1.0;
    cfg.stereo_width = 1.6;
    cfg.lfo_rate_hz = 1.8;
    let mut proc_inst = build_processor(cfg);

    let mut diff_energy = 0.0;
    let mut idx = 0;
    while idx < 4096 {
        let sig = sine_wave(idx, 440.0, 48000.0) * 0.5;
        let out = step_frame(&mut proc_inst, sig, sig);
        if idx >= 1024 {
            let d = out.left - out.right;
            diff_energy += d * d;
        }
        idx += 1;
    }
    assert!(diff_energy > 5.0);
}

#[test]
fn anti_aliasing_and_reconstruction_filters_attenuate_high_frequencies() {
    let sr = 48000.0;
    let mut cfg = BbdChorusConfig::vintage_juno_60(sr);
    cfg.wet_mix = 1.0;
    cfg.mod_depth_ms = 0.0;
    cfg.feedback = 0.0;
    cfg.cross_feedback = 0.0;
    cfg.pre_emphasis_db = 0.0;
    cfg.compander_amount = 0.0;
    cfg.bbd_clock_ratio = 1.0;
    cfg.anti_alias_cutoff_hz = 3200.0;
    cfg.reconstruct_cutoff_hz = 3200.0;

    let mut proc_low = build_processor(cfg);
    let mut proc_high = build_processor(cfg);

    let mut low_out = [0.0; 1024];
    let mut high_out = [0.0; 1024];

    let mut idx = 0;
    while idx < 2048 {
        let x_low = sine_wave(idx, 400.0, sr) * 0.35;
        let x_high = sine_wave(idx, 12000.0, sr) * 0.35;
        let y_low = step_frame(&mut proc_low, x_low, x_low);
        let y_high = step_frame(&mut proc_high, x_high, x_high);
        if idx >= 1024 {
            low_out[idx - 1024] = y_low.left;
            high_out[idx - 1024] = y_high.left;
        }
        idx += 1;
    }

    let rms_low = rms_energy(&low_out);
    let rms_high = rms_energy(&high_out);
    assert!(rms_low > 0.12);
    assert!(rms_high < rms_low * 0.05);
}

#[test]
fn soft_saturation_feedback_remains_bounded_under_high_drive_and_feedback() {
    let mut cfg = BbdChorusConfig::deep_mn3005_ensemble(48000.0);
    cfg.feedback = 0.72;
    cfg.cross_feedback = 0.20;
    cfg.saturation_drive = 5.0;
    cfg.wet_mix = 1.0;
    let mut proc_inst = build_processor(cfg);

    let mut max_abs = 0.0_f64;
    let mut idx = 0;
    while idx < 6000 {
        let drive_in = if idx < 1200 {
            sine_wave(idx, 220.0, 48000.0) * 1.8
        } else {
            0.0
        };
        let out = step_frame(&mut proc_inst, drive_in, -drive_in);
        assert!(out.left.is_finite());
        assert!(out.right.is_finite());
        let peak = out.left.abs().max(out.right.abs());
        if peak > max_abs {
            max_abs = peak;
        }
        idx += 1;
    }
    assert!(max_abs > 0.2);
    assert!(max_abs < 4.5);
}

#[test]
fn block_and_in_place_processing_match_frame_by_frame() {
    let cfg = BbdChorusConfig::vintage_juno_60(48000.0);
    let mut proc_frame = build_processor(cfg);
    let mut proc_block = build_processor(cfg);
    let mut proc_inplace = build_processor(cfg);

    let mut in_l = [0.0; 128];
    let mut in_r = [0.0; 128];
    let mut out_l = [0.0; 128];
    let mut out_r = [0.0; 128];
    let mut ip_l = [0.0; 128];
    let mut ip_r = [0.0; 128];

    let mut idx = 0;
    while idx < 128 {
        in_l[idx] = sine_wave(idx, 310.0, 48000.0) * 0.5;
        in_r[idx] = sine_wave(idx, 465.0, 48000.0) * 0.4;
        ip_l[idx] = in_l[idx];
        ip_r[idx] = in_r[idx];
        idx += 1;
    }

    assert_eq!(
        proc_block.process_block(&in_l, &in_r, &mut out_l, &mut out_r),
        Ok(())
    );
    assert_eq!(proc_inplace.process_in_place(&mut ip_l, &mut ip_r), Ok(()));

    let mut k = 0;
    while k < 128 {
        let f = step_frame(&mut proc_frame, in_l[k], in_r[k]);
        assert!((f.left - out_l[k]).abs() < 1.0e-14);
        assert!((f.right - out_r[k]).abs() < 1.0e-14);
        assert!((f.left - ip_l[k]).abs() < 1.0e-14);
        assert!((f.right - ip_r[k]).abs() < 1.0e-14);
        k += 1;
    }
}

#[test]
fn buffer_errors_and_non_finite_inputs_are_rejected() {
    let cfg = BbdChorusConfig::vintage_juno_60(48000.0);
    let mut proc_inst = build_processor(cfg);

    let empty: [f64; 0] = [];
    let mut empty_out_l: [f64; 0] = [];
    let mut empty_out_r: [f64; 0] = [];
    assert_eq!(
        proc_inst.process_block(&empty, &empty, &mut empty_out_l, &mut empty_out_r),
        Err(BbdChorusError::EmptyBuffer)
    );
    assert_eq!(
        proc_inst.process_in_place(&mut [], &mut []),
        Err(BbdChorusError::EmptyBuffer)
    );

    let a = [0.1; 4];
    let b = [0.1; 3];
    let mut c = [0.0; 4];
    let mut d = [0.0; 4];
    assert_eq!(
        proc_inst.process_block(&a, &b, &mut c, &mut d),
        Err(BbdChorusError::BufferLengthMismatch)
    );
    assert_eq!(
        proc_inst.process_in_place(&mut c, &mut [0.0; 2]),
        Err(BbdChorusError::BufferLengthMismatch)
    );

    assert_eq!(
        proc_inst.process_frame(f64::NAN, 0.0),
        Err(BbdChorusError::NonFiniteInput)
    );
    assert_eq!(
        proc_inst.process_frame(0.0, f64::INFINITY),
        Err(BbdChorusError::NonFiniteInput)
    );
}

#[test]
fn reconfigure_and_reset_preserve_determinism() {
    let cfg_a = BbdChorusConfig::vintage_juno_60(48000.0);
    let mut cfg_b = BbdChorusConfig::dimension_quadrature(48000.0);
    cfg_b.stage_model = BbdStageModel::Mn3207Stages1024;

    let mut proc_inst = build_processor(cfg_a);
    let mut idx = 0;
    while idx < 512 {
        let s = sine_wave(idx, 520.0, 48000.0) * 0.4;
        let _ = step_frame(&mut proc_inst, s, s);
        idx += 1;
    }
    assert_eq!(proc_inst.snapshot().processed_frames, 512);

    assert_eq!(proc_inst.reconfigure(cfg_b), Ok(()));
    assert_eq!(
        proc_inst.config().stage_model,
        BbdStageModel::Mn3207Stages1024
    );

    let mut j = 0;
    while j < 256 {
        let out = step_frame(&mut proc_inst, 0.25, -0.25);
        assert!(out.left.is_finite() && out.right.is_finite());
        j += 1;
    }

    proc_inst.reset();
    let snap = proc_inst.snapshot();
    assert_eq!(snap.processed_frames, 0);
    assert_eq!(snap.lfo_phase, 0.0);
    assert_eq!(snap.wet_peak_left, 0.0);
    assert_eq!(snap.wet_peak_right, 0.0);

    let mut fresh = build_processor(cfg_b);
    let mut k = 0;
    while k < 128 {
        let x = sine_wave(k, 380.0, 48000.0) * 0.45;
        let a = step_frame(&mut proc_inst, x, -x);
        let b = step_frame(&mut fresh, x, -x);
        assert!((a.left - b.left).abs() < 1.0e-14);
        assert!((a.right - b.right).abs() < 1.0e-14);
        k += 1;
    }
}

#[test]
fn silence_input_produces_exact_zero_output_without_dc_drift() {
    let models = [
        BbdStageModel::Mn3007Stages1024,
        BbdStageModel::Mn3207Stages1024,
        BbdStageModel::Mn3005Stages4096,
    ];
    let mut m = 0;
    while m < models.len() {
        let mut cfg = BbdChorusConfig::deep_mn3005_ensemble(48000.0);
        cfg.stage_model = models[m];
        let mut proc_inst = build_processor(cfg);
        let mut i = 0;
        while i < 1024 {
            let out = step_frame(&mut proc_inst, 0.0, 0.0);
            assert_eq!(out.left, 0.0);
            assert_eq!(out.right, 0.0);
            i += 1;
        }
        m += 1;
    }
}

#[test]
fn max_delay_capacity_scales_inversely_with_sample_rate() {
    let cap_48 = match max_delay_ms_for_sample_rate(48000.0) {
        Ok(v) => v,
        Err(_) => {
            assert!(false, "48kHz 容量计算失败");
            0.0
        }
    };
    let cap_96 = match max_delay_ms_for_sample_rate(96000.0) {
        Ok(v) => v,
        Err(_) => {
            assert!(false, "96kHz 容量计算失败");
            0.0
        }
    };
    assert!((cap_48 - 2.0 * cap_96).abs() < 1.0e-9);
    assert!(cap_48 > 160.0);
    assert_eq!(
        max_delay_ms_for_sample_rate(1000.0),
        Err(BbdChorusError::InvalidSampleRate)
    );
}
