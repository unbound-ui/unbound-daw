use super::*;

fn make_sawtooth(freq_hz: f64, sample_rate_hz: f64, len: usize, amp: f64) -> [f64; 512] {
    let mut buf = [0.0; 512];
    let n = len.min(512);
    let mut phase = 0.0;
    let inc = freq_hz / sample_rate_hz;
    let mut i = 0;
    while i < n {
        buf[i] = (phase * 2.0 - 1.0) * amp;
        phase += inc;
        if phase >= 1.0 {
            phase -= 1.0;
        }
        i += 1;
    }
    buf
}

fn make_sine(freq_hz: f64, sample_rate_hz: f64, len: usize, amp: f64) -> [f64; 512] {
    let mut buf = [0.0; 512];
    let n = len.min(512);
    let mut i = 0;
    while i < n {
        let t = i as f64 / sample_rate_hz;
        buf[i] = sin_f64(TWO_PI * freq_hz * t) * amp;
        i += 1;
    }
    buf
}

fn rms_energy(buf: &[f64]) -> f64 {
    let mut sum = 0.0;
    let mut i = 0;
    while i < buf.len() {
        sum += buf[i] * buf[i];
        i += 1;
    }
    sqrt_f64(sum / max_f64(buf.len() as f64, 1.0))
}

#[test]
fn math_primitives_accuracy() {
    assert!(abs_f64(sqrt_f64(4.0) - 2.0) < 1.0e-10);
    assert!(abs_f64(sqrt_f64(2.0) - core::f64::consts::SQRT_2) < 1.0e-10);
    assert!(abs_f64(sqrt_f64(0.0)) < 1.0e-12);
    assert!(abs_f64(sqrt_f64(-3.0)) < 1.0e-12);

    assert!(abs_f64(sin_f64(0.0)) < 1.0e-12);
    assert!(abs_f64(sin_f64(HALF_PI) - 1.0) < 1.0e-9);
    assert!(abs_f64(cos_f64(0.0) - 1.0) < 1.0e-12);
    assert!(abs_f64(cos_f64(PI) + 1.0) < 1.0e-9);
    assert!(abs_f64(tan_f64(PI * 0.25) - 1.0) < 1.0e-9);

    assert!(abs_f64(exp_f64(0.0) - 1.0) < 1.0e-12);
    assert!(abs_f64(exp_f64(LN_2) - 2.0) < 1.0e-8);
    assert!(abs_f64(ln_f64(1.0)) < 1.0e-12);
    assert!(abs_f64(ln_f64(exp_f64(1.5)) - 1.5) < 1.0e-8);

    assert!(abs_f64(db_to_linear(0.0) - 1.0) < 1.0e-9);
    assert!(abs_f64(db_to_linear(-6.0) - 0.501187) < 1.0e-4);
    assert!(abs_f64(linear_to_db(db_to_linear(-12.0)) + 12.0) < 1.0e-5);
    assert!(abs_f64(semitones_to_ratio(12.0) - 2.0) < 1.0e-6);
    assert!(abs_f64(semitones_to_ratio(-12.0) - 0.5) < 1.0e-6);

    assert!(abs_f64(tanh_f64(0.0)) < 1.0e-12);
    assert!(abs_f64(tanh_f64(25.0) - 1.0) < 1.0e-12);
    assert!(abs_f64(tanh_f64(-25.0) + 1.0) < 1.0e-12);
}

#[test]
fn sanitize_and_interpolation_helpers() {
    assert_eq!(sanitize_sample(f64::NAN), 0.0);
    assert_eq!(sanitize_sample(f64::INFINITY), 0.0);
    assert_eq!(sanitize_sample(1.0e-30), 0.0);
    assert_eq!(sanitize_sample(0.25), 0.25);

    assert_eq!(floor_f64(2.9), 2.0);
    assert_eq!(floor_f64(-0.2), -1.0);
    assert_eq!(floor_f64(-2.0), -2.0);

    let y = lagrange3_interp(0.0, 1.0, 2.0, 3.0, 0.5);
    assert!(abs_f64(y - 1.5) < 1.0e-9);
}

#[test]
fn error_messages_are_chinese() {
    let errors = [
        TalkboxError::InvalidSampleRate,
        TalkboxError::InvalidBlockSize,
        TalkboxError::InvalidTubeGeometry,
        TalkboxError::InvalidDriverConfig,
        TalkboxError::InvalidFormantConfig,
        TalkboxError::InvalidVowelIndex,
        TalkboxError::InvalidMorphPosition,
        TalkboxError::InvalidCrossSectionCount,
        TalkboxError::InvalidCrossSectionArea,
        TalkboxError::InvalidModulationSlot,
        TalkboxError::InvalidModulationConfig,
        TalkboxError::InvalidBreathConfig,
        TalkboxError::InvalidDryWetMix,
        TalkboxError::InvalidOutputGain,
        TalkboxError::InvalidDcBlockFrequency,
        TalkboxError::InvalidLimiterThreshold,
        TalkboxError::NonFiniteInput,
        TalkboxError::BufferLengthMismatch,
    ];
    let mut i = 0;
    while i < errors.len() {
        let msg = errors[i].message_zh();
        assert!(!msg.is_empty());
        assert!(!msg.is_ascii());
        i += 1;
    }
}

#[test]
fn vowel_preset_lookup_and_names() {
    let mut i = 0;
    while i < VOWEL_PRESET_COUNT {
        let res = VowelPreset::from_index(i);
        assert!(res.is_ok());
        if let Ok(preset) = res {
            assert_eq!(preset.index(), i);
            assert!(!preset.name_zh().is_ascii());
            let (x, y) = preset.morph_coords();
            assert!((0.0..=1.0).contains(&x));
            assert!((0.0..=1.0).contains(&y));
            let formants = preset.default_formants();
            assert!(formants[0].freq_hz < formants[1].freq_hz);
            assert!(formants[1].freq_hz < formants[2].freq_hz);
        }
        i += 1;
    }
    assert_eq!(
        VowelPreset::from_index(VOWEL_PRESET_COUNT),
        Err(TalkboxError::InvalidVowelIndex)
    );
}

#[test]
fn config_validation_rejects_invalid_ranges() {
    let sr = 48_000.0;
    assert!(TalkboxConfig::default().validate(sr).is_ok());
    assert!(TalkboxConfig::classic_funk().validate(sr).is_ok());
    assert!(TalkboxConfig::silky_synth_choir().validate(sr).is_ok());
    assert!(TalkboxConfig::robotic_tube_lead().validate(sr).is_ok());

    assert_eq!(
        validate_sample_rate(1_000.0),
        Err(TalkboxError::InvalidSampleRate)
    );
    assert_eq!(
        validate_sample_rate(500_000.0),
        Err(TalkboxError::InvalidSampleRate)
    );

    let mut bad_tube = TalkboxConfig::default();
    bad_tube.tube.length_m = 0.05;
    assert_eq!(
        bad_tube.validate(sr),
        Err(TalkboxError::InvalidTubeGeometry)
    );

    let mut bad_driver = TalkboxConfig::default();
    bad_driver.driver.drive_db = 45.0;
    assert_eq!(
        bad_driver.validate(sr),
        Err(TalkboxError::InvalidDriverConfig)
    );

    let mut bad_morph = TalkboxConfig::default();
    bad_morph.morph.morph_x = 1.5;
    assert_eq!(
        bad_morph.validate(sr),
        Err(TalkboxError::InvalidMorphPosition)
    );

    let mut bad_tract = TalkboxConfig::default();
    bad_tract.tract.section_count = 2;
    assert_eq!(
        bad_tract.validate(sr),
        Err(TalkboxError::InvalidCrossSectionCount)
    );

    let mut bad_area = TalkboxConfig::default();
    bad_area.tract.area_profile[1] = 0.0;
    assert_eq!(
        bad_area.validate(sr),
        Err(TalkboxError::InvalidCrossSectionArea)
    );

    let mut bad_mix = TalkboxConfig::default();
    bad_mix.mix.dry_wet = -0.1;
    assert_eq!(bad_mix.validate(sr), Err(TalkboxError::InvalidDryWetMix));
}

#[test]
fn morphed_formants_and_reflections_behave_smoothly() {
    let corners = [
        VowelPreset::Ah,
        VowelPreset::Ee,
        VowelPreset::Oh,
        VowelPreset::Oo,
    ];
    let f_ah = compute_morphed_formants(0.0, 0.0, 0.0, 1.0, corners, 48_000.0);
    let f_mid = compute_morphed_formants(0.5, 0.0, 0.0, 1.0, corners, 48_000.0);
    let f_ee = compute_morphed_formants(1.0, 0.0, 0.0, 1.0, corners, 48_000.0);

    assert!(abs_f64(f_ah[0].freq_hz - VowelPreset::Ah.default_formants()[0].freq_hz) < 1.0);
    assert!(abs_f64(f_ee[0].freq_hz - VowelPreset::Ee.default_formants()[0].freq_hz) < 1.0);
    assert!(f_mid[0].freq_hz < f_ah[0].freq_hz && f_mid[0].freq_hz > f_ee[0].freq_hz);
    assert!(f_mid[1].freq_hz > f_ah[1].freq_hz && f_mid[1].freq_hz < f_ee[1].freq_hz);

    let f_up = compute_morphed_formants(0.0, 0.0, 12.0, 1.0, corners, 48_000.0);
    assert!(abs_f64(f_up[0].freq_hz / f_ah[0].freq_hz - 2.0) < 0.01);

    let areas = compute_morphed_area_profile(0.5, 0.5, corners);
    let refl = compute_reflection_coefficients(&areas, 8);
    let mut i = 0;
    while i < 7 {
        assert!(refl[i] > -0.95 && refl[i] < 0.95);
        i += 1;
    }
}

#[test]
fn tube_physics_temperature_and_delay() {
    let mut cfg = TubeGeometryConfig::default();
    cfg.length_m = 1.0;
    cfg.air_temp_c = 20.0;
    let c20 = speed_of_sound_m_s(20.0);
    assert!(abs_f64(cfg.delay_ms() - (1_000.0 / c20)) < 1.0e-6);
    assert!(abs_f64(cfg.fundamental_hz() - (c20 * 0.5)) < 1.0e-6);

    cfg.air_temp_c = 35.0;
    assert!(cfg.fundamental_hz() > c20 * 0.5);
}

#[test]
fn dsp_processes_all_topologies_cleanly() {
    let sr = 48_000.0;
    let input = make_sawtooth(110.0, sr, 512, 0.45);
    let topologies = [
        VocalTractTopology::KellyLochbaum,
        VocalTractTopology::ParallelFormantBank,
        VocalTractTopology::HybridTubeFormant,
    ];

    let mut t = 0;
    while t < topologies.len() {
        let mut cfg = TalkboxConfig::default();
        cfg.tract.topology = topologies[t];
        let mut dsp = match TalkboxFormantTubeMorphDsp::new(sr, cfg) {
            Ok(d) => d,
            Err(_) => {
                assert!(false);
                return;
            }
        };
        let mut output = [0.0; 512];
        let tel = dsp.process_block(&input, &mut output);
        assert!(tel.is_ok());
        if let Ok(info) = tel {
            assert_eq!(info.processed_frames, 512);
            assert!(info.rms_out_db > -60.0);
            assert!(info.effective_tube_delay_ms > 0.5);
        }
        let mut i = 0;
        while i < 512 {
            assert!(output[i].is_finite());
            assert!(abs_f64(output[i]) <= 1.0);
            i += 1;
        }
        assert!(rms_energy(&output) > 0.005);
        t += 1;
    }
}

#[test]
fn dry_wet_zero_passes_dry_signal() {
    let sr = 48_000.0;
    let mut cfg = TalkboxConfig::default();
    cfg.mix.dry_wet = 0.0;
    cfg.mix.output_gain_db = 0.0;
    cfg.mix.dc_block_hz = 10.0;
    let mut dsp = match TalkboxFormantTubeMorphDsp::new(sr, cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let input = make_sine(440.0, sr, 256, 0.3);
    let mut output = [0.0; 256];
    let res = dsp.process_block(&input[..256], &mut output);
    assert!(res.is_ok());
    let mut diff_sum = 0.0;
    let mut i = 64;
    while i < 256 {
        diff_sum += abs_f64(output[i] - input[i]);
        i += 1;
    }
    let avg_diff = diff_sum / 192.0;
    assert!(avg_diff < 0.015);
}

#[test]
fn stereo_processing_and_width_create_difference() {
    let sr = 48_000.0;
    let mut cfg = TalkboxConfig::default();
    cfg.mix.stereo_width = 1.4;
    let mut dsp = match TalkboxFormantTubeMorphDsp::new(sr, cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let input = make_sawtooth(146.83, sr, 512, 0.4);
    let mut out_l = [0.0; 512];
    let mut out_r = [0.0; 512];
    let res = dsp.process_stereo_block(&input, &input, &mut out_l, &mut out_r);
    assert!(res.is_ok());
    let mut side_energy = 0.0;
    let mut i = 0;
    while i < 512 {
        let d = out_l[i] - out_r[i];
        side_energy += d * d;
        i += 1;
    }
    assert!(sqrt_f64(side_energy / 512.0) > 1.0e-4);
}

#[test]
fn block_f32_and_error_guards() {
    let sr = 44_100.0;
    let mut dsp = match TalkboxFormantTubeMorphDsp::new(sr, TalkboxConfig::default()) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let in_f32 = [0.1f32; 64];
    let mut out_f32 = [0.0f32; 64];
    assert!(dsp.process_block_f32(&in_f32, &mut out_f32).is_ok());

    let mut short_out = [0.0f64; 32];
    let in_64 = [0.1f64; 64];
    assert_eq!(
        dsp.process_block(&in_64, &mut short_out),
        Err(TalkboxError::BufferLengthMismatch)
    );

    let empty_in = [0.0f64; 0];
    let mut empty_out = [0.0f64; 0];
    assert_eq!(
        dsp.process_block(&empty_in, &mut empty_out),
        Err(TalkboxError::InvalidBlockSize)
    );

    let mut nan_in = [0.1f64; 16];
    nan_in[5] = f64::NAN;
    let mut out_16 = [0.0f64; 16];
    assert_eq!(
        dsp.process_block(&nan_in, &mut out_16),
        Err(TalkboxError::NonFiniteInput)
    );
}

#[test]
fn modulation_slots_and_runtime_setters() {
    let sr = 48_000.0;
    let mut dsp = match TalkboxFormantTubeMorphDsp::new(sr, TalkboxConfig::classic_funk()) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(dsp.set_morph_xy(0.8, 0.4).is_ok());
    assert!(dsp.set_morph_xy(1.2, 0.4).is_err());
    assert!(dsp.set_formant_shift_st(3.0).is_ok());
    assert!(dsp.set_formant_shift_st(20.0).is_err());
    assert!(dsp.set_tube_length_m(1.4).is_ok());
    assert!(dsp.set_tube_length_m(5.0).is_err());
    assert!(dsp.set_dry_wet(0.7).is_ok());
    assert!(dsp.set_output_gain_db(-3.0).is_ok());
    dsp.set_vowel_preset(VowelPreset::Ee);

    let bad_slot = ModSlot {
        enabled: true,
        source: ModSource::LfoTriangle,
        target: ModTarget::FormantShift,
        depth: 0.5,
        rate_hz: 1.5,
        manual_value: 0.0,
    };
    assert_eq!(
        dsp.set_mod_slot(MAX_MOD_SLOTS, bad_slot),
        Err(TalkboxError::InvalidModulationSlot)
    );
    assert!(dsp.set_mod_slot(1, bad_slot).is_ok());

    let input = make_sawtooth(130.81, sr, 256, 0.5);
    let mut out = [0.0; 256];
    assert!(dsp.process_block(&input[..256], &mut out).is_ok());
    assert!(dsp.estimate_latency_samples() > 0);
    assert!(dsp.estimate_frequency_response_db(730.0).is_finite());

    dsp.reset();
    assert_eq!(dsp.telemetry().processed_frames, 0);
}

#[test]
fn output_limiter_protects_extreme_input() {
    let sr = 48_000.0;
    let mut cfg = TalkboxConfig::default();
    cfg.driver.drive_db = 24.0;
    cfg.mix.output_gain_db = 12.0;
    cfg.mix.limiter_threshold_db = -1.5;
    let mut dsp = match TalkboxFormantTubeMorphDsp::new(sr, cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let input = make_sawtooth(220.0, sr, 512, 2.5);
    let mut output = [0.0; 512];
    assert!(dsp.process_block(&input, &mut output).is_ok());
    let mut i = 0;
    while i < 512 {
        assert!(abs_f64(output[i]) < 1.0);
        assert!(output[i].is_finite());
        i += 1;
    }
    assert!(dsp.telemetry().limiter_gr_db < 0.0);
}

#[test]
fn sample_rate_reconfiguration_works() {
    let mut dsp = match TalkboxFormantTubeMorphDsp::new(44_100.0, TalkboxConfig::default()) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let lat_44 = dsp.estimate_latency_samples();
    assert!(dsp.set_sample_rate(96_000.0).is_ok());
    assert_eq!(dsp.sample_rate_hz(), 96_000.0);
    let lat_96 = dsp.estimate_latency_samples();
    assert!(lat_96 > lat_44 * 2);
}

#[test]
fn preset_profiles_produce_distinct_responses() {
    let sr = 48_000.0;
    let input = make_sawtooth(98.0, sr, 512, 0.45);
    let mut funk = match TalkboxFormantTubeMorphDsp::new(sr, TalkboxConfig::classic_funk()) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut choir = match TalkboxFormantTubeMorphDsp::new(sr, TalkboxConfig::silky_synth_choir()) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut out_a = [0.0; 512];
    let mut out_b = [0.0; 512];
    assert!(funk.process_block(&input, &mut out_a).is_ok());
    assert!(choir.process_block(&input, &mut out_b).is_ok());

    let mut diff = 0.0;
    let mut i = 0;
    while i < 512 {
        diff += abs_f64(out_a[i] - out_b[i]);
        i += 1;
    }
    assert!(diff / 512.0 > 0.01);
}
