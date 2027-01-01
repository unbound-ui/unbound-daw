use super::{
    AirConditions, AirMediumPreset, DistanceAttenuationError, DistanceAttenuationModel,
    DistanceAttenuationSpec, DistanceZone, compute_cutoff_from_distance, db_to_linear_gain,
    distance_to_propagation_delay_ms, linear_gain_to_db, one_pole_lpf_coeff, sanitize_zero,
};

#[test]
fn error_messages_are_chinese_and_display_works() {
    let err = DistanceAttenuationError::NonFiniteInput {
        field: "distance_m",
    };
    assert!(err.message_zh().contains("非法数值"));
    assert!(err.to_string().contains("distance_m"));
    assert!(
        DistanceAttenuationError::NegativeDistance
            .message_zh()
            .contains("负数")
    );
    assert!(
        DistanceAttenuationError::InvalidReferenceDistance
            .message_zh()
            .contains("参考距离")
    );
    assert!(
        DistanceAttenuationError::InvalidMaxDistance
            .message_zh()
            .contains("最大")
    );
    assert!(
        DistanceAttenuationError::InvalidRolloffFactor
            .message_zh()
            .contains("滚降系数")
    );
    assert!(
        DistanceAttenuationError::InvalidCutoffRange
            .message_zh()
            .contains("截止频率")
    );
    assert!(
        DistanceAttenuationError::InvalidSampleRate
            .message_zh()
            .contains("采样率")
    );
    assert!(
        DistanceAttenuationError::InvalidAirAbsorptionRate
            .message_zh()
            .contains("空气吸收")
    );
    assert!(
        DistanceAttenuationError::InvalidHumidity
            .message_zh()
            .contains("湿度")
    );
    assert!(
        DistanceAttenuationError::InvalidTemperature
            .message_zh()
            .contains("温度")
    );
    assert!(
        DistanceAttenuationError::InvalidNearFieldBlend
            .message_zh()
            .contains("近场")
    );
    assert!(
        DistanceAttenuationError::InvalidGainFloor
            .message_zh()
            .contains("增益下限")
    );
    assert!(
        DistanceAttenuationError::NegativeLinearGain
            .message_zh()
            .contains("线性增益")
    );
}

#[test]
fn models_and_presets_expose_labels_and_defaults() {
    let models = [
        DistanceAttenuationModel::None,
        DistanceAttenuationModel::Linear,
        DistanceAttenuationModel::Inverse,
        DistanceAttenuationModel::Exponential,
        DistanceAttenuationModel::InverseClamped,
        DistanceAttenuationModel::LogarithmicDb,
    ];
    for model in models {
        assert!(!model.label_zh().is_empty());
        assert!(model.default_rolloff() >= 0.0);
    }
    assert!(DistanceAttenuationModel::Linear.is_clamped_at_max());
    assert!(DistanceAttenuationModel::InverseClamped.is_clamped_at_max());
    assert!(DistanceAttenuationModel::LogarithmicDb.is_clamped_at_max());
    assert!(!DistanceAttenuationModel::Inverse.is_clamped_at_max());

    let presets = [
        AirMediumPreset::StudioControlRoom,
        AirMediumPreset::ConcertHall,
        AirMediumPreset::OutdoorDry,
        AirMediumPreset::OutdoorHumid,
        AirMediumPreset::ColdHall,
    ];
    for preset in presets {
        assert!(!preset.label_zh().is_empty());
        assert_eq!(preset.conditions().validate(), Ok(()));
    }

    assert_eq!(DistanceZone::NearField.label_zh(), "近场");
    assert_eq!(DistanceZone::MidField.label_zh(), "中场");
    assert_eq!(DistanceZone::FarField.label_zh(), "远场");
}

#[test]
fn inverse_and_inverse_clamped_gain_behavior() {
    let mut spec = DistanceAttenuationSpec::default();
    assert_eq!(spec.evaluate_gain(0.5), Ok(1.0));
    assert_eq!(spec.evaluate_gain(1.0), Ok(1.0));
    assert_eq!(spec.evaluate_gain(2.0), Ok(0.5));
    let at_max = spec.evaluate_gain(50.0);
    let beyond = spec.evaluate_gain(200.0);
    assert_eq!(at_max, beyond);

    spec.model = DistanceAttenuationModel::Inverse;
    let inv_at_max = spec.evaluate_gain(50.0);
    let inv_beyond = spec.evaluate_gain(200.0);
    assert!(inv_beyond.is_ok() && inv_at_max.is_ok());
    if let (Ok(far), Ok(edge)) = (inv_beyond, inv_at_max) {
        assert!(far < edge);
    }
}

#[test]
fn linear_exponential_log_and_none_models() {
    let mut spec = DistanceAttenuationSpec {
        model: DistanceAttenuationModel::None,
        ..DistanceAttenuationSpec::default()
    };
    assert_eq!(spec.evaluate_gain(30.0), Ok(1.0));

    spec.model = DistanceAttenuationModel::Linear;
    spec.ref_distance_m = 1.0;
    spec.max_distance_m = 11.0;
    spec.rolloff_factor = 1.0;
    if let Ok(mid) = spec.evaluate_gain(6.0) {
        assert!((mid - 0.5).abs() < 1e-9);
    } else {
        assert!(false);
    }
    assert_eq!(spec.evaluate_gain(11.0), Ok(0.0));

    spec.model = DistanceAttenuationModel::Exponential;
    spec.rolloff_factor = 2.0;
    if let Ok(g) = spec.evaluate_gain(2.0) {
        assert!((g - 0.25).abs() < 1e-9);
    } else {
        assert!(false);
    }

    spec.model = DistanceAttenuationModel::LogarithmicDb;
    spec.rolloff_factor = 6.0;
    if let Ok(db) = spec.evaluate_gain_db(2.0) {
        assert!((db + 6.0).abs() < 1e-6);
    } else {
        assert!(false);
    }
}

#[test]
fn air_cutoff_is_monotonically_decreasing_with_distance() {
    let spec = DistanceAttenuationSpec {
        air_conditions: AirMediumPreset::OutdoorDry.conditions(),
        ..DistanceAttenuationSpec::default()
    };
    let dry_1m = spec.evaluate_air_cutoff_hz(1.0);
    let dry_10m = spec.evaluate_air_cutoff_hz(10.0);
    let dry_50m = spec.evaluate_air_cutoff_hz(50.0);
    if let (Ok(c1), Ok(c10), Ok(c50)) = (dry_1m, dry_10m, dry_50m) {
        assert!((c1 - spec.max_cutoff_hz).abs() < 1e-6);
        assert!(c10 < c1);
        assert!(c50 < c10);
        assert!(c50 >= spec.min_cutoff_hz);
    } else {
        assert!(false);
    }

    let humid_spec = DistanceAttenuationSpec {
        air_conditions: AirMediumPreset::OutdoorHumid.conditions(),
        ..spec
    };
    if let (Ok(c_dry), Ok(c_humid)) = (
        spec.evaluate_air_cutoff_hz(25.0),
        humid_spec.evaluate_air_cutoff_hz(25.0),
    ) {
        assert!(c_dry < c_humid);
    } else {
        assert!(false);
    }
}

#[test]
fn profile_and_curve_and_lpf_coeff_work() {
    let spec = DistanceAttenuationSpec::default();
    let curve = spec.evaluate_curve(&[0.5, 1.0, 10.0, 50.0, 80.0], 48_000.0);
    if let Ok(items) = curve {
        assert_eq!(items.len(), 5);
        assert_eq!(items[0].zone, DistanceZone::NearField);
        assert_eq!(items[1].zone, DistanceZone::NearField);
        assert_eq!(items[2].zone, DistanceZone::MidField);
        assert_eq!(items[3].zone, DistanceZone::FarField);
        assert_eq!(items[4].zone, DistanceZone::FarField);
        assert!(items[0].air_send_wet == 0.0);
        assert!(items[2].air_send_wet > 0.0 && items[2].air_send_wet < 1.0);
        assert!((items[3].air_send_wet - 1.0).abs() < 1e-9);
        assert!(items[2].lpf_alpha > 0.0 && items[2].lpf_alpha < 1.0);
    } else {
        assert!(false);
    }

    if let Ok(alpha) = spec.evaluate_lpf_coeff(10.0, 48_000.0) {
        assert!(alpha > 0.0 && alpha < 1.0);
    } else {
        assert!(false);
    }

    if let Ok(safe) = spec.effective_max_cutoff_for_sample_rate(16_000.0) {
        assert!((safe - 7_200.0).abs() < 1e-6);
    } else {
        assert!(false);
    }
}

#[test]
fn validation_rejects_invalid_inputs() {
    let bad_cond = AirConditions::new(20.0, 120.0, 0.5);
    assert_eq!(bad_cond, Err(DistanceAttenuationError::InvalidHumidity));

    let bad_temp = AirConditions::new(-80.0, 50.0, 0.5);
    assert_eq!(bad_temp, Err(DistanceAttenuationError::InvalidTemperature));

    let bad_abs = AirConditions::new(20.0, 50.0, -0.1);
    assert_eq!(
        bad_abs,
        Err(DistanceAttenuationError::InvalidAirAbsorptionRate)
    );

    let spec = DistanceAttenuationSpec {
        ref_distance_m: 10.0,
        max_distance_m: 5.0,
        ..DistanceAttenuationSpec::default()
    };
    assert_eq!(
        spec.validate(),
        Err(DistanceAttenuationError::InvalidReferenceDistance)
    );

    let eq_spec = DistanceAttenuationSpec {
        ref_distance_m: 5.0,
        max_distance_m: 5.0,
        ..DistanceAttenuationSpec::default()
    };
    assert_eq!(
        eq_spec.validate(),
        Err(DistanceAttenuationError::InvalidMaxDistance)
    );

    let valid = DistanceAttenuationSpec::default();
    assert_eq!(
        valid.evaluate_gain(-1.0),
        Err(DistanceAttenuationError::NegativeDistance)
    );
    assert_eq!(
        valid.evaluate_gain(f64::NAN),
        Err(DistanceAttenuationError::NonFiniteInput {
            field: "distance_m"
        })
    );
    assert_eq!(
        valid.evaluate_profile(2.0, 4_000.0),
        Err(DistanceAttenuationError::InvalidSampleRate)
    );
}

#[test]
fn utility_conversions_and_delay_accuracy() {
    assert_eq!(sanitize_zero(-0.0).to_bits(), 0.0_f64.to_bits());
    assert_eq!(linear_gain_to_db(0.0), Ok(-144.0));
    assert_eq!(db_to_linear_gain(-144.0), Ok(0.0));
    assert_eq!(
        linear_gain_to_db(-0.5),
        Err(DistanceAttenuationError::NegativeLinearGain)
    );
    if let (Ok(db), Ok(lin)) = (
        linear_gain_to_db(0.5),
        db_to_linear_gain(-6.020599913279624),
    ) {
        assert!((db + 6.020599913279624).abs() < 1e-6);
        assert!((lin - 0.5).abs() < 1e-6);
    } else {
        assert!(false);
    }
    if let Ok(cutoff) =
        compute_cutoff_from_distance(1.0, 1.0, 50.0, 800.0, 20_000.0, AirConditions::default())
    {
        assert!((cutoff - 20_000.0).abs() < 1e-6);
    } else {
        assert!(false);
    }
    if let Ok(coeff) = one_pole_lpf_coeff(1_000.0, 48_000.0) {
        assert!(coeff > 0.1 && coeff < 0.15);
    } else {
        assert!(false);
    }
    if let Ok(delay_ms) = distance_to_propagation_delay_ms(34.342, 20.0) {
        assert!((delay_ms - 100.0).abs() < 0.2);
    } else {
        assert!(false);
    }
}
