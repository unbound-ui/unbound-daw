use super::*;

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

fn contains_cjk(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
}

#[test]
fn test_normalize_zero_and_finite_guard() -> Result<(), String> {
    assert_eq!(normalize_zero(-0.0).to_bits(), 0.0_f64.to_bits());
    assert_eq!(normalize_zero(0.0).to_bits(), 0.0_f64.to_bits());
    assert_eq!(normalize_zero(3.5), 3.5);

    let ok_val = require_finite("x", -0.0).map_err(|e| e.to_string())?;
    assert_eq!(ok_val.to_bits(), 0.0_f64.to_bits());

    if let Err(err) = require_finite("x", f64::NAN) {
        assert!(err.is_numerical_error());
        assert!(contains_cjk(err.message_zh()));
    } else {
        return Err("应拒绝 NaN".to_string());
    }
    assert!(require_finite("x", f64::INFINITY).is_err());
    Ok(())
}

#[test]
fn test_db_linear_round_trip() {
    assert!(approx_eq(amplitude_to_db(1.0), 0.0, 1e-9));
    assert!(approx_eq(amplitude_to_db(0.5), -6.0205999, 1e-5));
    assert!(approx_eq(db_to_amplitude(0.0), 1.0, 1e-9));
    assert!(approx_eq(db_to_amplitude(-6.0205999), 0.5, 1e-5));
    assert_eq!(amplitude_to_db(0.0), MIN_GAIN_DB_FLOOR);
    assert_eq!(db_to_amplitude(-200.0), 0.0);
    assert_eq!(db_to_amplitude(f64::NAN), 0.0);
    assert!(approx_eq(power_ratio_to_db(1.0), 0.0, 1e-9));
    assert!(approx_eq(power_ratio_to_db(0.5), -3.0102999, 1e-5));
    assert!(approx_eq(db_to_power_ratio(-3.0102999), 0.5, 1e-5));
    assert_eq!(power_ratio_to_db(0.0), MIN_GAIN_DB_FLOOR);
    assert_eq!(db_to_power_ratio(f64::NEG_INFINITY), 0.0);
}

#[test]
fn test_inverse_square_curve_physics() -> Result<(), String> {
    let mut curve = DistanceCurveSpec::default_inverse_square();
    curve.cutoff_policy = CutoffPolicy::ContinueFloor;

    assert!(approx_eq(
        curve.evaluate_gain_linear(1.0).map_err(|e| e.to_string())?,
        1.0,
        1e-9
    ));
    assert!(approx_eq(
        curve.evaluate_gain_linear(2.0).map_err(|e| e.to_string())?,
        0.5,
        1e-9
    ));
    assert!(approx_eq(
        curve.evaluate_gain_linear(4.0).map_err(|e| e.to_string())?,
        0.25,
        1e-9
    ));
    assert!(approx_eq(
        curve
            .evaluate_gain_linear(10.0)
            .map_err(|e| e.to_string())?,
        0.1,
        1e-9
    ));
    assert!(approx_eq(
        curve.evaluate_gain_db(2.0).map_err(|e| e.to_string())?,
        -6.0206,
        1e-3
    ));
    assert!(approx_eq(
        curve
            .evaluate_gain_linear(0.25)
            .map_err(|e| e.to_string())?,
        1.0,
        1e-9
    ));
    Ok(())
}

#[test]
fn test_linear_curve_and_hard_mute() -> Result<(), String> {
    let mut curve = DistanceCurveSpec::default_linear();
    curve.reference_distance_m = 2.0;
    curve.max_distance_m = 22.0;
    curve.min_gain_db = -96.0;

    assert!(approx_eq(
        curve.evaluate_gain_linear(2.0).map_err(|e| e.to_string())?,
        1.0,
        1e-9
    ));
    assert!(approx_eq(
        curve
            .evaluate_gain_linear(12.0)
            .map_err(|e| e.to_string())?,
        0.5,
        1e-9
    ));
    assert_eq!(
        curve
            .evaluate_gain_linear(22.0)
            .map_err(|e| e.to_string())?,
        0.0
    );
    assert_eq!(
        curve
            .evaluate_gain_linear(30.0)
            .map_err(|e| e.to_string())?,
        0.0
    );
    Ok(())
}

#[test]
fn test_logarithmic_curve_and_soft_knee() -> Result<(), String> {
    let mut curve = DistanceCurveSpec::default_logarithmic();
    curve.rolloff_factor = 1.0;
    curve.reference_distance_m = 1.0;
    curve.max_distance_m = 100.0;

    let g1 = curve.evaluate_gain_linear(1.0).map_err(|e| e.to_string())?;
    let g10 = curve
        .evaluate_gain_linear(10.0)
        .map_err(|e| e.to_string())?;
    let g50 = curve
        .evaluate_gain_linear(50.0)
        .map_err(|e| e.to_string())?;
    assert!(g1 > g10 && g10 > g50);
    assert!(approx_eq(g10, 0.1, 1e-3));

    let eff_near = curve
        .effective_distance_m(0.95)
        .map_err(|e| e.to_string())?;
    assert!(eff_near >= 1.0);

    curve.rolloff_factor = 2.0;
    let g10_steep = curve
        .evaluate_gain_linear(10.0)
        .map_err(|e| e.to_string())?;
    assert!(g10_steep < g10);
    Ok(())
}

#[test]
fn test_distance_curve_smooth_fade_policy() -> Result<(), String> {
    let mut curve = DistanceCurveSpec::default_inverse_square();
    curve.max_distance_m = 50.0;
    curve.cutoff_policy = CutoffPolicy::SmoothFadeToMax;
    curve.fade_margin_ratio = 0.2;

    let g_before = curve
        .evaluate_gain_linear(39.0)
        .map_err(|e| e.to_string())?;
    let g_mid_fade = curve
        .evaluate_gain_linear(45.0)
        .map_err(|e| e.to_string())?;
    let g_at_max = curve
        .evaluate_gain_linear(50.0)
        .map_err(|e| e.to_string())?;
    assert!(g_before > g_mid_fade && g_mid_fade > 0.0);
    assert_eq!(g_at_max, 0.0);
    Ok(())
}

#[test]
fn test_distance_curve_extrapolated_mode() -> Result<(), String> {
    let mut curve = DistanceCurveSpec::default_inverse_square();
    curve.clamp_mode = DistanceClampMode::Extrapolated;
    curve.max_gain_db = 12.0;
    let eff = curve.effective_distance_m(0.5).map_err(|e| e.to_string())?;
    assert!(approx_eq(eff, 0.5, 1e-9));
    let gain = curve.evaluate_gain_linear(0.5).map_err(|e| e.to_string())?;
    assert!(gain > 1.0);
    Ok(())
}

#[test]
fn test_distance_for_loss_inversion() -> Result<(), String> {
    let mut inv = DistanceCurveSpec::default_inverse_square();
    inv.cutoff_policy = CutoffPolicy::ContinueFloor;
    assert!(approx_eq(
        inv.distance_for_loss_db(6.0205999)
            .map_err(|e| e.to_string())?,
        2.0,
        1e-3
    ));

    let mut lin = DistanceCurveSpec::default_linear();
    lin.reference_distance_m = 1.0;
    lin.max_distance_m = 41.0;
    assert!(approx_eq(
        lin.distance_for_loss_db(6.0205999)
            .map_err(|e| e.to_string())?,
        21.0,
        0.05
    ));

    let mut log_c = DistanceCurveSpec::default_logarithmic();
    log_c.rolloff_factor = 1.0;
    assert!(approx_eq(
        log_c
            .distance_for_loss_db(20.0)
            .map_err(|e| e.to_string())?,
        10.0,
        1e-3
    ));
    assert!(log_c.distance_for_loss_db(0.0).is_err());
    Ok(())
}

#[test]
fn test_distance_curve_validation_errors() {
    let mut bad_ref = DistanceCurveSpec::default_inverse_square();
    bad_ref.reference_distance_m = 0.0;
    assert!(bad_ref.validate().is_err());

    let mut bad_max = DistanceCurveSpec::default_inverse_square();
    bad_max.max_distance_m = bad_max.reference_distance_m;
    assert!(bad_max.validate().is_err());

    let mut bad_rolloff = DistanceCurveSpec::default_inverse_square();
    bad_rolloff.rolloff_factor = 20.0;
    assert!(bad_rolloff.validate().is_err());

    let mut bad_bounds = DistanceCurveSpec::default_inverse_square();
    bad_bounds.min_gain_db = 0.0;
    bad_bounds.max_gain_db = -10.0;
    assert!(bad_bounds.validate().is_err());

    let mut bad_knee = DistanceCurveSpec::default_inverse_square();
    bad_knee.soft_knee_ratio = 0.8;
    assert!(bad_knee.validate().is_err());

    let mut bad_fade = DistanceCurveSpec::default_inverse_square();
    bad_fade.fade_margin_ratio = 0.001;
    assert!(bad_fade.validate().is_err());
}

#[test]
fn test_iso9613_standard_atmosphere_values() -> Result<(), String> {
    let atmo = AtmosphereCondition::standard_iso();
    assert!(approx_eq(
        atmo.temperature_kelvin().map_err(|e| e.to_string())?,
        293.15,
        1e-9
    ));
    let c = atmo.speed_of_sound_mps().map_err(|e| e.to_string())?;
    assert!(c > 340.0 && c < 346.0);
    let h = atmo
        .molar_concentration_water_vapor_pct()
        .map_err(|e| e.to_string())?;
    assert!(h > 1.0 && h < 1.4);
    let fr_o = atmo
        .oxygen_relaxation_freq_hz()
        .map_err(|e| e.to_string())?;
    let fr_n = atmo
        .nitrogen_relaxation_freq_hz()
        .map_err(|e| e.to_string())?;
    assert!(fr_o > 20_000.0 && fr_o < 45_000.0);
    assert!(fr_n > 200.0 && fr_n < 500.0);
    let a_500 = atmo.alpha_db_per_meter(500.0).map_err(|e| e.to_string())?;
    let a_1k = atmo
        .alpha_db_per_meter(1_000.0)
        .map_err(|e| e.to_string())?;
    let a_4k = atmo
        .alpha_db_per_meter(4_000.0)
        .map_err(|e| e.to_string())?;
    let a_8k = atmo
        .alpha_db_per_meter(8_000.0)
        .map_err(|e| e.to_string())?;
    assert!(a_500 < a_1k && a_1k < a_4k && a_4k < a_8k);
    Ok(())
}

#[test]
fn test_iso9613_humidity_and_distance_monotonicity() -> Result<(), String> {
    let desert = AtmosphereCondition::from_preset(AtmosphericPresetKind::AridDesert);
    let tropical = AtmosphereCondition::from_preset(AtmosphericPresetKind::HumidTropical);
    let alpine = AtmosphereCondition::from_preset(AtmosphericPresetKind::ColdAlpine);
    let fog = AtmosphereCondition::from_preset(AtmosphericPresetKind::CoastalFog);
    let high_alt = AtmosphereCondition::from_preset(AtmosphericPresetKind::HighAltitudeThinAir);

    assert!(
        desert
            .alpha_db_per_meter(4_000.0)
            .map_err(|e| e.to_string())?
            > tropical
                .alpha_db_per_meter(4_000.0)
                .map_err(|e| e.to_string())?
    );
    assert!(alpine.speed_of_sound_mps().map_err(|e| e.to_string())? < 330.0);
    assert!(fog.relative_humidity_pct > 90.0);
    assert!(high_alt.pressure_kpa < 70.0);

    let loss_10 = desert
        .absorption_loss_db(8_000.0, 10.0)
        .map_err(|e| e.to_string())?;
    let loss_100 = desert
        .absorption_loss_db(8_000.0, 100.0)
        .map_err(|e| e.to_string())?;
    assert!(approx_eq(loss_100, loss_10 * 10.0, 1e-6));

    let gain_100 = desert
        .absorption_gain_linear(8_000.0, 100.0)
        .map_err(|e| e.to_string())?;
    assert!(gain_100 > 0.0 && gain_100 < 1.0);
    assert!(desert.spectral_tilt_db(80.0).map_err(|e| e.to_string())? > 5.0);
    assert!(
        desert
            .estimate_lpf_cutoff_hz(5.0, 3.0)
            .map_err(|e| e.to_string())?
            >= desert
                .estimate_lpf_cutoff_hz(120.0, 3.0)
                .map_err(|e| e.to_string())?
    );
    Ok(())
}

#[test]
fn test_atmosphere_validation_and_band_tables() -> Result<(), String> {
    if let Err(err) = AtmosphereCondition::custom(-50.0, 50.0, 101.325) {
        assert!(err.is_atmosphere_error());
        assert!(contains_cjk(err.message_zh()));
    } else {
        return Err("应拒绝过低温度".to_string());
    }
    assert!(AtmosphereCondition::custom(20.0, 120.0, 101.325).is_err());
    assert!(AtmosphereCondition::custom(20.0, 50.0, 20.0).is_err());

    let atmo = AtmosphereCondition::standard_iso();
    assert!(atmo.alpha_db_per_meter(5.0).is_err());
    assert!(atmo.alpha_db_per_meter(40_000.0).is_err());
    assert!(atmo.absorption_loss_db(1_000.0, -1.0).is_err());

    let coeffs = atmo
        .band_coefficients(FrequencyBandSet::Octave10)
        .map_err(|e| e.to_string())?;
    assert_eq!(coeffs.len(), 10);
    let mut prev = -1.0;
    for alpha in coeffs.values() {
        assert!(*alpha >= prev);
        prev = *alpha;
    }
    assert_eq!(
        atmo.band_coefficients(FrequencyBandSet::ThirdOctave27)
            .map_err(|e| e.to_string())?
            .len(),
        27
    );
    Ok(())
}

#[test]
fn test_proximity_effect_compensation() -> Result<(), String> {
    let c = 343.0;
    let omni = ProximityEffectSpec {
        directivity: MicrophoneDirectivity::Omnidirectional,
        ..ProximityEffectSpec::default_cardioid()
    };
    assert_eq!(
        omni.raw_boost_db(80.0, 0.1, c).map_err(|e| e.to_string())?,
        0.0
    );

    let cardioid = ProximityEffectSpec::default_cardioid();
    let near_low = cardioid
        .raw_boost_db(80.0, 0.1, c)
        .map_err(|e| e.to_string())?;
    let near_high = cardioid
        .raw_boost_db(8_000.0, 0.1, c)
        .map_err(|e| e.to_string())?;
    let far_low = cardioid
        .raw_boost_db(80.0, 5.0, c)
        .map_err(|e| e.to_string())?;
    assert!(near_low > near_high);
    assert_eq!(far_low, 0.0);

    let comp_db = cardioid
        .compensated_gain_db(80.0, 0.1, c)
        .map_err(|e| e.to_string())?;
    assert!(comp_db < 0.0 && comp_db >= cardioid.max_cut_db);

    let fig8 = ProximityEffectSpec {
        directivity: MicrophoneDirectivity::FigureEight,
        ..ProximityEffectSpec::default_cardioid()
    };
    assert!(fig8.raw_boost_db(80.0, 0.1, c).map_err(|e| e.to_string())? >= near_low);

    let fixed = ProximityEffectSpec {
        mode: ProximityCompensationMode::FixedShelf,
        ..ProximityEffectSpec::default_cardioid()
    };
    assert!(
        fixed
            .compensated_gain_db(80.0, 0.1, c)
            .map_err(|e| e.to_string())?
            < 0.0
    );

    let bands = cardioid
        .evaluate_bands(FrequencyBandSet::AirCore8, 0.15, c)
        .map_err(|e| e.to_string())?;
    assert_eq!(bands.len(), 8);
    Ok(())
}

#[test]
fn test_proximity_disabled_and_validation() -> Result<(), String> {
    let disabled = ProximityEffectSpec::disabled();
    assert_eq!(
        disabled
            .recommended_hpf_hz(0.1, 343.0)
            .map_err(|e| e.to_string())?,
        20.0
    );
    let mut bad_strength = ProximityEffectSpec::default_cardioid();
    bad_strength.compensation_strength = 1.5;
    assert!(bad_strength.validate().is_err());
    let mut bad_window = ProximityEffectSpec::default_cardioid();
    bad_window.max_effective_distance_m = bad_window.reference_distance_m;
    assert!(bad_window.validate().is_err());
    let mut bad_hpf = ProximityEffectSpec::default_cardioid();
    bad_hpf.hpf_anchor_hz = 2.0;
    assert!(bad_hpf.validate().is_err());
    Ok(())
}

#[test]
fn test_reverb_send_ratio_and_balance_laws() -> Result<(), String> {
    let spec = ReverbSendRatioSpec::studio_control_room();
    let dc = spec.critical_distance_m().map_err(|e| e.to_string())?;
    assert!(dc > 0.5 && dc < 5.0);

    let at_dc = spec.evaluate_ratio(dc, 343.0).map_err(|e| e.to_string())?;
    assert!(approx_eq(at_dc.drr_db, 0.0, 1e-4));
    assert!(approx_eq(at_dc.energy_sum, 1.0, 1e-4));
    assert!(approx_eq(at_dc.wet_dry_ratio, 1.0, 1e-4));
    assert!(approx_eq(
        at_dc.early_send_linear + at_dc.late_send_linear,
        at_dc.wet_gain_linear,
        1e-9
    ));

    let near = spec
        .evaluate_ratio(dc * 0.25, 343.0)
        .map_err(|e| e.to_string())?;
    let far = spec
        .evaluate_ratio(dc * 4.0, 343.0)
        .map_err(|e| e.to_string())?;
    assert!(near.drr_db > 0.0 && far.drr_db < 0.0);
    assert!(near.dry_gain_linear > far.dry_gain_linear);
    assert!(far.wet_gain_linear > near.wet_gain_linear);

    let hall = ReverbSendRatioSpec::concert_hall();
    assert!(hall.critical_distance_m().map_err(|e| e.to_string())? > dc);
    for law in [
        ReverbBalanceLaw::EnergyConserving,
        ReverbBalanceLaw::EqualPower,
        ReverbBalanceLaw::LinearCrossfade,
        ReverbBalanceLaw::PerceptualDrr,
    ] {
        let mut s = ReverbSendRatioSpec::concert_hall();
        s.balance_law = law;
        let eval = s.evaluate_ratio(5.0, 343.0).map_err(|e| e.to_string())?;
        assert!(eval.dry_gain_linear >= 0.0 && eval.dry_gain_linear <= 1.0);
        assert!(eval.wet_gain_linear >= 0.0 && eval.pre_delay_ms >= 0.0);
    }
    Ok(())
}

#[test]
fn test_spatial_spec_presets_eval_and_fingerprint() -> Result<(), String> {
    let catalog = SpatialAttenuationSpec::preset_catalog();
    assert_eq!(catalog.len(), 3);
    let studio =
        SpatialAttenuationSpec::from_preset_id("studio_standard_v1").map_err(|e| e.to_string())?;
    let fp1 = studio.compute_fingerprint();
    let fp2 = studio.compute_fingerprint();
    assert_eq!(fp1, fp2);
    assert_eq!(fp1.hex.len(), 16);

    let hall = SpatialAttenuationSpec::concert_hall_reference();
    assert_ne!(fp1.fnv1a_64, hall.compute_fingerprint().fnv1a_64);
    assert!(SpatialAttenuationSpec::from_preset_id("missing").is_err());

    let desert = SpatialAttenuationSpec::outdoor_arid_desert();
    let eval = desert
        .evaluate_at_distance(50.0)
        .map_err(|e| e.to_string())?;
    assert_eq!(eval.band_points.len(), desert.band_set.band_count());
    assert_eq!(eval.proximity_points.len(), desert.band_set.band_count());
    assert!(eval.maximum_air_loss_db() > 0.0);
    assert!(eval.minimum_combined_gain_db() < eval.distance_gain_db);
    assert!(eval.recommended_lpf_cutoff_hz <= 20_000.0);
    assert!(eval.recommended_hpf_cutoff_hz >= 20.0);
    Ok(())
}

#[test]
fn test_all_error_messages_are_chinese() {
    let errors = [
        SpatialAttenuationError::NonFiniteValue {
            field: "d",
            value: f64::NAN,
        },
        SpatialAttenuationError::EmptyProfileId,
        SpatialAttenuationError::EmptyProfileLabel,
        SpatialAttenuationError::InvalidReferenceDistance { value_m: -1.0 },
        SpatialAttenuationError::InvalidMaxDistance {
            max_m: 1.0,
            ref_m: 2.0,
        },
        SpatialAttenuationError::DistanceOutOfRange {
            value_m: -1.0,
            min_m: 0.0,
            max_m: 100.0,
        },
        SpatialAttenuationError::InvalidRolloffFactor { value: -1.0 },
        SpatialAttenuationError::InvalidGainBounds {
            min_db: 0.0,
            max_db: -6.0,
        },
        SpatialAttenuationError::InvalidSoftKneeRatio { value: 0.9 },
        SpatialAttenuationError::InvalidFadeMarginRatio { value: 0.0 },
        SpatialAttenuationError::TemperatureOutOfRange {
            temperature_c: 99.0,
        },
        SpatialAttenuationError::HumidityOutOfRange {
            humidity_pct: 120.0,
        },
        SpatialAttenuationError::PressureOutOfRange { pressure_kpa: 10.0 },
        SpatialAttenuationError::FrequencyOutOfRange { freq_hz: 1.0 },
        SpatialAttenuationError::InvalidRoomVolume { volume_m3: 0.0 },
        SpatialAttenuationError::InvalidRt60 { rt60_sec: 0.0 },
        SpatialAttenuationError::InvalidDirectivityQ { value: 0.1 },
        SpatialAttenuationError::InvalidCriticalDistanceOverride { value_m: 0.0 },
        SpatialAttenuationError::InvalidCompensationStrength { value: 2.0 },
        SpatialAttenuationError::InvalidProximityDistanceWindow {
            ref_m: 2.0,
            max_m: 1.0,
        },
        SpatialAttenuationError::InvalidProximityGainLimits {
            max_cut_db: 1.0,
            max_boost_db: -1.0,
        },
        SpatialAttenuationError::InvalidHpfAnchor { freq_hz: 5.0 },
        SpatialAttenuationError::InvalidEarlyReflectionRatio { value: 1.5 },
        SpatialAttenuationError::InvalidTargetLossDb { loss_db: 0.0 },
        SpatialAttenuationError::InvalidPreDelayBase { pre_delay_ms: -5.0 },
        SpatialAttenuationError::InvalidDepthExponent { exponent: 9.0 },
        SpatialAttenuationError::InvalidReverbGainBounds {
            min_dry_db: 5.0,
            max_wet_db: 20.0,
        },
        SpatialAttenuationError::PresetNotFound {
            preset_id: "x".to_string(),
        },
    ];
    for err in errors {
        assert!(!err.code().is_empty());
        assert!(contains_cjk(err.message_zh()));
        assert!(!err.to_string().is_empty());
    }
}
