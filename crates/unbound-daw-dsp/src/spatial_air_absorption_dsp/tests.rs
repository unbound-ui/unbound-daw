use super::*;

#[test]
fn core_math_accuracy() {
    assert!((core_sqrt(9.0) - 3.0).abs() < 1.0e-5);
    assert!((core_sqrt(2.0) - 1.414_213_5).abs() < 1.0e-5);
    assert!((core_exp(0.0) - 1.0).abs() < 1.0e-5);
    assert!((core_exp(1.0) - 2.718_281_7).abs() < 1.0e-4);
    assert!((core_ln(1.0)).abs() < 1.0e-5);
    assert!((core_ln(2.718_281_7) - 1.0).abs() < 1.0e-4);
    assert!((core_powf(10.0, 2.0) - 100.0).abs() < 1.0e-2);
    assert!((core_db_to_lin(-6.0206) - 0.5).abs() < 1.0e-3);
    assert!((core_lin_to_db(0.5) + 6.0206).abs() < 1.0e-2);
    assert!((core_cos(0.0) - 1.0).abs() < 1.0e-5);
    assert!((core_cos(PI) + 1.0).abs() < 1.0e-4);
}

#[test]
fn speed_of_sound_increases_with_temperature() {
    let cold = speed_of_sound_mps(0.0);
    let room = speed_of_sound_mps(20.0);
    let warm = speed_of_sound_mps(40.0);
    assert!(cold < room && room < warm);
    assert!((room - 343.42).abs() < 0.05);
}

#[test]
fn iso9613_absorption_monotonic_with_frequency_and_distance() {
    let atm = AtmosphereParams::default();
    let a_1k = air_absorption_coeff_db_per_m(1000.0, atm);
    let a_4k = air_absorption_coeff_db_per_m(4000.0, atm);
    let a_8k = air_absorption_coeff_db_per_m(8000.0, atm);
    assert!(a_1k > 0.0);
    assert!(a_4k > a_1k);
    assert!(a_8k > a_4k);

    let g_near = air_absorption_gain(8000.0, 5.0, atm);
    let g_far = air_absorption_gain(8000.0, 100.0, atm);
    assert!(g_near <= 1.0 && g_far < g_near && g_far > 0.0);
}

#[test]
fn dry_air_absorbs_more_hf_than_humid_air() {
    let dry = AtmosphereParams {
        relative_humidity_pct: 10.0,
        ..AtmosphereParams::default()
    };
    let humid = AtmosphereParams {
        relative_humidity_pct: 70.0,
        ..AtmosphereParams::default()
    };
    let atten_dry = air_absorption_attenuation_db(8000.0, 100.0, dry);
    let atten_humid = air_absorption_attenuation_db(8000.0, 100.0, humid);
    assert!(atten_dry > atten_humid);
}

#[test]
fn distance_models_behave_consistently() {
    let models = [
        DistanceModel::InverseDistance,
        DistanceModel::InverseDistanceClamped,
        DistanceModel::LinearDistance,
        DistanceModel::ExponentialDistance,
        DistanceModel::PhysicalPowerLaw,
    ];
    for model in models {
        let cfg = DistanceConfig {
            model,
            ref_distance_m: 1.0,
            max_distance_m: 100.0,
            rolloff_factor: 1.0,
            min_gain: 0.01,
            max_gain: 1.0,
            directivity_factor: 0.0,
            directivity_exponent: 1.0,
        };
        let g_ref = evaluate_distance_gain(1.0, &cfg);
        let g_mid = evaluate_distance_gain(10.0, &cfg);
        let g_far = evaluate_distance_gain(100.0, &cfg);
        assert!((g_ref - 1.0).abs() < 1.0e-4);
        assert!(g_mid < g_ref);
        assert!(g_far <= g_mid);
        assert!(g_far >= cfg.min_gain);
    }
}

#[test]
fn directivity_attenuates_off_axis_and_rear() {
    let cfg = DistanceConfig {
        directivity_factor: 0.8,
        directivity_exponent: 1.5,
        ..DistanceConfig::default()
    };
    let front = evaluate_directivity_gain(1.0, &cfg);
    let side = evaluate_directivity_gain(0.0, &cfg);
    let rear = evaluate_directivity_gain(-1.0, &cfg);
    assert!((front - 1.0).abs() < 1.0e-5);
    assert!(side < front);
    assert!(rear < side);
}

#[test]
fn validation_errors_emit_chinese_messages() {
    let bad_sr = SpatialAirConfig {
        sample_rate_hz: 0.0,
        ..SpatialAirConfig::default()
    };
    let err = SpatialAirAbsorptionProcessor::new(bad_sr).unwrap_err();
    assert_eq!(err, SpatialAirAbsorptionError::InvalidSampleRate);
    assert!(format!("{err}").contains("采样率"));

    let bad_dist = SpatialAirConfig {
        distance: DistanceConfig {
            ref_distance_m: 10.0,
            max_distance_m: 5.0,
            ..DistanceConfig::default()
        },
        ..SpatialAirConfig::default()
    };
    let err2 = SpatialAirAbsorptionProcessor::new(bad_dist).unwrap_err();
    assert_eq!(err2, SpatialAirAbsorptionError::InvalidDistanceRange);
    assert!(format!("{err2}").contains("距离"));

    let bad_hum = AtmosphereParams {
        relative_humidity_pct: 120.0,
        ..AtmosphereParams::default()
    };
    let err3 = bad_hum.validate().unwrap_err();
    assert_eq!(err3, SpatialAirAbsorptionError::InvalidHumidity);
    assert!(format!("{err3}").contains("湿度"));

    let bad_cap = SpatialAirConfig {
        max_delay_samples: MAX_DELAY_SAMPLES + 1,
        ..SpatialAirConfig::default()
    };
    let err4 = SpatialAirAbsorptionProcessor::new(bad_cap).unwrap_err();
    assert_eq!(err4, SpatialAirAbsorptionError::InvalidDelayCapacity);
    assert!(format!("{err4}").contains("延迟"));
}

#[test]
fn doppler_delay_line_interpolates_smoothly() {
    let mut dl = DopplerDelayLine::new(64).unwrap();
    for i in 0..32 {
        dl.push(i as f32);
    }
    let y0 = dl.read_hermite(0.0);
    let y2 = dl.read_hermite(2.0);
    let y_half = dl.read_hermite(2.5);
    assert!((y0 - 31.0).abs() < 1.0e-4);
    assert!((y2 - 29.0).abs() < 1.0e-4);
    assert!((y_half - 28.5).abs() < 1.0e-2);
}

#[test]
fn processor_attenuates_high_frequencies_more_at_distance() {
    let cfg = SpatialAirConfig {
        sample_rate_hz: 48_000.0,
        smoothing_time_ms: 0.0,
        ..SpatialAirConfig::default()
    };
    let mut proc_low = SpatialAirAbsorptionProcessor::new(cfg).unwrap();
    let mut proc_high = SpatialAirAbsorptionProcessor::new(cfg).unwrap();
    proc_low.set_distance_m(120.0).unwrap();
    proc_high.set_distance_m(120.0).unwrap();

    let mut rms_low = 0.0_f32;
    let mut rms_high = 0.0_f32;
    let frames = 2048;
    for n in 0..frames {
        let t = (n as f32) / 48_000.0;
        let x_low = core_cos(2.0 * PI * 400.0 * t);
        let x_high = core_cos(2.0 * PI * 8000.0 * t);
        let y_low = proc_low.process_sample(x_low);
        let y_high = proc_high.process_sample(x_high);
        if n >= 512 {
            rms_low += y_low * y_low;
            rms_high += y_high * y_high;
        }
    }
    assert!(rms_low > rms_high);
}

#[test]
fn stereo_block_and_mismatch_handling() {
    let cfg = SpatialAirConfig {
        enable_propagation_delay: true,
        max_delay_samples: 512,
        ..SpatialAirConfig::default()
    };
    let mut proc = SpatialAirAbsorptionProcessor::new(cfg).unwrap();
    proc.set_distance_m(12.0).unwrap();

    let in_l = [0.5_f32; 64];
    let in_r = [0.5_f32; 64];
    let mut out_l = [0.0_f32; 64];
    let mut out_r = [0.0_f32; 64];
    let metrics = proc
        .process_stereo_block(&in_l, &in_r, &mut out_l, &mut out_r)
        .unwrap();
    assert!(metrics.distance_gain > 0.0 && metrics.distance_gain < 1.0);
    assert!(metrics.propagation_delay_ms > 0.0);
    for i in 0..64 {
        assert!((out_l[i] - out_r[i]).abs() < 1.0e-6);
    }

    let mut short_out = [0.0_f32; 32];
    let err = proc
        .process_stereo_block(&in_l, &in_r, &mut short_out, &mut out_r)
        .unwrap_err();
    assert_eq!(err, SpatialAirAbsorptionError::BufferLengthMismatch);
}

#[test]
fn reset_produces_deterministic_output() {
    let cfg = SpatialAirConfig::default();
    let mut proc = SpatialAirAbsorptionProcessor::new(cfg).unwrap();
    proc.set_distance_m(25.0).unwrap();
    proc.reset();

    let input = [1.0_f32, -0.5, 0.25, 0.75, -0.25, 0.0, 0.5, -0.75];
    let mut out1 = [0.0_f32; 8];
    let mut out2 = [0.0_f32; 8];

    proc.process_block(&input, &mut out1).unwrap();
    proc.reset();
    proc.process_block(&input, &mut out2).unwrap();

    for i in 0..8 {
        assert_eq!(out1[i].to_bits(), out2[i].to_bits());
    }
}

#[test]
fn nan_and_inf_inputs_stay_finite() {
    let cfg = SpatialAirConfig::default();
    let mut proc = SpatialAirAbsorptionProcessor::new(cfg).unwrap();
    let inputs = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.5];
    for x in inputs {
        let y = proc.process_sample(x);
        assert!(y.is_finite());
    }
    assert!(proc.set_distance_m(f32::NAN).is_err());
    assert!(proc.set_azimuth_cos(f32::INFINITY).is_err());
}
