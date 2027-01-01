use super::{
    AcousticBand, AirMediumConfig, BandAbsorptionProfile, ConfigDiffField,
    EarlyReflectionSearchConfig, ImageSourceIndex, Point3D, RoomEarlyReflectionSpec,
    ShoeboxRoomGeometry, WallFace, WallMaterialMatrix, WallMaterialPreset,
    build_early_reflection_plan, compare_room_configs, compute_image_position,
    max_reflection_order_limit, max_room_dimension_m, min_room_dimension_m,
    min_source_listener_distance_m, min_wall_safety_margin_m, project_binaural,
};

fn build_sample_spec() -> Result<RoomEarlyReflectionSpec, String> {
    let geometry = ShoeboxRoomGeometry::new(6.0, 5.0, 3.0, 0.25).map_err(|e| e.to_string())?;
    Ok(RoomEarlyReflectionSpec {
        geometry,
        air: AirMediumConfig::standard_studio(),
        materials: WallMaterialMatrix::studio_control_room(),
        source_position: Point3D::new(2.0, 1.5, 1.4),
        listener_position: Point3D::new(4.0, 3.2, 1.2),
        search: EarlyReflectionSearchConfig::default_studio(),
    })
}

#[test]
fn normal_path_generates_sorted_taps_and_valid_summary() -> Result<(), String> {
    let spec = build_sample_spec()?;
    assert!(spec.geometry.volume_m3() > 89.9 && spec.geometry.volume_m3() < 90.1);
    assert!(spec.geometry.surface_area_m2() > 125.9 && spec.geometry.surface_area_m2() < 126.1);
    assert!(min_room_dimension_m() < max_room_dimension_m());
    assert!(min_wall_safety_margin_m() > 0.0);
    assert!(min_source_listener_distance_m() > 0.0);
    assert_eq!(max_reflection_order_limit(), 8);

    let plan = build_early_reflection_plan(&spec).map_err(|e| e.to_string())?;
    assert!(!plan.raw_reflections.is_empty());
    assert!(!plan.merged_taps.is_empty());
    assert!(plan.merged_taps.len() <= plan.raw_reflections.len());

    let Some(first) = plan.raw_reflections.first() else {
        return Err(String::from("反射结果为空"));
    };
    assert_eq!(first.order, 0);
    assert_eq!(
        first.index,
        ImageSourceIndex {
            nx: 0,
            ny: 0,
            nz: 0
        }
    );
    assert!(first.manhattan_distance_m >= first.euclidean_distance_m);

    for window in plan.raw_reflections.windows(2) {
        assert!(window[0].delay_ms <= window[1].delay_ms + 1e-12);
    }
    for window in plan.merged_taps.windows(2) {
        assert!(window[0].delay_ms <= window[1].delay_ms + 1e-9);
    }

    assert!(plan.summary.d50_ratio >= 0.0 && plan.summary.d50_ratio <= 1.0);
    assert!(plan.summary.c80_db.is_finite());
    assert!(plan.summary.early_to_direct_energy_ratio_db.is_finite());
    assert!(plan.summary.mean_first_order_delay_ms.is_some());
    assert_eq!(plan.summary.order_distribution.get(&1).copied(), Some(6));
    assert_eq!(plan.summary.band_mean_gain_db.len(), 4);
    assert_eq!(plan.summary.band_total_energy.len(), 4);
    Ok(())
}

#[test]
fn symmetric_cube_room_first_order_reflections_are_identical() -> Result<(), String> {
    let geometry = ShoeboxRoomGeometry::new(6.0, 6.0, 6.0, 0.2).map_err(|e| e.to_string())?;
    let center = Point3D::new(3.0, 3.0, 3.0);
    let listener = Point3D::new(3.0, 3.5, 3.0);
    let mut search = EarlyReflectionSearchConfig::default_studio();
    search.max_order = 1;
    search.merge_window_ms = 0.0;
    search.include_direct_sound = false;

    let spec = RoomEarlyReflectionSpec {
        geometry,
        air: AirMediumConfig::standard_studio(),
        materials: WallMaterialMatrix::uniform(WallMaterialPreset::Concrete),
        source_position: center,
        listener_position: listener,
        search,
    };

    let plan = build_early_reflection_plan(&spec).map_err(|e| e.to_string())?;
    assert_eq!(plan.raw_reflections.len(), 6);
    assert_eq!(plan.merged_taps.len(), 6);

    let pos_x = compute_image_position(
        &geometry,
        &center,
        ImageSourceIndex {
            nx: 1,
            ny: 0,
            nz: 0,
        },
    );
    let neg_x = compute_image_position(
        &geometry,
        &center,
        ImageSourceIndex {
            nx: -1,
            ny: 0,
            nz: 0,
        },
    );
    assert!((pos_x.x_m - 9.0).abs() < 1e-9);
    assert!((neg_x.x_m + 3.0).abs() < 1e-9);

    let mut x_pair = Vec::new();
    for item in &plan.raw_reflections {
        if item.index.ny == 0 && item.index.nz == 0 {
            x_pair.push(item);
        }
    }
    assert_eq!(x_pair.len(), 2);
    assert!((x_pair[0].euclidean_distance_m - x_pair[1].euclidean_distance_m).abs() < 1e-9);
    assert!((x_pair[0].broadband_gain - x_pair[1].broadband_gain).abs() < 1e-9);
    assert!((x_pair[0].binaural.itd_ms + x_pair[1].binaural.itd_ms).abs() < 1e-9);
    Ok(())
}

#[test]
fn wall_absorption_and_air_absorption_monotonicity() -> Result<(), String> {
    let geometry = ShoeboxRoomGeometry::new(8.0, 6.0, 4.0, 0.25).map_err(|e| e.to_string())?;
    let mut search = EarlyReflectionSearchConfig::default_studio();
    search.max_order = 2;
    search.include_direct_sound = false;

    let concrete_spec = RoomEarlyReflectionSpec {
        geometry,
        air: AirMediumConfig::standard_studio(),
        materials: WallMaterialMatrix::uniform(WallMaterialPreset::Concrete),
        source_position: Point3D::new(2.0, 2.0, 1.5),
        listener_position: Point3D::new(5.5, 4.0, 1.5),
        search,
    };
    let mut foam_spec = concrete_spec.clone();
    foam_spec.materials = WallMaterialMatrix::uniform(WallMaterialPreset::AcousticFoam);

    let concrete_plan = build_early_reflection_plan(&concrete_spec).map_err(|e| e.to_string())?;
    let foam_plan = build_early_reflection_plan(&foam_spec).map_err(|e| e.to_string())?;

    let concrete_mid = match concrete_plan
        .summary
        .band_total_energy
        .get(&AcousticBand::Mid1000Hz)
        .copied()
    {
        Some(v) => v,
        None => 0.0,
    };
    let foam_mid = match foam_plan
        .summary
        .band_total_energy
        .get(&AcousticBand::Mid1000Hz)
        .copied()
    {
        Some(v) => v,
        None => 0.0,
    };
    assert!(concrete_mid > foam_mid);

    let air = AirMediumConfig::standard_studio();
    let bands = AcousticBand::all();
    for pair in bands.windows(2) {
        let low_atten = air.air_absorption_db_per_m(pair[0]);
        let high_atten = air.air_absorption_db_per_m(pair[1]);
        assert!(high_atten > low_atten);
    }
    let gain_near = air.air_transmission_gain(AcousticBand::Air8000Hz, 2.0);
    let gain_far = air.air_transmission_gain(AcousticBand::Air8000Hz, 20.0);
    assert!(gain_near > gain_far);

    let dry_air = AirMediumConfig {
        temperature_c: 20.0,
        relative_humidity_pct: 15.0,
        static_pressure_kpa: 101.325,
    };
    let humid_air = AirMediumConfig {
        temperature_c: 20.0,
        relative_humidity_pct: 80.0,
        static_pressure_kpa: 101.325,
    };
    assert!(
        dry_air.air_absorption_db_per_m(AcousticBand::Air8000Hz)
            > humid_air.air_absorption_db_per_m(AcousticBand::Air8000Hz)
    );
    assert!(
        AirMediumConfig {
            temperature_c: 30.0,
            ..air
        }
        .speed_of_sound_m_s()
            > air.speed_of_sound_m_s()
    );
    Ok(())
}

#[test]
fn binaural_projection_constant_power_and_itd_sign() {
    let listener = Point3D::new(0.0, 0.0, 0.0);
    let right_target = Point3D::new(2.0, 0.0, 0.0);
    let left_target = Point3D::new(-2.0, 0.0, 0.0);
    let front_target = Point3D::new(0.0, 2.0, 0.0);

    let right = project_binaural(&listener, &right_target, 0.0, 0.0875, 343.0);
    let left = project_binaural(&listener, &left_target, 0.0, 0.0875, 343.0);
    let front = project_binaural(&listener, &front_target, 0.0, 0.0875, 343.0);

    assert!(right.itd_ms > 0.0);
    assert!(left.itd_ms < 0.0);
    assert!(front.itd_ms.abs() < 1e-9);
    assert!((right.azimuth_deg - 90.0).abs() < 1e-9);
    assert!((left.azimuth_deg + 90.0).abs() < 1e-9);
    assert!((front.azimuth_deg).abs() < 1e-9);

    for proj in [right, left, front] {
        let power = proj.pan_left_weight * proj.pan_left_weight
            + proj.pan_right_weight * proj.pan_right_weight;
        assert!((power - 1.0).abs() < 1e-9);
    }
}

#[test]
fn custom_material_and_config_diff_report() -> Result<(), String> {
    let baseline = build_sample_spec()?;
    let same_diff = compare_room_configs(&baseline, &baseline).map_err(|e| e.to_string())?;
    assert!(same_diff.is_equivalent);
    assert!(same_diff.changed_fields.is_empty());

    let mut candidate = baseline.clone();
    let custom = BandAbsorptionProfile::new(0.20, 0.35, 0.50, 0.65).map_err(|e| e.to_string())?;
    candidate
        .materials
        .set_face(WallFace::NegY, WallMaterialPreset::Custom(custom));
    candidate
        .materials
        .set_face(WallFace::PosY, WallMaterialPreset::GlassWindow);
    candidate
        .materials
        .set_face(WallFace::NegX, WallMaterialPreset::GypsumBoard);
    candidate.air.temperature_c = 26.0;
    candidate.geometry.length_x_m = 7.5;

    let diff = compare_room_configs(&baseline, &candidate).map_err(|e| e.to_string())?;
    assert!(!diff.is_equivalent);
    assert!(diff.changed_fields.contains(&ConfigDiffField::RoomGeometry));
    assert!(diff.changed_fields.contains(&ConfigDiffField::AirMedium));
    assert!(
        diff.changed_fields
            .contains(&ConfigDiffField::WallMaterials)
    );
    assert!(diff.volume_delta_m3 > 0.0);
    assert!(diff.speed_of_sound_delta_m_s > 0.0);
    Ok(())
}

#[test]
fn invalid_parameters_return_chinese_errors() -> Result<(), String> {
    let err_dim = ShoeboxRoomGeometry::new(0.5, 4.0, 3.0, 0.1);
    let Err(e1) = err_dim else {
        return Err(String::from("应拒绝过小房间尺寸"));
    };
    assert!(e1.message.contains("房间长度"));

    let err_margin = ShoeboxRoomGeometry::new(2.0, 2.0, 2.0, 1.0);
    let Err(e2) = err_margin else {
        return Err(String::from("应拒绝过大安全边距"));
    };
    assert!(e2.message.contains("安全边距"));

    let mut spec = build_sample_spec()?;
    spec.source_position = Point3D::new(0.05, 1.5, 1.4);
    let Err(e3) = build_early_reflection_plan(&spec) else {
        return Err(String::from("应拒绝越界声源位置"));
    };
    assert!(e3.message.contains("声源"));

    let mut close_spec = build_sample_spec()?;
    close_spec.listener_position = close_spec.source_position;
    let Err(e4) = build_early_reflection_plan(&close_spec) else {
        return Err(String::from("应拒绝重合的声源与听音点"));
    };
    assert!(e4.message.contains("间距过小"));

    let mut bad_order = build_sample_spec()?;
    bad_order.search.max_order = 12;
    let Err(e5) = build_early_reflection_plan(&bad_order) else {
        return Err(String::from("应拒绝超限反射阶数"));
    };
    assert!(e5.message.contains("最大反射阶数"));

    let mut missing_wall = build_sample_spec()?;
    missing_wall.materials.faces.remove(&WallFace::PosZ);
    let Err(e6) = build_early_reflection_plan(&missing_wall) else {
        return Err(String::from("应拒绝缺失墙体材质"));
    };
    assert!(e6.message.contains("墙体材质矩阵"));

    let bad_custom = BandAbsorptionProfile::new(1.2, 0.2, 0.2, 0.2);
    let Err(e7) = bad_custom else {
        return Err(String::from("应拒绝超范围吸声系数"));
    };
    assert!(e7.message.contains("吸声系数"));
    Ok(())
}

#[test]
fn deterministic_output_across_repeated_runs() -> Result<(), String> {
    let spec = build_sample_spec()?;
    let run_a = build_early_reflection_plan(&spec).map_err(|e| e.to_string())?;
    let run_b = build_early_reflection_plan(&spec).map_err(|e| e.to_string())?;
    assert_eq!(run_a, run_b);
    Ok(())
}
