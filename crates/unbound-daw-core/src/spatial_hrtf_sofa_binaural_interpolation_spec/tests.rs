use super::*;
use std::collections::BTreeMap;

fn make_hrir_tap(len: usize, gain: f64, decay: f64) -> Vec<f64> {
    (0..len).map(|i| gain * decay.powi(i as i32)).collect()
}

fn build_sample_grid() -> Result<SofaSamplingGrid, String> {
    let metadata = SofaDatasetMetadata {
        dataset_id: "KEMAR-48K-MINPHASE".to_string(),
        convention: SofaConvention::SimpleFreeFieldHrir,
        sample_rate_hz: 48_000,
        hrir_length_samples: 16,
        head_radius_m: 0.0875,
        listener_ear_spacing_m: 0.175,
        is_minimum_phase: true,
        diffuse_field_equalized: true,
    };
    let mut grid = SofaSamplingGrid::new(metadata).map_err(|e| format!("{e}"))?;

    let specs = [
        (1, 0.0, 0.0, 0.8, 0.8, 0.0, 0.0),
        (2, 90.0, 0.0, 0.4, 1.0, 650.0, 8.0),
        (3, 0.0, 90.0, 0.7, 0.7, 0.0, 0.0),
        (4, -90.0, 0.0, 1.0, 0.4, -650.0, -8.0),
    ];

    for (node_id, az, el, l_gain, r_gain, itd, ild) in specs {
        let pos = SphericalCoordinate::new(az, el, 1.5).map_err(|e| format!("{e}"))?;
        let node = HrirMeasurementNode {
            node_id,
            position: pos,
            left_hrir: make_hrir_tap(16, l_gain, 0.65),
            right_hrir: make_hrir_tap(16, r_gain, 0.65),
            measured_itd_us: itd,
            measured_ild_db: ild,
        };
        grid.insert_node(node).map_err(|e| format!("{e}"))?;
    }

    grid.add_triangle(SphericalTriangle {
        triangle_id: 10,
        vertex_node_ids: [1, 2, 3],
    })
    .map_err(|e| format!("{e}"))?;
    grid.add_triangle(SphericalTriangle {
        triangle_id: 11,
        vertex_node_ids: [1, 4, 3],
    })
    .map_err(|e| format!("{e}"))?;

    Ok(grid)
}

fn build_sample_eq_profile() -> DiffuseFieldEqProfile {
    DiffuseFieldEqProfile {
        profile_id: "DF-STUDIO-REF".to_string(),
        headphone_model: "HD650-Ref".to_string(),
        target: HeadphoneEqTarget::DiffuseField,
        preamp_db: -2.0,
        bypass: false,
        bands: vec![
            EqBandSpec {
                band_id: 1,
                center_freq_hz: 1_000.0,
                gain_db: 3.0,
                q_factor: 1.4,
            },
            EqBandSpec {
                band_id: 2,
                center_freq_hz: 4_500.0,
                gain_db: -2.5,
                q_factor: 2.0,
            },
        ],
    }
}

fn build_sample_distance_config() -> NearFieldCompensationConfig {
    NearFieldCompensationConfig {
        model: DistanceAttenuationModel::InverseDistanceClamped,
        reference_distance_m: 1.0,
        min_distance_m: 0.15,
        max_distance_m: 30.0,
        rolloff_factor: 1.0,
        near_field_threshold_m: 1.0,
        max_near_field_ild_boost_db: 10.0,
        proximity_low_shelf_boost_db: 6.0,
    }
}

#[test]
fn spherical_cartesian_roundtrip_and_normalization() -> Result<(), String> {
    let coord = SphericalCoordinate::new(405.0, 30.0, 2.0).map_err(|e| format!("{e}"))?;
    assert!((coord.azimuth_deg - 45.0).abs() < 1e-9);
    let cart = coord.to_cartesian().map_err(|e| format!("{e}"))?;
    let back = SphericalCoordinate::from_cartesian(cart).map_err(|e| format!("{e}"))?;
    assert!((back.azimuth_deg - 45.0).abs() < 1e-6);
    assert!((back.elevation_deg - 30.0).abs() < 1e-6);
    assert!((back.distance_m - 2.0).abs() < 1e-6);

    let front = SphericalCoordinate::new(0.0, 0.0, 1.0).map_err(|e| format!("{e}"))?;
    let right = SphericalCoordinate::new(90.0, 0.0, 1.0).map_err(|e| format!("{e}"))?;
    let angle = front
        .great_circle_distance_deg(&right)
        .map_err(|e| format!("{e}"))?;
    assert!((angle - 90.0).abs() < 1e-6);
    Ok(())
}

#[test]
fn barycentric_interpolation_and_nearest_fallback() -> Result<(), String> {
    let grid = build_sample_grid()?;
    let inside = SphericalCoordinate::new(45.0, 35.0, 1.5).map_err(|e| format!("{e}"))?;
    let res = grid
        .interpolate_direction(&inside)
        .map_err(|e| format!("{e}"))?;
    assert_eq!(
        res.strategy_used,
        InterpolationStrategy::SphericalBarycentric
    );
    assert_eq!(res.triangle_id, Some(10));
    assert_eq!(res.node_weights.len(), 3);
    let weight_sum: f64 = res.node_weights.iter().map(|(_, w)| *w).sum();
    assert!((weight_sum - 1.0).abs() < 1e-9);
    assert!(res.node_weights.iter().all(|(_, w)| *w >= 0.0));
    assert!(res.angular_error_deg.abs() < 1e-9);

    let outside = SphericalCoordinate::new(170.0, -45.0, 1.5).map_err(|e| format!("{e}"))?;
    let fallback = grid
        .interpolate_direction(&outside)
        .map_err(|e| format!("{e}"))?;
    assert_eq!(
        fallback.strategy_used,
        InterpolationStrategy::NearestNeighborFallback
    );
    assert_eq!(fallback.triangle_id, None);
    assert_eq!(fallback.node_weights.len(), 1);
    assert!(fallback.angular_error_deg > 10.0);
    Ok(())
}

#[test]
fn woodworth_schlosberg_itd_and_fractional_delay_decomposition() -> Result<(), String> {
    let right = SphericalCoordinate::new(90.0, 0.0, 2.0).map_err(|e| format!("{e}"))?;
    let (itd_us, lateral_deg) =
        compute_woodworth_schlosberg_itd_us(&right, 0.0875, 343.0).map_err(|e| format!("{e}"))?;
    assert!((lateral_deg - 90.0).abs() < 1e-6);
    let expected_itd_us = (0.0875 / 343.0) * (std::f64::consts::FRAC_PI_2 + 1.0) * 1_000_000.0;
    assert!((itd_us - expected_itd_us).abs() < 1e-6);

    let left = SphericalCoordinate::new(-90.0, 0.0, 2.0).map_err(|e| format!("{e}"))?;
    let (left_itd_us, _) =
        compute_woodworth_schlosberg_itd_us(&left, 0.0875, 343.0).map_err(|e| format!("{e}"))?;
    assert!((left_itd_us + expected_itd_us).abs() < 1e-6);

    let delay = decompose_fractional_delay(12.35).map_err(|e| format!("{e}"))?;
    assert_eq!(delay.integer_samples, 12);
    assert!((delay.fractional_part - 0.35).abs() < 1e-9);
    let tap_sum: f64 = delay.lagrange_taps.iter().sum();
    assert!((tap_sum - 1.0).abs() < 1e-9);
    assert!(delay.allpass_coeff > 0.0 && delay.allpass_coeff < 1.0);
    Ok(())
}

#[test]
fn minimum_phase_hrir_reconstruction_energy_and_peak_limit() -> Result<(), String> {
    let grid = build_sample_grid()?;
    let query = SphericalCoordinate::new(45.0, 25.0, 1.5).map_err(|e| format!("{e}"))?;
    let interp = grid
        .interpolate_direction(&query)
        .map_err(|e| format!("{e}"))?;
    let delay_pair = compute_binaural_delay_pair(
        &grid,
        &query,
        &interp,
        ItdModel::HybridBlend {
            analytic_weight: 0.6,
        },
        343.0,
    )
    .map_err(|e| format!("{e}"))?;
    let recon = reconstruct_minimum_phase_hrir(
        &grid,
        &interp,
        delay_pair,
        &MinimumPhaseReconstructionConfig {
            enable_energy_normalization: true,
            dc_block_enabled: true,
            max_peak_linear: 0.95,
        },
    )
    .map_err(|e| format!("{e}"))?;

    assert_eq!(recon.left_ir.len(), 16);
    assert_eq!(recon.right_ir.len(), 16);
    assert!(recon.left_ir.iter().all(|v| v.abs() <= 0.95 + 1e-9));
    assert!(recon.right_ir.iter().all(|v| v.abs() <= 0.95 + 1e-9));
    assert!(recon.effective_ild_db > 0.0);
    assert!(recon.delay_pair.left_delay.total_delay_samples > 0.0);
    assert!((recon.delay_pair.right_delay.total_delay_samples).abs() < 1e-9);
    Ok(())
}

#[test]
fn head_tracking_quaternion_euler_and_world_transform() -> Result<(), String> {
    let euler = EulerAnglesDeg {
        yaw_deg: 90.0,
        pitch_deg: 0.0,
        roll_deg: 0.0,
    };
    let quat = Quaternion::from_euler_deg(euler).map_err(|e| format!("{e}"))?;
    let back = quat.to_euler_deg().map_err(|e| format!("{e}"))?;
    assert!((back.yaw_deg - 90.0).abs() < 1e-5);
    assert!(back.pitch_deg.abs() < 1e-5);
    assert!(back.roll_deg.abs() < 1e-5);

    let pose = HeadTrackingPose {
        orientation: quat,
        position_m: CartesianVec3::zero(),
        timestamp_us: 1_000_000,
        tracking_confidence: 0.98,
    };
    let world_front = CartesianVec3::new(0.0, 2.0, 0.0).map_err(|e| format!("{e}"))?;
    let rel = pose
        .world_to_head_relative(world_front)
        .map_err(|e| format!("{e}"))?;
    assert!((rel.azimuth_deg - 90.0).abs() < 1e-5);
    assert!(rel.elevation_deg.abs() < 1e-5);
    assert!((rel.distance_m - 2.0).abs() < 1e-6);
    Ok(())
}

#[test]
fn distance_attenuation_and_near_field_ild_boost() -> Result<(), String> {
    let cfg = build_sample_distance_config();
    let near_right = SphericalCoordinate::new(90.0, 0.0, 0.3).map_err(|e| format!("{e}"))?;
    let near_res = evaluate_distance_acoustics(&near_right, &cfg).map_err(|e| format!("{e}"))?;
    assert!(near_res.is_near_field);
    assert!(near_res.near_field_ild_boost_db > 6.5);
    assert!(near_res.right_near_field_gain_linear > near_res.left_near_field_gain_linear);
    assert!(near_res.proximity_low_shelf_db > 4.0);

    let far_right = SphericalCoordinate::new(90.0, 0.0, 4.0).map_err(|e| format!("{e}"))?;
    let far_res = evaluate_distance_acoustics(&far_right, &cfg).map_err(|e| format!("{e}"))?;
    assert!(!far_res.is_near_field);
    assert!((far_res.near_field_ild_boost_db).abs() < 1e-9);
    assert!(far_res.attenuation_linear < 0.3);
    assert!(far_res.attenuation_db < -10.0);
    Ok(())
}

#[test]
fn diffuse_field_eq_evaluation_and_bypass() -> Result<(), String> {
    let mut eq = build_sample_eq_profile();
    let gain_1k = eq
        .evaluate_magnitude_db(1_000.0, 48_000)
        .map_err(|e| format!("{e}"))?;
    assert!((gain_1k - 1.0).abs() < 0.35);

    eq.bypass = true;
    let bypass_gain = eq
        .evaluate_magnitude_db(1_000.0, 48_000)
        .map_err(|e| format!("{e}"))?;
    assert!((bypass_gain).abs() < 1e-9);
    Ok(())
}

#[test]
fn render_plan_validator_end_to_end_and_error_checks() -> Result<(), String> {
    let grid = build_sample_grid()?;
    let mut sources = BTreeMap::new();
    sources.insert(
        "lead_vocal".to_string(),
        CartesianVec3::new(0.4, 1.2, 0.3).map_err(|e| format!("{e}"))?,
    );
    sources.insert(
        "pad_left".to_string(),
        CartesianVec3::new(-0.8, 1.0, 0.5).map_err(|e| format!("{e}"))?,
    );

    let plan = BinauralRenderPlan {
        grid,
        head_pose: HeadTrackingPose {
            orientation: Quaternion::identity(),
            position_m: CartesianVec3::zero(),
            timestamp_us: 42_000,
            tracking_confidence: 1.0,
        },
        sources,
        itd_model: ItdModel::WoodworthSchlosberg,
        reconstruction_config: MinimumPhaseReconstructionConfig {
            enable_energy_normalization: true,
            dc_block_enabled: false,
            max_peak_linear: 1.0,
        },
        distance_config: build_sample_distance_config(),
        eq_profile: build_sample_eq_profile(),
        speed_of_sound_mps: BinauralRenderPlan::default_speed_of_sound_mps(),
        max_allowed_angular_error_deg: 5.0,
    };

    let report =
        BinauralRenderValidator::validate_and_evaluate(&plan).map_err(|e| format!("{e}"))?;
    assert_eq!(report.total_sources, 2);
    assert_eq!(report.barycentric_hit_count, 2);
    assert_eq!(report.fallback_count, 0);
    assert!(report.eq_active);
    assert!(report.max_abs_itd_us > 100.0);
    assert!(report.max_angular_error_deg < 1e-9);

    let mut strict_plan = plan.clone();
    strict_plan.sources.insert(
        "rear_below".to_string(),
        CartesianVec3::new(0.0, -1.0, -1.0).map_err(|e| format!("{e}"))?,
    );
    let err = match BinauralRenderValidator::validate_and_evaluate(&strict_plan) {
        Ok(_) => return Err("预期应触发角度误差超限错误".to_string()),
        Err(err) => err,
    };
    let msg = format!("{err}");
    assert!(msg.contains("rear_below"));
    assert!(msg.contains("超出允许上限"));
    Ok(())
}

#[test]
fn validation_rejects_invalid_inputs_with_chinese_errors() -> Result<(), String> {
    let bad_coord = SphericalCoordinate::new(0.0, 95.0, 1.0);
    match bad_coord {
        Err(err) => assert!(format!("{err}").contains("仰角")),
        Ok(_) => return Err("预期应拒绝超出范围的仰角".to_string()),
    }

    let bad_eq = DiffuseFieldEqProfile {
        profile_id: "BAD-EQ".to_string(),
        headphone_model: "Test".to_string(),
        target: HeadphoneEqTarget::DiffuseField,
        preamp_db: 0.0,
        bypass: false,
        bands: vec![EqBandSpec {
            band_id: 1,
            center_freq_hz: 30_000.0,
            gain_db: 2.0,
            q_factor: 1.0,
        }],
    };
    match bad_eq.validate(48_000) {
        Err(err) => assert!(format!("{err}").contains("奈奎斯特频率")),
        Ok(_) => return Err("预期应拒绝超过奈奎斯特频率的均衡频段".to_string()),
    }

    let mut grid = build_sample_grid()?;
    let dup = grid.add_triangle(SphericalTriangle {
        triangle_id: 99,
        vertex_node_ids: [1, 1, 2],
    });
    match dup {
        Err(err) => assert!(format!("{err}").contains("互不相同")),
        Ok(_) => return Err("预期应拒绝退化三角形".to_string()),
    }
    Ok(())
}
