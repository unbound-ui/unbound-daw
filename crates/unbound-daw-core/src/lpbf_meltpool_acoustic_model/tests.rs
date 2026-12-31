use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::lpbf_meltpool_acoustic_model::{
    AcousticChannelCalibration, LPBF_MELTPOOL_EXTRA_FIELD_KEY, LpbfAlloyKind,
    LpbfMeltPoolAcousticModel, LpbfModelError, MAX_SCAN_TRACKS_PER_LAYER,
    MeltPoolAcousticTelemetry, MeltPoolRegime, RecoaterContactSeverity, classify_melt_pool_regime,
    compute_volumetric_energy_density, default_process_window, fnv1a_64,
};

fn build_sample_model() -> LpbfMeltPoolAcousticModel {
    let mut model = LpbfMeltPoolAcousticModel {
        schema_version: 1,
        build_job_id: "LPBF-2026-A01".to_string(),
        machine_serial: "SLM-500-017".to_string(),
        process_window: default_process_window(LpbfAlloyKind::Ti6Al4V),
        calibration: AcousticChannelCalibration {
            airborne_mic_sensitivity_mv_per_pa: 12.5,
            substrate_ae_gain_db: 40.0,
            sample_rate_hz: 192_000,
            argon_flow_velocity_m_per_sec: 2.8,
        },
        active_layer_index: 12,
        recent_tracks: BTreeMap::new(),
        model_digest_fnv1a64: 0,
    };
    model.recompute_digest();
    model
}

fn build_sample_telemetry(track_index: u16) -> MeltPoolAcousticTelemetry {
    MeltPoolAcousticTelemetry {
        layer_index: 12,
        track_index,
        airborne_ultrasound_db: 74.2,
        substrate_ae_rms_mv: 5.4,
        keyhole_band_ratio: 0.38,
        spatter_burst_rate_hz: 45.0,
        recoater_impact_peak_g: 0.3,
        estimated_regime: MeltPoolRegime::TransitionOptimal,
        recoater_severity: RecoaterContactSeverity::Clear,
        porosity_probability: 0.04,
    }
}

#[test]
fn ved_and_regime_classification_accuracy() -> Result<(), LpbfModelError> {
    let ved = compute_volumetric_energy_density(280.0, 1200.0, 0.12, 0.03)?;
    let expected_ved = 280.0_f64 / (1200.0_f64 * 0.12_f64 * 0.03_f64);
    assert!((f64::from(ved) - expected_ved).abs() < 1e-4);

    let window = default_process_window(LpbfAlloyKind::Ti6Al4V);

    let conduction = classify_melt_pool_regime(&window, 0.22, 20.0, 3.0)?;
    assert_eq!(conduction, MeltPoolRegime::ConductionNominal);

    let transition = classify_melt_pool_regime(&window, 0.42, 35.0, 5.5)?;
    assert_eq!(transition, MeltPoolRegime::TransitionOptimal);

    let keyhole = classify_melt_pool_regime(&window, 0.72, 95.0, 14.0)?;
    assert_eq!(keyhole, MeltPoolRegime::KeyholePorosityRisk);

    let lof = classify_melt_pool_regime(&window, 0.08, 10.0, 0.8)?;
    assert_eq!(lof, MeltPoolRegime::LackOfFusionRisk);

    let mut high_ved_window = window.clone();
    high_ved_window.laser_power_watts = 420.0;
    let keyhole_by_ved = classify_melt_pool_regime(&high_ved_window, 0.30, 30.0, 4.0)?;
    assert_eq!(keyhole_by_ved, MeltPoolRegime::KeyholePorosityRisk);

    let mut low_ved_window = window.clone();
    low_ved_window.laser_power_watts = 140.0;
    let lof_by_ved = classify_melt_pool_regime(&low_ved_window, 0.30, 30.0, 4.0)?;
    assert_eq!(lof_by_ved, MeltPoolRegime::LackOfFusionRisk);

    let balling = classify_melt_pool_regime(&window, 0.40, 850.0, 9.0)?;
    assert_eq!(balling, MeltPoolRegime::BallingInstability);

    Ok(())
}

#[test]
fn extra_fields_roundtrip_and_fnv1a64_stability() -> Result<(), LpbfModelError> {
    assert_eq!(
        LPBF_MELTPOOL_EXTRA_FIELD_KEY,
        "lpbf_meltpool_acoustic_model_v1"
    );

    let hash_a = fnv1a_64(b"lpbf-meltpool-acoustic-model-v1");
    let hash_b = fnv1a_64(b"lpbf-meltpool-acoustic-model-v1");
    assert_eq!(hash_a, hash_b);
    assert_ne!(hash_a, fnv1a_64(b"lpbf-meltpool-acoustic-model-v2"));

    let mut model = build_sample_model();
    model.upsert_track(build_sample_telemetry(0))?;
    model.upsert_track(build_sample_telemetry(1))?;
    let initial_digest = model.model_digest_fnv1a64;
    assert_eq!(model.recompute_digest(), initial_digest);
    model.verify_digest()?;

    let mut extra_fields: BTreeMap<String, serde_json::Value> = BTreeMap::new();
    assert_eq!(
        LpbfMeltPoolAcousticModel::load_from_extra_fields(&extra_fields)?,
        None
    );

    model.save_to_extra_fields(&mut extra_fields)?;
    assert!(extra_fields.contains_key(LPBF_MELTPOOL_EXTRA_FIELD_KEY));

    let loaded = LpbfMeltPoolAcousticModel::load_from_extra_fields(&extra_fields)?;
    assert_eq!(loaded, Some(model.clone()));

    let mut tampered = model.clone();
    tampered.active_layer_index = tampered.active_layer_index.wrapping_add(1);
    assert_eq!(
        tampered.verify_digest(),
        Err(LpbfModelError::DigestMismatch)
    );

    let mut tampered_fields = extra_fields.clone();
    if let Some(serde_json::Value::Object(map)) =
        tampered_fields.get_mut(LPBF_MELTPOOL_EXTRA_FIELD_KEY)
    {
        map.insert(
            "active_layer_index".to_string(),
            serde_json::Value::from(13),
        );
    }
    assert_eq!(
        LpbfMeltPoolAcousticModel::load_from_extra_fields(&tampered_fields),
        Err(LpbfModelError::DigestMismatch)
    );

    Ok(())
}

#[test]
fn boundary_and_nan_rejection() -> Result<(), LpbfModelError> {
    assert_eq!(
        compute_volumetric_energy_density(0.0, 1200.0, 0.12, 0.03),
        Err(LpbfModelError::InvalidProcessParameter)
    );
    assert_eq!(
        compute_volumetric_energy_density(-280.0, 1200.0, 0.12, 0.03),
        Err(LpbfModelError::InvalidProcessParameter)
    );
    assert_eq!(
        compute_volumetric_energy_density(f32::NAN, 1200.0, 0.12, 0.03),
        Err(LpbfModelError::InvalidProcessParameter)
    );
    assert_eq!(
        compute_volumetric_energy_density(280.0, f32::INFINITY, 0.12, 0.03),
        Err(LpbfModelError::InvalidProcessParameter)
    );
    assert_eq!(
        compute_volumetric_energy_density(280.0, 1200.0, 0.0, 0.03),
        Err(LpbfModelError::InvalidProcessParameter)
    );
    assert_eq!(
        compute_volumetric_energy_density(280.0, 1200.0, 0.12, -0.03),
        Err(LpbfModelError::InvalidProcessParameter)
    );

    let mut bad_bounds = build_sample_model();
    bad_bounds.process_window.lof_ved_lower_j_per_mm3 = 70.0;
    bad_bounds.process_window.nominal_ved_j_per_mm3 = 64.8;
    assert_eq!(bad_bounds.validate(), Err(LpbfModelError::InvalidVedBounds));

    let mut low_sr = build_sample_model();
    low_sr.calibration.sample_rate_hz = 48_000;
    assert_eq!(
        low_sr.validate(),
        Err(LpbfModelError::UnsupportedSampleRate)
    );

    let mut model = build_sample_model();
    for idx in 0..MAX_SCAN_TRACKS_PER_LAYER {
        model.upsert_track(build_sample_telemetry(idx as u16))?;
    }
    assert_eq!(model.recent_tracks.len(), MAX_SCAN_TRACKS_PER_LAYER);

    assert_eq!(
        model.upsert_track(build_sample_telemetry(MAX_SCAN_TRACKS_PER_LAYER as u16)),
        Err(LpbfModelError::TrackCapacityExceeded)
    );

    model.upsert_track(build_sample_telemetry(0))?;
    assert_eq!(model.recent_tracks.len(), MAX_SCAN_TRACKS_PER_LAYER);

    let mut nan_telemetry = build_sample_telemetry(0);
    nan_telemetry.keyhole_band_ratio = f32::NAN;
    assert_eq!(
        model.upsert_track(nan_telemetry),
        Err(LpbfModelError::InvalidProcessParameter)
    );

    Ok(())
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("lpbf_meltpool_acoustic_model");
    let files = [
        "mod.rs",
        "alloy.rs",
        "regime.rs",
        "persistence.rs",
        "tests.rs",
    ];

    let slash_slash = ["/", "/"].concat();
    let slash_star = ["/", "*"].concat();
    let banned_mem = ["un", "safe"].concat();
    let banned_ffi = ["ex", "tern"].concat();
    let banned_transmute = ["trans", "mute"].concat();
    let banned_map = ["Hash", "Map"].concat();
    let banned_set = ["Hash", "Set"].concat();
    let banned_uw = [".un", "wrap("].concat();
    let banned_ex = [".ex", "pect("].concat();
    let banned_pn = ["pan", "ic!"].concat();
    let banned_td = ["to", "do!"].concat();
    let banned_ui = ["unimple", "mented!"].concat();
    let banned_kw_patterns = [
        ["let ", "gen", " "].concat(),
        ["let ", "gen", ":"].concat(),
        ["let ", "gen", "="].concat(),
        ["fn ", "gen", "("].concat(),
        ["mod ", "gen", ";"].concat(),
        ["pub ", "gen", ":"].concat(),
    ];

    for file_name in files {
        let full_path = dir.join(file_name);
        let read_res = fs::read_to_string(&full_path);
        assert!(read_res.is_ok(), "读取源码失败: {file_name}");
        let Ok(content) = read_res else {
            return;
        };
        assert!(
            !content.contains(&slash_slash),
            "检测到单行注释: {file_name}"
        );
        assert!(!content.contains(&slash_star), "检测到块注释: {file_name}");
        assert!(
            !content.contains(&banned_mem),
            "检测到违禁关键词: {file_name}"
        );
        assert!(
            !content.contains(&banned_ffi),
            "检测到违禁关键词: {file_name}"
        );
        assert!(
            !content.contains(&banned_transmute),
            "检测到违禁转换: {file_name}"
        );
        assert!(
            !content.contains(&banned_map),
            "检测到违禁集合: {file_name}"
        );
        assert!(
            !content.contains(&banned_set),
            "检测到违禁集合: {file_name}"
        );
        assert!(!content.contains(&banned_uw), "检测到违禁调用: {file_name}");
        assert!(!content.contains(&banned_ex), "检测到违禁调用: {file_name}");
        assert!(!content.contains(&banned_pn), "检测到违禁宏: {file_name}");
        assert!(!content.contains(&banned_td), "检测到违禁宏: {file_name}");
        assert!(!content.contains(&banned_ui), "检测到违禁宏: {file_name}");
        for pattern in &banned_kw_patterns {
            assert!(
                !content.contains(pattern),
                "检测到保留字标识符: {file_name}"
            );
        }
    }
}
