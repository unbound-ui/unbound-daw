use super::*;

fn make_sine_wave(sample_rate_hz: f64, freq_hz: f64, frame: usize, amp: f32) -> f32 {
    let phase = TWO_PI * freq_hz * (frame as f64) / sample_rate_hz;
    (approx_sin(phase) as f32) * amp
}

fn contains_cjk(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
}

#[test]
fn config_validation_and_chinese_errors() {
    let base = VocoderConfig::default();
    assert!(base.validate().is_ok());

    let cases = [
        VocoderConfig {
            sample_rate_hz: 1_000.0,
            ..base
        },
        VocoderConfig {
            band_count: 2,
            ..base
        },
        VocoderConfig {
            band_count: 32,
            ..base
        },
        VocoderConfig {
            low_freq_hz: 10.0,
            ..base
        },
        VocoderConfig {
            high_freq_hz: 500.0,
            ..base
        },
        VocoderConfig {
            low_freq_hz: 1_800.0,
            high_freq_hz: 1_500.0,
            ..base
        },
        VocoderConfig {
            sample_rate_hz: 16_000.0,
            high_freq_hz: 12_000.0,
            ..base
        },
        VocoderConfig {
            filter_q: 0.1,
            ..base
        },
        VocoderConfig {
            attack_ms: 0.01,
            ..base
        },
        VocoderConfig {
            release_ms: 5_000.0,
            ..base
        },
        VocoderConfig {
            formant_shift_semitones: 30.0,
            ..base
        },
        VocoderConfig {
            envelope_floor_db: -120.0,
            ..base
        },
        VocoderConfig {
            sibilance_enhance: 1.5,
            ..base
        },
        VocoderConfig {
            input_gain_db: 40.0,
            ..base
        },
        VocoderConfig {
            output_gain_db: -40.0,
            ..base
        },
        VocoderConfig {
            wet_mix: -0.2,
            ..base
        },
    ];

    for bad in cases {
        let err = bad.validate().err();
        assert!(err.is_some());
        if let Some(e) = err {
            assert!(contains_cjk(e.message_zh()));
        }
    }

    assert!(contains_cjk(VocoderError::InvalidBandIndex.message_zh()));
    assert!(contains_cjk(VocoderError::InvalidMatrixWeight.message_zh()));
    assert!(contains_cjk(VocoderError::InvalidBandGain.message_zh()));
    assert!(contains_cjk(VocoderError::BlockLengthMismatch.message_zh()));
}

#[test]
fn band_center_spacing_modes_are_monotonic() {
    let modes = [
        BandSpacingMode::Logarithmic,
        BandSpacingMode::Erb,
        BandSpacingMode::Mel,
    ];
    for mode in modes {
        let freqs = compute_band_centers(16, 100.0, 8_000.0, mode);
        assert!((freqs[0] - 100.0).abs() < 1.0);
        assert!((freqs[15] - 8_000.0).abs() < 1.0);
        let mut idx = 1;
        while idx < 16 {
            assert!(freqs[idx] > freqs[idx - 1]);
            idx += 1;
        }
        assert!(contains_cjk(mode.label_zh()));
    }
}

#[test]
fn presets_initialize_and_report_valid_telemetry() {
    let presets = [
        VocoderPreset::ClassicRobot16,
        VocoderPreset::CrispVocal12,
        VocoderPreset::WarmAnalog24,
        VocoderPreset::BassTalker8,
    ];
    for preset in presets {
        let dsp_res = VocoderChannelBankDsp::from_preset(preset, 48_000.0);
        assert!(dsp_res.is_ok());
        assert!(contains_cjk(preset.label_zh()));
        if let Ok(mut dsp) = dsp_res {
            let out = dsp.process_sample(0.2, 0.3);
            assert!(out.is_finite());
            let tel = dsp.telemetry();
            assert_eq!(tel.processed_frames, 1);
            assert_eq!(tel.active_bands, dsp.config().band_count);
            assert!(tel.latency_samples >= 2);
        }
    }
}

#[test]
fn silent_modulator_gates_carrier_output() {
    let dsp_res = VocoderChannelBankDsp::from_preset(VocoderPreset::ClassicRobot16, 48_000.0);
    assert!(dsp_res.is_ok());
    if let Ok(mut dsp) = dsp_res {
        let mut frame = 0;
        let mut max_abs = 0.0_f32;
        while frame < 2_048 {
            let carrier = make_sine_wave(48_000.0, 440.0, frame, 0.8);
            let out = dsp.process_sample(0.0, carrier);
            assert!(out.is_finite());
            if out.abs() > max_abs {
                max_abs = out.abs();
            }
            frame += 1;
        }
        assert!(max_abs < 1.0e-4);
        assert!(dsp.telemetry().mean_envelope < 1.0e-4);
    }
}

#[test]
fn active_modulator_imprints_envelope_onto_carrier() {
    let cfg = VocoderConfig {
        band_count: 12,
        low_freq_hz: 150.0,
        high_freq_hz: 6_000.0,
        attack_ms: 2.0,
        release_ms: 20.0,
        envelope_floor_db: -60.0,
        sibilance_enhance: 0.0,
        wet_mix: 1.0,
        ..VocoderConfig::default()
    };
    let dsp_res = VocoderChannelBankDsp::new(cfg);
    assert!(dsp_res.is_ok());
    if let Ok(mut dsp) = dsp_res {
        let mut out_energy = 0.0_f64;
        let mut frame = 0;
        while frame < 4_096 {
            let modulator = make_sine_wave(48_000.0, 1_000.0, frame, 0.9);
            let carrier = make_sine_wave(48_000.0, 1_000.0, frame, 0.9);
            let out = dsp.process_sample(modulator, carrier);
            assert!(out.is_finite());
            assert!(out.abs() <= 1.0);
            if frame >= 1_024 {
                out_energy += (out as f64) * (out as f64);
            }
            frame += 1;
        }
        let tel = dsp.telemetry();
        assert!(out_energy > 10.0);
        assert!(tel.max_envelope > 0.05);
    }
}

#[test]
fn matrix_routing_and_formant_shift_work() {
    let cfg = VocoderConfig {
        band_count: 8,
        matrix_mode: MatrixRoutingMode::ReverseMirror,
        ..VocoderConfig::default()
    };
    let dsp_res = VocoderChannelBankDsp::new(cfg);
    assert!(dsp_res.is_ok());
    if let Ok(mut dsp) = dsp_res {
        assert_eq!(dsp.matrix_weight(0, 7), Ok(1.0));
        assert_eq!(dsp.matrix_weight(7, 0), Ok(1.0));
        assert_eq!(dsp.matrix_weight(0, 0), Ok(0.0));

        assert!(dsp.set_matrix_weight(0, 3, 0.75).is_ok());
        assert_eq!(dsp.matrix_weight(0, 3), Ok(0.75));
        assert_eq!(dsp.config().matrix_mode, MatrixRoutingMode::Custom);
        assert_eq!(
            dsp.set_matrix_weight(10, 0, 0.5),
            Err(VocoderError::InvalidBandIndex)
        );
        assert_eq!(
            dsp.set_matrix_weight(0, 0, 5.0),
            Err(VocoderError::InvalidMatrixWeight)
        );
        assert_eq!(
            dsp.set_band_gain_db(0, 48.0),
            Err(VocoderError::InvalidBandGain)
        );
        assert!(dsp.set_band_mute(0, true).is_ok());
    }

    let shift_cfg = VocoderConfig {
        band_count: 8,
        matrix_mode: MatrixRoutingMode::FormantShift,
        formant_shift_semitones: 12.0,
        ..VocoderConfig::default()
    };
    let shift_res = VocoderChannelBankDsp::new(shift_cfg);
    assert!(shift_res.is_ok());
    if let Ok(shift_dsp) = shift_res {
        let mut row_sum = 0.0_f32;
        let mut c = 0;
        while c < 8 {
            if let Ok(w) = shift_dsp.matrix_weight(0, c) {
                row_sum += w;
            }
            c += 1;
        }
        assert!((row_sum - 1.0).abs() < 1.0e-5);
    }
}

#[test]
fn freeze_bypass_reset_and_nan_sanitization() {
    let dsp_res = VocoderChannelBankDsp::from_preset(VocoderPreset::ClassicRobot16, 48_000.0);
    assert!(dsp_res.is_ok());
    if let Ok(mut dsp) = dsp_res {
        let mut frame = 0;
        while frame < 512 {
            let m = make_sine_wave(48_000.0, 800.0, frame, 0.8);
            let c = make_sine_wave(48_000.0, 800.0, frame, 0.8);
            let _ = dsp.process_sample(m, c);
            frame += 1;
        }
        let before_freeze = dsp.telemetry().band_envelopes;
        dsp.set_freeze_envelope(true);
        let mut silent_frame = 0;
        while silent_frame < 256 {
            let _ = dsp.process_sample(0.0, 0.2);
            silent_frame += 1;
        }
        let after_freeze = dsp.telemetry().band_envelopes;
        assert_eq!(before_freeze, after_freeze);

        let nan_out = dsp.process_sample(f32::NAN, f32::INFINITY);
        assert!(nan_out.is_finite());

        dsp.set_bypass(true);
        let bypassed = dsp.process_sample(0.9, -0.35);
        assert!((bypassed + 0.35).abs() < 1.0e-6);

        dsp.reset();
        let reset_tel = dsp.telemetry();
        assert_eq!(reset_tel.processed_frames, 0);
        assert_eq!(reset_tel.output_peak_abs, 0.0);
        assert_eq!(reset_tel.soft_clip_count, 0);
    }
}

#[test]
fn block_processing_and_stereo_helper() {
    let dsp_res = VocoderChannelBankDsp::from_preset(VocoderPreset::CrispVocal12, 48_000.0);
    assert!(dsp_res.is_ok());
    if let Ok(mut dsp) = dsp_res {
        let modulator = [0.4_f32; 16];
        let carrier = [0.5_f32; 16];
        let mut output = [0.0_f32; 16];
        assert!(dsp.process_block(&modulator, &carrier, &mut output).is_ok());
        for sample in output {
            assert!(sample.is_finite());
        }
        let mut short_out = [0.0_f32; 8];
        assert_eq!(
            dsp.process_block(&modulator, &carrier, &mut short_out),
            Err(VocoderError::BlockLengthMismatch)
        );
        let (l, r) = dsp.process_stereo_sample(0.3, 0.5, 0.2, 0.4);
        assert_eq!(l, r);
        assert!(l.is_finite());
    }
}

#[test]
fn math_helpers_accuracy_and_bounds() {
    assert!((approx_sin(0.0)).abs() < 1.0e-9);
    assert!((approx_sin(HALF_PI) - 1.0).abs() < 1.0e-6);
    assert!((approx_cos(0.0) - 1.0).abs() < 1.0e-6);
    assert!((approx_exp(0.0) - 1.0).abs() < 1.0e-7);
    assert!((approx_ln(1.0)).abs() < 1.0e-9);
    assert!((approx_sqrt(9.0) - 3.0).abs() < 1.0e-9);
    assert!((approx_tanh(0.0)).abs() < 1.0e-7);
    assert!((approx_tanh(20.0) - 1.0).abs() < 1.0e-9);
    assert!((db_to_linear(0.0) - 1.0).abs() < 1.0e-6);
    assert!((linear_to_db(1.0)).abs() < 1.0e-6);
    assert!((approx_pow(2.0, 3.0) - 8.0).abs() < 1.0e-5);
}
