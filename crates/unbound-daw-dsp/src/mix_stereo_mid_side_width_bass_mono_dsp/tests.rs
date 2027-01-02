use super::*;

fn measure_rms(samples: &[f64]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut sum = 0.0;
    let mut i = 0;
    while i < samples.len() {
        sum += samples[i] * samples[i];
        i += 1;
    }
    (sum / (samples.len() as f64)).sqrt()
}

fn sine_phase(sample_idx: usize, freq_hz: f64, sample_rate_hz: f64) -> f64 {
    let t = (sample_idx as f64) / sample_rate_hz;
    (TWO_PI * freq_hz * t).sin()
}

#[test]
fn mid_side_encode_decode_roundtrip_is_exact() {
    let samples = [
        StereoFrame::new(0.0, 0.0),
        StereoFrame::new(0.75, -0.25),
        StereoFrame::new(-0.9, -0.1),
        StereoFrame::new(0.4, 0.4),
        StereoFrame::new(0.5, -0.5),
    ];
    for frame in samples {
        let ms = encode_mid_side(frame);
        let back = decode_mid_side(ms);
        assert!((back.left - frame.left).abs() < 1.0e-12);
        assert!((back.right - frame.right).abs() < 1.0e-12);
    }
}

#[test]
fn config_validation_rejects_out_of_range_and_non_finite_values() {
    let base = BassMonoConfig::default();
    assert!(base.validate().is_ok());

    let mut bad_sr = base;
    bad_sr.sample_rate_hz = 4_000.0;
    assert_eq!(bad_sr.validate(), Err(BassMonoError::InvalidSampleRate));

    let mut bad_xo = base;
    bad_xo.crossover_freq_hz = 12_000.0;
    assert_eq!(bad_xo.validate(), Err(BassMonoError::InvalidCrossoverFreq));

    let mut bad_width = base;
    bad_width.width = 2.5;
    assert_eq!(bad_width.validate(), Err(BassMonoError::InvalidWidth));

    let mut nan_width = base;
    nan_width.width = f64::NAN;
    assert_eq!(nan_width.validate(), Err(BassMonoError::InvalidWidth));

    let mut bad_blend = base;
    bad_blend.low_mono_blend = -0.1;
    assert_eq!(
        bad_blend.validate(),
        Err(BassMonoError::InvalidLowMonoBlend)
    );

    let mut bad_offset = base;
    bad_offset.high_width_offset = 1.5;
    assert_eq!(
        bad_offset.validate(),
        Err(BassMonoError::InvalidHighWidthOffset)
    );

    let mut bad_trim = base;
    bad_trim.side_trim_db = 30.0;
    assert_eq!(bad_trim.validate(), Err(BassMonoError::InvalidTrimDb));

    let mut bad_corr = base;
    bad_corr.correlation_window_ms = 0.0;
    assert_eq!(
        bad_corr.validate(),
        Err(BassMonoError::InvalidCorrelationWindow)
    );
}

#[test]
fn error_and_enum_labels_are_simplified_chinese() {
    let errors = [
        BassMonoError::InvalidSampleRate,
        BassMonoError::InvalidCrossoverFreq,
        BassMonoError::InvalidWidth,
        BassMonoError::InvalidLowMonoBlend,
        BassMonoError::InvalidHighWidthOffset,
        BassMonoError::InvalidTrimDb,
        BassMonoError::InvalidCorrelationWindow,
        BassMonoError::InvalidBufferLength,
        BassMonoError::InvalidInterleavedLength,
    ];
    for err in errors {
        let msg = err.message_zh();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
    assert!(CrossoverSlope::Lr2.label_zh().contains("阶"));
    assert!(CrossoverSlope::Lr4.label_zh().contains("阶"));
    assert!(WidthMode::Linear.label_zh().contains("中侧"));
    assert!(WidthMode::ConstantPower.label_zh().contains("恒功率"));
}

#[test]
fn width_zero_collapses_stereo_to_mono_and_width_two_keeps_only_side() {
    let sr = 48_000.0;
    let mut mono_cfg = BassMonoConfig::default();
    mono_cfg.sample_rate_hz = sr;
    mono_cfg.bass_mono_enabled = false;
    mono_cfg.width = 0.0;
    mono_cfg.width_mode = WidthMode::Linear;
    let mut dsp_mono = StereoMidSideWidthBassMonoDsp::new(mono_cfg).ok();
    assert!(dsp_mono.is_some());
    if let Some(dsp) = dsp_mono.as_mut() {
        let mut i = 0;
        while i < 2048 {
            let s = sine_phase(i, 1_000.0, sr);
            let out = dsp.process_frame(StereoFrame::new(0.8 * s, -0.3 * s));
            assert!((out.left - out.right).abs() < 1.0e-12);
            i += 1;
        }
    }

    let mut side_cfg = mono_cfg;
    side_cfg.width = 2.0;
    side_cfg.width_mode = WidthMode::ConstantPower;
    let mut dsp_side = StereoMidSideWidthBassMonoDsp::new(side_cfg).ok();
    assert!(dsp_side.is_some());
    if let Some(dsp) = dsp_side.as_mut() {
        let mut i = 0;
        while i < 2048 {
            let s = sine_phase(i, 1_000.0, sr);
            let out = dsp.process_frame(StereoFrame::new(0.8 * s, 0.2 * s));
            assert!((out.left + out.right).abs() < 1.0e-12);
            i += 1;
        }
    }
}

#[test]
fn lr4_and_lr2_crossover_preserve_flat_magnitude_when_neutral() {
    let sr = 48_000.0;
    let freqs = [40.0, 120.0, 300.0, 1_000.0, 5_000.0];
    let slopes = [CrossoverSlope::Lr2, CrossoverSlope::Lr4];
    for slope in slopes {
        let cfg = BassMonoConfig {
            sample_rate_hz: sr,
            bass_mono_enabled: false,
            crossover_freq_hz: 120.0,
            crossover_slope: slope,
            width: 1.0,
            ..BassMonoConfig::default()
        };
        let mut dsp_opt = StereoMidSideWidthBassMonoDsp::new(cfg).ok();
        assert!(dsp_opt.is_some());
        if let Some(dsp) = dsp_opt.as_mut() {
            for freq in freqs {
                dsp.reset();
                let total = 4800;
                let settle = 2400;
                let mut in_l = Vec::with_capacity(total - settle);
                let mut out_l = Vec::with_capacity(total - settle);
                let mut i = 0;
                while i < total {
                    let s = 0.5 * sine_phase(i, freq, sr);
                    let out = dsp.process_frame(StereoFrame::new(s, -0.3 * s));
                    if i >= settle {
                        in_l.push(s);
                        out_l.push(out.left);
                    }
                    i += 1;
                }
                let ratio = measure_rms(&out_l) / measure_rms(&in_l);
                let err_db = (20.0 * ratio.log10()).abs();
                assert!(err_db < 0.05);
            }
        }
    }
}

#[test]
fn bass_mono_attenuates_low_frequency_side_while_preserving_high_frequency_side() {
    let sr = 48_000.0;
    let cfg = BassMonoConfig {
        sample_rate_hz: sr,
        bass_mono_enabled: true,
        crossover_freq_hz: 120.0,
        crossover_slope: CrossoverSlope::Lr4,
        width: 1.0,
        low_mono_blend: 1.0,
        ..BassMonoConfig::default()
    };
    let mut dsp_opt = StereoMidSideWidthBassMonoDsp::new(cfg).ok();
    assert!(dsp_opt.is_some());
    if let Some(dsp) = dsp_opt.as_mut() {
        let total = 9600;
        let settle = 4800;
        let mut low_side = Vec::with_capacity(total - settle);
        let mut i = 0;
        while i < total {
            let s = 0.5 * sine_phase(i, 40.0, sr);
            let out = dsp.process_frame(StereoFrame::new(s, -s));
            if i >= settle {
                low_side.push(0.5 * (out.left - out.right));
            }
            i += 1;
        }
        let low_side_db = linear_to_db(measure_rms(&low_side));
        assert!(low_side_db < -35.0);

        dsp.reset();
        let mut high_side = Vec::with_capacity(total - settle);
        let mut high_in_side = Vec::with_capacity(total - settle);
        let mut j = 0;
        while j < total {
            let s = 0.5 * sine_phase(j, 2_000.0, sr);
            let out = dsp.process_frame(StereoFrame::new(s, -s));
            if j >= settle {
                high_in_side.push(s);
                high_side.push(0.5 * (out.left - out.right));
            }
            j += 1;
        }
        let high_ratio = measure_rms(&high_side) / measure_rms(&high_in_side);
        let high_err_db = (20.0 * high_ratio.log10()).abs();
        assert!(high_err_db < 0.05);
    }
}

#[test]
fn partial_low_mono_blend_leaves_expected_side_energy() {
    let sr = 48_000.0;
    let cfg = BassMonoConfig {
        sample_rate_hz: sr,
        bass_mono_enabled: true,
        crossover_freq_hz: 150.0,
        crossover_slope: CrossoverSlope::Lr4,
        width: 1.0,
        low_mono_blend: 0.5,
        ..BassMonoConfig::default()
    };
    let mut dsp_opt = StereoMidSideWidthBassMonoDsp::new(cfg).ok();
    assert!(dsp_opt.is_some());
    if let Some(dsp) = dsp_opt.as_mut() {
        let total = 9600;
        let settle = 4800;
        let mut in_side = Vec::with_capacity(total - settle);
        let mut out_side = Vec::with_capacity(total - settle);
        let mut i = 0;
        while i < total {
            let s = 0.5 * sine_phase(i, 35.0, sr);
            let out = dsp.process_frame(StereoFrame::new(s, -s));
            if i >= settle {
                in_side.push(s);
                out_side.push(0.5 * (out.left - out.right));
            }
            i += 1;
        }
        let ratio = measure_rms(&out_side) / measure_rms(&in_side);
        assert!((ratio - 0.5).abs() < 0.03);
    }
}

#[test]
fn telemetry_detects_phase_inversion_and_bypass_is_bit_transparent() {
    let sr = 48_000.0;
    let cfg = BassMonoConfig {
        sample_rate_hz: sr,
        bass_mono_enabled: false,
        bypass: false,
        ..BassMonoConfig::default()
    };
    let mut dsp_opt = StereoMidSideWidthBassMonoDsp::new(cfg).ok();
    assert!(dsp_opt.is_some());
    if let Some(dsp) = dsp_opt.as_mut() {
        let mut i = 0;
        while i < 8000 {
            let s = 0.4 * sine_phase(i, 1_000.0, sr);
            let _ = dsp.process_frame(StereoFrame::new(s, -s));
            i += 1;
        }
        let tel = dsp.telemetry();
        assert!(tel.has_phase_warning);
        assert!(tel.phase_correlation < -0.95);
        assert!(tel.width_ratio > 0.95);
    }

    let bypass_cfg = BassMonoConfig {
        bypass: true,
        width: 0.0,
        bass_mono_enabled: true,
        ..BassMonoConfig::default()
    };
    let mut bp_opt = StereoMidSideWidthBassMonoDsp::new(bypass_cfg).ok();
    assert!(bp_opt.is_some());
    if let Some(dsp) = bp_opt.as_mut() {
        let input = StereoFrame::new(0.42, -0.17);
        let out = dsp.process_frame(input);
        assert_eq!(out, input);
    }
}

#[test]
fn block_and_interleaved_apis_validate_lengths_and_sanitize_non_finite_inputs() {
    let mut dsp_opt = StereoMidSideWidthBassMonoDsp::new(BassMonoConfig::default()).ok();
    assert!(dsp_opt.is_some());
    if let Some(dsp) = dsp_opt.as_mut() {
        let mut l = [0.2, 0.3];
        let mut r = [0.1];
        assert_eq!(
            dsp.process_block_in_place(&mut l, &mut r),
            Err(BassMonoError::InvalidBufferLength)
        );

        let in_l = [f64::NAN, f64::INFINITY, 0.25, -0.25];
        let in_r = [f64::NEG_INFINITY, 0.1, -0.25, 0.25];
        let mut out_l = [0.0; 4];
        let mut out_r = [0.0; 4];
        assert!(
            dsp.process_block(&in_l, &in_r, &mut out_l, &mut out_r)
                .is_ok()
        );
        for s in out_l.iter().chain(out_r.iter()) {
            assert!(s.is_finite());
        }

        let mut odd = [0.1_f32, 0.2, 0.3];
        assert_eq!(
            dsp.process_interleaved_f32(&mut odd),
            Err(BassMonoError::InvalidInterleavedLength)
        );
        let mut even = [0.1_f32, -0.1, 0.2, 0.2];
        assert!(dsp.process_interleaved_f32(&mut even).is_ok());
        for s in even {
            assert!(s.is_finite());
        }
    }
}

#[test]
fn math_helpers_match_std_reference_within_tight_tolerance() {
    let angles = [-3.0, -1.2, -0.5, 0.0, 0.7, 1.5, 2.9];
    for a in angles {
        assert!((sin_f64(a) - a.sin()).abs() < 1.0e-12);
        assert!((cos_f64(a) - a.cos()).abs() < 1.0e-12);
    }
    let positives = [0.001, 0.25, 1.0, 2.0, 10.0, 123.456];
    for v in positives {
        assert!((sqrt_f64(v) - v.sqrt()).abs() < 1.0e-12);
        assert!((ln_f64(v) - v.ln()).abs() < 1.0e-11);
        assert!((log10_f64(v) - v.log10()).abs() < 1.0e-11);
    }
    let dbs = [-24.0, -6.0, 0.0, 6.0, 12.0];
    for db in dbs {
        let lin = db_to_linear(db);
        let round = linear_to_db(lin);
        assert!((round - db).abs() < 1.0e-10);
    }
}
