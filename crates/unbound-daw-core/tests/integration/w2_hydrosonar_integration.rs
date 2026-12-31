use unbound_daw_core::NonEmptyString;
use unbound_daw_core::hydro_sonar_array_model::{
    HYDRO_ARRAY_MODEL_EXTRA_KEY, HYDRO_ARRAY_SCHEMA_VERSION, HydroArrayModelError,
    HydroSonarArrayModel, compute_beam_steering_delays,
};
use unbound_daw_core::model::Project;
use unbound_daw_core::ocean_acoustic_propagation_model::{
    OCEAN_PROPAGATION_EXTRA_KEY, OCEAN_PROPAGATION_SCHEMA_VERSION, OceanAcousticPropagationModel,
    OceanEnvironmentSpec, OceanPropagationError, SonarTargetObservation, SpreadingLaw,
    TRACK_CSV_HEADER, TargetMotionKind, evaluate_targets, export_tracks_csv,
    mackenzie_sound_speed_m_s,
};
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

#[test]
fn hydrosonar_w1_w2_pipeline_persistence_and_tamper_guard() {
    let env = OceanEnvironmentSpec {
        temperature_c: 15.0,
        salinity_psu: 35.0,
        depth_m: 120.0,
        spreading_law: SpreadingLaw::Practical,
    };
    let sound_speed_res =
        mackenzie_sound_speed_m_s(env.temperature_c, env.salinity_psu, env.depth_m);
    assert!(sound_speed_res.is_ok());
    let sound_speed_m_s = sound_speed_res.unwrap_or(1500.0);
    assert!((1450.0..=1550.0).contains(&sound_speed_m_s));

    let mut array = HydroSonarArrayModel::default_linear_8ch();
    array.nominal_sound_speed_m_s = sound_speed_m_s;
    assert!(array.recompute_checksum().is_ok());

    let steering_res = compute_beam_steering_delays(&array, 30.0, 0.0);
    assert!(steering_res.is_ok());
    let steering = match steering_res {
        Ok(table) => table,
        Err(_) => return,
    };
    assert_eq!(steering.element_delays.len(), 8);
    assert!(steering.estimated_di_db > 0.0);

    let mut prop = match OceanAcousticPropagationModel::new("南海深水监听任务", env) {
        Ok(model) => model,
        Err(_) => return,
    };
    prop.observations.insert(
        "TGT-01".to_string(),
        SonarTargetObservation {
            target_id: "TGT-01".to_string(),
            target_name: "近岸货轮一号".to_string(),
            bearing_deg: 30.0,
            range_m: 1800.0,
            source_level_db: 145.0,
            noise_level_db: 68.0,
            array_di_db: steering.estimated_di_db,
            detection_threshold_db: 10.0,
            rest_freq_hz: 120.0,
            observed_freq_hz: 120.6,
        },
    );
    assert!(prop.recompute_checksum().is_ok());

    let evals_res = evaluate_targets(&prop);
    assert!(evals_res.is_ok());
    let evals = evals_res.unwrap_or_default();
    assert_eq!(evals.len(), 1);
    assert_eq!(evals[0].motion_kind, TargetMotionKind::Closing);
    assert!(evals[0].detected);
    assert!(evals[0].transmission_loss_db > 0.0);

    let csv_res = export_tracks_csv(&prop, &evals);
    assert!(csv_res.is_ok());
    let csv = csv_res.unwrap_or_default();
    assert!(csv.starts_with(TRACK_CSV_HEADER));
    assert!(csv.contains("TGT-01"));

    let array_json_res = array.to_extra_field_json();
    assert!(array_json_res.is_ok());
    let array_json = array_json_res.unwrap_or_default();

    let prop_json_res = prop.to_extra_field_json();
    assert!(prop_json_res.is_ok());
    let prop_json = prop_json_res.unwrap_or_default();

    let project_name = match NonEmptyString::new("HydroSonarWave2".to_string()) {
        Ok(name) => name,
        Err(_) => return,
    };
    let bpm = match BpmMilli::new(120_000) {
        Ok(val) => val,
        Err(_) => return,
    };
    let sig = match TimeSignature::new(4, BeatUnit::Quarter) {
        Ok(val) => val,
        Err(_) => return,
    };
    let mut project = Project::new(project_name, Timebase::new(bpm, sig));
    project.extra_fields.insert(
        HYDRO_ARRAY_MODEL_EXTRA_KEY.to_string(),
        serde_json::Value::String(array_json.clone()),
    );
    project.extra_fields.insert(
        OCEAN_PROPAGATION_EXTRA_KEY.to_string(),
        serde_json::Value::String(prop_json.clone()),
    );
    assert!(
        project
            .extra_fields
            .contains_key(HYDRO_ARRAY_MODEL_EXTRA_KEY)
    );
    assert!(
        project
            .extra_fields
            .contains_key(OCEAN_PROPAGATION_EXTRA_KEY)
    );

    let array_rt = HydroSonarArrayModel::from_extra_field_json(&array_json);
    assert!(array_rt.is_ok());
    if let Ok(decoded) = array_rt {
        assert_eq!(decoded.schema_version, HYDRO_ARRAY_SCHEMA_VERSION);
        assert_eq!(decoded.checksum_fnv1a_64, array.checksum_fnv1a_64);
    }

    let prop_rt = OceanAcousticPropagationModel::from_extra_field_json(&prop_json);
    assert!(prop_rt.is_ok());
    if let Ok(decoded) = prop_rt {
        assert_eq!(decoded.schema_version, OCEAN_PROPAGATION_SCHEMA_VERSION);
        assert_eq!(decoded.checksum_fnv1a_64, prop.checksum_fnv1a_64);
    }

    let mut tampered_array = array;
    tampered_array.array_name = "被篡改的阵列表记".to_string();
    assert!(matches!(
        tampered_array.verify_checksum(),
        Err(HydroArrayModelError::ChecksumMismatch { .. })
    ));

    let mut tampered_prop = prop;
    tampered_prop.mission_name = "被篡改的监测任务".to_string();
    assert!(matches!(
        tampered_prop.verify_checksum(),
        Err(OceanPropagationError::ChecksumMismatch { .. })
    ));
}
