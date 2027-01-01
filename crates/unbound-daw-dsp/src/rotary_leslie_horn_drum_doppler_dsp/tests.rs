use super::*;

#[test]
fn config_validation_rejects_invalid_and_non_finite() {
    let ok = RotaryDopplerConfig::default_with_rate(48_000.0);
    assert!(ok.validate().is_ok());

    let mut bad_sr = ok;
    bad_sr.sample_rate_hz = 1_000.0;
    assert_eq!(
        bad_sr.validate(),
        Err(RotaryDopplerError::InvalidSampleRate)
    );

    let mut bad_xo = ok;
    bad_xo.crossover_hz = 50.0;
    assert_eq!(
        bad_xo.validate(),
        Err(RotaryDopplerError::InvalidCrossoverFreq)
    );

    let mut bad_nan = ok;
    bad_nan.doppler_depth = f64::NAN;
    assert_eq!(bad_nan.validate(), Err(RotaryDopplerError::NotFiniteValue));

    let err_msg = RotaryDopplerError::InvalidHornRadiusM.to_string();
    assert!(err_msg.contains("高音号角"));
    assert!(err_msg.contains("m"));
}

#[test]
fn rotor_inertia_accelerates_and_brakes_smoothly() {
    let mut cfg = RotaryDopplerConfig::default_with_rate(48_000.0);
    cfg.horn_accel_up_ms = 50.0;
    cfg.drum_accel_up_ms = 120.0;
    cfg.horn_brake_ms = 40.0;
    cfg.drum_brake_ms = 90.0;
    cfg.speed_mode = RotorSpeedMode::Slow;

    let mut proc = match RotaryHornDrumDopplerProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };

    let start = proc.telemetry();
    assert!((start.horn_rate_hz - 0.80).abs() < 1.0e-6);
    assert!((start.drum_rate_hz - 0.67).abs() < 1.0e-6);

    proc.set_speed_mode(RotorSpeedMode::Fast);
    for _ in 0..4_800 {
        let _ = proc.process_sample(0.25, 0.25);
    }
    let fast_mid = proc.telemetry();
    assert!(fast_mid.horn_rate_hz > 5.0);
    assert!(fast_mid.drum_rate_hz > 2.5);
    assert!(fast_mid.horn_rate_hz > fast_mid.drum_rate_hz);

    proc.set_speed_mode(RotorSpeedMode::Brake);
    for _ in 0..9_600 {
        let _ = proc.process_sample(0.0, 0.0);
    }
    let braked = proc.telemetry();
    assert!(braked.horn_rate_hz < 0.2);
    assert!(braked.drum_rate_hz < 1.0);
}

#[test]
fn stereo_doppler_creates_channel_difference_and_mono_matches() {
    let mut stereo_cfg = RotaryDopplerConfig::default_with_rate(48_000.0);
    stereo_cfg.mic_topology = MicTopology::Stereo180;
    stereo_cfg.speed_mode = RotorSpeedMode::Fast;
    stereo_cfg.drive = 0.0;

    let mut stereo_proc = match RotaryHornDrumDopplerProcessor::new(stereo_cfg) {
        Ok(p) => p,
        Err(_) => return,
    };

    let mut max_diff = 0.0f32;
    for i in 0..1024 {
        let phase = TWO_PI * 880.0 * (i as f64) / 48_000.0;
        let (s, _) = sin_cos_f64(phase);
        let x = (s * 0.5) as f32;
        let (l, r) = stereo_proc.process_sample(x, x);
        let d = abs_f32(l - r);
        if d > max_diff {
            max_diff = d;
        }
    }
    assert!(max_diff > 0.05);

    let mut mono_cfg = stereo_cfg;
    mono_cfg.mic_topology = MicTopology::MonoCenter;
    let mut mono_proc = match RotaryHornDrumDopplerProcessor::new(mono_cfg) {
        Ok(p) => p,
        Err(_) => return,
    };
    for i in 0..512 {
        let phase = TWO_PI * 440.0 * (i as f64) / 48_000.0;
        let (s, _) = sin_cos_f64(phase);
        let x = (s * 0.5) as f32;
        let (l, r) = mono_proc.process_sample(x, x);
        assert!((l - r).abs() < 1.0e-5);
    }
}

#[test]
fn non_finite_inputs_are_sanitized_and_reset_is_bit_exact() {
    let cfg = RotaryDopplerConfig::default_with_rate(48_000.0);
    let mut proc = match RotaryHornDrumDopplerProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };

    let (yl, yr) = proc.process_sample(f32::NAN, f32::INFINITY);
    assert!(yl.is_finite());
    assert!(yr.is_finite());
    assert_eq!(proc.telemetry().non_finite_sanitized_count, 2);

    for i in 0..256 {
        let v = ((i as f32) * 0.01).min(0.8);
        let _ = proc.process_sample(v, -v);
    }
    let before = proc.telemetry();
    assert!(before.processed_frames > 0);

    proc.reset();
    let after_reset = proc.telemetry();
    assert_eq!(after_reset.processed_frames, 0);
    assert_eq!(after_reset.non_finite_sanitized_count, 0);
    assert_eq!(after_reset.peak_out_abs.to_bits(), 0.0f32.to_bits());

    let mut fresh = match RotaryHornDrumDopplerProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };
    assert_eq!(
        after_reset.state_fingerprint,
        fresh.telemetry().state_fingerprint
    );
    let a = proc.process_sample(0.3, -0.2);
    let b = fresh.process_sample(0.3, -0.2);
    assert_eq!(a.0.to_bits(), b.0.to_bits());
    assert_eq!(a.1.to_bits(), b.1.to_bits());
}

#[test]
fn block_and_interleaved_apis_match_and_validate_lengths() {
    let cfg = RotaryPreset::GospelChorus.config(48_000.0);
    let mut p_block = match RotaryHornDrumDopplerProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };
    let mut p_inter = match RotaryHornDrumDopplerProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };

    let in_l = [0.1f32, 0.2, -0.15, 0.4];
    let in_r = [0.1f32, -0.2, 0.15, 0.4];
    let mut out_l = [0.0f32; 4];
    let mut out_r = [0.0f32; 4];
    let mut bad_out = [0.0f32; 3];
    assert_eq!(
        p_block.process_stereo_block(&in_l, &in_r, &mut bad_out, &mut out_r),
        Err(RotaryDopplerError::InvalidBufferLength)
    );
    assert!(
        p_block
            .process_stereo_block(&in_l, &in_r, &mut out_l, &mut out_r)
            .is_ok()
    );

    let interleaved_in = [0.1f32, 0.1, 0.2, -0.2, -0.15, 0.15, 0.4, 0.4];
    let mut interleaved_out = [0.0f32; 8];
    let mut odd_buf = [0.0f32; 7];
    assert_eq!(
        p_inter.process_interleaved_stereo(&interleaved_in, &mut odd_buf),
        Err(RotaryDopplerError::InvalidBufferLength)
    );
    assert!(
        p_inter
            .process_interleaved_stereo(&interleaved_in, &mut interleaved_out)
            .is_ok()
    );

    for i in 0..4 {
        assert_eq!(out_l[i].to_bits(), interleaved_out[i * 2].to_bits());
        assert_eq!(out_r[i].to_bits(), interleaved_out[i * 2 + 1].to_bits());
    }
}

#[test]
fn interpolation_modes_and_presets_produce_finite_audio() {
    let presets = [
        RotaryPreset::Classic122Slow,
        RotaryPreset::Classic122Fast,
        RotaryPreset::GospelChorus,
        RotaryPreset::PsychOrgan,
        RotaryPreset::BrakePark,
    ];
    let interps = [
        InterpolationKind::Linear,
        InterpolationKind::CubicHermite,
        InterpolationKind::Lagrange4,
    ];

    for preset in presets {
        assert!(!preset.label_zh().is_empty());
        for interp in interps {
            assert!(!interp.label_zh().is_empty());
            let mut cfg = preset.config(48_000.0);
            cfg.interpolation = interp;
            let mut proc = match RotaryHornDrumDopplerProcessor::new(cfg) {
                Ok(p) => p,
                Err(_) => return,
            };
            for i in 0..128 {
                let (s, _) = sin_cos_f64(TWO_PI * 523.25 * (i as f64) / 48_000.0);
                let x = (s * 0.4) as f32;
                let (l, r) = proc.process_sample(x, x);
                assert!(l.is_finite() && r.is_finite());
            }
            assert_eq!(proc.latency_samples(), 64);
        }
    }
}

#[test]
fn dry_mix_zero_passes_input_through_with_gain() {
    let mut cfg = RotaryDopplerConfig::default_with_rate(48_000.0);
    cfg.mix = 0.0;
    cfg.output_gain_db = 0.0;
    let mut proc = match RotaryHornDrumDopplerProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };
    let (l, r) = proc.process_sample(0.42, -0.37);
    assert!((l - 0.42).abs() < 1.0e-5);
    assert!((r + 0.37).abs() < 1.0e-5);
}
