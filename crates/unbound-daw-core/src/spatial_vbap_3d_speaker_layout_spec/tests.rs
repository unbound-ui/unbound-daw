use super::*;

#[test]
fn spherical_to_unit_vector_roundtrip_and_axes() -> Result<(), String> {
    let front = SphericalSpeakerCoord::new(0.0, 0.0, 2.0).map_err(|e| e.to_string())?;
    let front_v = front.to_unit_vector();
    assert!((front_v.x - 0.0).abs() < 1.0e-12);
    assert!((front_v.y - 1.0).abs() < 1.0e-12);
    assert!((front_v.z - 0.0).abs() < 1.0e-12);

    let left_30 = SphericalSpeakerCoord::new(-30.0, 0.0, 2.5).map_err(|e| e.to_string())?;
    let left_v = left_30.to_unit_vector();
    assert!((left_v.x + 0.5).abs() < 1.0e-12);
    assert!((left_v.y - 0.866_025_403_784_438_6).abs() < 1.0e-12);
    assert!((left_v.z - 0.0).abs() < 1.0e-12);

    let elevated = SphericalSpeakerCoord::new(45.0, 45.0, 3.0).map_err(|e| e.to_string())?;
    let elev_v = elevated.to_unit_vector();
    let back = SphericalSpeakerCoord::from_unit_vector(elev_v, 3.0).map_err(|e| e.to_string())?;
    assert!((back.azimuth_deg - 45.0).abs() < 1.0e-9);
    assert!((back.elevation_deg - 45.0).abs() < 1.0e-9);
    assert!((back.distance_m - 3.0).abs() < 1.0e-12);
    Ok(())
}

#[test]
fn presets_build_valid_3d_convex_hull_triplets() -> Result<(), String> {
    let presets = [
        SpeakerLayoutPreset::Surround51,
        SpeakerLayoutPreset::Atmos714,
        SpeakerLayoutPreset::Atmos916,
        SpeakerLayoutPreset::Dome,
    ];

    for preset in presets {
        let layout =
            Vbap3dSpeakerLayout::from_preset(preset, 2.5, true, TriangulationConfig::default())
                .map_err(|e| e.to_string())?;
        assert!(!layout.triplets().is_empty());
        let snap = layout.snapshot(128);
        assert!(snap.valid_triplet_count >= 6);
        assert!(snap.min_determinant >= TriangulationConfig::default().min_determinant);
        assert!(snap.max_condition_number <= TriangulationConfig::default().max_condition_number);
        assert!(snap.spherical_coverage_ratio >= 0.95);
    }
    Ok(())
}

#[test]
fn exact_speaker_alignment_and_equal_power_conservation() -> Result<(), String> {
    let layout = Vbap3dSpeakerLayout::from_preset(
        SpeakerLayoutPreset::Atmos714,
        2.0,
        true,
        TriangulationConfig::default(),
    )
    .map_err(|e| e.to_string())?;

    let ltf_coord = SphericalSpeakerCoord::new(-45.0, 45.0, 2.0).map_err(|e| e.to_string())?;
    let (gains, active_triplet, fallback) =
        layout.solve_direction_gains(ltf_coord.to_unit_vector(), NormalizationLaw::EqualPowerL2);
    assert_eq!(fallback, PanningFallbackKind::ExactTriplet);
    assert!(active_triplet.is_some());

    let ltf_gain = match gains.get(&9) {
        Some(&v) => v,
        None => 0.0,
    };
    assert!((ltf_gain - 1.0).abs() < 1.0e-6);

    let total_power: f64 = gains.values().map(|g| g * g).sum();
    assert!((total_power - 1.0).abs() < 1.0e-9);

    let mid_coord = SphericalSpeakerCoord::new(15.0, 22.5, 2.0).map_err(|e| e.to_string())?;
    let (mid_gains, _, mid_fallback) =
        layout.solve_direction_gains(mid_coord.to_unit_vector(), NormalizationLaw::EqualPowerL2);
    assert_eq!(mid_fallback, PanningFallbackKind::ExactTriplet);
    let mid_power: f64 = mid_gains.values().map(|g| g * g).sum();
    assert!((mid_power - 1.0).abs() < 1.0e-9);
    for &val in mid_gains.values() {
        assert!(val >= 0.0);
    }
    Ok(())
}

#[test]
fn equal_amplitude_law_sums_to_unity() -> Result<(), String> {
    let layout = Vbap3dSpeakerLayout::from_preset(
        SpeakerLayoutPreset::Dome,
        3.0,
        true,
        TriangulationConfig::default(),
    )
    .map_err(|e| e.to_string())?;

    let dir = SphericalSpeakerCoord::new(25.0, 30.0, 3.0)
        .map_err(|e| e.to_string())?
        .to_unit_vector();
    let (gains, _, fallback) =
        layout.solve_direction_gains(dir, NormalizationLaw::EqualAmplitudeL1);
    assert_eq!(fallback, PanningFallbackKind::ExactTriplet);
    let sum_amp: f64 = gains.values().copied().sum();
    assert!((sum_amp - 1.0).abs() < 1.0e-9);
    Ok(())
}

#[test]
fn spread_and_divergence_broaden_energy_while_preserving_power() -> Result<(), String> {
    let layout = Vbap3dSpeakerLayout::from_preset(
        SpeakerLayoutPreset::Atmos916,
        2.0,
        true,
        TriangulationConfig::default(),
    )
    .map_err(|e| e.to_string())?;

    let coord = SphericalSpeakerCoord::new(0.0, 0.0, 2.0).map_err(|e| e.to_string())?;
    let point_src =
        VirtualSourceSpec::new(coord, 0.0, 0.0, 1.0, 2.0, 1.0).map_err(|e| e.to_string())?;
    let wide_src =
        VirtualSourceSpec::new(coord, 0.65, 0.35, 1.0, 2.0, 1.0).map_err(|e| e.to_string())?;

    let point_res = layout
        .pan_virtual_source(
            point_src,
            NormalizationLaw::EqualPowerL2,
            AirAbsorptionConfig::default(),
        )
        .map_err(|e| e.to_string())?;
    let wide_res = layout
        .pan_virtual_source(
            wide_src,
            NormalizationLaw::EqualPowerL2,
            AirAbsorptionConfig::default(),
        )
        .map_err(|e| e.to_string())?;

    assert!((point_res.total_power - 1.0).abs() < 1.0e-9);
    assert!((wide_res.total_power - 1.0).abs() < 1.0e-9);

    let active_point = point_res
        .speaker_gains
        .values()
        .filter(|&&g| g > 1.0e-4)
        .count();
    let active_wide = wide_res
        .speaker_gains
        .values()
        .filter(|&&g| g > 1.0e-4)
        .count();
    assert!(active_wide > active_point);
    Ok(())
}

#[test]
fn distance_attenuation_and_air_absorption_behave_monotonically() -> Result<(), String> {
    let near = compute_distance_attenuation(2.0, 2.0, 1.0).map_err(|e| e.to_string())?;
    let far = compute_distance_attenuation(8.0, 2.0, 1.0).map_err(|e| e.to_string())?;
    assert!((near.linear_gain - 1.0).abs() < 1.0e-12);
    assert!(far.linear_gain < near.linear_gain);
    assert!(far.attenuation_db < -10.0);

    let air_near =
        compute_air_absorption(2.0, AirAbsorptionConfig::default()).map_err(|e| e.to_string())?;
    let air_far =
        compute_air_absorption(25.0, AirAbsorptionConfig::default()).map_err(|e| e.to_string())?;
    assert!(air_far.attenuation_db_16khz > air_far.attenuation_db_8khz);
    assert!(air_far.attenuation_db_8khz > air_far.attenuation_db_4khz);
    assert!(air_far.attenuation_db_4khz > air_far.attenuation_db_1khz);
    assert!(air_far.attenuation_db_8khz > air_near.attenuation_db_8khz);
    assert!(air_far.equivalent_lpf_cutoff_hz < air_near.equivalent_lpf_cutoff_hz);
    Ok(())
}

#[test]
fn ill_conditioned_and_coplanar_inputs_are_guarded_with_zh_errors() -> Result<(), String> {
    let nan_err = SphericalSpeakerCoord::new(f64::NAN, 0.0, 2.0);
    match nan_err {
        Err(err) => assert!(err.message_zh().contains("非有限数值")),
        Ok(_) => return Err(String::from("应拒绝 NaN 方位角")),
    }

    let s1 = SpeakerDescriptor::new(
        1,
        "左",
        SpeakerChannelRole::Left,
        SphericalSpeakerCoord::new(-30.0, 0.0, 2.0).map_err(|e| e.to_string())?,
        false,
        false,
    )
    .map_err(|e| e.to_string())?;
    let s2 = SpeakerDescriptor::new(
        2,
        "右",
        SpeakerChannelRole::Right,
        SphericalSpeakerCoord::new(30.0, 0.0, 2.0).map_err(|e| e.to_string())?,
        false,
        false,
    )
    .map_err(|e| e.to_string())?;
    let s3 = SpeakerDescriptor::new(
        3,
        "后",
        SpeakerChannelRole::Custom,
        SphericalSpeakerCoord::new(180.0, 0.0, 2.0).map_err(|e| e.to_string())?,
        false,
        false,
    )
    .map_err(|e| e.to_string())?;

    let coplanar_res = Vbap3dSpeakerLayout::from_speakers(
        "纯平面退化阵列",
        vec![s1, s2, s3],
        TriangulationConfig::default(),
    );
    match coplanar_res {
        Err(Vbap3dLayoutError::NoValidConvexTriplets { .. }) => {}
        Err(other) => return Err(format!("错误类型不匹配：{other}")),
        Ok(_) => return Err(String::from("纯共面三点不应生成三维凸包")),
    }

    let dome = Vbap3dSpeakerLayout::from_preset(
        SpeakerLayoutPreset::Dome,
        2.0,
        true,
        TriangulationConfig::default(),
    )
    .map_err(|e| e.to_string())?;
    let collinear_triplet = dome.validate_triplet_ids([1, 5, 13]);
    match collinear_triplet {
        Err(Vbap3dLayoutError::IllConditionedTriplet { .. }) => {}
        Err(other) => return Err(format!("应返回病态三元组错误，实际为：{other}")),
        Ok(_) => return Err(String::from("共面过原点三元组应触发病态拦截")),
    }
    Ok(())
}

#[test]
fn deterministic_snapshot_and_diagnostic_report_are_reproducible() -> Result<(), String> {
    let layout_a = Vbap3dSpeakerLayout::from_preset(
        SpeakerLayoutPreset::Atmos714,
        2.5,
        true,
        TriangulationConfig::default(),
    )
    .map_err(|e| e.to_string())?;
    let layout_b = Vbap3dSpeakerLayout::from_preset(
        SpeakerLayoutPreset::Atmos714,
        2.5,
        true,
        TriangulationConfig::default(),
    )
    .map_err(|e| e.to_string())?;

    let report_a = layout_a.diagnostic_report(192);
    let report_b = layout_b.diagnostic_report(192);
    assert_eq!(report_a, report_b);
    assert!(report_a.is_healthy);
    assert_eq!(report_a.snapshot.active_real_speaker_count, 11);
    assert_eq!(report_a.snapshot.lfe_channel_count, 1);
    assert_eq!(report_a.snapshot.virtual_anchor_count, 1);
    assert!(!report_a.entries.is_empty());
    for entry in &report_a.entries {
        assert!(!entry.message_zh.is_empty());
    }
    Ok(())
}
