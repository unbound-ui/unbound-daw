use serde::{Deserialize, Serialize};

use crate::release_package_updater::error::UpdaterError;
use crate::release_package_updater::manifest::{MAX_ROLLBACK_SLOTS, ReleaseChannel};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum UpdateState {
    Idle,
    Checking,
    DownloadingDelta,
    VerifyingSignature,
    StagingApply,
    ReadyToRestart,
    Committed,
    RolledBack,
}

impl UpdateState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Checking => "checking",
            Self::DownloadingDelta => "downloading_delta",
            Self::VerifyingSignature => "verifying_signature",
            Self::StagingApply => "staging_apply",
            Self::ReadyToRestart => "ready_to_restart",
            Self::Committed => "committed",
            Self::RolledBack => "rolled_back",
        }
    }

    pub fn label_zh_cn(self) -> &'static str {
        match self {
            Self::Idle => "已是最新",
            Self::Checking => "检查更新中",
            Self::DownloadingDelta => "下载差分补丁中",
            Self::VerifyingSignature => "验证签名中",
            Self::StagingApply => "预应用补丁中",
            Self::ReadyToRestart => "待重启生效",
            Self::Committed => "已提交",
            Self::RolledBack => "已回滚",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct RollbackSlot {
    pub version: String,
    pub manifest_sha256_hex: String,
    pub committed_epoch_secs: u64,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct UpdaterStateSnapshot {
    pub current_version: String,
    pub channel: ReleaseChannel,
    pub state: UpdateState,
    pub pending_version: Option<String>,
    pub planned_download_bytes: u64,
    pub rollback_slots: Vec<RollbackSlot>,
    pub last_error: Option<String>,
}

impl UpdaterStateSnapshot {
    pub fn new(current_version: impl Into<String>, channel: ReleaseChannel) -> Self {
        Self {
            current_version: current_version.into(),
            channel,
            state: UpdateState::Idle,
            pending_version: None,
            planned_download_bytes: 0,
            rollback_slots: Vec::new(),
            last_error: None,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum UpdaterEvent {
    StartCheck,
    NoUpdateAvailable,
    UpdateAvailable {
        target_version: String,
        planned_download_bytes: u64,
    },
    DownloadComplete,
    SignatureVerified,
    StagingComplete,
    CommitApplied {
        previous_manifest_sha256: String,
        committed_epoch_secs: u64,
    },
    StepFailed {
        reason: String,
    },
    RollbackRequested,
    ResetToIdle,
}

impl UpdaterEvent {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::StartCheck => "start_check",
            Self::NoUpdateAvailable => "no_update_available",
            Self::UpdateAvailable { .. } => "update_available",
            Self::DownloadComplete => "download_complete",
            Self::SignatureVerified => "signature_verified",
            Self::StagingComplete => "staging_complete",
            Self::CommitApplied { .. } => "commit_applied",
            Self::StepFailed { .. } => "step_failed",
            Self::RollbackRequested => "rollback_requested",
            Self::ResetToIdle => "reset_to_idle",
        }
    }
}

pub fn advance_update_state(
    state: &mut UpdaterStateSnapshot,
    event: UpdaterEvent,
) -> Result<UpdateState, UpdaterError> {
    let next = match (state.state, event) {
        (UpdateState::Idle, UpdaterEvent::StartCheck) => {
            state.last_error = None;
            UpdateState::Checking
        }
        (UpdateState::Checking, UpdaterEvent::NoUpdateAvailable) => {
            state.pending_version = None;
            state.planned_download_bytes = 0;
            UpdateState::Idle
        }
        (
            UpdateState::Checking,
            UpdaterEvent::UpdateAvailable {
                target_version,
                planned_download_bytes,
            },
        ) => {
            state.pending_version = Some(target_version);
            state.planned_download_bytes = planned_download_bytes;
            state.last_error = None;
            UpdateState::DownloadingDelta
        }
        (UpdateState::DownloadingDelta, UpdaterEvent::DownloadComplete) => {
            UpdateState::VerifyingSignature
        }
        (UpdateState::VerifyingSignature, UpdaterEvent::SignatureVerified) => {
            UpdateState::StagingApply
        }
        (UpdateState::StagingApply, UpdaterEvent::StagingComplete) => UpdateState::ReadyToRestart,
        (
            UpdateState::ReadyToRestart,
            UpdaterEvent::CommitApplied {
                previous_manifest_sha256,
                committed_epoch_secs,
            },
        ) => {
            let previous_version = state.current_version.clone();
            push_rollback_slot(
                &mut state.rollback_slots,
                RollbackSlot {
                    version: previous_version,
                    manifest_sha256_hex: previous_manifest_sha256,
                    committed_epoch_secs,
                },
            );
            if let Some(target_version) = state.pending_version.take() {
                state.current_version = target_version;
            }
            state.planned_download_bytes = 0;
            state.last_error = None;
            UpdateState::Committed
        }
        (UpdateState::Committed | UpdateState::RolledBack, UpdaterEvent::ResetToIdle) => {
            state.pending_version = None;
            state.planned_download_bytes = 0;
            UpdateState::Idle
        }
        (
            UpdateState::Checking
            | UpdateState::DownloadingDelta
            | UpdateState::VerifyingSignature
            | UpdateState::StagingApply
            | UpdateState::ReadyToRestart,
            UpdaterEvent::StepFailed { reason },
        ) => {
            state.pending_version = None;
            state.planned_download_bytes = 0;
            state.last_error = Some(reason);
            UpdateState::RolledBack
        }
        (
            UpdateState::StagingApply | UpdateState::ReadyToRestart | UpdateState::Committed,
            UpdaterEvent::RollbackRequested,
        ) => {
            let Some(slot) = state.rollback_slots.pop() else {
                return Err(UpdaterError::NoRollbackSlotAvailable);
            };
            state.current_version = slot.version;
            state.pending_version = None;
            state.planned_download_bytes = 0;
            UpdateState::RolledBack
        }
        (current, ev) => {
            return Err(UpdaterError::InvalidStateTransition {
                state: current.as_str().to_owned(),
                event: ev.as_str().to_owned(),
            });
        }
    };

    state.state = next;
    Ok(next)
}

fn push_rollback_slot(slots: &mut Vec<RollbackSlot>, slot: RollbackSlot) {
    slots.push(slot);
    if slots.len() > MAX_ROLLBACK_SLOTS {
        let excess = slots.len() - MAX_ROLLBACK_SLOTS;
        slots.drain(0..excess);
    }
}
