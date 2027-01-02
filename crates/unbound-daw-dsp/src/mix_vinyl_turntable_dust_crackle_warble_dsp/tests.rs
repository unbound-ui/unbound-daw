use super::{
    BrakeCurveShape, BrakeState, RiaaMode, TurntableSpeed, VinylTurntableConfig, VinylTurntableDsp,
    VinylTurntableError,
};

fn build_default_dsp() -> VinylTurntableDsp {
    let cfg = VinylTurntableConfig::default();
    match VinylTurntableDsp::new(cfg) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            loop {}
        }
    }
}

#[test]
fn speed_rpm_and_rotation_rates_match_vinyl_standards() {
    assert!((TurntableSpeed::Rpm33.rpm() - 33.333333333333336).abs() < 1.0e-9);
    assert!((TurntableSpeed::Rpm45.rpm() - 45.0).abs() < 1.0e-9);
    assert!((TurntableSpeed::Rpm78.rpm() - 78.0).abs() < 1.0e-9);
    assert!(TurntableSpeed::Rpm33.rotation_hz() < TurntableSpeed::Rpm45.rotation_hz());
    assert!(TurntableSpeed::Rpm45.rotation_hz() < TurntableSpeed::Rpm78.rotation_hz());
}

#[test]
fn validation_rejects_out_of_range_parameters_with_zh_messages() {
    let mut cfg = VinylTurntableConfig::default();
    cfg.sample_rate_hz = 1000.0;
    assert_eq!(
        VinylTurntableDsp::new(cfg).err(),
        Some(VinylTurntableError::InvalidSampleRate)
    );
    assert!(
        VinylTurntableError::InvalidSampleRate
            .message_zh()
            .contains("采样率")
    );

    cfg = VinylTurntableConfig::default();
    cfg.wow_depth_ms = 50.0;
    assert_eq!(
        VinylTurntableDsp::new(cfg).err(),
        Some(VinylTurntableError::InvalidWowDepth)
    );

    cfg = VinylTurntableConfig::default();
    cfg.flutter_depth_ms = -0.1;
    assert_eq!(
        VinylTurntableDsp::new(cfg).err(),
        Some(VinylTurntableError::InvalidFlutterDepth)
    );

    cfg = VinylTurntableConfig::default();
    cfg.dust_amount = f64::NAN;
    assert_eq!(
        VinylTurntableDsp::new(cfg).err(),
        Some(VinylTurntableError::InvalidDustAmount)
    );

    cfg = VinylTurntableConfig::default();
    cfg.mono_crossover_hz = 900.0;
    assert_eq!(
        VinylTurntableDsp::new(cfg).err(),
        Some(VinylTurntableError::InvalidMonoCrossover)
    );

    cfg = VinylTurntableConfig::default();
    cfg.brake_time_ms = 5.0;
    assert_eq!(
        VinylTurntableDsp::new(cfg).err(),
        Some(VinylTurntableError::InvalidBrakeTime)
    );
}

#[test]
fn deterministic_prng_produces_identical_outputs_after_reset() {
    let mut cfg = VinylTurntableConfig::default();
    cfg.dust_amount = 0.8;
    cfg.crackle_density = 0.9;
    cfg.scratch_amount = 0.6;
    let mut dsp = match VinylTurntableDsp::new(cfg) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };

    let mut run_a_l = [0.0f64; 512];
    let mut run_a_r = [0.0f64; 512];
    for i in 0..512 {
        let s = ((i as f64) * 0.05).sin() * 0.3;
        run_a_l[i] = s;
        run_a_r[i] = -s * 0.5;
    }
    assert!(dsp.process_block(&mut run_a_l, &mut run_a_r).is_ok());

    dsp.reset();
    let mut run_b_l = [0.0f64; 512];
    let mut run_b_r = [0.0f64; 512];
    for i in 0..512 {
        let s = ((i as f64) * 0.05).sin() * 0.3;
        run_b_l[i] = s;
        run_b_r[i] = -s * 0.5;
    }
    assert!(dsp.process_block(&mut run_b_l, &mut run_b_r).is_ok());

    for i in 0..512 {
        assert!((run_a_l[i] - run_b_l[i]).abs() < 1.0e-12);
        assert!((run_a_r[i] - run_b_r[i]).abs() < 1.0e-12);
    }
}

#[test]
fn dust_crackle_and_periodic_scratch_emit_pulses() {
    let mut cfg = VinylTurntableConfig::default();
    cfg.sample_rate_hz = 16000.0;
    cfg.speed = TurntableSpeed::Rpm78;
    cfg.dust_amount = 0.9;
    cfg.crackle_density = 1.0;
    cfg.scratch_amount = 0.85;
    let mut dsp = match VinylTurntableDsp::new(cfg) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };

    for _ in 0..24000 {
        let (ol, or) = dsp.process_frame(0.0, 0.0);
        assert!(ol.is_finite());
        assert!(or.is_finite());
    }
    let tel = dsp.telemetry();
    assert!(tel.dust_pulse_count > 0);
    assert!(tel.scratch_pulse_count > 0);
    assert!(tel.peak_output > 0.0);
}

#[test]
fn brake_and_spin_up_curves_transition_speed_factor_smoothly() {
    let mut cfg = VinylTurntableConfig::default();
    cfg.sample_rate_hz = 8000.0;
    cfg.brake_time_ms = 50.0;
    cfg.spinup_time_ms = 50.0;
    cfg.brake_curve = BrakeCurveShape::SCurve;
    let mut dsp = match VinylTurntableDsp::new(cfg) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };

    assert_eq!(dsp.brake_state(), BrakeState::Running);
    dsp.trigger_brake();
    assert_eq!(dsp.brake_state(), BrakeState::Braking);

    for _ in 0..200 {
        let _ = dsp.process_frame(0.25, 0.25);
    }
    assert!(dsp.speed_factor() < 0.9);
    assert!(dsp.speed_factor() > 0.0);

    for _ in 0..400 {
        let _ = dsp.process_frame(0.25, 0.25);
    }
    assert_eq!(dsp.brake_state(), BrakeState::Stopped);
    assert_eq!(dsp.speed_factor(), 0.0);

    let (sl, sr) = dsp.process_frame(0.8, -0.8);
    assert!(sl.abs() < 1.0e-3);
    assert!(sr.abs() < 1.0e-3);

    dsp.trigger_spin_up();
    assert_eq!(dsp.brake_state(), BrakeState::SpinningUp);
    for _ in 0..600 {
        let _ = dsp.process_frame(0.25, 0.25);
    }
    assert_eq!(dsp.brake_state(), BrakeState::Running);
    assert!((dsp.speed_factor() - 1.0).abs() < 1.0e-9);
}

#[test]
fn low_frequency_mono_convergence_reduces_side_energy() {
    let mut cfg_open = VinylTurntableConfig::default();
    cfg_open.sample_rate_hz = 48000.0;
    cfg_open.wow_depth_ms = 0.0;
    cfg_open.flutter_depth_ms = 0.0;
    cfg_open.dust_amount = 0.0;
    cfg_open.crackle_density = 0.0;
    cfg_open.scratch_amount = 0.0;
    cfg_open.rumble_amount = 0.0;
    cfg_open.stylus_wear = 0.0;
    cfg_open.riaa_mode = RiaaMode::Off;
    cfg_open.mono_crossover_hz = 250.0;
    cfg_open.mono_amount = 0.0;

    let mut cfg_mono = cfg_open;
    cfg_mono.mono_amount = 1.0;

    let mut dsp_open = match VinylTurntableDsp::new(cfg_open) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };
    let mut dsp_mono = match VinylTurntableDsp::new(cfg_mono) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "{}", e.message_zh());
            return;
        }
    };

    let mut side_open_sum = 0.0f64;
    let mut side_mono_sum = 0.0f64;
    for i in 0..6000 {
        let t = (i as f64) / 48000.0;
        let bass = (t * 2.0 * core::f64::consts::PI * 60.0).sin() * 0.5;
        let (ol, or) = dsp_open.process_frame(bass, -bass);
        let (ml, mr) = dsp_mono.process_frame(bass, -bass);
        if i >= 3000 {
            side_open_sum += (ol - or).abs();
            side_mono_sum += (ml - mr).abs();
        }
    }
    assert!(side_mono_sum < side_open_sum * 0.35);
}

#[test]
fn riaa_modes_produce_finite_differentiated_responses() {
    let modes = [
        RiaaMode::Off,
        RiaaMode::PlaybackDeEmphasis,
        RiaaMode::PreEmphasis,
        RiaaMode::MatchedColor,
    ];
    let mut energies = [0.0f64; 4];
    for (idx, mode) in modes.iter().enumerate() {
        let mut cfg = VinylTurntableConfig::default();
        cfg.wow_depth_ms = 0.0;
        cfg.flutter_depth_ms = 0.0;
        cfg.dust_amount = 0.0;
        cfg.crackle_density = 0.0;
        cfg.scratch_amount = 0.0;
        cfg.rumble_amount = 0.0;
        cfg.stylus_wear = 0.0;
        cfg.riaa_mode = *mode;
        let mut dsp = match VinylTurntableDsp::new(cfg) {
            Ok(d) => d,
            Err(e) => {
                assert!(false, "{}", e.message_zh());
                return;
            }
        };
        let mut sum = 0.0;
        for i in 0..4000 {
            let t = (i as f64) / 48000.0;
            let s = (t * 2.0 * core::f64::consts::PI * 1000.0).sin() * 0.4;
            let (ol, or) = dsp.process_frame(s, s);
            assert!(ol.is_finite());
            assert!(or.is_finite());
            if i >= 2500 {
                sum += ol * ol;
            }
        }
        energies[idx] = sum;
    }
    assert!(energies[0] > 0.0);
    assert!((energies[1] - energies[2]).abs() > 1.0);
}

#[test]
fn block_mismatch_and_non_finite_inputs_are_handled_safely() {
    let mut dsp = build_default_dsp();
    let mut l = [0.1f64; 4];
    let mut r = [0.1f64; 3];
    assert_eq!(
        dsp.process_block(&mut l, &mut r),
        Err(VinylTurntableError::ChannelLengthMismatch)
    );

    let (ol, or) = dsp.process_frame(f64::NAN, f64::INFINITY);
    assert!(ol.is_finite());
    assert!(or.is_finite());

    let (fl, fr) = dsp.process_frame_f32(0.25, -0.25);
    assert!(fl.is_finite());
    assert!(fr.is_finite());
}
