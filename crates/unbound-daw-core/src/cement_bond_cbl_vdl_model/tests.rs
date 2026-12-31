use super::*;
use std::fs;
use std::path::Path;

fn sample_calibration() -> CblCalibrationSpec {
    CblCalibrationSpec {
        casing_outer_diameter_mm: 139.7,
        casing_wall_thickness_mm: 9.17,
        receiver_spacing_m: 1.0,
        free_pipe_amplitude_mv: 100.0,
        full_bond_attenuation_db_m: 20.0,
        excellent_bond_index_min: 0.85,
        good_bond_index_min: 0.65,
        moderate_bond_index_min: 0.45,
        min_vdl_formation_arrival_ratio: 0.55,
    }
}

fn sample_interval(
    interval_id: u64,
    zone_label_zh: &str,
    mean_cbl_amplitude_mv: f64,
    vdl_casing_wave_ratio: f64,
    vdl_formation_arrival_ratio: f64,
) -> CementIntervalRecord {
    CementIntervalRecord {
        interval_id,
        zone_label_zh: String::from(zone_label_zh),
        top_depth_m: 2400.0 + (interval_id as f64) * 50.0,
        bottom_depth_m: 2450.0 + (interval_id as f64) * 50.0,
        mean_cbl_amplitude_mv,
        vdl_casing_wave_ratio,
        vdl_formation_arrival_ratio,
        transit_time_us: 188.5,
        signoff: WellAcceptanceSignoff::PendingReview,
        engineer_note_zh: String::from("现场测井校核记录"),
    }
}

#[test]
fn free_pipe_zero_bond_index_and_full_bond_unit() {
    let cal = sample_calibration();
    let free_pipe = sample_interval(1, "自由套管标定段", 100.0, 0.95, 0.10);
    let free_eval = evaluate_cement_interval(&free_pipe, &cal);
    assert!(free_eval.is_ok());
    if let Ok(eval) = free_eval {
        assert_eq!(eval.attenuation_db_m, 0.0);
        assert_eq!(eval.bond_index, 0.0);
        assert!(!eval.first_interface_good);
        assert!(!eval.second_interface_good);
        assert_eq!(eval.grade, CementBondGrade::PoorChannelingReject);
    }

    let full_bond = sample_interval(2, "满胶结目的层", 10.0, 0.12, 0.88);
    let full_eval = evaluate_cement_interval(&full_bond, &cal);
    assert!(full_eval.is_ok());
    if let Ok(eval) = full_eval {
        assert!((eval.attenuation_db_m - 20.0).abs() <= 1.0e-9);
        assert!((eval.bond_index - 1.0).abs() <= 1.0e-9);
        assert!(eval.first_interface_good);
        assert!(eval.second_interface_good);
        assert_eq!(eval.grade, CementBondGrade::ExcellentIsolation);
    }
}

#[test]
fn four_tier_cbl_vdl_interface_classification() {
    let cal = sample_calibration();

    let excellent = sample_interval(1, "优质油气层", 12.0, 0.15, 0.85);
    let eval_ex = evaluate_cement_interval(&excellent, &cal);
    assert_eq!(
        eval_ex.as_ref().map(|v| v.grade),
        Ok(CementBondGrade::ExcellentIsolation)
    );

    let good = sample_interval(2, "合格封隔层", 18.0, 0.30, 0.65);
    let eval_good = evaluate_cement_interval(&good, &cal);
    assert_eq!(
        eval_good.as_ref().map(|v| v.grade),
        Ok(CementBondGrade::GoodAcceptable)
    );

    let weak_second = sample_interval(3, "二界面偏弱段", 12.0, 0.25, 0.30);
    let eval_ws = evaluate_cement_interval(&weak_second, &cal);
    assert_eq!(eval_ws.as_ref().map(|v| v.first_interface_good), Ok(true));
    assert_eq!(eval_ws.as_ref().map(|v| v.second_interface_good), Ok(false));
    assert_eq!(
        eval_ws.as_ref().map(|v| v.grade),
        Ok(CementBondGrade::ModerateMicroannulus)
    );

    let high_casing_wave = sample_interval(4, "套管波偏强段", 12.0, 0.60, 0.80);
    let eval_hc = evaluate_cement_interval(&high_casing_wave, &cal);
    assert_eq!(
        eval_hc.as_ref().map(|v| v.grade),
        Ok(CementBondGrade::ModerateMicroannulus)
    );

    let moderate = sample_interval(5, "微环隙预警段", 30.0, 0.30, 0.70);
    let eval_mod = evaluate_cement_interval(&moderate, &cal);
    assert_eq!(
        eval_mod.as_ref().map(|v| v.grade),
        Ok(CementBondGrade::ModerateMicroannulus)
    );

    let poor = sample_interval(6, "窜槽不合格段", 60.0, 0.80, 0.20);
    let eval_poor = evaluate_cement_interval(&poor, &cal);
    assert_eq!(
        eval_poor.as_ref().map(|v| v.grade),
        Ok(CementBondGrade::PoorChannelingReject)
    );
}

#[test]
fn invalid_calibration_order_rejection() {
    let valid_rec = sample_interval(1, "校验层", 15.0, 0.20, 0.80);

    let mut bad_order = sample_calibration();
    bad_order.good_bond_index_min = 0.40;
    assert_eq!(
        validate_cbl_calibration(&bad_order),
        Err(CementBondError::InvalidCalibrationSpec)
    );

    let mut bad_exc = sample_calibration();
    bad_exc.excellent_bond_index_min = 1.05;
    assert_eq!(
        evaluate_cement_interval(&valid_rec, &bad_exc),
        Err(CementBondError::InvalidCalibrationSpec)
    );

    let mut bad_spacing = sample_calibration();
    bad_spacing.receiver_spacing_m = f64::NAN;
    assert_eq!(
        validate_cbl_calibration(&bad_spacing),
        Err(CementBondError::InvalidCalibrationSpec)
    );

    let mut bad_depth = valid_rec.clone();
    bad_depth.bottom_depth_m = bad_depth.top_depth_m;
    assert_eq!(
        evaluate_cement_interval(&bad_depth, &sample_calibration()),
        Err(CementBondError::InvalidIntervalRecord)
    );

    let mut bad_amp = valid_rec.clone();
    bad_amp.mean_cbl_amplitude_mv = 0.0;
    assert_eq!(
        evaluate_cement_interval(&bad_amp, &sample_calibration()),
        Err(CementBondError::InvalidIntervalRecord)
    );
}

#[test]
fn csv_export_utf8_headers_and_columns() {
    let mut model = CementBondCblVdlModel::default_completion_well();
    model.calibration = sample_calibration();
    model
        .intervals
        .insert(1, sample_interval(1, "主力储层", 10.0, 0.15, 0.90));
    model
        .intervals
        .insert(2, sample_interval(2, "上部盖层", 18.0, 0.25, 0.70));
    model
        .intervals
        .insert(3, sample_interval(3, "微环隙段", 12.0, 0.25, 0.30));
    model
        .intervals
        .insert(4, sample_interval(4, "窜槽风险段", 90.0, 0.85, 0.15));

    let csv_res = export_cement_acceptance_csv(&model);
    assert!(csv_res.is_ok());
    if let Ok(csv) = csv_res {
        let lines: Vec<&str> = csv.lines().collect();
        assert_eq!(lines.len(), 5);
        assert_eq!(
            lines[0],
            "井段编号,层位名称,顶深_米,底深_米,首波幅值_毫伏,衰减率_分贝每米,胶结指数,地层波清晰度,固井评级"
        );
        for line in &lines {
            assert_eq!(line.split(',').count(), 9);
        }
        assert!(lines[1].ends_with(",优质封隔"));
        assert!(lines[2].ends_with(",合格封隔"));
        assert!(lines[3].ends_with(",微环隙预警"));
        assert!(lines[4].ends_with(",窜槽不合格"));
    }
}

#[test]
fn fnv1a_64_codec_roundtrip_and_tamper() {
    let mut model = CementBondCblVdlModel::default_completion_well();
    model.calibration = sample_calibration();
    model
        .intervals
        .insert(10, sample_interval(10, "页岩水平段", 11.5, 0.18, 0.82));
    let digest = model.recompute_checksum();
    assert!(digest.is_ok());
    assert!(model.verify_checksum().is_ok());

    let encoded = model.to_extra_field_json();
    assert!(encoded.is_ok());
    if let Ok(json_payload) = encoded {
        let decoded = CementBondCblVdlModel::from_extra_field_json(&json_payload);
        assert_eq!(decoded, Ok(model.clone()));

        let tampered = json_payload.replacen("页岩水平段", "页岩篡改段", 1);
        assert_ne!(tampered, json_payload);
        let tamper_res = CementBondCblVdlModel::from_extra_field_json(&tamper_text(&tampered));
        assert!(matches!(
            tamper_res,
            Err(CementBondError::ChecksumMismatch { .. })
        ));
    }

    let mut empty_code = model.clone();
    empty_code.well_completion_code = String::from("   ");
    assert_eq!(
        empty_code.validate(),
        Err(CementBondError::EmptyCompletionCode)
    );

    let mut over_cap = CementBondCblVdlModel::default_completion_well();
    for idx in 0..=(MAX_CEMENT_INTERVALS as u64) {
        over_cap
            .intervals
            .insert(idx, sample_interval(idx, "测试段", 15.0, 0.2, 0.8));
    }
    assert_eq!(
        over_cap.validate(),
        Err(CementBondError::IntervalCapacityExceeded)
    );
}

fn tamper_text(input: &str) -> String {
    String::from(input)
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("cement_bond_cbl_vdl_model");
    let entries = fs::read_dir(&dir);
    assert!(entries.is_ok());

    let line_comment = concat!("/", "/");
    let block_open = concat!("/", "*");
    let block_close = concat!("*", "/");
    let tok_u = concat!("un", "safe");
    let tok_e = concat!("ex", "tern");
    let tok_tr = concat!("trans", "mute");
    let tok_hm = concat!("Hash", "Map");
    let tok_hs = concat!("Hash", "Set");
    let tok_uw = concat!(".un", "wrap(");
    let tok_ex = concat!(".ex", "pect(");
    let tok_pn = concat!("pa", "nic!");
    let tok_td = concat!("to", "do!");
    let tok_ui = concat!("unimple", "mented!");
    let tok_rg = concat!("Draw2dColor::", "Rgba");
    let tok_g = concat!("g", "en");

    let forbidden = [
        line_comment,
        block_open,
        block_close,
        tok_u,
        tok_e,
        tok_tr,
        tok_hm,
        tok_hs,
        tok_uw,
        tok_ex,
        tok_pn,
        tok_td,
        tok_ui,
        tok_rg,
    ];

    let mut checked = 0usize;
    if let Ok(read_dir) = entries {
        for entry in read_dir.flatten() {
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("rs") {
                checked += 1;
                let content = fs::read_to_string(&path).unwrap_or_default();
                for token in forbidden {
                    assert!(
                        !content.contains(token),
                        "file {} contains forbidden token {}",
                        path.display(),
                        token
                    );
                }
                let has_reserved_ident = content
                    .split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_'))
                    .any(|word| word == tok_g);
                assert!(
                    !has_reserved_ident,
                    "file {} contains reserved identifier {}",
                    path.display(),
                    tok_g
                );
            }
        }
    }
    assert_eq!(checked, 5);
}
