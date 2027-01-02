use super::*;

fn assert_near(actual: f64, expected: f64, tol: f64) {
    let diff = if actual > expected {
        actual - expected
    } else {
        expected - actual
    };
    assert!(
        diff <= tol,
        "期望接近 {expected}，实际 {actual}，误差 {diff}"
    );
}

fn synth_sine_interleaved(
    frames: usize,
    sample_rate: f64,
    freq_hz: f64,
    amp: f64,
    phase_rad: f64,
) -> Vec<f64> {
    let mut buf = Vec::with_capacity(frames * 2);
    let mut i = 0usize;
    while i < frames {
        let t = i as f64 / sample_rate;
        let v = amp * (TWO_PI * freq_hz * t + phase_rad).sin();
        buf.push(v);
        buf.push(v);
        i += 1;
    }
    buf
}

fn synth_sine_mono(
    frames: usize,
    sample_rate: f64,
    freq_hz: f64,
    amp: f64,
    phase_rad: f64,
) -> Vec<f64> {
    let mut buf = Vec::with_capacity(frames);
    let mut i = 0usize;
    while i < frames {
        let t = i as f64 / sample_rate;
        buf.push(amp * (TWO_PI * freq_hz * t + phase_rad).sin());
        i += 1;
    }
    buf
}

#[test]
fn test_math_primitives_accuracy() {
    assert_near(sqrt_f64(0.0), 0.0, 1.0e-12);
    assert_near(sqrt_f64(4.0), 2.0, 1.0e-12);
    assert_near(sqrt_f64(2.0), core::f64::consts::SQRT_2, 1.0e-12);
    assert_near(sqrt_f64(-1.0), 0.0, 1.0e-12);

    assert_near(exp_f64(0.0), 1.0, 1.0e-12);
    assert_near(exp_f64(1.0), core::f64::consts::E, 1.0e-11);
    assert_near(exp_f64(-2.0), (-2.0_f64).exp(), 1.0e-11);
    assert_near(exp_f64(10.0), (10.0_f64).exp(), 1.0e-7);

    assert_near(ln_f64(1.0), 0.0, 1.0e-12);
    assert_near(ln_f64(core::f64::consts::E), 1.0, 1.0e-11);
    assert_near(ln_f64(10.0), LN_10, 1.0e-11);

    assert_near(pow10_f64(0.0), 1.0, 1.0e-12);
    assert_near(pow10_f64(-1.0), 0.1, 1.0e-11);
    assert_near(log10_f64(100.0), 2.0, 1.0e-11);

    assert_near(db_to_linear(0.0), 1.0, 1.0e-12);
    assert_near(db_to_linear(-6.0205999), 0.5, 1.0e-5);
    assert_near(linear_to_db(1.0), 0.0, 1.0e-11);
    assert_near(linear_to_db(0.5), -6.0205999, 1.0e-5);

    assert_near(tanh_f64(0.0), 0.0, 1.0e-12);
    assert_near(tanh_f64(25.0), 1.0, 1.0e-12);
    assert_near(tanh_f64(-25.0), -1.0, 1.0e-12);
}

#[test]
fn test_math_non_finite_handling() {
    assert_eq!(sanitize_sample(f64::NAN), 0.0);
    assert_eq!(sanitize_sample(f64::INFINITY), 0.0);
    assert_eq!(sanitize_sample(f64::NEG_INFINITY), 0.0);
    assert_eq!(sanitize_sample(0.5), 0.5);
    assert_eq!(db_to_linear(f64::NAN), 0.0);
    assert_eq!(linear_to_db(0.0), SILENCE_DB_FLOOR);
    assert_eq!(ms_to_samples(-5.0, 48_000.0), 0);
    assert_eq!(samples_to_ms(480, 0.0), 0.0);
}

#[test]
fn test_config_validation_and_chinese_errors() {
    let mut cfg = LimiterConfig::default_stereo_48k();
    assert!(cfg.validate().is_ok());

    cfg.sample_rate_hz = 1_000.0;
    let err = cfg.validate().err();
    assert_eq!(err, Some(LimiterError::InvalidSampleRate));
    assert!(LimiterError::InvalidSampleRate.message().contains("采样率"));

    cfg = LimiterConfig::default_stereo_48k();
    cfg.ceiling_dbtp = 2.0;
    assert_eq!(cfg.validate().err(), Some(LimiterError::InvalidCeilingDbtp));
    assert!(
        LimiterError::InvalidCeilingDbtp
            .message()
            .contains("天花板")
    );

    cfg = LimiterConfig::default_stereo_48k();
    cfg.input_gain_db = 40.0;
    assert_eq!(cfg.validate().err(), Some(LimiterError::InvalidInputGainDb));

    cfg = LimiterConfig::default_stereo_48k();
    cfg.attack_ms = 0.01;
    assert_eq!(cfg.validate().err(), Some(LimiterError::InvalidAttackMs));

    cfg = LimiterConfig::default_stereo_48k();
    cfg.hold_ms = 300.0;
    assert_eq!(cfg.validate().err(), Some(LimiterError::InvalidHoldMs));

    cfg = LimiterConfig::default_stereo_48k();
    cfg.release_ms = 1.0;
    assert_eq!(cfg.validate().err(), Some(LimiterError::InvalidReleaseMs));

    cfg = LimiterConfig::default_stereo_48k();
    cfg.slow_release_ms = 10.0;
    assert_eq!(
        cfg.validate().err(),
        Some(LimiterError::InvalidSlowReleaseMs)
    );

    cfg = LimiterConfig::default_stereo_48k();
    cfg.lookahead_samples = 2;
    assert_eq!(
        cfg.validate().err(),
        Some(LimiterError::InvalidLookaheadSamples)
    );

    cfg = LimiterConfig::default_stereo_48k();
    cfg.stereo_link = 1.5;
    assert_eq!(cfg.validate().err(), Some(LimiterError::InvalidStereoLink));

    cfg = LimiterConfig::default_stereo_48k();
    cfg.knee_db = 15.0;
    assert_eq!(cfg.validate().err(), Some(LimiterError::InvalidKneeDb));

    cfg = LimiterConfig::default_stereo_48k();
    cfg.ceiling_dbtp = f64::NAN;
    assert_eq!(cfg.validate().err(), Some(LimiterError::NonFiniteParameter));
}

#[test]
fn test_presets_and_config_hash_determinism() {
    let presets = [
        LimiterPreset::StreamingMinus1Dbtp,
        LimiterPreset::BroadcastMinus2Dbtp,
        LimiterPreset::CdMasterMinus01Dbtp,
        LimiterPreset::VinylPreMaster,
        LimiterPreset::PodcastVoice,
        LimiterPreset::TransparentBus,
    ];
    let mut prev_hash = 0u64;
    let mut i = 0usize;
    while i < presets.len() {
        let res = LimiterConfig::from_preset(presets[i], 48_000.0);
        assert!(res.is_ok());
        if let Ok(cfg) = res {
            let summary = cfg.summary();
            assert!(summary.ceiling_lin > 0.0 && summary.ceiling_lin <= 1.0);
            assert!(summary.latency_samples >= MIN_LOOKAHEAD_SAMPLES);
            assert_eq!(summary.config_hash, fnv1a_hash_config(&cfg));
            assert_ne!(summary.config_hash, prev_hash);
            prev_hash = summary.config_hash;
            assert!(!presets[i].label_zh().is_empty());
        }
        i += 1;
    }
}

#[test]
fn test_itu_bs1770_phase_bank_unity_and_symmetry() {
    let det_raw = ItuBs1770Polyphase4xDetector::new(OversamplingMode::X4ItuBs1770);
    let stats_raw = det_raw.phase_gain_stats();
    assert!(stats_raw.max_dc_deviation < 0.03);
    assert!(stats_raw.symmetry_error < 1.0e-12);

    let det_norm = ItuBs1770Polyphase4xDetector::new(OversamplingMode::X4NormalizedUnity);
    let stats_norm = det_norm.phase_gain_stats();
    assert!(stats_norm.max_dc_deviation < 1.0e-12);
    assert!(stats_norm.symmetry_error < 1.0e-12);
}

#[test]
fn test_true_peak_detector_catches_inter_sample_peak() {
    let frames = 256usize;
    let sr = 48_000.0;
    let freq = sr * 0.25;
    let phase = core::f64::consts::FRAC_PI_4;
    let signal = synth_sine_mono(frames, sr, freq, 1.0, phase);

    let mut sample_peak = 0.0_f64;
    let mut i = 0usize;
    while i < signal.len() {
        let m = abs_f64(signal[i]);
        if m > sample_peak {
            sample_peak = m;
        }
        i += 1;
    }
    let tp_dbtp = measure_mono_true_peak_4x_dbtp(&signal, OversamplingMode::X4NormalizedUnity);
    let sample_peak_db = linear_to_db(sample_peak);
    assert!(sample_peak_db < -2.5);
    assert!(tp_dbtp > sample_peak_db + 2.0);
    assert!(tp_dbtp > -0.5);
}

#[test]
fn test_sliding_max_window_exactness() {
    let mut win = SlidingMaxWindow::new(4);
    assert_near(win.push(0.2), 0.2, 1.0e-12);
    assert_near(win.push(0.8), 0.8, 1.0e-12);
    assert_near(win.push(0.4), 0.8, 1.0e-12);
    assert_near(win.push(0.1), 0.8, 1.0e-12);
    assert_near(win.push(0.3), 0.8, 1.0e-12);
    assert_near(win.push(0.2), 0.4, 1.0e-12);
    assert_near(win.push(0.05), 0.3, 1.0e-12);
    assert_near(win.push(0.01), 0.3, 1.0e-12);

    win.reset();
    assert_eq!(win.current_max(), 0.0);
    win.set_window_len(8);
    assert_eq!(win.window_len(), 8);
}

#[test]
fn test_audio_lookahead_delay_line_latency() {
    let delay = 16usize;
    let mut line = AudioLookaheadDelayLine::new(delay);
    let mut out = [0.0_f64; MAX_CHANNELS];
    let mut i = 0usize;
    while i < 32 {
        let val = if i == 0 { 1.0 } else { 0.0 };
        let inp = [val; MAX_CHANNELS];
        line.push_and_pop(&inp, &mut out);
        if i == delay {
            assert_near(out[0], 1.0, 1.0e-12);
            assert_near(out[1], 1.0, 1.0e-12);
        } else {
            assert_near(out[0], 0.0, 1.0e-12);
        }
        i += 1;
    }
}

#[test]
fn test_dc_blocker_removes_constant_offset() {
    let mut dc = DcBlocker::new(48_000.0);
    let mut last = 1.0;
    let mut i = 0usize;
    while i < 16_000 {
        last = dc.process(0.5);
        i += 1;
    }
    assert!(abs_f64(last) < 0.02);
}

#[test]
fn test_brickwall_ceiling_enforced_on_hot_sine() {
    let mut cfg = LimiterConfig::default_stereo_48k();
    cfg.ceiling_dbtp = -1.0;
    cfg.input_gain_db = 9.0;
    cfg.lookahead_samples = 64;
    let res = TruePeakBrickwallLimiter::new(cfg);
    assert!(res.is_ok());
    if let Ok(mut lim) = res {
        let input = synth_sine_interleaved(2048, 48_000.0, 1_000.0, 0.9, 0.0);
        let mut output = vec![0.0_f64; input.len()];
        let rep_res = lim.process_stereo_interleaved_f64(&input, &mut output);
        assert!(rep_res.is_ok());
        if let Ok(rep) = rep_res {
            assert_eq!(rep.frames_processed, 2048);
            assert!(!rep.ceiling_violated);
            assert!(rep.peak_output_dbtp <= -1.0 + 1.0e-3);
            assert!(rep.max_gain_reduction_db < -5.0);
        }
        let check = lim.evaluate_compliance();
        assert!(check.passed);
        assert!(check.status_zh.contains("符合"));
    }
}

#[test]
fn test_brickwall_enforced_on_inter_sample_overload() {
    let mut cfg = LimiterConfig::default_stereo_48k();
    cfg.ceiling_dbtp = -1.0;
    cfg.input_gain_db = 0.0;
    cfg.oversampling_mode = OversamplingMode::X4NormalizedUnity;
    let res = TruePeakBrickwallLimiter::new(cfg);
    assert!(res.is_ok());
    if let Ok(mut lim) = res {
        let input =
            synth_sine_interleaved(1024, 48_000.0, 12_000.0, 1.4, core::f64::consts::FRAC_PI_4);
        let mut output = vec![0.0_f64; input.len()];
        let rep = lim.process_stereo_interleaved_f64(&input, &mut output);
        assert!(rep.is_ok());
        if let Ok(r) = rep {
            assert!(!r.ceiling_violated);
            assert!(r.peak_output_dbtp <= -1.0 + 1.0e-3);
        }
        let mut left = Vec::with_capacity(1024);
        let mut right = Vec::with_capacity(1024);
        let mut i = 0usize;
        while i < 1024 {
            left.push(output[i * 2]);
            right.push(output[i * 2 + 1]);
            i += 1;
        }
        let out_tp =
            measure_stereo_true_peak_4x_dbtp(&left, &right, OversamplingMode::X4NormalizedUnity);
        assert!(out_tp <= -0.95);
    }
}

#[test]
fn test_f32_and_in_place_and_planar_processing() {
    let cfg = LimiterConfig::default_stereo_48k();
    if let Ok(mut lim) = TruePeakBrickwallLimiter::new(cfg) {
        let inp_f32: Vec<f32> = synth_sine_interleaved(256, 48_000.0, 500.0, 1.5, 0.0)
            .into_iter()
            .map(|v| v as f32)
            .collect();
        let mut out_f32 = vec![0.0_f32; inp_f32.len()];
        let r1 = lim.process_stereo_interleaved_f32(&inp_f32, &mut out_f32);
        assert!(r1.is_ok());
        if let Ok(rep) = r1 {
            assert!(!rep.ceiling_violated);
        }

        lim.reset();
        let mut in_place = synth_sine_interleaved(256, 48_000.0, 500.0, 1.5, 0.0);
        let r2 = lim.process_stereo_in_place_f64(&mut in_place);
        assert!(r2.is_ok());
        if let Ok(rep) = r2 {
            assert!(!rep.ceiling_violated);
        }

        lim.reset();
        let l_in = synth_sine_mono(256, 48_000.0, 1_000.0, 1.2, 0.0);
        let r_in = synth_sine_mono(256, 48_000.0, 1_000.0, 0.4, 0.0);
        let mut l_out = vec![0.0_f64; 256];
        let mut r_out = vec![0.0_f64; 256];
        let ins: [&[f64]; 2] = [&l_in, &r_in];
        let mut outs: [&mut [f64]; 2] = [&mut l_out, &mut r_out];
        let r3 = lim.process_planar_f64(&ins, &mut outs);
        assert!(r3.is_ok());
        if let Ok(rep) = r3 {
            assert!(!rep.ceiling_violated);
        }
    }
}

#[test]
fn test_all_release_and_soft_clip_and_link_modes() {
    let release_modes = [
        ReleaseCurveMode::Linear,
        ReleaseCurveMode::Exponential,
        ReleaseCurveMode::ProgramDependent,
        ReleaseCurveMode::AdaptiveDualStage,
    ];
    let clip_modes = [
        SoftClipMode::Bypass,
        SoftClipMode::TanhSoft,
        SoftClipMode::CubicKnee,
        SoftClipMode::HardClipOnly,
    ];
    let link_modes = [
        LinkMode::Unlinked,
        LinkMode::StereoLinked,
        LinkMode::WeightedMidSide,
        LinkMode::MaxAcrossChannels,
    ];

    let signal = synth_sine_interleaved(512, 48_000.0, 1_000.0, 1.8, 0.0);
    let mut out = vec![0.0_f64; signal.len()];

    let mut r_idx = 0usize;
    while r_idx < release_modes.len() {
        let mut c_idx = 0usize;
        while c_idx < clip_modes.len() {
            let mut l_idx = 0usize;
            while l_idx < link_modes.len() {
                let mut cfg = LimiterConfig::default_stereo_48k();
                cfg.release_mode = release_modes[r_idx];
                cfg.soft_clip_mode = clip_modes[c_idx];
                cfg.link_mode = link_modes[l_idx];
                cfg.ceiling_dbtp = -1.5;
                if let Ok(mut lim) = TruePeakBrickwallLimiter::new(cfg) {
                    let rep = lim.process_stereo_interleaved_f64(&signal, &mut out);
                    assert!(rep.is_ok());
                    if let Ok(r) = rep {
                        assert!(!r.ceiling_violated);
                    }
                }
                l_idx += 1;
            }
            c_idx += 1;
        }
        r_idx += 1;
    }
}

#[test]
fn test_nan_injection_and_bypass_and_surround51() {
    let mut cfg = LimiterConfig::default_stereo_48k();
    cfg.ceiling_dbtp = -1.0;
    if let Ok(mut lim) = TruePeakBrickwallLimiter::new(cfg) {
        let (l, r) = lim.process_stereo_sample(f64::NAN, f64::INFINITY);
        assert!(l.is_finite());
        assert!(r.is_finite());
        assert!(lim.telemetry().non_finite_events >= 2);

        lim.set_bypass(true);
        let inp = [0.75_f64, -0.75_f64];
        let mut out = [0.0_f64; 2];
        let mut i = 0usize;
        let mut saw_bypass = false;
        while i <= lim.latency_samples() + 2 {
            let _ = lim.process_frame(&inp, &mut out);
            if abs_f64(out[0] - 0.75) < 1.0e-9 {
                saw_bypass = true;
            }
            i += 1;
        }
        assert!(saw_bypass);
    }

    let mut cfg51 = LimiterConfig::default_stereo_48k();
    cfg51.layout = ChannelLayout::Surround51;
    cfg51.ceiling_dbtp = -2.0;
    assert_eq!(cfg51.layout.channels(), 6);
    if let Ok(mut lim51) = TruePeakBrickwallLimiter::new(cfg51) {
        let frame_in = [1.5, 0.8, 1.2, 0.4, 1.1, 1.6];
        let mut frame_out = [0.0_f64; 6];
        let mut i = 0usize;
        while i < 200 {
            let res = lim51.process_frame(&frame_in, &mut frame_out);
            assert!(res.is_ok());
            i += 1;
        }
        assert!(lim51.evaluate_compliance().passed);
    }
}

#[test]
fn test_meter_and_histogram_and_dynamic_setters() {
    let cfg = LimiterConfig::default_stereo_48k();
    if let Ok(mut lim) = TruePeakBrickwallLimiter::new(cfg) {
        assert!(lim.set_ceiling_dbtp(-2.5).is_ok());
        assert!(lim.set_input_gain_db(6.0).is_ok());
        assert!(lim.set_attack_ms(0.8).is_ok());
        assert!(lim.set_hold_ms(5.0).is_ok());
        assert!(lim.set_release_ms(120.0).is_ok());

        let sig = synth_sine_interleaved(512, 48_000.0, 440.0, 1.2, 0.0);
        let mut out = vec![0.0_f64; sig.len()];
        assert!(lim.process_stereo_interleaved_f64(&sig, &mut out).is_ok());

        let meter = lim.export_gain_reduction_meter();
        assert!(meter.normalized_0_to_1 >= 0.0 && meter.normalized_0_to_1 <= 1.0);
        assert!(!meter.status_zh.is_empty());

        let hist = lim.histogram();
        assert_eq!(hist.total_samples, 512);
        let mut ratio_sum = 0.0_f64;
        let mut i = 0usize;
        while i < GR_HISTOGRAM_BINS {
            ratio_sum += hist.bin_ratio(i);
            i += 1;
        }
        assert_near(ratio_sum, 1.0, 1.0e-9);

        lim.reset_telemetry();
        assert_eq!(lim.telemetry().total_frames, 0);
        assert_eq!(lim.histogram().total_samples, 0);
    }
}
