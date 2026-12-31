use super::{
    AcceptanceCodeStandard, AcceptanceVerdict, DacReferencePoint, FlawIndicationKind,
    InspectorReviewStatus, WELD_FLAW_SCHEMA_VERSION, WeldAcceptanceError, WeldFlawAcceptanceModel,
    WeldFlawIndication, evaluate_weld_acceptance, export_weld_acceptance_csv, fnv1a_64,
    interpolate_dac_reference_percent,
};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

fn sample_dac_curve() -> Vec<DacReferencePoint> {
    vec![
        DacReferencePoint {
            sound_path_mm: 10.0,
            reference_amplitude_percent: 80.0,
            tcg_gain_db: 0.0,
        },
        DacReferencePoint {
            sound_path_mm: 30.0,
            reference_amplitude_percent: 40.0,
            tcg_gain_db: 6.0,
        },
        DacReferencePoint {
            sound_path_mm: 50.0,
            reference_amplitude_percent: 20.0,
            tcg_gain_db: 12.0,
        },
    ]
}

fn sample_indication(
    indication_id: u64,
    kind: FlawIndicationKind,
    length_mm: f64,
    measured_amplitude_percent: f64,
) -> WeldFlawIndication {
    WeldFlawIndication {
        indication_id,
        weld_seam_id: String::from("焊缝-01"),
        scan_position_mm: 120.0,
        sound_path_mm: 30.0,
        depth_mm: 14.0,
        length_mm,
        measured_amplitude_percent,
        beam_angle_deg: 60.0,
        kind,
        review_status: InspectorReviewStatus::PendingReview,
        inspector_note_zh: String::from("待复核"),
    }
}

fn sample_model(
    standard: AcceptanceCodeStandard,
    weld_thickness_mm: f64,
    indications: BTreeMap<u64, WeldFlawIndication>,
) -> WeldFlawAcceptanceModel {
    WeldFlawAcceptanceModel {
        schema_version: WELD_FLAW_SCHEMA_VERSION,
        work_order_code: String::from("WO-2026-001"),
        standard,
        weld_thickness_mm,
        dac_curve: sample_dac_curve(),
        indications,
        checksum_fnv1a_64: 0,
    }
}

#[test]
fn dac_curve_piecewise_interpolation() -> Result<(), WeldAcceptanceError> {
    let curve = sample_dac_curve();

    let mid_first = interpolate_dac_reference_percent(&curve, 20.0)?;
    assert!((mid_first - 60.0).abs() <= 1.0e-6);

    let quarter_second = interpolate_dac_reference_percent(&curve, 35.0)?;
    assert!((quarter_second - 35.0).abs() <= 1.0e-6);

    let clamped_low = interpolate_dac_reference_percent(&curve, 5.0)?;
    assert!((clamped_low - 80.0).abs() <= 1.0e-6);

    let clamped_high = interpolate_dac_reference_percent(&curve, 80.0)?;
    assert!((clamped_high - 20.0).abs() <= 1.0e-6);

    let non_monotonic = vec![
        DacReferencePoint {
            sound_path_mm: 20.0,
            reference_amplitude_percent: 60.0,
            tcg_gain_db: 0.0,
        },
        DacReferencePoint {
            sound_path_mm: 20.0,
            reference_amplitude_percent: 40.0,
            tcg_gain_db: 3.0,
        },
    ];
    assert_eq!(
        interpolate_dac_reference_percent(&non_monotonic, 20.0),
        Err(WeldAcceptanceError::InvalidDacCurve)
    );
    assert_eq!(
        interpolate_dac_reference_percent(&curve[..1], 10.0),
        Err(WeldAcceptanceError::InvalidDacCurve)
    );
    assert_eq!(
        interpolate_dac_reference_percent(&curve, -1.0),
        Err(WeldAcceptanceError::InvalidDacCurve)
    );
    assert_eq!(
        interpolate_dac_reference_percent(&curve, f64::NAN),
        Err(WeldAcceptanceError::InvalidDacCurve)
    );
    Ok(())
}

#[test]
fn iso19285_level2_level3_verdict() -> Result<(), WeldAcceptanceError> {
    let mut indications = BTreeMap::new();
    let amp_minus_2db = 40.0 * 10.0_f64.powf(-2.0 / 20.0);
    indications.insert(
        1,
        sample_indication(1, FlawIndicationKind::SlagInclusion, 12.0, amp_minus_2db),
    );
    indications.insert(
        2,
        sample_indication(2, FlawIndicationKind::GeometricEcho, 50.0, 95.0),
    );

    let model_l2 = sample_model(
        AcceptanceCodeStandard::Iso19285Level2,
        20.0,
        indications.clone(),
    );
    let outcomes_l2 = evaluate_weld_acceptance(&model_l2)?;
    assert_eq!(outcomes_l2.len(), 2);
    assert_eq!(
        outcomes_l2[0].verdict,
        AcceptanceVerdict::RejectedRepairRequired
    );
    assert_eq!(outcomes_l2[1].verdict, AcceptanceVerdict::Acceptable);

    let model_l3 = sample_model(
        AcceptanceCodeStandard::Iso19285Level3,
        20.0,
        indications.clone(),
    );
    let outcomes_l3 = evaluate_weld_acceptance(&model_l3)?;
    assert_eq!(outcomes_l3[0].verdict, AcceptanceVerdict::RecordableOnly);
    assert_eq!(outcomes_l3[1].verdict, AcceptanceVerdict::Acceptable);

    let mut asme_indications = BTreeMap::new();
    asme_indications.insert(
        3,
        sample_indication(3, FlawIndicationKind::PorosityCluster, 12.0, 45.0),
    );
    let model_asme = sample_model(AcceptanceCodeStandard::AsmeSecVArt4, 30.0, asme_indications);
    let outcomes_asme = evaluate_weld_acceptance(&model_asme)?;
    assert!((outcomes_asme[0].max_allowable_length_mm - 10.0).abs() <= 1.0e-6);
    assert_eq!(
        outcomes_asme[0].verdict,
        AcceptanceVerdict::RejectedRepairRequired
    );
    Ok(())
}

#[test]
fn planar_crack_zero_tolerance_reject() -> Result<(), WeldAcceptanceError> {
    let amp_above_record = 40.0 * 10.0_f64.powf(-5.5 / 20.0);
    let amp_below_record = 40.0 * 10.0_f64.powf(-12.0 / 20.0);

    let mut indications = BTreeMap::new();
    indications.insert(
        1,
        sample_indication(1, FlawIndicationKind::PlanarCrack, 2.0, amp_above_record),
    );
    indications.insert(
        2,
        sample_indication(2, FlawIndicationKind::LackOfFusion, 2.0, amp_above_record),
    );
    indications.insert(
        3,
        sample_indication(
            3,
            FlawIndicationKind::IncompletePenetration,
            2.0,
            amp_above_record,
        ),
    );
    indications.insert(
        4,
        sample_indication(4, FlawIndicationKind::PlanarCrack, 2.0, amp_below_record),
    );

    let model = sample_model(AcceptanceCodeStandard::Iso19285Level3, 25.0, indications);
    let outcomes = evaluate_weld_acceptance(&model)?;
    assert_eq!(outcomes.len(), 4);
    assert_eq!(
        outcomes[0].verdict,
        AcceptanceVerdict::RejectedRepairRequired
    );
    assert_eq!(
        outcomes[1].verdict,
        AcceptanceVerdict::RejectedRepairRequired
    );
    assert_eq!(
        outcomes[2].verdict,
        AcceptanceVerdict::RejectedRepairRequired
    );
    assert_eq!(outcomes[3].verdict, AcceptanceVerdict::Acceptable);
    Ok(())
}

#[test]
fn csv_export_utf8_headers() -> Result<(), WeldAcceptanceError> {
    let mut indications = BTreeMap::new();
    indications.insert(
        7,
        sample_indication(7, FlawIndicationKind::SlagInclusion, 8.5, 42.0),
    );
    let mut quoted = sample_indication(8, FlawIndicationKind::PorosityCluster, 4.2, 28.0);
    quoted.weld_seam_id = String::from("焊缝,A");
    indications.insert(8, quoted);

    let model = sample_model(AcceptanceCodeStandard::Iso19285Level2, 20.0, indications);
    let csv = export_weld_acceptance_csv(&model)?;
    let mut lines = csv.lines();
    let header = match lines.next() {
        Some(line) => line,
        None => return Err(WeldAcceptanceError::CodecFailed(String::from("缺少表头"))),
    };
    assert_eq!(
        header,
        "缺陷编号,焊缝编号,扫查位置_毫米,声程_毫米,埋深_毫米,长度_毫米,波幅_百分比,折射角_度"
    );
    let header_cols = header.split(',').count();
    assert_eq!(header_cols, 8);

    let row1 = match lines.next() {
        Some(line) => line,
        None => {
            return Err(WeldAcceptanceError::CodecFailed(String::from(
                "缺少首行数据",
            )));
        }
    };
    assert_eq!(row1.split(',').count(), header_cols);
    assert!(row1.starts_with("7,焊缝-01,120.00,30.00,14.00,8.50,42.0,60.0"));

    let row2 = match lines.next() {
        Some(line) => line,
        None => {
            return Err(WeldAcceptanceError::CodecFailed(String::from(
                "缺少次行数据",
            )));
        }
    };
    assert!(row2.starts_with("8,\"焊缝,A\","));
    assert!(lines.next().is_none());
    Ok(())
}

#[test]
fn fnv1a_64_codec_roundtrip() -> Result<(), WeldAcceptanceError> {
    assert_eq!(fnv1a_64(b""), 0xcbf2_9ce4_8422_2325);
    let mut indications = BTreeMap::new();
    indications.insert(
        10,
        sample_indication(10, FlawIndicationKind::SlagInclusion, 6.0, 35.0),
    );
    let mut model = sample_model(AcceptanceCodeStandard::Iso19285Level2, 24.0, indications);
    let digest = model.recompute_checksum()?;
    assert_ne!(digest, 0);
    model.verify_checksum()?;

    let json = model.to_extra_field_json()?;
    let decoded = WeldFlawAcceptanceModel::from_extra_field_json(&json)?;
    assert_eq!(decoded, model);

    let tampered = json.replace("WO-2026-001", "WO-2026-002");
    assert!(matches!(
        WeldFlawAcceptanceModel::from_extra_field_json(&tampered),
        Err(WeldAcceptanceError::ChecksumMismatch { .. })
    ));
    Ok(())
}

#[test]
fn source_hygiene_guard() -> Result<(), String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("weld_flaw_acceptance_model");
    let entries = fs::read_dir(&dir).map_err(|err| err.to_string())?;

    let double_slash = ["/", "/"].concat();
    let block_open = ["/", "*"].concat();
    let block_close = ["*", "/"].concat();
    let kw_u = ["un", "safe"].concat();
    let kw_e = ["ex", "tern"].concat();
    let kw_hm = ["Hash", "Map"].concat();
    let kw_hs = ["Hash", "Set"].concat();
    let kw_uw = ["un", "wrap("].concat();
    let kw_ex = ["ex", "pect("].concat();
    let kw_p = ["pa", "nic!"].concat();
    let kw_td = ["to", "do!"].concat();
    let kw_ui = ["unimple", "mented!"].concat();
    let kw_rg = ["Draw2dColor", "::Rgba"].concat();
    let kw_g = ["g", "en"].concat();

    let forbidden_substrings = [
        double_slash,
        block_open,
        block_close,
        kw_u,
        kw_e,
        kw_hm,
        kw_hs,
        kw_uw,
        kw_ex,
        kw_p,
        kw_td,
        kw_ui,
        kw_rg,
    ];

    let mut checked = 0usize;
    for entry_res in entries {
        let entry = entry_res.map_err(|err| err.to_string())?;
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
            continue;
        }
        let content = fs::read_to_string(&path).map_err(|err| err.to_string())?;
        for token in &forbidden_substrings {
            if content.contains(token.as_str()) {
                return Err(format!("文件 {} 命中禁用标记 {}", path.display(), token));
            }
        }
        for word in content.split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_') {
            if word == kw_g.as_str() {
                return Err(format!("文件 {} 使用了保留字 {}", path.display(), kw_g));
            }
        }
        checked += 1;
    }
    assert_eq!(checked, 6);
    Ok(())
}
