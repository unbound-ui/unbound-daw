use unbound_daw_core::bus::{Actor, Command};
use unbound_daw_core::diff::DiffOverlaySnapshot;
use unbound_daw_core::id::ProjectRevision;
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::preview::PreviewSlot;

use crate::bridge::ShellEngineBridge;
use crate::bridge::types::{BridgeError, CollabStatusSummary};

pub(crate) fn actor_label(actor: Actor) -> String {
    match actor {
        Actor::Human => "human".to_string(),
        Actor::Agent => "agent".to_string(),
    }
}

impl ShellEngineBridge {
    pub(crate) fn build_collab_status(&self) -> CollabStatusSummary {
        if let Some(session) = self.host.active_preview() {
            let diff = session.detailed_diff().clone();
            let pending = diff
                .summary
                .total_field_changes
                .max(diff.entity_changes.len())
                .max(1);
            let slot_label = match session.active_slot() {
                PreviewSlot::BaselineA => "基线 A",
                PreviewSlot::CandidateB => "候选 B",
            };
            let text = format!(
                "待审 {} 项变更 · 当前试听 {}（基线版本 {}）",
                pending,
                slot_label,
                session.base_revision().get()
            );
            CollabStatusSummary {
                preview_active: true,
                active_slot: Some(session.active_slot()),
                pending_changes: pending,
                base_revision: Some(session.base_revision().get()),
                diff_summary_text: text,
                last_detailed_diff: Some(diff),
            }
        } else if let Some(diff) = &self.last_collab_diff {
            let changes = diff
                .summary
                .total_field_changes
                .max(diff.entity_changes.len());
            CollabStatusSummary {
                preview_active: false,
                active_slot: None,
                pending_changes: 0,
                base_revision: Some(diff.before_revision.get()),
                diff_summary_text: format!(
                    "最近协同变更：{} 项字段更新（版本 {} -> {}）",
                    changes,
                    diff.before_revision.get(),
                    diff.after_revision.get()
                ),
                last_detailed_diff: Some(diff.clone()),
            }
        } else {
            CollabStatusSummary {
                preview_active: false,
                active_slot: None,
                pending_changes: 0,
                base_revision: None,
                diff_summary_text: "智能协同就绪：暂无待审变更".to_string(),
                last_detailed_diff: None,
            }
        }
    }

    pub(crate) fn build_diff_overlay(&self) -> Option<DiffOverlaySnapshot> {
        self.host
            .preview_diff_overlay()
            .or_else(|| {
                self.host
                    .active_audio_to_patch_snapshot()
                    .and_then(|snap| snap.diff_overlay)
            })
            .or_else(|| {
                self.host
                    .active_automix_snapshot()
                    .and_then(|snap| snap.diff_overlay)
            })
    }

    pub(crate) fn collab_begin_preview_impl(
        &mut self,
        label: &str,
        commands: Vec<Command>,
    ) -> Result<CollabStatusSummary, BridgeError> {
        let title =
            NonEmptyString::new(label).map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        let _ = self.host.preview_begin(title, commands, None)?;
        self.last_actor = Some(Actor::Agent);
        self.sync_after_mutation(true, true)?;
        Ok(self.build_collab_status())
    }

    pub(crate) fn collab_switch_preview_slot_impl(
        &mut self,
        slot: PreviewSlot,
    ) -> Result<CollabStatusSummary, BridgeError> {
        let _ = self.host.preview_switch_slot(slot)?;
        self.sync_after_mutation(true, true)?;
        Ok(self.build_collab_status())
    }

    pub(crate) fn collab_commit_preview_impl(
        &mut self,
    ) -> Result<CollabStatusSummary, BridgeError> {
        let diff = self
            .host
            .active_preview()
            .map(|s| s.detailed_diff().clone());
        let _ = self.host.preview_commit()?;
        self.last_collab_diff = diff;
        self.last_actor = Some(Actor::Agent);
        self.sync_after_mutation(true, true)?;
        Ok(self.build_collab_status())
    }

    pub(crate) fn collab_discard_preview_impl(
        &mut self,
    ) -> Result<CollabStatusSummary, BridgeError> {
        let _ = self.host.preview_discard()?;
        self.sync_after_mutation(true, true)?;
        Ok(self.build_collab_status())
    }

    pub(crate) fn collab_rollback_to_revision_impl(
        &mut self,
        target_revision: u64,
    ) -> Result<CollabStatusSummary, BridgeError> {
        if self.host.active_preview().is_some() {
            let _ = self.host.preview_discard()?;
        }
        let label = NonEmptyString::new("一键回滚协同变更")
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        let _ = self
            .host
            .history_rollback_to_revision(ProjectRevision::new(target_revision), label)?;
        self.last_actor = Some(Actor::Human);
        self.sync_after_mutation(true, true)?;
        Ok(self.build_collab_status())
    }
}
