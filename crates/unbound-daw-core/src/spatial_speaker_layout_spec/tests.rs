use super::*;

fn ideal_measurements(
    layout: SpeakerLayoutKind,
    distance_m: f64,
    spl_db: f64,
) -> Vec<MeasuredSpeaker> {
    layout
        .nominal_speakers()
        .iter()
        .map(|spec| MeasuredSpeaker {
            role: spec.role,
            measured_azimuth_deg: spec.azimuth_deg,
            measured_elevation_deg: spec.elevation_deg,
            distance_m,
            measured_spl_db: spl_db,
        })
        .collect()
}

#[test]
fn layout_channel_counts_and_object_budgets() {
    assert_eq!(max_atmos_total_channels(), 128);
    assert_eq!(max_speaker_channels(), 16);
    assert_eq!(SpeakerLayoutKind::Stereo20.channel_count(), 2);
    assert_eq!(SpeakerLayoutKind::Surround51.channel_count(), 6);
    assert_eq!(SpeakerLayoutKind::Atmos712.channel_count(), 10);
    assert_eq!(SpeakerLayoutKind::Atmos714.channel_count(), 12);
    assert_eq!(SpeakerLayoutKind::Atmos914.channel_count(), 14);
    assert_eq!(SpeakerLayoutKind::Atmos916.channel_count(), 16);

    assert_eq!(SpeakerLayoutKind::Atmos712.max_dynamic_objects(), 118);
    assert_eq!(SpeakerLayoutKind::Atmos714.max_dynamic_objects(), 116);
    assert_eq!(SpeakerLayoutKind::Atmos916.max_dynamic_objects(), 112);

    assert_eq!(
        validate_channel_budget(SpeakerLayoutKind::Atmos712, 118),
        Ok(128)
    );
    assert_eq!(
        validate_channel_budget(SpeakerLayoutKind::Atmos712, 119),
        Err(LayoutSpecError::ChannelBudgetExceeded {
            requested: 129,
            max_allowed: 128,
        })
    );
}

#[test]
fn nominal_layout_roles_are_unique_and_sequential() {
    let layouts = [
        SpeakerLayoutKind::Stereo20,
        SpeakerLayoutKind::Surround51,
        SpeakerLayoutKind::Atmos712,
        SpeakerLayoutKind::Atmos714,
        SpeakerLayoutKind::Atmos914,
        SpeakerLayoutKind::Atmos916,
    ];
    for layout in layouts {
        let mut seen = BTreeSet::new();
        for (expected_idx, spec) in layout.nominal_speakers().iter().enumerate() {
            assert_eq!(spec.index, expected_idx);
            assert!(seen.insert(spec.role));
            assert!((-180.0..=180.0).contains(&spec.azimuth_deg));
            assert!((-90.0..=90.0).contains(&spec.elevation_deg));
            assert_eq!(spec.is_lfe, spec.role.is_lfe());
        }
    }
}

#[test]
fn azimuth_wrapping_and_shortest_delta() {
    assert_eq!(normalize_azimuth_deg(190.0), Ok(-170.0));
    assert_eq!(normalize_azimuth_deg(-180.0), Ok(180.0));
    assert_eq!(normalize_azimuth_deg(-0.0), Ok(0.0));
    assert_eq!(shortest_azimuth_delta_deg(170.0, -170.0), Ok(20.0));
    assert_eq!(shortest_azimuth_delta_deg(-170.0, 170.0), Ok(-20.0));
    assert_eq!(
        normalize_azimuth_deg(f64::NAN),
        Err(LayoutSpecError::NonFiniteValue {
            field: "azimuth_deg",
        })
    );
}

#[test]
fn alignment_delay_and_cartesian_conversion() {
    let delay = compute_alignment_delay_ms(2.0, 3.715, speed_of_sound_m_per_s());
    assert!(delay.is_ok());
    if let Ok(ms) = delay {
        assert!((ms - 5.0).abs() < 1e-9);
    }
    assert_eq!(compute_alignment_delay_ms(4.0, 2.0, 343.0), Ok(0.0));

    let front = spherical_to_unit_cartesian(0.0, 0.0);
    assert_eq!(front, Ok([0.0, 1.0, 0.0]));

    let left = spherical_to_unit_cartesian(90.0, 0.0);
    assert!(left.is_ok());
    if let Ok(v) = left {
        assert!((v[0] + 1.0).abs() < 1e-9);
        assert!(v[1].abs() < 1e-9);
        assert!(v[2].abs() < 1e-9);
    }
}

#[test]
fn ideal_916_calibration_passes_and_is_deterministic() {
    let measured = ideal_measurements(SpeakerLayoutKind::Atmos916, 2.5, 79.0);
    let tol = SpeakerCalibrationTolerance::default();
    let r1 = calibrate_speaker_layout(SpeakerLayoutKind::Atmos916, &measured, 79.0, tol);
    let mut reversed = measured;
    reversed.reverse();
    let r2 = calibrate_speaker_layout(SpeakerLayoutKind::Atmos916, &reversed, 79.0, tol);

    assert!(r1.is_ok());
    assert!(r2.is_ok());
    if let (Ok(report1), Ok(report2)) = (r1, r2) {
        assert!(report1.all_within_tolerance);
        assert_eq!(report1.max_abs_azimuth_error_deg, 0.0);
        assert_eq!(report1.max_abs_elevation_error_deg, 0.0);
        assert_eq!(report1.symmetry_max_diff_deg, 0.0);
        assert_eq!(
            report1.fingerprint_fnv1a_64(),
            report2.fingerprint_fnv1a_64()
        );
        assert_eq!(
            layout_nominal_azimuth_span_deg(SpeakerLayoutKind::Atmos916),
            270.0
        );
    }
}

#[test]
fn calibration_detects_angle_delay_trim_and_symmetry() {
    let mut measured = ideal_measurements(SpeakerLayoutKind::Surround51, 3.0, 76.0);
    measured[0].measured_azimuth_deg = 38.0;
    measured[0].distance_m = 1.285;
    measured[0].measured_spl_db = 73.0;
    let tol = SpeakerCalibrationTolerance::default();
    let report = calibrate_speaker_layout(SpeakerLayoutKind::Surround51, &measured, 79.0, tol);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert!(!r.all_within_tolerance);
        assert!((r.max_abs_azimuth_error_deg - 8.0).abs() < 1e-9);
        assert!((r.symmetry_max_diff_deg - 8.0).abs() < 1e-9);
        assert!((r.entries[0].delay_ms - 5.0).abs() < 1e-9);
        assert!((r.entries[0].trim_db - 6.0).abs() < 1e-9);
        assert!(!r.entries[0].within_angle_tolerance);
    }
}

#[test]
fn calibration_rejects_invalid_inputs_with_chinese_errors() {
    let tol = SpeakerCalibrationTolerance::default();
    let mut dup = ideal_measurements(SpeakerLayoutKind::Stereo20, 2.0, 79.0);
    dup[1].role = SpeakerChannelRole::L;
    let err = calibrate_speaker_layout(SpeakerLayoutKind::Stereo20, &dup, 79.0, tol);
    assert_eq!(
        err,
        Err(LayoutSpecError::DuplicateSpeakerRole {
            role: SpeakerChannelRole::L
        })
    );
    if let Err(e) = err {
        assert!(e.to_string().contains("重复"));
    }

    let extra = vec![
        MeasuredSpeaker {
            role: SpeakerChannelRole::L,
            measured_azimuth_deg: 30.0,
            measured_elevation_deg: 0.0,
            distance_m: 2.0,
            measured_spl_db: 79.0,
        },
        MeasuredSpeaker {
            role: SpeakerChannelRole::Lw,
            measured_azimuth_deg: 60.0,
            measured_elevation_deg: 0.0,
            distance_m: 2.0,
            measured_spl_db: 79.0,
        },
    ];
    assert_eq!(
        calibrate_speaker_layout(SpeakerLayoutKind::Stereo20, &extra, 79.0, tol),
        Err(LayoutSpecError::UnexpectedSpeakerRole {
            role: SpeakerChannelRole::Lw
        })
    );

    let short = vec![MeasuredSpeaker {
        role: SpeakerChannelRole::L,
        measured_azimuth_deg: 30.0,
        measured_elevation_deg: 0.0,
        distance_m: 2.0,
        measured_spl_db: 79.0,
    }];
    assert_eq!(
        calibrate_speaker_layout(SpeakerLayoutKind::Stereo20, &short, 79.0, tol),
        Err(LayoutSpecError::MissingSpeakerRole {
            role: SpeakerChannelRole::R
        })
    );

    let mut bad_nan = ideal_measurements(SpeakerLayoutKind::Stereo20, 2.0, 79.0);
    bad_nan[0].distance_m = f64::INFINITY;
    assert_eq!(
        calibrate_speaker_layout(SpeakerLayoutKind::Stereo20, &bad_nan, 79.0, tol),
        Err(LayoutSpecError::NonFiniteValue {
            field: "distance_m"
        })
    );
}
