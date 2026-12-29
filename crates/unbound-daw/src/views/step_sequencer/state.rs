use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;

use crate::views::step_sequencer::copy::{
    COPY_LANE_DEFAULT_CLAP, COPY_LANE_DEFAULT_HIHAT, COPY_LANE_DEFAULT_KICK,
    COPY_LANE_DEFAULT_SNARE, COPY_PATTERN_DEFAULT_NAME, COPY_STATUS_CONVERTED_MIDI,
    COPY_STATUS_EUC_APPLIED, COPY_STATUS_EUC_PREVIEW_UPDATED, COPY_STATUS_LANE_LEN_UPDATED,
    COPY_STATUS_LANE_MUTE_TOGGLED, COPY_STATUS_LANE_SOLO_TOGGLED, COPY_STATUS_PAGE_UPDATED,
    COPY_STATUS_PARAM_RESET, COPY_STATUS_PARAM_UPDATED, COPY_STATUS_QUICK_FILL_APPLIED,
    COPY_STATUS_READY, COPY_STATUS_RESOLUTION_UPDATED, COPY_STATUS_STEP_TOGGLED,
};
use crate::views::step_sequencer::euclidean::{
    apply_euclidean_to_cells, apply_quick_fill_mask, apply_quick_fill_to_cells,
    extract_active_mask, generate_euclidean_pattern,
};
use crate::views::step_sequencer::grid::{GridHitTarget, StepGridMetrics};
use crate::views::step_sequencer::sublanes::{
    SublaneHitTarget, SublaneMetrics, set_cell_param_from_normalized,
};
use crate::views::step_sequencer::types::{
    EuclideanGeneratorState, MAX_STEP_COUNT, MAX_STEP_COUNT_U8, MIN_STEP_COUNT, QuickFillPreset,
    STEP_PAGE_SIZE, STEP_SEQ_COMPACT_WIDTH_PX, StepCellView, StepLaneView, StepSelection,
    StepSequencerResolution, StepSequencerUiAction, StepSublaneKind,
};

#[derive(Debug, Clone)]
pub struct StepSequencerViewState {
    pub pattern_name: String,
    pub resolution: StepSequencerResolution,
    pub current_page: usize,
    pub lanes: Vec<StepLaneView>,
    pub selected_lane_index: usize,
    pub selected_step: Option<StepSelection>,
    pub playhead_step: Option<usize>,
    pub sublane_expanded: bool,
    pub active_sublane: StepSublaneKind,
    pub euclidean: EuclideanGeneratorState,
    pub theme: ThemeKind,
    pub viewport_width: f32,
    pub scale_factor: f32,
    pub status_message: String,
    pub dirty: bool,
    pub pending_actions: Vec<StepSequencerUiAction>,
    pub converted_midi_count: usize,
}

impl Default for StepSequencerViewState {
    fn default() -> Self {
        let mut kick = StepLaneView::new(1, COPY_LANE_DEFAULT_KICK, 36, 16);
        for step in [0, 4, 8, 12] {
            kick.steps[step] = StepCellView::active_default();
        }

        let mut snare = StepLaneView::new(2, COPY_LANE_DEFAULT_SNARE, 38, 16);
        for step in [4, 12] {
            snare.steps[step] = StepCellView::active_default();
        }

        let mut hihat = StepLaneView::new(3, COPY_LANE_DEFAULT_HIHAT, 42, 12);
        for step in (0..12).step_by(2) {
            hihat.steps[step] = StepCellView::active_default();
        }

        let mut clap = StepLaneView::new(4, COPY_LANE_DEFAULT_CLAP, 39, 16);
        clap.steps[12] = StepCellView::active_default();

        let mut state = Self {
            pattern_name: COPY_PATTERN_DEFAULT_NAME.to_string(),
            resolution: StepSequencerResolution::Steps16,
            current_page: 0,
            lanes: vec![kick, snare, hihat, clap],
            selected_lane_index: 0,
            selected_step: Some(StepSelection {
                lane_index: 0,
                step_index: 0,
            }),
            playhead_step: Some(0),
            sublane_expanded: true,
            active_sublane: StepSublaneKind::Velocity,
            euclidean: EuclideanGeneratorState::default(),
            theme: ThemeKind::Dark,
            viewport_width: 1280.0,
            scale_factor: 1.0,
            status_message: COPY_STATUS_READY.to_string(),
            dirty: false,
            pending_actions: Vec::new(),
            converted_midi_count: 0,
        };
        state.refresh_euclidean_preview();
        state
    }
}

impl StepSequencerViewState {
    pub fn with_viewport(viewport_width: f32, scale_factor: f32, theme: ThemeKind) -> Self {
        Self {
            viewport_width: viewport_width.max(320.0),
            scale_factor: scale_factor.clamp(1.0, 4.0),
            theme,
            ..Self::default()
        }
    }

    pub fn is_compact_viewport(&self) -> bool {
        self.viewport_width < STEP_SEQ_COMPACT_WIDTH_PX
    }

    pub fn visible_step_range(&self) -> (usize, usize) {
        let total = self.resolution.step_count();
        let page_count = self.resolution.page_count();
        let clamped_page = self.current_page.min(page_count.saturating_sub(1));
        let start = clamped_page * STEP_PAGE_SIZE;
        let end = (start + STEP_PAGE_SIZE).min(total);
        (start, end)
    }

    pub fn selected_lane(&self) -> Option<&StepLaneView> {
        self.lanes.get(self.selected_lane_index)
    }

    pub fn selected_lane_mut(&mut self) -> Option<&mut StepLaneView> {
        self.lanes.get_mut(self.selected_lane_index)
    }

    pub fn lane_step_counts_stack(&self, out: &mut [u8; 16]) -> usize {
        let count = self.lanes.len().min(out.len());
        for (idx, lane) in self.lanes.iter().take(count).enumerate() {
            out[idx] = lane.step_count;
        }
        count
    }

    pub fn take_dirty(&mut self) -> bool {
        let was_dirty = self.dirty;
        self.dirty = false;
        was_dirty
    }

    pub fn drain_pending_actions(&mut self) -> Vec<StepSequencerUiAction> {
        std::mem::take(&mut self.pending_actions)
    }

    pub fn refresh_euclidean_preview(&mut self) {
        let clamped_steps = self.euclidean.steps.clamp(1, MAX_STEP_COUNT);
        let clamped_pulses = self.euclidean.pulses.min(clamped_steps);
        let clamped_rotation = self.euclidean.rotation % clamped_steps;
        self.euclidean.steps = clamped_steps;
        self.euclidean.pulses = clamped_pulses;
        self.euclidean.rotation = clamped_rotation;
        self.euclidean.preview_len = generate_euclidean_pattern(
            clamped_steps,
            clamped_pulses,
            clamped_rotation,
            &mut self.euclidean.preview_buffer,
        );
    }

    pub fn hit_test_grid(&self, pos: Vec2, canvas_size: Vec2) -> Option<GridHitTarget> {
        let (page_start, page_end) = self.visible_step_range();
        let visible_steps = page_end.saturating_sub(page_start).max(1);
        let metrics = StepGridMetrics::compute(canvas_size, visible_steps, self.lanes.len());
        let mut counts = [0_u8; 16];
        let count = self.lane_step_counts_stack(&mut counts);
        metrics.hit_test(pos, page_start, &counts[..count])
    }

    pub fn hit_test_sublane(&self, pos: Vec2, canvas_size: Vec2) -> Option<SublaneHitTarget> {
        let (page_start, page_end) = self.visible_step_range();
        let visible_steps = page_end.saturating_sub(page_start).max(1);
        let metrics = SublaneMetrics::compute(canvas_size, visible_steps);
        metrics.hit_test(pos, page_start)
    }

    pub fn handle_grid_click(
        &mut self,
        pos: Vec2,
        canvas_size: Vec2,
    ) -> Option<StepSequencerUiAction> {
        let hit = self.hit_test_grid(pos, canvas_size)?;
        if !hit.within_lane_length {
            return None;
        }
        let action = StepSequencerUiAction::ToggleStep {
            lane_index: hit.lane_index,
            step_index: hit.step_index,
        };
        if self.apply_action(&action) {
            Some(action)
        } else {
            None
        }
    }

    pub fn handle_sublane_drag(
        &mut self,
        pos: Vec2,
        canvas_size: Vec2,
    ) -> Option<StepSequencerUiAction> {
        let hit = self.hit_test_sublane(pos, canvas_size)?;
        let lane = self.lanes.get(self.selected_lane_index)?;
        if hit.step_index >= usize::from(lane.step_count) {
            return None;
        }
        let action = StepSequencerUiAction::SetStepParam {
            lane_index: self.selected_lane_index,
            step_index: hit.step_index,
            sublane: self.active_sublane,
            normalized_value: hit.normalized_value,
        };
        if self.apply_action(&action) {
            Some(action)
        } else {
            None
        }
    }

    pub fn handle_sublane_double_click(
        &mut self,
        pos: Vec2,
        canvas_size: Vec2,
    ) -> Option<StepSequencerUiAction> {
        let hit = self.hit_test_sublane(pos, canvas_size)?;
        let lane = self.lanes.get(self.selected_lane_index)?;
        if hit.step_index >= usize::from(lane.step_count) {
            return None;
        }
        let action = StepSequencerUiAction::ResetStepParam {
            lane_index: self.selected_lane_index,
            step_index: hit.step_index,
            sublane: self.active_sublane,
        };
        if self.apply_action(&action) {
            Some(action)
        } else {
            None
        }
    }

    pub fn preview_quick_fill_mask(
        &self,
        lane_index: usize,
        preset: QuickFillPreset,
        out: &mut [bool; MAX_STEP_COUNT],
    ) -> usize {
        let Some(lane) = self.lanes.get(lane_index) else {
            for slot in out.iter_mut() {
                *slot = false;
            }
            return 0;
        };
        let mut current = [false; MAX_STEP_COUNT];
        let step_count = usize::from(lane.step_count);
        extract_active_mask(&lane.steps, step_count, &mut current);
        apply_quick_fill_mask(step_count, preset, &current, out)
    }

    pub fn batch_apply_quick_fill(&mut self, lane_index: usize, preset: QuickFillPreset) -> bool {
        let Some(lane) = self.lanes.get_mut(lane_index) else {
            return false;
        };
        let step_count = usize::from(lane.step_count);
        apply_quick_fill_to_cells(&mut lane.steps, step_count, preset);
        self.dirty = true;
        true
    }

    pub fn batch_apply_euclidean(
        &mut self,
        lane_index: usize,
        steps: usize,
        pulses: usize,
        rotation: usize,
    ) -> bool {
        let Some(lane) = self.lanes.get_mut(lane_index) else {
            return false;
        };
        let step_count = usize::from(lane.step_count);
        apply_euclidean_to_cells(&mut lane.steps, step_count, steps, pulses, rotation);
        self.dirty = true;
        true
    }

    pub fn apply_action(&mut self, action: &StepSequencerUiAction) -> bool {
        let changed = match *action {
            StepSequencerUiAction::ToggleStep {
                lane_index,
                step_index,
            } => {
                if let Some(lane) = self.lanes.get_mut(lane_index)
                    && step_index < usize::from(lane.step_count)
                    && step_index < MAX_STEP_COUNT
                {
                    lane.steps[step_index].active = !lane.steps[step_index].active;
                    self.selected_lane_index = lane_index;
                    self.selected_step = Some(StepSelection {
                        lane_index,
                        step_index,
                    });
                    self.status_message = COPY_STATUS_STEP_TOGGLED.to_string();
                    true
                } else {
                    false
                }
            }
            StepSequencerUiAction::SetStepParam {
                lane_index,
                step_index,
                sublane,
                normalized_value,
            } => {
                if let Some(lane) = self.lanes.get_mut(lane_index)
                    && step_index < usize::from(lane.step_count)
                    && step_index < MAX_STEP_COUNT
                {
                    set_cell_param_from_normalized(
                        &mut lane.steps[step_index],
                        sublane,
                        normalized_value,
                    );
                    self.selected_lane_index = lane_index;
                    self.selected_step = Some(StepSelection {
                        lane_index,
                        step_index,
                    });
                    self.status_message = COPY_STATUS_PARAM_UPDATED.to_string();
                    true
                } else {
                    false
                }
            }
            StepSequencerUiAction::ResetStepParam {
                lane_index,
                step_index,
                sublane,
            } => {
                if let Some(lane) = self.lanes.get_mut(lane_index)
                    && step_index < usize::from(lane.step_count)
                    && step_index < MAX_STEP_COUNT
                {
                    lane.steps[step_index].reset_sublane_param(sublane);
                    self.selected_lane_index = lane_index;
                    self.selected_step = Some(StepSelection {
                        lane_index,
                        step_index,
                    });
                    self.status_message = COPY_STATUS_PARAM_RESET.to_string();
                    true
                } else {
                    false
                }
            }
            StepSequencerUiAction::SetLaneStepCount {
                lane_index,
                step_count,
            } => {
                if let Some(lane) = self.lanes.get_mut(lane_index) {
                    let clamped = step_count.clamp(MIN_STEP_COUNT, MAX_STEP_COUNT_U8);
                    lane.step_count = clamped;
                    self.status_message = COPY_STATUS_LANE_LEN_UPDATED.to_string();
                    true
                } else {
                    false
                }
            }
            StepSequencerUiAction::AdjustLaneStepCount { lane_index, delta } => {
                if let Some(lane) = self.lanes.get_mut(lane_index) {
                    let next = (i16::from(lane.step_count) + i16::from(delta))
                        .clamp(i16::from(MIN_STEP_COUNT), i16::from(MAX_STEP_COUNT_U8))
                        as u8;
                    lane.step_count = next;
                    self.status_message = COPY_STATUS_LANE_LEN_UPDATED.to_string();
                    true
                } else {
                    false
                }
            }
            StepSequencerUiAction::ToggleLaneMute { lane_index } => {
                if let Some(lane) = self.lanes.get_mut(lane_index) {
                    lane.mute = !lane.mute;
                    self.status_message = COPY_STATUS_LANE_MUTE_TOGGLED.to_string();
                    true
                } else {
                    false
                }
            }
            StepSequencerUiAction::ToggleLaneSolo { lane_index } => {
                if let Some(lane) = self.lanes.get_mut(lane_index) {
                    lane.solo = !lane.solo;
                    self.status_message = COPY_STATUS_LANE_SOLO_TOGGLED.to_string();
                    true
                } else {
                    false
                }
            }
            StepSequencerUiAction::SelectLane { lane_index } => {
                if lane_index < self.lanes.len() {
                    self.selected_lane_index = lane_index;
                    let step_index = self
                        .selected_step
                        .map(|s| s.step_index)
                        .unwrap_or(0)
                        .min(usize::from(self.lanes[lane_index].step_count).saturating_sub(1));
                    self.selected_step = Some(StepSelection {
                        lane_index,
                        step_index,
                    });
                    true
                } else {
                    false
                }
            }
            StepSequencerUiAction::SelectStep {
                lane_index,
                step_index,
            } => {
                if let Some(lane) = self.lanes.get(lane_index)
                    && step_index < usize::from(lane.step_count)
                {
                    self.selected_lane_index = lane_index;
                    self.selected_step = Some(StepSelection {
                        lane_index,
                        step_index,
                    });
                    true
                } else {
                    false
                }
            }
            StepSequencerUiAction::SetResolution(res) => {
                self.resolution = res;
                let max_page = res.page_count().saturating_sub(1);
                if self.current_page > max_page {
                    self.current_page = max_page;
                }
                self.status_message = COPY_STATUS_RESOLUTION_UPDATED.to_string();
                true
            }
            StepSequencerUiAction::SetPage(page) => {
                let max_page = self.resolution.page_count().saturating_sub(1);
                self.current_page = page.min(max_page);
                self.status_message = COPY_STATUS_PAGE_UPDATED.to_string();
                true
            }
            StepSequencerUiAction::ToggleSublanePanel => {
                self.sublane_expanded = !self.sublane_expanded;
                true
            }
            StepSequencerUiAction::SelectSublane(kind) => {
                self.active_sublane = kind;
                self.sublane_expanded = true;
                true
            }
            StepSequencerUiAction::ApplyQuickFill { lane_index, preset } => {
                if self.batch_apply_quick_fill(lane_index, preset) {
                    self.status_message = COPY_STATUS_QUICK_FILL_APPLIED.to_string();
                    true
                } else {
                    false
                }
            }
            StepSequencerUiAction::ToggleEuclideanPanel => {
                self.euclidean.expanded = !self.euclidean.expanded;
                self.euclidean.preview_active = self.euclidean.expanded;
                self.refresh_euclidean_preview();
                true
            }
            StepSequencerUiAction::SetEuclideanParams {
                steps,
                pulses,
                rotation,
            } => {
                self.euclidean.steps = steps.clamp(1, MAX_STEP_COUNT);
                self.euclidean.pulses = pulses.min(self.euclidean.steps);
                self.euclidean.rotation = rotation % self.euclidean.steps;
                self.euclidean.preview_active = true;
                self.refresh_euclidean_preview();
                self.status_message = COPY_STATUS_EUC_PREVIEW_UPDATED.to_string();
                true
            }
            StepSequencerUiAction::AdjustEuclideanSteps(delta) => {
                let next = (self.euclidean.steps as i32 + i32::from(delta))
                    .clamp(1, MAX_STEP_COUNT as i32) as usize;
                self.euclidean.steps = next;
                self.euclidean.preview_active = true;
                self.refresh_euclidean_preview();
                self.status_message = COPY_STATUS_EUC_PREVIEW_UPDATED.to_string();
                true
            }
            StepSequencerUiAction::AdjustEuclideanPulses(delta) => {
                let next = (self.euclidean.pulses as i32 + i32::from(delta))
                    .clamp(0, self.euclidean.steps as i32) as usize;
                self.euclidean.pulses = next;
                self.euclidean.preview_active = true;
                self.refresh_euclidean_preview();
                self.status_message = COPY_STATUS_EUC_PREVIEW_UPDATED.to_string();
                true
            }
            StepSequencerUiAction::AdjustEuclideanRotation(delta) => {
                let steps = self.euclidean.steps.max(1) as i32;
                let next =
                    (self.euclidean.rotation as i32 + i32::from(delta)).rem_euclid(steps) as usize;
                self.euclidean.rotation = next;
                self.euclidean.preview_active = true;
                self.refresh_euclidean_preview();
                self.status_message = COPY_STATUS_EUC_PREVIEW_UPDATED.to_string();
                true
            }
            StepSequencerUiAction::ApplyEuclideanToLane { lane_index } => {
                self.refresh_euclidean_preview();
                let applied = self.batch_apply_euclidean(
                    lane_index,
                    self.euclidean.steps,
                    self.euclidean.pulses,
                    self.euclidean.rotation,
                );
                if applied {
                    self.status_message = COPY_STATUS_EUC_APPLIED.to_string();
                }
                applied
            }
            StepSequencerUiAction::ConvertToMidiClip => {
                self.converted_midi_count = self.converted_midi_count.saturating_add(1);
                self.status_message = COPY_STATUS_CONVERTED_MIDI.to_string();
                true
            }
            StepSequencerUiAction::SetPlayheadStep(step) => {
                let clamped = step.map(|s| s % self.resolution.step_count().max(1));
                if self.playhead_step != clamped {
                    self.playhead_step = clamped;
                    true
                } else {
                    false
                }
            }
        };

        if changed {
            self.dirty = true;
            self.pending_actions.push(action.clone());
        }
        changed
    }
}
