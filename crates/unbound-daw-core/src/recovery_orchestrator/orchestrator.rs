use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::autosave_runtime::{
    ProcessLivenessProbe, SESSION_LOCK_FILE_NAME, inspect_workspace_recovery,
};
use crate::patch::NodeRegistry;
use crate::project_doctor::{
    DiagnosticLevel, ProjectRepairReport, RepairOptions, repair_project_bytes,
};
use crate::recovery_orchestrator::types::{
    OrphanArtifactKind, OrphanCleanupOutcome, OrphanSnapshotCandidate, OrphanSnapshotItem,
    OrphanSnapshotPlan, OrphanSnapshotPolicy, RecoveryIssueCategory, RecoveryOrchestratorError,
    RecoveryWizardSnapshot, RepairComparisonView,
};

pub struct RecoveryOrchestrator;

impl RecoveryOrchestrator {
    #[must_use]
    pub fn build_repair_comparison(report: &ProjectRepairReport) -> RepairComparisonView {
        let degraded_node_count = report
            .findings
            .iter()
            .filter(|f| f.level == DiagnosticLevel::L3DomainValuesAndNodes)
            .count();

        RepairComparisonView {
            original_sha256: report.original_sha256.clone(),
            repaired_sha256: report.repaired_sha256.clone(),
            was_corrupted: report.was_corrupted,
            repaired: report.repaired,
            tracks_before: report.stats.tracks_total,
            tracks_after: report.stats.tracks_salvaged,
            clips_before: report.stats.clips_total,
            clips_after: report.stats.clips_salvaged,
            notes_before: report.stats.notes_total,
            notes_after: report.stats.notes_salvaged,
            audio_clips_before: report.stats.audio_clips_total,
            audio_clips_after: report.stats.audio_clips_salvaged,
            degraded_node_count,
            finding_count: report.findings.len(),
            salvage_ratio: report.stats.salvage_ratio,
            quarantine_backup_path: report
                .quarantine
                .as_ref()
                .map(|q| q.quarantine_path.clone()),
            quarantine_sha256: report.quarantine.as_ref().map(|q| q.sha256_hex.clone()),
        }
    }

    pub fn diagnose_and_compare_bytes(
        bytes: &[u8],
        registry: &dyn NodeRegistry,
        options: &RepairOptions,
    ) -> Result<RepairComparisonView, RecoveryOrchestratorError> {
        let output = repair_project_bytes(bytes, registry, options)?;
        Ok(Self::build_repair_comparison(&output.report))
    }

    #[must_use]
    pub fn plan_orphan_cleanup(
        candidates: &[OrphanSnapshotCandidate],
        protected_paths: &BTreeSet<PathBuf>,
        policy: OrphanSnapshotPolicy,
    ) -> OrphanSnapshotPlan {
        let mut protected_items = Vec::new();
        let mut eligible = Vec::new();
        let mut total_protected_bytes = 0_u64;

        for cand in candidates {
            let file_name = cand.path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if protected_paths.contains(&cand.path) || file_name == SESSION_LOCK_FILE_NAME {
                total_protected_bytes = total_protected_bytes.saturating_add(cand.byte_len);
                protected_items.push(OrphanSnapshotItem {
                    path: cand.path.clone(),
                    byte_len: cand.byte_len,
                    age_days: cand.age_days,
                    kind: cand.kind,
                    protected_reason: Some("活跃会话或最新健康基准帧受保护".to_string()),
                });
            } else {
                eligible.push(cand.clone());
            }
        }

        eligible.sort_by(|a, b| {
            b.age_days
                .cmp(&a.age_days)
                .then_with(|| a.path.cmp(&b.path))
        });

        let mut reclaimable_items = Vec::new();
        let mut total_reclaimable_bytes = 0_u64;
        let mut retained_bytes = total_protected_bytes;

        for cand in eligible {
            let over_age = cand.age_days > policy.max_retention_days;
            let would_exceed_quota =
                retained_bytes.saturating_add(cand.byte_len) > policy.max_total_bytes;
            if over_age || would_exceed_quota {
                total_reclaimable_bytes = total_reclaimable_bytes.saturating_add(cand.byte_len);
                reclaimable_items.push(OrphanSnapshotItem {
                    path: cand.path,
                    byte_len: cand.byte_len,
                    age_days: cand.age_days,
                    kind: cand.kind,
                    protected_reason: None,
                });
            } else {
                retained_bytes = retained_bytes.saturating_add(cand.byte_len);
                total_protected_bytes = total_protected_bytes.saturating_add(cand.byte_len);
                protected_items.push(OrphanSnapshotItem {
                    path: cand.path,
                    byte_len: cand.byte_len,
                    age_days: cand.age_days,
                    kind: cand.kind,
                    protected_reason: Some("保留窗口内快照".to_string()),
                });
            }
        }

        OrphanSnapshotPlan {
            reclaimable_items,
            protected_items,
            total_reclaimable_bytes,
            total_protected_bytes,
        }
    }

    pub fn execute_orphan_cleanup(
        plan: &OrphanSnapshotPlan,
    ) -> Result<OrphanCleanupOutcome, RecoveryOrchestratorError> {
        let mut removed_files = 0_usize;
        let mut reclaimed_bytes = 0_u64;
        for item in &plan.reclaimable_items {
            if item.protected_reason.is_some() {
                continue;
            }
            if item.path.exists() {
                fs::remove_file(&item.path)?;
                removed_files += 1;
                reclaimed_bytes = reclaimed_bytes.saturating_add(item.byte_len);
            }
        }
        Ok(OrphanCleanupOutcome {
            removed_files,
            reclaimed_bytes,
            protected_preserved: plan.protected_items.len(),
        })
    }

    pub fn inspect_workspace(
        workspace_dir: &Path,
        source_project_path: Option<&Path>,
        stale_timeout_ms: u64,
        now_unix_ms: u64,
        probe: &dyn ProcessLivenessProbe,
        policy: OrphanSnapshotPolicy,
    ) -> Result<RecoveryWizardSnapshot, RecoveryOrchestratorError> {
        let inspection = inspect_workspace_recovery(
            workspace_dir,
            source_project_path,
            stale_timeout_ms,
            now_unix_ms,
            probe,
        )?;

        let mut protected = BTreeSet::new();
        protected.insert(workspace_dir.join(SESSION_LOCK_FILE_NAME));
        if let Some(seq) = inspection.latest_healthy_seq {
            protected.insert(workspace_dir.join(format!("frame_{seq:06}.base.json")));
        }

        let candidates: Vec<OrphanSnapshotCandidate> = inspection
            .orphan_backups
            .iter()
            .map(|b| OrphanSnapshotCandidate {
                path: b.backup_path.clone(),
                byte_len: b.byte_len,
                age_days: policy.max_retention_days.saturating_add(1),
                kind: OrphanArtifactKind::OrphanBackup,
            })
            .collect();

        let orphan_plan = Self::plan_orphan_cleanup(&candidates, &protected, policy);
        let category = if inspection.needs_recovery {
            RecoveryIssueCategory::UncleanCrashSession
        } else if !orphan_plan.reclaimable_items.is_empty() {
            RecoveryIssueCategory::OrphanSnapshotsAvailable
        } else {
            RecoveryIssueCategory::CleanWorkspace
        };

        Ok(RecoveryWizardSnapshot {
            category,
            needs_recovery: inspection.needs_recovery,
            latest_healthy_seq: inspection.latest_healthy_seq,
            skipped_corrupt_frame_count: inspection.skipped_corrupt_frames.len(),
            repair_comparison: None,
            orphan_plan,
        })
    }
}
