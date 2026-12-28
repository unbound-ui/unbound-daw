use std::fs;
use std::path::{Component, Path};

use serde::{Deserialize, Serialize};
use unbound_daw_core::autosave::{AutosaveManifest, detect_recovery_candidate, fnv1a_64};
use unbound_daw_core::persistence::load_file;
use unbound_daw_dsp::registry::DspNodeRegistry;

use crate::error::McpError;

const MANIFEST_FILE_NAME: &str = "manifest.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecoveryAuditStatus {
    Healthy,
    RecoveryAvailable,
    Degraded,
    Corrupt,
    Missing,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectFileAudit {
    pub path: String,
    pub exists: bool,
    pub readable: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub byte_len: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub revision: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub track_count: Option<usize>,
    pub warning_count: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutosaveSlotAudit {
    pub slot_id: u64,
    pub sequence: u64,
    pub project_revision: u64,
    pub relative_file_name: String,
    pub exists: bool,
    pub checksum_ok: bool,
    pub schema_valid: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutosaveAuditSummary {
    pub dir: String,
    pub exists: bool,
    pub manifest_found: bool,
    pub manifest_valid: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub manifest_version: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clean_shutdown: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_clean_revision: Option<u64>,
    pub total_slots: usize,
    pub valid_slots: usize,
    pub corrupt_slots: usize,
    pub recovery_ready: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub candidate_slot_id: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub candidate_revision: Option<u64>,
    pub slots: Vec<AutosaveSlotAudit>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecoveryAuditReport {
    pub status: RecoveryAuditStatus,
    pub read_only: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project_file: Option<ProjectFileAudit>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub autosave: Option<AutosaveAuditSummary>,
    pub recommendations: Vec<String>,
}

fn validate_audit_path(path: &Path, field: &str) -> Result<(), McpError> {
    if path.as_os_str().is_empty() {
        return Err(McpError::invalid_field(field, "path must not be empty"));
    }
    for component in path.components() {
        if matches!(component, Component::ParentDir) {
            return Err(McpError::invalid_field(
                field,
                "path must not contain parent directory traversal ('..')",
            ));
        }
    }
    Ok(())
}

fn audit_project_file(path: &Path, registry: &DspNodeRegistry) -> ProjectFileAudit {
    let display = path.to_string_lossy().to_string();
    if !path.exists() {
        return ProjectFileAudit {
            path: display,
            exists: false,
            readable: false,
            byte_len: None,
            project_name: None,
            revision: None,
            track_count: None,
            warning_count: 0,
            error: Some("project file does not exist".to_string()),
        };
    }

    let byte_len = fs::metadata(path).ok().map(|m| m.len());
    match load_file(path, registry) {
        Ok(outcome) => ProjectFileAudit {
            path: display,
            exists: true,
            readable: true,
            byte_len,
            project_name: Some(outcome.project.name.as_str().to_string()),
            revision: Some(outcome.project.revision.get()),
            track_count: Some(outcome.project.tracks.len()),
            warning_count: outcome.warnings.len(),
            error: None,
        },
        Err(err) => ProjectFileAudit {
            path: display,
            exists: true,
            readable: false,
            byte_len,
            project_name: None,
            revision: None,
            track_count: None,
            warning_count: 0,
            error: Some(err.to_string()),
        },
    }
}

fn is_safe_relative_name(name: &str) -> bool {
    let p = Path::new(name);
    !name.is_empty()
        && !p.is_absolute()
        && p.components().all(|c| matches!(c, Component::Normal(_)))
}

fn audit_autosave_dir(dir: &Path, registry: &DspNodeRegistry) -> AutosaveAuditSummary {
    let display = dir.to_string_lossy().to_string();
    if !dir.exists() {
        return AutosaveAuditSummary {
            dir: display,
            exists: false,
            manifest_found: false,
            manifest_valid: false,
            manifest_version: None,
            clean_shutdown: None,
            last_clean_revision: None,
            total_slots: 0,
            valid_slots: 0,
            corrupt_slots: 0,
            recovery_ready: false,
            candidate_slot_id: None,
            candidate_revision: None,
            slots: Vec::new(),
            error: Some("autosave directory does not exist".to_string()),
        };
    }

    let manifest_path = dir.join(MANIFEST_FILE_NAME);
    if !manifest_path.exists() {
        return AutosaveAuditSummary {
            dir: display,
            exists: true,
            manifest_found: false,
            manifest_valid: false,
            manifest_version: None,
            clean_shutdown: None,
            last_clean_revision: None,
            total_slots: 0,
            valid_slots: 0,
            corrupt_slots: 0,
            recovery_ready: false,
            candidate_slot_id: None,
            candidate_revision: None,
            slots: Vec::new(),
            error: Some("manifest.json not found".to_string()),
        };
    }

    let manifest_content = match fs::read_to_string(&manifest_path) {
        Ok(content) => content,
        Err(err) => {
            return AutosaveAuditSummary {
                dir: display,
                exists: true,
                manifest_found: true,
                manifest_valid: false,
                manifest_version: None,
                clean_shutdown: None,
                last_clean_revision: None,
                total_slots: 0,
                valid_slots: 0,
                corrupt_slots: 0,
                recovery_ready: false,
                candidate_slot_id: None,
                candidate_revision: None,
                slots: Vec::new(),
                error: Some(format!("failed to read manifest.json: {err}")),
            };
        }
    };

    let manifest: AutosaveManifest = match serde_json::from_str(&manifest_content) {
        Ok(parsed) => parsed,
        Err(err) => {
            return AutosaveAuditSummary {
                dir: display,
                exists: true,
                manifest_found: true,
                manifest_valid: false,
                manifest_version: None,
                clean_shutdown: None,
                last_clean_revision: None,
                total_slots: 0,
                valid_slots: 0,
                corrupt_slots: 0,
                recovery_ready: false,
                candidate_slot_id: None,
                candidate_revision: None,
                slots: Vec::new(),
                error: Some(format!("invalid manifest.json: {err}")),
            };
        }
    };

    let mut slots = Vec::with_capacity(manifest.slots.len());
    let mut valid_slots = 0usize;
    let mut corrupt_slots = 0usize;

    for slot in &manifest.slots {
        if !is_safe_relative_name(&slot.relative_file_name) {
            corrupt_slots += 1;
            slots.push(AutosaveSlotAudit {
                slot_id: slot.slot_id,
                sequence: slot.sequence,
                project_revision: slot.project_revision.get(),
                relative_file_name: slot.relative_file_name.clone(),
                exists: false,
                checksum_ok: false,
                schema_valid: false,
                error: Some("invalid slot relative path".to_string()),
            });
            continue;
        }

        let slot_path = dir.join(&slot.relative_file_name);
        if !slot_path.exists() {
            corrupt_slots += 1;
            slots.push(AutosaveSlotAudit {
                slot_id: slot.slot_id,
                sequence: slot.sequence,
                project_revision: slot.project_revision.get(),
                relative_file_name: slot.relative_file_name.clone(),
                exists: false,
                checksum_ok: false,
                schema_valid: false,
                error: Some("slot file missing".to_string()),
            });
            continue;
        }

        let bytes = match fs::read(&slot_path) {
            Ok(data) => data,
            Err(err) => {
                corrupt_slots += 1;
                slots.push(AutosaveSlotAudit {
                    slot_id: slot.slot_id,
                    sequence: slot.sequence,
                    project_revision: slot.project_revision.get(),
                    relative_file_name: slot.relative_file_name.clone(),
                    exists: true,
                    checksum_ok: false,
                    schema_valid: false,
                    error: Some(format!("failed to read slot file: {err}")),
                });
                continue;
            }
        };

        let checksum_ok =
            bytes.len() as u64 == slot.byte_len && fnv1a_64(&bytes) == slot.fnv1a_64_checksum;
        let load_res = load_file(&slot_path, registry);
        let schema_valid = load_res.is_ok();
        let error = if !checksum_ok {
            Some("checksum or length mismatch".to_string())
        } else {
            load_res.err().map(|e| e.to_string())
        };

        if checksum_ok && schema_valid {
            valid_slots += 1;
        } else {
            corrupt_slots += 1;
        }

        slots.push(AutosaveSlotAudit {
            slot_id: slot.slot_id,
            sequence: slot.sequence,
            project_revision: slot.project_revision.get(),
            relative_file_name: slot.relative_file_name.clone(),
            exists: true,
            checksum_ok,
            schema_valid,
            error,
        });
    }

    let candidate = detect_recovery_candidate(dir, registry).ok().flatten();
    let (recovery_ready, candidate_slot_id, candidate_revision) = match candidate {
        Some(c) => (true, Some(c.slot_id), Some(c.project_revision.get())),
        None => (false, None, None),
    };

    AutosaveAuditSummary {
        dir: display,
        exists: true,
        manifest_found: true,
        manifest_valid: true,
        manifest_version: Some(manifest.manifest_version),
        clean_shutdown: Some(manifest.clean_shutdown),
        last_clean_revision: manifest.last_clean_revision.map(|r| r.get()),
        total_slots: manifest.slots.len(),
        valid_slots,
        corrupt_slots,
        recovery_ready,
        candidate_slot_id,
        candidate_revision,
        slots,
        error: None,
    }
}

pub fn audit_recovery(
    project_path: Option<&Path>,
    autosave_dir: Option<&Path>,
    registry: &DspNodeRegistry,
) -> Result<RecoveryAuditReport, McpError> {
    if project_path.is_none() && autosave_dir.is_none() {
        return Err(McpError::invalid_params(
            "at least one of project_path or autosave_dir must be provided",
        ));
    }
    if let Some(p) = project_path {
        validate_audit_path(p, "project_path")?;
    }
    if let Some(d) = autosave_dir {
        validate_audit_path(d, "autosave_dir")?;
    }

    let project_file = project_path.map(|p| audit_project_file(p, registry));
    let autosave = autosave_dir.map(|d| audit_autosave_dir(d, registry));

    let mut recommendations = Vec::new();
    let mut has_corrupt = false;
    let mut has_degraded = false;
    let mut has_recovery = false;
    let mut all_missing = true;

    if let Some(ref pf) = project_file {
        if pf.exists {
            all_missing = false;
            if !pf.readable {
                has_corrupt = true;
                recommendations.push(
                    "Project file is unreadable or corrupt; recover from the latest valid autosave slot.".to_string(),
                );
            } else if pf.warning_count > 0 {
                has_degraded = true;
                recommendations.push(format!(
                    "Project file loaded with {} unknown-field warning(s); consider re-saving with current schema.",
                    pf.warning_count
                ));
            }
        } else {
            recommendations.push("Project file path does not exist.".to_string());
        }
    }

    if let Some(ref asv) = autosave {
        if asv.exists {
            all_missing = false;
            if !asv.manifest_valid {
                has_corrupt = true;
                recommendations.push(
                    "Autosave manifest is missing or corrupt; inspect raw backup files before overwriting.".to_string(),
                );
            } else {
                if asv.corrupt_slots > 0 {
                    has_degraded = true;
                    recommendations.push(format!(
                        "{} autosave slot(s) failed integrity verification; retain only valid slots.",
                        asv.corrupt_slots
                    ));
                }
                if asv.recovery_ready {
                    has_recovery = true;
                    if let (Some(slot_id), Some(rev)) =
                        (asv.candidate_slot_id, asv.candidate_revision)
                    {
                        recommendations.push(format!(
                            "Safe recovery candidate available: slot {slot_id} (revision {rev})."
                        ));
                    }
                }
            }
        } else {
            recommendations.push("Autosave directory does not exist.".to_string());
        }
    }

    let status = if all_missing {
        RecoveryAuditStatus::Missing
    } else if has_recovery {
        RecoveryAuditStatus::RecoveryAvailable
    } else if has_corrupt {
        RecoveryAuditStatus::Corrupt
    } else if has_degraded {
        RecoveryAuditStatus::Degraded
    } else {
        RecoveryAuditStatus::Healthy
    };

    if status == RecoveryAuditStatus::Healthy && recommendations.is_empty() {
        recommendations
            .push("All audited persistence files and autosave metadata are healthy.".to_string());
    }

    Ok(RecoveryAuditReport {
        status,
        read_only: true,
        project_file,
        autosave,
        recommendations,
    })
}
