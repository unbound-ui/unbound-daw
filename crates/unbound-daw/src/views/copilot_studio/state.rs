use std::collections::{BTreeMap, BTreeSet};

use unbound_app::prelude::{AppRuntime, Application};
use unbound_ui::math::Rect;
use unbound_ui::theme::ThemeKind;

use crate::views::copilot_studio::copy::{
    COPY_STATUS_ARMED, COPY_STATUS_COMMITTED, COPY_STATUS_DISCARDED, COPY_STATUS_EMPTY_PROMPT,
    COPY_STATUS_HARD_BLOCKED, COPY_STATUS_NO_SELECTION, COPY_STATUS_READY, COPY_STATUS_ROLLED_BACK,
    COPY_STATUS_SLOT_EMPTY, COPY_STATUS_WARN_REQUIRED, accomp_style_label, bass_pocket_label,
    format_dependency_linked_notice, harmony_texture_label, key_root_label,
    prompt_preset_instruction, scale_mode_label, time_signature_label,
};
use crate::views::copilot_studio::types::{
    AcousticMetricsDelta, AffectedChangeItem, AuditionSlot, BassPocketMode, ChangeTargetKind,
    ConfirmationStage, CopilotStudioAction, CopilotStudioError, CopilotStudioEvent,
    CopilotStudioLayoutRects, CopilotStudioTab, CopilotStudioViewportMetrics, DryRunProposal,
    HarmonyTexture, MixDoctorCategory, MixDoctorSuggestion, RiskLevel, SafetyGateStatus,
    SymbolicAccompConfig,
};

#[derive(Debug, Clone, PartialEq)]
pub struct CopilotStudioUiState {
    pub theme: ThemeKind,
    pub revision: u64,
    pub active_tab: CopilotStudioTab,
    pub prompt_draft: String,
    pub prompt_error: Option<String>,
    pub active_slot: AuditionSlot,
    pub proposals: BTreeMap<AuditionSlot, DryRunProposal>,
    pub selected_changes: BTreeMap<String, BTreeSet<String>>,
    pub last_auto_linked_items: Vec<String>,
    pub confirmation_stage: ConfirmationStage,
    pub pre_commit_snapshot_id: u64,
    pub last_committed_proposal_id: Option<String>,
    pub last_committed_items: Vec<String>,
    pub mix_doctor_filter: MixDoctorCategory,
    pub mix_doctor_suggestions: Vec<MixDoctorSuggestion>,
    pub accomp_config: SymbolicAccompConfig,
    pub status_message: String,
    pub event_log: Vec<CopilotStudioEvent>,
}

impl Default for CopilotStudioUiState {
    fn default() -> Self {
        Self {
            theme: ThemeKind::Dark,
            revision: 0,
            active_tab: CopilotStudioTab::Workspace,
            prompt_draft: String::new(),
            prompt_error: None,
            active_slot: AuditionSlot::Baseline,
            proposals: BTreeMap::new(),
            selected_changes: BTreeMap::new(),
            last_auto_linked_items: Vec::new(),
            confirmation_stage: ConfirmationStage::Idle,
            pre_commit_snapshot_id: 1,
            last_committed_proposal_id: None,
            last_committed_items: Vec::new(),
            mix_doctor_filter: MixDoctorCategory::All,
            mix_doctor_suggestions: Vec::new(),
            accomp_config: SymbolicAccompConfig::default(),
            status_message: String::from(COPY_STATUS_READY),
            event_log: Vec::new(),
        }
    }
}

impl CopilotStudioUiState {
    pub fn with_theme(theme: ThemeKind) -> Self {
        Self {
            theme,
            ..Self::default()
        }
    }

    pub fn active_proposal(&self) -> Option<&DryRunProposal> {
        self.proposals.get(&self.active_slot)
    }

    pub fn active_proposal_mut(&mut self) -> Option<&mut DryRunProposal> {
        self.proposals.get_mut(&self.active_slot)
    }

    pub fn selected_ids_for_proposal(&self, proposal_id: &str) -> BTreeSet<String> {
        self.selected_changes
            .get(proposal_id)
            .cloned()
            .unwrap_or_default()
    }

    pub fn active_selection_summary(&self) -> (usize, usize, usize) {
        let Some(proposal) = self.active_proposal() else {
            return (0, 0, 0);
        };
        let selected = self.selected_ids_for_proposal(&proposal.proposal_id);
        let tracks: BTreeSet<u32> = proposal
            .changes
            .iter()
            .filter(|item| selected.contains(&item.item_id))
            .map(|item| item.track_id)
            .collect();
        (selected.len(), proposal.changes.len(), tracks.len())
    }

    pub fn active_effective_risk(&self) -> RiskLevel {
        let Some(proposal) = self.active_proposal() else {
            return RiskLevel::Low;
        };
        let selected = self.selected_ids_for_proposal(&proposal.proposal_id);
        proposal.effective_risk_for_selection(&selected)
    }

    pub fn can_rollback(&self) -> bool {
        self.confirmation_stage == ConfirmationStage::Committed || !self.proposals.is_empty()
    }

    pub fn filtered_mix_doctor_suggestions(&self) -> Vec<&MixDoctorSuggestion> {
        self.mix_doctor_suggestions
            .iter()
            .filter(|item| {
                self.mix_doctor_filter == MixDoctorCategory::All
                    || item.category == self.mix_doctor_filter
            })
            .collect()
    }

    pub fn selected_mix_doctor_count(&self) -> usize {
        self.mix_doctor_suggestions
            .iter()
            .filter(|item| item.selected)
            .count()
    }

    pub fn insert_proposal(&mut self, proposal: DryRunProposal) {
        let all_ids: BTreeSet<String> = proposal
            .changes
            .iter()
            .map(|item| item.item_id.clone())
            .collect();
        let slot = proposal.slot;
        let id = proposal.proposal_id.clone();
        self.selected_changes.insert(id, all_ids);
        self.proposals.insert(slot, proposal);
        self.active_slot = slot;
        self.confirmation_stage = ConfirmationStage::PreviewReady;
        self.last_auto_linked_items.clear();
        self.bump_revision();
    }

    pub fn apply_action(
        &mut self,
        action: CopilotStudioAction,
    ) -> Result<Option<CopilotStudioEvent>, CopilotStudioError> {
        match action {
            CopilotStudioAction::SelectTab(tab) => {
                if self.active_tab == tab {
                    return Ok(None);
                }
                self.active_tab = tab;
                self.bump_revision();
                let event = CopilotStudioEvent::TabChanged(tab);
                self.event_log.push(event.clone());
                Ok(Some(event))
            }
            CopilotStudioAction::UpdatePromptDraft(text) => {
                self.prompt_draft = text;
                if !self.prompt_draft.trim().is_empty() {
                    self.prompt_error = None;
                }
                self.bump_revision();
                Ok(None)
            }
            CopilotStudioAction::ApplyPromptPreset(preset) => {
                self.prompt_draft = String::from(prompt_preset_instruction(preset));
                self.prompt_error = None;
                self.bump_revision();
                Ok(None)
            }
            CopilotStudioAction::ClearPromptDraft => {
                self.prompt_draft.clear();
                self.prompt_error = None;
                self.bump_revision();
                Ok(None)
            }
            CopilotStudioAction::SubmitPromptDryRun => self.handle_submit_prompt_dry_run(),
            CopilotStudioAction::SwitchAuditionSlot(slot) => self.handle_switch_slot(slot),
            CopilotStudioAction::HandleShortcutDigit(digit) => {
                let Some(slot) = AuditionSlot::from_shortcut_digit(digit) else {
                    return Ok(None);
                };
                self.handle_switch_slot(slot)
            }
            CopilotStudioAction::ToggleChangeItem(item_id) => self.handle_toggle_change(&item_id),
            CopilotStudioAction::ToggleTrackChanges(track_id) => self.handle_toggle_track(track_id),
            CopilotStudioAction::SelectAllChanges => self.handle_select_all_changes(),
            CopilotStudioAction::ClearAllChanges => self.handle_clear_all_changes(),
            CopilotStudioAction::AcknowledgeSoftWarning(acked) => {
                self.handle_acknowledge_soft_warning(acked)
            }
            CopilotStudioAction::ArmStepConfirmation => self.handle_arm_step_confirmation(),
            CopilotStudioAction::CancelStepConfirmation => self.handle_cancel_step_confirmation(),
            CopilotStudioAction::ConfirmCommitSelected => self.handle_confirm_commit(),
            CopilotStudioAction::TriggerOneClickRollback => self.handle_one_click_rollback(),
            CopilotStudioAction::FilterMixDoctorCategory(category) => {
                self.mix_doctor_filter = category;
                self.bump_revision();
                Ok(None)
            }
            CopilotStudioAction::ToggleMixDoctorSuggestion(prescription_id) => {
                let Some(item) = self
                    .mix_doctor_suggestions
                    .iter_mut()
                    .find(|s| s.prescription_id == prescription_id)
                else {
                    return Err(CopilotStudioError::ItemNotFound(prescription_id));
                };
                item.selected = !item.selected;
                self.bump_revision();
                Ok(None)
            }
            CopilotStudioAction::StageSelectedMixDoctorPrescriptions => {
                self.handle_stage_mix_doctor()
            }
            CopilotStudioAction::SetAccompStyle(style) => {
                self.accomp_config.style = style;
                self.bump_revision();
                Ok(None)
            }
            CopilotStudioAction::SetHarmonyTexture(texture) => {
                self.accomp_config.texture = texture;
                self.bump_revision();
                Ok(None)
            }
            CopilotStudioAction::SetBassPocketMode(mode) => {
                self.accomp_config.bass_mode = mode;
                self.bump_revision();
                Ok(None)
            }
            CopilotStudioAction::SetMusicalKeyRoot(root) => {
                self.accomp_config.key_root = root;
                self.bump_revision();
                Ok(None)
            }
            CopilotStudioAction::SetMusicalScaleMode(mode) => {
                self.accomp_config.scale_mode = mode;
                self.bump_revision();
                Ok(None)
            }
            CopilotStudioAction::SetTimeSignature(meter) => {
                self.accomp_config.time_signature = meter;
                self.bump_revision();
                Ok(None)
            }
            CopilotStudioAction::SetChordPreset(preset) => {
                self.accomp_config.chord_preset = preset;
                self.accomp_config.custom_progression = String::from(preset.roman_numerals());
                self.bump_revision();
                Ok(None)
            }
            CopilotStudioAction::SetCustomProgression(text) => {
                self.accomp_config.custom_progression = text;
                self.bump_revision();
                Ok(None)
            }
            CopilotStudioAction::SetAccompBars(bars) => {
                self.accomp_config.bar_count = bars.clamp(4, 64);
                self.bump_revision();
                Ok(None)
            }
            CopilotStudioAction::StepAccompSeed => {
                self.accomp_config.seed = self.accomp_config.seed.wrapping_add(17);
                self.bump_revision();
                Ok(None)
            }
            CopilotStudioAction::GenerateAccompProposals => self.handle_generate_accomp_proposals(),
        }
    }

    fn bump_revision(&mut self) {
        self.revision = self.revision.saturating_add(1);
    }

    fn handle_submit_prompt_dry_run(
        &mut self,
    ) -> Result<Option<CopilotStudioEvent>, CopilotStudioError> {
        let trimmed = self.prompt_draft.trim().to_string();
        if trimmed.is_empty() {
            self.prompt_error = Some(String::from(COPY_STATUS_EMPTY_PROMPT));
            self.status_message = String::from(COPY_STATUS_EMPTY_PROMPT);
            return Err(CopilotStudioError::EmptyPrompt);
        }
        self.prompt_error = None;
        let proposal = build_deterministic_dry_run_from_prompt(&trimmed, self.revision + 1);
        let proposal_id = proposal.proposal_id.clone();
        let slot = proposal.slot;
        let change_count = proposal.changes.len();
        self.insert_proposal(proposal);
        self.status_message = format!("已生成预演方案，共 {change_count} 项可勾选改动");
        let event = CopilotStudioEvent::DryRunPrepared {
            proposal_id,
            slot,
            change_count,
        };
        self.event_log.push(event.clone());
        Ok(Some(event))
    }

    fn handle_switch_slot(
        &mut self,
        slot: AuditionSlot,
    ) -> Result<Option<CopilotStudioEvent>, CopilotStudioError> {
        if slot != AuditionSlot::Baseline && !self.proposals.contains_key(&slot) {
            self.status_message = String::from(COPY_STATUS_SLOT_EMPTY);
            return Err(CopilotStudioError::SlotUnavailable(slot));
        }
        if self.active_slot == slot {
            return Ok(None);
        }
        self.active_slot = slot;
        if self.confirmation_stage == ConfirmationStage::StepConfirmArmed {
            self.confirmation_stage = ConfirmationStage::PreviewReady;
        }
        self.bump_revision();
        let event = CopilotStudioEvent::AuditionSwitched(slot);
        self.event_log.push(event.clone());
        Ok(Some(event))
    }

    fn handle_toggle_change(
        &mut self,
        item_id: &str,
    ) -> Result<Option<CopilotStudioEvent>, CopilotStudioError> {
        let Some(proposal) = self.active_proposal().cloned() else {
            return Err(CopilotStudioError::NoActiveProposal);
        };
        if !proposal.changes.iter().any(|c| c.item_id == item_id) {
            return Err(CopilotStudioError::ItemNotFound(item_id.to_string()));
        }
        let mut selected = self.selected_ids_for_proposal(&proposal.proposal_id);
        let mut linked = Vec::new();
        if selected.contains(item_id) {
            let to_remove = collect_dependents_recursive(&proposal.changes, item_id);
            selected.remove(item_id);
            for dep in &to_remove {
                selected.remove(dep);
            }
            self.last_auto_linked_items.clear();
        } else {
            selected.insert(item_id.to_string());
            let prereqs = collect_prerequisites_recursive(&proposal.changes, item_id);
            for prereq in prereqs {
                if selected.insert(prereq.clone()) {
                    linked.push(prereq);
                }
            }
            self.last_auto_linked_items = linked.clone();
            if !linked.is_empty() {
                self.status_message = format_dependency_linked_notice(linked.len());
            }
        }
        self.selected_changes
            .insert(proposal.proposal_id.clone(), selected);
        if self.confirmation_stage == ConfirmationStage::StepConfirmArmed {
            self.confirmation_stage = ConfirmationStage::PreviewReady;
        }
        self.bump_revision();
        if !linked.is_empty() {
            let event = CopilotStudioEvent::DependenciesAutoLinked {
                trigger_item_id: item_id.to_string(),
                linked_item_ids: linked,
            };
            self.event_log.push(event.clone());
            return Ok(Some(event));
        }
        Ok(None)
    }

    fn handle_toggle_track(
        &mut self,
        track_id: u32,
    ) -> Result<Option<CopilotStudioEvent>, CopilotStudioError> {
        let Some(proposal) = self.active_proposal().cloned() else {
            return Err(CopilotStudioError::NoActiveProposal);
        };
        let track_items: Vec<String> = proposal
            .changes
            .iter()
            .filter(|c| c.track_id == track_id)
            .map(|c| c.item_id.clone())
            .collect();
        if track_items.is_empty() {
            return Err(CopilotStudioError::ItemNotFound(format!(
                "track-{track_id}"
            )));
        }
        let mut selected = self.selected_ids_for_proposal(&proposal.proposal_id);
        let all_selected = track_items.iter().all(|id| selected.contains(id));
        if all_selected {
            for id in &track_items {
                selected.remove(id);
                for dep in collect_dependents_recursive(&proposal.changes, id) {
                    selected.remove(&dep);
                }
            }
            self.last_auto_linked_items.clear();
        } else {
            let mut linked = Vec::new();
            for id in &track_items {
                selected.insert(id.clone());
                for prereq in collect_prerequisites_recursive(&proposal.changes, id) {
                    if selected.insert(prereq.clone()) {
                        linked.push(prereq);
                    }
                }
            }
            self.last_auto_linked_items = linked;
        }
        self.selected_changes
            .insert(proposal.proposal_id.clone(), selected);
        if self.confirmation_stage == ConfirmationStage::StepConfirmArmed {
            self.confirmation_stage = ConfirmationStage::PreviewReady;
        }
        self.bump_revision();
        Ok(None)
    }

    fn handle_select_all_changes(
        &mut self,
    ) -> Result<Option<CopilotStudioEvent>, CopilotStudioError> {
        let Some(proposal) = self.active_proposal().cloned() else {
            return Err(CopilotStudioError::NoActiveProposal);
        };
        let all: BTreeSet<String> = proposal
            .changes
            .iter()
            .map(|item| item.item_id.clone())
            .collect();
        self.selected_changes.insert(proposal.proposal_id, all);
        self.last_auto_linked_items.clear();
        self.bump_revision();
        Ok(None)
    }

    fn handle_clear_all_changes(
        &mut self,
    ) -> Result<Option<CopilotStudioEvent>, CopilotStudioError> {
        let Some(proposal) = self.active_proposal().cloned() else {
            return Err(CopilotStudioError::NoActiveProposal);
        };
        self.selected_changes
            .insert(proposal.proposal_id, BTreeSet::new());
        self.last_auto_linked_items.clear();
        if self.confirmation_stage == ConfirmationStage::StepConfirmArmed {
            self.confirmation_stage = ConfirmationStage::PreviewReady;
        }
        self.bump_revision();
        Ok(None)
    }

    fn handle_acknowledge_soft_warning(
        &mut self,
        acked: bool,
    ) -> Result<Option<CopilotStudioEvent>, CopilotStudioError> {
        let Some(proposal) = self.active_proposal_mut() else {
            return Err(CopilotStudioError::NoActiveProposal);
        };
        if let SafetyGateStatus::SoftWarning { acknowledged, .. } = &mut proposal.safety_gate {
            *acknowledged = acked;
        }
        if !acked && self.confirmation_stage == ConfirmationStage::StepConfirmArmed {
            self.confirmation_stage = ConfirmationStage::PreviewReady;
        }
        self.bump_revision();
        Ok(None)
    }

    fn handle_arm_step_confirmation(
        &mut self,
    ) -> Result<Option<CopilotStudioEvent>, CopilotStudioError> {
        let Some(proposal) = self.active_proposal().cloned() else {
            return Err(CopilotStudioError::NoActiveProposal);
        };
        let selected = self.selected_ids_for_proposal(&proposal.proposal_id);
        if selected.is_empty() {
            self.status_message = String::from(COPY_STATUS_NO_SELECTION);
            return Err(CopilotStudioError::NoSelectedChanges);
        }
        match &proposal.safety_gate {
            SafetyGateStatus::HardBlocked { reason } => {
                self.status_message = String::from(COPY_STATUS_HARD_BLOCKED);
                return Err(CopilotStudioError::HardSafetyBlocked(reason.clone()));
            }
            SafetyGateStatus::SoftWarning {
                reason,
                acknowledged: false,
            } => {
                self.status_message = String::from(COPY_STATUS_WARN_REQUIRED);
                return Err(CopilotStudioError::SoftWarningUnacknowledged(
                    reason.clone(),
                ));
            }
            SafetyGateStatus::Clear
            | SafetyGateStatus::SoftWarning {
                acknowledged: true, ..
            } => {}
        }
        self.confirmation_stage = ConfirmationStage::StepConfirmArmed;
        self.status_message = String::from(COPY_STATUS_ARMED);
        self.bump_revision();
        let event = CopilotStudioEvent::StepConfirmationArmed {
            proposal_id: proposal.proposal_id,
            selected_count: selected.len(),
        };
        self.event_log.push(event.clone());
        Ok(Some(event))
    }

    fn handle_cancel_step_confirmation(
        &mut self,
    ) -> Result<Option<CopilotStudioEvent>, CopilotStudioError> {
        if self.confirmation_stage == ConfirmationStage::StepConfirmArmed {
            self.confirmation_stage = ConfirmationStage::PreviewReady;
            self.status_message = String::from(COPY_STATUS_READY);
            self.bump_revision();
        }
        Ok(None)
    }

    fn handle_confirm_commit(&mut self) -> Result<Option<CopilotStudioEvent>, CopilotStudioError> {
        if self.confirmation_stage != ConfirmationStage::StepConfirmArmed {
            return Err(CopilotStudioError::StepConfirmationRequired);
        }
        let Some(proposal) = self.active_proposal().cloned() else {
            return Err(CopilotStudioError::NoActiveProposal);
        };
        let selected = self.selected_ids_for_proposal(&proposal.proposal_id);
        if selected.is_empty() {
            return Err(CopilotStudioError::NoSelectedChanges);
        }
        match &proposal.safety_gate {
            SafetyGateStatus::HardBlocked { reason } => {
                return Err(CopilotStudioError::HardSafetyBlocked(reason.clone()));
            }
            SafetyGateStatus::SoftWarning {
                reason,
                acknowledged: false,
            } => {
                return Err(CopilotStudioError::SoftWarningUnacknowledged(
                    reason.clone(),
                ));
            }
            SafetyGateStatus::Clear
            | SafetyGateStatus::SoftWarning {
                acknowledged: true, ..
            } => {}
        }
        let committed_items: Vec<String> = selected.into_iter().collect();
        self.pre_commit_snapshot_id = self.pre_commit_snapshot_id.saturating_add(1);
        let snapshot_id = self.pre_commit_snapshot_id;
        self.last_committed_proposal_id = Some(proposal.proposal_id.clone());
        self.last_committed_items = committed_items.clone();
        self.confirmation_stage = ConfirmationStage::Committed;
        self.status_message = String::from(COPY_STATUS_COMMITTED);
        self.bump_revision();
        let event = CopilotStudioEvent::ChangesCommitted {
            proposal_id: proposal.proposal_id,
            committed_item_ids: committed_items,
            snapshot_id,
        };
        self.event_log.push(event.clone());
        Ok(Some(event))
    }

    fn handle_one_click_rollback(
        &mut self,
    ) -> Result<Option<CopilotStudioEvent>, CopilotStudioError> {
        if !self.can_rollback() {
            return Err(CopilotStudioError::RollbackUnavailable);
        }
        let reverted_commit = self.confirmation_stage == ConfirmationStage::Committed;
        let restored_snapshot_id = self.pre_commit_snapshot_id;
        self.proposals.clear();
        self.selected_changes.clear();
        self.last_auto_linked_items.clear();
        self.active_slot = AuditionSlot::Baseline;
        self.last_committed_proposal_id = None;
        self.last_committed_items.clear();
        if reverted_commit {
            self.confirmation_stage = ConfirmationStage::RolledBack;
            self.status_message = String::from(COPY_STATUS_ROLLED_BACK);
        } else {
            self.confirmation_stage = ConfirmationStage::Idle;
            self.status_message = String::from(COPY_STATUS_DISCARDED);
        }
        self.bump_revision();
        let event = CopilotStudioEvent::RolledBack {
            reverted_commit,
            restored_snapshot_id,
        };
        self.event_log.push(event.clone());
        Ok(Some(event))
    }

    fn handle_stage_mix_doctor(
        &mut self,
    ) -> Result<Option<CopilotStudioEvent>, CopilotStudioError> {
        let selected: Vec<MixDoctorSuggestion> = self
            .mix_doctor_suggestions
            .iter()
            .filter(|s| s.selected)
            .cloned()
            .collect();
        if selected.is_empty() {
            self.status_message = String::from(COPY_STATUS_NO_SELECTION);
            return Err(CopilotStudioError::NoMixDoctorSelected);
        }
        let mut changes = Vec::new();
        let mut highest_risk = RiskLevel::Low;
        for (idx, item) in selected.iter().enumerate() {
            if item.severity > highest_risk {
                highest_risk = item.severity;
            }
            let track_id = (idx as u32) + 1;
            let track_name = item
                .affected_tracks
                .first()
                .cloned()
                .unwrap_or_else(|| String::from("主混音总线"));
            let insert_id = format!("doctor-insert-{idx}");
            let param_id = format!("doctor-param-{idx}");
            let mut deps = BTreeSet::new();
            deps.insert(insert_id.clone());
            changes.push(AffectedChangeItem {
                item_id: insert_id,
                track_id,
                track_name: track_name.clone(),
                target_kind: ChangeTargetKind::InsertEffectNode,
                parameter_name: String::from("串联均衡与动态处理槽"),
                before_value: String::from("未挂载"),
                after_value: String::from("已串联挂载"),
                summary: format!("为 {} 挂载所需白盒处理模块", track_name),
                risk_level: RiskLevel::Low,
                depends_on: BTreeSet::new(),
            });
            changes.push(AffectedChangeItem {
                item_id: param_id,
                track_id,
                track_name,
                target_kind: ChangeTargetKind::TrackParameter,
                parameter_name: item.title.clone(),
                before_value: String::from("原曲状态"),
                after_value: item.parameter_preview.clone(),
                summary: item.explanation.clone(),
                risk_level: item.severity,
                depends_on: deps,
            });
        }
        let proposal = DryRunProposal {
            proposal_id: format!("mix-doctor-plan-{}", self.revision + 1),
            slot: AuditionSlot::ProposalA,
            title: String::from("混音医生综合处方方案"),
            summary: format!(
                "已整合 {} 条混音体检建议，可逐项勾选局部采纳",
                selected.len()
            ),
            source_prompt: String::from("混音医生一键处方预演"),
            overall_risk: highest_risk,
            safety_gate: SafetyGateStatus::Clear,
            acoustic_delta: AcousticMetricsDelta {
                integrated_lufs_before: -15.4,
                integrated_lufs_after: -14.1,
                true_peak_dbtp_before: -0.6,
                true_peak_dbtp_after: -1.2,
                masking_score_before: 0.68,
                masking_score_after: 0.34,
                stereo_correlation_before: 0.64,
                stereo_correlation_after: 0.86,
            },
            changes,
        };
        let count = selected.len();
        self.insert_proposal(proposal);
        self.active_tab = CopilotStudioTab::Workspace;
        self.status_message = format!("已将 {count} 条混音诊断建议转为可审查预演差异");
        let event = CopilotStudioEvent::MixDoctorStaged {
            prescription_count: count,
        };
        self.event_log.push(event.clone());
        Ok(Some(event))
    }

    fn handle_generate_accomp_proposals(
        &mut self,
    ) -> Result<Option<CopilotStudioEvent>, CopilotStudioError> {
        let cfg = self.accomp_config.clone();
        let style_name = accomp_style_label(cfg.style);
        let key_desc = format!(
            "{} {} · {}",
            key_root_label(cfg.key_root),
            scale_mode_label(cfg.scale_mode),
            time_signature_label(cfg.time_signature)
        );
        let progression = if cfg.custom_progression.trim().is_empty() {
            String::from(cfg.chord_preset.roman_numerals())
        } else {
            cfg.custom_progression.trim().to_string()
        };

        let variants = [
            (
                AuditionSlot::ProposalA,
                "简洁律动变体",
                harmony_texture_label(cfg.texture),
                bass_pocket_label(cfg.bass_mode),
                RiskLevel::Low,
                -14.4_f32,
                0.28_f32,
            ),
            (
                AuditionSlot::ProposalB,
                "切分进阶变体",
                harmony_texture_label(HarmonyTexture::SyncopatedComping),
                bass_pocket_label(BassPocketMode::SyncopatedFunk),
                RiskLevel::Moderate,
                -13.9_f32,
                0.31_f32,
            ),
            (
                AuditionSlot::ProposalC,
                "饱满织体变体",
                harmony_texture_label(HarmonyTexture::SustainedPad),
                bass_pocket_label(BassPocketMode::WalkingPassing),
                RiskLevel::Moderate,
                -13.5_f32,
                0.35_f32,
            ),
        ];

        self.proposals.clear();
        self.selected_changes.clear();

        for (idx, (slot, suffix, texture_lbl, bass_lbl, risk, lufs_after, masking_after)) in
            variants.iter().enumerate()
        {
            let pid = format!("accomp-{}-{}-{}", cfg.seed, cfg.style.index(), idx + 1);
            let drum_id = format!("{pid}-drums");
            let bass_id = format!("{pid}-bass");
            let harmony_id = format!("{pid}-harmony");
            let mut bass_deps = BTreeSet::new();
            bass_deps.insert(drum_id.clone());

            let changes = vec![
                AffectedChangeItem {
                    item_id: drum_id,
                    track_id: 10,
                    track_name: String::from("欧几里得鼓组轨"),
                    target_kind: ChangeTargetKind::MidiClipNotes,
                    parameter_name: String::from("鼓组节奏片段"),
                    before_value: String::from("空白小节"),
                    after_value: format!("{} · {} 小节", style_name, cfg.bar_count),
                    summary: format!("生成 {style_name} 欧几里得鼓组（{key_desc}）"),
                    risk_level: RiskLevel::Low,
                    depends_on: BTreeSet::new(),
                },
                AffectedChangeItem {
                    item_id: bass_id,
                    track_id: 11,
                    track_name: String::from("锁拍贝斯轨"),
                    target_kind: ChangeTargetKind::MidiClipNotes,
                    parameter_name: String::from("底鼓锁拍低音线"),
                    before_value: String::from("空白小节"),
                    after_value: format!("{bass_lbl} · {progression}"),
                    summary: format!("按底鼓拍点锁拍生成 {bass_lbl} 贝斯线"),
                    risk_level: *risk,
                    depends_on: bass_deps,
                },
                AffectedChangeItem {
                    item_id: harmony_id,
                    track_id: 12,
                    track_name: String::from("织体和声轨"),
                    target_kind: ChangeTargetKind::MidiClipNotes,
                    parameter_name: String::from("和声声部伴奏"),
                    before_value: String::from("空白小节"),
                    after_value: format!("{texture_lbl} · {progression}"),
                    summary: format!("生成平滑声部连接的 {texture_lbl} 伴奏"),
                    risk_level: *risk,
                    depends_on: BTreeSet::new(),
                },
            ];
            let all_ids: BTreeSet<String> = changes.iter().map(|c| c.item_id.clone()).collect();
            self.selected_changes.insert(pid.clone(), all_ids);
            self.proposals.insert(
                *slot,
                DryRunProposal {
                    proposal_id: pid,
                    slot: *slot,
                    title: format!("{style_name} · {suffix}"),
                    summary: format!("{key_desc} · 进行 {progression}"),
                    source_prompt: format!("符号伴奏生成：{style_name} / {progression}"),
                    overall_risk: *risk,
                    safety_gate: SafetyGateStatus::Clear,
                    acoustic_delta: AcousticMetricsDelta {
                        integrated_lufs_before: -18.0,
                        integrated_lufs_after: *lufs_after,
                        true_peak_dbtp_before: -3.2,
                        true_peak_dbtp_after: -1.4,
                        masking_score_before: 0.42,
                        masking_score_after: *masking_after,
                        stereo_correlation_before: 0.88,
                        stereo_correlation_after: 0.90,
                    },
                    changes,
                },
            );
        }

        self.active_slot = AuditionSlot::ProposalA;
        self.active_tab = CopilotStudioTab::Workspace;
        self.confirmation_stage = ConfirmationStage::PreviewReady;
        self.last_auto_linked_items.clear();
        self.status_message =
            format!("已生成 3 套 {style_name} 符号伴奏方案，可按数字键 1-4 盲听对比");
        self.bump_revision();
        let event = CopilotStudioEvent::AccompProposalsGenerated {
            variant_count: 3,
            style: cfg.style,
        };
        self.event_log.push(event.clone());
        Ok(Some(event))
    }
}

fn collect_prerequisites_recursive(items: &[AffectedChangeItem], start_id: &str) -> Vec<String> {
    let mut visited = BTreeSet::new();
    let mut stack = vec![start_id.to_string()];
    let mut out = Vec::new();
    while let Some(current) = stack.pop() {
        if let Some(item) = items.iter().find(|c| c.item_id == current) {
            for dep in &item.depends_on {
                if visited.insert(dep.clone()) {
                    out.push(dep.clone());
                    stack.push(dep.clone());
                }
            }
        }
    }
    out
}

fn collect_dependents_recursive(items: &[AffectedChangeItem], removed_id: &str) -> Vec<String> {
    let mut visited = BTreeSet::new();
    let mut stack = vec![removed_id.to_string()];
    let mut out = Vec::new();
    while let Some(current) = stack.pop() {
        for item in items {
            if item.depends_on.contains(&current) && visited.insert(item.item_id.clone()) {
                out.push(item.item_id.clone());
                stack.push(item.item_id.clone());
            }
        }
    }
    out
}

fn build_deterministic_dry_run_from_prompt(prompt: &str, serial: u64) -> DryRunProposal {
    let is_mastering = prompt.contains("母带") || prompt.contains("响度");
    let is_vocal = prompt.contains("人声") || prompt.contains("主唱");

    if is_mastering {
        let mut deps = BTreeSet::new();
        deps.insert(format!("dryrun-{serial}-lim-insert"));
        return DryRunProposal {
            proposal_id: format!("dryrun-master-{serial}"),
            slot: AuditionSlot::ProposalA,
            title: String::from("母带响度与真峰值安全校准"),
            summary: String::from("优化总线动态余量并提示流媒体响度阈值"),
            source_prompt: prompt.to_string(),
            overall_risk: RiskLevel::Moderate,
            safety_gate: SafetyGateStatus::SoftWarning {
                reason: String::from("目标综合响度接近流媒体上限，建议盲听确认动态呼吸感"),
                acknowledged: false,
            },
            acoustic_delta: AcousticMetricsDelta {
                integrated_lufs_before: -17.2,
                integrated_lufs_after: -13.6,
                true_peak_dbtp_before: -0.4,
                true_peak_dbtp_after: -1.0,
                masking_score_before: 0.44,
                masking_score_after: 0.36,
                stereo_correlation_before: 0.82,
                stereo_correlation_after: 0.88,
            },
            changes: vec![
                AffectedChangeItem {
                    item_id: format!("dryrun-{serial}-lim-insert"),
                    track_id: 100,
                    track_name: String::from("母带总线"),
                    target_kind: ChangeTargetKind::InsertEffectNode,
                    parameter_name: String::from("真峰值限制器"),
                    before_value: String::from("未挂载"),
                    after_value: String::from("已挂载"),
                    summary: String::from("在母带总线末端串联真峰值保护限制器"),
                    risk_level: RiskLevel::Low,
                    depends_on: BTreeSet::new(),
                },
                AffectedChangeItem {
                    item_id: format!("dryrun-{serial}-lim-ceiling"),
                    track_id: 100,
                    track_name: String::from("母带总线"),
                    target_kind: ChangeTargetKind::TrackParameter,
                    parameter_name: String::from("上限天花板与驱动增益"),
                    before_value: String::from("0.0 分贝 / +0.0 分贝"),
                    after_value: String::from("-1.0 分贝 / +2.8 分贝"),
                    summary: String::from("限制真峰值不超标并补足整体听感响度"),
                    risk_level: RiskLevel::Moderate,
                    depends_on: deps,
                },
            ],
        };
    }

    if is_vocal {
        return DryRunProposal {
            proposal_id: format!("dryrun-vocal-{serial}"),
            slot: AuditionSlot::ProposalA,
            title: String::from("人声清晰度与伴奏空间让位"),
            summary: String::from("为中高频人声腾出空间并优化铺底声像宽度"),
            source_prompt: prompt.to_string(),
            overall_risk: RiskLevel::Low,
            safety_gate: SafetyGateStatus::Clear,
            acoustic_delta: AcousticMetricsDelta {
                integrated_lufs_before: -15.2,
                integrated_lufs_after: -14.4,
                true_peak_dbtp_before: -1.3,
                true_peak_dbtp_after: -1.4,
                masking_score_before: 0.62,
                masking_score_after: 0.35,
                stereo_correlation_before: 0.78,
                stereo_correlation_after: 0.85,
            },
            changes: vec![
                AffectedChangeItem {
                    item_id: format!("dryrun-{serial}-vocal-air"),
                    track_id: 3,
                    track_name: String::from("主唱轨"),
                    target_kind: ChangeTargetKind::TrackParameter,
                    parameter_name: String::from("3.2 千赫临场感均衡"),
                    before_value: String::from("0.0 分贝"),
                    after_value: String::from("+1.8 分贝"),
                    summary: String::from("轻微提升主唱咬字清晰度频段"),
                    risk_level: RiskLevel::Low,
                    depends_on: BTreeSet::new(),
                },
                AffectedChangeItem {
                    item_id: format!("dryrun-{serial}-pad-pan"),
                    track_id: 4,
                    track_name: String::from("合成铺底轨"),
                    target_kind: ChangeTargetKind::VolumeAndPan,
                    parameter_name: String::from("声像偏移与中频衰减"),
                    before_value: String::from("居中 / 0.0 分贝"),
                    after_value: String::from("右偏 35% / -2.2 分贝"),
                    summary: String::from("为居中主唱腾出中频空间"),
                    risk_level: RiskLevel::Low,
                    depends_on: BTreeSet::new(),
                },
            ],
        };
    }

    let mut deps = BTreeSet::new();
    deps.insert(format!("dryrun-{serial}-eq-insert"));
    DryRunProposal {
        proposal_id: format!("dryrun-lowend-{serial}"),
        slot: AuditionSlot::ProposalA,
        title: String::from("低频去掩蔽与声像收拢预演"),
        summary: String::from("分离底鼓与贝斯低频能量冲突，增强低音紧致度"),
        source_prompt: prompt.to_string(),
        overall_risk: RiskLevel::Low,
        safety_gate: SafetyGateStatus::Clear,
        acoustic_delta: AcousticMetricsDelta {
            integrated_lufs_before: -15.0,
            integrated_lufs_after: -14.2,
            true_peak_dbtp_before: -0.9,
            true_peak_dbtp_after: -1.3,
            masking_score_before: 0.74,
            masking_score_after: 0.38,
            stereo_correlation_before: 0.61,
            stereo_correlation_after: 0.89,
        },
        changes: vec![
            AffectedChangeItem {
                item_id: format!("dryrun-{serial}-eq-insert"),
                track_id: 2,
                track_name: String::from("电贝斯轨"),
                target_kind: ChangeTargetKind::InsertEffectNode,
                parameter_name: String::from("参量均衡器模块"),
                before_value: String::from("未挂载"),
                after_value: String::from("已挂载"),
                summary: String::from("在电贝斯轨插入参量均衡器以执行精细切槽"),
                risk_level: RiskLevel::Low,
                depends_on: BTreeSet::new(),
            },
            AffectedChangeItem {
                item_id: format!("dryrun-{serial}-eq-notch"),
                track_id: 2,
                track_name: String::from("电贝斯轨"),
                target_kind: ChangeTargetKind::TrackParameter,
                parameter_name: String::from("80 赫兹动态切槽"),
                before_value: String::from("0.0 分贝"),
                after_value: String::from("-2.6 分贝（品质因数 2.2）"),
                summary: String::from("避让底鼓基频冲击点，减少低频浑浊"),
                risk_level: RiskLevel::Low,
                depends_on: deps,
            },
            AffectedChangeItem {
                item_id: format!("dryrun-{serial}-bass-pan"),
                track_id: 2,
                track_name: String::from("电贝斯轨"),
                target_kind: ChangeTargetKind::VolumeAndPan,
                parameter_name: String::from("低频声像居中"),
                before_value: String::from("左偏 22%"),
                after_value: String::from("正中 0%"),
                summary: String::from("收拢贝斯低频至单声道中心以稳固相位"),
                risk_level: RiskLevel::Low,
                depends_on: BTreeSet::new(),
            },
        ],
    }
}

pub fn sample_copilot_studio_state(theme: ThemeKind) -> CopilotStudioUiState {
    let mut state = CopilotStudioUiState::with_theme(theme);
    state.mix_doctor_suggestions = vec![
        MixDoctorSuggestion {
            prescription_id: String::from("rx-low-masking"),
            category: MixDoctorCategory::SpectralMasking,
            severity: RiskLevel::High,
            title: String::from("80 赫兹底鼓与贝斯频谱碰撞"),
            explanation: String::from(
                "贝斯低频与底鼓基频重叠严重，建议在贝斯 80 赫兹处衰减 2.5 分贝",
            ),
            affected_tracks: vec![String::from("电贝斯轨"), String::from("底鼓轨")],
            expected_improvement: String::from("掩蔽分预计降低 38%"),
            parameter_preview: String::from("80 赫兹 -2.5 分贝 / 品质因数 2.1"),
            selected: true,
        },
        MixDoctorSuggestion {
            prescription_id: String::from("rx-vocal-loudness"),
            category: MixDoctorCategory::LoudnessBalance,
            severity: RiskLevel::Moderate,
            title: String::from("主唱相对响度偏弱"),
            explanation: String::from(
                "副歌段伴奏能量较高导致主唱略被淹没，建议主唱推子提升 1.5 分贝",
            ),
            affected_tracks: vec![String::from("主唱轨")],
            expected_improvement: String::from("主唱可懂度明显提升"),
            parameter_preview: String::from("轨道增益 +1.5 分贝"),
            selected: true,
        },
        MixDoctorSuggestion {
            prescription_id: String::from("rx-low-phase"),
            category: MixDoctorCategory::StereoAndPhase,
            severity: RiskLevel::Moderate,
            title: String::from("低频段立体声相关性偏低"),
            explanation: String::from("120 赫兹以下存在声像偏置，建议将贝斯与底鼓收拢居中"),
            affected_tracks: vec![String::from("电贝斯轨")],
            expected_improvement: String::from("低频相关性提升至 0.90"),
            parameter_preview: String::from("声像收拢至 0%"),
            selected: false,
        },
        MixDoctorSuggestion {
            prescription_id: String::from("rx-vocal-dynamics"),
            category: MixDoctorCategory::DynamicsControl,
            severity: RiskLevel::Low,
            title: String::from("主唱瞬态波峰起伏较大"),
            explanation: String::from("乐句强弱落差超过 14 分贝，建议施加轻度压缩平顺动态"),
            affected_tracks: vec![String::from("主唱轨")],
            expected_improvement: String::from("动态余量更稳定"),
            parameter_preview: String::from("阈值 -18 分贝 · 压缩比 3:1"),
            selected: false,
        },
    ];

    let initial_proposal = build_deterministic_dry_run_from_prompt("清理底鼓与贝斯低频冲突", 1);
    state.insert_proposal(initial_proposal);
    state
}

pub fn compute_studio_layout_rects(
    metrics: CopilotStudioViewportMetrics,
) -> CopilotStudioLayoutRects {
    let pad = if metrics.narrow { 8.0 } else { 12.0 };
    let gap = if metrics.narrow { 6.0 } else { 10.0 };
    let root = Rect::new(0.0, 0.0, metrics.width, metrics.height);
    let inner_w = (metrics.width - pad * 2.0).max(120.0);

    let header_h = if metrics.narrow { 84.0 } else { 72.0 };
    let prompt_h = if metrics.narrow { 74.0 } else { 64.0 };
    let footer_h = if metrics.narrow { 58.0 } else { 50.0 };

    let header_bar = Rect::new(pad, pad, inner_w, header_h);
    let prompt_y = header_bar.origin.y + header_bar.height() + gap;
    let prompt_bar = Rect::new(pad, prompt_y, inner_w, prompt_h);

    let footer_y = (metrics.height - pad - footer_h).max(prompt_y + prompt_h + gap + 48.0);
    let footer_bar = Rect::new(pad, footer_y, inner_w, footer_h);

    let body_y = prompt_bar.origin.y + prompt_bar.height() + gap;
    let body_h = (footer_bar.origin.y - gap - body_y).max(48.0);

    let (left_column, right_column) = if metrics.two_column_body {
        let left_w = ((inner_w - gap) * 0.56).max(180.0);
        let right_w = (inner_w - gap - left_w).max(140.0);
        (
            Rect::new(pad, body_y, left_w, body_h),
            Rect::new(pad + left_w + gap, body_y, right_w, body_h),
        )
    } else {
        let top_h = ((body_h - gap) * 0.55).max(24.0);
        let bottom_h = (body_h - gap - top_h).max(20.0);
        (
            Rect::new(pad, body_y, inner_w, top_h),
            Rect::new(pad, body_y + top_h + gap, inner_w, bottom_h),
        )
    };

    CopilotStudioLayoutRects {
        root,
        header_bar,
        prompt_bar,
        left_column,
        right_column,
        footer_bar,
    }
}

pub fn apply_copilot_studio_action<A: Application>(
    state: &mut CopilotStudioUiState,
    runtime: &mut AppRuntime<A>,
    action: CopilotStudioAction,
) -> Result<bool, CopilotStudioError> {
    let rev_before = state.revision;
    let result = state.apply_action(action);
    let changed = state.revision > rev_before;
    if changed || result.is_err() {
        runtime.invalidate();
    }
    result.map(|_| changed)
}
