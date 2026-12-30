use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use super::{
    CINEMA_SPL_LFE_SCHEMA_KEY, CINEMA_SPL_LFE_SCHEMA_VERSION, CinemaChannelRole,
    CinemaSpeakerLayout, CinemaSplCalibrationError, MAX_MEASUREMENT_SEATS,
    REFERENCE_LFE_INBAND_OFFSET_DB, REFERENCE_SCREEN_SPL_DBC, REFERENCE_SURROUND_ARRAY_SPL_DBC,
    SeatSplProbeReading, compute_spl_plan_checksum, default_cinema_calibration_plan,
    deserialize_spl_calibration_plan, export_bchain_certification_csv,
    serialize_spl_calibration_plan, solve_cinema_spl_and_delays,
};

#[test]
fn multi_layout_reference_spl_and_lfe_defaults() -> Result<(), CinemaSplCalibrationError> {
    assert_eq!(
        CINEMA_SPL_LFE_SCHEMA_KEY,
        "cinema_spl_lfe_calibration_model_v1"
    );
    assert_eq!(CINEMA_SPL_LFE_SCHEMA_VERSION, 1);

    let cases = [
        (CinemaSpeakerLayout::Surround51, 6usize),
        (CinemaSpeakerLayout::Surround71, 8usize),
        (CinemaSpeakerLayout::Atmos714, 12usize),
    ];

    for (layout, expected_count) in cases {
        let plan = default_cinema_calibration_plan("示例商业影城", "1号巨幕厅", layout);
        assert_eq!(plan.channels.len(), expected_count);
        assert_eq!(
            plan.channels
                .get(&CinemaChannelRole::LeftScreen)
                .map(|c| c.target_spl_dbc),
            Some(REFERENCE_SCREEN_SPL_DBC)
        );
        assert_eq!(
            plan.channels
                .get(&CinemaChannelRole::LeftSurround)
                .map(|c| c.target_spl_dbc),
            Some(REFERENCE_SURROUND_ARRAY_SPL_DBC)
        );
        assert_eq!(
            plan.channels
                .get(&CinemaChannelRole::LfeSubwoofer)
                .and_then(|c| c.lfe_inband_offset_db),
            Some(REFERENCE_LFE_INBAND_OFFSET_DB)
        );

        let summary = solve_cinema_spl_and_delays(&plan)?;
        assert_eq!(summary.total_channels, expected_count);
        assert_eq!(summary.compliant_channels, expected_count);
        assert!(summary.lfe_inband_passed);
        assert!(summary.certified_pass);
        assert!(summary.max_spl_deviation_db.abs() < 1e-9);
    }

    Ok(())
}

#[test]
fn out_of_tolerance_spl_and_lfe_are_flagged() -> Result<(), CinemaSplCalibrationError> {
    let mut plan =
        default_cinema_calibration_plan("示例商业影城", "2号厅", CinemaSpeakerLayout::Surround51);
    if let Some(center) = plan.channels.get_mut(&CinemaChannelRole::CenterScreen) {
        center.measured_spl_dbc = 87.2;
        center.current_trim_db = -1.0;
    }
    if let Some(lfe) = plan.channels.get_mut(&CinemaChannelRole::LfeSubwoofer) {
        lfe.lfe_inband_offset_db = Some(7.0);
    }

    let summary = solve_cinema_spl_and_delays(&plan)?;
    assert!(!summary.certified_pass);
    assert!(!summary.lfe_inband_passed);
    assert_eq!(summary.compliant_channels, 4);

    let center_sol = summary.solutions.get(&CinemaChannelRole::CenterScreen);
    assert!(center_sol.is_some_and(|s| !s.spl_compliant));
    assert!(center_sol.is_some_and(|s| (s.spl_error_db - 2.2).abs() < 1e-9));
    assert!(center_sol.is_some_and(|s| (s.recommended_trim_db - (-3.2)).abs() < 1e-9));

    let lfe_sol = summary.solutions.get(&CinemaChannelRole::LfeSubwoofer);
    assert!(lfe_sol.is_some_and(|s| s.spl_compliant && !s.lfe_inband_compliant));

    Ok(())
}

#[test]
fn geometric_and_haas_delay_accuracy_at_20c() -> Result<(), CinemaSplCalibrationError> {
    let mut plan =
        default_cinema_calibration_plan("示例商业影城", "3号厅", CinemaSpeakerLayout::Surround51);
    plan.room_temp_celsius = 20.0;
    if let Some(left) = plan.channels.get_mut(&CinemaChannelRole::LeftScreen) {
        left.distance_to_ref_m = 15.0;
    }
    if let Some(center) = plan.channels.get_mut(&CinemaChannelRole::CenterScreen) {
        center.distance_to_ref_m = 12.0;
        center.haas_extra_delay_ms = 0.0;
    }
    if let Some(ls) = plan.channels.get_mut(&CinemaChannelRole::LeftSurround) {
        ls.distance_to_ref_m = 8.0;
        ls.haas_extra_delay_ms = 15.0;
    }

    let summary = solve_cinema_spl_and_delays(&plan)?;
    let speed = 331.3 + 0.606 * 20.0;

    let expected_center_geo = (15.0 - 12.0) / speed * 1000.0;
    let center_sol = summary.solutions.get(&CinemaChannelRole::CenterScreen);
    assert!(center_sol.is_some_and(|s| (s.geometric_delay_ms - expected_center_geo).abs() <= 1e-4));

    let expected_ls_geo = (15.0 - 8.0) / speed * 1000.0;
    let ls_sol = summary.solutions.get(&CinemaChannelRole::LeftSurround);
    assert!(ls_sol.is_some_and(|s| (s.geometric_delay_ms - expected_ls_geo).abs() <= 1e-4));
    assert!(ls_sol.is_some_and(|s| (s.total_delay_ms - (expected_ls_geo + 15.0)).abs() <= 1e-4));

    Ok(())
}

#[test]
fn seat_spread_and_deterministic_csv_export() -> Result<(), CinemaSplCalibrationError> {
    let mut plan =
        default_cinema_calibration_plan("示例商业影城", "4号厅", CinemaSpeakerLayout::Surround71);

    let mut seat_a = BTreeMap::new();
    seat_a.insert(CinemaChannelRole::CenterScreen, 84.5);
    seat_a.insert(CinemaChannelRole::LeftSurround, 81.0);
    let mut seat_b = BTreeMap::new();
    seat_b.insert(CinemaChannelRole::CenterScreen, 86.0);
    seat_b.insert(CinemaChannelRole::LeftSurround, 83.4);

    plan.seat_probes.push(SeatSplProbeReading {
        seat_id: "F10".to_string(),
        row_label: "F排".to_string(),
        channel_spl_dbc: seat_a,
    });
    plan.seat_probes.push(SeatSplProbeReading {
        seat_id: "H12".to_string(),
        row_label: "H排".to_string(),
        channel_spl_dbc: seat_b,
    });

    let summary = solve_cinema_spl_and_delays(&plan)?;
    assert!((summary.seat_to_seat_spread_db - 2.4).abs() < 1e-9);

    let csv_first = export_bchain_certification_csv(&plan)?;
    let csv_second = export_bchain_certification_csv(&plan)?;
    assert_eq!(csv_first, csv_second);
    let lines: Vec<&str> = csv_first.lines().collect();
    assert_eq!(lines.len(), 9);
    assert!(lines[1].starts_with("银幕左声道,"));
    assert!(lines[2].starts_with("银幕中置声道,"));
    assert!(lines[3].starts_with("银幕右声道,"));
    assert!(lines[4].starts_with("超低音效果声道,"));

    Ok(())
}

#[test]
fn json_roundtrip_and_tamper_detection() -> Result<(), CinemaSplCalibrationError> {
    let plan =
        default_cinema_calibration_plan("示例商业影城", "5号厅", CinemaSpeakerLayout::Atmos714);
    let raw = serialize_spl_calibration_plan(&plan)?;
    let restored = deserialize_spl_calibration_plan(&raw)?;
    assert_eq!(restored, plan);
    assert_eq!(
        restored.checksum_fnv1a_64,
        compute_spl_plan_checksum(&restored)
    );

    let tampered = raw.replace("5号厅", "6号厅");
    assert!(matches!(
        deserialize_spl_calibration_plan(&tampered),
        Err(CinemaSplCalibrationError::ChecksumMismatch { .. })
    ));

    let bad_version = raw.replace("\"schema_version\": 1", "\"schema_version\": 9");
    assert!(matches!(
        deserialize_spl_calibration_plan(&bad_version),
        Err(CinemaSplCalibrationError::UnsupportedSchemaVersion {
            expected: 1,
            actual: 9
        })
    ));

    Ok(())
}

#[test]
fn validation_errors_use_simplified_chinese() {
    let mut bad_temp =
        default_cinema_calibration_plan("示例商业影城", "1号厅", CinemaSpeakerLayout::Surround51);
    bad_temp.room_temp_celsius = 60.0;
    let err_temp = solve_cinema_spl_and_delays(&bad_temp);
    assert_eq!(err_temp, Err(CinemaSplCalibrationError::InvalidTemperature));

    let mut bad_tol =
        default_cinema_calibration_plan("示例商业影城", "1号厅", CinemaSpeakerLayout::Surround51);
    bad_tol.spl_tolerance_db = 0.0;
    assert_eq!(
        solve_cinema_spl_and_delays(&bad_tol),
        Err(CinemaSplCalibrationError::InvalidTolerance)
    );

    let mut bad_dist =
        default_cinema_calibration_plan("示例商业影城", "1号厅", CinemaSpeakerLayout::Surround51);
    if let Some(left) = bad_dist.channels.get_mut(&CinemaChannelRole::LeftScreen) {
        left.distance_to_ref_m = -2.0;
    }
    assert_eq!(
        solve_cinema_spl_and_delays(&bad_dist),
        Err(CinemaSplCalibrationError::NonFiniteChannelParam)
    );

    let mut missing_center =
        default_cinema_calibration_plan("示例商业影城", "1号厅", CinemaSpeakerLayout::Surround51);
    missing_center
        .channels
        .remove(&CinemaChannelRole::CenterScreen);
    assert_eq!(
        solve_cinema_spl_and_delays(&missing_center),
        Err(CinemaSplCalibrationError::InvalidChannelSet)
    );

    let mut too_many_seats =
        default_cinema_calibration_plan("示例商业影城", "1号厅", CinemaSpeakerLayout::Surround51);
    for idx in 0..=MAX_MEASUREMENT_SEATS {
        too_many_seats.seat_probes.push(SeatSplProbeReading {
            seat_id: format!("S{idx}"),
            row_label: "A排".to_string(),
            channel_spl_dbc: BTreeMap::new(),
        });
    }
    assert_eq!(
        solve_cinema_spl_and_delays(&too_many_seats),
        Err(CinemaSplCalibrationError::TooManySeatProbes)
    );

    let msg = CinemaSplCalibrationError::InvalidTemperature.to_string();
    assert!(msg.contains("影厅温度"));
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("cinema_spl_lfe_calibration_model");
    let forbidden_common = [
        concat!("un", "safe"),
        concat!("ex", "tern"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("/", "/"),
        concat!("/", "*"),
        concat!("*", "/"),
    ];
    let forbidden_prod = [
        concat!("un", "wrap("),
        concat!("ex", "pect("),
        concat!("pan", "ic!("),
        concat!("to", "do!("),
        concat!("unimp", "lemented!("),
    ];

    let entries = fs::read_dir(&dir);
    assert!(entries.is_ok());
    let mut checked_files = 0usize;
    if let Ok(read_dir) = entries {
        for item in read_dir.flatten() {
            let path = item.path();
            if path.extension().and_then(|s| s.to_str()) != Some("rs") {
                continue;
            }
            let file_name = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or_default()
                .to_string();
            let content = fs::read_to_string(&path).unwrap_or_default();
            for token in forbidden_common {
                assert!(!content.contains(token), "文件 {file_name} 命中禁用项");
            }
            if file_name != "tests.rs" {
                for token in forbidden_prod {
                    assert!(!content.contains(token), "文件 {file_name} 命中禁用项");
                }
            }
            checked_files += 1;
        }
    }
    assert_eq!(checked_files, 5);
}
