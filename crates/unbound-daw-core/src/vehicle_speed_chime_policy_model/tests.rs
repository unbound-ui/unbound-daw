use std::fs;
use std::path::Path;

use super::types::{
    AdasAlertPriority, ChimeDirectionSector, MAX_ADAS_CHIME_RULES, MAX_SPEED_CURVE_POINTS,
    RoadSurfaceProfile, SpeedCompensationNode, VEHICLE_SPEED_CHIME_POLICY_EXTRA_KEY,
    VehiclePolicyError, VehicleSpeedChimePolicyModel,
};

#[test]
fn default_policy_validates_and_matches_node_points() {
    let policy = VehicleSpeedChimePolicyModel::default_highway_safety_policy();
    assert_eq!(policy.validate(), Ok(()));

    let at_0 = policy.evaluate_sdvc_at_speed(0.0, RoadSurfaceProfile::SmoothAsphalt);
    assert!((at_0.low_band_boost_db - 0.0).abs() <= 1e-6);
    assert!((at_0.mid_band_boost_db - 0.0).abs() <= 1e-6);
    assert!((at_0.high_band_boost_db - 0.0).abs() <= 1e-6);
    assert!((at_0.master_trim_db - 0.0).abs() <= 1e-6);

    let at_60 = policy.evaluate_sdvc_at_speed(60.0, RoadSurfaceProfile::SmoothAsphalt);
    assert!((at_60.low_band_boost_db - 2.8).abs() <= 1e-6);
    assert!((at_60.mid_band_boost_db - 1.6).abs() <= 1e-6);
    assert!((at_60.high_band_boost_db - 0.9).abs() <= 1e-6);
    assert!((at_60.master_trim_db - 0.6).abs() <= 1e-6);

    let at_90 = policy.evaluate_sdvc_at_speed(90.0, RoadSurfaceProfile::SmoothAsphalt);
    assert!((at_90.low_band_boost_db - 4.4).abs() <= 1e-6);
    assert!((at_90.mid_band_boost_db - 2.7).abs() <= 1e-6);
    assert!((at_90.high_band_boost_db - 1.65).abs() <= 1e-6);
    assert!((at_90.master_trim_db - 1.0).abs() <= 1e-6);

    let at_120 = policy.evaluate_sdvc_at_speed(120.0, RoadSurfaceProfile::SmoothAsphalt);
    assert!((at_120.low_band_boost_db - 6.0).abs() <= 1e-6);
    assert!((at_120.mid_band_boost_db - 3.8).abs() <= 1e-6);
    assert!((at_120.high_band_boost_db - 2.4).abs() <= 1e-6);
    assert!((at_120.master_trim_db - 1.4).abs() <= 1e-6);
}

#[test]
fn surface_offsets_are_monotonic_and_respect_max_boost_cap() {
    let policy = VehicleSpeedChimePolicyModel::default_highway_safety_policy();
    let smooth_60 = policy.evaluate_sdvc_at_speed(60.0, RoadSurfaceProfile::SmoothAsphalt);
    let coarse_60 = policy.evaluate_sdvc_at_speed(60.0, RoadSurfaceProfile::CoarseChipSeal);
    let wet_60 = policy.evaluate_sdvc_at_speed(60.0, RoadSurfaceProfile::WetHighway);
    let cobble_60 = policy.evaluate_sdvc_at_speed(60.0, RoadSurfaceProfile::Cobblestone);

    assert!(smooth_60.low_band_boost_db < coarse_60.low_band_boost_db);
    assert!(coarse_60.low_band_boost_db < wet_60.low_band_boost_db);
    assert!(wet_60.low_band_boost_db < cobble_60.low_band_boost_db);
    assert!(smooth_60.estimated_cabin_noise_dba < coarse_60.estimated_cabin_noise_dba);
    assert!(coarse_60.estimated_cabin_noise_dba < wet_60.estimated_cabin_noise_dba);
    assert!(wet_60.estimated_cabin_noise_dba < cobble_60.estimated_cabin_noise_dba);

    let smooth_120 = policy.evaluate_sdvc_at_speed(120.0, RoadSurfaceProfile::SmoothAsphalt);
    let coarse_120 = policy.evaluate_sdvc_at_speed(120.0, RoadSurfaceProfile::CoarseChipSeal);
    let wet_120 = policy.evaluate_sdvc_at_speed(120.0, RoadSurfaceProfile::WetHighway);
    let cobble_120 = policy.evaluate_sdvc_at_speed(120.0, RoadSurfaceProfile::Cobblestone);

    assert!(
        smooth_120.low_band_boost_db + smooth_120.master_trim_db
            < coarse_120.low_band_boost_db + coarse_120.master_trim_db
    );
    assert!(
        coarse_120.low_band_boost_db + coarse_120.master_trim_db
            < wet_120.low_band_boost_db + wet_120.master_trim_db
    );
    assert!(
        wet_120.low_band_boost_db + wet_120.master_trim_db
            < cobble_120.low_band_boost_db + cobble_120.master_trim_db
    );

    for sample in [
        smooth_60, coarse_60, wet_60, cobble_60, smooth_120, coarse_120, wet_120, cobble_120,
    ] {
        assert!(
            sample.low_band_boost_db + sample.master_trim_db <= policy.max_total_boost_db + 1e-9
        );
        assert!(
            sample.mid_band_boost_db + sample.master_trim_db <= policy.max_total_boost_db + 1e-9
        );
        assert!(
            sample.high_band_boost_db + sample.master_trim_db <= policy.max_total_boost_db + 1e-9
        );
    }

    let clamped_low = policy.evaluate_sdvc_at_speed(-25.0, RoadSurfaceProfile::SmoothAsphalt);
    assert_eq!(clamped_low.speed_kmh, 0.0);
    let clamped_high = policy.evaluate_sdvc_at_speed(400.0, RoadSurfaceProfile::Cobblestone);
    assert_eq!(clamped_high.speed_kmh, 260.0);
    assert!(
        clamped_high.low_band_boost_db + clamped_high.master_trim_db
            <= policy.max_total_boost_db + 1e-9
    );
}

#[test]
fn arbitration_preempts_lower_priorities_deterministically() {
    let mut policy = VehicleSpeedChimePolicyModel::default_highway_safety_policy();
    if let Some(disabled) = policy.chime_rules.get_mut("cabin_info") {
        disabled.enabled = false;
    }

    let triggered = vec![
        "nav_turn".to_string(),
        "ldw_right".to_string(),
        "cabin_info".to_string(),
        "fcw_critical".to_string(),
        "bsw_left".to_string(),
        "nav_turn".to_string(),
        "unknown_rule".to_string(),
    ];

    let decision = policy.arbitrate_active_chimes(&triggered);
    assert_eq!(decision.winning_rule_id.as_deref(), Some("fcw_critical"));
    assert_eq!(
        decision.effective_priority,
        Some(AdasAlertPriority::CriticalCollision)
    );
    assert_eq!(decision.direction, Some(ChimeDirectionSector::FrontCenter));
    assert!((decision.target_music_duck_db - (-24.0)).abs() <= 1e-6);
    assert!((decision.chime_level_db_fs - (-3.0)).abs() <= 1e-6);
    assert_eq!(
        decision.preempted_rule_ids,
        vec![
            "bsw_left".to_string(),
            "ldw_right".to_string(),
            "nav_turn".to_string()
        ]
    );

    let tie = policy.arbitrate_active_chimes(&["ldw_right".to_string(), "ldw_left".to_string()]);
    assert_eq!(tie.winning_rule_id.as_deref(), Some("ldw_left"));
    assert_eq!(tie.preempted_rule_ids, vec!["ldw_right".to_string()]);

    let empty = policy.arbitrate_active_chimes(&["cabin_info".to_string()]);
    assert_eq!(empty.winning_rule_id, None);
    assert_eq!(empty.effective_priority, None);
    assert_eq!(empty.direction, None);
    assert_eq!(empty.target_music_duck_db, 0.0);
    assert!(empty.preempted_rule_ids.is_empty());
}

#[test]
fn validation_rejects_invalid_speed_nodes_and_chime_rules() {
    let mut few_nodes = VehicleSpeedChimePolicyModel::default_highway_safety_policy();
    few_nodes.speed_nodes.truncate(1);
    assert_eq!(
        few_nodes.validate(),
        Err(VehiclePolicyError::InvalidSpeedNodeCount)
    );

    let mut too_many_nodes = VehicleSpeedChimePolicyModel::default_highway_safety_policy();
    too_many_nodes.speed_nodes = (0..=MAX_SPEED_CURVE_POINTS)
        .map(|i| SpeedCompensationNode {
            speed_kmh: i as f64 * 10.0,
            low_band_boost_db: 0.0,
            mid_band_boost_db: 0.0,
            high_band_boost_db: 0.0,
            master_trim_db: 0.0,
        })
        .collect();
    assert_eq!(
        too_many_nodes.validate(),
        Err(VehiclePolicyError::InvalidSpeedNodeCount)
    );

    let mut non_monotonic = VehicleSpeedChimePolicyModel::default_highway_safety_policy();
    non_monotonic.speed_nodes[2].speed_kmh = 20.0;
    assert_eq!(
        non_monotonic.validate(),
        Err(VehiclePolicyError::NonMonotonicSpeedNodes)
    );

    let mut bad_gain = VehicleSpeedChimePolicyModel::default_highway_safety_policy();
    bad_gain.speed_nodes[1].low_band_boost_db = 40.0;
    assert_eq!(
        bad_gain.validate(),
        Err(VehiclePolicyError::GainOutOfBounds)
    );

    let mut bad_duck = VehicleSpeedChimePolicyModel::default_highway_safety_policy();
    if let Some(rule) = bad_duck.chime_rules.get_mut("nav_turn") {
        rule.music_duck_db = 3.0;
    }
    assert!(matches!(
        bad_duck.validate(),
        Err(VehiclePolicyError::InvalidChimeRule { rule_id, .. }) if rule_id == "nav_turn"
    ));

    let mut too_many_rules = VehicleSpeedChimePolicyModel::default_highway_safety_policy();
    if let Some(template) = too_many_rules.chime_rules.values().next().cloned() {
        too_many_rules.chime_rules.clear();
        for idx in 0..=MAX_ADAS_CHIME_RULES {
            let mut rule = template.clone();
            rule.rule_id = format!("rule_{idx:02}");
            too_many_rules
                .chime_rules
                .insert(rule.rule_id.clone(), rule);
        }
    }
    assert_eq!(
        too_many_rules.validate(),
        Err(VehiclePolicyError::ChimeRuleCapacityExceeded)
    );
}

#[test]
fn extra_field_json_roundtrip_and_report_headers() -> Result<(), VehiclePolicyError> {
    assert_eq!(
        VEHICLE_SPEED_CHIME_POLICY_EXTRA_KEY,
        "vehicle_speed_chime_policy_model_v1"
    );
    let policy = VehicleSpeedChimePolicyModel::default_highway_safety_policy();
    let json = policy.to_extra_field_json()?;
    let restored = VehicleSpeedChimePolicyModel::from_extra_field_json(&json)?;
    assert_eq!(policy, restored);

    let json_second = restored.to_extra_field_json()?;
    assert_eq!(
        serde_json::to_string(&json).ok(),
        serde_json::to_string(&json_second).ok()
    );

    let mut wrong_version = json;
    if let Some(obj) = wrong_version.as_object_mut() {
        obj.insert("schema_version".to_string(), serde_json::Value::from(99));
    }
    assert!(matches!(
        VehicleSpeedChimePolicyModel::from_extra_field_json(&wrong_version),
        Err(VehiclePolicyError::DeserializationFailed(_))
    ));

    let report = policy.format_calibration_report();
    assert!(report.contains("车速(km/h)"));
    assert!(report.contains("低频补偿(dB)"));
    assert!(report.contains("规则标识"));
    assert!(report.contains("闪避衰减(dB)"));
    Ok(())
}

#[test]
fn source_hygiene_guard() -> Result<(), String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("vehicle_speed_chime_policy_model");
    let entries = fs::read_dir(&dir).map_err(|err| format!("读取模块目录失败：{err}"))?;

    let forbidden_tokens = [
        concat!("/", "/"),
        concat!("/", "*"),
        concat!("*", "/"),
        concat!("un", "safe"),
        concat!("ex", "tern"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("un", "wrap("),
        concat!("ex", "pect("),
        concat!("pan", "ic!("),
        concat!("to", "do!("),
        concat!("unimple", "mented!("),
    ];

    let mut scanned = 0usize;
    for entry in entries {
        let entry = entry.map_err(|err| format!("遍历目录项失败：{err}"))?;
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
            continue;
        }
        scanned += 1;
        let content = fs::read_to_string(&path)
            .map_err(|err| format!("读取源码文件失败 {}: {err}", path.display()))?;
        for token in forbidden_tokens {
            if content.contains(token) {
                return Err(format!("文件 {} 包含违禁词法片段：{token}", path.display()));
            }
        }
        for word in content.split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_')) {
            if word == concat!("g", "en") {
                return Err(format!(
                    "文件 {} 使用了 Rust 2024 保留关键字标识符",
                    path.display()
                ));
            }
        }
    }

    assert!(scanned >= 5);
    Ok(())
}
