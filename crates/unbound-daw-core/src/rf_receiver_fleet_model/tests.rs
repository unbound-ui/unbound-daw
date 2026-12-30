use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::rf_receiver_fleet_model::{
    AntennaBranch, BackupFrequencyPoolEntry, FleetAlertKind, FleetAlertSeverity,
    RF_FLEET_SCHEMA_KEY, RF_FLEET_SCHEMA_VERSION, ReceiverChannelSlot, ReceiverTelemetry,
    RfFleetError, RfReceiverFleet, compute_fleet_checksum, deploy_backup_frequency,
    deserialize_rf_receiver_fleet, evaluate_fleet_alerts, export_cue_sheet_csv,
    register_receiver_slot, serialize_rf_receiver_fleet, update_slot_telemetry,
};

fn healthy_telemetry() -> ReceiverTelemetry {
    ReceiverTelemetry {
        rssi_a_dbm: -62.0,
        rssi_b_dbm: -65.0,
        audio_peak_dbfs: -12.0,
        battery_percent: 85,
        battery_remaining_minutes: 320,
        active_antenna: AntennaBranch::BothActive,
        squelch_muted: false,
        pilot_tone_locked: true,
        rf_overload: false,
    }
}

fn make_slot(slot_id: &str, performer: &str, zone_id: &str, freq_khz: u32) -> ReceiverChannelSlot {
    ReceiverChannelSlot {
        slot_id: slot_id.to_string(),
        performer_name: performer.to_string(),
        rack_name: "主舞台机架甲".to_string(),
        zone_id: zone_id.to_string(),
        assigned_freq_khz: freq_khz,
        squelch_threshold_dbm: -85.0,
        low_battery_warn_percent: 25,
        telemetry: healthy_telemetry(),
        muted_by_operator: false,
    }
}

fn empty_fleet() -> RfReceiverFleet {
    RfReceiverFleet {
        schema_version: RF_FLEET_SCHEMA_VERSION,
        venue_name: "台北演艺中心".to_string(),
        slots: BTreeMap::new(),
        backup_pool: BTreeMap::new(),
        failover_log: Vec::new(),
        checksum_fnv1a_64: 0,
    }
}

fn contains_cjk(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
}

#[test]
fn fleet_alert_classification_and_thresholds() -> Result<(), RfFleetError> {
    let mut fleet = empty_fleet();
    fleet.backup_pool.insert(
        "SP-A1".to_string(),
        BackupFrequencyPoolEntry {
            spare_id: "SP-A1".to_string(),
            zone_id: "Z-A".to_string(),
            freq_khz: 512_500,
            deployed_to_slot: Some("CH-02".to_string()),
        },
    );

    let mut slot = make_slot("CH-01", "主唱", "Z-A", 498_000);
    slot.telemetry.rssi_a_dbm = -88.0;
    slot.telemetry.rssi_b_dbm = -89.0;
    slot.telemetry.battery_percent = 20;
    slot.telemetry.battery_remaining_minutes = 45;
    slot.telemetry.squelch_muted = true;
    slot.telemetry.rf_overload = true;
    slot.telemetry.pilot_tone_locked = false;
    register_receiver_slot(&mut fleet, slot)?;

    let alerts = evaluate_fleet_alerts(&fleet);
    assert_eq!(alerts.len(), 6);

    let rssi = alerts.iter().find(|a| a.kind == FleetAlertKind::LowRssi);
    assert!(rssi.is_some());
    if let Some(a) = rssi {
        assert_eq!(a.severity, FleetAlertSeverity::Warning);
        assert!(contains_cjk(&a.summary_zh));
    }

    let battery = alerts.iter().find(|a| a.kind == FleetAlertKind::LowBattery);
    assert!(battery.is_some());
    if let Some(a) = battery {
        assert_eq!(a.severity, FleetAlertSeverity::Warning);
        assert!(contains_cjk(&a.summary_zh));
    }

    let squelch = alerts
        .iter()
        .find(|a| a.kind == FleetAlertKind::SquelchMuteTriggered);
    assert!(squelch.is_some());
    if let Some(a) = squelch {
        assert_eq!(a.severity, FleetAlertSeverity::Critical);
        assert!(contains_cjk(&a.summary_zh));
    }

    let overload = alerts
        .iter()
        .find(|a| a.kind == FleetAlertKind::RfOverloadClip);
    assert!(overload.is_some());
    if let Some(a) = overload {
        assert_eq!(a.severity, FleetAlertSeverity::Critical);
        assert!(contains_cjk(&a.summary_zh));
    }

    let pilot = alerts
        .iter()
        .find(|a| a.kind == FleetAlertKind::PilotToneLost);
    assert!(pilot.is_some());
    if let Some(a) = pilot {
        assert_eq!(a.severity, FleetAlertSeverity::Critical);
        assert!(contains_cjk(&a.summary_zh));
    }

    let exhausted = alerts
        .iter()
        .find(|a| a.kind == FleetAlertKind::BackupSpareExhausted);
    assert!(exhausted.is_some());
    if let Some(a) = exhausted {
        assert_eq!(a.severity, FleetAlertSeverity::Warning);
        assert!(contains_cjk(&a.summary_zh));
    }

    let mut critical_telemetry = healthy_telemetry();
    critical_telemetry.rssi_a_dbm = -95.0;
    critical_telemetry.rssi_b_dbm = -96.0;
    critical_telemetry.battery_percent = 8;
    update_slot_telemetry(&mut fleet, "CH-01", critical_telemetry)?;

    let updated_alerts = evaluate_fleet_alerts(&fleet);
    assert!(
        updated_alerts.iter().any(
            |a| a.kind == FleetAlertKind::LowRssi && a.severity == FleetAlertSeverity::Critical
        )
    );
    assert!(updated_alerts.iter().any(
        |a| a.kind == FleetAlertKind::LowBattery && a.severity == FleetAlertSeverity::Critical
    ));

    Ok(())
}

#[test]
fn backup_failover_atomic_and_exhaustion_error() -> Result<(), RfFleetError> {
    let mut fleet = empty_fleet();
    register_receiver_slot(&mut fleet, make_slot("CH-01", "主唱", "Z-A", 480_000))?;
    register_receiver_slot(&mut fleet, make_slot("CH-02", "和声", "Z-A", 482_000))?;
    register_receiver_slot(&mut fleet, make_slot("CH-03", "吉他", "Z-B", 520_000))?;

    fleet.backup_pool.insert(
        "SP-01".to_string(),
        BackupFrequencyPoolEntry {
            spare_id: "SP-01".to_string(),
            zone_id: "Z-A".to_string(),
            freq_khz: 500_000,
            deployed_to_slot: None,
        },
    );
    fleet.backup_pool.insert(
        "SP-02".to_string(),
        BackupFrequencyPoolEntry {
            spare_id: "SP-02".to_string(),
            zone_id: "Z-A".to_string(),
            freq_khz: 502_000,
            deployed_to_slot: None,
        },
    );

    let first = deploy_backup_frequency(&mut fleet, "CH-01")?;
    assert_eq!(first.sequence, 1);
    assert_eq!(first.previous_freq_khz, 480_000);
    assert_eq!(first.new_freq_khz, 500_000);
    assert_eq!(first.spare_id, "SP-01");

    let second = deploy_backup_frequency(&mut fleet, "CH-02")?;
    assert_eq!(second.sequence, 2);
    assert_eq!(second.previous_freq_khz, 482_000);
    assert_eq!(second.new_freq_khz, 502_000);
    assert_eq!(second.spare_id, "SP-02");

    let log_len_before = fleet.failover_log.len();
    let checksum_before = fleet.checksum_fnv1a_64;
    let err = deploy_backup_frequency(&mut fleet, "CH-01");
    assert_eq!(
        err,
        Err(RfFleetError::NoAvailableBackupSpare {
            zone_id: "Z-A".to_string(),
            slot_id: "CH-01".to_string(),
        })
    );
    assert_eq!(fleet.failover_log.len(), log_len_before);
    assert_eq!(fleet.checksum_fnv1a_64, checksum_before);
    if let Some(slot) = fleet.slots.get("CH-01") {
        assert_eq!(slot.assigned_freq_khz, 500_000);
    }

    let missing_err = deploy_backup_frequency(&mut fleet, "CH-99");
    assert_eq!(
        missing_err,
        Err(RfFleetError::SlotNotFound {
            slot_id: "CH-99".to_string(),
        })
    );

    Ok(())
}

#[test]
fn fleet_cue_sheet_csv_deterministic_order() -> Result<(), RfFleetError> {
    assert_eq!(RF_FLEET_SCHEMA_KEY, "rf_receiver_fleet_model_v1");

    let mut fleet_a = empty_fleet();
    register_receiver_slot(&mut fleet_a, make_slot("CH-03", "贝斯", "Z-A", 495_000))?;
    register_receiver_slot(
        &mut fleet_a,
        make_slot("CH-01", "主唱,\"甲\"", "Z-A", 480_000),
    )?;
    register_receiver_slot(&mut fleet_a, make_slot("CH-02", "鼓组", "Z-A", 488_000))?;

    let mut fleet_b = empty_fleet();
    register_receiver_slot(&mut fleet_b, make_slot("CH-02", "鼓组", "Z-A", 488_000))?;
    register_receiver_slot(&mut fleet_b, make_slot("CH-03", "贝斯", "Z-A", 495_000))?;
    register_receiver_slot(
        &mut fleet_b,
        make_slot("CH-01", "主唱,\"甲\"", "Z-A", 480_000),
    )?;

    let csv_a = export_cue_sheet_csv(&fleet_a);
    let csv_b = export_cue_sheet_csv(&fleet_b);
    assert_eq!(csv_a, csv_b);

    let lines: Vec<&str> = csv_a.lines().collect();
    assert_eq!(lines.len(), 4);
    assert!(lines[1].starts_with("CH-01,\"主唱,\"\"甲\"\"\""));
    assert!(lines[2].starts_with("CH-02,"));
    assert!(lines[3].starts_with("CH-03,"));

    let json_a = serialize_rf_receiver_fleet(&fleet_a)?;
    let json_b = serialize_rf_receiver_fleet(&fleet_b)?;
    assert_eq!(json_a, json_b);

    let restored = deserialize_rf_receiver_fleet(&json_a)?;
    assert_eq!(restored.checksum_fnv1a_64, compute_fleet_checksum(&fleet_a));
    assert_eq!(restored, fleet_a);

    let tampered = json_a.replace("台北演艺中心", "北京演艺中心");
    let tamper_result = deserialize_rf_receiver_fleet(&tampered);
    assert!(matches!(
        tamper_result,
        Err(RfFleetError::ChecksumMismatch { .. })
    ));

    let bad_json = deserialize_rf_receiver_fleet("{invalid");
    assert!(matches!(
        bad_json,
        Err(RfFleetError::DeserializeFailed { .. })
    ));

    Ok(())
}

#[test]
fn register_and_update_validation_errors() -> Result<(), RfFleetError> {
    let mut fleet = empty_fleet();
    register_receiver_slot(&mut fleet, make_slot("CH-01", "主唱", "Z-A", 480_000))?;

    let dup = register_receiver_slot(&mut fleet, make_slot("CH-01", "重复", "Z-A", 481_000));
    assert_eq!(
        dup,
        Err(RfFleetError::DuplicateSlot {
            slot_id: "CH-01".to_string(),
        })
    );

    let mut bad_nan = healthy_telemetry();
    bad_nan.rssi_a_dbm = f32::NAN;
    assert_eq!(
        update_slot_telemetry(&mut fleet, "CH-01", bad_nan),
        Err(RfFleetError::InvalidTelemetrySample)
    );

    let mut bad_inf = healthy_telemetry();
    bad_inf.audio_peak_dbfs = f32::INFINITY;
    assert_eq!(
        update_slot_telemetry(&mut fleet, "CH-01", bad_inf),
        Err(RfFleetError::InvalidTelemetrySample)
    );

    let mut bad_bat = healthy_telemetry();
    bad_bat.battery_percent = 101;
    assert_eq!(
        update_slot_telemetry(&mut fleet, "CH-01", bad_bat),
        Err(RfFleetError::InvalidTelemetrySample)
    );

    assert_eq!(
        update_slot_telemetry(&mut fleet, "CH-UNKNOWN", healthy_telemetry()),
        Err(RfFleetError::SlotNotFound {
            slot_id: "CH-UNKNOWN".to_string(),
        })
    );

    Ok(())
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("rf_receiver_fleet_model");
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
            checked_files += 1;
        }
    }
    assert_eq!(checked_files, 5);
}
