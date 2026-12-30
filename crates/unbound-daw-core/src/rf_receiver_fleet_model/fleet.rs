use std::collections::BTreeMap;
use std::fmt::Write;

use crate::rf_receiver_fleet_model::failover::compute_fleet_checksum;
use crate::rf_receiver_fleet_model::types::{
    AntennaBranch, FleetAlert, FleetAlertKind, FleetAlertSeverity, ReceiverChannelSlot,
    ReceiverTelemetry, RfFleetError, RfReceiverFleet,
};

const CRITICAL_RSSI_MARGIN_DBM: f32 = 6.0;
const CRITICAL_BATTERY_PERCENT_FLOOR: u8 = 10;

pub(crate) fn validate_telemetry(telemetry: &ReceiverTelemetry) -> Result<(), RfFleetError> {
    if !telemetry.rssi_a_dbm.is_finite()
        || !telemetry.rssi_b_dbm.is_finite()
        || !telemetry.audio_peak_dbfs.is_finite()
        || telemetry.battery_percent > 100
    {
        return Err(RfFleetError::InvalidTelemetrySample);
    }
    Ok(())
}

pub fn register_receiver_slot(
    fleet: &mut RfReceiverFleet,
    slot: ReceiverChannelSlot,
) -> Result<(), RfFleetError> {
    validate_telemetry(&slot.telemetry)?;
    if !slot.squelch_threshold_dbm.is_finite() || slot.low_battery_warn_percent > 100 {
        return Err(RfFleetError::InvalidTelemetrySample);
    }
    if fleet.slots.contains_key(&slot.slot_id) {
        return Err(RfFleetError::DuplicateSlot {
            slot_id: slot.slot_id,
        });
    }
    fleet.slots.insert(slot.slot_id.clone(), slot);
    fleet.checksum_fnv1a_64 = compute_fleet_checksum(fleet);
    Ok(())
}

pub fn update_slot_telemetry(
    fleet: &mut RfReceiverFleet,
    slot_id: &str,
    telemetry: ReceiverTelemetry,
) -> Result<(), RfFleetError> {
    validate_telemetry(&telemetry)?;
    let Some(slot) = fleet.slots.get_mut(slot_id) else {
        return Err(RfFleetError::SlotNotFound {
            slot_id: slot_id.to_string(),
        });
    };
    slot.telemetry = telemetry;
    fleet.checksum_fnv1a_64 = compute_fleet_checksum(fleet);
    Ok(())
}

pub fn evaluate_fleet_alerts(fleet: &RfReceiverFleet) -> Vec<FleetAlert> {
    let mut alerts = Vec::new();
    let mut zone_totals: BTreeMap<&str, (usize, usize, &str)> = BTreeMap::new();

    for (slot_id, slot) in &fleet.slots {
        let entry = zone_totals
            .entry(slot.zone_id.as_str())
            .or_insert((0, 0, slot_id.as_str()));
        let _ = entry;

        let telemetry = &slot.telemetry;
        let best_rssi = telemetry.rssi_a_dbm.max(telemetry.rssi_b_dbm);

        if telemetry.active_antenna == AntennaBranch::SignalLost
            || best_rssi < slot.squelch_threshold_dbm
        {
            let severity = if telemetry.active_antenna == AntennaBranch::SignalLost
                || best_rssi < slot.squelch_threshold_dbm - CRITICAL_RSSI_MARGIN_DBM
            {
                FleetAlertSeverity::Critical
            } else {
                FleetAlertSeverity::Warning
            };
            alerts.push(FleetAlert {
                slot_id: slot_id.clone(),
                kind: FleetAlertKind::LowRssi,
                severity,
                summary_zh: format!(
                    "通道 {slot_id} 接收信号强度偏低（当前最高 {best_rssi:.1} 分贝毫瓦，静噪门限 {:.1} 分贝毫瓦）",
                    slot.squelch_threshold_dbm
                ),
            });
        }

        if telemetry.battery_percent <= slot.low_battery_warn_percent {
            let critical_cutoff =
                (slot.low_battery_warn_percent / 2).max(CRITICAL_BATTERY_PERCENT_FLOOR);
            let severity = if telemetry.battery_percent <= critical_cutoff {
                FleetAlertSeverity::Critical
            } else {
                FleetAlertSeverity::Warning
            };
            alerts.push(FleetAlert {
                slot_id: slot_id.clone(),
                kind: FleetAlertKind::LowBattery,
                severity,
                summary_zh: format!(
                    "通道 {slot_id} 发射机电量偏低（剩余 {}%，预计续航 {} 分钟）",
                    telemetry.battery_percent, telemetry.battery_remaining_minutes
                ),
            });
        }

        if telemetry.squelch_muted {
            alerts.push(FleetAlert {
                slot_id: slot_id.clone(),
                kind: FleetAlertKind::SquelchMuteTriggered,
                severity: FleetAlertSeverity::Critical,
                summary_zh: format!("通道 {slot_id} 已触发静噪保护静音"),
            });
        }

        if telemetry.rf_overload {
            alerts.push(FleetAlert {
                slot_id: slot_id.clone(),
                kind: FleetAlertKind::RfOverloadClip,
                severity: FleetAlertSeverity::Critical,
                summary_zh: format!("通道 {slot_id} 发生射频输入过载削波"),
            });
        }

        if !telemetry.pilot_tone_locked {
            alerts.push(FleetAlert {
                slot_id: slot_id.clone(),
                kind: FleetAlertKind::PilotToneLost,
                severity: FleetAlertSeverity::Critical,
                summary_zh: format!("通道 {slot_id} 导频信号丢失"),
            });
        }
    }

    for spare in fleet.backup_pool.values() {
        if let Some((total, available, _)) = zone_totals.get_mut(spare.zone_id.as_str()) {
            *total += 1;
            if spare.deployed_to_slot.is_none() {
                *available += 1;
            }
        }
    }

    for (zone_id, (total, available, first_slot_id)) in zone_totals {
        if total > 0 && available == 0 {
            alerts.push(FleetAlert {
                slot_id: first_slot_id.to_string(),
                kind: FleetAlertKind::BackupSpareExhausted,
                severity: FleetAlertSeverity::Warning,
                summary_zh: format!("分区 {zone_id} 的热备频点池已全部耗尽"),
            });
        }
    }

    alerts
}

fn antenna_branch_label(branch: AntennaBranch) -> &'static str {
    match branch {
        AntennaBranch::AntennaA => "天线甲",
        AntennaBranch::AntennaB => "天线乙",
        AntennaBranch::BothActive => "双天线同时工作",
        AntennaBranch::SignalLost => "信号丢失",
    }
}

fn bool_label(flag: bool) -> &'static str {
    if flag { "是" } else { "否" }
}

fn escape_csv_field(field: &str) -> String {
    if field.contains(',') || field.contains('"') || field.contains('\n') || field.contains('\r') {
        let escaped = field.replace('"', "\"\"");
        format!("\"{escaped}\"")
    } else {
        field.to_string()
    }
}

pub fn export_cue_sheet_csv(fleet: &RfReceiverFleet) -> String {
    let mut csv = String::from(
        "槽位编号,演出者,机架名称,分区编号,分配频率千赫,静噪门限分贝毫瓦,天线甲分贝毫瓦,天线乙分贝毫瓦,音频峰值分贝满刻度,电池电量百分比,剩余续航分钟,当前天线,静噪静音,导频锁定,射频过载,操作员静音\n",
    );

    for slot in fleet.slots.values() {
        let telemetry = &slot.telemetry;
        let _ = writeln!(
            csv,
            "{},{},{},{},{},{:.1},{:.1},{:.1},{:.1},{},{},{},{},{},{},{}",
            escape_csv_field(&slot.slot_id),
            escape_csv_field(&slot.performer_name),
            escape_csv_field(&slot.rack_name),
            escape_csv_field(&slot.zone_id),
            slot.assigned_freq_khz,
            slot.squelch_threshold_dbm,
            telemetry.rssi_a_dbm,
            telemetry.rssi_b_dbm,
            telemetry.audio_peak_dbfs,
            telemetry.battery_percent,
            telemetry.battery_remaining_minutes,
            antenna_branch_label(telemetry.active_antenna),
            bool_label(telemetry.squelch_muted),
            bool_label(telemetry.pilot_tone_locked),
            bool_label(telemetry.rf_overload),
            bool_label(slot.muted_by_operator),
        );
    }

    csv
}
