use super::*;

const PI: f32 = 3.141_592_7;

fn wrap_phase(phase: f32) -> f32 {
    let mut p = phase;
    while p > PI {
        p -= TWO_PI;
    }
    while p < -PI {
        p += TWO_PI;
    }
    p
}

fn sin_approx(phase: f32) -> f32 {
    let x = wrap_phase(phase);
    let x2 = x * x;
    let x3 = x2 * x;
    let x5 = x3 * x2;
    let x7 = x5 * x2;
    x - x3 * 0.166_666_67 + x5 * 0.008_333_334 - x7 * 0.000_198_412_7
}

fn rms_energy(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut sum = 0.0f32;
    for &s in samples {
        sum += s * s;
    }
    let mean = sum / (samples.len() as f32);
    sqrt_approx(mean)
}

fn sqrt_approx(x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut guess = x * 0.5 + 0.5;
    for _ in 0..10 {
        guess = 0.5 * (guess + x / guess);
    }
    guess
}

fn contains_cjk(text: &str) -> bool {
    text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
}

#[test]
fn test_config_validation_and_chinese_errors() {
    let ok = SpatialDopplerProcessor::new(SpatialDopplerConfig::default());
    assert!(ok.is_ok());

    let cases = [
        SpatialDopplerConfig {
            sample_rate_hz: 1_000.0,
            ..SpatialDopplerConfig::default()
        },
        SpatialDopplerConfig {
            speed_of_sound_mps: 0.0,
            ..SpatialDopplerConfig::default()
        },
        SpatialDopplerConfig {
            reference_distance_m: 10.0,
            max_distance_m: 5.0,
            ..SpatialDopplerConfig::default()
        },
        SpatialDopplerConfig {
            rolloff: -0.5,
            ..SpatialDopplerConfig::default()
        },
        SpatialDopplerConfig {
            air_absorption: f32::NAN,
            ..SpatialDopplerConfig::default()
        },
        SpatialDopplerConfig {
            min_cutoff_hz: 8_000.0,
            max_cutoff_hz: 2_000.0,
            ..SpatialDopplerConfig::default()
        },
        SpatialDopplerConfig {
            delay_smooth_ms: -1.0,
            ..SpatialDopplerConfig::default()
        },
    ];

    for cfg in cases {
        let err = cfg.validate().err();
        assert!(err.is_some());
        if let Some(e) = err {
            assert!(contains_cjk(e.message()));
        }
    }
    assert!(contains_cjk(SpatialError::InvalidBufferLength.message()));
}

#[test]
fn test_attenuation_models() {
    assert!(SpatialDopplerProcessor::with_sample_rate(48_000.0).is_ok());

    let inv_cfg = SpatialDopplerConfig {
        attenuation_model: AttenuationModel::InverseSquare,
        reference_distance_m: 1.0,
        max_distance_m: 100.0,
        rolloff: 1.0,
        ..SpatialDopplerConfig::default()
    };
    let inv = match SpatialDopplerProcessor::new(inv_cfg) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!((inv.compute_attenuation_gain(0.5) - 1.0).abs() < 1.0e-5);
    assert!((inv.compute_attenuation_gain(2.0) - 0.5).abs() < 1.0e-5);
    assert!((inv.compute_attenuation_gain(4.0) - 0.25).abs() < 1.0e-5);

    let lin_cfg = SpatialDopplerConfig {
        attenuation_model: AttenuationModel::Linear,
        reference_distance_m: 1.0,
        max_distance_m: 11.0,
        rolloff: 1.0,
        ..SpatialDopplerConfig::default()
    };
    let lin = match SpatialDopplerProcessor::new(lin_cfg) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!((lin.compute_attenuation_gain(1.0) - 1.0).abs() < 1.0e-5);
    assert!((lin.compute_attenuation_gain(6.0) - 0.5).abs() < 1.0e-5);
    assert!((lin.compute_attenuation_gain(11.0) - 0.0).abs() < 1.0e-5);

    let log_cfg = SpatialDopplerConfig {
        attenuation_model: AttenuationModel::Logarithmic,
        reference_distance_m: 1.0,
        max_distance_m: 10.0,
        rolloff: 1.0,
        ..SpatialDopplerConfig::default()
    };
    let log_p = match SpatialDopplerProcessor::new(log_cfg) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let g_near = log_p.compute_attenuation_gain(1.0);
    let g_mid = log_p.compute_attenuation_gain(3.0);
    let g_far = log_p.compute_attenuation_gain(10.0);
    assert!((g_near - 1.0).abs() < 1.0e-5);
    assert!(g_mid > g_far && g_mid < g_near);
    assert!(g_far <= 1.0e-3);
}

#[test]
fn test_air_absorption_lowpass_attenuates_high_frequencies() {
    let cfg = SpatialDopplerConfig {
        attenuation_model: AttenuationModel::Linear,
        reference_distance_m: 1.0,
        max_distance_m: 200.0,
        rolloff: 0.0,
        air_absorption: 0.08,
        min_cutoff_hz: 400.0,
        max_cutoff_hz: 18_000.0,
        doppler_enabled: false,
        ..SpatialDopplerConfig::default()
    };
    let mut near = match SpatialDopplerProcessor::new(cfg) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    near.set_distance_m(1.0);
    near.snap_to_target();

    let mut far = match SpatialDopplerProcessor::new(cfg) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    far.set_distance_m(60.0);
    far.snap_to_target();

    assert!(far.compute_air_cutoff_hz(60.0) < near.compute_air_cutoff_hz(1.0));

    let mut hf_near = [0.0f32; 512];
    let mut hf_far = [0.0f32; 512];
    for i in 0..512 {
        let t = i as f32 / 48_000.0;
        let hf = sin_approx(TWO_PI * 10_000.0 * t);
        hf_near[i] = near.process_sample(hf);
        hf_far[i] = far.process_sample(hf);
    }
    let hf_ratio = rms_energy(&hf_far[128..]) / rms_energy(&hf_near[128..]);

    near.reset();
    far.reset();
    let mut lf_near = [0.0f32; 512];
    let mut lf_far = [0.0f32; 512];
    for i in 0..512 {
        let t = i as f32 / 48_000.0;
        let lf = sin_approx(TWO_PI * 200.0 * t);
        lf_near[i] = near.process_sample(lf);
        lf_far[i] = far.process_sample(lf);
    }
    let lf_ratio = rms_energy(&lf_far[128..]) / rms_energy(&lf_near[128..]);
    assert!(hf_ratio < lf_ratio * 0.5);
}

#[test]
fn test_doppler_direction_and_click_free_jump() {
    let cfg = SpatialDopplerConfig {
        sample_rate_hz: 48_000.0,
        rolloff: 0.0,
        air_absorption: 0.0,
        delay_smooth_ms: 8.0,
        gain_smooth_ms: 4.0,
        doppler_enabled: true,
        ..SpatialDopplerConfig::default()
    };
    let mut proc = match SpatialDopplerProcessor::new(cfg) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    proc.set_distance_m(10.0);
    proc.snap_to_target();

    let mut prev = 0.0f32;
    let mut max_step = 0.0f32;
    for i in 0..2048 {
        if i == 256 {
            proc.set_distance_m(30.0);
        }
        let s = sin_approx(TWO_PI * 440.0 * (i as f32 / 48_000.0)) * 0.8;
        let y = proc.process_sample(s);
        assert!(y.is_finite());
        if i == 257 {
            assert!(proc.telemetry().pitch_ratio_estimate < 1.0);
        }
        if i > 200 {
            let step = (y - prev).abs();
            if step > max_step {
                max_step = step;
            }
        }
        prev = y;
    }
    assert!(max_step < 0.25);

    proc.set_distance_m(5.0);
    let _ = proc.process_sample(0.1);
    assert!(proc.telemetry().pitch_ratio_estimate > 1.0);
}

#[test]
fn test_stationary_fractional_delay_impulse() {
    let cfg = SpatialDopplerConfig {
        sample_rate_hz: 48_000.0,
        speed_of_sound_mps: 343.0,
        rolloff: 0.0,
        air_absorption: 0.0,
        min_cutoff_hz: 20_000.0,
        max_cutoff_hz: 20_000.0,
        doppler_enabled: true,
        ..SpatialDopplerConfig::default()
    };
    let mut proc = match SpatialDopplerProcessor::new(cfg) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let distance_m = 343.0 * 10.0 / 48_000.0;
    proc.set_distance_m(distance_m);
    proc.snap_to_target();
    let expected_delay = proc.telemetry().target_delay_samples;
    assert!((expected_delay - 10.0).abs() < 0.01);

    let mut out = [0.0f32; 32];
    for (i, slot) in out.iter_mut().enumerate() {
        let x = if i == 0 { 1.0 } else { 0.0 };
        *slot = proc.process_sample(x);
    }
    let mut peak_idx = 0usize;
    let mut peak_val = 0.0f32;
    for (i, &v) in out.iter().enumerate() {
        if v.abs() > peak_val {
            peak_val = v.abs();
            peak_idx = i;
        }
    }
    assert_eq!(peak_idx, 10);
    assert!(peak_val > 0.5);
}

#[test]
fn test_nan_inf_denormal_protection_and_recovery() {
    let mut proc = match SpatialDopplerProcessor::with_sample_rate(48_000.0) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    proc.set_distance_m(f32::NAN);
    assert!(proc.telemetry().distance_m.is_finite());
    proc.set_distance_m(f32::INFINITY);
    assert!(proc.telemetry().distance_m.is_finite());
    proc.set_distance_m(-100.0);
    assert!(proc.telemetry().distance_m.is_finite());

    let bad_inputs = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        1.0e-30,
        -1.0e-35,
        0.0,
    ];
    for &x in &bad_inputs {
        let y = proc.process_sample(x);
        assert!(y.is_finite());
        assert!(y == 0.0 || y.abs() >= DENORMAL_THRESHOLD);
    }

    proc.set_distance_m(1.0);
    proc.snap_to_target();
    let mut recovered = 0.0f32;
    for i in 0..256 {
        let x = sin_approx(TWO_PI * 440.0 * (i as f32 / 48_000.0));
        let y = proc.process_sample(x);
        assert!(y.is_finite());
        if y.abs() > recovered {
            recovered = y.abs();
        }
    }
    assert!(recovered > 0.5);
}

#[test]
fn test_block_and_in_place_processing() {
    let mut p1 = match SpatialDopplerProcessor::with_sample_rate(48_000.0) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut p2 = p1.clone();
    let input = [0.25f32; 64];
    let mut output = [0.0f32; 64];
    let mut short = [0.0f32; 32];
    assert_eq!(
        p1.process_block(&input, &mut short),
        Err(SpatialError::InvalidBufferLength)
    );
    assert_eq!(p1.process_block(&input, &mut output), Ok(()));
    let mut in_place = input;
    p2.process_in_place(&mut in_place);
    for i in 0..64 {
        assert!((output[i] - in_place[i]).abs() < 1.0e-7);
    }
}
