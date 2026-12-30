use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::cinema_bchain_xcurve_model::{
    CINEMA_XCURVE_SCHEMA_KEY, CINEMA_XCURVE_SCHEMA_VERSION, CinemaAuditoriumGeometry,
    CinemaBChainXCurvePlan, CinemaCurveStandard, CinemaXCurveError, ProjectionScreenKind,
    THIRD_OCTAVE_BAND_COUNT, THIRD_OCTAVE_CENTERS_HZ, auditorium_volume_m3,
    compute_xcurve_plan_checksum, deserialize_xcurve_plan, estimate_screen_perforation_loss_db,
    evaluate_channel_xcurve_compliance, generate_xcurve_target_bands, serialize_xcurve_plan,
    validate_xcurve_plan,
};

fn standard_hall_geometry() -> CinemaAuditoriumGeometry {
    CinemaAuditoriumGeometry {
        length_m: 20.0,
        width_m: 12.0,
        height_m: 8.0,
        seat_count: 240,
        screen_to_reference_m: 13.0,
        rt60_midband_s: 0.45,
    }
}

fn small_hall_geometry() -> CinemaAuditoriumGeometry {
    CinemaAuditoriumGeometry {
        length_m: 8.0,
        width_m: 6.0,
        height_m: 4.0,
        seat_count: 32,
        screen_to_reference_m: 5.0,
        rt60_midband_s: 0.28,
    }
}

fn build_sample_plan(geometry: CinemaAuditoriumGeometry) -> CinemaBChainXCurvePlan {
    let targets = generate_xcurve_target_bands(
        CinemaCurveStandard::SmpteSt202Standard,
        ProjectionScreenKind::StandardPerforatedVinyl,
        &geometry,
    )
    .expect("target bands should build");
    let mut center_measured = [0.0_f64; THIRD_OCTAVE_BAND_COUNT];
    for (idx, point) in targets.iter().enumerate() {
        center_measured[idx] = point.target_db;
    }
    let mut measured_channel_bands_db = BTreeMap::new();
    measured_channel_bands_db.insert("C".to_string(), center_measured);
    let mut plan = CinemaBChainXCurvePlan {
        schema_version: CINEMA_XCURVE_SCHEMA_VERSION,
        hall_name: "一号杜比全景声影厅".to_string(),
        standard: CinemaCurveStandard::SmpteSt202Standard,
        screen_kind: ProjectionScreenKind::StandardPerforatedVinyl,
        geometry,
        max_eq_boost_db: 6.0,
        max_eq_cut_db: 9.0,
        measured_channel_bands_db,
        checksum_fnv1a_64: 0,
    };
    plan.checksum_fnv1a_64 = compute_xcurve_plan_checksum(&plan);
    plan
}

fn find_band_target(
    bands: &[crate::cinema_bchain_xcurve_model::ThirdOctaveBandPoint; THIRD_OCTAVE_BAND_COUNT],
    freq_hz: f64,
) -> f64 {
    bands
        .iter()
        .find(|point| (point.center_hz - freq_hz).abs() < 1e-6)
        .map(|point| point.target_db)
        .expect("expected third octave band")
}

#[test]
fn smpte_st202_standard_xcurve_accuracy() {
    let geometry = standard_hall_geometry();
    let volume = auditorium_volume_m3(&geometry);
    assert!(volume >= 1500.0);

    let bands = generate_xcurve_target_bands(
        CinemaCurveStandard::SmpteSt202Standard,
        ProjectionScreenKind::StandardPerforatedVinyl,
        &geometry,
    )
    .expect("standard xcurve should succeed");

    for point in &bands {
        if point.center_hz >= 63.0 && point.center_hz <= 2000.0 {
            assert!((point.target_db - 0.0).abs() <= 1e-9);
        }
    }

    let t_4k = find_band_target(&bands, 4000.0);
    let t_8k = find_band_target(&bands, 8000.0);
    let t_10k = find_band_target(&bands, 10000.0);
    let t_16k = find_band_target(&bands, 16000.0);
    let t_20k = find_band_target(&bands, 20000.0);

    assert!((t_4k - (-3.0)).abs() <= 0.1);
    assert!((t_8k - (-6.0)).abs() <= 0.1);
    let expected_slope_10_to_16 = -6.0 * (16000.0_f64 / 10000.0_f64).log2();
    assert!(((t_16k - t_10k) - expected_slope_10_to_16).abs() <= 1e-6);
    assert!(((t_20k - t_10k) - (-6.0)).abs() <= 1e-6);
}

#[test]
fn iso2969_small_room_tightens_high_frequency_rolloff() {
    let large = standard_hall_geometry();
    let small = small_hall_geometry();
    assert!(auditorium_volume_m3(&small) < 1500.0);

    let std_bands = generate_xcurve_target_bands(
        CinemaCurveStandard::SmpteSt202Standard,
        ProjectionScreenKind::MicroPerforatedVinyl,
        &large,
    )
    .expect("std bands");
    let small_bands = generate_xcurve_target_bands(
        CinemaCurveStandard::Iso2969SmallRoom,
        ProjectionScreenKind::MicroPerforatedVinyl,
        &small,
    )
    .expect("small room bands");

    let std_8k = find_band_target(&std_bands, 8000.0);
    let small_8k = find_band_target(&small_bands, 8000.0);
    assert!(small_8k < std_8k - 1.5);
}

#[test]
fn screen_perforation_loss_ordering_and_led_zero() {
    let vinyl =
        estimate_screen_perforation_loss_db(ProjectionScreenKind::StandardPerforatedVinyl, 10000.0);
    let micro =
        estimate_screen_perforation_loss_db(ProjectionScreenKind::MicroPerforatedVinyl, 10000.0);
    let woven =
        estimate_screen_perforation_loss_db(ProjectionScreenKind::WovenAcousticFabric, 10000.0);
    let led =
        estimate_screen_perforation_loss_db(ProjectionScreenKind::DirectViewLedScreen, 10000.0);

    assert_eq!(led, 0.0);
    assert!(vinyl > micro);
    assert!(micro > woven);
    assert!(woven > led);
    assert!(vinyl > 4.0);
}

#[test]
fn compliance_audit_and_eq_clamping() {
    let mut plan = build_sample_plan(standard_hall_geometry());
    let mut measured = plan
        .measured_channel_bands_db
        .get("C")
        .copied()
        .expect("center channel exists");
    measured[17] += 12.0;
    measured[23] -= 15.0;
    plan.measured_channel_bands_db
        .insert("C".to_string(), measured);
    plan.checksum_fnv1a_64 = compute_xcurve_plan_checksum(&plan);

    let report =
        evaluate_channel_xcurve_compliance(&plan, "C").expect("compliance evaluation succeeds");
    assert_eq!(report.total_evaluated_bands, THIRD_OCTAVE_BAND_COUNT);
    assert_eq!(report.compliant_bands, THIRD_OCTAVE_BAND_COUNT - 2);
    assert!(!report.overall_compliant);
    assert!(report.max_abs_error_db >= 14.9);

    for audit in &report.band_audits {
        assert!(audit.suggested_eq_db >= -plan.max_eq_cut_db);
        assert!(audit.suggested_eq_db <= plan.max_eq_boost_db);
    }

    let band_1k = &report.band_audits[17];
    assert!(!band_1k.within_tolerance);
    assert!((band_1k.suggested_eq_db - (-plan.max_eq_cut_db)).abs() <= 1e-9);

    let band_4k = &report.band_audits[23];
    assert!(!band_4k.within_tolerance);
    assert!((band_4k.suggested_eq_db - plan.max_eq_boost_db).abs() <= 1e-9);

    let err = evaluate_channel_xcurve_compliance(&plan, "MISSING");
    assert!(matches!(err, Err(CinemaXCurveError::UnknownChannel { .. })));
}

#[test]
fn deterministic_json_roundtrip_and_tamper_detection() {
    assert_eq!(CINEMA_XCURVE_SCHEMA_KEY, "cinema_bchain_xcurve_model_v1");
    assert_eq!(THIRD_OCTAVE_CENTERS_HZ.len(), THIRD_OCTAVE_BAND_COUNT);

    let plan = build_sample_plan(standard_hall_geometry());
    let json_a = serialize_xcurve_plan(&plan).expect("first serialize");
    let json_b = serialize_xcurve_plan(&plan).expect("second serialize");
    assert_eq!(json_a, json_b);

    let decoded = deserialize_xcurve_plan(&json_a).expect("roundtrip decode");
    assert_eq!(decoded.schema_version, plan.schema_version);
    assert_eq!(decoded.hall_name, plan.hall_name);
    assert_eq!(decoded.standard, plan.standard);
    assert_eq!(decoded.screen_kind, plan.screen_kind);
    assert_eq!(decoded.checksum_fnv1a_64, plan.checksum_fnv1a_64);
    assert_eq!(decoded.geometry.seat_count, plan.geometry.seat_count);
    assert!((decoded.geometry.length_m - plan.geometry.length_m).abs() <= 1e-12);
    assert!((decoded.geometry.width_m - plan.geometry.width_m).abs() <= 1e-12);
    assert!((decoded.geometry.height_m - plan.geometry.height_m).abs() <= 1e-12);
    assert!(
        (decoded.geometry.screen_to_reference_m - plan.geometry.screen_to_reference_m).abs()
            <= 1e-12
    );
    assert!((decoded.geometry.rt60_midband_s - plan.geometry.rt60_midband_s).abs() <= 1e-12);
    assert!((decoded.max_eq_boost_db - plan.max_eq_boost_db).abs() <= 1e-12);
    assert!((decoded.max_eq_cut_db - plan.max_eq_cut_db).abs() <= 1e-12);
    let dec_bands = decoded
        .measured_channel_bands_db
        .get("C")
        .expect("decoded center channel");
    let orig_bands = plan
        .measured_channel_bands_db
        .get("C")
        .expect("orig center channel");
    for (a, b) in dec_bands.iter().zip(orig_bands.iter()) {
        assert!((a - b).abs() <= 1e-12);
    }

    let tampered = json_a.replace("一号杜比全景声影厅", "二号杜比全景声影厅");
    let err = deserialize_xcurve_plan(&tampered);
    assert!(matches!(
        err,
        Err(CinemaXCurveError::ChecksumMismatch { .. })
    ));
}

#[test]
fn invalid_inputs_return_simplified_chinese_errors() {
    let mut bad_geom = standard_hall_geometry();
    bad_geom.length_m = -1.0;
    let err_geom = generate_xcurve_target_bands(
        CinemaCurveStandard::SmpteSt202Standard,
        ProjectionScreenKind::DirectViewLedScreen,
        &bad_geom,
    )
    .expect_err("negative length must fail");
    assert!(
        err_geom
            .to_string()
            .contains("影厅几何尺寸或混响时间参数非法")
    );

    let mut plan = build_sample_plan(standard_hall_geometry());
    plan.max_eq_boost_db = 0.0;
    let err_eq = validate_xcurve_plan(&plan).expect_err("zero eq limit must fail");
    assert!(err_eq.to_string().contains("均衡增益限幅参数非法"));

    let mut plan_nan = build_sample_plan(standard_hall_geometry());
    let mut bands = [0.0_f64; THIRD_OCTAVE_BAND_COUNT];
    bands[5] = f64::NAN;
    plan_nan
        .measured_channel_bands_db
        .insert("L".to_string(), bands);
    let err_nan = validate_xcurve_plan(&plan_nan).expect_err("nan band must fail");
    assert!(err_nan.to_string().contains("非有限数值"));

    let mut plan_ver = build_sample_plan(standard_hall_geometry());
    plan_ver.schema_version = 99;
    let err_ver = validate_xcurve_plan(&plan_ver).expect_err("bad schema version must fail");
    assert!(err_ver.to_string().contains("版本号不受支持"));
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("cinema_bchain_xcurve_model");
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
            let has_gen_ident = content
                .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                .any(|word| word == concat!("g", "en"));
            assert!(!has_gen_ident, "文件 {file_name} 命中保留关键字");
            checked_files += 1;
        }
    }
    assert_eq!(checked_files, 5);
}
