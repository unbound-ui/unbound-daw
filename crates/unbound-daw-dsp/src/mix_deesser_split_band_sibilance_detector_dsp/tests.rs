use super::*;

fn synth_sine(freq_hz: f32, sample_rate_hz: f32, amp: f32, len: usize) -> Vec<f32> {
    let mut out = Vec::with_capacity(len);
    let step = 2.0 * core::f32::consts::PI * freq_hz / sample_rate_hz;
    for i in 0..len {
        out.push(amp * (step * i as f32).sin());
    }
    out
}

fn rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum_sq: f64 = samples.iter().map(|&s| (s as f64) * (s as f64)).sum();
    (sum_sq / samples.len() as f64).sqrt() as f32
}

#[test]
fn presets_are_valid_across_sample_rates() {
    for sr in [44_100.0_f32, 48_000.0, 96_000.0, 192_000.0] {
        let vocal = DeEsserConfig::vocal_preset(sr);
        assert!(vocal.validate().is_ok());
        let master = DeEsserConfig::master_bus_preset(sr);
        assert!(master.validate().is_ok());
    }
}

#[test]
fn invalid_configs_return_chinese_errors() {
    let cases = [
        {
            let mut c = DeEsserConfig::vocal_preset(48_000.0);
            c.sample_rate_hz = 1_000.0;
            (c, DeEsserError::InvalidSampleRate)
        },
        {
            let mut c = DeEsserConfig::vocal_preset(48_000.0);
            c.split_freq_hz = 25_000.0;
            (c, DeEsserError::InvalidSplitFrequency)
        },
        {
            let mut c = DeEsserConfig::vocal_preset(48_000.0);
            c.detect_low_hz = 9_000.0;
            c.detect_high_hz = 6_000.0;
            (c, DeEsserError::InvalidBandRange)
        },
        {
            let mut c = DeEsserConfig::vocal_preset(48_000.0);
            c.detect_q = 0.05;
            (c, DeEsserError::InvalidFilterQ)
        },
        {
            let mut c = DeEsserConfig::vocal_preset(48_000.0);
            c.threshold_db = 3.0;
            (c, DeEsserError::InvalidThreshold)
        },
        {
            let mut c = DeEsserConfig::vocal_preset(48_000.0);
            c.ratio = 0.5;
            (c, DeEsserError::InvalidRatio)
        },
        {
            let mut c = DeEsserConfig::vocal_preset(48_000.0);
            c.lookahead_samples = 512;
            (c, DeEsserError::InvalidLookahead)
        },
    ];
    for (cfg, expected) in cases {
        let err = SplitBandDeEsser::new(cfg).err();
        assert_eq!(err, Some(expected));
        if let Some(e) = err {
            assert!(!e.message_zh().is_empty());
            assert!(e.message_zh().chars().any(|ch| ch > '\u{4e00}'));
        }
    }
}

#[test]
fn math_helpers_accuracy() {
    assert!((db_to_linear(0.0) - 1.0).abs() < 1.0e-6);
    assert!((db_to_linear(-6.0206) - 0.5).abs() < 1.0e-3);
    assert!((db_to_linear(-20.0) - 0.1).abs() < 1.0e-5);
    assert!((linear_to_db(1.0) - 0.0).abs() < 1.0e-4);
    assert!((linear_to_db(0.1) - (-20.0)).abs() < 1.0e-3);
    assert!((linear_to_db(0.0) - SILENCE_DB).abs() < 1.0e-4);
    assert!((sin_f64(PI * 0.5) - 1.0).abs() < 1.0e-12);
    assert!((cos_f64(PI) - (-1.0)).abs() < 1.0e-12);
    assert!((sqrt_f64(2.0) - core::f64::consts::SQRT_2).abs() < 1.0e-12);
}

#[test]
fn soft_knee_reduction_is_monotonic_and_clamped() {
    let mut prev = 0.0_f32;
    for step in -20..=40 {
        let over = step as f32 * 0.5;
        let gr = compute_soft_knee_reduction_db(over, 4.0, 6.0, 10.0);
        assert!(gr >= prev - 1.0e-6);
        assert!(gr <= 10.0 + 1.0e-6);
        prev = gr;
    }
    assert_eq!(compute_soft_knee_reduction_db(-10.0, 4.0, 0.0, 12.0), 0.0);
    assert!((compute_soft_knee_reduction_db(8.0, 4.0, 0.0, 12.0) - 6.0).abs() < 1.0e-5);
}

#[test]
fn sibilance_is_attenuated_while_low_body_is_preserved() {
    let sr = 48_000.0;
    let n = 4_800;
    let mut cfg = DeEsserConfig::vocal_preset(sr);
    cfg.threshold_db = -26.0;
    cfg.relative_threshold_db = -8.0;
    cfg.ratio = 8.0;
    cfg.max_reduction_db = 18.0;
    cfg.attack_ms = 0.5;
    cfg.release_ms = 30.0;
    cfg.mode = DeEsserMode::SplitBand;
    cfg.detector_mode = DetectorMode::Hybrid;

    let mut deesser = SplitBandDeEsser::new(cfg).ok();
    assert!(deesser.is_some());
    let Some(ref mut d) = deesser else {
        return;
    };

    let low = synth_sine(300.0, sr, 0.5, n);
    let mut low_out = vec![0.0; n];
    let low_tel = d.process_mono_block(&low, &mut low_out);
    assert!(low_tel.is_ok());
    let low_in_rms = rms(&low[1_200..]);
    let low_out_rms = rms(&low_out[1_200..]);
    let low_diff_db = linear_to_db(low_out_rms) - linear_to_db(low_in_rms);
    assert!(low_diff_db.abs() < 0.8);

    d.reset();
    let sib = synth_sine(7_000.0, sr, 0.5, n);
    let mut sib_out = vec![0.0; n];
    let sib_tel = d.process_mono_block(&sib, &mut sib_out);
    assert!(sib_tel.is_ok());
    if let Ok(t) = sib_tel {
        assert!(t.sibilance_active);
        assert!(t.gain_reduction_db > 4.0);
    }
    let sib_in_rms = rms(&sib[1_200..]);
    let sib_out_rms = rms(&sib_out[1_200..]);
    let sib_diff_db = linear_to_db(sib_in_rms) - linear_to_db(sib_out_rms);
    assert!(sib_diff_db > 4.0);
}

#[test]
fn relative_ratio_mode_is_level_invariant() {
    let sr = 48_000.0;
    let n = 4_800;
    let mut cfg = DeEsserConfig::vocal_preset(sr);
    cfg.detector_mode = DetectorMode::RelativeRatio;
    cfg.relative_threshold_db = -6.0;
    cfg.ratio = 6.0;
    cfg.max_reduction_db = 16.0;
    cfg.attack_ms = 0.5;
    cfg.release_ms = 30.0;

    let mut d_loud = match SplitBandDeEsser::new(cfg) {
        Ok(v) => v,
        Err(_) => return,
    };
    let mut d_quiet = match SplitBandDeEsser::new(cfg) {
        Ok(v) => v,
        Err(_) => return,
    };

    let loud_sib = synth_sine(6_800.0, sr, 0.5, n);
    let quiet_sib = synth_sine(6_800.0, sr, 0.05, n);
    let mut out_l = vec![0.0; n];
    let mut out_q = vec![0.0; n];

    let t_l = d_loud.process_mono_block(&loud_sib, &mut out_l);
    let t_q = d_quiet.process_mono_block(&quiet_sib, &mut out_q);
    assert!(t_l.is_ok() && t_q.is_ok());
    if let (Ok(tl), Ok(tq)) = (t_l, t_q) {
        assert!((tl.relative_ratio_db - tq.relative_ratio_db).abs() < 0.5);
        assert!((tl.gain_reduction_db - tq.gain_reduction_db).abs() < 1.0);
    }
}

#[test]
fn lookahead_delays_audio_by_exact_latency() {
    let mut cfg = DeEsserConfig::vocal_preset(48_000.0);
    cfg.lookahead_samples = 16;
    cfg.bypass = true;
    let mut d = match SplitBandDeEsser::new(cfg) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(d.latency_samples(), 16);

    let mut input = vec![0.0_f32; 64];
    input[0] = 1.0;
    let mut output = vec![0.0_f32; 64];
    let res = d.process_mono_block(&input, &mut output);
    assert!(res.is_ok());
    for (idx, &val) in output.iter().enumerate() {
        if idx == 16 {
            assert!((val - 1.0).abs() < 1.0e-6);
        } else {
            assert!(val.abs() < 1.0e-6);
        }
    }
}

#[test]
fn stereo_link_applies_equal_reduction_to_both_channels() {
    let sr = 48_000.0;
    let n = 4_800;
    let mut cfg = DeEsserConfig::vocal_preset(sr);
    cfg.stereo_link = 1.0;
    cfg.mode = DeEsserMode::Wideband;
    cfg.threshold_db = -28.0;
    cfg.ratio = 6.0;
    cfg.attack_ms = 0.5;
    cfg.release_ms = 30.0;
    let mut d = match SplitBandDeEsser::new(cfg) {
        Ok(v) => v,
        Err(_) => return,
    };

    let left = synth_sine(7_200.0, sr, 0.6, n);
    let right = synth_sine(400.0, sr, 0.6, n);
    let mut out_l = vec![0.0; n];
    let mut out_r = vec![0.0; n];
    let tel = d.process_stereo_block(&left, &right, &mut out_l, &mut out_r);
    assert!(tel.is_ok());
    let r_atten_db = linear_to_db(rms(&right[2_400..])) - linear_to_db(rms(&out_r[2_400..]));
    assert!(r_atten_db > 3.0);
}

#[test]
fn listen_modes_produce_valid_finite_signals() {
    let sr = 48_000.0;
    let n = 2_400;
    let sib = synth_sine(6_500.0, sr, 0.5, n);
    let mut out = vec![0.0; n];

    let mut cfg = DeEsserConfig::vocal_preset(sr);
    cfg.mode = DeEsserMode::ListenSibilance;
    if let Ok(mut d) = SplitBandDeEsser::new(cfg) {
        assert!(d.process_mono_block(&sib, &mut out).is_ok());
        assert!(rms(&out[600..]) > 0.1);
    }

    cfg.mode = DeEsserMode::ListenRemoved;
    if let Ok(mut d) = SplitBandDeEsser::new(cfg) {
        assert!(d.process_mono_block(&sib, &mut out).is_ok());
        assert!(out.iter().all(|v| v.is_finite()));
        assert!(rms(&out[600..]) > 0.05);
    }
}

#[test]
fn buffer_mismatch_and_non_finite_input_are_rejected() {
    let mut d = match SplitBandDeEsser::new(DeEsserConfig::vocal_preset(48_000.0)) {
        Ok(v) => v,
        Err(_) => return,
    };
    let mut short_out = [0.0_f32; 4];
    let long_in = [0.0_f32; 8];
    assert_eq!(
        d.process_mono_block(&long_in, &mut short_out),
        Err(DeEsserError::BufferLengthMismatch)
    );
    let bad_in = [0.0_f32, f32::NAN, 0.0, 0.0];
    assert_eq!(
        d.process_mono_block(&bad_in, &mut short_out),
        Err(DeEsserError::NonFiniteInput)
    );
}
