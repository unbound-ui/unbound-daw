use std::fs;
use std::path::Path;

use super::{
    MAX_SUB_ELEMENTS, POLAR_ANGLE_BINS, PolaritySign, SUB_ARRAY_PLANNER_EXT_KEY,
    SUB_ARRAY_SCHEMA_VERSION, SubArrayPlanRequest, SubArrayPlannerError, SubArrayTopology,
    compute_front_to_back_ratio_db, decode_sub_array_envelope, encode_sub_array_envelope,
    evaluate_polar_response, synthesize_sub_array_plan,
};

fn base_request(
    topology: SubArrayTopology,
    element_count: usize,
    spacing_m: f64,
) -> SubArrayPlanRequest {
    SubArrayPlanRequest {
        schema_version: SUB_ARRAY_SCHEMA_VERSION,
        topology,
        element_count,
        spacing_m,
        center_freq_hz: 63.0,
        arc_opening_deg: 0.0,
        temperature_c: 20.0,
        rear_rejection_target_db: 12.0,
    }
}

#[test]
fn cardioid_csa_and_end_fire_rear_rejection() {
    let csa_req = base_request(SubArrayTopology::CardioidCsa, 3, 1.36);
    let csa_plan = synthesize_sub_array_plan(&csa_req).unwrap();
    assert_eq!(csa_plan.elements.len(), 3);
    assert_eq!(csa_plan.polar_bins.len(), POLAR_ANGLE_BINS);
    assert!(
        csa_plan.front_to_back_ratio_db >= 12.0,
        "CSA FBR 应 >= 12.0 dB，实际为 {:.3}",
        csa_plan.front_to_back_ratio_db
    );
    assert!(
        csa_plan.polar_bins[0].spl_rel_db > -1.5,
        "CSA 前向 0 度主瓣应相干叠加，实际为 {:.3}",
        csa_plan.polar_bins[0].spl_rel_db
    );
    assert!(csa_plan.elements.iter().any(|e| e.rear_facing));
    assert!(
        csa_plan
            .elements
            .iter()
            .any(|e| e.polarity == PolaritySign::Inverted)
    );

    let ef_req = base_request(SubArrayTopology::EndFireLine, 4, 1.36);
    let ef_plan = synthesize_sub_array_plan(&ef_req).unwrap();
    assert_eq!(ef_plan.elements.len(), 4);
    assert_eq!(ef_plan.polar_bins.len(), POLAR_ANGLE_BINS);
    assert!(
        ef_plan.front_to_back_ratio_db >= 12.0,
        "End-Fire FBR 应 >= 12.0 dB，实际为 {:.3}",
        ef_plan.front_to_back_ratio_db
    );
    assert!(
        ef_plan.polar_bins[0].spl_rel_db >= -0.05,
        "End-Fire 前向 0 度应为最大相干主瓣，实际为 {:.3}",
        ef_plan.polar_bins[0].spl_rel_db
    );
    assert!(ef_plan.stage_bleed_avg_db < -12.0);
    assert_eq!(ef_plan.freq_fbr_curve_db.len(), 7);
    assert!(ef_plan.freq_fbr_curve_db.contains_key(&63));

    let grad_req = base_request(SubArrayTopology::GradientCardioid, 4, 1.36);
    let grad_plan = synthesize_sub_array_plan(&grad_req).unwrap();
    assert!(grad_plan.front_to_back_ratio_db >= 12.0);
    assert!(grad_plan.elements.iter().all(|e| !e.rear_facing));

    let recomputed_fbr = compute_front_to_back_ratio_db(&csa_plan.polar_bins);
    assert!((recomputed_fbr - csa_plan.front_to_back_ratio_db).abs() <= 1e-12);
}

#[test]
fn electronic_arc_beamwidth_widening() {
    let broadside_req = base_request(SubArrayTopology::BroadsideLine, 8, 1.5);
    let broadside_plan = synthesize_sub_array_plan(&broadside_req).unwrap();

    let mut arc_req = base_request(SubArrayTopology::ElectronicArc, 8, 1.5);
    arc_req.arc_opening_deg = 90.0;
    let arc_plan = synthesize_sub_array_plan(&arc_req).unwrap();

    let delta_deg = arc_plan.beamwidth_minus6db_deg - broadside_plan.beamwidth_minus6db_deg;
    assert!(
        delta_deg >= 30.0,
        "90 度电子弧形波束宽度应较横排阵列拓宽 >= 30 度，横排={:.2} 弧形={:.2} 差值={:.2}",
        broadside_plan.beamwidth_minus6db_deg,
        arc_plan.beamwidth_minus6db_deg,
        delta_deg
    );
    assert!(
        arc_plan.elements[0].delay_ms > arc_plan.elements[3].delay_ms,
        "电子弧形外侧单元应具有更大的延时"
    );
}

#[test]
fn sub_array_envelope_deterministic_roundtrip() {
    assert_eq!(SUB_ARRAY_PLANNER_EXT_KEY, "sub_array_steering_planner_v1");

    let req = base_request(SubArrayTopology::CardioidCsa, 3, 1.35);
    let plan = synthesize_sub_array_plan(&req).unwrap();
    let env_a = encode_sub_array_envelope(&plan).unwrap();
    let env_b = encode_sub_array_envelope(&plan).unwrap();
    assert_eq!(env_a, env_b);

    let decoded = decode_sub_array_envelope(&env_a).unwrap();
    assert_eq!(decoded.schema_version, plan.schema_version);
    assert_eq!(decoded.topology, plan.topology);
    assert_eq!(decoded.elements.len(), plan.elements.len());
    assert_eq!(decoded.polar_bins.len(), plan.polar_bins.len());
    assert!((decoded.center_freq_hz - plan.center_freq_hz).abs() <= 1e-12);
    assert!((decoded.speed_of_sound_mps - plan.speed_of_sound_mps).abs() <= 1e-12);
    assert!((decoded.front_to_back_ratio_db - plan.front_to_back_ratio_db).abs() <= 1e-12);
    assert!((decoded.beamwidth_minus6db_deg - plan.beamwidth_minus6db_deg).abs() <= 1e-12);
    assert!((decoded.stage_bleed_avg_db - plan.stage_bleed_avg_db).abs() <= 1e-12);
    for (a, b) in decoded.polar_bins.iter().zip(plan.polar_bins.iter()) {
        assert!((a.azimuth_deg - b.azimuth_deg).abs() <= 1e-12);
        assert!((a.spl_rel_db - b.spl_rel_db).abs() <= 1e-12);
        assert!((a.phase_rad - b.phase_rad).abs() <= 1e-12);
    }
    for (k, v) in &plan.freq_fbr_curve_db {
        let got = decoded.freq_fbr_curve_db.get(k).unwrap();
        assert!((got - v).abs() <= 1e-12);
    }

    let mut tampered = env_a.clone();
    tampered.payload_canonical_json.push(' ');
    match decode_sub_array_envelope(&tampered) {
        Err(SubArrayPlannerError::ChecksumMismatch { .. }) => {}
        other => panic!("期望校验和不匹配错误，实际为 {other:?}"),
    }

    let mut bad_version = env_a.clone();
    bad_version.schema_version = 99;
    match decode_sub_array_envelope(&bad_version) {
        Err(SubArrayPlannerError::SchemaVersionMismatch {
            expected: 1,
            found: 99,
        }) => {}
        other => panic!("期望版本不匹配错误，实际为 {other:?}"),
    }

    let mut nan_req = req.clone();
    nan_req.spacing_m = f64::NAN;
    assert_eq!(
        synthesize_sub_array_plan(&nan_req),
        Err(SubArrayPlannerError::NonFiniteParameter("spacing_m"))
    );

    let mut inf_req = req.clone();
    inf_req.center_freq_hz = f64::INFINITY;
    assert_eq!(
        synthesize_sub_array_plan(&inf_req),
        Err(SubArrayPlannerError::NonFiniteParameter("center_freq_hz"))
    );

    let mut arc_nan = req.clone();
    arc_nan.arc_opening_deg = f64::NEG_INFINITY;
    assert_eq!(
        synthesize_sub_array_plan(&arc_nan),
        Err(SubArrayPlannerError::NonFiniteParameter("arc_opening_deg"))
    );

    let mut temp_nan = req.clone();
    temp_nan.temperature_c = f64::NAN;
    assert_eq!(
        synthesize_sub_array_plan(&temp_nan),
        Err(SubArrayPlannerError::NonFiniteParameter("temperature_c"))
    );

    let mut rej_nan = req.clone();
    rej_nan.rear_rejection_target_db = f64::NAN;
    assert_eq!(
        synthesize_sub_array_plan(&rej_nan),
        Err(SubArrayPlannerError::NonFiniteParameter(
            "rear_rejection_target_db"
        ))
    );

    let mut out_of_range_count = req.clone();
    out_of_range_count.element_count = MAX_SUB_ELEMENTS + 1;
    assert_eq!(
        synthesize_sub_array_plan(&out_of_range_count),
        Err(SubArrayPlannerError::InvalidElementCount(
            MAX_SUB_ELEMENTS + 1
        ))
    );

    let mut too_few_cardioid = req.clone();
    too_few_cardioid.element_count = 1;
    assert_eq!(
        synthesize_sub_array_plan(&too_few_cardioid),
        Err(SubArrayPlannerError::InvalidElementCount(1))
    );

    let mut bad_spacing = req.clone();
    bad_spacing.spacing_m = 0.1;
    assert_eq!(
        synthesize_sub_array_plan(&bad_spacing),
        Err(SubArrayPlannerError::InvalidSpacing(0.1))
    );

    let mut bad_freq = req.clone();
    bad_freq.center_freq_hz = 200.0;
    assert_eq!(
        synthesize_sub_array_plan(&bad_freq),
        Err(SubArrayPlannerError::InvalidCenterFrequency(200.0))
    );

    let mut bad_arc = req.clone();
    bad_arc.arc_opening_deg = 160.0;
    assert_eq!(
        synthesize_sub_array_plan(&bad_arc),
        Err(SubArrayPlannerError::InvalidArcOpening(160.0))
    );

    assert_eq!(
        evaluate_polar_response(&plan.elements, f64::NAN, 343.0),
        Err(SubArrayPlannerError::NonFiniteParameter("freq_hz"))
    );
    assert_eq!(
        evaluate_polar_response(&plan.elements, 63.0, 0.0),
        Err(SubArrayPlannerError::NonFiniteParameter(
            "speed_of_sound_mps"
        ))
    );
}

#[test]
fn polar_prediction_sixteen_elements_deterministic() {
    let req = base_request(SubArrayTopology::EndFireLine, MAX_SUB_ELEMENTS, 1.36);
    let plan_a = synthesize_sub_array_plan(&req).unwrap();
    let plan_b = synthesize_sub_array_plan(&req).unwrap();
    assert_eq!(plan_a.elements.len(), MAX_SUB_ELEMENTS);
    assert_eq!(plan_a.polar_bins.len(), POLAR_ANGLE_BINS);
    for (a, b) in plan_a.polar_bins.iter().zip(plan_b.polar_bins.iter()) {
        assert!((a.spl_rel_db - b.spl_rel_db).abs() <= 0.05);
        assert_eq!(a.spl_rel_db.to_bits(), b.spl_rel_db.to_bits());
    }
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("sub_array_steering_planner");
    let double_slash = format!("{}{}", '/', '/');
    let block_open = format!("{}{}", '/', '*');
    let block_close = format!("{}{}", '*', '/');
    let kw_u = format!("{}{}", "uns", "afe");
    let kw_e = format!("{}{}", "ext", "ern");
    let kw_hm = format!("{}{}", "Hash", "Map");
    let kw_hs = format!("{}{}", "Hash", "Set");
    let forbidden_common = [
        double_slash.as_str(),
        block_open.as_str(),
        block_close.as_str(),
        kw_u.as_str(),
        kw_e.as_str(),
        kw_hm.as_str(),
        kw_hs.as_str(),
    ];
    let forbidden_prod = ["unwrap(", "expect(", "panic!(", "todo!(", "unimplemented!("];

    let entries = fs::read_dir(&dir).unwrap();
    let mut checked = 0usize;
    for entry in entries {
        let path = entry.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        let content = fs::read_to_string(&path).unwrap();
        for token in forbidden_common {
            assert!(
                !content.contains(token),
                "文件 {file_name} 包含禁止项 {token}"
            );
        }
        if file_name != "tests.rs" {
            for token in forbidden_prod {
                assert!(
                    !content.contains(token),
                    "生产文件 {file_name} 包含禁止项 {token}"
                );
            }
        }
        checked += 1;
    }
    assert!(checked >= 6);
}
