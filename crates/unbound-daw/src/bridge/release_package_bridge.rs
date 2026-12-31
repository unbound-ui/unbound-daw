use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;
use unbound_daw_core::crash_telemetry_bundle::{
    BreadcrumbRing, CrashTelemetryBundle, RedactionAuditReport, RedactionPolicy,
    TelemetryBundleError, TelemetryConsentState, export_offline_diagnostic_bundle,
    verify_bundle_integrity,
};
use unbound_daw_core::release_package_updater::{
    DeltaPatchPlan, MAX_ROLLBACK_SLOTS, ReleaseBundleManifest, ReleaseChannel, RollbackSlot,
    TrustedKeyRing, UpdateState, UpdaterError, UpdaterEvent, UpdaterStateSnapshot,
    advance_update_state, build_delta_patch_plan, verify_manifest_signature,
};

pub const MAX_PROGRESS_PERMILLE: u16 = 1000;
pub const MAX_BRIDGE_ROLLBACK_SLOTS: usize = MAX_ROLLBACK_SLOTS;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ReleasePackageBridgeError {
    #[error("更新引擎操作失败：{0}")]
    Updater(#[from] UpdaterError),
    #[error("诊断包引擎操作失败：{0}")]
    Telemetry(#[from] TelemetryBundleError),
    #[error("Ed25519 签名门禁未通过，拒绝继续应用更新")]
    SignatureGateBlocked,
    #[error("未获得离线诊断包导出授权，已按默认拒绝策略拦截")]
    TelemetryConsentRequired,
    #[error("目标回滚槽位索引 {slot_index} 超出范围")]
    RollbackSlotOutOfRange { slot_index: usize },
    #[error("回滚操作需要二次确认，当前尚未锁定目标槽位")]
    RollbackConfirmationRequired,
    #[error("当前尚未暂存目标发布包清单")]
    MissingTargetManifest,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SignatureGateStatus {
    Unverified,
    Verified,
    Rejected,
}

impl SignatureGateStatus {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Unverified => "待验签",
            Self::Verified => "验签通过",
            Self::Rejected => "验签失败已拦截",
        }
    }

    #[must_use]
    pub const fn is_verified(self) -> bool {
        matches!(self, Self::Verified)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RollbackSlotItemVm {
    pub index: usize,
    pub version: String,
    pub manifest_sha256_prefix: String,
    pub committed_epoch_secs: u64,
    pub label_zh: String,
    pub is_confirmed_target: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiagnosticBundleSummaryVm {
    pub bundle_id: String,
    pub app_version: String,
    pub platform_label: String,
    pub error_class: String,
    pub breadcrumb_count: usize,
    pub redaction_audit: RedactionAuditReport,
    pub scrubbed_total_count: u32,
    pub integrity_ok: bool,
    pub status_label_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleasePackageViewModel {
    pub current_version: String,
    pub target_version: Option<String>,
    pub channel: ReleaseChannel,
    pub channel_label_zh: String,
    pub state: UpdateState,
    pub state_label_zh: String,
    pub download_progress_permille: u16,
    pub planned_download_bytes: u64,
    pub full_package_bytes: u64,
    pub delta_saving_percent: u8,
    pub delta_op_count: usize,
    pub signature_status: SignatureGateStatus,
    pub signature_label_zh: String,
    pub signature_verified: bool,
    pub can_apply_update: bool,
    pub changelog_items_zh: Vec<String>,
    pub rollback_slots: Vec<RollbackSlotItemVm>,
    pub confirm_rollback_slot: Option<usize>,
    pub telemetry_consent: TelemetryConsentState,
    pub telemetry_consent_enabled: bool,
    pub telemetry_consent_label_zh: String,
    pub can_export_diagnostic: bool,
    pub last_diagnostic_summary: Option<DiagnosticBundleSummaryVm>,
    pub last_error_zh: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ReleasePackageBridge {
    updater_state: UpdaterStateSnapshot,
    current_manifest: Option<ReleaseBundleManifest>,
    target_manifest: Option<ReleaseBundleManifest>,
    delta_plan: Option<DeltaPatchPlan>,
    trusted_keys: TrustedKeyRing,
    download_progress_permille: u16,
    signature_status: SignatureGateStatus,
    confirm_rollback_slot: Option<usize>,
    telemetry_consent: TelemetryConsentState,
    redaction_policy: RedactionPolicy,
    breadcrumbs: BreadcrumbRing,
    last_bundle: Option<CrashTelemetryBundle>,
}

impl ReleasePackageBridge {
    #[must_use]
    pub fn new(current_version: impl Into<String>, channel: ReleaseChannel) -> Self {
        Self {
            updater_state: UpdaterStateSnapshot::new(current_version, channel),
            current_manifest: None,
            target_manifest: None,
            delta_plan: None,
            trusted_keys: TrustedKeyRing::new(),
            download_progress_permille: 0,
            signature_status: SignatureGateStatus::Unverified,
            confirm_rollback_slot: None,
            telemetry_consent: TelemetryConsentState::Denied,
            redaction_policy: RedactionPolicy::default_strict(),
            breadcrumbs: BreadcrumbRing::new(),
            last_bundle: None,
        }
    }

    #[must_use]
    pub fn with_key_ring(
        current_version: impl Into<String>,
        channel: ReleaseChannel,
        trusted_keys: TrustedKeyRing,
    ) -> Self {
        let mut bridge = Self::new(current_version, channel);
        bridge.trusted_keys = trusted_keys;
        bridge
    }

    #[must_use]
    pub fn updater_state(&self) -> &UpdaterStateSnapshot {
        &self.updater_state
    }

    #[must_use]
    pub fn trusted_keys(&self) -> &TrustedKeyRing {
        &self.trusted_keys
    }

    pub fn trusted_keys_mut(&mut self) -> &mut TrustedKeyRing {
        &mut self.trusted_keys
    }

    pub fn set_current_manifest(&mut self, manifest: ReleaseBundleManifest) {
        self.updater_state.current_version = manifest.version.clone();
        self.updater_state.channel = manifest.channel;
        self.current_manifest = Some(manifest);
    }

    pub fn set_channel(&mut self, channel: ReleaseChannel) {
        if self.updater_state.channel != channel {
            self.updater_state.channel = channel;
            self.target_manifest = None;
            self.delta_plan = None;
            self.download_progress_permille = 0;
            self.signature_status = SignatureGateStatus::Unverified;
            self.updater_state.pending_version = None;
            self.updater_state.planned_download_bytes = 0;
            self.updater_state.last_error = None;
        }
    }

    #[must_use]
    pub fn channel(&self) -> ReleaseChannel {
        self.updater_state.channel
    }

    #[must_use]
    pub fn signature_status(&self) -> SignatureGateStatus {
        self.signature_status
    }

    #[must_use]
    pub fn download_progress_permille(&self) -> u16 {
        self.download_progress_permille
    }

    #[must_use]
    pub fn delta_plan(&self) -> Option<&DeltaPatchPlan> {
        self.delta_plan.as_ref()
    }

    #[must_use]
    pub fn telemetry_consent(&self) -> TelemetryConsentState {
        self.telemetry_consent
    }

    pub fn set_telemetry_consent(&mut self, consent: TelemetryConsentState) {
        self.telemetry_consent = consent;
    }

    pub fn set_redaction_policy(&mut self, policy: RedactionPolicy) {
        self.redaction_policy = policy;
    }

    pub fn record_breadcrumb(
        &mut self,
        elapsed_ms: u64,
        subsystem: impl Into<String>,
        action_code: impl Into<String>,
        detail: impl Into<String>,
    ) -> u64 {
        self.breadcrumbs
            .push(elapsed_ms, subsystem, action_code, detail)
    }

    pub fn begin_check(&mut self) -> Result<UpdateState, ReleasePackageBridgeError> {
        self.confirm_rollback_slot = None;
        self.signature_status = SignatureGateStatus::Unverified;
        self.download_progress_permille = 0;
        let next = advance_update_state(&mut self.updater_state, UpdaterEvent::StartCheck)?;
        Ok(next)
    }

    pub fn finish_check_no_update(&mut self) -> Result<UpdateState, ReleasePackageBridgeError> {
        self.target_manifest = None;
        self.delta_plan = None;
        self.download_progress_permille = 0;
        self.signature_status = SignatureGateStatus::Unverified;
        let next = advance_update_state(&mut self.updater_state, UpdaterEvent::NoUpdateAvailable)?;
        Ok(next)
    }

    pub fn stage_target_manifest(
        &mut self,
        target: ReleaseBundleManifest,
    ) -> Result<DeltaPatchPlan, ReleasePackageBridgeError> {
        let plan = if let Some(current) = &self.current_manifest {
            build_delta_patch_plan(current, &target)?
        } else {
            let full_bytes = target
                .files
                .values()
                .fold(0_u64, |acc, item| acc.saturating_add(item.size_bytes));
            DeltaPatchPlan {
                from_version: self.updater_state.current_version.clone(),
                to_version: target.version.clone(),
                ops: Vec::new(),
                total_download_bytes: full_bytes,
                full_package_bytes: full_bytes,
            }
        };

        let target_version = target.version.clone();
        let planned_bytes = plan.total_download_bytes;
        advance_update_state(
            &mut self.updater_state,
            UpdaterEvent::UpdateAvailable {
                target_version,
                planned_download_bytes: planned_bytes,
            },
        )?;

        self.target_manifest = Some(target);
        self.delta_plan = Some(plan.clone());
        self.download_progress_permille = 0;
        self.signature_status = SignatureGateStatus::Unverified;
        Ok(plan)
    }

    pub fn set_download_progress_permille(&mut self, permille: u16) {
        self.download_progress_permille = permille.min(MAX_PROGRESS_PERMILLE);
    }

    pub fn mark_download_complete(&mut self) -> Result<UpdateState, ReleasePackageBridgeError> {
        self.download_progress_permille = MAX_PROGRESS_PERMILLE;
        let next = advance_update_state(&mut self.updater_state, UpdaterEvent::DownloadComplete)?;
        Ok(next)
    }

    pub fn verify_staged_signature(
        &mut self,
        now_epoch_secs: u64,
    ) -> Result<SignatureGateStatus, ReleasePackageBridgeError> {
        let Some(target) = self.target_manifest.clone() else {
            return Err(ReleasePackageBridgeError::MissingTargetManifest);
        };

        match verify_manifest_signature(&target, &self.trusted_keys, now_epoch_secs) {
            Ok(()) => {
                self.signature_status = SignatureGateStatus::Verified;
                if self.updater_state.state == UpdateState::VerifyingSignature {
                    advance_update_state(&mut self.updater_state, UpdaterEvent::SignatureVerified)?;
                }
                Ok(SignatureGateStatus::Verified)
            }
            Err(err) => {
                self.signature_status = SignatureGateStatus::Rejected;
                let reason = err.to_string();
                self.updater_state.last_error = Some(reason.clone());
                if matches!(
                    self.updater_state.state,
                    UpdateState::Checking
                        | UpdateState::DownloadingDelta
                        | UpdateState::VerifyingSignature
                        | UpdateState::StagingApply
                        | UpdateState::ReadyToRestart
                ) {
                    let _ = advance_update_state(
                        &mut self.updater_state,
                        UpdaterEvent::StepFailed { reason },
                    );
                }
                Err(ReleasePackageBridgeError::Updater(err))
            }
        }
    }

    pub fn complete_staging(&mut self) -> Result<UpdateState, ReleasePackageBridgeError> {
        if !self.signature_status.is_verified() {
            return Err(ReleasePackageBridgeError::SignatureGateBlocked);
        }
        let next = advance_update_state(&mut self.updater_state, UpdaterEvent::StagingComplete)?;
        Ok(next)
    }

    pub fn commit_update(
        &mut self,
        previous_manifest_sha256: impl Into<String>,
        committed_epoch_secs: u64,
    ) -> Result<UpdateState, ReleasePackageBridgeError> {
        if !self.signature_status.is_verified() {
            return Err(ReleasePackageBridgeError::SignatureGateBlocked);
        }
        let next = advance_update_state(
            &mut self.updater_state,
            UpdaterEvent::CommitApplied {
                previous_manifest_sha256: previous_manifest_sha256.into(),
                committed_epoch_secs,
            },
        )?;
        if let Some(target) = self.target_manifest.take() {
            self.current_manifest = Some(target);
        }
        self.delta_plan = None;
        self.download_progress_permille = 0;
        self.signature_status = SignatureGateStatus::Unverified;
        Ok(next)
    }

    pub fn push_rollback_slot_for_history(&mut self, slot: RollbackSlot) {
        self.updater_state.rollback_slots.push(slot);
        if self.updater_state.rollback_slots.len() > MAX_BRIDGE_ROLLBACK_SLOTS {
            let excess = self.updater_state.rollback_slots.len() - MAX_BRIDGE_ROLLBACK_SLOTS;
            self.updater_state.rollback_slots.drain(0..excess);
        }
    }

    pub fn request_rollback_confirmation(
        &mut self,
        slot_index: usize,
    ) -> Result<(), ReleasePackageBridgeError> {
        if slot_index >= self.updater_state.rollback_slots.len() {
            return Err(ReleasePackageBridgeError::RollbackSlotOutOfRange { slot_index });
        }
        self.confirm_rollback_slot = Some(slot_index);
        Ok(())
    }

    pub fn cancel_rollback_confirmation(&mut self) {
        self.confirm_rollback_slot = None;
    }

    pub fn execute_confirmed_rollback(&mut self) -> Result<UpdateState, ReleasePackageBridgeError> {
        let Some(slot_index) = self.confirm_rollback_slot else {
            return Err(ReleasePackageBridgeError::RollbackConfirmationRequired);
        };
        if slot_index >= self.updater_state.rollback_slots.len() {
            self.confirm_rollback_slot = None;
            return Err(ReleasePackageBridgeError::RollbackSlotOutOfRange { slot_index });
        }
        self.confirm_rollback_slot = None;
        if slot_index + 1 == self.updater_state.rollback_slots.len() {
            let next =
                advance_update_state(&mut self.updater_state, UpdaterEvent::RollbackRequested)?;
            self.signature_status = SignatureGateStatus::Unverified;
            self.download_progress_permille = 0;
            Ok(next)
        } else {
            let selected = self.updater_state.rollback_slots.remove(slot_index);
            self.updater_state.current_version = selected.version;
            self.updater_state.pending_version = None;
            self.updater_state.planned_download_bytes = 0;
            self.updater_state.state = UpdateState::RolledBack;
            self.signature_status = SignatureGateStatus::Unverified;
            self.download_progress_permille = 0;
            Ok(UpdateState::RolledBack)
        }
    }

    pub fn reset_to_idle(&mut self) -> Result<UpdateState, ReleasePackageBridgeError> {
        self.confirm_rollback_slot = None;
        self.signature_status = SignatureGateStatus::Unverified;
        self.download_progress_permille = 0;
        let next = advance_update_state(&mut self.updater_state, UpdaterEvent::ResetToIdle)?;
        Ok(next)
    }

    pub fn export_diagnostic_bundle(
        &mut self,
        dsp_digest: BTreeMap<String, String>,
        ui_digest: BTreeMap<String, String>,
        error_class: &str,
    ) -> Result<DiagnosticBundleSummaryVm, ReleasePackageBridgeError> {
        if self.telemetry_consent != TelemetryConsentState::LocalExportOnly {
            return Err(ReleasePackageBridgeError::TelemetryConsentRequired);
        }
        let bundle = export_offline_diagnostic_bundle(
            self.telemetry_consent,
            &self.breadcrumbs,
            &self.redaction_policy,
            dsp_digest,
            ui_digest,
            error_class,
        )?;
        let summary = build_diagnostic_summary(&bundle);
        self.last_bundle = Some(bundle);
        Ok(summary)
    }

    #[must_use]
    pub fn last_bundle(&self) -> Option<&CrashTelemetryBundle> {
        self.last_bundle.as_ref()
    }

    #[must_use]
    pub fn verify_last_bundle_integrity(&self) -> Option<bool> {
        self.last_bundle.as_ref().map(verify_bundle_integrity)
    }

    #[must_use]
    pub fn build_view_model(&self) -> ReleasePackageViewModel {
        let (full_package_bytes, delta_saving_percent, delta_op_count) = match &self.delta_plan {
            Some(plan) => (
                plan.full_package_bytes,
                plan.saving_percent(),
                plan.ops.len(),
            ),
            None => (0, 0, 0),
        };
        let changelog_items_zh = self
            .target_manifest
            .as_ref()
            .map(|m| m.changelog_zh_cn.clone())
            .unwrap_or_default();

        let rollback_slots = self
            .updater_state
            .rollback_slots
            .iter()
            .enumerate()
            .map(|(index, slot)| {
                let prefix_len = slot.manifest_sha256_hex.len().min(12);
                let prefix = slot.manifest_sha256_hex[..prefix_len].to_owned();
                RollbackSlotItemVm {
                    index,
                    version: slot.version.clone(),
                    manifest_sha256_prefix: prefix,
                    committed_epoch_secs: slot.committed_epoch_secs,
                    label_zh: format!("槽位 #{}：版本 {}", index + 1, slot.version),
                    is_confirmed_target: self.confirm_rollback_slot == Some(index),
                }
            })
            .collect();

        let can_apply_update = self.signature_status.is_verified()
            && matches!(
                self.updater_state.state,
                UpdateState::StagingApply | UpdateState::ReadyToRestart
            );

        let telemetry_consent_enabled =
            self.telemetry_consent == TelemetryConsentState::LocalExportOnly;
        let telemetry_consent_label_zh = match self.telemetry_consent {
            TelemetryConsentState::Denied => "未授权（默认拦截导出）".to_owned(),
            TelemetryConsentState::LocalExportOnly => "已授权仅本地脱敏导出".to_owned(),
        };

        let last_diagnostic_summary = self.last_bundle.as_ref().map(build_diagnostic_summary);

        ReleasePackageViewModel {
            current_version: self.updater_state.current_version.clone(),
            target_version: self.updater_state.pending_version.clone(),
            channel: self.updater_state.channel,
            channel_label_zh: self.updater_state.channel.label_zh_cn().to_owned(),
            state: self.updater_state.state,
            state_label_zh: self.updater_state.state.label_zh_cn().to_owned(),
            download_progress_permille: self.download_progress_permille,
            planned_download_bytes: self.updater_state.planned_download_bytes,
            full_package_bytes,
            delta_saving_percent,
            delta_op_count,
            signature_status: self.signature_status,
            signature_label_zh: self.signature_status.label_zh().to_owned(),
            signature_verified: self.signature_status.is_verified(),
            can_apply_update,
            changelog_items_zh,
            rollback_slots,
            confirm_rollback_slot: self.confirm_rollback_slot,
            telemetry_consent: self.telemetry_consent,
            telemetry_consent_enabled,
            telemetry_consent_label_zh,
            can_export_diagnostic: telemetry_consent_enabled,
            last_diagnostic_summary,
            last_error_zh: self.updater_state.last_error.clone(),
        }
    }
}

fn build_diagnostic_summary(bundle: &CrashTelemetryBundle) -> DiagnosticBundleSummaryVm {
    let audit = bundle.redaction_audit;
    let scrubbed_total_count = audit
        .paths_scrubbed
        .saturating_add(audit.usernames_scrubbed)
        .saturating_add(audit.secrets_scrubbed)
        .saturating_add(audit.media_names_scrubbed);
    let integrity_ok = verify_bundle_integrity(bundle);
    let status_label_zh = if integrity_ok {
        "脱敏诊断包校验通过".to_owned()
    } else {
        "脱敏诊断包校验异常".to_owned()
    };
    DiagnosticBundleSummaryVm {
        bundle_id: bundle.bundle_id.clone(),
        app_version: bundle.app_version.clone(),
        platform_label: bundle.platform_label.clone(),
        error_class: bundle.error_class.clone(),
        breadcrumb_count: bundle.breadcrumbs.len(),
        redaction_audit: audit,
        scrubbed_total_count,
        integrity_ok,
        status_label_zh,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use unbound_daw_core::release_package_updater::{FileDigestEntry, PlatformTarget};

    fn sha_fill(ch: char) -> String {
        std::iter::repeat_n(ch, 64).collect()
    }

    fn sample_manifest(
        version: &str,
        channel: ReleaseChannel,
        app_size: u64,
        app_hex_char: char,
    ) -> ReleaseBundleManifest {
        let mut files = BTreeMap::new();
        files.insert(
            "bin/unbound-daw".to_owned(),
            FileDigestEntry {
                relative_path: "bin/unbound-daw".to_owned(),
                size_bytes: app_size,
                sha256_hex: sha_fill(app_hex_char),
            },
        );
        files.insert(
            "assets/presets.bin".to_owned(),
            FileDigestEntry {
                relative_path: "assets/presets.bin".to_owned(),
                size_bytes: 100_000,
                sha256_hex: sha_fill('a'),
            },
        );
        ReleaseBundleManifest {
            version: version.to_owned(),
            channel,
            target: PlatformTarget::LinuxX86_64,
            published_epoch_secs: 1_700_000_000,
            min_compatible_version: "1.0.0".to_owned(),
            files,
            key_id: "release-key-2026".to_owned(),
            signature_hex: std::iter::repeat_n('0', 128).collect(),
            changelog_zh_cn: vec!["优化音频引擎稳定性".to_owned()],
        }
    }

    #[test]
    fn initial_state_is_fail_closed_and_chinese_copy() {
        let bridge = ReleasePackageBridge::new("1.0.0", ReleaseChannel::Stable);
        let vm = bridge.build_view_model();
        assert_eq!(vm.channel_label_zh, "稳定版");
        assert_eq!(vm.state_label_zh, "已是最新");
        assert_eq!(vm.signature_label_zh, "待验签");
        assert!(!vm.signature_verified);
        assert!(!vm.can_apply_update);
        assert!(!vm.telemetry_consent_enabled);
        assert!(!vm.can_export_diagnostic);
        assert_eq!(vm.telemetry_consent_label_zh, "未授权（默认拦截导出）");
        assert_eq!(vm.download_progress_permille, 0);
        assert!(vm.rollback_slots.is_empty());
    }

    #[test]
    fn channel_switch_resets_pending_delta_and_signature_state() {
        let mut bridge = ReleasePackageBridge::new("1.0.0", ReleaseChannel::Stable);
        bridge.set_current_manifest(sample_manifest(
            "1.0.0",
            ReleaseChannel::Stable,
            20_000,
            'b',
        ));
        assert!(bridge.begin_check().is_ok());
        assert!(
            bridge
                .stage_target_manifest(sample_manifest(
                    "1.1.0",
                    ReleaseChannel::Stable,
                    24_000,
                    'c'
                ))
                .is_ok()
        );
        bridge.set_download_progress_permille(640);
        assert_eq!(bridge.download_progress_permille(), 640);

        bridge.set_channel(ReleaseChannel::Preview);
        let vm = bridge.build_view_model();
        assert_eq!(vm.channel, ReleaseChannel::Preview);
        assert_eq!(vm.channel_label_zh, "预览版");
        assert_eq!(vm.download_progress_permille, 0);
        assert!(vm.target_version.is_none());
        assert_eq!(vm.planned_download_bytes, 0);
        assert_eq!(vm.signature_status, SignatureGateStatus::Unverified);

        bridge.set_channel(ReleaseChannel::LongTermSupport);
        assert_eq!(bridge.build_view_model().channel_label_zh, "长期支持版");
    }

    #[test]
    fn delta_patch_plan_and_progress_clamping() {
        let mut bridge = ReleasePackageBridge::new("1.0.0", ReleaseChannel::Stable);
        bridge.set_current_manifest(sample_manifest(
            "1.0.0",
            ReleaseChannel::Stable,
            20_000,
            'b',
        ));
        assert!(bridge.begin_check().is_ok());
        let plan_res = bridge.stage_target_manifest(sample_manifest(
            "1.0.1",
            ReleaseChannel::Stable,
            20_000,
            'd',
        ));
        assert!(plan_res.is_ok());
        if let Ok(plan) = plan_res {
            assert_eq!(plan.ops.len(), 1);
            assert!(plan.total_download_bytes < plan.full_package_bytes);
            assert!(plan.saving_percent() > 80);
        }

        bridge.set_download_progress_permille(1500);
        assert_eq!(bridge.download_progress_permille(), MAX_PROGRESS_PERMILLE);

        let vm = bridge.build_view_model();
        assert_eq!(vm.delta_op_count, 1);
        assert!(vm.delta_saving_percent > 80);
        assert_eq!(vm.state, UpdateState::DownloadingDelta);
        assert_eq!(vm.state_label_zh, "下载差分补丁中");
    }

    #[test]
    fn ed25519_gate_blocks_apply_when_unverified() {
        let mut bridge = ReleasePackageBridge::new("1.0.0", ReleaseChannel::Stable);
        assert!(bridge.begin_check().is_ok());
        assert!(
            bridge
                .stage_target_manifest(sample_manifest(
                    "1.2.0",
                    ReleaseChannel::Stable,
                    30_000,
                    'e'
                ))
                .is_ok()
        );
        assert!(bridge.mark_download_complete().is_ok());
        assert_eq!(
            bridge.complete_staging(),
            Err(ReleasePackageBridgeError::SignatureGateBlocked)
        );
        assert_eq!(
            bridge.commit_update(sha_fill('1'), 1_700_000_100),
            Err(ReleasePackageBridgeError::SignatureGateBlocked)
        );
    }

    #[test]
    fn ed25519_gate_rejects_unknown_and_revoked_key_and_rolls_back() {
        let mut ring = TrustedKeyRing::new();
        ring.revoke_key("release-key-2026");
        let mut bridge = ReleasePackageBridge::with_key_ring("1.0.0", ReleaseChannel::Stable, ring);
        assert!(bridge.begin_check().is_ok());
        assert!(
            bridge
                .stage_target_manifest(sample_manifest(
                    "1.2.0",
                    ReleaseChannel::Stable,
                    30_000,
                    'e'
                ))
                .is_ok()
        );
        assert!(bridge.mark_download_complete().is_ok());

        let res = bridge.verify_staged_signature(1_700_000_500);
        assert!(matches!(
            res,
            Err(ReleasePackageBridgeError::Updater(
                UpdaterError::RevokedKeyId { .. }
            ))
        ));
        let vm = bridge.build_view_model();
        assert_eq!(vm.signature_status, SignatureGateStatus::Rejected);
        assert_eq!(vm.signature_label_zh, "验签失败已拦截");
        assert_eq!(vm.state, UpdateState::RolledBack);
        assert!(!vm.can_apply_update);
        assert!(vm.last_error_zh.is_some());

        assert!(bridge.reset_to_idle().is_ok());
        bridge
            .trusted_keys_mut()
            .active_keys
            .remove("release-key-2026");
        bridge
            .trusted_keys_mut()
            .revoked_key_ids
            .remove("release-key-2026");
        assert!(bridge.begin_check().is_ok());
        assert!(
            bridge
                .stage_target_manifest(sample_manifest(
                    "1.2.1",
                    ReleaseChannel::Stable,
                    30_000,
                    'f'
                ))
                .is_ok()
        );
        assert!(bridge.mark_download_complete().is_ok());
        let unknown_res = bridge.verify_staged_signature(1_700_000_500);
        assert!(matches!(
            unknown_res,
            Err(ReleasePackageBridgeError::Updater(
                UpdaterError::UnknownKeyId { .. }
            ))
        ));
    }

    #[test]
    fn ed25519_gate_rejects_future_manifest() {
        let mut ring = TrustedKeyRing::new();
        ring.insert_active_key("release-key-2026", [1_u8; 32]);
        let mut bridge = ReleasePackageBridge::with_key_ring("1.0.0", ReleaseChannel::Stable, ring);
        assert!(bridge.begin_check().is_ok());
        assert!(
            bridge
                .stage_target_manifest(sample_manifest(
                    "1.3.0",
                    ReleaseChannel::Stable,
                    30_000,
                    'e'
                ))
                .is_ok()
        );
        assert!(bridge.mark_download_complete().is_ok());
        let res = bridge.verify_staged_signature(1_600_000_000);
        assert!(matches!(
            res,
            Err(ReleasePackageBridgeError::Updater(
                UpdaterError::ManifestFromFuture { .. }
            ))
        ));
        assert_eq!(bridge.signature_status(), SignatureGateStatus::Rejected);
    }

    #[test]
    fn verify_staged_signature_requires_target_manifest() {
        let mut bridge = ReleasePackageBridge::new("1.0.0", ReleaseChannel::Stable);
        assert_eq!(
            bridge.verify_staged_signature(1_700_000_500),
            Err(ReleasePackageBridgeError::MissingTargetManifest)
        );
    }

    #[test]
    fn rollback_slots_are_bounded_and_require_double_confirmation() {
        let mut bridge = ReleasePackageBridge::new("2.0.0", ReleaseChannel::Stable);
        for idx in 0..5_u64 {
            bridge.push_rollback_slot_for_history(RollbackSlot {
                version: format!("1.{idx}.0"),
                manifest_sha256_hex: sha_fill('c'),
                committed_epoch_secs: 1_700_000_000 + idx,
            });
        }
        let vm = bridge.build_view_model();
        assert_eq!(vm.rollback_slots.len(), MAX_BRIDGE_ROLLBACK_SLOTS);
        assert_eq!(vm.rollback_slots[0].version, "1.2.0");
        assert_eq!(vm.rollback_slots[2].version, "1.4.0");
        assert_eq!(vm.rollback_slots[0].manifest_sha256_prefix.len(), 12);

        assert_eq!(
            bridge.execute_confirmed_rollback(),
            Err(ReleasePackageBridgeError::RollbackConfirmationRequired)
        );
        assert_eq!(
            bridge.request_rollback_confirmation(9),
            Err(ReleasePackageBridgeError::RollbackSlotOutOfRange { slot_index: 9 })
        );

        assert!(bridge.request_rollback_confirmation(0).is_ok());
        assert_eq!(bridge.build_view_model().confirm_rollback_slot, Some(0));
        bridge.cancel_rollback_confirmation();
        assert!(bridge.build_view_model().confirm_rollback_slot.is_none());

        assert!(bridge.request_rollback_confirmation(0).is_ok());
        let next = bridge.execute_confirmed_rollback();
        assert_eq!(next, Ok(UpdateState::RolledBack));
        assert_eq!(bridge.updater_state().current_version, "1.2.0");
        assert_eq!(bridge.build_view_model().rollback_slots.len(), 2);
    }

    #[test]
    fn rollback_latest_slot_uses_state_machine_transition() {
        let mut bridge = ReleasePackageBridge::new("1.5.0", ReleaseChannel::Stable);
        bridge.push_rollback_slot_for_history(RollbackSlot {
            version: "1.4.0".to_owned(),
            manifest_sha256_hex: sha_fill('9'),
            committed_epoch_secs: 1_700_000_100,
        });
        assert!(bridge.request_rollback_confirmation(0).is_ok());
        let err = bridge.execute_confirmed_rollback();
        assert!(matches!(
            err,
            Err(ReleasePackageBridgeError::Updater(
                UpdaterError::InvalidStateTransition { .. }
            ))
        ));
    }

    #[test]
    fn diagnostic_export_fails_closed_when_unauthorized() {
        let mut bridge = ReleasePackageBridge::new("1.0.0", ReleaseChannel::Stable);
        bridge.record_breadcrumb(100, "audio", "INIT", "启动音频引擎");
        let res = bridge.export_diagnostic_bundle(BTreeMap::new(), BTreeMap::new(), "AudioError");
        assert_eq!(
            res,
            Err(ReleasePackageBridgeError::TelemetryConsentRequired)
        );
        assert!(bridge.last_bundle().is_none());
        assert!(bridge.verify_last_bundle_integrity().is_none());
    }

    #[test]
    fn diagnostic_export_scrubs_sensitive_tokens_and_verifies_integrity() {
        let mut bridge = ReleasePackageBridge::new("1.0.0", ReleaseChannel::Stable);
        bridge.set_telemetry_consent(TelemetryConsentState::LocalExportOnly);
        bridge.set_redaction_policy(RedactionPolicy {
            home_dir_tokens: vec!["/home/studio-user".to_owned()],
            username_tokens: vec!["studio-user".to_owned()],
            secret_prefixes: vec!["Bearer ".to_owned()],
            redact_audio_filenames: true,
        });
        bridge.record_breadcrumb(
            250,
            "sync",
            "UPLOAD",
            "读取 /home/studio-user/secret_mix.wav 携带 Bearer abc123",
        );

        let mut dsp_digest = BTreeMap::new();
        dsp_digest.insert("sample_rate".to_owned(), "48000".to_owned());
        let mut ui_digest = BTreeMap::new();
        ui_digest.insert("theme".to_owned(), "Dark".to_owned());

        let summary_res = bridge.export_diagnostic_bundle(dsp_digest, ui_digest, "ExportTimeout");
        assert!(summary_res.is_ok());
        if let Ok(summary) = summary_res {
            assert!(summary.integrity_ok);
            assert_eq!(summary.breadcrumb_count, 1);
            assert!(summary.scrubbed_total_count >= 3);
            assert_eq!(summary.status_label_zh, "脱敏诊断包校验通过");
        }
        assert_eq!(bridge.verify_last_bundle_integrity(), Some(true));
        if let Some(bundle) = bridge.last_bundle() {
            let detail = &bundle.breadcrumbs[0].detail_redacted;
            assert!(!detail.contains("abc123"));
            assert!(!detail.contains("secret_mix.wav"));
            assert!(!detail.contains("studio-user"));
        }

        let vm = bridge.build_view_model();
        assert!(vm.can_export_diagnostic);
        assert_eq!(vm.telemetry_consent_label_zh, "已授权仅本地脱敏导出");
        assert!(vm.last_diagnostic_summary.is_some());
    }

    #[test]
    fn diagnostic_export_and_no_update_check_handle_edge_cases() {
        let mut bridge = ReleasePackageBridge::new("1.0.0", ReleaseChannel::Stable);
        assert!(bridge.begin_check().is_ok());
        assert_eq!(bridge.finish_check_no_update(), Ok(UpdateState::Idle));

        bridge.set_telemetry_consent(TelemetryConsentState::LocalExportOnly);
        let res = bridge.export_diagnostic_bundle(BTreeMap::new(), BTreeMap::new(), "   ");
        assert!(matches!(
            res,
            Err(ReleasePackageBridgeError::Telemetry(
                TelemetryBundleError::EmptyErrorClass
            ))
        ));
    }
}
