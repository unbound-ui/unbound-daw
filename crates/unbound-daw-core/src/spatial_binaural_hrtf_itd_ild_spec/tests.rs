use std::f64::consts::FRAC_PI_2;

use super::*;

fn assert_close(actual: f64, target: f64, tol: f64) {
    assert!(
        (actual - target).abs() <= tol,
        "数值偏差超限：actual={actual}, target={target}, tol={tol}"
    );
}

#[test]
fn woodworth_itd_matches_spherical_head_physics() -> Result<(), BinauralHrtfError> {
    let config = AcousticHeadConfig::default();

    let front = SphericalDirection::new(0.0, 0.0, 2.0)?;
    let itd_front = compute_woodworth_itd(front, &config)?;
    assert_close(itd_front.itd_microseconds, 0.0, 1e-6);
    assert_eq!(itd_front.left_ear_delay.integer_samples, 0);
    assert_eq!(itd_front.right_ear_delay.integer_samples, 0);

    let right = SphericalDirection::new(90.0, 0.0, 2.0)?;
    let itd_right = compute_woodworth_itd(right, &config)?;
    let target_us = (0.0875 / 343.0) * (1.0 + FRAC_PI_2) * 1_000_000.0;
    assert_close(itd_right.itd_microseconds, target_us, 1e-3);
    assert_close(itd_right.itd_seconds, target_us / 1_000_000.0, 1e-9);
    assert_close(itd_right.lateral_angle_deg, 90.0, 1e-6);
    assert!(itd_right.left_ear_delay.total_samples > 31.0);
    assert_eq!(itd_right.right_ear_delay.integer_samples, 0);
    assert!(itd_right.left_ear_delay.fractional_samples >= 0.0);
    assert!(itd_right.left_ear_delay.fractional_samples < 1.0);
    assert!(itd_right.left_ear_delay.thiran_allpass_coeff > 0.0);
    assert!(itd_right.left_ear_delay.thiran_allpass_coeff <= 1.0);

    let left = SphericalDirection::new(-90.0, 0.0, 2.0)?;
    let itd_left = compute_woodworth_itd(left, &config)?;
    assert_close(itd_left.itd_microseconds, -target_us, 1e-3);
    assert_close(
        itd_left.right_ear_delay.total_samples,
        itd_right.left_ear_delay.total_samples,
        1e-6,
    );
    assert_eq!(itd_left.left_ear_delay.integer_samples, 0);

    let zenith = SphericalDirection::new(90.0, 90.0, 2.0)?;
    let itd_zenith = compute_woodworth_itd(zenith, &config)?;
    assert_close(itd_zenith.itd_microseconds, 0.0, 1e-6);
    Ok(())
}

#[test]
fn kuhn_and_hybrid_itd_models_behave_consistently() -> Result<(), BinauralHrtfError> {
    let dir = SphericalDirection::new(30.0, 0.0, 1.5)?;
    let woodworth = compute_woodworth_itd(
        dir,
        &AcousticHeadConfig {
            itd_model: ItdModel::Woodworth,
            ..AcousticHeadConfig::default()
        },
    )?;
    let kuhn = compute_woodworth_itd(
        dir,
        &AcousticHeadConfig {
            itd_model: ItdModel::KuhnLowFrequency,
            ..AcousticHeadConfig::default()
        },
    )?;
    let hybrid = compute_woodworth_itd(
        dir,
        &AcousticHeadConfig {
            itd_model: ItdModel::HybridBlended,
            ..AcousticHeadConfig::default()
        },
    )?;

    assert!(kuhn.itd_microseconds > woodworth.itd_microseconds);
    assert!(hybrid.itd_microseconds > woodworth.itd_microseconds);
    assert!(hybrid.itd_microseconds < kuhn.itd_microseconds);
    Ok(())
}

#[test]
fn frequency_dependent_ild_table_and_interpolation_work() -> Result<(), BinauralHrtfError> {
    let config = AcousticHeadConfig::default();
    let table = HrtfIldLookupTable::build_brown_duda_spherical_table(&config, 15, 15)?;
    assert_eq!(table.bands_hz().len(), 9);
    assert_eq!(table.elevation_node_count(), 13);

    let low_band = table.query_band(90.0, 0.0, 250)?;
    let high_band = table.query_band(90.0, 0.0, 8_000)?;
    assert!(high_band.ild_db > low_band.ild_db + 6.0);
    assert!(high_band.right_linear_gain > high_band.left_linear_gain);
    assert_eq!(high_band.freq_hz, 8_000);

    let mid_interp = table.query_band(45.0, 7.5, 3_000)?;
    let band_2k = table.query_band(45.0, 7.5, 2_000)?;
    let band_4k = table.query_band(45.0, 7.5, 4_000)?;
    assert!(mid_interp.ild_db >= band_2k.ild_db - 1e-6);
    assert!(mid_interp.ild_db <= band_4k.ild_db + 1e-6);

    let seam_pos = table.query_band(179.0, 0.0, 4_000)?;
    let seam_neg = table.query_band(-179.0, 0.0, 4_000)?;
    assert_close(seam_pos.ild_db, -seam_neg.ild_db, 1e-3);

    let left_sym = table.query_band(-60.0, 15.0, 4_000)?;
    let right_sym = table.query_band(60.0, 15.0, 4_000)?;
    assert_close(left_sym.left_gain_db, right_sym.right_gain_db, 1e-6);
    assert_close(left_sym.right_gain_db, right_sym.left_gain_db, 1e-6);
    Ok(())
}

#[test]
fn spherical_direction_conversion_and_slerp_are_accurate() -> Result<(), BinauralHrtfError> {
    let dir = SphericalDirection::new(225.0, 30.0, 2.5)?;
    assert_close(dir.azimuth_deg, -135.0, 1e-6);
    let cart = dir.to_cartesian();
    let roundtrip = SphericalDirection::from_cartesian(cart)?;
    assert_close(roundtrip.azimuth_deg, dir.azimuth_deg, 1e-6);
    assert_close(roundtrip.elevation_deg, dir.elevation_deg, 1e-6);
    assert_close(roundtrip.distance_m, dir.distance_m, 1e-6);

    let a = SphericalDirection::new(170.0, 0.0, 1.0)?;
    let b = SphericalDirection::new(-170.0, 0.0, 3.0)?;
    let mid = a.interpolate_spherical(b, 0.5)?;
    assert_close(mid.azimuth_deg.abs(), 180.0, 1e-6);
    assert_close(mid.elevation_deg, 0.0, 1e-6);
    assert_close(mid.distance_m, 2.0, 1e-6);

    let ang = a.angular_distance_rad(b);
    assert_close(ang.to_degrees(), 20.0, 1e-6);

    let antipodal_a = SphericalDirection::new(0.0, 0.0, 1.0)?;
    let antipodal_b = SphericalDirection::new(180.0, 0.0, 1.0)?;
    let antipodal_mid = antipodal_a.interpolate_spherical(antipodal_b, 0.5)?;
    assert_close(antipodal_mid.azimuth_deg.abs(), 90.0, 1e-6);
    Ok(())
}

#[test]
fn near_field_compensation_boosts_parallax_ild_and_proximity() -> Result<(), BinauralHrtfError> {
    let head_cfg = AcousticHeadConfig::default();
    let nf_cfg = NearFieldConfig::default();

    let near_right = SphericalDirection::new(90.0, 0.0, 0.25)?;
    let far_right = SphericalDirection::new(90.0, 0.0, 4.0)?;

    let nf_near = compute_near_field_compensation(near_right, &head_cfg, &nf_cfg)?;
    let nf_far = compute_near_field_compensation(far_right, &head_cfg, &nf_cfg)?;

    assert!(nf_near.right_ear_distance_m < nf_near.left_ear_distance_m);
    assert!(nf_near.parallax_ild_boost_db > 4.0);
    assert!(nf_near.parallax_ild_boost_db > nf_far.parallax_ild_boost_db + 3.0);
    assert!(nf_near.low_freq_proximity_boost_db > 0.0);
    assert_close(nf_far.low_freq_proximity_boost_db, 0.0, 1e-6);
    assert!(nf_far.distance_attenuation_db < nf_near.distance_attenuation_db);

    let too_close = SphericalDirection::new(90.0, 0.0, 0.02)?;
    let clamped = compute_near_field_compensation(too_close, &head_cfg, &nf_cfg)?;
    assert_close(clamped.clamped_distance_m, nf_cfg.min_distance_m, 1e-6);
    Ok(())
}

#[test]
fn head_tracking_quaternion_rotates_world_source_into_head_frame() -> Result<(), BinauralHrtfError>
{
    let source_front = Vec3::new(0.0, 2.0, 0.0)?;
    let turn_right_90 = Quaternion::from_yaw_pitch_roll_deg(90.0, 0.0, 0.0)?;
    let pose = HeadTrackingPose::new(Vec3::new(0.0, 0.0, 0.0)?, turn_right_90)?;

    let local_sph = pose.world_to_head_spherical(source_front)?;
    assert_close(local_sph.azimuth_deg, -90.0, 1e-5);
    assert_close(local_sph.elevation_deg, 0.0, 1e-5);
    assert_close(local_sph.distance_m, 2.0, 1e-6);

    let q_ident = Quaternion::identity();
    let q_half = q_ident.slerp(turn_right_90, 0.5)?;
    let pose_half = HeadTrackingPose::new(Vec3::new(0.0, 0.0, 0.0)?, q_half)?;
    let half_sph = pose_half.world_to_head_spherical(source_front)?;
    assert_close(half_sph.azimuth_deg, -45.0, 1e-5);

    let raw_q = Quaternion::new(2.0, 0.0, 0.0, 0.0)?;
    assert_close(raw_q.norm(), 1.0, 1e-9);
    let flipped = Quaternion {
        w: -turn_right_90.w,
        x: -turn_right_90.x,
        y: -turn_right_90.y,
        z: -turn_right_90.z,
    };
    let shortest = q_ident.slerp(flipped, 0.5)?;
    assert_close(shortest.w.abs(), q_half.w.abs(), 1e-6);
    Ok(())
}

#[test]
fn full_binaural_engine_pipeline_evaluates_head_tracked_near_field_source()
-> Result<(), BinauralHrtfError> {
    let head_cfg = AcousticHeadConfig::default();
    let nf_cfg = NearFieldConfig::default();
    let engine = BinauralHrtfSpecEngine::with_default_spherical_table(head_cfg, nf_cfg)?;
    assert_close(
        engine.head_config().head_radius_m,
        head_cfg.head_radius_m,
        1e-9,
    );
    assert_close(
        engine.near_field_config().reference_distance_m,
        nf_cfg.reference_distance_m,
        1e-9,
    );
    assert_eq!(engine.ild_table().bands_hz().len(), 9);

    let origin_pose = HeadTrackingPose::origin();
    let right_near_src = Vec3::new(0.4, 0.0, 0.0)?;
    let frame = engine.evaluate_world_source(right_near_src, &origin_pose)?;

    assert_close(frame.head_local_cartesian.x, 0.4, 1e-6);
    assert_close(frame.head_local_spherical.azimuth_deg, 90.0, 1e-5);
    assert!(frame.itd.itd_microseconds > 600.0);
    assert!(frame.broadband_ild_db > 5.0);
    assert_eq!(frame.ild_bands.len(), 9);
    assert_eq!(frame.combined_bands.len(), 9);

    let band_8k = match frame.combined_bands.get(&8_000) {
        Some(b) => b,
        None => {
            return Err(BinauralHrtfError::InvalidFrequencyBand { freq_hz: 8_000 });
        }
    };
    assert_eq!(band_8k.freq_hz, 8_000);
    assert!(band_8k.right_total_db > band_8k.left_total_db);
    assert!(band_8k.right_linear > band_8k.left_linear);
    assert_close(
        band_8k.total_ild_db,
        band_8k.right_total_db - band_8k.left_total_db,
        1e-9,
    );

    let rotated_pose = HeadTrackingPose::new(
        Vec3::new(0.0, 0.0, 0.0)?,
        Quaternion::from_yaw_pitch_roll_deg(90.0, 0.0, 0.0)?,
    )?;
    let centered_frame = engine.evaluate_world_source(right_near_src, &rotated_pose)?;
    assert_close(centered_frame.head_local_spherical.azimuth_deg, 0.0, 1e-5);
    assert_close(centered_frame.itd.itd_microseconds, 0.0, 1e-4);
    assert_close(centered_frame.broadband_ild_db, 0.0, 1e-4);
    Ok(())
}

#[test]
fn validation_errors_use_simplified_chinese_messages() {
    let nan_err = Vec3::new(f64::NAN, 0.0, 0.0);
    assert!(matches!(
        nan_err,
        Err(BinauralHrtfError::NonFiniteParameter { field: "x" })
    ));
    if let Err(err) = nan_err {
        assert!(err.to_string().contains("非有限数值"));
    }

    let el_err = SphericalDirection::new(0.0, 95.0, 1.0);
    assert!(matches!(
        el_err,
        Err(BinauralHrtfError::OutOfRangeParameter {
            field: "elevation_deg",
            ..
        })
    ));
    if let Err(err) = el_err {
        assert!(err.to_string().contains("超出有效范围"));
    }

    let quat_err = Quaternion::new(0.0, 0.0, 0.0, 0.0);
    assert!(matches!(
        quat_err,
        Err(BinauralHrtfError::ZeroQuaternionNorm)
    ));
    if let Err(err) = quat_err {
        assert!(err.to_string().contains("四元数"));
    }

    let mut custom_table = HrtfIldLookupTable::empty();
    let empty_err = custom_table.query_band(0.0, 0.0, 1_000);
    assert!(matches!(
        empty_err,
        Err(BinauralHrtfError::EmptyLookupTable)
    ));
    if let Err(err) = empty_err {
        assert!(err.to_string().contains("查表为空"));
    }

    let bad_freq = custom_table.insert_entry(
        0.0,
        0.0,
        5,
        EarBandGain {
            left_gain_db: 0.0,
            right_gain_db: 0.0,
        },
    );
    assert!(matches!(
        bad_freq,
        Err(BinauralHrtfError::InvalidFrequencyBand { freq_hz: 5 })
    ));
    if let Err(err) = bad_freq {
        assert!(err.to_string().contains("无效的频带中心频率"));
    }

    let bad_nf = NearFieldConfig {
        min_distance_m: 0.05,
        ..NearFieldConfig::default()
    };
    let engine_err =
        BinauralHrtfSpecEngine::with_default_spherical_table(AcousticHeadConfig::default(), bad_nf);
    assert!(matches!(
        engine_err,
        Err(BinauralHrtfError::OutOfRangeParameter {
            field: "min_distance_m",
            ..
        })
    ));
    if let Err(err) = engine_err {
        assert!(err.to_string().contains("最小安全距离"));
    }
}
