use unbound_app::prelude::{AppRuntime, Application};
use unbound_daw_core::arranger_track::{
    ArrangerCommand, ArrangerHistory, ArrangerSectionId, ArrangerTrackError, load_arranger_track,
};
use unbound_daw_core::model::Project;
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::timebase::{PPQ, Tick, TickDuration};
use unbound_ui::theme::ThemeKind;

use super::copy::{
    COPY_STATUS_ADDED, COPY_STATUS_DELETED, COPY_STATUS_DUPLICATED, COPY_STATUS_KIND_CHANGED,
    COPY_STATUS_LOOPED, COPY_STATUS_NO_SELECTION, COPY_STATUS_NOTHING_TO_REDO,
    COPY_STATUS_NOTHING_TO_UNDO, COPY_STATUS_OVERLAP_REJECTED, COPY_STATUS_READY,
    COPY_STATUS_REDONE, COPY_STATUS_RENAMED, COPY_STATUS_REORDERED, COPY_STATUS_RESIZED,
    COPY_STATUS_UNDONE, section_kind_label,
};
use super::types::{
    ArrangerDragState, ArrangerHitTarget, ArrangerLaneViewport, ArrangerTrackAction,
    compute_reorder_preview, hit_test_arranger_lane,
};

#[derive(Debug, Clone)]
pub struct ArrangerTrackViewState {
    pub selected_section_id: Option<ArrangerSectionId>,
    pub hovered_section_id: Option<ArrangerSectionId>,
    pub drag_state: Option<ArrangerDragState>,
    pub context_menu_section_id: Option<ArrangerSectionId>,
    pub history: ArrangerHistory,
    pub status_message: String,
    pub theme: ThemeKind,
}

impl Default for ArrangerTrackViewState {
    fn default() -> Self {
        Self {
            selected_section_id: None,
            hovered_section_id: None,
            drag_state: None,
            context_menu_section_id: None,
            history: ArrangerHistory::new(),
            status_message: COPY_STATUS_READY.to_string(),
            theme: ThemeKind::Dark,
        }
    }
}

impl ArrangerTrackViewState {
    pub fn with_theme(theme: ThemeKind) -> Self {
        Self {
            theme,
            ..Self::default()
        }
    }

    pub fn can_undo(&self) -> bool {
        self.history.can_undo()
    }

    pub fn can_redo(&self) -> bool {
        self.history.can_redo()
    }

    pub fn ticks_per_bar(project: &Project) -> u64 {
        let sig = project.timebase.time_signature();
        let beat_ticks = (PPQ * 4) / u64::from(sig.beat_unit().denominator()).max(1);
        beat_ticks.saturating_mul(u64::from(sig.numerator())).max(1)
    }

    pub fn apply_action_to_project(
        &mut self,
        project: &mut Project,
        action: ArrangerTrackAction,
    ) -> Result<bool, ArrangerTrackError> {
        match action {
            ArrangerTrackAction::SelectSection(section_id) => {
                let changed = self.selected_section_id != section_id;
                self.selected_section_id = section_id;
                if section_id.is_none() {
                    self.context_menu_section_id = None;
                }
                Ok(changed)
            }
            ArrangerTrackAction::OpenContextMenu(section_id) => {
                let changed = self.context_menu_section_id != section_id;
                self.context_menu_section_id = section_id;
                if let Some(id) = section_id {
                    self.selected_section_id = Some(id);
                }
                Ok(changed)
            }
            ArrangerTrackAction::AddSection {
                kind,
                duration_bars,
            } => {
                let doc = load_arranger_track(project)?;
                let start_tick = doc
                    .sections
                    .last()
                    .map(|last| last.end_tick())
                    .transpose()?
                    .unwrap_or(Tick::ZERO);
                let bars = duration_bars.max(1);
                let dur_ticks = Self::ticks_per_bar(project).saturating_mul(bars);
                let duration_ticks =
                    TickDuration::new(dur_ticks).map_err(|_| ArrangerTrackError::TickOverflow)?;
                let index_label = doc.len() + 1;
                let name_str = format!("{} {index_label}", section_kind_label(kind));
                let name = NonEmptyString::new(name_str)
                    .map_err(|_| ArrangerTrackError::InvalidSectionName)?;
                let record = self.history.apply(
                    project,
                    ArrangerCommand::AddSection {
                        name,
                        kind,
                        start_tick,
                        duration_ticks,
                        color_index: None,
                    },
                )?;
                self.selected_section_id = record.affected_section_id;
                self.status_message = COPY_STATUS_ADDED.to_string();
                Ok(true)
            }
            ArrangerTrackAction::RenameSection { section_id, name } => {
                let trimmed = name.trim();
                let valid = NonEmptyString::new(trimmed.to_string())
                    .map_err(|_| ArrangerTrackError::InvalidSectionName)?;
                let _ = self.history.apply(
                    project,
                    ArrangerCommand::RenameSection {
                        section_id,
                        name: valid,
                    },
                )?;
                self.status_message = COPY_STATUS_RENAMED.to_string();
                Ok(true)
            }
            ArrangerTrackAction::CycleSectionKind(section_id) => {
                let doc = load_arranger_track(project)?;
                let current = doc
                    .section(section_id)
                    .ok_or(ArrangerTrackError::SectionNotFound(section_id))?
                    .kind;
                let next = current.next_kind();
                let _ = self.history.apply(
                    project,
                    ArrangerCommand::SetSectionKind {
                        section_id,
                        kind: next,
                        sync_color: true,
                    },
                )?;
                self.status_message = COPY_STATUS_KIND_CHANGED.to_string();
                Ok(true)
            }
            ArrangerTrackAction::SetSectionKind { section_id, kind } => {
                let _ = self.history.apply(
                    project,
                    ArrangerCommand::SetSectionKind {
                        section_id,
                        kind,
                        sync_color: true,
                    },
                )?;
                self.status_message = COPY_STATUS_KIND_CHANGED.to_string();
                Ok(true)
            }
            ArrangerTrackAction::LoopSection(section_id) => {
                let _ = self
                    .history
                    .apply(project, ArrangerCommand::LoopSection { section_id })?;
                self.selected_section_id = Some(section_id);
                self.status_message = COPY_STATUS_LOOPED.to_string();
                Ok(true)
            }
            ArrangerTrackAction::DuplicateSection(section_id) => {
                let record = self.history.apply(
                    project,
                    ArrangerCommand::DuplicateSection {
                        section_id,
                        target_index: None,
                    },
                )?;
                self.selected_section_id = record.affected_section_id;
                self.status_message = COPY_STATUS_DUPLICATED.to_string();
                Ok(true)
            }
            ArrangerTrackAction::DeleteSection(section_id) => {
                let _ = self
                    .history
                    .apply(project, ArrangerCommand::RemoveSection { section_id })?;
                if self.selected_section_id == Some(section_id) {
                    let doc = load_arranger_track(project)?;
                    self.selected_section_id = doc.sections.first().map(|s| s.id);
                }
                if self.context_menu_section_id == Some(section_id) {
                    self.context_menu_section_id = None;
                }
                self.status_message = COPY_STATUS_DELETED.to_string();
                Ok(true)
            }
            ArrangerTrackAction::ReorderSection {
                section_id,
                target_index,
            } => {
                let _ = self.history.apply(
                    project,
                    ArrangerCommand::ReorderSection {
                        section_id,
                        target_index,
                    },
                )?;
                self.selected_section_id = Some(section_id);
                self.status_message = COPY_STATUS_REORDERED.to_string();
                Ok(true)
            }
            ArrangerTrackAction::ResizeSection {
                section_id,
                start_tick,
                duration_ticks,
            } => {
                let res = self.history.apply(
                    project,
                    ArrangerCommand::ResizeSection {
                        section_id,
                        start_tick,
                        duration_ticks,
                    },
                );
                match res {
                    Ok(_) => {
                        self.selected_section_id = Some(section_id);
                        self.status_message = COPY_STATUS_RESIZED.to_string();
                        Ok(true)
                    }
                    Err(err @ ArrangerTrackError::OverlappingSections { .. }) => {
                        self.status_message = COPY_STATUS_OVERLAP_REJECTED.to_string();
                        Err(err)
                    }
                    Err(err) => Err(err),
                }
            }
            ArrangerTrackAction::Undo => {
                if self.history.undo(project)? {
                    self.drag_state = None;
                    self.status_message = COPY_STATUS_UNDONE.to_string();
                    Ok(true)
                } else {
                    self.status_message = COPY_STATUS_NOTHING_TO_UNDO.to_string();
                    Ok(false)
                }
            }
            ArrangerTrackAction::Redo => {
                if self.history.redo(project)? {
                    self.drag_state = None;
                    self.status_message = COPY_STATUS_REDONE.to_string();
                    Ok(true)
                } else {
                    self.status_message = COPY_STATUS_NOTHING_TO_REDO.to_string();
                    Ok(false)
                }
            }
        }
    }

    pub fn begin_pointer_drag(
        &mut self,
        project: &Project,
        viewport: ArrangerLaneViewport,
        x: f32,
        y: f32,
    ) -> ArrangerHitTarget {
        let Ok(doc) = load_arranger_track(project) else {
            return ArrangerHitTarget::EmptyLane;
        };
        let target = hit_test_arranger_lane(&doc, viewport, x, y);
        match target {
            ArrangerHitTarget::SectionBody(section_id) => {
                self.selected_section_id = Some(section_id);
                if let Some(origin_index) = doc.section_index(section_id) {
                    let (preview_target_index, preview_insert_x) =
                        compute_reorder_preview(&doc, viewport, x);
                    self.drag_state = Some(ArrangerDragState::Reorder {
                        section_id,
                        origin_index,
                        pointer_x: x,
                        preview_target_index,
                        preview_insert_x,
                    });
                }
            }
            ArrangerHitTarget::SectionLeftEdge(section_id) => {
                self.selected_section_id = Some(section_id);
                if let Some(sec) = doc.section(section_id) {
                    self.drag_state = Some(ArrangerDragState::ResizeLeft {
                        section_id,
                        origin_start_tick: sec.start_tick,
                        origin_duration_ticks: sec.duration_ticks,
                        preview_start_tick: sec.start_tick,
                        preview_duration_ticks: sec.duration_ticks,
                    });
                }
            }
            ArrangerHitTarget::SectionRightEdge(section_id) => {
                self.selected_section_id = Some(section_id);
                if let Some(sec) = doc.section(section_id) {
                    self.drag_state = Some(ArrangerDragState::ResizeRight {
                        section_id,
                        origin_start_tick: sec.start_tick,
                        origin_duration_ticks: sec.duration_ticks,
                        preview_duration_ticks: sec.duration_ticks,
                    });
                }
            }
            ArrangerHitTarget::EmptyLane => {
                self.drag_state = None;
                self.context_menu_section_id = None;
            }
        }
        target
    }

    pub fn update_pointer_drag(
        &mut self,
        project: &Project,
        viewport: ArrangerLaneViewport,
        pointer_x: f32,
    ) -> bool {
        let Some(current_drag) = self.drag_state else {
            return false;
        };
        let Ok(doc) = load_arranger_track(project) else {
            return false;
        };
        let min_bar = viewport.ticks_per_bar.max(1);

        match current_drag {
            ArrangerDragState::Reorder {
                section_id,
                origin_index,
                ..
            } => {
                let (preview_target_index, preview_insert_x) =
                    compute_reorder_preview(&doc, viewport, pointer_x);
                self.drag_state = Some(ArrangerDragState::Reorder {
                    section_id,
                    origin_index,
                    pointer_x,
                    preview_target_index,
                    preview_insert_x,
                });
                true
            }
            ArrangerDragState::ResizeLeft {
                section_id,
                origin_start_tick,
                origin_duration_ticks,
                ..
            } => {
                let end_tick = origin_start_tick
                    .get()
                    .saturating_add(origin_duration_ticks.get());
                let snapped = viewport.snap_tick_to_bar(viewport.x_to_tick(pointer_x));
                let max_start = end_tick.saturating_sub(min_bar);
                let new_start = snapped.min(max_start);
                let new_dur_raw = end_tick.saturating_sub(new_start).max(1);
                if let Ok(preview_duration_ticks) = TickDuration::new(new_dur_raw) {
                    self.drag_state = Some(ArrangerDragState::ResizeLeft {
                        section_id,
                        origin_start_tick,
                        origin_duration_ticks,
                        preview_start_tick: Tick::new(new_start),
                        preview_duration_ticks,
                    });
                    return true;
                }
                false
            }
            ArrangerDragState::ResizeRight {
                section_id,
                origin_start_tick,
                origin_duration_ticks,
                ..
            } => {
                let snapped_end = viewport.snap_tick_to_bar(viewport.x_to_tick(pointer_x));
                let new_dur_raw = snapped_end
                    .saturating_sub(origin_start_tick.get())
                    .max(min_bar);
                if let Ok(preview_duration_ticks) = TickDuration::new(new_dur_raw) {
                    self.drag_state = Some(ArrangerDragState::ResizeRight {
                        section_id,
                        origin_start_tick,
                        origin_duration_ticks,
                        preview_duration_ticks,
                    });
                    return true;
                }
                false
            }
        }
    }

    pub fn require_selected_section(&mut self) -> Option<ArrangerSectionId> {
        if self.selected_section_id.is_none() {
            self.status_message = COPY_STATUS_NO_SELECTION.to_string();
        }
        self.selected_section_id
    }
}

pub fn apply_arranger_track_action<A: Application>(
    state: &mut ArrangerTrackViewState,
    project: &mut Project,
    runtime: &mut AppRuntime<A>,
    action: ArrangerTrackAction,
) -> Result<bool, ArrangerTrackError> {
    let result = state.apply_action_to_project(project, action);
    if matches!(result, Ok(true)) || result.is_err() {
        runtime.invalidate();
    }
    result
}

pub fn commit_pointer_drag<A: Application>(
    state: &mut ArrangerTrackViewState,
    project: &mut Project,
    runtime: &mut AppRuntime<A>,
) -> Result<bool, ArrangerTrackError> {
    let Some(drag) = state.drag_state.take() else {
        return Ok(false);
    };
    let action = match drag {
        ArrangerDragState::Reorder {
            section_id,
            origin_index,
            preview_target_index,
            ..
        } => {
            if origin_index == preview_target_index {
                runtime.invalidate();
                return Ok(false);
            }
            ArrangerTrackAction::ReorderSection {
                section_id,
                target_index: preview_target_index,
            }
        }
        ArrangerDragState::ResizeLeft {
            section_id,
            origin_start_tick,
            origin_duration_ticks,
            preview_start_tick,
            preview_duration_ticks,
        } => {
            if preview_start_tick == origin_start_tick
                && preview_duration_ticks == origin_duration_ticks
            {
                runtime.invalidate();
                return Ok(false);
            }
            ArrangerTrackAction::ResizeSection {
                section_id,
                start_tick: preview_start_tick,
                duration_ticks: preview_duration_ticks,
            }
        }
        ArrangerDragState::ResizeRight {
            section_id,
            origin_start_tick,
            origin_duration_ticks,
            preview_duration_ticks,
        } => {
            if preview_duration_ticks == origin_duration_ticks {
                runtime.invalidate();
                return Ok(false);
            }
            ArrangerTrackAction::ResizeSection {
                section_id,
                start_tick: origin_start_tick,
                duration_ticks: preview_duration_ticks,
            }
        }
    };
    let res = state.apply_action_to_project(project, action);
    runtime.invalidate();
    res
}

pub fn cancel_pointer_drag<A: Application>(
    state: &mut ArrangerTrackViewState,
    runtime: &mut AppRuntime<A>,
) {
    if state.drag_state.take().is_some() {
        runtime.invalidate();
    }
}
