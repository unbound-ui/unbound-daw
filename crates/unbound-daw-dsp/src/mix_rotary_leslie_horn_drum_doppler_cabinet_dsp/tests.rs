use super::*;

fn make_sine_sample(freq_hz: f32, sample_rate: f32, index: usize, amp: f32) -> f32 {
    let phase = TAU * freq_hz * (index as f32) / sample_rate;
    amp * sin_f32(phase)
}

#[test]
fn pure_math_primitives_accuracy() {
    assert!(abs_f32(sqrt_f32(4.0) - 2.0) < 1.0e-5);
    assert!(abs_f32(sqrt_f32(9.0) - 3.0) < 1.0e-5);
    assert_eq!(sqrt_f32(0.0), 0.0);
    assert_eq!(sqrt_f32(-5.0), 0.0);
    assert!(abs_f32(sin_f32(0.0)) < 1.0e-5);
    assert!(abs_f32(sin_f32(HALF_PI) - 1.0) < 1.0e-4);
    assert!(abs_f32(cos_f32(0.0) - 1.0) < 1.0e-5);
    assert!(abs_f32(cos_f32(PI) + 1.0) < 1.0e-4);
    assert!(abs_f32(tan_f32(0.0)) < 1.0e-5);
    assert!(abs_f32(exp_f32(0.0) - 1.0) < 1.0e-5);
    assert!(abs_f32(ln_f32(1.0)) < 1.0e-5);
    assert!(abs_f32(log10_f32(100.0) - 2.0) < 1.0e-4);
    assert!(abs_f32(db_to_gain(0.0) - 1.0) < 1.0e-4);
    assert!(abs_f32(gain_to_db(db_to_gain(-6.0)) + 6.0) < 1.0e-2);
    assert!(abs_f32(tanh_f32(0.0)) < 1.0e-5);
    assert!(tanh_f32(8.0) > 0.99);
    assert!(tanh_f32(-8.0) < -0.99);
}

#[test]
fn all_cabinet_presets_validate_and_have_chinese_names() {
    let models = RotaryPresetLibrary::all_models();
    assert_eq!(models.len(), 5);
    for model in models {
        let name = RotaryPresetLibrary::model_name(model);
        assert!(!name.is_empty());
        let cfg = RotaryPresetLibrary::preset_config(48_000.0, model);
        assert!(cfg.is_ok());
        if let Ok(c) = cfg {
            assert!(c.validate().is_ok());
            assert!(RotaryLeslieEngine::new(c).is_ok());
        }
    }
}

#[test]
fn invalid_config_parameters_return_chinese_errors() {
    let base = RotaryPresetLibrary::preset_config(48_000.0, CabinetModel::Classic122);
    assert!(base.is_ok());
    let Ok(cfg) = base else {
        return;
    };

    let mut bad_sr = cfg;
    bad_sr.sample_rate = 4_000.0;
    assert_eq!(bad_sr.validate(), Err(RotaryError::InvalidSampleRate));
    assert!(!RotaryError::InvalidSampleRate.as_str().is_ascii());

    let mut bad_xo = cfg;
    bad_xo.crossover_freq_hz = 100.0;
    assert_eq!(bad_xo.validate(), Err(RotaryError::InvalidCrossoverFreq));

    let mut bad_speed = cfg;
    bad_speed.horn.fast_hz = 0.2;
    assert_eq!(bad_speed.validate(), Err(RotaryError::InvalidRotorSpeed));

    let mut bad_acc = cfg;
    bad_acc.drum.spin_up_sec = 0.01;
    assert_eq!(bad_acc.validate(), Err(RotaryError::InvalidAcceleration));

    let mut bad_dop = cfg;
    bad_dop.doppler_depth = 3.0;
    assert_eq!(bad_dop.validate(), Err(RotaryError::InvalidDopplerDepth));

    let mut bad_mic = cfg;
    bad_mic.horn_mics.distance_m = 0.01;
    assert_eq!(bad_mic.validate(), Err(RotaryError::InvalidMicGeometry));

    let mut bad_cab = cfg;
    bad_cab.cabinet.modes[0].q = 40.0;
    assert_eq!(
        bad_cab.validate(),
        Err(RotaryError::InvalidCabinetResonance)
    );

    let mut bad_drive = cfg;
    bad_drive.preamp.drive_db = 42.0;
    assert_eq!(bad_drive.validate(), Err(RotaryError::InvalidDriveAmount));

    let mut bad_width = cfg;
    bad_width.stereo_width = 2.5;
    assert_eq!(bad_width.validate(), Err(RotaryError::InvalidStereoWidth));

    let mut bad_mix = cfg;
    bad_mix.dry_wet_mix = -0.2;
    assert_eq!(bad_mix.validate(), Err(RotaryError::InvalidDryWetMix));

    let mut bad_gain = cfg;
    bad_gain.output_gain_db = 30.0;
    assert_eq!(bad_gain.validate(), Err(RotaryError::InvalidOutputGain));

    let mut bad_bal = cfg;
    bad_bal.horn_drum_balance_db = -30.0;
    assert_eq!(bad_bal.validate(), Err(RotaryError::InvalidBalance));
}

#[test]
fn horn_accelerates_faster_than_drum_from_slow_to_fast() {
    let engine_res = RotaryLeslieEngine::from_preset(48_000.0, CabinetModel::Classic122);
    assert!(engine_res.is_ok());
    let Ok(mut engine) = engine_res else {
        return;
    };

    let init_horn_rpm = engine.horn_rpm();
    let init_drum_rpm = engine.drum_rpm();
    engine.set_speed_mode(SpeedMode::Tremolo);

    let horn_target = engine.config().horn.fast_hz * 60.0;
    let drum_target = engine.config().drum.fast_hz * 60.0;

    for i in 0..48_000 {
        let s = make_sine_sample(440.0, 48_000.0, i, 0.25);
        assert!(engine.process_sample_mono(s).is_ok());
    }

    let horn_progress = (engine.horn_rpm() - init_horn_rpm) / (horn_target - init_horn_rpm);
    let drum_progress = (engine.drum_rpm() - init_drum_rpm) / (drum_target - init_drum_rpm);
    assert!(horn_progress > 0.75);
    assert!(drum_progress > 0.15);
    assert!(horn_progress > drum_progress + 0.25);
}

#[test]
fn brake_hold_converges_near_target_angle() {
    let engine_res = RotaryLeslieEngine::from_preset(48_000.0, CabinetModel::Classic122);
    assert!(engine_res.is_ok());
    let Ok(mut engine) = engine_res else {
        return;
    };

    engine.set_brake_position(BrakePosition::FrontCenter);
    engine.set_speed_mode(SpeedMode::BrakeHold);

    for _ in 0..192_000 {
        assert!(engine.process_sample_mono(0.0).is_ok());
    }

    assert!(engine.horn_rpm() < 5.0);
    let err = abs_f32(wrap_phase_signed(engine.horn_angle_rad()));
    assert!(err < 0.15);
}

#[test]
fn toggle_fast_slow_switches_speed_modes() {
    let engine_res = RotaryLeslieEngine::from_preset(48_000.0, CabinetModel::Classic147);
    assert!(engine_res.is_ok());
    let Ok(mut engine) = engine_res else {
        return;
    };

    assert_eq!(engine.config().speed_mode, SpeedMode::Chorale);
    engine.toggle_fast_slow();
    assert_eq!(engine.config().speed_mode, SpeedMode::Tremolo);
    engine.toggle_fast_slow();
    assert_eq!(engine.config().speed_mode, SpeedMode::Chorale);
}

#[test]
fn stereo_processing_produces_finite_modulated_output() {
    let engine_res = RotaryLeslieEngine::from_preset(48_000.0, CabinetModel::VintageRock);
    assert!(engine_res.is_ok());
    let Ok(mut engine) = engine_res else {
        return;
    };

    let mut diff_energy = 0.0;
    let mut total_energy = 0.0;
    for i in 0..24_000 {
        let s = make_sine_sample(523.25, 48_000.0, i, 0.35);
        let res = engine.process_sample_mono(s);
        assert!(res.is_ok());
        if let Ok((l, r)) = res {
            assert!(is_finite_f32(l) && is_finite_f32(r));
            let d = l - r;
            diff_energy += d * d;
            total_energy += l * l + r * r;
        }
    }

    assert!(total_energy > 10.0);
    assert!(diff_energy > 0.5);
}

#[test]
fn bypass_passes_input_unchanged() {
    let engine_res = RotaryLeslieEngine::from_preset(48_000.0, CabinetModel::StudioClean);
    assert!(engine_res.is_ok());
    let Ok(mut engine) = engine_res else {
        return;
    };

    engine.set_bypass(true);
    for i in 0..128 {
        let l = make_sine_sample(220.0, 48_000.0, i, 0.4);
        let r = make_sine_sample(330.0, 48_000.0, i, 0.3);
        let res = engine.process_sample_stereo(l, r);
        assert_eq!(res, Ok((l, r)));
    }
}

#[test]
fn non_finite_input_is_rejected() {
    let engine_res = RotaryLeslieEngine::from_preset(48_000.0, CabinetModel::Classic122);
    assert!(engine_res.is_ok());
    let Ok(mut engine) = engine_res else {
        return;
    };

    assert_eq!(
        engine.process_sample_stereo(f32::NAN, 0.0),
        Err(RotaryError::NonFiniteInput)
    );
    assert_eq!(
        engine.process_sample_stereo(0.0, f32::INFINITY),
        Err(RotaryError::NonFiniteInput)
    );
}

#[test]
fn block_and_interleaved_apis_validate_and_match() {
    let engine_res = RotaryLeslieEngine::from_preset(48_000.0, CabinetModel::Compact145);
    assert!(engine_res.is_ok());
    let Ok(mut engine_a) = engine_res else {
        return;
    };
    let engine_res_b = RotaryLeslieEngine::from_preset(48_000.0, CabinetModel::Compact145);
    assert!(engine_res_b.is_ok());
    let Ok(mut engine_b) = engine_res_b else {
        return;
    };

    let mut in_l = [0.0; 64];
    let mut in_r = [0.0; 64];
    let mut out_l = [0.0; 64];
    let mut out_r = [0.0; 64];
    let mut interleaved_in = [0.0; 128];
    let mut interleaved_out = [0.0; 128];

    for i in 0..64 {
        let s = make_sine_sample(660.0, 48_000.0, i, 0.2);
        in_l[i] = s;
        in_r[i] = s;
        interleaved_in[i * 2] = s;
        interleaved_in[i * 2 + 1] = s;
    }

    assert_eq!(
        engine_a.process_block_stereo(&in_l, &in_r, &mut out_l, &mut out_r),
        Ok(64)
    );
    assert_eq!(
        engine_b.process_interleaved_stereo(&interleaved_in, &mut interleaved_out),
        Ok(64)
    );

    for i in 0..64 {
        assert!(abs_f32(out_l[i] - interleaved_out[i * 2]) < 1.0e-6);
        assert!(abs_f32(out_r[i] - interleaved_out[i * 2 + 1]) < 1.0e-6);
    }

    let mut short_out = [0.0; 32];
    assert_eq!(
        engine_a.process_block_stereo(&in_l, &in_r, &mut short_out, &mut out_r),
        Err(RotaryError::InvalidBlockSize)
    );
    assert_eq!(
        engine_a.process_block_mono_to_stereo(&in_l, &mut short_out, &mut out_r),
        Err(RotaryError::InvalidBlockSize)
    );
    assert_eq!(
        engine_a.process_interleaved_stereo(&interleaved_in[..3], &mut interleaved_out[..3]),
        Err(RotaryError::InvalidBlockSize)
    );
}

#[test]
fn telemetry_and_diagnostic_snapshot_track_state() {
    let engine_res = RotaryLeslieEngine::from_preset(48_000.0, CabinetModel::Classic122);
    assert!(engine_res.is_ok());
    let Ok(mut engine) = engine_res else {
        return;
    };

    for i in 0..8_000 {
        let s = make_sine_sample(1_000.0, 48_000.0, i, 0.3);
        assert!(engine.process_sample_mono(s).is_ok());
    }

    let snap = engine.diagnostic_snapshot();
    assert_eq!(snap.model, CabinetModel::Classic122);
    assert_eq!(snap.model_name, "经典木箱 122");
    assert_eq!(snap.telemetry.frames_processed, 8_000);
    assert!(snap.telemetry.horn_rpm > 10.0);
    assert!(snap.telemetry.drum_rpm > 10.0);
    assert!(snap.telemetry.peak_left_db > -60.0);
    assert!(snap.telemetry.horn_energy_ratio > 0.0 && snap.telemetry.horn_energy_ratio <= 1.0);
    let hist = engine.telemetry_history();
    assert!(hist.count >= 4);
}

#[test]
fn reset_clears_accumulated_telemetry_and_buffers() {
    let engine_res = RotaryLeslieEngine::from_preset(48_000.0, CabinetModel::VintageRock);
    assert!(engine_res.is_ok());
    let Ok(mut engine) = engine_res else {
        return;
    };

    for i in 0..4_000 {
        let s = make_sine_sample(440.0, 48_000.0, i, 0.4);
        assert!(engine.process_sample_mono(s).is_ok());
    }
    assert_eq!(engine.telemetry().frames_processed, 4_000);

    engine.reset();
    let t = engine.telemetry();
    assert_eq!(t.frames_processed, 0);
    assert!(!t.clipped);
    assert_eq!(engine.telemetry_history().count, 0);
}

#[test]
fn runtime_setters_validate_and_update_config() {
    let engine_res = RotaryLeslieEngine::from_preset(48_000.0, CabinetModel::Classic122);
    assert!(engine_res.is_ok());
    let Ok(mut engine) = engine_res else {
        return;
    };

    assert!(engine.set_dry_wet(0.5).is_ok());
    assert_eq!(engine.set_dry_wet(1.5), Err(RotaryError::InvalidDryWetMix));
    assert!(engine.set_output_gain_db(-3.0).is_ok());
    assert_eq!(
        engine.set_output_gain_db(24.0),
        Err(RotaryError::InvalidOutputGain)
    );
    assert!(engine.set_drive_db(12.0).is_ok());
    assert_eq!(
        engine.set_drive_db(-1.0),
        Err(RotaryError::InvalidDriveAmount)
    );
    assert!(engine.set_doppler_depth(1.4).is_ok());
    assert_eq!(
        engine.set_doppler_depth(2.5),
        Err(RotaryError::InvalidDopplerDepth)
    );
    assert!(engine.set_stereo_width(1.5).is_ok());
    assert_eq!(
        engine.set_stereo_width(-0.1),
        Err(RotaryError::InvalidStereoWidth)
    );
    assert!(abs_f32(engine.config().dry_wet_mix - 0.5) < 1.0e-6);
    assert!(abs_f32(engine.config().output_gain_db + 3.0) < 1.0e-6);
    assert!(abs_f32(engine.config().preamp.drive_db - 12.0) < 1.0e-6);
    assert!(abs_f32(engine.config().doppler_depth - 1.4) < 1.0e-6);
    assert!(abs_f32(engine.config().stereo_width - 1.5) < 1.0e-6);
}

#[test]
fn crossover_separates_low_and_high_frequency_energy() {
    let mut xo = LinkwitzRileyCrossover::new(48_000.0, 800.0, CrossoverSlope::Lr24);
    let mut low_band_low_sig = 0.0;
    let mut high_band_low_sig = 0.0;
    for i in 0..4_800 {
        let s = make_sine_sample(120.0, 48_000.0, i, 0.5);
        let (l, h) = xo.split(s);
        if i > 1_200 {
            low_band_low_sig += l * l;
            high_band_low_sig += h * h;
        }
    }
    assert!(low_band_low_sig > high_band_low_sig * 50.0);

    xo.reset();
    let mut low_band_high_sig = 0.0;
    let mut high_band_high_sig = 0.0;
    for i in 0..4_800 {
        let s = make_sine_sample(4_000.0, 48_000.0, i, 0.5);
        let (l, h) = xo.split(s);
        if i > 1_200 {
            low_band_high_sig += l * l;
            high_band_high_sig += h * h;
        }
    }
    assert!(high_band_high_sig > low_band_high_sig * 50.0);
}

#[test]
fn polar_pattern_responses_match_expected_directions() {
    assert!(abs_f32(MicPolarPattern::Omni.gain_for_cos_angle(-1.0) - 1.0) < 1.0e-5);
    assert!(abs_f32(MicPolarPattern::Cardioid.gain_for_cos_angle(1.0) - 1.0) < 1.0e-5);
    assert!(abs_f32(MicPolarPattern::Cardioid.gain_for_cos_angle(-1.0)) < 1.0e-5);
    assert!(abs_f32(MicPolarPattern::FigureEight.gain_for_cos_angle(0.0)) < 1.0e-5);
    assert!(abs_f32(MicPolarPattern::FigureEight.gain_for_cos_angle(-1.0) - 1.0) < 1.0e-5);
}

#[test]
fn lagrange_interpolation_matches_linear_ramp_exactly() {
    let v = lagrange4_interp(1.0, 2.0, 3.0, 4.0, 0.37);
    assert!(abs_f32(v - 2.37) < 1.0e-4);
    let v0 = lagrange4_interp(10.0, 20.0, 30.0, 40.0, 0.0);
    assert!(abs_f32(v0 - 20.0) < 1.0e-4);
}
