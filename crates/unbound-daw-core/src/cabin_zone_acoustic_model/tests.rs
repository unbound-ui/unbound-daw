use std::error::Error;
use std::fs;
use std::path::Path;

use super::{
    CABIN_ZONE_ACOUSTIC_MODEL_EXTRA_KEY, CABIN_ZONE_SCHEMA_VERSION, CabinSeatZoneId,
    CabinSpeakerChannelSpec, CabinSpeakerRole, CabinZoneAcousticModel, CabinZoneModelError,
    MAX_CABIN_SPEAKERS, SPEED_OF_SOUND_M_PER_S_DEFAULT,
};

#[test]
fn presets_validate_and_match_channel_counts() {
    let sedan = CabinZoneAcousticModel::preset_ev_sedan_16ch();
    assert_eq!(sedan.schema_version, CABIN_ZONE_SCHEMA_VERSION);
    assert_eq!(sedan.speakers.len(), 16);
    assert_eq!(sedan.seat_targets.len(), 4);
    assert_eq!(sedan.validate(), Ok(()));

    let suv = CabinZoneAcousticModel::preset_suv_6seat_22ch();
    assert_eq!(suv.schema_version, CABIN_ZONE_SCHEMA_VERSION);
    assert_eq!(suv.speakers.len(), 22);
    assert_eq!(suv.seat_targets.len(), 6);
    assert_eq!(suv.validate(), Ok(()));
    assert_eq!(
        CABIN_ZONE_ACOUSTIC_MODEL_EXTRA_KEY,
        "cabin_zone_acoustic_model_v1"
    );
}

#[test]
fn speed_of_sound_and_time_alignment_precision() -> Result<(), Box<dyn Error>> {
    let model = CabinZoneAcousticModel::preset_ev_sedan_16ch();
    let speed = model.speed_of_sound_m_per_s();
    assert!(
        (speed - SPEED_OF_SOUND_M_PER_S_DEFAULT).abs() <= 0.2,
        "20 C 声速误差超限: {speed}"
    );

    let mut cold = model.clone();
    cold.cabin_temp_celsius = 0.0;
    let mut hot = model.clone();
    hot.cabin_temp_celsius = 40.0;
    assert!(cold.speed_of_sound_m_per_s() < speed);
    assert!(hot.speed_of_sound_m_per_s() > speed);

    let aligned = model.compute_time_alignment(CabinSeatZoneId::Driver)?;
    assert_eq!(aligned.len(), 16);

    let mut min_delay = f64::INFINITY;
    let mut max_dist = 0.0_f64;
    for res in aligned.values() {
        assert!(res.auto_delay_ms >= 0.0);
        if res.auto_delay_ms < min_delay {
            min_delay = res.auto_delay_ms;
        }
        if res.distance_m > max_dist {
            max_dist = res.distance_m;
        }
    }
    assert!(
        min_delay <= 1e-4,
        "最远扬声器自动延时应为 0.0 ms: {min_delay}"
    );

    for (ch, res) in &aligned {
        let expected_ms = ((max_dist - res.distance_m).max(0.0) / speed) * 1000.0;
        assert!(
            (res.auto_delay_ms - expected_ms).abs() <= 1e-4,
            "通道 {ch} 延时精度超限"
        );
    }
    Ok(())
}

#[test]
fn headrest_zone_isolation_estimates_are_deterministic_and_positive() {
    let suv = CabinZoneAcousticModel::preset_suv_6seat_22ch();
    let estimates = suv.estimate_headrest_zone_isolation();
    assert!(!estimates.is_empty());
    for est in &estimates {
        assert_ne!(est.source_zone, est.leakage_zone);
        assert!(est.estimated_isolation_db.is_finite());
        assert!(est.estimated_isolation_db > 0.0);
    }

    let driver_to_rear = estimates.iter().find(|e| {
        e.source_zone == CabinSeatZoneId::Driver && e.leakage_zone == CabinSeatZoneId::ThirdRowRight
    });
    assert!(matches!(driver_to_rear, Some(e) if e.meets_target));
}

#[test]
fn extra_field_json_round_trip_is_deterministic_and_lossless() -> Result<(), Box<dyn Error>> {
    let model = CabinZoneAcousticModel::preset_suv_6seat_22ch();
    let json_a = model.to_extra_field_json()?;
    let json_b = model.to_extra_field_json()?;
    let text_a = serde_json::to_string(&json_a)?;
    let text_b = serde_json::to_string(&json_b)?;
    assert_eq!(text_a, text_b);

    let restored = CabinZoneAcousticModel::from_extra_field_json(&json_a)?;
    assert_eq!(restored, model);
    Ok(())
}

#[test]
fn validation_rejects_invalid_dimensions_temp_capacity_and_driver() {
    let base = CabinZoneAcousticModel::preset_ev_sedan_16ch();

    let mut bad_dim = base.clone();
    bad_dim.cabin_length_m = 0.0;
    assert_eq!(
        bad_dim.validate(),
        Err(CabinZoneModelError::InvalidCabinDimensions)
    );

    let mut bad_temp = base.clone();
    bad_temp.cabin_temp_celsius = 120.0;
    assert_eq!(
        bad_temp.validate(),
        Err(CabinZoneModelError::InvalidCabinTemperature)
    );

    let mut no_driver = base.clone();
    no_driver.seat_targets.remove(&CabinSeatZoneId::Driver);
    assert_eq!(
        no_driver.validate(),
        Err(CabinZoneModelError::MissingDriverSeatTarget)
    );

    let mut over_cap = base.clone();
    if let Some(template) = base.speakers.get(&0).cloned() {
        for idx in 16..=(MAX_CABIN_SPEAKERS as u8) {
            let mut spec: CabinSpeakerChannelSpec = template.clone();
            spec.channel_index = idx;
            spec.label = format!("扩展通道{idx}");
            spec.role = CabinSpeakerRole::RearDeckSurround;
            over_cap.speakers.insert(idx, spec);
        }
    }
    assert_eq!(
        over_cap.validate(),
        Err(CabinZoneModelError::SpeakerCapacityExceeded)
    );
}

#[test]
fn source_hygiene_guard() -> Result<(), Box<dyn Error>> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("cabin_zone_acoustic_model");
    let entries = fs::read_dir(&dir)?;

    let forbidden = [
        concat!("/", "/"),
        concat!("/", "*"),
        concat!("*", "/"),
        concat!("un", "safe"),
        concat!("ex", "tern"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("un", "wrap("),
        concat!("ex", "pect("),
        concat!("pa", "nic!("),
        concat!("to", "do!("),
        concat!("un", "implemented!("),
    ];

    let mut checked = 0usize;
    for entry in entries {
        let path = entry?.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        let content = fs::read_to_string(&path)?;
        checked += 1;
        for token in forbidden {
            assert!(
                !content.contains(token),
                "文件 {:?} 命中违禁片段 {token}",
                path.file_name()
            );
        }
    }
    assert!(checked >= 2, "应至少扫描 mod.rs 与 tests.rs");
    Ok(())
}
