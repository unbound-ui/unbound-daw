use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;
use unbound_daw_core::hot_backup_vault::{
    BackupSlotIntegrity, CrashRecoveryPlan, DEFAULT_RING_SLOT_COUNT, HotBackupError,
    HotBackupSlotMeta, HotBackupVaultEngine, RestoredPayloadBundle,
};
use unbound_daw_core::release_stress_harness::{
    CERT_ACTIVE_STUDIOS_COUNT, CERT_TARGET_TRACK_COUNT, CertGateVerdict, ReleaseCertError,
    ReleaseCertReport, ReleaseSlaThresholds, StressScenarioProfile, StressTelemetrySample,
    evaluate_release_sla,
};

pub const DEFAULT_HOT_BACKUP_BUDGET_BYTES: u64 = 64 * 1024 * 1024;
pub const MAX_TIMELINE_SLOTS: usize = DEFAULT_RING_SLOT_COUNT;
pub const SLA_CARD_COUNT: usize = 6;
pub const SLA_TREND_CAPACITY: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ReleaseCertBridgeError {
    #[error("热备份恢复失败：{0}")]
    HotBackup(#[from] HotBackupError),
    #[error("发布认证评估失败：{0}")]
    ReleaseCert(#[from] ReleaseCertError),
    #[error("恢复指令缺少可用的健康热备份槽位")]
    NoRecoverableSlot,
    #[error("目标槽位 {slot_index} 已损坏且被隔离，禁止执行恢复")]
    TargetSlotCorrupted { slot_index: u16 },
    #[error("无效的恢复确认状态：当前指令尚未通过安全校验")]
    ConfirmationRequired,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShutdownHealthStatus {
    Clean,
    UncleanRecoverable,
    UncleanCorruptedTailRecovered,
    UncleanNoHealthySlot,
}

impl ShutdownHealthStatus {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Clean => "正常退出",
            Self::UncleanRecoverable => "检测到异常断电（可无损恢复）",
            Self::UncleanCorruptedTailRecovered => "检测到异常断电（已自动截断损坏尾帧）",
            Self::UncleanNoHealthySlot => "检测到异常断电（暂无健康备份槽）",
        }
    }

    #[must_use]
    pub const fn requires_recovery_prompt(self) -> bool {
        !matches!(self, Self::Clean)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupSlotHealthItemVm {
    pub slot_index: u16,
    pub generation_seq: u64,
    pub timestamp_unix_ms: u64,
    pub tx_lsn_start: u64,
    pub tx_lsn_end: u64,
    pub payload_bytes: u64,
    pub integrity: BackupSlotIntegrity,
    pub integrity_badge_zh: String,
    pub is_latest_healthy: bool,
    pub is_selectable: bool,
    pub label_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HotBackupHealthSummaryVm {
    pub shutdown_status: ShutdownHealthStatus,
    pub status_banner_zh: String,
    pub unclean_shutdown_detected: bool,
    pub total_slot_count: usize,
    pub intact_slot_count: usize,
    pub tail_recovered_slot_count: usize,
    pub corrupted_slot_count: usize,
    pub recovered_tx_count: u32,
    pub discarded_corrupt_tail_bytes: u64,
    pub latest_healthy_slot: Option<u16>,
    pub used_bytes: u64,
    pub max_total_bytes: u64,
    pub slots: Vec<BackupSlotHealthItemVm>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RestoreTargetMode {
    LatestHealthy,
    SpecificSlot { slot_index: u16 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RestoreDisposition {
    ReplaceActiveSession,
    SaveAsNewProjectCopy,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AtomicRestoreCommand {
    pub target: RestoreTargetMode,
    pub disposition: RestoreDisposition,
    pub confirmed_by_user: bool,
    pub preserve_original_file: bool,
    pub summary_zh: String,
}

impl AtomicRestoreCommand {
    #[must_use]
    pub fn latest_healthy_restore() -> Self {
        Self {
            target: RestoreTargetMode::LatestHealthy,
            disposition: RestoreDisposition::ReplaceActiveSession,
            confirmed_by_user: true,
            preserve_original_file: true,
            summary_zh: "一键原子恢复至最新健康热备份槽并保留原工程文件".to_owned(),
        }
    }

    #[must_use]
    pub fn restore_specific_slot(slot_index: u16, disposition: RestoreDisposition) -> Self {
        let summary_zh = match disposition {
            RestoreDisposition::ReplaceActiveSession => {
                format!("原子恢复热备份槽 #{slot_index} 至当前会话")
            }
            RestoreDisposition::SaveAsNewProjectCopy => {
                format!("将热备份槽 #{slot_index} 另存为新工程副本")
            }
        };
        Self {
            target: RestoreTargetMode::SpecificSlot { slot_index },
            disposition,
            confirmed_by_user: true,
            preserve_original_file: true,
            summary_zh,
        }
    }

    #[must_use]
    pub fn unconfirmed(mut self) -> Self {
        self.confirmed_by_user = false;
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AtomicRestoreReceipt {
    pub target_slot_index: u16,
    pub generation_seq: u64,
    pub final_lsn: u64,
    pub replayed_tx_count: u32,
    pub combined_crc32c: u32,
    pub combined_fnv64: u64,
    pub discarded_corrupt_tail_bytes: u64,
    pub disposition: RestoreDisposition,
    pub preserve_original_file: bool,
    pub message_zh: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SlaMetricStatus {
    Pass,
    Warning,
    Blocking,
}

impl SlaMetricStatus {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Pass => "达标",
            Self::Warning => "告警",
            Self::Blocking => "超限阻断",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlaMetricCardVm {
    pub id: String,
    pub title_zh: String,
    pub value_text: String,
    pub threshold_text: String,
    pub status: SlaMetricStatus,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScenarioMatrixRowVm {
    pub profile: StressScenarioProfile,
    pub display_name_zh: String,
    pub verdict: CertGateVerdict,
    pub verdict_label_zh: String,
    pub track_count: u16,
    pub automation_points_total: u32,
    pub active_studios_count: u16,
    pub rt_cpu_percent_p99: f32,
    pub peak_rss_mib: u32,
    pub ui_fps_p01: f32,
    pub peak_frame_primitives: u32,
    pub rt_offline_max_abs_diff: f64,
    pub recovery_rto_ms: u32,
    pub xrun_count: u32,
    pub nan_inf_count: u32,
    pub golden_checksum_u64: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReleaseCertSlaViewModel {
    pub verdict: CertGateVerdict,
    pub verdict_label_zh: String,
    pub is_release_certified: bool,
    pub target_track_count: usize,
    pub target_active_studios: usize,
    pub summary_fingerprint_u64: u64,
    pub total_scenarios_evaluated: usize,
    pub passed_scenarios_count: usize,
    pub warning_scenarios_count: usize,
    pub blocking_scenarios_count: usize,
    pub peak_rt_cpu_percent_p99: f32,
    pub peak_rss_mib: u32,
    pub min_ui_fps_p01: f32,
    pub peak_frame_primitives: u32,
    pub worst_rt_offline_abs_diff: f64,
    pub worst_recovery_rto_ms: u32,
    pub total_xrun_count: u32,
    pub total_nan_inf_count: u32,
    pub cards: Vec<SlaMetricCardVm>,
    pub scenario_rows: Vec<ScenarioMatrixRowVm>,
    pub failed_reasons_zh: Vec<String>,
    pub cpu_trend_points: Vec<f32>,
}

#[must_use]
pub const fn integrity_badge_zh(integrity: BackupSlotIntegrity) -> &'static str {
    match integrity {
        BackupSlotIntegrity::VerifiedIntact => "完整可恢复",
        BackupSlotIntegrity::TailTruncatedRecovered => "已自动修复尾帧",
        BackupSlotIntegrity::CorruptedRejected => "已隔离损坏槽",
    }
}

#[derive(Debug, Clone)]
pub struct ReleaseCertBridge {
    vault: HotBackupVaultEngine,
    thresholds: ReleaseSlaThresholds,
    telemetry_samples: BTreeMap<StressScenarioProfile, StressTelemetrySample>,
    last_report: Option<ReleaseCertReport>,
    last_restore_receipt: Option<AtomicRestoreReceipt>,
    cpu_trend_points: Vec<f32>,
}

impl ReleaseCertBridge {
    pub fn new(
        max_slots: usize,
        max_total_bytes: u64,
        thresholds: ReleaseSlaThresholds,
    ) -> Result<Self, ReleaseCertBridgeError> {
        thresholds.validate()?;
        let vault = HotBackupVaultEngine::new(max_slots, max_total_bytes)?;
        Ok(Self {
            vault,
            thresholds,
            telemetry_samples: BTreeMap::new(),
            last_report: None,
            last_restore_receipt: None,
            cpu_trend_points: Vec::new(),
        })
    }

    pub fn with_defaults() -> Result<Self, ReleaseCertBridgeError> {
        Self::new(
            DEFAULT_RING_SLOT_COUNT,
            DEFAULT_HOT_BACKUP_BUDGET_BYTES,
            ReleaseSlaThresholds::commercial_default(),
        )
    }

    #[must_use]
    pub fn from_vault(vault: HotBackupVaultEngine, thresholds: ReleaseSlaThresholds) -> Self {
        Self {
            vault,
            thresholds,
            telemetry_samples: BTreeMap::new(),
            last_report: None,
            last_restore_receipt: None,
            cpu_trend_points: Vec::new(),
        }
    }

    #[must_use]
    pub fn vault(&self) -> &HotBackupVaultEngine {
        &self.vault
    }

    pub fn vault_mut(&mut self) -> &mut HotBackupVaultEngine {
        &mut self.vault
    }

    #[must_use]
    pub fn thresholds(&self) -> &ReleaseSlaThresholds {
        &self.thresholds
    }

    pub fn set_thresholds(
        &mut self,
        thresholds: ReleaseSlaThresholds,
    ) -> Result<(), ReleaseCertBridgeError> {
        thresholds.validate()?;
        self.thresholds = thresholds;
        self.last_report = None;
        Ok(())
    }

    pub fn record_snapshot(
        &mut self,
        generation_seq: u64,
        timestamp_unix_ms: u64,
        payload: &[u8],
        label_zh: &str,
    ) -> Result<HotBackupSlotMeta, ReleaseCertBridgeError> {
        let meta = self.vault.record_snapshot_bytes(
            generation_seq,
            timestamp_unix_ms,
            payload,
            label_zh,
        )?;
        Ok(meta)
    }

    pub fn append_wal_tx(
        &mut self,
        lsn: u64,
        delta_payload: &[u8],
    ) -> Result<u32, ReleaseCertBridgeError> {
        let crc = self.vault.append_wal_tx(lsn, delta_payload)?;
        Ok(crc)
    }

    pub fn mark_clean_shutdown(&mut self) {
        self.vault.mark_clean_shutdown();
    }

    #[must_use]
    pub fn detect_unclean_shutdown(&self) -> bool {
        !self.vault.is_clean_shutdown()
    }

    #[must_use]
    pub fn inspect_recovery_plan(&self) -> CrashRecoveryPlan {
        self.vault.inspect_and_plan_recovery()
    }

    #[must_use]
    pub fn build_backup_health_summary(&self) -> HotBackupHealthSummaryVm {
        let plan = self.vault.inspect_and_plan_recovery();
        let mut intact_slot_count = 0_usize;
        let mut tail_recovered_slot_count = 0_usize;
        let mut corrupted_slot_count = 0_usize;

        let mut sorted_slots = plan.slots;
        sorted_slots.sort_by(|a, b| {
            b.generation_seq
                .cmp(&a.generation_seq)
                .then_with(|| a.slot_index.cmp(&b.slot_index))
        });

        let mut items = Vec::with_capacity(sorted_slots.len().min(MAX_TIMELINE_SLOTS));
        for meta in sorted_slots {
            match meta.integrity {
                BackupSlotIntegrity::VerifiedIntact => intact_slot_count += 1,
                BackupSlotIntegrity::TailTruncatedRecovered => tail_recovered_slot_count += 1,
                BackupSlotIntegrity::CorruptedRejected => corrupted_slot_count += 1,
            }
            if items.len() < MAX_TIMELINE_SLOTS {
                let is_latest_healthy = plan.latest_healthy_slot == Some(meta.slot_index);
                let is_selectable = meta.integrity != BackupSlotIntegrity::CorruptedRejected;
                items.push(BackupSlotHealthItemVm {
                    slot_index: meta.slot_index,
                    generation_seq: meta.generation_seq,
                    timestamp_unix_ms: meta.timestamp_unix_ms,
                    tx_lsn_start: meta.tx_lsn_start,
                    tx_lsn_end: meta.tx_lsn_end,
                    payload_bytes: meta.payload_bytes,
                    integrity: meta.integrity,
                    integrity_badge_zh: integrity_badge_zh(meta.integrity).to_owned(),
                    is_latest_healthy,
                    is_selectable,
                    label_zh: meta.label_zh,
                });
            }
        }

        let shutdown_status = if !plan.unclean_shutdown_detected {
            ShutdownHealthStatus::Clean
        } else if plan.latest_healthy_slot.is_none() {
            ShutdownHealthStatus::UncleanNoHealthySlot
        } else if plan.discarded_corrupt_tail_bytes > 0 {
            ShutdownHealthStatus::UncleanCorruptedTailRecovered
        } else {
            ShutdownHealthStatus::UncleanRecoverable
        };

        let status_banner_zh = match shutdown_status {
            ShutdownHealthStatus::Clean => {
                format!("上次会话正常退出，当前共维护 {} 个热备份槽位", items.len())
            }
            ShutdownHealthStatus::UncleanRecoverable => {
                format!(
                    "检测到异常断电，已定位最新健康槽位，可重放 {} 笔增量事务实现无损恢复",
                    plan.recovered_tx_count
                )
            }
            ShutdownHealthStatus::UncleanCorruptedTailRecovered => {
                format!(
                    "检测到异常断电并已自动隔离损坏尾帧（{} 字节），可安全重放 {} 笔事务",
                    plan.discarded_corrupt_tail_bytes, plan.recovered_tx_count
                )
            }
            ShutdownHealthStatus::UncleanNoHealthySlot => {
                "检测到异常断电，但当前保险库中没有可用的健康热备份槽位".to_owned()
            }
        };

        HotBackupHealthSummaryVm {
            shutdown_status,
            status_banner_zh,
            unclean_shutdown_detected: plan.unclean_shutdown_detected,
            total_slot_count: intact_slot_count
                .saturating_add(tail_recovered_slot_count)
                .saturating_add(corrupted_slot_count),
            intact_slot_count,
            tail_recovered_slot_count,
            corrupted_slot_count,
            recovered_tx_count: plan.recovered_tx_count,
            discarded_corrupt_tail_bytes: plan.discarded_corrupt_tail_bytes,
            latest_healthy_slot: plan.latest_healthy_slot,
            used_bytes: self.vault.total_used_bytes(),
            max_total_bytes: self.vault.max_total_bytes(),
            slots: items,
        }
    }

    #[must_use]
    pub fn build_default_restore_command(&self) -> Option<AtomicRestoreCommand> {
        let plan = self.vault.inspect_and_plan_recovery();
        plan.latest_healthy_slot
            .map(|_| AtomicRestoreCommand::latest_healthy_restore())
    }

    pub fn execute_restore_command(
        &mut self,
        command: &AtomicRestoreCommand,
    ) -> Result<(RestoredPayloadBundle, AtomicRestoreReceipt), ReleaseCertBridgeError> {
        if !command.confirmed_by_user {
            return Err(ReleaseCertBridgeError::ConfirmationRequired);
        }

        let plan = self.vault.inspect_and_plan_recovery();
        let target_slot_index = match command.target {
            RestoreTargetMode::LatestHealthy => plan
                .latest_healthy_slot
                .ok_or(ReleaseCertBridgeError::NoRecoverableSlot)?,
            RestoreTargetMode::SpecificSlot { slot_index } => {
                if let Some(meta) = plan.slots.iter().find(|m| m.slot_index == slot_index)
                    && meta.integrity == BackupSlotIntegrity::CorruptedRejected
                {
                    return Err(ReleaseCertBridgeError::TargetSlotCorrupted { slot_index });
                }
                slot_index
            }
        };

        let bundle = self.vault.execute_atomic_restore(target_slot_index)?;
        let message_zh = match command.disposition {
            RestoreDisposition::ReplaceActiveSession => format!(
                "已原子恢复槽位 #{}（代际 {}），重放 {} 笔事务，最终 LSN {}",
                bundle.slot_meta.slot_index,
                bundle.slot_meta.generation_seq,
                bundle.replayed_tx_count,
                bundle.final_lsn
            ),
            RestoreDisposition::SaveAsNewProjectCopy => format!(
                "已从槽位 #{}（代际 {}）生成新工程副本，重放 {} 笔事务，原文件已保留",
                bundle.slot_meta.slot_index,
                bundle.slot_meta.generation_seq,
                bundle.replayed_tx_count
            ),
        };
        let receipt = AtomicRestoreReceipt {
            target_slot_index: bundle.slot_meta.slot_index,
            generation_seq: bundle.slot_meta.generation_seq,
            final_lsn: bundle.final_lsn,
            replayed_tx_count: bundle.replayed_tx_count,
            combined_crc32c: bundle.combined_crc32c,
            combined_fnv64: bundle.combined_fnv64,
            discarded_corrupt_tail_bytes: bundle.discarded_corrupt_tail_bytes,
            disposition: command.disposition,
            preserve_original_file: command.preserve_original_file,
            message_zh,
        };
        self.last_restore_receipt = Some(receipt.clone());
        Ok((bundle, receipt))
    }

    pub fn record_telemetry_sample(&mut self, sample: StressTelemetrySample) {
        let clamped_cpu = sanitize_non_negative_f32(sample.rt_cpu_percent_p99).min(100.0);
        if self.cpu_trend_points.len() >= SLA_TREND_CAPACITY {
            self.cpu_trend_points.remove(0);
        }
        self.cpu_trend_points.push(clamped_cpu);
        self.telemetry_samples.insert(sample.profile, sample);
        self.last_report = None;
    }

    pub fn evaluate_and_cache_report(&mut self) -> ReleaseCertReport {
        let samples: Vec<StressTelemetrySample> =
            self.telemetry_samples.values().cloned().collect();
        let report = evaluate_release_sla(&self.thresholds, &samples);
        self.last_report = Some(report.clone());
        report
    }

    #[must_use]
    pub fn last_report(&self) -> Option<&ReleaseCertReport> {
        self.last_report.as_ref()
    }

    #[must_use]
    pub fn last_restore_receipt(&self) -> Option<&AtomicRestoreReceipt> {
        self.last_restore_receipt.as_ref()
    }

    #[must_use]
    pub fn build_sla_viewmodel(&self) -> ReleaseCertSlaViewModel {
        let samples: Vec<StressTelemetrySample> =
            self.telemetry_samples.values().cloned().collect();
        let report = self
            .last_report
            .clone()
            .unwrap_or_else(|| evaluate_release_sla(&self.thresholds, &samples));

        let mut passed_scenarios_count = 0_usize;
        let mut warning_scenarios_count = 0_usize;
        let mut blocking_scenarios_count = 0_usize;
        for verdict in report.scenario_verdicts.values() {
            match verdict {
                CertGateVerdict::CertifiedPass => passed_scenarios_count += 1,
                CertGateVerdict::WarningDegraded => warning_scenarios_count += 1,
                CertGateVerdict::FailedBlocking => blocking_scenarios_count += 1,
            }
        }

        let mut peak_rt_cpu_percent_p99 = 0.0_f32;
        let mut peak_rss_mib = 0_u32;
        let mut min_ui_fps_p01 = f32::INFINITY;
        let mut peak_frame_primitives = 0_u32;
        let mut worst_rt_offline_abs_diff = 0.0_f64;
        let mut worst_recovery_rto_ms = 0_u32;
        let mut total_xrun_count = 0_u32;
        let mut total_nan_inf_count = 0_u32;

        let mut scenario_rows = Vec::with_capacity(self.telemetry_samples.len());
        for sample in self.telemetry_samples.values() {
            let cpu = sanitize_non_negative_f32(sample.rt_cpu_percent_p99);
            let fps = sanitize_non_negative_f32(sample.ui_fps_p01);
            let diff = sanitize_non_negative_f64(sample.rt_offline_max_abs_diff);
            peak_rt_cpu_percent_p99 = peak_rt_cpu_percent_p99.max(cpu);
            peak_rss_mib = peak_rss_mib.max(sample.peak_rss_mib);
            min_ui_fps_p01 = min_ui_fps_p01.min(fps);
            peak_frame_primitives = peak_frame_primitives.max(sample.peak_frame_primitives);
            worst_rt_offline_abs_diff = worst_rt_offline_abs_diff.max(diff);
            worst_recovery_rto_ms = worst_recovery_rto_ms.max(sample.recovery_rto_ms);
            total_xrun_count = total_xrun_count.saturating_add(sample.xrun_count);
            total_nan_inf_count = total_nan_inf_count.saturating_add(sample.nan_inf_count);

            let scenario_verdict = report
                .scenario_verdicts
                .get(&sample.profile)
                .copied()
                .unwrap_or(CertGateVerdict::FailedBlocking);
            scenario_rows.push(ScenarioMatrixRowVm {
                profile: sample.profile,
                display_name_zh: sample.profile.display_name_zh().to_owned(),
                verdict: scenario_verdict,
                verdict_label_zh: scenario_verdict.display_name_zh().to_owned(),
                track_count: sample.track_count,
                automation_points_total: sample.automation_points_total,
                active_studios_count: sample.active_studios_count,
                rt_cpu_percent_p99: cpu,
                peak_rss_mib: sample.peak_rss_mib,
                ui_fps_p01: fps,
                peak_frame_primitives: sample.peak_frame_primitives,
                rt_offline_max_abs_diff: diff,
                recovery_rto_ms: sample.recovery_rto_ms,
                xrun_count: sample.xrun_count,
                nan_inf_count: sample.nan_inf_count,
                golden_checksum_u64: sample.golden_checksum_u64,
            });
        }

        if !min_ui_fps_p01.is_finite() {
            min_ui_fps_p01 = 0.0;
        }

        let has_samples = !self.telemetry_samples.is_empty();
        let cards = build_sla_cards(
            &self.thresholds,
            has_samples,
            peak_rt_cpu_percent_p99,
            peak_rss_mib,
            min_ui_fps_p01,
            peak_frame_primitives,
            worst_rt_offline_abs_diff,
            worst_recovery_rto_ms,
        );

        ReleaseCertSlaViewModel {
            verdict: report.verdict,
            verdict_label_zh: report.verdict.display_name_zh().to_owned(),
            is_release_certified: report.is_release_certified(),
            target_track_count: CERT_TARGET_TRACK_COUNT,
            target_active_studios: CERT_ACTIVE_STUDIOS_COUNT,
            summary_fingerprint_u64: report.summary_fingerprint_u64,
            total_scenarios_evaluated: report.scenario_verdicts.len(),
            passed_scenarios_count,
            warning_scenarios_count,
            blocking_scenarios_count,
            peak_rt_cpu_percent_p99,
            peak_rss_mib,
            min_ui_fps_p01,
            peak_frame_primitives,
            worst_rt_offline_abs_diff,
            worst_recovery_rto_ms,
            total_xrun_count,
            total_nan_inf_count,
            cards,
            scenario_rows,
            failed_reasons_zh: report.failed_reasons_zh,
            cpu_trend_points: self.cpu_trend_points.clone(),
        }
    }
}

fn sanitize_non_negative_f32(value: f32) -> f32 {
    if value.is_finite() && value >= 0.0 {
        value
    } else {
        0.0
    }
}

fn sanitize_non_negative_f64(value: f64) -> f64 {
    if value.is_finite() && value >= 0.0 {
        value
    } else {
        0.0
    }
}

fn metric_status_upper_bound_f32(
    has_samples: bool,
    value: f32,
    max_allowed: f32,
) -> SlaMetricStatus {
    if !has_samples {
        SlaMetricStatus::Warning
    } else if value <= max_allowed {
        SlaMetricStatus::Pass
    } else {
        SlaMetricStatus::Blocking
    }
}

fn metric_status_upper_bound_u32(
    has_samples: bool,
    value: u32,
    max_allowed: u32,
) -> SlaMetricStatus {
    if !has_samples {
        SlaMetricStatus::Warning
    } else if value <= max_allowed {
        SlaMetricStatus::Pass
    } else {
        SlaMetricStatus::Blocking
    }
}

fn metric_status_lower_bound_f32(
    has_samples: bool,
    value: f32,
    min_allowed: f32,
) -> SlaMetricStatus {
    if !has_samples {
        SlaMetricStatus::Warning
    } else if value >= min_allowed {
        SlaMetricStatus::Pass
    } else {
        SlaMetricStatus::Blocking
    }
}

fn metric_status_upper_bound_f64(
    has_samples: bool,
    value: f64,
    max_allowed: f64,
) -> SlaMetricStatus {
    if !has_samples {
        SlaMetricStatus::Warning
    } else if value <= max_allowed {
        SlaMetricStatus::Pass
    } else {
        SlaMetricStatus::Blocking
    }
}

#[allow(clippy::too_many_arguments)]
fn build_sla_cards(
    thresholds: &ReleaseSlaThresholds,
    has_samples: bool,
    peak_rt_cpu_percent_p99: f32,
    peak_rss_mib: u32,
    min_ui_fps_p01: f32,
    peak_frame_primitives: u32,
    worst_rt_offline_abs_diff: f64,
    worst_recovery_rto_ms: u32,
) -> Vec<SlaMetricCardVm> {
    vec![
        SlaMetricCardVm {
            id: "rt_cpu_p99".to_owned(),
            title_zh: "实时音频 CPU P99".to_owned(),
            value_text: format!("{peak_rt_cpu_percent_p99:.1}%"),
            threshold_text: format!("<= {:.1}%", thresholds.max_rt_cpu_percent),
            status: metric_status_upper_bound_f32(
                has_samples,
                peak_rt_cpu_percent_p99,
                thresholds.max_rt_cpu_percent,
            ),
        },
        SlaMetricCardVm {
            id: "peak_rss_mib".to_owned(),
            title_zh: "峰值内存占用".to_owned(),
            value_text: format!("{peak_rss_mib} MiB"),
            threshold_text: format!("<= {} MiB", thresholds.max_rss_mib),
            status: metric_status_upper_bound_u32(
                has_samples,
                peak_rss_mib,
                thresholds.max_rss_mib,
            ),
        },
        SlaMetricCardVm {
            id: "ui_fps_p01".to_owned(),
            title_zh: "界面最低帧率 P01".to_owned(),
            value_text: format!("{min_ui_fps_p01:.1} FPS"),
            threshold_text: format!(">= {:.1} FPS", thresholds.min_ui_fps),
            status: metric_status_lower_bound_f32(
                has_samples,
                min_ui_fps_p01,
                thresholds.min_ui_fps,
            ),
        },
        SlaMetricCardVm {
            id: "peak_frame_primitives".to_owned(),
            title_zh: "单帧图元峰值".to_owned(),
            value_text: format!("{peak_frame_primitives}"),
            threshold_text: format!("<= {}", thresholds.max_frame_primitives),
            status: metric_status_upper_bound_u32(
                has_samples,
                peak_frame_primitives,
                thresholds.max_frame_primitives,
            ),
        },
        SlaMetricCardVm {
            id: "rt_offline_max_abs_diff".to_owned(),
            title_zh: "RT/离线最大误差".to_owned(),
            value_text: format!("{worst_rt_offline_abs_diff:.2e}"),
            threshold_text: format!("<= {:.2e}", thresholds.max_rt_offline_abs_diff),
            status: metric_status_upper_bound_f64(
                has_samples,
                worst_rt_offline_abs_diff,
                thresholds.max_rt_offline_abs_diff,
            ),
        },
        SlaMetricCardVm {
            id: "recovery_rto_ms".to_owned(),
            title_zh: "崩溃恢复耗时 RTO".to_owned(),
            value_text: format!("{worst_recovery_rto_ms} ms"),
            threshold_text: format!("<= {} ms", thresholds.max_recovery_rto_ms),
            status: metric_status_upper_bound_u32(
                has_samples,
                worst_recovery_rto_ms,
                thresholds.max_recovery_rto_ms,
            ),
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn passing_sample(profile: StressScenarioProfile, cpu: f32) -> StressTelemetrySample {
        StressTelemetrySample {
            profile,
            track_count: CERT_TARGET_TRACK_COUNT as u16,
            automation_points_total: 8192,
            active_studios_count: CERT_ACTIVE_STUDIOS_COUNT as u16,
            rt_cpu_percent_p99: cpu,
            peak_rss_mib: 640,
            ui_fps_p01: 60.5,
            peak_frame_primitives: 1850,
            rt_offline_max_abs_diff: 2.5e-7,
            recovery_rto_ms: 420,
            xrun_count: 0,
            nan_inf_count: 0,
            golden_checksum_u64: 0xABCD_1234_5678_EF01,
        }
    }

    #[test]
    fn clean_shutdown_reports_healthy_and_no_prompt() {
        let bridge = match ReleaseCertBridge::with_defaults() {
            Ok(val) => val,
            Err(err) => panic!("初始化桥接失败：{err}"),
        };
        assert!(!bridge.detect_unclean_shutdown());
        let summary = bridge.build_backup_health_summary();
        assert_eq!(summary.shutdown_status, ShutdownHealthStatus::Clean);
        assert!(!summary.shutdown_status.requires_recovery_prompt());
        assert_eq!(summary.total_slot_count, 0);
        assert_eq!(summary.latest_healthy_slot, None);
        assert!(summary.status_banner_zh.contains("正常退出"));
    }

    #[test]
    fn unclean_shutdown_detection_and_slot_health_summary_counts() {
        let mut bridge = match ReleaseCertBridge::with_defaults() {
            Ok(val) => val,
            Err(err) => panic!("初始化桥接失败：{err}"),
        };
        assert!(
            bridge
                .record_snapshot(1, 1000, b"snap-one", "自动备份 1")
                .is_ok()
        );
        assert!(
            bridge
                .record_snapshot(2, 2000, b"snap-two", "自动备份 2")
                .is_ok()
        );
        assert!(bridge.append_wal_tx(1, b"tx-1").is_ok());
        assert!(bridge.append_wal_tx(2, b"tx-2").is_ok());

        assert!(bridge.detect_unclean_shutdown());
        let summary = bridge.build_backup_health_summary();
        assert_eq!(
            summary.shutdown_status,
            ShutdownHealthStatus::UncleanRecoverable
        );
        assert!(summary.shutdown_status.requires_recovery_prompt());
        assert_eq!(summary.total_slot_count, 2);
        assert_eq!(summary.intact_slot_count, 2);
        assert_eq!(summary.corrupted_slot_count, 0);
        assert_eq!(summary.recovered_tx_count, 2);
        assert_eq!(summary.slots[0].generation_seq, 2);
        assert!(summary.slots[0].is_latest_healthy);
        assert_eq!(summary.slots[0].integrity_badge_zh, "完整可恢复");
        assert!(summary.status_banner_zh.contains("异常断电"));

        bridge.mark_clean_shutdown();
        assert!(!bridge.detect_unclean_shutdown());
    }

    #[test]
    fn tail_truncated_recovery_updates_banner_and_status() {
        let mut bridge = match ReleaseCertBridge::with_defaults() {
            Ok(val) => val,
            Err(err) => panic!("初始化桥接失败：{err}"),
        };
        assert!(
            bridge
                .record_snapshot(1, 1000, b"base-state", "基准快照")
                .is_ok()
        );
        assert!(bridge.append_wal_tx(1, b"delta-a").is_ok());
        let mut raw_stream = bridge.vault().export_wal_stream();
        raw_stream.extend_from_slice(&[0xDE, 0xAD, 0xBE, 0xEF, 0x01]);
        let scan = bridge.vault_mut().ingest_raw_wal_stream(&raw_stream);
        assert_eq!(scan.discarded_tail_bytes, 5);

        let summary = bridge.build_backup_health_summary();
        assert_eq!(
            summary.shutdown_status,
            ShutdownHealthStatus::UncleanCorruptedTailRecovered
        );
        assert_eq!(summary.discarded_corrupt_tail_bytes, 5);
        assert_eq!(summary.tail_recovered_slot_count, 1);
        assert_eq!(summary.slots[0].integrity_badge_zh, "已自动修复尾帧");
        assert!(summary.status_banner_zh.contains("5 字节"));
    }

    #[test]
    fn one_click_latest_healthy_restore_replays_wal_and_records_receipt() {
        let mut bridge = match ReleaseCertBridge::with_defaults() {
            Ok(val) => val,
            Err(err) => panic!("初始化桥接失败：{err}"),
        };
        assert!(
            bridge
                .record_snapshot(1, 1000, b"project-v1", "初始快照")
                .is_ok()
        );
        assert!(bridge.append_wal_tx(10, b"add-track-1").is_ok());
        assert!(bridge.append_wal_tx(11, b"add-track-2").is_ok());

        let cmd = match bridge.build_default_restore_command() {
            Some(val) => val,
            None => panic!("应生成默认一键恢复指令"),
        };
        let (bundle, receipt) = match bridge.execute_restore_command(&cmd) {
            Ok(val) => val,
            Err(err) => panic!("执行原子恢复失败：{err}"),
        };
        assert_eq!(bundle.base_payload, b"project-v1");
        assert_eq!(receipt.replayed_tx_count, 2);
        assert_eq!(receipt.final_lsn, 11);
        assert!(receipt.preserve_original_file);
        assert!(receipt.message_zh.contains("已原子恢复槽位"));
        assert_eq!(bridge.last_restore_receipt(), Some(&receipt));
    }

    #[test]
    fn restore_specific_slot_save_as_copy_and_unconfirmed_guard() {
        let mut bridge = match ReleaseCertBridge::with_defaults() {
            Ok(val) => val,
            Err(err) => panic!("初始化桥接失败：{err}"),
        };
        let meta = match bridge.record_snapshot(1, 1000, b"copy-base", "副本源") {
            Ok(val) => val,
            Err(err) => panic!("写入快照失败：{err}"),
        };
        let unconfirmed = AtomicRestoreCommand::restore_specific_slot(
            meta.slot_index,
            RestoreDisposition::SaveAsNewProjectCopy,
        )
        .unconfirmed();
        assert_eq!(
            bridge.execute_restore_command(&unconfirmed),
            Err(ReleaseCertBridgeError::ConfirmationRequired)
        );

        let confirmed = AtomicRestoreCommand::restore_specific_slot(
            meta.slot_index,
            RestoreDisposition::SaveAsNewProjectCopy,
        );
        let (_, receipt) = match bridge.execute_restore_command(&confirmed) {
            Ok(val) => val,
            Err(err) => panic!("另存副本恢复失败：{err}"),
        };
        assert_eq!(
            receipt.disposition,
            RestoreDisposition::SaveAsNewProjectCopy
        );
        assert!(receipt.message_zh.contains("生成新工程副本"));
    }

    #[test]
    fn restore_rejects_empty_vault_and_missing_slot() {
        let mut bridge = match ReleaseCertBridge::with_defaults() {
            Ok(val) => val,
            Err(err) => panic!("初始化桥接失败：{err}"),
        };
        assert!(bridge.build_default_restore_command().is_none());
        let latest_cmd = AtomicRestoreCommand::latest_healthy_restore();
        assert_eq!(
            bridge.execute_restore_command(&latest_cmd),
            Err(ReleaseCertBridgeError::NoRecoverableSlot)
        );
        let missing_cmd = AtomicRestoreCommand::restore_specific_slot(
            7,
            RestoreDisposition::ReplaceActiveSession,
        );
        assert!(matches!(
            bridge.execute_restore_command(&missing_cmd),
            Err(ReleaseCertBridgeError::HotBackup(
                HotBackupError::SlotNotFound { slot_index: 7 }
            ))
        ));
    }

    #[test]
    fn sla_viewmodel_aggregates_passing_scenarios_and_six_cards() {
        let mut bridge = match ReleaseCertBridge::with_defaults() {
            Ok(val) => val,
            Err(err) => panic!("初始化桥接失败：{err}"),
        };
        bridge.record_telemetry_sample(passing_sample(
            StressScenarioProfile::Commercial128TrackFullStudio,
            48.5,
        ));
        bridge.record_telemetry_sample(passing_sample(
            StressScenarioProfile::DenseAutomationStorm,
            52.0,
        ));
        let report = bridge.evaluate_and_cache_report();
        assert_eq!(report.verdict, CertGateVerdict::CertifiedPass);

        let vm = bridge.build_sla_viewmodel();
        assert!(vm.is_release_certified);
        assert_eq!(vm.verdict_label_zh, "通过发布门禁");
        assert_eq!(vm.target_track_count, CERT_TARGET_TRACK_COUNT);
        assert_eq!(vm.target_active_studios, CERT_ACTIVE_STUDIOS_COUNT);
        assert_eq!(vm.total_scenarios_evaluated, 2);
        assert_eq!(vm.passed_scenarios_count, 2);
        assert_eq!(vm.blocking_scenarios_count, 0);
        assert!((vm.peak_rt_cpu_percent_p99 - 52.0).abs() < 1e-4);
        assert_eq!(vm.cards.len(), SLA_CARD_COUNT);
        assert!(vm.cards.iter().all(|c| c.status == SlaMetricStatus::Pass));
        assert_eq!(vm.scenario_rows.len(), 2);
    }

    #[test]
    fn sla_viewmodel_flags_blocking_violations_and_chinese_reasons() {
        let mut bridge = match ReleaseCertBridge::with_defaults() {
            Ok(val) => val,
            Err(err) => panic!("初始化桥接失败：{err}"),
        };
        let mut bad = passing_sample(StressScenarioProfile::RapidUndoRedoThrash, 78.2);
        bad.xrun_count = 3;
        bad.peak_frame_primitives = 2600;
        bad.rt_offline_max_abs_diff = 5.0e-6;
        bridge.record_telemetry_sample(bad);

        let vm = bridge.build_sla_viewmodel();
        assert!(!vm.is_release_certified);
        assert_eq!(vm.verdict, CertGateVerdict::FailedBlocking);
        assert_eq!(vm.blocking_scenarios_count, 1);
        assert_eq!(vm.total_xrun_count, 3);
        assert!(!vm.failed_reasons_zh.is_empty());
        assert_eq!(vm.cards[0].status, SlaMetricStatus::Blocking);
        assert_eq!(vm.cards[3].status, SlaMetricStatus::Blocking);
        assert_eq!(vm.cards[4].status, SlaMetricStatus::Blocking);
    }

    #[test]
    fn sla_viewmodel_handles_empty_samples_and_non_finite_telemetry() {
        let mut bridge = match ReleaseCertBridge::with_defaults() {
            Ok(val) => val,
            Err(err) => panic!("初始化桥接失败：{err}"),
        };
        let empty_vm = bridge.build_sla_viewmodel();
        assert_eq!(empty_vm.cards.len(), SLA_CARD_COUNT);
        assert!(
            empty_vm
                .cards
                .iter()
                .all(|c| c.status == SlaMetricStatus::Warning)
        );
        assert!((empty_vm.min_ui_fps_p01 - 0.0).abs() < 1e-6);

        let mut weird = passing_sample(StressScenarioProfile::LongForm60MinMixdown, f32::NAN);
        weird.ui_fps_p01 = f32::INFINITY;
        weird.rt_offline_max_abs_diff = f64::NAN;
        bridge.record_telemetry_sample(weird);

        let vm = bridge.build_sla_viewmodel();
        assert!((vm.peak_rt_cpu_percent_p99 - 0.0).abs() < 1e-6);
        assert!((vm.min_ui_fps_p01 - 0.0).abs() < 1e-6);
        assert!((vm.worst_rt_offline_abs_diff - 0.0).abs() < 1e-12);
    }

    #[test]
    fn cpu_trend_history_is_bounded_to_capacity() {
        let mut bridge = match ReleaseCertBridge::with_defaults() {
            Ok(val) => val,
            Err(err) => panic!("初始化桥接失败：{err}"),
        };
        for i in 0..(SLA_TREND_CAPACITY + 12) {
            bridge.record_telemetry_sample(passing_sample(
                StressScenarioProfile::MultiStudioSwitchTorture,
                (i as f32) % 100.0,
            ));
        }
        let vm = bridge.build_sla_viewmodel();
        assert_eq!(vm.cpu_trend_points.len(), SLA_TREND_CAPACITY);
        assert!((vm.cpu_trend_points[0] - 12.0).abs() < 1e-4);
    }
}
