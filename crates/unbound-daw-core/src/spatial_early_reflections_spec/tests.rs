use super::*;

fn sample_room() -> RoomDimensions {
    RoomDimensions {
        width_x_m: 6.0,
        length_y_m: 8.0,
        height_z_m: 3.0,
    }
}

fn assert_close(actual: f64, expected: f64, tol: f64) {
    assert!(
        (actual - expected).abs() <= tol,
        "expected {expected}, got {actual}, tol {tol}"
    );
}

#[test]
fn first_order_count_and_exact_positions() {
    let dims = sample_room();
    let source = Point3D {
        x: 2.0,
        y: 3.0,
        z: 1.5,
    };
    let listener = Point3D {
        x: 3.0,
        y: 5.0,
        z: 1.2,
    };
    let mut cfg = EarlyReflectionConfig::studio_default(dims, source, listener);
    cfg.max_order = 1;
    cfg.absorption = match RoomAbsorptionProfile::uniform(0.36) {
        Ok(profile) => profile,
        Err(err) => {
            assert!(err.message_zh().is_empty(), "{err}");
            return;
        }
    };

    let plan = match compute_early_reflections(&cfg) {
        Ok(plan) => plan,
        Err(err) => {
            assert!(err.message_zh().is_empty(), "{err}");
            return;
        }
    };

    assert_eq!(plan.taps.len(), 7);
    assert_eq!(plan.first_order_taps().len(), 6);
    assert_eq!(plan.taps[0].order, 0);
    assert_close(plan.taps[0].pressure_gain_broadband, 1.0, 1e-12);
    assert_close(plan.taps[0].distance_m, plan.direct_distance_m, 1e-12);

    let first_orders = plan.first_order_taps();
    let left = first_orders.iter().find(|t| t.bounce_counts[0] == 1);
    let right = first_orders.iter().find(|t| t.bounce_counts[1] == 1);
    let back = first_orders.iter().find(|t| t.bounce_counts[2] == 1);
    let front = first_orders.iter().find(|t| t.bounce_counts[3] == 1);
    let floor = first_orders.iter().find(|t| t.bounce_counts[4] == 1);
    let ceiling = first_orders.iter().find(|t| t.bounce_counts[5] == 1);

    assert_eq!(left.map(|t| t.image_position.x), Some(-2.0));
    assert_eq!(right.map(|t| t.image_position.x), Some(10.0));
    assert_eq!(back.map(|t| t.image_position.y), Some(-3.0));
    assert_eq!(front.map(|t| t.image_position.y), Some(13.0));
    assert_eq!(floor.map(|t| t.image_position.z), Some(-1.5));
    assert_eq!(ceiling.map(|t| t.image_position.z), Some(4.5));

    for tap in first_orders {
        let expected_refl = (1.0_f64 - 0.36).sqrt();
        let expected_gain = (plan.direct_distance_m / tap.distance_m) * expected_refl;
        assert_close(tap.pressure_gain_broadband, expected_gain, 1e-12);
    }
}

#[test]
fn second_order_reflection_count_matches_shoebox_formula() {
    let dims = sample_room();
    let source = Point3D {
        x: 2.0,
        y: 2.5,
        z: 1.4,
    };
    let listener = Point3D {
        x: 4.0,
        y: 5.5,
        z: 1.6,
    };
    let mut cfg = EarlyReflectionConfig::studio_default(dims, source, listener);
    cfg.max_order = 2;
    cfg.max_delay_ms = 500.0;
    cfg.include_direct_path = false;
    cfg.max_reflections = 1024;

    let plan = match compute_early_reflections(&cfg) {
        Ok(plan) => plan,
        Err(err) => {
            assert!(err.message_zh().is_empty(), "{err}");
            return;
        }
    };

    let order1_count = plan.taps.iter().filter(|t| t.order == 1).count();
    let order2_count = plan.taps.iter().filter(|t| t.order == 2).count();
    assert_eq!(order1_count, 6);
    assert_eq!(order2_count, 18);
    assert_eq!(plan.taps.len(), 24);
}

#[test]
fn absorption_and_rt60_consistency() {
    let dims = sample_room();
    let profile = match RoomAbsorptionProfile::uniform(0.25) {
        Ok(profile) => profile,
        Err(err) => {
            assert!(err.message_zh().is_empty(), "{err}");
            return;
        }
    };
    let volume = dims.volume_m3();
    let area = dims.surface_area_m2();
    assert_close(volume, 144.0, 1e-12);
    assert_close(area, 180.0, 1e-12);
    assert_close(profile.equivalent_absorption_area_m2(dims), 45.0, 1e-12);

    let sabine = match profile.sabine_rt60_s(dims) {
        Ok(v) => v,
        Err(err) => {
            assert!(err.message_zh().is_empty(), "{err}");
            return;
        }
    };
    let eyring = match profile.eyring_rt60_s(dims) {
        Ok(v) => v,
        Err(err) => {
            assert!(err.message_zh().is_empty(), "{err}");
            return;
        }
    };
    assert_close(sabine, 0.161 * 144.0 / 45.0, 1e-9);
    assert!(eyring < sabine);
}

#[test]
fn validation_errors_are_chinese_and_specific() {
    let dims = sample_room();
    let inside_a = Point3D {
        x: 2.0,
        y: 3.0,
        z: 1.5,
    };
    let inside_b = Point3D {
        x: 2.0,
        y: 3.0,
        z: 1.5,
    };

    let err_nan = Point3D::new(f64::NAN, 1.0, 1.0);
    assert!(matches!(
        err_nan,
        Err(SpatialEarlyReflectionsError::NonFiniteValue { .. })
    ));

    let err_dim = RoomDimensions::new(0.1, 4.0, 3.0);
    assert!(matches!(
        err_dim,
        Err(SpatialEarlyReflectionsError::InvalidRoomDimension { .. })
    ));

    let mut cfg = EarlyReflectionConfig::studio_default(dims, inside_a, inside_b);
    let err_coincident = compute_early_reflections(&cfg);
    assert!(matches!(
        err_coincident,
        Err(SpatialEarlyReflectionsError::CoincidentSourceAndListener { .. })
    ));
    if let Err(err) = err_coincident {
        assert!(err.message_zh().contains("声源与听音点"));
    }

    cfg.listener = Point3D {
        x: 3.0,
        y: 4.0,
        z: 1.5,
    };
    cfg.max_order = 5;
    assert!(matches!(
        compute_early_reflections(&cfg),
        Err(SpatialEarlyReflectionsError::InvalidReflectionOrder { .. })
    ));

    cfg.max_order = 1;
    cfg.source = Point3D {
        x: 0.01,
        y: 2.0,
        z: 1.5,
    };
    assert!(matches!(
        compute_early_reflections(&cfg),
        Err(SpatialEarlyReflectionsError::PointOutOfBounds { .. })
    ));

    let err_abs = AbsorptionSpectrum::uniform(1.2);
    assert!(matches!(
        err_abs,
        Err(SpatialEarlyReflectionsError::InvalidAbsorption { .. })
    ));

    let zero_profile = match RoomAbsorptionProfile::uniform(0.0) {
        Ok(p) => p,
        Err(err) => {
            assert!(err.message_zh().is_empty(), "{err}");
            return;
        }
    };
    assert!(matches!(
        zero_profile.sabine_rt60_s(dims),
        Err(SpatialEarlyReflectionsError::ZeroAbsorptionForRt60)
    ));
}

#[test]
fn deterministic_sorting_and_direction_angles() {
    let dims = sample_room();
    let source = Point3D {
        x: 3.0,
        y: 6.0,
        z: 1.5,
    };
    let listener = Point3D {
        x: 3.0,
        y: 2.0,
        z: 1.5,
    };
    let cfg = EarlyReflectionConfig::studio_default(dims, source, listener);
    let plan_a = match compute_early_reflections(&cfg) {
        Ok(plan) => plan,
        Err(err) => {
            assert!(err.message_zh().is_empty(), "{err}");
            return;
        }
    };
    let plan_b = match compute_early_reflections(&cfg) {
        Ok(plan) => plan,
        Err(err) => {
            assert!(err.message_zh().is_empty(), "{err}");
            return;
        }
    };
    assert_eq!(plan_a, plan_b);
    assert_close(plan_a.taps[0].azimuth_deg, 0.0, 1e-12);
    assert_close(plan_a.taps[0].elevation_deg, 0.0, 1e-12);
    assert!(plan_a.early_energy_ratio() > 0.0);

    for window in plan_a.taps.windows(2) {
        assert!(window[0].delay_ms <= window[1].delay_ms);
    }
}

#[test]
fn material_presets_are_all_valid() {
    let presets = [
        WallMaterialPreset::Concrete,
        WallMaterialPreset::Plasterboard,
        WallMaterialPreset::WoodPanel,
        WallMaterialPreset::CarpetedFloor,
        WallMaterialPreset::AcousticFoam,
        WallMaterialPreset::GlassWindow,
        WallMaterialPreset::HeavyCurtain,
    ];
    for preset in presets {
        assert!(!preset.label_zh().is_empty());
        assert!(
            preset
                .absorption_spectrum()
                .validate(WallFace::LeftXMin)
                .is_ok()
        );
    }
    assert_eq!(AbsorptionSpectrum::band_frequencies_hz().len(), 6);
    assert_eq!(WallFace::all().len(), 6);
}
