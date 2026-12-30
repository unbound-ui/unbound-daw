use unbound_daw_core::id::TrackId;
use unbound_daw_core::model::Project;
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::track_batch::{
    BatchColorMode, BatchGainAdjust, BatchRenamePreview, BatchRenameRule, PanSpreadSpec,
    SequenceRule, TRACK_BATCH_PALETTE_COUNT, TrackBatchError, TrackBatchHistory,
    TrackInstrumentCategory, TrackPresetLibrary, TrackVisibilityFilter, TrackVisibilitySummary,
    apply_batch_color, apply_batch_gain, apply_batch_rename, apply_pan_spread, apply_track_preset,
    apply_track_visibility_flags, capture_track_preset, evaluate_track_visibility,
    preview_batch_rename,
};
use unbound_ui::theme::ThemeKind;

use crate::views::track_batch::copy::{
    COPY_STATUS_FILTER_RESET, COPY_STATUS_READY, COPY_STATUS_SELECTION_UPDATED,
    format_applied_status, format_redone_status, format_undone_status,
};
use crate::views::track_batch::types::{TrackBatchAction, TrackBatchTab};

#[derive(Debug, Clone)]
pub struct TrackBatchPanelState {
    pub theme: ThemeKind,
    pub active_tab: TrackBatchTab,
    pub selected_tracks: Vec<TrackId>,
    pub rename_rule: BatchRenameRule,
    pub rename_preview: Option<BatchRenamePreview>,
    pub gradient_start_color: u8,
    pub gradient_end_color: u8,
    pub pan_spread: PanSpreadSpec,
    pub visibility_filter: TrackVisibilityFilter,
    pub visibility_summary: TrackVisibilitySummary,
    pub preset_library: TrackPresetLibrary,
    pub preset_search_query: String,
    pub preset_category_filter: Option<TrackInstrumentCategory>,
    pub history: TrackBatchHistory,
    pub status_message: String,
}

impl Default for TrackBatchPanelState {
    fn default() -> Self {
        Self::new(ThemeKind::Dark)
    }
}

impl TrackBatchPanelState {
    pub fn new(theme: ThemeKind) -> Self {
        Self {
            theme,
            active_tab: TrackBatchTab::BatchRename,
            selected_tracks: Vec::new(),
            rename_rule: BatchRenameRule::default(),
            rename_preview: None,
            gradient_start_color: 0,
            gradient_end_color: 11,
            pan_spread: PanSpreadSpec::default(),
            visibility_filter: TrackVisibilityFilter::default(),
            visibility_summary: TrackVisibilitySummary {
                total_tracks: 0,
                visible_track_ids: Vec::new(),
                hidden_track_ids: Vec::new(),
            },
            preset_library: TrackPresetLibrary::new(),
            preset_search_query: String::new(),
            preset_category_filter: None,
            history: TrackBatchHistory::default(),
            status_message: COPY_STATUS_READY.to_string(),
        }
    }

    pub fn sync_from_project(&mut self, project: &Project) {
        self.selected_tracks
            .retain(|id| project.tracks.contains_key(id));
        if self.selected_tracks.is_empty() && !project.tracks.is_empty() {
            self.selected_tracks = project.tracks.keys().copied().collect();
        }
        self.refresh_derived(project);
    }

    pub fn refresh_derived(&mut self, project: &Project) {
        self.visibility_summary = evaluate_track_visibility(project, &self.visibility_filter);
        self.rename_preview = if self.selected_tracks.is_empty() {
            None
        } else {
            preview_batch_rename(project, &self.selected_tracks, &self.rename_rule).ok()
        };
    }

    pub fn apply_action(
        &mut self,
        project: &mut Project,
        action: TrackBatchAction,
    ) -> Result<(), TrackBatchError> {
        match action {
            TrackBatchAction::SelectTab(tab) => {
                self.active_tab = tab;
            }
            TrackBatchAction::ToggleTrackSelection(track_id) => {
                if let Some(pos) = self.selected_tracks.iter().position(|id| *id == track_id) {
                    self.selected_tracks.remove(pos);
                } else if project.tracks.contains_key(&track_id) {
                    self.selected_tracks.push(track_id);
                } else {
                    return Err(TrackBatchError::TrackNotFound(track_id.get()));
                }
                self.status_message = COPY_STATUS_SELECTION_UPDATED.to_string();
            }
            TrackBatchAction::SelectAllTracks => {
                self.selected_tracks = project.tracks.keys().copied().collect();
                self.status_message = COPY_STATUS_SELECTION_UPDATED.to_string();
            }
            TrackBatchAction::ClearSelection => {
                self.selected_tracks.clear();
                self.status_message = COPY_STATUS_SELECTION_UPDATED.to_string();
            }
            TrackBatchAction::SetRenamePrefix(prefix) => {
                self.rename_rule.prefix = prefix;
            }
            TrackBatchAction::SetRenameSuffix(suffix) => {
                self.rename_rule.suffix = suffix;
            }
            TrackBatchAction::SetRenameFindReplace { find, replace } => {
                self.rename_rule.find = find;
                self.rename_rule.replace = replace;
            }
            TrackBatchAction::SetRenameSequenceStyle(style_opt) => {
                self.rename_rule.sequence = style_opt.map(|style| SequenceRule {
                    style,
                    ..SequenceRule::default()
                });
            }
            TrackBatchAction::ToggleRenameByCategory => {
                self.rename_rule.by_instrument_category = !self.rename_rule.by_instrument_category;
            }
            TrackBatchAction::ApplyBatchRename => {
                let record = apply_batch_rename(project, &self.selected_tracks, &self.rename_rule)?;
                self.status_message = format_applied_status(&record.label);
                self.history.push(record);
            }
            TrackBatchAction::CycleGradientStartColor => {
                self.gradient_start_color =
                    (self.gradient_start_color + 1) % (TRACK_BATCH_PALETTE_COUNT as u8);
            }
            TrackBatchAction::CycleGradientEndColor => {
                self.gradient_end_color =
                    (self.gradient_end_color + 1) % (TRACK_BATCH_PALETTE_COUNT as u8);
            }
            TrackBatchAction::SetGradientRange { start, end } => {
                if usize::from(start) >= TRACK_BATCH_PALETTE_COUNT {
                    return Err(TrackBatchError::InvalidColorIndex(start));
                }
                if usize::from(end) >= TRACK_BATCH_PALETTE_COUNT {
                    return Err(TrackBatchError::InvalidColorIndex(end));
                }
                self.gradient_start_color = start;
                self.gradient_end_color = end;
            }
            TrackBatchAction::ApplyColorByCategory => {
                let record = apply_batch_color(
                    project,
                    &self.selected_tracks,
                    BatchColorMode::ByInstrumentCategory,
                )?;
                self.status_message = format_applied_status(&record.label);
                self.history.push(record);
            }
            TrackBatchAction::ApplyColorGradient => {
                let record = apply_batch_color(
                    project,
                    &self.selected_tracks,
                    BatchColorMode::Gradient {
                        start_color_index: self.gradient_start_color,
                        end_color_index: self.gradient_end_color,
                    },
                )?;
                self.status_message = format_applied_status(&record.label);
                self.history.push(record);
            }
            TrackBatchAction::ApplyFolderInheritColor {
                folder_id,
                step_stride,
            } => {
                let record = apply_batch_color(
                    project,
                    &self.selected_tracks,
                    BatchColorMode::FolderInherit {
                        folder_id,
                        step_stride,
                    },
                )?;
                self.status_message = format_applied_status(&record.label);
                self.history.push(record);
            }
            TrackBatchAction::AdjustSelectedGainDb(delta_db) => {
                let record = apply_batch_gain(
                    project,
                    &self.selected_tracks,
                    BatchGainAdjust {
                        delta_db,
                        clamp_to_bounds: true,
                    },
                )?;
                self.status_message = format_applied_status(&record.label);
                self.history.push(record);
            }
            TrackBatchAction::AdjustPanSpreadWidth(delta) => {
                if delta.is_finite() {
                    self.pan_spread.width = (self.pan_spread.width + delta).clamp(0.0, 1.0);
                }
            }
            TrackBatchAction::TogglePanAlternateSides => {
                self.pan_spread.alternate_sides = !self.pan_spread.alternate_sides;
            }
            TrackBatchAction::ApplyPanSpread => {
                let record = apply_pan_spread(project, &self.selected_tracks, self.pan_spread)?;
                self.status_message = format_applied_status(&record.label);
                self.history.push(record);
            }
            TrackBatchAction::ToggleHideEmpty => {
                self.visibility_filter.hide_empty = !self.visibility_filter.hide_empty;
            }
            TrackBatchAction::ToggleHideMuted => {
                self.visibility_filter.hide_muted = !self.visibility_filter.hide_muted;
            }
            TrackBatchAction::ToggleHideFrozen => {
                self.visibility_filter.hide_frozen = !self.visibility_filter.hide_frozen;
            }
            TrackBatchAction::ToggleVisibilityCategory(category) => {
                if !self.visibility_filter.categories.remove(&category) {
                    self.visibility_filter.categories.insert(category);
                }
            }
            TrackBatchAction::SetVisibilitySearch(query) => {
                self.visibility_filter.search_query = query;
            }
            TrackBatchAction::ResetVisibilityFilter => {
                self.visibility_filter = TrackVisibilityFilter::default();
                self.status_message = COPY_STATUS_FILTER_RESET.to_string();
            }
            TrackBatchAction::ApplyVisibilityFilter => {
                let record = apply_track_visibility_flags(project, &self.visibility_filter);
                self.status_message = format_applied_status(&record.label);
                self.history.push(record);
            }
            TrackBatchAction::SetPresetSearch(query) => {
                self.preset_search_query = query;
            }
            TrackBatchAction::SetPresetCategoryFilter(cat) => {
                self.preset_category_filter = cat;
            }
            TrackBatchAction::SavePrimaryTrackAsPreset {
                preset_id,
                preset_name,
                tags,
            } => {
                let first_id = *self
                    .selected_tracks
                    .first()
                    .ok_or(TrackBatchError::EmptyTrackSelection)?;
                let track = project
                    .tracks
                    .get(&first_id)
                    .ok_or(TrackBatchError::TrackNotFound(first_id.get()))?;
                let validated_name =
                    NonEmptyString::new(preset_name).map_err(|_| TrackBatchError::EmptyPresetId)?;
                let category = TrackInstrumentCategory::infer_from_track(track);
                let preset =
                    capture_track_preset(track, preset_id, validated_name, category, tags)?;
                let label = format!("保存通道条模板「{}」", preset.name.as_str());
                self.preset_library.insert(preset)?;
                self.status_message = format_applied_status(&label);
            }
            TrackBatchAction::LoadPresetToSelectedTracks { preset_id } => {
                let preset = self
                    .preset_library
                    .get(&preset_id)
                    .cloned()
                    .ok_or(TrackBatchError::EmptyPresetId)?;
                if self.selected_tracks.is_empty() {
                    return Err(TrackBatchError::EmptyTrackSelection);
                }
                let mut combined_before = Vec::with_capacity(self.selected_tracks.len());
                let mut combined_after = Vec::with_capacity(self.selected_tracks.len());
                for &track_id in &self.selected_tracks {
                    let rec = apply_track_preset(project, track_id, &preset)?;
                    combined_before.extend(rec.before);
                    combined_after.extend(rec.after);
                }
                let label = format!(
                    "向 {} 条轨道加载模板「{}」",
                    self.selected_tracks.len(),
                    preset.name.as_str()
                );
                self.status_message = format_applied_status(&label);
                self.history
                    .push(unbound_daw_core::track_batch::TrackBatchUndoRecord {
                        label,
                        before: combined_before,
                        after: combined_after,
                    });
            }
            TrackBatchAction::Undo => {
                let label = self.history.undo(project)?;
                self.status_message = format_undone_status(&label);
            }
            TrackBatchAction::Redo => {
                let label = self.history.redo(project)?;
                self.status_message = format_redone_status(&label);
            }
        }
        self.refresh_derived(project);
        Ok(())
    }
}
