use super::{
    AcousticMaterialSpec, AcousticStandardTemplate, RETROFIT_OCTAVE_COUNT,
    ROOM_RETROFIT_SCHEMA_KEY, ROOM_RETROFIT_SCHEMA_VERSION, RetrofitComplianceGrade, RetrofitError,
    ReverberationFormula, RoomAcousticRetrofitModel, SurfaceTreatmentPatch, evaluate_retrofit_plan,
    export_retrofit_ledger_csv, fnv1a_64, predict_arau_puchades_rt60_seconds, predict_rt60_seconds,
    standard_target_envelope,
};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

fn sample_material(
    id: &str,
    name_zh: &str,
    alpha_6band: [f64; RETROFIT_OCTAVE_COUNT],
    unit_cost: f64,
) -> AcousticMaterialSpec {
    AcousticMaterialSpec {
        material_id: id.to_string(),
        display_name_zh: name_zh.to_string(),
        alpha_6band,
        unit_cost_cny_per_m2: unit_cost,
        surface_density_kg_m2: 12.5,
    }
}

fn sample_model(
    template: AcousticStandardTemplate,
    formula: ReverberationFormula,
) -> RoomAcousticRetrofitModel {
    let mut catalog = BTreeMap::new();
    let mineral_wool = sample_material(
        "mat_mineral_wool_50",
        "五十毫米离心玻璃棉吸声板",
        [0.42, 0.72, 0.88, 0.92, 0.90, 0.86],
        280.0,
    );
    let micro_perf = sample_material(
        "mat_micro_perf_wood",
        "微穿孔木质吸声护墙板",
        [0.35, 0.58, 0.76, 0.72, 0.64, 0.58],
        460.0,
    );
    catalog.insert(mineral_wool.material_id.clone(), mineral_wool);
    catalog.insert(micro_perf.material_id.clone(), micro_perf);

    RoomAcousticRetrofitModel {
        schema_version: ROOM_RETROFIT_SCHEMA_VERSION,
        project_label: "星海音乐厅声学改造一期".to_string(),
        volume_m3: 8000.0,
        total_surface_area_m2: 2600.0,
        baseline_alpha_mean: [0.14, 0.16, 0.18, 0.19, 0.21, 0.24],
        baseline_sti: 0.56,
        template,
        formula,
        catalog,
        patches: BTreeMap::new(),
        checksum_fnv1a_64: 0,
    }
}

#[test]
fn sabin_eyring_arau_formula_accuracy() -> Result<(), RetrofitError> {
    let volume = 1000.0;
    let surface = 600.0;
    let alpha = 0.1;

    let rt_sabine = predict_rt60_seconds(volume, surface, alpha, ReverberationFormula::Sabine)?;
    let rt_eyring = predict_rt60_seconds(volume, surface, alpha, ReverberationFormula::Eyring)?;
    let rt_arau = predict_rt60_seconds(volume, surface, alpha, ReverberationFormula::ArauPuchades)?;

    let expected_sabine = 0.161 * volume / (surface * alpha);
    let expected_eyring = 0.161 * volume / (-surface * (1.0 - alpha).ln());
    let expected_ratio = alpha / -(1.0 - alpha).ln();

    assert!((rt_sabine - expected_sabine).abs() <= 1e-12);
    assert!((rt_eyring - expected_eyring).abs() <= 1e-12);
    assert!((rt_arau - expected_eyring).abs() <= 1e-12);
    assert!(rt_eyring < rt_sabine);
    assert!(((rt_eyring / rt_sabine) - expected_ratio).abs() <= 1e-12);

    let rt_arau_uniform =
        predict_arau_puchades_rt60_seconds(volume, [200.0, 200.0, 200.0], [alpha, alpha, alpha])?;
    assert!((rt_arau_uniform - expected_eyring).abs() <= 1e-12);

    let rt_arau_asym =
        predict_arau_puchades_rt60_seconds(volume, [200.0, 200.0, 200.0], [0.05, 0.10, 0.45])?;
    assert!(rt_arau_asym.is_finite() && rt_arau_asym > 0.0);

    assert!(matches!(
        predict_rt60_seconds(0.0, surface, alpha, ReverberationFormula::Sabine),
        Err(RetrofitError::InvalidRoomParameters(_))
    ));
    assert!(matches!(
        predict_rt60_seconds(volume, surface, 0.0, ReverberationFormula::Eyring),
        Err(RetrofitError::InvalidAbsorptionValue(_))
    ));
    assert!(matches!(
        predict_rt60_seconds(volume, surface, 0.999, ReverberationFormula::ArauPuchades),
        Err(RetrofitError::InvalidAbsorptionValue(_))
    ));
    Ok(())
}

#[test]
fn standard_envelope_four_templates() {
    let templates = [
        AcousticStandardTemplate::Iso3382SymphonyHall,
        AcousticStandardTemplate::GbT50356Theater,
        AcousticStandardTemplate::AnsiS1260Classroom,
        AcousticStandardTemplate::Bb93SchoolHall,
    ];

    let envelopes: Vec<_> = templates
        .iter()
        .map(|tpl| standard_target_envelope(*tpl))
        .collect();

    for env in &envelopes {
        for band in 0..RETROFIT_OCTAVE_COUNT {
            assert!(env.rt60_min_s[band] > 0.0);
            assert!(env.rt60_min_s[band] < env.rt60_max_s[band]);
        }
        assert!(env.min_sti > 0.0 && env.min_sti <= 1.0);
        assert!(env.c80_min_db < env.c80_max_db);
    }

    assert!(envelopes[0].rt60_max_s[2] > envelopes[1].rt60_max_s[2]);
    assert!(envelopes[1].rt60_max_s[2] > envelopes[3].rt60_max_s[2]);
    assert!(envelopes[3].rt60_max_s[2] > envelopes[2].rt60_max_s[2]);
    assert!(envelopes[2].min_sti > envelopes[0].min_sti);
}

#[test]
fn retrofit_area_overflow_rejection() -> Result<(), RetrofitError> {
    let mut model = sample_model(
        AcousticStandardTemplate::GbT50356Theater,
        ReverberationFormula::Eyring,
    );
    model.upsert_patch(SurfaceTreatmentPatch {
        patch_id: 1,
        surface_label_zh: "后墙吸声区".to_string(),
        material_id: "mat_mineral_wool_50".to_string(),
        area_m2: 1800.0,
        replaced_alpha_6band: [0.05; RETROFIT_OCTAVE_COUNT],
    })?;
    model.upsert_patch(SurfaceTreatmentPatch {
        patch_id: 2,
        surface_label_zh: "侧墙吸声区".to_string(),
        material_id: "mat_micro_perf_wood".to_string(),
        area_m2: 900.0,
        replaced_alpha_6band: [0.08; RETROFIT_OCTAVE_COUNT],
    })?;

    let err = evaluate_retrofit_plan(&model);
    assert!(matches!(
        err,
        Err(RetrofitError::PatchAreaExceedsSurface {
            requested_m2: 2700,
            surface_m2: 2600
        })
    ));
    Ok(())
}

#[test]
fn retrofit_budget_and_rt60_reduction() -> Result<(), RetrofitError> {
    let mut model = sample_model(
        AcousticStandardTemplate::Iso3382SymphonyHall,
        ReverberationFormula::Eyring,
    );
    model.volume_m3 = 14000.0;
    model.total_surface_area_m2 = 3800.0;
    model.baseline_alpha_mean = [0.22, 0.21, 0.21, 0.21, 0.24, 0.28];
    model.upsert_patch(SurfaceTreatmentPatch {
        patch_id: 1,
        surface_label_zh: "后墙吸声带".to_string(),
        material_id: "mat_mineral_wool_50".to_string(),
        area_m2: 180.5,
        replaced_alpha_6band: [0.06, 0.06, 0.07, 0.08, 0.08, 0.09],
    })?;
    model.upsert_patch(SurfaceTreatmentPatch {
        patch_id: 2,
        surface_label_zh: "二层挑台侧墙".to_string(),
        material_id: "mat_micro_perf_wood".to_string(),
        area_m2: 120.25,
        replaced_alpha_6band: [0.05, 0.06, 0.07, 0.07, 0.08, 0.08],
    })?;

    let report = evaluate_retrofit_plan(&model)?;
    let expected_area = 180.5 + 120.25;
    let expected_budget = 180.5 * 280.0 + 120.25 * 460.0;

    assert!((report.total_added_area_m2 - expected_area).abs() <= 1e-6);
    assert!((report.total_budget_cny - expected_budget).abs() <= 1e-4);
    for band in 0..RETROFIT_OCTAVE_COUNT {
        assert!(report.projected_rt60_s[band] < report.baseline_rt60_s[band]);
    }
    assert!(report.projected_sti > model.baseline_sti);
    assert_eq!(report.overall_grade, RetrofitComplianceGrade::Pass);
    Ok(())
}

#[test]
fn csv_export_utf8_headers() -> Result<(), RetrofitError> {
    let mut model = sample_model(
        AcousticStandardTemplate::Bb93SchoolHall,
        ReverberationFormula::Sabine,
    );
    model.upsert_patch(SurfaceTreatmentPatch {
        patch_id: 10,
        surface_label_zh: "北侧吸声墙".to_string(),
        material_id: "mat_mineral_wool_50".to_string(),
        area_m2: 100.0,
        replaced_alpha_6band: [0.05; RETROFIT_OCTAVE_COUNT],
    })?;
    model.upsert_patch(SurfaceTreatmentPatch {
        patch_id: 20,
        surface_label_zh: "吊顶吸声区".to_string(),
        material_id: "mat_micro_perf_wood".to_string(),
        area_m2: 50.0,
        replaced_alpha_6band: [0.06; RETROFIT_OCTAVE_COUNT],
    })?;

    let report = evaluate_retrofit_plan(&model)?;
    let csv = export_retrofit_ledger_csv(&model, &report)?;
    let lines: Vec<&str> = csv.lines().collect();

    assert_eq!(lines.len(), 4);
    assert_eq!(
        lines[0],
        "改造区域,材料名称,铺设面积_平方米,单价_元每平方米,小计_元"
    );
    for line in &lines {
        assert_eq!(line.split(',').count(), 5);
    }
    assert!(lines[1].starts_with("北侧吸声墙,五十毫米离心玻璃棉吸声板,100.00,280.00,28000.00"));
    assert!(lines[2].starts_with("吊顶吸声区,微穿孔木质吸声护墙板,50.00,460.00,23000.00"));
    assert_eq!(lines[3], "合计,共2项改造,150.00,-,51000.00");
    Ok(())
}

#[test]
fn fnv1a_64_roundtrip_and_tamper() -> Result<(), RetrofitError> {
    assert_eq!(ROOM_RETROFIT_SCHEMA_KEY, "room_acoustic_retrofit_model_v1");
    assert_eq!(fnv1a_64(b""), 0xcbf2_9ce4_8422_2325);

    let mut model = sample_model(
        AcousticStandardTemplate::AnsiS1260Classroom,
        ReverberationFormula::ArauPuchades,
    );
    model.upsert_patch(SurfaceTreatmentPatch {
        patch_id: 1,
        surface_label_zh: "天花吸声板".to_string(),
        material_id: "mat_mineral_wool_50".to_string(),
        area_m2: 40.0,
        replaced_alpha_6band: [0.05; RETROFIT_OCTAVE_COUNT],
    })?;

    let digest = model.recompute_checksum()?;
    assert_ne!(digest, 0);
    model.verify_checksum()?;

    let json = model.export_extra_field_json()?;
    let decoded = RoomAcousticRetrofitModel::import_extra_field_json(&json)?;
    assert_eq!(decoded, model);

    let tampered = json.replace("星海音乐厅声学改造一期", "星海音乐厅声学改造二期");
    assert!(matches!(
        RoomAcousticRetrofitModel::import_extra_field_json(&tampered),
        Err(RetrofitError::ChecksumMismatch { .. })
    ));
    Ok(())
}

#[test]
fn source_hygiene_guard() -> Result<(), String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("room_acoustic_retrofit_model");
    let entries = fs::read_dir(&dir).map_err(|err| err.to_string())?;

    let double_slash = ["/", "/"].concat();
    let block_open = ["/", "*"].concat();
    let block_close = ["*", "/"].concat();
    let kw_u = ["un", "safe"].concat();
    let kw_e = ["ex", "tern"].concat();
    let kw_t = ["trans", "mute"].concat();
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
        kw_t,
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
