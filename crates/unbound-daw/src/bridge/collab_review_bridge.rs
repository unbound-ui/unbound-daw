use std::collections::{BTreeMap, BTreeSet};

use thiserror::Error;
use unbound_daw_core::id::TrackId;
use unbound_daw_core::model::Project;
use unbound_daw_core::project_alternatives::{
    AlternativeId, AlternativeKind, AutomationDiffKind, MidiNoteDiffKind, MixerChainDiffKind,
    ProjectAlternativesDocument, ProjectAlternativesError, SemanticProjectDiff, SnapshotId,
    TrackDiffKind, compute_semantic_project_diff, load_project_alternatives,
    save_project_alternatives,
};
use unbound_daw_core::session_merge_review::{
    AnnotationId, ConflictResolutionStrategy, MergeConflictDomain, MergeExecutionReport,
    NewReviewAnnotation, ReviewAnnotation, ReviewCategory, ReviewFilterQuery, ReviewStatus,
    SelectiveImportReport, SessionMergeReviewError, SessionReviewDocument, ThreeWayMergePlan,
    TrackImportMask, apply_three_way_merge, import_selected_tracks, load_session_review,
    plan_three_way_merge, save_session_review,
};
use unbound_daw_core::timebase::{PPQ, Tick};
use unbound_daw_dsp::ab_mix_compare_dsp::{
    AB_COMPARE_SLOT_COUNT, AbCompareDspError, AbMixCompareConfig, AbMixCompareEngine,
    AbMixCompareTelemetry, MAX_PHASE_ALIGN_SAMPLES, MixAuditionMode, MixCompareSlot,
    estimate_sample_delay_offset,
};

use crate::views::project_diff_merge_ui::{
    BranchNodeVm, DiffCategoryFilter, MAX_VISIBLE_BRANCHES, MAX_VISIBLE_DIFF_ROWS,
    MAX_VISIBLE_SELECTIVE_TRACKS, MergeStrategyChoice, ProjectDiffMergeAction,
    ProjectDiffMergeUiState, SelectiveTrackRowVm, SemanticDiffRowVm,
};
use crate::views::session_review_panel_ui::{
    AbcAuditionBarVm, AuditionSlotUi, MAX_VISIBLE_ANNOTATIONS, ReviewAnnotationRowVm,
    ReviewStatusUi, SessionReviewPanelAction, SessionReviewPanelState,
};
use crate::views::studio_theme::DawThemeId;

const DEFAULT_INITIAL_BRANCH_ZH: &str = "主工程版";
const DEFAULT_AUTHOR_NAME_ZH: &str = "协作成员";
const DEFAULT_PLAYHEAD_NOTE_ZH: &str = "时间轴审阅批注";
const MICROSECONDS_PER_MINUTE: u128 = 60_000_000;
const BLIND_SLOT_LABELS_ZH: [&str; AB_COMPARE_SLOT_COUNT] = ["版本 X", "版本 Y", "版本 Z"];
const DEFAULT_SLOT_LABELS_ZH: [&str; AB_COMPARE_SLOT_COUNT] = ["版本 A", "版本 B", "版本 C"];

#[derive(Debug, Error)]
pub enum CollabReviewBridgeError {
    #[error("project alternatives error: {0}")]
    Alternatives(#[from] ProjectAlternativesError),
    #[error("session merge review error: {0}")]
    Review(#[from] SessionMergeReviewError),
    #[error("ab mix compare dsp error: {0}")]
    AuditionDsp(#[from] AbCompareDspError),
    #[error("comparison snapshots are not selected")]
    MissingComparisonSnapshots,
    #[error("active snapshot is missing")]
    MissingActiveSnapshot,
    #[error("audition slot buffer is empty for {0:?}")]
    MissingSlotAudio(MixCompareSlot),
    #[error("slot stereo buffer length mismatch: left={left}, right={right}")]
    SlotStereoLengthMismatch { left: usize, right: usize },
    #[error("annotation not found: {0:?}")]
    AnnotationNotFound(AnnotationId),
    #[error("three-way merge plan is not prepared")]
    NoPendingMergePlan,
    #[error("no tracks selected for selective import")]
    NoSelectedImportTracks,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelinePlayheadCursor {
    pub tick: Tick,
    pub timecode_ms: u64,
    pub bar_beat_label: String,
}

impl Default for TimelinePlayheadCursor {
    fn default() -> Self {
        Self {
            tick: Tick::ZERO,
            timecode_ms: 0,
            bar_beat_label: "1.1.000".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineSeekCommand {
    pub annotation_id: AnnotationId,
    pub target_tick: Tick,
    pub target_timecode_ms: u64,
    pub bar_beat_label: String,
    pub track_id: Option<TrackId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChecklistExportFormat {
    Json,
    MarkdownZh,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChecklistExportPayload {
    pub format: ChecklistExportFormat,
    pub content: String,
    pub total_annotations: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AuditionVersionSlotBuffer {
    pub label_zh: String,
    pub snapshot_id: Option<SnapshotId>,
    pub left: Vec<f32>,
    pub right: Vec<f32>,
}

impl AuditionVersionSlotBuffer {
    fn empty(label_zh: &str) -> Self {
        Self {
            label_zh: label_zh.to_string(),
            snapshot_id: None,
            left: Vec::new(),
            right: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum CollabBridgeCommandOutcome {
    None,
    SeekTimeline(TimelineSeekCommand),
    ExportedChecklist(ChecklistExportPayload),
    BranchSwitched {
        branch_id: AlternativeId,
        snapshot_id: SnapshotId,
    },
    BranchCreated {
        branch_id: AlternativeId,
        base_snapshot_id: SnapshotId,
    },
    SnapshotCreated {
        snapshot_id: SnapshotId,
    },
    RolledBack {
        snapshot_id: SnapshotId,
    },
    ThreeWayMergeApplied(MergeExecutionReport),
    SelectiveTracksImported(SelectiveImportReport),
    AuditionModeChanged(MixAuditionMode),
    PhaseAligned {
        slot: MixCompareSlot,
        delay_samples: usize,
        inverted_polarity: bool,
    },
    AnnotationAdded {
        annotation_id: AnnotationId,
        tick: Tick,
    },
    AnnotationStatusCycled {
        annotation_id: AnnotationId,
        status: ReviewStatus,
    },
}

pub struct CollabReviewBridge {
    alternatives: ProjectAlternativesDocument,
    review: SessionReviewDocument,
    audition_config: AbMixCompareConfig,
    audition_engine: AbMixCompareEngine,
    audition_mode: MixAuditionMode,
    blind_mode_enabled: bool,
    phase_align_enabled: bool,
    slot_buffers: [AuditionVersionSlotBuffer; AB_COMPARE_SLOT_COUNT],
    last_telemetry: AbMixCompareTelemetry,
    playhead: TimelinePlayheadCursor,
    selected_annotation_id: Option<AnnotationId>,
    default_author_name: String,
    default_category: ReviewCategory,
    diff_merge_state: ProjectDiffMergeUiState,
    review_panel_state: SessionReviewPanelState,
    pending_merge_plan: Option<ThreeWayMergePlan>,
    conflict_resolutions: BTreeMap<String, ConflictResolutionStrategy>,
    selective_import_masks: BTreeMap<TrackId, TrackImportMask>,
    selected_import_tracks: BTreeSet<TrackId>,
    last_seek_command: Option<TimelineSeekCommand>,
    last_export: Option<ChecklistExportPayload>,
}

impl CollabReviewBridge {
    pub fn from_project(
        project: &Project,
        theme_id: DawThemeId,
    ) -> Result<Self, CollabReviewBridgeError> {
        let alternatives = match load_project_alternatives(project)? {
            Some(doc) => doc,
            None => ProjectAlternativesDocument::initialize_from_project(
                project,
                DEFAULT_INITIAL_BRANCH_ZH.to_string(),
            )?,
        };
        let review = load_session_review(project)?.unwrap_or_else(SessionReviewDocument::new);
        let audition_config = AbMixCompareConfig::default();
        let audition_engine = AbMixCompareEngine::new(audition_config)?;
        let initial_snap = alternatives.active_snapshot_id.map(|id| id.0);

        let mut bridge = Self {
            alternatives,
            review,
            audition_config,
            audition_engine,
            audition_mode: MixAuditionMode::Slot(MixCompareSlot::SlotA),
            blind_mode_enabled: false,
            phase_align_enabled: true,
            slot_buffers: [
                AuditionVersionSlotBuffer::empty(DEFAULT_SLOT_LABELS_ZH[0]),
                AuditionVersionSlotBuffer::empty(DEFAULT_SLOT_LABELS_ZH[1]),
                AuditionVersionSlotBuffer::empty(DEFAULT_SLOT_LABELS_ZH[2]),
            ],
            last_telemetry: AbMixCompareTelemetry::default(),
            playhead: TimelinePlayheadCursor::default(),
            selected_annotation_id: None,
            default_author_name: DEFAULT_AUTHOR_NAME_ZH.to_string(),
            default_category: ReviewCategory::MixBalance,
            diff_merge_state: ProjectDiffMergeUiState {
                theme_id,
                branches: Vec::new(),
                selected_left_snapshot: initial_snap,
                selected_right_snapshot: initial_snap,
                active_filter: DiffCategoryFilter::All,
                diff_rows: Vec::new(),
                selective_tracks: Vec::new(),
                unresolved_conflict_count: 0,
            },
            review_panel_state: SessionReviewPanelState {
                theme_id,
                audition: AbcAuditionBarVm::default(),
                status_filter: None,
                annotations: Vec::new(),
                open_count: 0,
                in_progress_count: 0,
                resolved_count: 0,
            },
            pending_merge_plan: None,
            conflict_resolutions: BTreeMap::new(),
            selective_import_masks: BTreeMap::new(),
            selected_import_tracks: BTreeSet::new(),
            last_seek_command: None,
            last_export: None,
        };

        bridge.sync_selective_track_defaults(project);
        bridge.sync_diff_merge_state(project);
        bridge.sync_review_panel_state();
        Ok(bridge)
    }

    pub fn save_to_project(&self, project: &mut Project) -> Result<(), CollabReviewBridgeError> {
        save_project_alternatives(project, &self.alternatives)?;
        save_session_review(project, &self.review)?;
        Ok(())
    }

    pub fn set_default_author(&mut self, author_name: String, category: ReviewCategory) {
        let trimmed = author_name.trim();
        if !trimmed.is_empty() {
            self.default_author_name = trimmed.to_string();
        }
        self.default_category = category;
    }

    pub fn sync_playhead(&mut self, project: &Project, tick: Tick) {
        let pos = project
            .timebase
            .time_signature()
            .tick_to_bar_beat_tick(tick);
        let bpm_milli = u128::from(project.timebase.bpm_milli().get().max(1));
        let denom = u128::from(PPQ).saturating_mul(bpm_milli).max(1);
        let timecode_ms = u128::from(tick.get())
            .saturating_mul(MICROSECONDS_PER_MINUTE)
            .checked_div(denom)
            .unwrap_or(0);
        let timecode_ms = u64::try_from(timecode_ms).unwrap_or(u64::MAX);
        self.playhead = TimelinePlayheadCursor {
            tick,
            timecode_ms,
            bar_beat_label: format!("{}.{}.{:03}", pos.bar, pos.beat, pos.tick),
        };
    }

    pub fn add_annotation_at_playhead(
        &mut self,
        author_name: String,
        category: ReviewCategory,
        body_text: String,
        track_id: Option<TrackId>,
    ) -> Result<AnnotationId, CollabReviewBridgeError> {
        let active_branch_label = self
            .alternatives
            .branches
            .get(&self.alternatives.active_branch_id)
            .map(|b| b.name_zh.clone());
        let id = self.review.add_annotation(NewReviewAnnotation {
            author_name,
            anchor_tick: self.playhead.tick,
            end_tick: None,
            bar_beat_label: self.playhead.bar_beat_label.clone(),
            timecode_ms: self.playhead.timecode_ms,
            track_id,
            alternative_label: active_branch_label,
            category,
            body_text,
            tags: BTreeSet::new(),
        })?;
        self.selected_annotation_id = Some(id);
        self.sync_review_panel_state();
        Ok(id)
    }

    pub fn jump_to_annotation(
        &mut self,
        annotation_id: AnnotationId,
    ) -> Result<TimelineSeekCommand, CollabReviewBridgeError> {
        let ann = self
            .review
            .annotations
            .get(&annotation_id)
            .ok_or(CollabReviewBridgeError::AnnotationNotFound(annotation_id))?;
        let command = TimelineSeekCommand {
            annotation_id,
            target_tick: ann.anchor_tick,
            target_timecode_ms: ann.timecode_ms,
            bar_beat_label: ann.bar_beat_label.clone(),
            track_id: ann.track_id,
        };
        self.playhead = TimelinePlayheadCursor {
            tick: ann.anchor_tick,
            timecode_ms: ann.timecode_ms,
            bar_beat_label: ann.bar_beat_label.clone(),
        };
        self.selected_annotation_id = Some(annotation_id);
        self.last_seek_command = Some(command.clone());
        self.sync_review_panel_state();
        Ok(command)
    }

    pub fn cycle_annotation_status(
        &mut self,
        annotation_id: AnnotationId,
    ) -> Result<ReviewStatus, CollabReviewBridgeError> {
        let current = self
            .review
            .annotations
            .get(&annotation_id)
            .ok_or(CollabReviewBridgeError::AnnotationNotFound(annotation_id))?
            .status;
        let next = next_review_status(current);
        self.review.transition_status(annotation_id, next)?;
        self.sync_review_panel_state();
        Ok(next)
    }

    pub fn set_review_status_filter(&mut self, status: Option<ReviewStatusUi>) {
        self.review_panel_state.status_filter = status;
        self.sync_review_panel_state();
    }

    #[must_use]
    pub fn annotations_in_tick_range(
        &self,
        start_tick: Tick,
        end_tick: Tick,
    ) -> Vec<&ReviewAnnotation> {
        let low = start_tick.min(end_tick);
        let high = start_tick.max(end_tick);
        let mut matched: Vec<&ReviewAnnotation> = self
            .review
            .annotations
            .values()
            .filter(|ann| ann.anchor_tick >= low && ann.anchor_tick <= high)
            .collect();
        matched.sort_by_key(|ann| (ann.anchor_tick, ann.id));
        matched
    }

    pub fn export_checklist_json(
        &mut self,
    ) -> Result<ChecklistExportPayload, CollabReviewBridgeError> {
        let content = self.review.export_checklist_json()?;
        let payload = ChecklistExportPayload {
            format: ChecklistExportFormat::Json,
            content,
            total_annotations: self.review.annotations.len(),
        };
        self.last_export = Some(payload.clone());
        Ok(payload)
    }

    pub fn export_checklist_markdown_zh(&mut self, project_title: &str) -> ChecklistExportPayload {
        let content = self.review.export_checklist_markdown_zh(project_title);
        let payload = ChecklistExportPayload {
            format: ChecklistExportFormat::MarkdownZh,
            content,
            total_annotations: self.review.annotations.len(),
        };
        self.last_export = Some(payload.clone());
        payload
    }

    pub fn load_audition_slot_buffer(
        &mut self,
        slot: MixCompareSlot,
        label_zh: String,
        snapshot_id: Option<SnapshotId>,
        left: Vec<f32>,
        right: Vec<f32>,
    ) -> Result<(), CollabReviewBridgeError> {
        if left.len() != right.len() {
            return Err(CollabReviewBridgeError::SlotStereoLengthMismatch {
                left: left.len(),
                right: right.len(),
            });
        }
        let idx = slot.index();
        let trimmed = label_zh.trim();
        let final_label = if trimmed.is_empty() {
            DEFAULT_SLOT_LABELS_ZH[idx].to_string()
        } else {
            trimmed.to_string()
        };
        self.slot_buffers[idx] = AuditionVersionSlotBuffer {
            label_zh: final_label,
            snapshot_id,
            left,
            right,
        };
        self.sync_review_panel_state();
        Ok(())
    }

    pub fn select_audition_slot(&mut self, slot_ui: AuditionSlotUi) -> MixAuditionMode {
        let mode = audition_slot_ui_to_mode(slot_ui);
        self.audition_mode = mode;
        self.audition_engine.select_mode(mode);
        self.last_telemetry.active_mode = mode;
        self.sync_review_panel_state();
        mode
    }

    pub fn toggle_blind_mode(&mut self) -> bool {
        self.blind_mode_enabled = !self.blind_mode_enabled;
        self.sync_review_panel_state();
        self.blind_mode_enabled
    }

    pub fn toggle_loudness_match(&mut self) -> Result<bool, CollabReviewBridgeError> {
        let mut updated = self.audition_config;
        updated.loudness_match_enabled = !updated.loudness_match_enabled;
        self.audition_engine.set_config(updated)?;
        self.audition_config = updated;
        self.sync_review_panel_state();
        Ok(self.audition_config.loudness_match_enabled)
    }

    pub fn toggle_phase_align(&mut self) -> Result<bool, CollabReviewBridgeError> {
        self.phase_align_enabled = !self.phase_align_enabled;
        let mut updated = self.audition_config;
        if !self.phase_align_enabled {
            updated.slot_delay_samples = [0; AB_COMPARE_SLOT_COUNT];
            updated.slot_polarity_invert = [false; AB_COMPARE_SLOT_COUNT];
            self.audition_engine.set_config(updated)?;
            self.audition_config = updated;
        }
        self.sync_review_panel_state();
        Ok(self.phase_align_enabled)
    }

    pub fn auto_align_slot_phase(
        &mut self,
        target_slot: MixCompareSlot,
        max_lag_samples: usize,
    ) -> Result<(usize, bool), CollabReviewBridgeError> {
        let ref_idx = self.audition_config.reference_slot.index();
        let target_idx = target_slot.index();
        if self.slot_buffers[ref_idx].left.is_empty() {
            return Err(CollabReviewBridgeError::MissingSlotAudio(
                self.audition_config.reference_slot,
            ));
        }
        if self.slot_buffers[target_idx].left.is_empty() {
            return Err(CollabReviewBridgeError::MissingSlotAudio(target_slot));
        }

        let ref_mono = stereo_to_mono(
            &self.slot_buffers[ref_idx].left,
            &self.slot_buffers[ref_idx].right,
        );
        let target_mono = stereo_to_mono(
            &self.slot_buffers[target_idx].left,
            &self.slot_buffers[target_idx].right,
        );
        let bounded_lag = max_lag_samples.min(MAX_PHASE_ALIGN_SAMPLES);
        let estimate = estimate_sample_delay_offset(&ref_mono, &target_mono, bounded_lag)?;

        let mut updated = self.audition_config;
        if estimate.delay_samples >= 0 {
            let delay = usize::try_from(estimate.delay_samples)
                .unwrap_or(0)
                .min(MAX_PHASE_ALIGN_SAMPLES);
            updated.slot_delay_samples[ref_idx] = delay;
            updated.slot_delay_samples[target_idx] = 0;
        } else {
            let delay = usize::try_from(estimate.delay_samples.unsigned_abs())
                .unwrap_or(0)
                .min(MAX_PHASE_ALIGN_SAMPLES);
            updated.slot_delay_samples[target_idx] = delay;
        }
        updated.slot_polarity_invert[target_idx] = estimate.inverted_polarity;

        self.audition_engine.set_config(updated)?;
        self.audition_config = updated;
        self.phase_align_enabled = true;
        self.sync_review_panel_state();

        let applied_delay = usize::try_from(estimate.delay_samples.unsigned_abs())
            .unwrap_or(0)
            .min(MAX_PHASE_ALIGN_SAMPLES);
        Ok((applied_delay, estimate.inverted_polarity))
    }

    pub fn render_audition_block(
        &mut self,
        start_frame: usize,
        frame_count: usize,
    ) -> Result<(Vec<f32>, Vec<f32>, AbMixCompareTelemetry), CollabReviewBridgeError> {
        let a_l = slice_or_zero_pad(&self.slot_buffers[0].left, start_frame, frame_count);
        let a_r = slice_or_zero_pad(&self.slot_buffers[0].right, start_frame, frame_count);
        let b_l = slice_or_zero_pad(&self.slot_buffers[1].left, start_frame, frame_count);
        let b_r = slice_or_zero_pad(&self.slot_buffers[1].right, start_frame, frame_count);
        let c_l = slice_or_zero_pad(&self.slot_buffers[2].left, start_frame, frame_count);
        let c_r = slice_or_zero_pad(&self.slot_buffers[2].right, start_frame, frame_count);

        let (out_l, out_r, telemetry) =
            self.audition_engine
                .render_offline((&a_l, &a_r), (&b_l, &b_r), (&c_l, &c_r))?;
        self.last_telemetry = telemetry;
        self.sync_review_panel_state();
        Ok((out_l, out_r, telemetry))
    }

    pub fn handle_review_panel_action(
        &mut self,
        project: &Project,
        action: SessionReviewPanelAction,
    ) -> Result<CollabBridgeCommandOutcome, CollabReviewBridgeError> {
        match action {
            SessionReviewPanelAction::SelectAuditionSlot(slot_ui) => {
                let mode = self.select_audition_slot(slot_ui);
                Ok(CollabBridgeCommandOutcome::AuditionModeChanged(mode))
            }
            SessionReviewPanelAction::ToggleBlindMode => {
                let _ = self.toggle_blind_mode();
                Ok(CollabBridgeCommandOutcome::None)
            }
            SessionReviewPanelAction::ToggleLoudnessMatch => {
                let _ = self.toggle_loudness_match()?;
                Ok(CollabBridgeCommandOutcome::None)
            }
            SessionReviewPanelAction::TogglePhaseAlign => {
                let _ = self.toggle_phase_align()?;
                Ok(CollabBridgeCommandOutcome::None)
            }
            SessionReviewPanelAction::JumpToAnnotation(raw_id) => {
                let cmd = self.jump_to_annotation(AnnotationId(raw_id))?;
                Ok(CollabBridgeCommandOutcome::SeekTimeline(cmd))
            }
            SessionReviewPanelAction::CycleAnnotationStatus(raw_id) => {
                let id = AnnotationId(raw_id);
                let status = self.cycle_annotation_status(id)?;
                Ok(CollabBridgeCommandOutcome::AnnotationStatusCycled {
                    annotation_id: id,
                    status,
                })
            }
            SessionReviewPanelAction::AddAnnotationAtPlayhead => {
                let author = self.default_author_name.clone();
                let category = self.default_category;
                let id = self.add_annotation_at_playhead(
                    author,
                    category,
                    DEFAULT_PLAYHEAD_NOTE_ZH.to_string(),
                    None,
                )?;
                Ok(CollabBridgeCommandOutcome::AnnotationAdded {
                    annotation_id: id,
                    tick: self.playhead.tick,
                })
            }
            SessionReviewPanelAction::SetStatusFilter(status_ui) => {
                self.set_review_status_filter(status_ui);
                Ok(CollabBridgeCommandOutcome::None)
            }
            SessionReviewPanelAction::ExportChecklistMarkdown => {
                let payload = self.export_checklist_markdown_zh(project.name.as_str());
                Ok(CollabBridgeCommandOutcome::ExportedChecklist(payload))
            }
            SessionReviewPanelAction::ExportChecklistJson => {
                let payload = self.export_checklist_json()?;
                Ok(CollabBridgeCommandOutcome::ExportedChecklist(payload))
            }
        }
    }

    pub fn set_comparison_snapshots(
        &mut self,
        left: SnapshotId,
        right: SnapshotId,
    ) -> Result<(), CollabReviewBridgeError> {
        self.diff_merge_state.selected_left_snapshot = Some(left.0);
        self.diff_merge_state.selected_right_snapshot = Some(right.0);
        self.refresh_semantic_diff_and_merge_plan()
    }

    pub fn refresh_semantic_diff_and_merge_plan(&mut self) -> Result<(), CollabReviewBridgeError> {
        let (Some(left_raw), Some(right_raw)) = (
            self.diff_merge_state.selected_left_snapshot,
            self.diff_merge_state.selected_right_snapshot,
        ) else {
            return Err(CollabReviewBridgeError::MissingComparisonSnapshots);
        };
        let left_id = SnapshotId(left_raw);
        let right_id = SnapshotId(right_raw);

        let diff = compute_semantic_project_diff(&self.alternatives, left_id, right_id)?;
        let current_project = self.alternatives.reconstruct_project(left_id)?;
        let incoming_project = self.alternatives.reconstruct_project(right_id)?;
        let base_snapshot = self
            .alternatives
            .find_common_ancestor(left_id, right_id)
            .unwrap_or(left_id);
        let base_project = self.alternatives.reconstruct_project(base_snapshot)?;

        let filter_tracks = if self.selected_import_tracks.is_empty() {
            None
        } else {
            Some(&self.selected_import_tracks)
        };
        let plan = plan_three_way_merge(
            &base_project,
            &current_project,
            &incoming_project,
            filter_tracks,
        )?;

        self.conflict_resolutions
            .retain(|id, _| plan.conflicts.iter().any(|c| c.conflict_id == *id));
        let rows = build_diff_row_vms(
            &diff,
            &plan,
            &current_project,
            &self.conflict_resolutions,
            self.diff_merge_state.active_filter,
        );
        let unresolved = plan
            .conflicts
            .iter()
            .filter(|c| {
                !self.conflict_resolutions.contains_key(&c.conflict_id) && c.resolution.is_none()
            })
            .count();

        self.pending_merge_plan = Some(plan);
        self.diff_merge_state.diff_rows = rows;
        self.diff_merge_state.unresolved_conflict_count = unresolved;
        Ok(())
    }

    pub fn handle_diff_merge_action(
        &mut self,
        project: &mut Project,
        action: ProjectDiffMergeAction,
    ) -> Result<CollabBridgeCommandOutcome, CollabReviewBridgeError> {
        match action {
            ProjectDiffMergeAction::SwitchBranch(raw_branch_id) => {
                let target_branch = AlternativeId(raw_branch_id);
                let prev_snap = self.alternatives.active_snapshot_id;
                let head_snap = self.alternatives.switch_branch(project, target_branch)?;
                self.diff_merge_state.selected_left_snapshot = Some(head_snap.0);
                if let Some(prev) = prev_snap {
                    self.diff_merge_state.selected_right_snapshot = Some(prev.0);
                }
                self.sync_selective_track_defaults(project);
                self.sync_diff_merge_state(project);
                let _ = self.refresh_semantic_diff_and_merge_plan();
                Ok(CollabBridgeCommandOutcome::BranchSwitched {
                    branch_id: target_branch,
                    snapshot_id: head_snap,
                })
            }
            ProjectDiffMergeAction::CreateBranchFromSelected => {
                let base_snap = self
                    .diff_merge_state
                    .selected_left_snapshot
                    .map(SnapshotId)
                    .or(self.alternatives.active_snapshot_id)
                    .ok_or(CollabReviewBridgeError::MissingActiveSnapshot)?;
                let next_index = self.alternatives.branches.len().saturating_add(1);
                let branch_id = self.alternatives.create_branch_from_snapshot(
                    format!("备选方案 {next_index}"),
                    AlternativeKind::MixRevision,
                    base_snap,
                    "从当前选中快照派生的方案分支".to_string(),
                )?;
                self.sync_diff_merge_state(project);
                Ok(CollabBridgeCommandOutcome::BranchCreated {
                    branch_id,
                    base_snapshot_id: base_snap,
                })
            }
            ProjectDiffMergeAction::CreateSnapshotNow => {
                let snap_num = self.alternatives.snapshots.len().saturating_add(1);
                let mut tags = BTreeSet::new();
                tags.insert("手动快照".to_string());
                let snapshot_id = self.alternatives.create_snapshot(
                    project,
                    format!("快照 #{snap_num}"),
                    "手动保存的工程版本快照".to_string(),
                    tags,
                )?;
                self.diff_merge_state.selected_left_snapshot = Some(snapshot_id.0);
                self.sync_diff_merge_state(project);
                Ok(CollabBridgeCommandOutcome::SnapshotCreated { snapshot_id })
            }
            ProjectDiffMergeAction::RollbackToSnapshot(raw_snap_id) => {
                let target_snapshot = SnapshotId(raw_snap_id);
                let restored = self
                    .alternatives
                    .rollback_to_snapshot(project, target_snapshot)?;
                self.diff_merge_state.selected_left_snapshot = Some(restored.0);
                self.sync_selective_track_defaults(project);
                self.sync_diff_merge_state(project);
                Ok(CollabBridgeCommandOutcome::RolledBack {
                    snapshot_id: restored,
                })
            }
            ProjectDiffMergeAction::SetDiffFilter(filter) => {
                self.diff_merge_state.active_filter = filter;
                if self.diff_merge_state.selected_left_snapshot.is_some()
                    && self.diff_merge_state.selected_right_snapshot.is_some()
                {
                    self.refresh_semantic_diff_and_merge_plan()?;
                }
                Ok(CollabBridgeCommandOutcome::None)
            }
            ProjectDiffMergeAction::SetConflictStrategy { row_id, strategy } => {
                let core_strategy = merge_strategy_ui_to_core(strategy);
                self.conflict_resolutions
                    .insert(row_id.clone(), core_strategy);
                for row in &mut self.diff_merge_state.diff_rows {
                    if row.row_id == row_id {
                        row.selected_strategy = Some(strategy);
                    }
                }
                if let Some(plan) = &self.pending_merge_plan {
                    self.diff_merge_state.unresolved_conflict_count = plan
                        .conflicts
                        .iter()
                        .filter(|c| {
                            !self.conflict_resolutions.contains_key(&c.conflict_id)
                                && c.resolution.is_none()
                        })
                        .count();
                }
                Ok(CollabBridgeCommandOutcome::None)
            }
            ProjectDiffMergeAction::ToggleTrackImportMask {
                track_id,
                mask_slot,
            } => {
                let tid = TrackId::new(track_id);
                let mask = self
                    .selective_import_masks
                    .entry(tid)
                    .or_insert_with(TrackImportMask::all);
                match mask_slot {
                    0 => {
                        if !self.selected_import_tracks.remove(&tid) {
                            self.selected_import_tracks.insert(tid);
                        }
                    }
                    1 => mask.midi_clips = !mask.midi_clips,
                    2 => mask.audio_clips = !mask.audio_clips,
                    3 => mask.automation_lanes = !mask.automation_lanes,
                    4 => mask.mixer_gain_pan = !mask.mixer_gain_pan,
                    5 => mask.plugin_chain = !mask.plugin_chain,
                    _ => mask.bus_sends = !mask.bus_sends,
                }
                self.sync_diff_merge_state(project);
                Ok(CollabBridgeCommandOutcome::None)
            }
            ProjectDiffMergeAction::ExecuteThreeWayMerge => {
                let (Some(left_raw), Some(right_raw)) = (
                    self.diff_merge_state.selected_left_snapshot,
                    self.diff_merge_state.selected_right_snapshot,
                ) else {
                    return Err(CollabReviewBridgeError::MissingComparisonSnapshots);
                };
                if self.pending_merge_plan.is_none() {
                    self.refresh_semantic_diff_and_merge_plan()?;
                }
                let plan = self
                    .pending_merge_plan
                    .clone()
                    .ok_or(CollabReviewBridgeError::NoPendingMergePlan)?;
                let left_id = SnapshotId(left_raw);
                let right_id = SnapshotId(right_raw);
                let base_id = self
                    .alternatives
                    .find_common_ancestor(left_id, right_id)
                    .unwrap_or(left_id);

                let base_project = self.alternatives.reconstruct_project(base_id)?;
                let current_project = self.alternatives.reconstruct_project(left_id)?;
                let incoming_project = self.alternatives.reconstruct_project(right_id)?;

                let (merged_project, report) = apply_three_way_merge(
                    &base_project,
                    &current_project,
                    &incoming_project,
                    &plan,
                    &self.conflict_resolutions,
                )?;
                *project = merged_project;
                let mut tags = BTreeSet::new();
                tags.insert("三方合并".to_string());
                let merged_snap = self.alternatives.create_snapshot(
                    project,
                    "三方合并结果".to_string(),
                    "通过协作合并桥接生成的合并快照".to_string(),
                    tags,
                )?;
                self.diff_merge_state.selected_left_snapshot = Some(merged_snap.0);
                self.pending_merge_plan = None;
                self.conflict_resolutions.clear();
                self.sync_selective_track_defaults(project);
                self.sync_diff_merge_state(project);
                Ok(CollabBridgeCommandOutcome::ThreeWayMergeApplied(report))
            }
        }
    }

    pub fn execute_selective_track_import(
        &mut self,
        target_project: &mut Project,
        source_snapshot: SnapshotId,
    ) -> Result<SelectiveImportReport, CollabReviewBridgeError> {
        let source_project = self.alternatives.reconstruct_project(source_snapshot)?;
        let mut selection = BTreeMap::new();
        for &tid in &self.selected_import_tracks {
            if let Some(&mask) = self.selective_import_masks.get(&tid) {
                selection.insert(tid, mask);
            }
        }
        if selection.is_empty() {
            return Err(CollabReviewBridgeError::NoSelectedImportTracks);
        }
        let report = import_selected_tracks(target_project, &source_project, &selection)?;
        self.sync_selective_track_defaults(target_project);
        self.sync_diff_merge_state(target_project);
        Ok(report)
    }

    pub fn sync_review_panel_state(&mut self) {
        let filter_query = ReviewFilterQuery {
            status: self
                .review_panel_state
                .status_filter
                .map(review_status_ui_to_core),
            category: None,
            track_id: None,
        };
        let filtered = self.review.filter_annotations(&filter_query);
        let summary = self.review.progress_summary();

        let mut rows = Vec::with_capacity(filtered.len().min(MAX_VISIBLE_ANNOTATIONS));
        for ann in filtered.into_iter().take(MAX_VISIBLE_ANNOTATIONS) {
            rows.push(ReviewAnnotationRowVm {
                annotation_id: ann.id.0,
                bar_beat_text: ann.bar_beat_label.clone(),
                timecode_text: format_timecode_ms(ann.timecode_ms),
                author_name: ann.author_name.clone(),
                category_zh: review_category_label_zh(ann.category).to_string(),
                status: review_status_core_to_ui(ann.status),
                body_preview_zh: ann.body_text.clone(),
                selected: self.selected_annotation_id == Some(ann.id),
            });
        }

        let slot_labels_zh = if self.blind_mode_enabled {
            [
                BLIND_SLOT_LABELS_ZH[0].to_string(),
                BLIND_SLOT_LABELS_ZH[1].to_string(),
                BLIND_SLOT_LABELS_ZH[2].to_string(),
            ]
        } else {
            [
                self.slot_buffers[0].label_zh.clone(),
                self.slot_buffers[1].label_zh.clone(),
                self.slot_buffers[2].label_zh.clone(),
            ]
        };

        self.review_panel_state.audition = AbcAuditionBarVm {
            active_slot: audition_mode_to_ui(self.audition_mode),
            blind_mode_enabled: self.blind_mode_enabled,
            loudness_match_enabled: self.audition_config.loudness_match_enabled,
            phase_align_enabled: self.phase_align_enabled,
            slot_labels_zh,
            slot_lufs: self.last_telemetry.short_term_lufs,
            slot_trim_db: self.last_telemetry.applied_trim_db,
            delta_rms_dbfs: self.last_telemetry.delta_rms_dbfs,
            ab_correlation: self.last_telemetry.ab_correlation,
        };
        self.review_panel_state.annotations = rows;
        self.review_panel_state.open_count = summary.open_count;
        self.review_panel_state.in_progress_count = summary.in_progress_count;
        self.review_panel_state.resolved_count = summary.resolved_count;
    }

    pub fn sync_diff_merge_state(&mut self, project: &Project) {
        let mut branch_vms =
            Vec::with_capacity(self.alternatives.branches.len().min(MAX_VISIBLE_BRANCHES));
        for (idx, branch) in self
            .alternatives
            .branches
            .values()
            .take(MAX_VISIBLE_BRANCHES)
            .enumerate()
        {
            let head_snap = branch.head_snapshot_id;
            let (snapshot_id, snapshot_label_zh, tag_summary_zh) =
                match head_snap.and_then(|sid| self.alternatives.snapshots.get(&sid)) {
                    Some(node) => {
                        let tags: Vec<&str> = node.tags.iter().map(String::as_str).collect();
                        (node.id.0, node.label_zh.clone(), tags.join(" / "))
                    }
                    None => (0, "空分支".to_string(), String::new()),
                };
            branch_vms.push(BranchNodeVm {
                branch_id: branch.id.0,
                snapshot_id,
                branch_name_zh: branch.name_zh.clone(),
                kind_label_zh: alternative_kind_label_zh(branch.kind).to_string(),
                snapshot_label_zh,
                is_active: branch.id == self.alternatives.active_branch_id,
                depth_indent: if idx == 0 { 0 } else { 1 },
                tag_summary_zh,
            });
        }

        let mut track_vms =
            Vec::with_capacity(project.tracks.len().min(MAX_VISIBLE_SELECTIVE_TRACKS));
        for (&tid, track) in project.tracks.iter().take(MAX_VISIBLE_SELECTIVE_TRACKS) {
            let mask = self
                .selective_import_masks
                .get(&tid)
                .copied()
                .unwrap_or_else(TrackImportMask::all);
            track_vms.push(SelectiveTrackRowVm {
                track_id: tid.get(),
                track_name: track.name.as_str().to_string(),
                import_selected: self.selected_import_tracks.contains(&tid),
                mask_midi: mask.midi_clips,
                mask_audio: mask.audio_clips,
                mask_automation: mask.automation_lanes,
                mask_mixer: mask.mixer_gain_pan,
                mask_plugins: mask.plugin_chain,
            });
        }

        self.diff_merge_state.branches = branch_vms;
        self.diff_merge_state.selective_tracks = track_vms;
    }

    fn sync_selective_track_defaults(&mut self, project: &Project) {
        for &tid in project.tracks.keys() {
            self.selective_import_masks
                .entry(tid)
                .or_insert_with(TrackImportMask::all);
        }
    }

    #[must_use]
    pub fn review_panel_state(&self) -> &SessionReviewPanelState {
        &self.review_panel_state
    }

    #[must_use]
    pub fn diff_merge_state(&self) -> &ProjectDiffMergeUiState {
        &self.diff_merge_state
    }

    #[must_use]
    pub fn alternatives(&self) -> &ProjectAlternativesDocument {
        &self.alternatives
    }

    #[must_use]
    pub fn alternatives_mut(&mut self) -> &mut ProjectAlternativesDocument {
        &mut self.alternatives
    }

    #[must_use]
    pub fn review(&self) -> &SessionReviewDocument {
        &self.review
    }

    #[must_use]
    pub fn audition_config(&self) -> AbMixCompareConfig {
        self.audition_config
    }

    #[must_use]
    pub fn last_telemetry(&self) -> AbMixCompareTelemetry {
        self.last_telemetry
    }

    #[must_use]
    pub fn playhead(&self) -> &TimelinePlayheadCursor {
        &self.playhead
    }

    #[must_use]
    pub fn last_seek_command(&self) -> Option<&TimelineSeekCommand> {
        self.last_seek_command.as_ref()
    }

    #[must_use]
    pub fn last_export(&self) -> Option<&ChecklistExportPayload> {
        self.last_export.as_ref()
    }
}

#[must_use]
pub const fn audition_slot_ui_to_mode(slot: AuditionSlotUi) -> MixAuditionMode {
    match slot {
        AuditionSlotUi::SlotA => MixAuditionMode::Slot(MixCompareSlot::SlotA),
        AuditionSlotUi::SlotB => MixAuditionMode::Slot(MixCompareSlot::SlotB),
        AuditionSlotUi::SlotC => MixAuditionMode::Slot(MixCompareSlot::SlotC),
        AuditionSlotUi::DeltaAB => MixAuditionMode::DeltaAB,
        AuditionSlotUi::DeltaAC => MixAuditionMode::DeltaAC,
    }
}

#[must_use]
pub const fn audition_mode_to_ui(mode: MixAuditionMode) -> AuditionSlotUi {
    match mode {
        MixAuditionMode::Slot(MixCompareSlot::SlotA) => AuditionSlotUi::SlotA,
        MixAuditionMode::Slot(MixCompareSlot::SlotB) => AuditionSlotUi::SlotB,
        MixAuditionMode::Slot(MixCompareSlot::SlotC) => AuditionSlotUi::SlotC,
        MixAuditionMode::DeltaAB => AuditionSlotUi::DeltaAB,
        MixAuditionMode::DeltaAC => AuditionSlotUi::DeltaAC,
    }
}

#[must_use]
pub const fn review_status_core_to_ui(status: ReviewStatus) -> ReviewStatusUi {
    match status {
        ReviewStatus::Open => ReviewStatusUi::Open,
        ReviewStatus::InProgress => ReviewStatusUi::InProgress,
        ReviewStatus::Resolved => ReviewStatusUi::Resolved,
    }
}

#[must_use]
pub const fn review_status_ui_to_core(status: ReviewStatusUi) -> ReviewStatus {
    match status {
        ReviewStatusUi::Open => ReviewStatus::Open,
        ReviewStatusUi::InProgress => ReviewStatus::InProgress,
        ReviewStatusUi::Resolved => ReviewStatus::Resolved,
    }
}

#[must_use]
pub const fn next_review_status(status: ReviewStatus) -> ReviewStatus {
    match status {
        ReviewStatus::Open => ReviewStatus::InProgress,
        ReviewStatus::InProgress => ReviewStatus::Resolved,
        ReviewStatus::Resolved => ReviewStatus::Open,
    }
}

#[must_use]
pub const fn merge_strategy_ui_to_core(choice: MergeStrategyChoice) -> ConflictResolutionStrategy {
    match choice {
        MergeStrategyChoice::KeepCurrent => ConflictResolutionStrategy::KeepCurrent,
        MergeStrategyChoice::TakeIncoming => ConflictResolutionStrategy::TakeIncoming,
        MergeStrategyChoice::CoexistNewTrack => ConflictResolutionStrategy::CoexistNewTrack,
    }
}

#[must_use]
pub const fn merge_strategy_core_to_ui(
    strategy: ConflictResolutionStrategy,
) -> MergeStrategyChoice {
    match strategy {
        ConflictResolutionStrategy::KeepCurrent => MergeStrategyChoice::KeepCurrent,
        ConflictResolutionStrategy::TakeIncoming => MergeStrategyChoice::TakeIncoming,
        ConflictResolutionStrategy::CoexistNewTrack => MergeStrategyChoice::CoexistNewTrack,
    }
}

fn alternative_kind_label_zh(kind: AlternativeKind) -> &'static str {
    match kind {
        AlternativeKind::Arrangement => "编曲",
        AlternativeKind::RadioEdit => "电台剪辑",
        AlternativeKind::Instrumental => "伴奏版",
        AlternativeKind::MixRevision => "混音修订",
        AlternativeKind::Custom => "自定义",
    }
}

fn review_category_label_zh(category: ReviewCategory) -> &'static str {
    match category {
        ReviewCategory::Arrangement => "编曲",
        ReviewCategory::MixBalance => "混音平衡",
        ReviewCategory::ToneEq => "音色均衡",
        ReviewCategory::Vocal => "人声",
        ReviewCategory::Mastering => "母带",
        ReviewCategory::ClientNote => "客户意见",
    }
}

fn format_timecode_ms(ms: u64) -> String {
    let total_secs = ms / 1000;
    let mins = total_secs / 60;
    let secs = total_secs % 60;
    let rem_ms = ms % 1000;
    format!("{mins:02}:{secs:02}.{rem_ms:03}")
}

fn stereo_to_mono(left: &[f32], right: &[f32]) -> Vec<f32> {
    let len = left.len().min(right.len());
    let mut mono = Vec::with_capacity(len);
    for idx in 0..len {
        mono.push(0.5 * (left[idx] + right[idx]));
    }
    mono
}

fn slice_or_zero_pad(src: &[f32], start: usize, count: usize) -> Vec<f32> {
    let mut out = vec![0.0_f32; count];
    if start >= src.len() || count == 0 {
        return out;
    }
    let available = (src.len() - start).min(count);
    out[..available].copy_from_slice(&src[start..start + available]);
    out
}

fn conflict_domain_to_filter(domain: MergeConflictDomain) -> DiffCategoryFilter {
    match domain {
        MergeConflictDomain::TrackProperty => DiffCategoryFilter::Tracks,
        MergeConflictDomain::MidiClipNotes => DiffCategoryFilter::MidiNotes,
        MergeConflictDomain::AutomationLane => DiffCategoryFilter::Automation,
        MergeConflictDomain::MixerGainPan | MergeConflictDomain::PluginChain => {
            DiffCategoryFilter::MixerChain
        }
    }
}

fn conflict_domain_label_zh(domain: MergeConflictDomain) -> &'static str {
    match domain {
        MergeConflictDomain::TrackProperty => "轨道属性冲突",
        MergeConflictDomain::MidiClipNotes => "MIDI 片段冲突",
        MergeConflictDomain::AutomationLane => "自动化曲线冲突",
        MergeConflictDomain::MixerGainPan => "混音增益/声像冲突",
        MergeConflictDomain::PluginChain => "插件链冲突",
    }
}

fn track_diff_kind_label_zh(kind: TrackDiffKind) -> &'static str {
    match kind {
        TrackDiffKind::Added => "新增轨道",
        TrackDiffKind::Removed => "删除轨道",
        TrackDiffKind::Renamed => "轨道重命名",
        TrackDiffKind::StateChanged => "轨道状态变更",
    }
}

fn midi_diff_kind_label_zh(kind: MidiNoteDiffKind) -> &'static str {
    match kind {
        MidiNoteDiffKind::Added => "新增音符",
        MidiNoteDiffKind::Removed => "删除音符",
        MidiNoteDiffKind::Modified => "修改音符",
    }
}

fn automation_diff_kind_label_zh(kind: AutomationDiffKind) -> &'static str {
    match kind {
        AutomationDiffKind::LaneAdded => "新增自动化轨",
        AutomationDiffKind::LaneRemoved => "删除自动化轨",
        AutomationDiffKind::PointsChanged => "自动化点位变更",
    }
}

fn mixer_diff_kind_label_zh(kind: MixerChainDiffKind) -> &'static str {
    match kind {
        MixerChainDiffKind::TrackGainChanged => "轨增益变更",
        MixerChainDiffKind::TrackPanChanged => "声像变更",
        MixerChainDiffKind::SendChanged => "发送量变更",
        MixerChainDiffKind::PluginNodeAdded => "新增插件",
        MixerChainDiffKind::PluginNodeRemoved => "移除插件",
        MixerChainDiffKind::PluginParamChanged => "插件参数变更",
        MixerChainDiffKind::PluginTopologyChanged => "插件链拓扑变更",
    }
}

fn build_diff_row_vms(
    diff: &SemanticProjectDiff,
    plan: &ThreeWayMergePlan,
    current_project: &Project,
    resolutions: &BTreeMap<String, ConflictResolutionStrategy>,
    filter: DiffCategoryFilter,
) -> Vec<SemanticDiffRowVm> {
    let mut rows = Vec::new();

    for conflict in &plan.conflicts {
        let category = conflict_domain_to_filter(conflict.domain);
        if filter != DiffCategoryFilter::All && filter != category {
            continue;
        }
        let selected_strategy = resolutions
            .get(&conflict.conflict_id)
            .copied()
            .or(conflict.resolution)
            .map(merge_strategy_core_to_ui);
        rows.push(SemanticDiffRowVm {
            row_id: conflict.conflict_id.clone(),
            category,
            track_name: conflict.track_name.clone(),
            change_kind_zh: conflict_domain_label_zh(conflict.domain).to_string(),
            left_value_zh: conflict.current_summary.clone(),
            right_value_zh: conflict.incoming_summary.clone(),
            has_conflict: true,
            selected_strategy,
        });
    }

    if filter == DiffCategoryFilter::All || filter == DiffCategoryFilter::Tracks {
        for (idx, entry) in diff.track_changes.iter().enumerate() {
            let track_name = entry
                .to_name
                .clone()
                .or_else(|| entry.from_name.clone())
                .unwrap_or_else(|| format!("轨道 #{}", entry.track_id.get()));
            rows.push(SemanticDiffRowVm {
                row_id: format!("diff.track.{}.{idx}", entry.track_id.get()),
                category: DiffCategoryFilter::Tracks,
                track_name,
                change_kind_zh: track_diff_kind_label_zh(entry.kind).to_string(),
                left_value_zh: entry.from_name.clone().unwrap_or_else(|| "-".to_string()),
                right_value_zh: entry
                    .to_name
                    .clone()
                    .unwrap_or_else(|| entry.detail_zh.clone()),
                has_conflict: false,
                selected_strategy: None,
            });
        }
    }

    if filter == DiffCategoryFilter::All || filter == DiffCategoryFilter::MidiNotes {
        for (idx, entry) in diff.midi_note_changes.iter().enumerate() {
            let track_name = current_project
                .tracks
                .get(&entry.track_id)
                .map(|t| t.name.as_str().to_string())
                .unwrap_or_else(|| format!("轨道 #{}", entry.track_id.get()));
            rows.push(SemanticDiffRowVm {
                row_id: format!("diff.midi.{}.{idx}", entry.note_id.get()),
                category: DiffCategoryFilter::MidiNotes,
                track_name,
                change_kind_zh: midi_diff_kind_label_zh(entry.kind).to_string(),
                left_value_zh: format!("Δpitch {}", entry.delta_pitch),
                right_value_zh: format!(
                    "Δvel {} / Δtick {}",
                    entry.delta_velocity, entry.delta_start_tick
                ),
                has_conflict: false,
                selected_strategy: None,
            });
        }
    }

    if filter == DiffCategoryFilter::All || filter == DiffCategoryFilter::Automation {
        for (idx, entry) in diff.automation_changes.iter().enumerate() {
            rows.push(SemanticDiffRowVm {
                row_id: format!("diff.auto.{}.{idx}", entry.lane_id.get()),
                category: DiffCategoryFilter::Automation,
                track_name: format!("自动化 #{}", entry.lane_id.get()),
                change_kind_zh: automation_diff_kind_label_zh(entry.kind).to_string(),
                left_value_zh: format!("{} 点", entry.changed_point_count),
                right_value_zh: format!("Δmax {:.3}", entry.max_abs_value_delta),
                has_conflict: false,
                selected_strategy: None,
            });
        }
    }

    if filter == DiffCategoryFilter::All || filter == DiffCategoryFilter::MixerChain {
        for (idx, entry) in diff.mixer_chain_changes.iter().enumerate() {
            let track_name = current_project
                .tracks
                .get(&entry.track_id)
                .map(|t| t.name.as_str().to_string())
                .unwrap_or_else(|| format!("轨道 #{}", entry.track_id.get()));
            rows.push(SemanticDiffRowVm {
                row_id: format!("diff.mixer.{}.{idx}", entry.track_id.get()),
                category: DiffCategoryFilter::MixerChain,
                track_name,
                change_kind_zh: mixer_diff_kind_label_zh(entry.kind).to_string(),
                left_value_zh: entry.from_value.clone(),
                right_value_zh: entry.to_value.clone(),
                has_conflict: false,
                selected_strategy: None,
            });
        }
    }

    rows.truncate(MAX_VISIBLE_DIFF_ROWS);
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use unbound_daw_core::model::{
        BusTarget, GainDb, MidiClip, MidiNote, MidiPitch, MidiVelocity, Pan, Track,
    };
    use unbound_daw_core::patch::{NodeKindId, NonEmptyString, PatchGraph, PatchNode};
    use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TickDuration, TimeSignature, Timebase};

    fn build_test_project(track_count: usize) -> Result<Project, Box<dyn std::error::Error>> {
        let timebase = Timebase::new(
            BpmMilli::new(120_000)?,
            TimeSignature::new(4, BeatUnit::Quarter)?,
        );
        let mut project = Project::new(NonEmptyString::new("协作混音工程")?, timebase);
        for idx in 0..track_count {
            let tid = project.id_allocator.allocate_track()?;
            let out_id = project.id_allocator.allocate_patch_node()?;
            let out_node = PatchNode {
                id: out_id,
                kind: NodeKindId::new("output")?,
                bypass: false,
                params: BTreeMap::new(),
                extra_fields: BTreeMap::new(),
            };
            let cid = project.id_allocator.allocate_clip()?;
            let nid = project.id_allocator.allocate_note()?;
            let mut notes = BTreeMap::new();
            notes.insert(
                nid,
                MidiNote {
                    id: nid,
                    start_offset: Tick::new(0),
                    duration: TickDuration::new(480)?,
                    pitch: MidiPitch::new(60 + idx as u8)?,
                    velocity: MidiVelocity::new(100)?,
                    extra_fields: BTreeMap::new(),
                },
            );
            let mut clips = BTreeMap::new();
            clips.insert(
                cid,
                MidiClip {
                    id: cid,
                    name: NonEmptyString::new(format!("乐段{}", idx + 1))?,
                    start: Tick::new(0),
                    duration: TickDuration::new(1920)?,
                    notes,
                    extra_fields: BTreeMap::new(),
                },
            );
            project.tracks.insert(
                tid,
                Track {
                    id: tid,
                    name: NonEmptyString::new(format!("音轨{}", idx + 1))?,
                    mute: false,
                    solo: false,
                    gain_db: GainDb::new(0.0)?,
                    pan: Pan::new(0.0)?,
                    color_index: idx as u8,
                    output_target: BusTarget::Master,
                    sends: BTreeMap::new(),
                    record_arm: Default::default(),
                    patch: PatchGraph::new(out_node),
                    clips,
                    audio_clips: BTreeMap::new(),
                    freeze_state: Default::default(),
                    extra_fields: BTreeMap::new(),
                },
            );
        }
        Ok(project)
    }

    fn make_sine_stereo(
        frames: usize,
        freq_hz: f32,
        gain: f32,
        delay: usize,
    ) -> (Vec<f32>, Vec<f32>) {
        let mut left = vec![0.0_f32; frames];
        let mut right = vec![0.0_f32; frames];
        let sr = 48_000.0_f32;
        for idx in delay..frames {
            let phase = 2.0 * std::f32::consts::PI * freq_hz * ((idx - delay) as f32) / sr;
            let sample = phase.sin() * gain;
            left[idx] = sample;
            right[idx] = sample;
        }
        (left, right)
    }

    #[test]
    fn from_project_initializes_and_persists_roundtrip() -> Result<(), Box<dyn std::error::Error>> {
        let mut project = build_test_project(2)?;
        let mut bridge = CollabReviewBridge::from_project(&project, DawThemeId::Dark)?;
        assert_eq!(bridge.alternatives().branches.len(), 1);
        assert_eq!(bridge.diff_merge_state().branches.len(), 1);
        assert_eq!(bridge.diff_merge_state().selective_tracks.len(), 2);

        bridge.sync_playhead(&project, Tick::new(PPQ * 4));
        let ann_id = bridge.add_annotation_at_playhead(
            "混音师".to_string(),
            ReviewCategory::Vocal,
            "副歌人声需要更靠前".to_string(),
            None,
        )?;
        assert_eq!(ann_id.0, 1);

        bridge.save_to_project(&mut project)?;
        let reloaded = CollabReviewBridge::from_project(&project, DawThemeId::Dark)?;
        assert_eq!(reloaded.review().annotations.len(), 1);
        assert_eq!(reloaded.alternatives().branches.len(), 1);
        assert_eq!(reloaded.review_panel_state().open_count, 1);
        Ok(())
    }

    #[test]
    fn timeline_annotation_add_jump_and_tick_range_sync() -> Result<(), Box<dyn std::error::Error>>
    {
        let project = build_test_project(1)?;
        let first_track = project.tracks.keys().next().copied();
        let mut bridge = CollabReviewBridge::from_project(&project, DawThemeId::Dark)?;

        bridge.sync_playhead(&project, Tick::new(PPQ * 4));
        assert_eq!(bridge.playhead().bar_beat_label, "2.1.000");
        assert_eq!(bridge.playhead().timecode_ms, 2000);
        let id_a = bridge.add_annotation_at_playhead(
            "制作人".to_string(),
            ReviewCategory::Arrangement,
            "第二小节鼓组切入".to_string(),
            first_track,
        )?;

        bridge.sync_playhead(&project, Tick::new(PPQ * 12));
        let id_b = bridge.add_annotation_at_playhead(
            "客户".to_string(),
            ReviewCategory::ClientNote,
            "第四小节吉他偏亮".to_string(),
            None,
        )?;

        let in_range = bridge.annotations_in_tick_range(Tick::new(0), Tick::new(PPQ * 8));
        assert_eq!(in_range.len(), 1);
        assert_eq!(in_range[0].id, id_a);

        let outcome = bridge.handle_review_panel_action(
            &project,
            SessionReviewPanelAction::JumpToAnnotation(id_a.0),
        )?;
        match outcome {
            CollabBridgeCommandOutcome::SeekTimeline(cmd) => {
                assert_eq!(cmd.annotation_id, id_a);
                assert_eq!(cmd.target_tick, Tick::new(PPQ * 4));
                assert_eq!(cmd.target_timecode_ms, 2000);
                assert_eq!(cmd.track_id, first_track);
            }
            _ => return Err("expected SeekTimeline outcome".into()),
        }
        assert_eq!(bridge.playhead().tick, Tick::new(PPQ * 4));
        assert!(bridge.last_seek_command().is_some());
        assert_ne!(id_a, id_b);
        Ok(())
    }

    #[test]
    fn review_panel_action_cycles_status_and_filters_annotations()
    -> Result<(), Box<dyn std::error::Error>> {
        let project = build_test_project(1)?;
        let mut bridge = CollabReviewBridge::from_project(&project, DawThemeId::Dark)?;
        bridge.set_default_author("审阅员".to_string(), ReviewCategory::ToneEq);

        bridge.sync_playhead(&project, Tick::new(PPQ * 2));
        let add_outcome = bridge.handle_review_panel_action(
            &project,
            SessionReviewPanelAction::AddAnnotationAtPlayhead,
        )?;
        let ann_id = match add_outcome {
            CollabBridgeCommandOutcome::AnnotationAdded { annotation_id, .. } => annotation_id,
            _ => return Err("expected AnnotationAdded".into()),
        };

        let c1 = bridge.handle_review_panel_action(
            &project,
            SessionReviewPanelAction::CycleAnnotationStatus(ann_id.0),
        )?;
        assert_eq!(
            c1,
            CollabBridgeCommandOutcome::AnnotationStatusCycled {
                annotation_id: ann_id,
                status: ReviewStatus::InProgress,
            }
        );
        assert_eq!(bridge.review_panel_state().in_progress_count, 1);

        let _ = bridge.handle_review_panel_action(
            &project,
            SessionReviewPanelAction::SetStatusFilter(Some(ReviewStatusUi::Open)),
        )?;
        assert!(bridge.review_panel_state().annotations.is_empty());

        let _ = bridge.handle_review_panel_action(
            &project,
            SessionReviewPanelAction::SetStatusFilter(Some(ReviewStatusUi::InProgress)),
        )?;
        assert_eq!(bridge.review_panel_state().annotations.len(), 1);

        let c2 = bridge.handle_review_panel_action(
            &project,
            SessionReviewPanelAction::CycleAnnotationStatus(ann_id.0),
        )?;
        assert_eq!(
            c2,
            CollabBridgeCommandOutcome::AnnotationStatusCycled {
                annotation_id: ann_id,
                status: ReviewStatus::Resolved,
            }
        );
        assert_eq!(bridge.review_panel_state().resolved_count, 1);
        Ok(())
    }

    #[test]
    fn review_panel_action_exports_json_and_markdown_checklists()
    -> Result<(), Box<dyn std::error::Error>> {
        let project = build_test_project(1)?;
        let mut bridge = CollabReviewBridge::from_project(&project, DawThemeId::Dark)?;
        bridge.sync_playhead(&project, Tick::new(PPQ * 8));
        let _ = bridge.add_annotation_at_playhead(
            "母带师".to_string(),
            ReviewCategory::Mastering,
            "低频 60Hz 收紧 1dB".to_string(),
            None,
        )?;

        let json_outcome = bridge
            .handle_review_panel_action(&project, SessionReviewPanelAction::ExportChecklistJson)?;
        match json_outcome {
            CollabBridgeCommandOutcome::ExportedChecklist(payload) => {
                assert_eq!(payload.format, ChecklistExportFormat::Json);
                assert_eq!(payload.total_annotations, 1);
                assert!(payload.content.contains("低频 60Hz 收紧 1dB"));
            }
            _ => return Err("expected JSON checklist export".into()),
        }

        let md_outcome = bridge.handle_review_panel_action(
            &project,
            SessionReviewPanelAction::ExportChecklistMarkdown,
        )?;
        match md_outcome {
            CollabBridgeCommandOutcome::ExportedChecklist(payload) => {
                assert_eq!(payload.format, ChecklistExportFormat::MarkdownZh);
                assert!(payload.content.contains("# 工程审阅批注清单：协作混音工程"));
                assert!(payload.content.contains("母带师"));
            }
            _ => return Err("expected Markdown checklist export".into()),
        }
        assert!(bridge.last_export().is_some());
        Ok(())
    }

    #[test]
    fn audition_slot_switching_blind_loudness_phase_and_render_telemetry()
    -> Result<(), Box<dyn std::error::Error>> {
        let project = build_test_project(1)?;
        let mut bridge = CollabReviewBridge::from_project(&project, DawThemeId::Dark)?;

        let (a_l, a_r) = make_sine_stereo(512, 440.0, 0.25, 0);
        let (b_l, b_r) = make_sine_stereo(512, 440.0, 0.5, 0);
        let (c_l, c_r) = make_sine_stereo(512, 880.0, 0.2, 0);

        bridge.load_audition_slot_buffer(
            MixCompareSlot::SlotA,
            "编曲版".to_string(),
            None,
            a_l,
            a_r,
        )?;
        bridge.load_audition_slot_buffer(
            MixCompareSlot::SlotB,
            "电台版".to_string(),
            None,
            b_l,
            b_r,
        )?;
        bridge.load_audition_slot_buffer(
            MixCompareSlot::SlotC,
            "伴奏版".to_string(),
            None,
            c_l,
            c_r,
        )?;

        assert_eq!(
            bridge.review_panel_state().audition.slot_labels_zh[0],
            "编曲版"
        );

        let _ = bridge
            .handle_review_panel_action(&project, SessionReviewPanelAction::ToggleBlindMode)?;
        assert!(bridge.review_panel_state().audition.blind_mode_enabled);
        assert_eq!(
            bridge.review_panel_state().audition.slot_labels_zh[0],
            "版本 X"
        );

        let mode_outcome = bridge.handle_review_panel_action(
            &project,
            SessionReviewPanelAction::SelectAuditionSlot(AuditionSlotUi::DeltaAB),
        )?;
        assert_eq!(
            mode_outcome,
            CollabBridgeCommandOutcome::AuditionModeChanged(MixAuditionMode::DeltaAB)
        );

        let _ = bridge
            .handle_review_panel_action(&project, SessionReviewPanelAction::ToggleLoudnessMatch)?;
        assert!(!bridge.audition_config().loudness_match_enabled);

        let (out_l, out_r, telemetry) = bridge.render_audition_block(0, 256)?;
        assert_eq!(out_l.len(), 256);
        assert_eq!(out_r.len(), 256);
        assert_eq!(telemetry.active_mode, MixAuditionMode::DeltaAB);
        assert_eq!(
            bridge.review_panel_state().audition.active_slot,
            AuditionSlotUi::DeltaAB
        );
        assert!(telemetry.ab_correlation > 0.9);
        Ok(())
    }

    #[test]
    fn auto_align_slot_phase_estimates_delay_and_updates_config()
    -> Result<(), Box<dyn std::error::Error>> {
        let project = build_test_project(1)?;
        let mut bridge = CollabReviewBridge::from_project(&project, DawThemeId::Dark)?;

        let frames = 1024;
        let mut a_l = vec![0.0_f32; frames];
        let mut b_l = vec![0.0_f32; frames];
        let mut state: u32 = 0x1234_5678;
        for idx in 100..600 {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let sample = ((state >> 8) as f32 / (u32::MAX >> 8) as f32) * 2.0 - 1.0;
            a_l[idx] = sample * 0.4;
            if idx + 12 < frames {
                b_l[idx + 12] = sample * 0.4;
            }
        }
        bridge.load_audition_slot_buffer(
            MixCompareSlot::SlotA,
            "参考 A".to_string(),
            None,
            a_l.clone(),
            a_l,
        )?;
        bridge.load_audition_slot_buffer(
            MixCompareSlot::SlotB,
            "延迟 B".to_string(),
            None,
            b_l.clone(),
            b_l,
        )?;

        let (delay, inverted) = bridge.auto_align_slot_phase(MixCompareSlot::SlotB, 64)?;
        assert_eq!(delay, 12);
        assert!(!inverted);
        assert!(
            bridge.audition_config().slot_delay_samples[0] == 12
                || bridge.audition_config().slot_delay_samples[1] == 12
        );

        let _ = bridge.toggle_phase_align()?;
        assert_eq!(bridge.audition_config().slot_delay_samples, [0, 0, 0]);
        Ok(())
    }

    #[test]
    fn branch_create_switch_snapshot_and_rollback_command_bridge()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut project = build_test_project(2)?;
        let mut bridge = CollabReviewBridge::from_project(&project, DawThemeId::Dark)?;
        let first_tid = *project.tracks.keys().next().ok_or("missing first track")?;

        let created_branch_id = match bridge.handle_diff_merge_action(
            &mut project,
            ProjectDiffMergeAction::CreateBranchFromSelected,
        )? {
            CollabBridgeCommandOutcome::BranchCreated { branch_id, .. } => branch_id,
            _ => return Err("expected BranchCreated".into()),
        };
        assert_eq!(bridge.alternatives().branches.len(), 2);

        if let Some(track) = project.tracks.get_mut(&first_tid) {
            track.gain_db = GainDb::new(-6.0)?;
        }
        let main_snap = match bridge
            .handle_diff_merge_action(&mut project, ProjectDiffMergeAction::CreateSnapshotNow)?
        {
            CollabBridgeCommandOutcome::SnapshotCreated { snapshot_id } => snapshot_id,
            _ => return Err("expected SnapshotCreated".into()),
        };

        let _ = bridge.handle_diff_merge_action(
            &mut project,
            ProjectDiffMergeAction::SwitchBranch(created_branch_id.0),
        )?;
        assert_eq!(bridge.alternatives().active_branch_id, created_branch_id);
        let gain_after_switch = project
            .tracks
            .get(&first_tid)
            .map(|t| t.gain_db.get())
            .ok_or("missing track after switch")?;
        assert!((gain_after_switch - 0.0).abs() < 1e-6);

        let _ = bridge.handle_diff_merge_action(
            &mut project,
            ProjectDiffMergeAction::RollbackToSnapshot(main_snap.0),
        )?;
        let gain_after_rollback = project
            .tracks
            .get(&first_tid)
            .map(|t| t.gain_db.get())
            .ok_or("missing track after rollback")?;
        assert!((gain_after_rollback - (-6.0)).abs() < 1e-6);
        Ok(())
    }

    #[test]
    fn semantic_diff_and_three_way_merge_conflict_resolution_flow()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut project = build_test_project(2)?;
        let mut bridge = CollabReviewBridge::from_project(&project, DawThemeId::Dark)?;
        let first_tid = *project.tracks.keys().next().ok_or("missing first track")?;

        let branch_b = match bridge.handle_diff_merge_action(
            &mut project,
            ProjectDiffMergeAction::CreateBranchFromSelected,
        )? {
            CollabBridgeCommandOutcome::BranchCreated { branch_id, .. } => branch_id,
            _ => return Err("expected BranchCreated".into()),
        };

        if let Some(track) = project.tracks.get_mut(&first_tid) {
            track.gain_db = GainDb::new(-3.0)?;
        }
        let left_snap = match bridge
            .handle_diff_merge_action(&mut project, ProjectDiffMergeAction::CreateSnapshotNow)?
        {
            CollabBridgeCommandOutcome::SnapshotCreated { snapshot_id } => snapshot_id,
            _ => return Err("expected SnapshotCreated".into()),
        };

        let _ = bridge.handle_diff_merge_action(
            &mut project,
            ProjectDiffMergeAction::SwitchBranch(branch_b.0),
        )?;
        if let Some(track) = project.tracks.get_mut(&first_tid) {
            track.gain_db = GainDb::new(2.5)?;
        }
        let right_snap = match bridge
            .handle_diff_merge_action(&mut project, ProjectDiffMergeAction::CreateSnapshotNow)?
        {
            CollabBridgeCommandOutcome::SnapshotCreated { snapshot_id } => snapshot_id,
            _ => return Err("expected SnapshotCreated".into()),
        };

        bridge.set_comparison_snapshots(left_snap, right_snap)?;
        assert!(bridge.diff_merge_state().unresolved_conflict_count >= 1);

        let conflict_ids: Vec<String> = bridge
            .diff_merge_state()
            .diff_rows
            .iter()
            .filter(|r| r.has_conflict)
            .map(|r| r.row_id.clone())
            .collect();
        assert!(!conflict_ids.is_empty());

        for cid in conflict_ids {
            let _ = bridge.handle_diff_merge_action(
                &mut project,
                ProjectDiffMergeAction::SetConflictStrategy {
                    row_id: cid,
                    strategy: MergeStrategyChoice::TakeIncoming,
                },
            )?;
        }
        assert_eq!(bridge.diff_merge_state().unresolved_conflict_count, 0);

        let merge_outcome = bridge
            .handle_diff_merge_action(&mut project, ProjectDiffMergeAction::ExecuteThreeWayMerge)?;
        match merge_outcome {
            CollabBridgeCommandOutcome::ThreeWayMergeApplied(report) => {
                assert!(report.resolved_take_incoming >= 1);
            }
            _ => return Err("expected ThreeWayMergeApplied".into()),
        }
        let merged_gain = project
            .tracks
            .get(&first_tid)
            .map(|t| t.gain_db.get())
            .ok_or("missing track after merge")?;
        assert!((merged_gain - 2.5).abs() < 1e-6);
        Ok(())
    }

    #[test]
    fn selective_track_import_mask_toggle_and_execution() -> Result<(), Box<dyn std::error::Error>>
    {
        let mut project = build_test_project(2)?;
        let mut bridge = CollabReviewBridge::from_project(&project, DawThemeId::Dark)?;
        let first_tid = *project.tracks.keys().next().ok_or("missing first track")?;

        if let Some(track) = project.tracks.get_mut(&first_tid) {
            track.gain_db = GainDb::new(4.0)?;
        }
        let source_snap = match bridge
            .handle_diff_merge_action(&mut project, ProjectDiffMergeAction::CreateSnapshotNow)?
        {
            CollabBridgeCommandOutcome::SnapshotCreated { snapshot_id } => snapshot_id,
            _ => return Err("expected SnapshotCreated".into()),
        };

        if let Some(track) = project.tracks.get_mut(&first_tid) {
            track.gain_db = GainDb::new(-5.0)?;
        }

        let _ = bridge.handle_diff_merge_action(
            &mut project,
            ProjectDiffMergeAction::ToggleTrackImportMask {
                track_id: first_tid.get(),
                mask_slot: 0,
            },
        )?;
        let _ = bridge.handle_diff_merge_action(
            &mut project,
            ProjectDiffMergeAction::ToggleTrackImportMask {
                track_id: first_tid.get(),
                mask_slot: 4,
            },
        )?;

        let row = bridge
            .diff_merge_state()
            .selective_tracks
            .iter()
            .find(|r| r.track_id == first_tid.get())
            .ok_or("missing selective track row")?;
        assert!(row.import_selected);
        assert!(!row.mask_mixer);

        let report = bridge.execute_selective_track_import(&mut project, source_snap)?;
        assert_eq!(report.updated_existing_tracks, 1);
        let kept_gain = project
            .tracks
            .get(&first_tid)
            .map(|t| t.gain_db.get())
            .ok_or("missing track after import")?;
        assert!((kept_gain - (-5.0)).abs() < 1e-6);
        Ok(())
    }

    #[test]
    fn error_paths_for_missing_annotation_and_invalid_slot_lengths()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut project = build_test_project(1)?;
        let mut bridge = CollabReviewBridge::from_project(&project, DawThemeId::Dark)?;

        let missing_jump = bridge.jump_to_annotation(AnnotationId(999));
        assert!(matches!(
            missing_jump,
            Err(CollabReviewBridgeError::AnnotationNotFound(AnnotationId(
                999
            )))
        ));

        let mismatched_slot = bridge.load_audition_slot_buffer(
            MixCompareSlot::SlotA,
            "异常槽位".to_string(),
            None,
            vec![0.0_f32; 8],
            vec![0.0_f32; 4],
        );
        assert!(matches!(
            mismatched_slot,
            Err(CollabReviewBridgeError::SlotStereoLengthMismatch { left: 8, right: 4 })
        ));

        let active_snap = bridge
            .alternatives()
            .active_snapshot_id
            .ok_or("missing active snapshot")?;
        let empty_import = bridge.execute_selective_track_import(&mut project, active_snap);
        assert!(matches!(
            empty_import,
            Err(CollabReviewBridgeError::NoSelectedImportTracks)
        ));
        Ok(())
    }
}
