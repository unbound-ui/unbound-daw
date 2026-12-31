use super::{
    CapacityWarningKind, DiscFormat, DiscGeometrySpec, DiscSide, DiscSpeedRpm,
    VinylLayoutError, VinylTrackEntry, build_test_pressing_cue_sheet, compute_side_layout,
    export_cue_sheet_json,
};

fn sample_track(
    id: &str,
    title: &str,
    side: DiscSide,
    order_index: usize,
    duration_sec: f64,
) -> VinylTrackEntry {
    VinylTrackEntry {
        track_id: id.to_string(),
        title: title.to_string(),
        side,
        order_index,
        duration_sec,
        program_rms_dbfs: -14.0,
        low_end_crest_db: 8.0,
        side_energy_ratio: 0.25,
    }
}

#[test]
fn all_six_format_speed_presets_are_valid() {
    let formats = [DiscFormat::Inch12, DiscFormat::Inch10, DiscFormat::Inch7];
    let speeds = [DiscSpeedRpm::Rpm33OneThird, DiscSpeedRpm::Rpm45];
    for format in formats {
        for speed in speeds {
            let spec = DiscGeometrySpec::preset(format, speed);
            assert_eq!(spec.validate(), Ok(()));
            assert!(spec.outer_groove_radius_mm > spec.inner_groove_radius_mm);
            assert!(spec.inner_groove_radius_mm > 0.0);
            assert!(spec.usable_radial_span_mm() > 0.0);
            assert!(spec.angular_velocity_rad_per_sec() > 0.0);
            assert!(spec.recommended_max_duration_sec() > 0.0);
        }
    }
}

#[test]
fn invalid_geometry_is_rejected() {
    let mut bad = DiscGeometrySpec::preset(DiscFormat::Inch12, DiscSpeedRpm::Rpm33OneThird);
    bad.inner_groove_radius_mm = bad.outer_groove_radius_mm;
    assert!(matches!(
        bad.validate(),
        Err(VinylLayoutError::InvalidGeometry(_))
    ));

    let mut bad_margin = DiscGeometrySpec::preset(DiscFormat::Inch7, DiscSpeedRpm::Rpm45);
    bad_margin.lead_in_margin_mm = 20.0;
    bad_margin.lead_out_margin_mm = 20.0;
    assert!(matches!(
        bad_margin.validate(),
        Err(VinylLayoutError::InvalidGeometry(_))
    ));

    let mut bad_nan = DiscGeometrySpec::preset(DiscFormat::Inch10, DiscSpeedRpm::Rpm45);
    bad_nan.min_land_um = f64::NAN;
    assert!(matches!(
        bad_nan.validate(),
        Err(VinylLayoutError::InvalidGeometry(_))
    ));
}

#[test]
fn monotonic_decreasing_radii_and_track_continuity() -> Result<(), VinylLayoutError> {
    let spec = DiscGeometrySpec::preset(DiscFormat::Inch12, DiscSpeedRpm::Rpm33OneThird);
    let tracks = vec![
        sample_track("a1", "Opening", DiscSide::SideA, 0, 240.0),
        sample_track("a2", "Middle", DiscSide::SideA, 1, 260.0),
        sample_track("a3", "Finale", DiscSide::SideA, 2, 220.0),
    ];
    let report = compute_side_layout(&spec, DiscSide::SideA, &tracks)?;
    assert_eq!(report.bands.len(), 3);
    assert!(report.capacity_warning.is_none());
    for i in 0..report.bands.len() {
        let band = &report.bands[i];
        assert!(band.start_radius_mm > band.end_radius_mm);
        assert!(band.mean_pitch_lines_per_inch > 0.0);
        assert!(band.mean_linear_velocity_mm_per_sec > 0.0);
        assert!((0.0..=1.0).contains(&band.inner_groove_risk_score));
        if i > 0 {
            let prev = &report.bands[i - 1];
            assert!((prev.end_radius_mm - band.start_radius_mm).abs() < 1e-9);
            assert!(prev.mean_linear_velocity_mm_per_sec > band.mean_linear_velocity_mm_per_sec);
        }
    }
    Ok(())
}

#[test]
fn capacity_warnings_trigger_as_expected() -> Result<(), VinylLayoutError> {
    let spec = DiscGeometrySpec::preset(DiscFormat::Inch12, DiscSpeedRpm::Rpm33OneThird);
    let near_tracks = vec![sample_track("n1", "Long", DiscSide::SideA, 0, 1150.0)];
    let near_report = compute_side_layout(&spec, DiscSide::SideA, &near_tracks)?;
    assert_eq!(
        near_report.capacity_warning,
        Some(CapacityWarningKind::NearOptimalLimit)
    );

    let over_tracks = vec![sample_track("o1", "Very Long", DiscSide::SideA, 0, 1400.0)];
    let over_report = compute_side_layout(&spec, DiscSide::SideA, &over_tracks)?;
    assert_eq!(
        over_report.capacity_warning,
        Some(CapacityWarningKind::OverRecommendedTime)
    );

    let breach_tracks = vec![sample_track("b1", "Extreme", DiscSide::SideA, 0, 3200.0)];
    let breach_report = compute_side_layout(&spec, DiscSide::SideA, &breach_tracks)?;
    assert_eq!(
        breach_report.capacity_warning,
        Some(CapacityWarningKind::InnerRadiusBreached)
    );
    assert!(breach_report.remaining_radius_mm < 0.0);

    let dup_order_tracks = vec![
        sample_track("d1", "First", DiscSide::SideA, 1, 180.0),
        sample_track("d2", "Second", DiscSide::SideA, 1, 180.0),
    ];
    let dup_order_report = compute_side_layout(&spec, DiscSide::SideA, &dup_order_tracks)?;
    assert_eq!(
        dup_order_report.capacity_warning,
        Some(CapacityWarningKind::TrackOrderInvalid)
    );
    Ok(())
}

#[test]
fn track_validation_errors_are_reported() {
    let spec = DiscGeometrySpec::preset(DiscFormat::Inch10, DiscSpeedRpm::Rpm33OneThird);

    let empty_id = vec![sample_track("  ", "Blank", DiscSide::SideA, 0, 120.0)];
    assert_eq!(
        compute_side_layout(&spec, DiscSide::SideA, &empty_id),
        Err(VinylLayoutError::EmptyTrackId)
    );

    let dup_cross_side = vec![
        sample_track("t1", "A Track", DiscSide::SideA, 0, 120.0),
        sample_track("t1", "B Track", DiscSide::SideB, 0, 120.0),
    ];
    assert_eq!(
        build_test_pressing_cue_sheet("CAT-01", "Test LP", spec, &dup_cross_side),
        Err(VinylLayoutError::DuplicateTrackId("t1".to_string()))
    );

    let zero_dur = vec![sample_track("z1", "Zero", DiscSide::SideA, 0, 0.0)];
    assert_eq!(
        compute_side_layout(&spec, DiscSide::SideA, &zero_dur),
        Err(VinylLayoutError::NonPositiveDuration("z1".to_string()))
    );
}

#[test]
fn deterministic_json_export_is_byte_identical() -> Result<(), VinylLayoutError> {
    let spec = DiscGeometrySpec::preset(DiscFormat::Inch12, DiscSpeedRpm::Rpm33OneThird);
    let tracks = vec![
        sample_track("a1", "Track \"Alpha\"", DiscSide::SideA, 0, 210.0),
        sample_track("b1", "Track Beta", DiscSide::SideB, 0, 230.0),
    ];
    let sheet = build_test_pressing_cue_sheet("UB-001", "Vinyl Master", spec, &tracks)?;
    let first = export_cue_sheet_json(&sheet)?;
    let second = export_cue_sheet_json(&sheet)?;
    assert_eq!(first, second);
    assert!(first.contains("\"catalog_code\":\"UB-001\""));
    assert!(first.contains("\"A\":{\"side\":\"A\""));
    assert!(first.contains("\"B\":{\"side\":\"B\""));
    assert!(first.contains("\"track_id\":\"a1\""));
    assert!(first.contains("\"track_id\":\"b1\""));
    Ok(())
}
