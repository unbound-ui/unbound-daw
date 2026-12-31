use std::fs;
use std::path::Path;

use crate::NonEmptyString;
use crate::model::Project;
use crate::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

use super::{
    EquipmentCategory, GridNominalFreq, MAX_PD_SENSORS, PD_PRPD_EXTRA_FIELD_KEY,
    PD_PRPD_SCHEMA_VERSION, PRPD_CHARGE_BINS, PRPD_PHASE_BINS, PdChannelKind, PdDefectKind,
    PdMeasurementSession, PdModelError, SensorPlacement, fnv1a_64,
};

fn build_empty_project() -> Result<Project, Box<dyn std::error::Error>> {
    let name = NonEmptyString::new("测试变电站工程")?;
    let bpm = BpmMilli::new(120_000)?;
    let sig = TimeSignature::new(4, BeatUnit::Quarter)?;
    Ok(Project::new(name, Timebase::new(bpm, sig)))
}

#[test]
fn default_session_valid_and_deterministic() {
    let first = PdMeasurementSession::default_transformer_session();
    let second = PdMeasurementSession::default_transformer_session();
    assert_eq!(first, second);
    assert_eq!(first.schema_version, PD_PRPD_SCHEMA_VERSION);
    assert_eq!(
        first.equipment_category,
        EquipmentCategory::OilImmersedTransformer
    );
    assert_eq!(first.nominal_freq, GridNominalFreq::Hz50);
    assert_eq!(
        first.phase_charge_histogram.len(),
        PRPD_PHASE_BINS * PRPD_CHARGE_BINS
    );
    assert!(first.validate().is_ok());

    assert_eq!(PdMeasurementSession::prpd_cell_index(0, 0), Some(0));
    assert_eq!(
        PdMeasurementSession::prpd_cell_index(PRPD_PHASE_BINS - 1, PRPD_CHARGE_BINS - 1),
        Some(PRPD_PHASE_BINS * PRPD_CHARGE_BINS - 1)
    );
    assert_eq!(
        PdMeasurementSession::prpd_cell_index(PRPD_PHASE_BINS, 0),
        None
    );
    assert_eq!(
        PdMeasurementSession::prpd_cell_index(0, PRPD_CHARGE_BINS),
        None
    );
    let _defect_order = [
        PdDefectKind::InternalVoid,
        PdDefectKind::SurfaceCreeping,
        PdDefectKind::CoronaTip,
        PdDefectKind::FloatingPotential,
        PdDefectKind::FreeMetallicParticle,
    ];
}

#[test]
fn sanitize_clamps_nan_inf_and_invalid_ranges() {
    let mut session = PdMeasurementSession::default_transformer_session();
    session.schema_version = 99;
    session.rated_voltage_kv = f32::NAN;
    session.ambient_temp_c = f32::INFINITY;
    session.humidity_pct = 250.0;
    session.background_noise_pc = -5.0;
    session.calibration_reference_pc = f32::NEG_INFINITY;
    session.peak_apparent_charge_pc = f32::NAN;
    session.average_discharge_rate_pps = -10.0;
    session.sensors[0].pos_m = [f32::NAN, 5000.0, -5000.0];
    session.sensors[0].propagation_speed_m_s = -1.0;
    session.sensors[0].calibration_pc_per_mv = f32::INFINITY;
    session.sensors[0].cable_delay_ns = f32::NAN;
    session.phase_charge_histogram.truncate(12);

    assert_eq!(
        session.validate(),
        Err(PdModelError::UnsupportedSchemaVersion(99))
    );

    session.sanitize();
    assert!(session.validate().is_ok());
    assert_eq!(session.schema_version, PD_PRPD_SCHEMA_VERSION);
    assert!(session.rated_voltage_kv.is_finite());
    assert!(session.ambient_temp_c.is_finite());
    assert!((0.0..=100.0).contains(&session.humidity_pct));
    assert!(session.background_noise_pc >= 0.0);
    assert!(session.calibration_reference_pc >= 1.0);
    assert_eq!(
        session.phase_charge_histogram.len(),
        PRPD_PHASE_BINS * PRPD_CHARGE_BINS
    );
    assert!(session.sensors[0].pos_m.iter().all(|v| v.is_finite()));
    assert!(session.sensors[0].propagation_speed_m_s > 0.0);
    assert!(session.sensors[0].calibration_pc_per_mv > 0.0);
    assert!(session.sensors[0].cable_delay_ns.is_finite());
}

#[test]
fn envelope_roundtrip_fnv1a_byte_exact() -> Result<(), Box<dyn std::error::Error>> {
    let mut session = PdMeasurementSession::default_transformer_session();
    if let Some(idx) = PdMeasurementSession::prpd_cell_index(12, 8) {
        session.phase_charge_histogram[idx] = 42;
    }
    session.peak_apparent_charge_pc = 320.5;
    session.average_discharge_rate_pps = 120.0;

    let env_a = session.to_envelope()?;
    let env_b = session.to_envelope()?;
    assert_eq!(env_a.payload_canonical_json, env_b.payload_canonical_json);
    assert_eq!(env_a.fnv1a_checksum, env_b.fnv1a_checksum);
    assert_eq!(
        env_a.fnv1a_checksum,
        fnv1a_64(env_a.payload_canonical_json.as_bytes())
    );

    let restored = PdMeasurementSession::from_envelope(&env_a)?;
    assert_eq!(restored, session);
    Ok(())
}

#[test]
fn tampered_checksum_returns_error() -> Result<(), Box<dyn std::error::Error>> {
    let session = PdMeasurementSession::default_transformer_session();
    let mut env = session.to_envelope()?;
    let original_checksum = env.fnv1a_checksum;
    env.payload_canonical_json = env.payload_canonical_json.replace("220.0", "500.0");
    let expected_after_tamper = fnv1a_64(env.payload_canonical_json.as_bytes());
    assert_ne!(original_checksum, expected_after_tamper);

    let err = PdMeasurementSession::from_envelope(&env);
    assert_eq!(
        err,
        Err(PdModelError::ChecksumMismatch {
            expected: original_checksum,
            actual: expected_after_tamper,
        })
    );

    let mut wrong_ver = session.to_envelope()?;
    wrong_ver.schema_version = 2;
    assert_eq!(
        PdMeasurementSession::from_envelope(&wrong_ver),
        Err(PdModelError::UnsupportedSchemaVersion(2))
    );
    Ok(())
}

#[test]
fn project_extra_fields_isolation() -> Result<(), Box<dyn std::error::Error>> {
    let mut project = build_empty_project()?;
    project.extra_fields.insert(
        String::from("other_module_key"),
        serde_json::json!({ "keep": true }),
    );

    let loaded_empty = PdMeasurementSession::load_from_project(&project);
    assert_eq!(loaded_empty, Ok(None));

    let session = PdMeasurementSession::default_transformer_session();
    assert!(session.save_to_project(&mut project).is_ok());
    assert!(project.extra_fields.contains_key(PD_PRPD_EXTRA_FIELD_KEY));
    assert_eq!(
        project.extra_fields.get("other_module_key"),
        Some(&serde_json::json!({ "keep": true }))
    );

    let loaded = PdMeasurementSession::load_from_project(&project);
    assert_eq!(loaded, Ok(Some(session.clone())));

    let json = serde_json::to_string(&project)?;
    let roundtrip_project: Project = serde_json::from_str(&json)?;
    let reloaded = PdMeasurementSession::load_from_project(&roundtrip_project);
    assert_eq!(reloaded, Ok(Some(session)));
    Ok(())
}

#[test]
fn sensor_count_and_histogram_bounds() {
    let mut empty_sensors = PdMeasurementSession::default_transformer_session();
    empty_sensors.sensors.clear();
    assert_eq!(empty_sensors.validate(), Err(PdModelError::EmptySensors));

    let mut too_many = PdMeasurementSession::default_transformer_session();
    too_many.sensors.clear();
    for idx in 0..=MAX_PD_SENSORS {
        too_many.sensors.push(SensorPlacement {
            sensor_id: idx as u16,
            channel_kind: PdChannelKind::TransientEarthVoltage,
            pos_m: [0.0, 0.0, 0.0],
            propagation_speed_m_s: 1500.0,
            calibration_pc_per_mv: 1.0,
            cable_delay_ns: 0.0,
            enabled: true,
        });
    }
    assert_eq!(
        too_many.validate(),
        Err(PdModelError::TooManySensors(MAX_PD_SENSORS + 1))
    );

    let mut bad_hist = PdMeasurementSession::default_transformer_session();
    bad_hist.phase_charge_histogram.pop();
    assert_eq!(
        bad_hist.validate(),
        Err(PdModelError::InvalidHistogramLength(
            PRPD_PHASE_BINS * PRPD_CHARGE_BINS - 1
        ))
    );

    let mut bad_cal = PdMeasurementSession::default_transformer_session();
    bad_cal.calibration_reference_pc = 0.0;
    assert_eq!(
        bad_cal.validate(),
        Err(PdModelError::InvalidCalibrationValue)
    );

    let mut nan_param = PdMeasurementSession::default_transformer_session();
    nan_param.ambient_temp_c = f32::NAN;
    assert_eq!(nan_param.validate(), Err(PdModelError::NonFiniteParameter));
}

#[test]
fn error_display_is_chinese() {
    let samples = [
        PdModelError::UnsupportedSchemaVersion(3),
        PdModelError::ChecksumMismatch {
            expected: 1,
            actual: 2,
        },
        PdModelError::InvalidJson(String::from("格式错误")),
        PdModelError::NonFiniteParameter,
        PdModelError::EmptySensors,
        PdModelError::TooManySensors(9),
        PdModelError::InvalidHistogramLength(10),
        PdModelError::InvalidCalibrationValue,
    ];
    for sample in samples {
        let text = sample.to_string();
        assert!(
            text.chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
    }
}

#[test]
fn source_hygiene_guard() -> Result<(), Box<dyn std::error::Error>> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("transformer_pd_prpd_model");
    let entries = fs::read_dir(&dir)?;

    let slash_slash = ["/", "/"].concat();
    let slash_star = ["/", "*"].concat();
    let star_slash = ["*", "/"].concat();
    let kw_u = ["un", "safe"].concat();
    let kw_e = ["ex", "tern"].concat();
    let kw_hm = ["Hash", "Map"].concat();
    let kw_hs = ["Hash", "Set"].concat();
    let kw_uw = [".un", "wrap("].concat();
    let kw_ex = [".ex", "pect("].concat();
    let kw_pn = ["pan", "ic!("].concat();
    let kw_td = ["to", "do!("].concat();
    let kw_ui = ["unimple", "mented!("].concat();
    let forbidden_prod = [
        &slash_slash,
        &slash_star,
        &star_slash,
        &kw_u,
        &kw_e,
        &kw_hm,
        &kw_hs,
        &kw_uw,
        &kw_ex,
        &kw_pn,
        &kw_td,
        &kw_ui,
    ];

    let mut checked = 0usize;
    for entry in entries {
        let entry = entry?;
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
            continue;
        }
        let content = fs::read_to_string(&path)?;
        checked += 1;
        for token in forbidden_prod {
            assert!(
                !content.contains(token.as_str()),
                "文件 {:?} 触发红线禁用词: {}",
                path,
                token
            );
        }
    }
    assert!(checked >= 5);
    Ok(())
}
