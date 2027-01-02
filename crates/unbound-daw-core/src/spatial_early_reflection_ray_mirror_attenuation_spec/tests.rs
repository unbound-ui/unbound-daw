use super::*;

fn sample_room() -> Result<RoomAcoustics, ReflectionSpecError> {
    let dims = RoomDimensions::new(8.0, 6.0, 3.0)?;
    let mut materials = BTreeMap::new();
    materials.insert(
        WallFace::NegX,
        WallMaterial::WoodPanel.absorption_spectrum(),
    );
    materials.insert(
        WallFace::PosX,
        WallMaterial::WoodPanel.absorption_spectrum(),
    );
    materials.insert(WallFace::NegY, WallMaterial::Concrete.absorption_spectrum());
    materials.insert(WallFace::PosY, WallMaterial::Glass.absorption_spectrum());
    materials.insert(WallFace::NegZ, WallMaterial::Carpet.absorption_spectrum());
    materials.insert(
        WallFace::PosZ,
        WallMaterial::AcousticFoam.absorption_spectrum(),
    );
    RoomAcoustics::new(dims, materials)
}

fn default_config() -> RayBudgetConfig {
    RayBudgetConfig {
        max_order: 2,
        max_rays: 64,
        max_delay_ms: 120.0,
        reference_distance_m: 1.0,
        speed_of_sound_mps: 343.0,
    }
}

#[test]
fn frequency_bands_and_materials_metadata() {
    let bands = FrequencyBand::all();
    assert_eq!(bands.len(), 6);
    assert_eq!(bands[0].center_hz(), 125.0);
    assert_eq!(bands[5].center_hz(), 4000.0);
    assert_eq!(bands[2].label(), "500 Hz");

    let materials = WallMaterial::all();
    assert_eq!(materials.len(), 5);
    assert_eq!(WallMaterial::Concrete.label(), "混泥土");
    assert_eq!(WallMaterial::WoodPanel.label(), "木板");
    assert_eq!(WallMaterial::Carpet.label(), "地毯");
    assert_eq!(WallMaterial::Glass.label(), "玻璃");
    assert_eq!(WallMaterial::AcousticFoam.label(), "吸音棉");

    for material in materials {
        let spectrum = material.absorption_spectrum();
        assert!(spectrum.validate().is_ok());
        assert_eq!(spectrum.as_map().len(), 6);
    }

    let concrete_mid = WallMaterial::Concrete
        .absorption_spectrum()
        .get(FrequencyBand::Hz1000);
    let foam_mid = WallMaterial::AcousticFoam
        .absorption_spectrum()
        .get(FrequencyBand::Hz1000);
    assert!(matches!(concrete_mid, Ok(c) if c < 0.05));
    assert!(matches!(foam_mid, Ok(a) if a > 0.8));
}

#[test]
fn theoretical_image_counts_match_order_shell() {
    assert_eq!(count_theoretical_images_for_order(0), 1);
    assert_eq!(count_theoretical_images_for_order(1), 6);
    assert_eq!(count_theoretical_images_for_order(2), 18);
    assert_eq!(count_theoretical_images_for_order(3), 38);
}

#[test]
fn mirror_positions_and_bounce_counts_are_exact() -> Result<(), ReflectionSpecError> {
    let dims = RoomDimensions::new(8.0, 6.0, 3.0)?;
    let source = Vec3::new(2.0, 1.5, 1.2);

    assert_eq!(compute_image_position(&dims, source, 0, 0, 0), source);
    assert_eq!(
        compute_image_position(&dims, source, 1, 0, 0),
        Vec3::new(14.0, 1.5, 1.2)
    );
    assert_eq!(
        compute_image_position(&dims, source, -1, 0, 0),
        Vec3::new(-2.0, 1.5, 1.2)
    );
    assert_eq!(
        compute_image_position(&dims, source, 2, -1, 1),
        Vec3::new(18.0, -1.5, 4.8)
    );

    let bounces = compute_face_bounces(2, -1, 3);
    assert_eq!(bounces.get(&WallFace::PosX), Some(&1));
    assert_eq!(bounces.get(&WallFace::NegX), Some(&1));
    assert_eq!(bounces.get(&WallFace::NegY), Some(&1));
    assert_eq!(bounces.get(&WallFace::PosY), Some(&0));
    assert_eq!(bounces.get(&WallFace::PosZ), Some(&2));
    assert_eq!(bounces.get(&WallFace::NegZ), Some(&1));
    let sum: u8 = bounces.values().copied().sum();
    assert_eq!(sum, 6);
    Ok(())
}

#[test]
fn arrival_angles_and_inverse_square_attenuation() -> Result<(), ReflectionSpecError> {
    let listener = Vec3::new(1.0, 1.0, 1.0);
    let front = compute_arrival_direction(listener, Vec3::new(3.0, 1.0, 1.0))?;
    assert!((front.azimuth_deg - 0.0).abs() < 1e-6);
    assert!((front.elevation_deg - 0.0).abs() < 1e-6);

    let left = compute_arrival_direction(listener, Vec3::new(1.0, 3.0, 1.0))?;
    assert!((left.azimuth_deg - 90.0).abs() < 1e-6);
    assert!((left.elevation_deg - 0.0).abs() < 1e-6);

    let overhead = compute_arrival_direction(listener, Vec3::new(1.0, 1.0, 4.0))?;
    assert!((overhead.elevation_deg - 90.0).abs() < 1e-6);

    assert_eq!(
        compute_arrival_direction(listener, listener),
        Err(ReflectionSpecError::ZeroDistance)
    );

    let g_ref = inverse_square_energy_gain(1.0, 1.0)?;
    let g_near = inverse_square_energy_gain(0.5, 1.0)?;
    let g_2m = inverse_square_energy_gain(2.0, 1.0)?;
    let g_4m = inverse_square_energy_gain(4.0, 1.0)?;
    assert!((g_ref - 1.0).abs() < 1e-12);
    assert!((g_near - 1.0).abs() < 1e-12);
    assert!((g_2m - 0.25).abs() < 1e-12);
    assert!((g_4m - 0.0625).abs() < 1e-12);
    Ok(())
}

#[test]
fn sabine_and_eyring_rt60_estimates() -> Result<(), ReflectionSpecError> {
    let dims = RoomDimensions::new(10.0, 8.0, 4.0)?;
    let concrete_room = RoomAcoustics::uniform_material(dims, WallMaterial::Concrete)?;
    let foam_room = RoomAcoustics::uniform_material(dims, WallMaterial::AcousticFoam)?;

    let concrete_report = concrete_room.rt60_report()?;
    let foam_report = foam_room.rt60_report()?;
    assert_eq!(concrete_report.sabine_rt60_s.len(), 6);
    assert_eq!(foam_report.eyring_rt60_s.len(), 6);

    for band in FrequencyBand::all() {
        let s_conc = concrete_report.sabine_rt60_s[&band];
        let e_conc = concrete_report.eyring_rt60_s[&band];
        let s_foam = foam_report.sabine_rt60_s[&band];
        let e_foam = foam_report.eyring_rt60_s[&band];
        assert!(e_conc <= s_conc);
        assert!(e_foam < s_foam);
        assert!(s_foam < s_conc);
    }

    let anechoic_spectrum = AbsorptionSpectrum::from_array([1.0; 6])?;
    let mut anechoic_map = BTreeMap::new();
    for face in WallFace::all() {
        anechoic_map.insert(face, anechoic_spectrum.clone());
    }
    let anechoic_room = RoomAcoustics::new(dims, anechoic_map)?;
    assert_eq!(anechoic_room.eyring_rt60_s(FrequencyBand::Hz1000)?, 0.0);
    Ok(())
}

#[test]
fn trace_early_reflections_respects_budget_and_spectral_decay() -> Result<(), ReflectionSpecError> {
    let room = sample_room()?;
    let source = Vec3::new(3.0, 2.0, 1.5);
    let listener = Vec3::new(5.0, 4.0, 1.5);
    let cfg = default_config();

    let result = trace_early_reflections(&room, source, listener, &cfg)?;
    assert_eq!(result.rays.len(), 24);
    assert!(!result.truncated_by_budget);
    assert_eq!(result.order_counts.get(&1), Some(&6));
    assert_eq!(result.order_counts.get(&2), Some(&18));
    assert_eq!(result.visited_faces.len(), 6);

    for window in result.rays.windows(2) {
        assert!(window[0].delay_ms <= window[1].delay_ms);
    }

    let mut tight_cfg = cfg;
    tight_cfg.max_rays = 5;
    let tight_result = trace_early_reflections(&room, source, listener, &tight_cfg)?;
    assert_eq!(tight_result.rays.len(), 5);
    assert!(tight_result.truncated_by_budget);

    let low_energy = result.aggregate_spectrum[&FrequencyBand::Hz125];
    let high_energy = result.aggregate_spectrum[&FrequencyBand::Hz4000];
    assert!(low_energy > high_energy);

    let first_ray = &result.rays[0];
    assert!(first_ray.distance_attenuation_db >= 0.0);
    assert!(
        first_ray.band_attenuation_db[&FrequencyBand::Hz1000] >= first_ray.distance_attenuation_db
    );
    Ok(())
}

#[test]
fn validation_errors_are_simplified_chinese() -> Result<(), ReflectionSpecError> {
    let bad_dim = RoomDimensions::new(-1.0, 4.0, 3.0);
    assert!(matches!(
        bad_dim,
        Err(ReflectionSpecError::InvalidDimension { axis: "X", .. })
    ));
    if let Err(err) = bad_dim {
        assert!(err.to_string().contains("房间尺寸非法"));
    }

    let bad_coeff = AbsorptionSpectrum::from_array([0.1, 0.2, 1.2, 0.3, 0.4, 0.5]);
    assert!(matches!(
        bad_coeff,
        Err(ReflectionSpecError::InvalidAbsorptionCoefficient { .. })
    ));
    if let Err(err) = bad_coeff {
        assert!(err.to_string().contains("吸声系数非法"));
    }

    let mut partial_map = BTreeMap::new();
    partial_map.insert(FrequencyBand::Hz125, 0.1);
    let missing_band = AbsorptionSpectrum::from_map(partial_map);
    assert!(matches!(
        missing_band,
        Err(ReflectionSpecError::MissingBandAbsorption { .. })
    ));

    let dims = RoomDimensions::new(4.0, 4.0, 3.0)?;
    let zero_spectrum = AbsorptionSpectrum::from_array([0.0; 6])?;
    let mut zero_walls = BTreeMap::new();
    for face in WallFace::all() {
        zero_walls.insert(face, zero_spectrum.clone());
    }
    let zero_room = RoomAcoustics::new(dims, zero_walls)?;
    let sabine_err = zero_room.sabine_rt60_s(FrequencyBand::Hz500);
    assert!(matches!(
        sabine_err,
        Err(ReflectionSpecError::ZeroTotalAbsorption { .. })
    ));
    if let Err(err) = sabine_err {
        assert!(err.to_string().contains("总吸声量非法"));
    }

    let room = sample_room()?;
    let cfg = default_config();
    let outside_err = trace_early_reflections(
        &room,
        Vec3::new(99.0, 1.0, 1.0),
        Vec3::new(1.0, 1.0, 1.0),
        &cfg,
    );
    assert!(matches!(
        outside_err,
        Err(ReflectionSpecError::PointOutOfRoom { role: "声源", .. })
    ));
    if let Err(err) = outside_err {
        assert!(err.to_string().contains("坐标越界"));
    }

    let mut bad_order = cfg;
    bad_order.max_order = 0;
    assert!(matches!(
        bad_order.validate(),
        Err(ReflectionSpecError::InvalidMaxOrder { value: 0 })
    ));
    Ok(())
}
