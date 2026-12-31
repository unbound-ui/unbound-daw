use super::{
    OCTAVE_BAND_HZ, OctaveBandAbsorption, RoomAcousticsSpecError, RoomAxis, RoomGeometry,
    RoomPoint, Rt60Formula, SixWallAbsorption, SpeakerLayoutKind, SpeakerPlacement, SpeakerRole,
    SpeakerValidationTolerance, WallFace, angular_distance_deg, estimate_rt60, estimate_rt60_bands,
    estimate_rt60_comparison, shortest_azimuth_diff_deg, validate_speaker_layout,
};

fn assert_close(actual: f64, expected: f64, eps: f64) {
    assert!(
        (actual - expected).abs() <= eps,
        "actual={actual}, expected={expected}, eps={eps}"
    );
}

fn ideal_placements(layout: SpeakerLayoutKind, distance_m: f64) -> Vec<SpeakerPlacement> {
    layout
        .target_positions()
        .iter()
        .map(|target| SpeakerPlacement {
            role: target.role,
            azimuth_deg: target.target_azimuth_deg,
            elevation_deg: target.target_elevation_deg,
            distance_m,
        })
        .collect()
}

#[test]
fn room_geometry_metrics_and_modes() -> Result<(), RoomAcousticsSpecError> {
    let room = RoomGeometry::new(6.0, 8.0, 3.0)?;
    assert_close(room.volume_m3()?, 144.0, 1e-9);
    assert_close(room.surface_area_m2()?, 180.0, 1e-9);
    assert_close(room.face_area_m2(WallFace::Front)?, 18.0, 1e-9);
    assert_close(room.face_area_m2(WallFace::Left)?, 24.0, 1e-9);
    assert_close(room.face_area_m2(WallFace::Floor)?, 48.0, 1e-9);
    assert_close(room.mean_free_path_m()?, 3.2, 1e-9);

    let schroeder = room.schroeder_frequency_hz(0.36)?;
    assert_close(schroeder, 100.0, 1e-6);

    let modes = room.axial_modes_hz(2)?;
    assert_eq!(modes.len(), 6);
    assert_eq!(modes[0].axis, RoomAxis::Depth);
    assert_eq!(modes[0].order, 1);
    assert_close(modes[0].frequency_hz, 343.0 / 16.0, 1e-6);

    room.validate_listener_position(
        RoomPoint {
            x_m: 3.0,
            y_m: 2.5,
            z_m: 1.2,
        },
        0.5,
    )?;
    Ok(())
}

#[test]
fn room_geometry_rejects_invalid_dimensions_and_listener() -> Result<(), RoomAcousticsSpecError> {
    let err = RoomGeometry::new(1.0, 5.0, 3.0);
    assert!(matches!(
        err,
        Err(RoomAcousticsSpecError::DimensionOutOfRange { .. })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("超出允许范围"));
    }

    let nan_err = RoomGeometry::new(f64::NAN, 5.0, 3.0);
    assert!(matches!(
        nan_err,
        Err(RoomAcousticsSpecError::NonFiniteValue { .. })
    ));

    let room = RoomGeometry::new(6.0, 8.0, 3.0)?;
    let listener_err = room.validate_listener_position(
        RoomPoint {
            x_m: 0.2,
            y_m: 4.0,
            z_m: 1.2,
        },
        0.5,
    );
    assert!(matches!(
        listener_err,
        Err(RoomAcousticsSpecError::ListenerOutsideRoom { .. })
    ));
    Ok(())
}

#[test]
fn six_wall_absorption_and_rt60_estimates() -> Result<(), RoomAcousticsSpecError> {
    let room = RoomGeometry::new(6.0, 8.0, 3.0)?;
    let mut walls = SixWallAbsorption::control_room_reference();
    walls.validate()?;
    let eq_area = walls.equivalent_absorption_area_m2(&room)?;
    let expected_area =
        18.0 * 0.35 + 18.0 * 0.55 + 24.0 * 0.30 + 24.0 * 0.30 + 48.0 * 0.15 + 48.0 * 0.45;
    assert_close(eq_area, expected_area, 1e-9);

    let sabine = estimate_rt60(&room, &walls, Rt60Formula::Sabine, 0.0)?;
    let eyring = estimate_rt60(&room, &walls, Rt60Formula::Eyring, 0.0)?;
    assert!(sabine.rt60_s > eyring.rt60_s);
    assert!(sabine.sabine_high_absorption_warning);
    assert_close(sabine.mean_absorption, expected_area / 180.0, 1e-9);

    let cmp = estimate_rt60_comparison(&room, &walls, 0.002, 2.0)?;
    assert!(cmp.critical_distance_m > 0.0);
    assert!(cmp.eyring_s < eyring.rt60_s);

    walls.set(WallFace::Floor, 0.20)?;
    assert_close(walls.get(WallFace::Floor), 0.20, 1e-9);
    Ok(())
}

#[test]
fn rt60_error_boundaries_and_band_profile() -> Result<(), RoomAcousticsSpecError> {
    let room = RoomGeometry::new(5.0, 6.0, 3.0)?;
    let zero_walls = SixWallAbsorption::uniform(0.0)?;
    assert!(matches!(
        estimate_rt60(&room, &zero_walls, Rt60Formula::Sabine, 0.0),
        Err(RoomAcousticsSpecError::TotalAbsorptionZero)
    ));
    assert!(matches!(
        estimate_rt60(&room, &zero_walls, Rt60Formula::Eyring, 0.0),
        Err(RoomAcousticsSpecError::TotalAbsorptionZero)
    ));

    let anechoic = SixWallAbsorption::uniform(1.0)?;
    let eyring_err = estimate_rt60(&room, &anechoic, Rt60Formula::Eyring, 0.0);
    assert!(matches!(
        eyring_err,
        Err(RoomAcousticsSpecError::EyringCompleteAbsorption { .. })
    ));
    if let Err(e) = eyring_err {
        assert!(e.to_string().contains("完全吸声边界"));
    }

    let bands: Vec<OctaveBandAbsorption> = OCTAVE_BAND_HZ
        .iter()
        .enumerate()
        .map(|(idx, &band_hz)| OctaveBandAbsorption {
            band_hz,
            walls: SixWallAbsorption::studio_live_room(),
            air_absorption_m_inv: (idx as f64) * 0.001,
        })
        .collect();
    let results = estimate_rt60_bands(&room, &bands)?;
    assert_eq!(results.len(), 6);
    assert!(results[0].sabine_s > results[5].sabine_s);
    Ok(())
}

#[test]
fn speaker_layout_validation_accepts_all_standard_layouts() -> Result<(), RoomAcousticsSpecError> {
    let layouts = [
        SpeakerLayoutKind::Stereo20,
        SpeakerLayoutKind::Surround51,
        SpeakerLayoutKind::Surround71,
        SpeakerLayoutKind::Atmos714,
        SpeakerLayoutKind::Atmos916,
    ];
    let tolerance = SpeakerValidationTolerance::standard();
    for layout in layouts {
        let placements = ideal_placements(layout, 2.2);
        let report = validate_speaker_layout(layout, &placements, tolerance)?;
        assert_eq!(report.layout, layout);
        assert_eq!(report.speaker_count, placements.len());
        assert_close(report.max_azimuth_error_deg, 0.0, 1e-9);
        assert_close(report.max_elevation_error_deg, 0.0, 1e-9);
        assert_close(report.distance_spread_m, 0.0, 1e-9);
        assert!(report.min_angular_separation_deg >= tolerance.min_separation_deg);
    }
    Ok(())
}

#[test]
fn speaker_layout_validation_rejects_errors_in_chinese() {
    let tolerance = SpeakerValidationTolerance::standard();

    let mut missing = ideal_placements(SpeakerLayoutKind::Surround51, 2.0);
    missing.pop();
    let err_missing = validate_speaker_layout(SpeakerLayoutKind::Surround51, &missing, tolerance);
    assert!(matches!(
        err_missing,
        Err(RoomAcousticsSpecError::MissingSpeakerRole { .. })
    ));
    if let Err(e) = err_missing {
        assert!(e.to_string().contains("缺少必需声道"));
    }

    let mut dup = ideal_placements(SpeakerLayoutKind::Stereo20, 2.0);
    dup[1].role = SpeakerRole::Left;
    let err_dup = validate_speaker_layout(SpeakerLayoutKind::Stereo20, &dup, tolerance);
    assert!(matches!(
        err_dup,
        Err(RoomAcousticsSpecError::DuplicateSpeakerRole { .. })
    ));

    let mut bad_az = ideal_placements(SpeakerLayoutKind::Stereo20, 2.0);
    bad_az[0].azimuth_deg = -45.0;
    let err_az = validate_speaker_layout(SpeakerLayoutKind::Stereo20, &bad_az, tolerance);
    assert!(matches!(
        err_az,
        Err(RoomAcousticsSpecError::AzimuthDeviationExceeded { .. })
    ));

    let mut bad_spread = ideal_placements(SpeakerLayoutKind::Stereo20, 2.0);
    bad_spread[1].distance_m = 3.2;
    let err_spread = validate_speaker_layout(SpeakerLayoutKind::Stereo20, &bad_spread, tolerance);
    assert!(matches!(
        err_spread,
        Err(RoomAcousticsSpecError::SpeakerDistanceSpreadExceeded { .. })
    ));

    let strict_sep = SpeakerValidationTolerance {
        min_separation_deg: 65.0,
        ..SpeakerValidationTolerance::standard()
    };
    let stereo = ideal_placements(SpeakerLayoutKind::Stereo20, 2.0);
    let err_sep = validate_speaker_layout(SpeakerLayoutKind::Stereo20, &stereo, strict_sep);
    assert!(matches!(
        err_sep,
        Err(RoomAcousticsSpecError::SpeakerAngularSeparationTooSmall { .. })
    ));

    assert_close(shortest_azimuth_diff_deg(-179.0, 179.0), 2.0, 1e-9);
    assert_close(angular_distance_deg(0.0, 0.0, 0.0, 90.0), 90.0, 1e-9);
}
