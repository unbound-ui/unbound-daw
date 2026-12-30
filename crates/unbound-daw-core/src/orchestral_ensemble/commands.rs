use serde::{Deserialize, Serialize};

use crate::id::TrackId;

use super::layout::{SeatingLayoutStyle, apply_seating_layout, clamp_stage_position};
use super::state::{OrchestralEnsembleError, OrchestralEnsembleState, SectionSlot};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum OrchestralEnsembleCommand {
    ApplyPreset {
        preset_id: String,
    },
    SwitchSeatingLayout {
        layout_style: SeatingLayoutStyle,
    },
    MoveSection {
        section_id: String,
        stage_x_meters: f32,
        stage_y_meters: f32,
    },
    SetSectionPlayers {
        section_id: String,
        players: u8,
        desks: u8,
    },
    BindSectionTrack {
        section_id: String,
        track_id: Option<TrackId>,
    },
    AddSection {
        slot: SectionSlot,
    },
    RemoveSection {
        section_id: String,
    },
}

impl OrchestralEnsembleCommand {
    pub fn description_zh(&self) -> String {
        match self {
            Self::ApplyPreset { .. } => "切换管弦乐团编制模板".to_owned(),
            Self::SwitchSeatingLayout { layout_style } => {
                format!("切换舞台摆位为{}", layout_style.display_name_zh())
            }
            Self::MoveSection { .. } => "调整声部舞台坐标".to_owned(),
            Self::SetSectionPlayers { .. } => "调整声部人数与谱台".to_owned(),
            Self::BindSectionTrack { .. } => "更新声部轨道绑定".to_owned(),
            Self::AddSection { .. } => "新增乐团声部".to_owned(),
            Self::RemoveSection { .. } => "移除乐团声部".to_owned(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OrchestralEnsembleUndoRecord {
    pub description_zh: String,
    pub before: OrchestralEnsembleState,
    pub after: OrchestralEnsembleState,
}

pub fn apply_ensemble_command(
    state: &mut OrchestralEnsembleState,
    command: OrchestralEnsembleCommand,
) -> Result<OrchestralEnsembleUndoRecord, OrchestralEnsembleError> {
    let before = state.clone();
    let description_zh = command.description_zh();
    let mut candidate = state.clone();

    match command {
        OrchestralEnsembleCommand::ApplyPreset { preset_id } => {
            candidate = OrchestralEnsembleState::from_preset(&preset_id)?;
        }
        OrchestralEnsembleCommand::SwitchSeatingLayout { layout_style } => {
            apply_seating_layout(&mut candidate, layout_style);
        }
        OrchestralEnsembleCommand::MoveSection {
            section_id,
            stage_x_meters,
            stage_y_meters,
        } => {
            let (clamped_x, clamped_y) =
                clamp_stage_position(&section_id, stage_x_meters, stage_y_meters)?;
            let slot = candidate.section_mut(&section_id).ok_or_else(|| {
                OrchestralEnsembleError::SectionNotFound {
                    section_id: section_id.clone(),
                }
            })?;
            slot.stage_x_meters = clamped_x;
            slot.stage_y_meters = clamped_y;
        }
        OrchestralEnsembleCommand::SetSectionPlayers {
            section_id,
            players,
            desks,
        } => {
            if players == 0 {
                return Err(OrchestralEnsembleError::InvalidPlayerCount {
                    section_id,
                    players,
                });
            }
            if desks == 0 || desks > players {
                return Err(OrchestralEnsembleError::InvalidDeskCount {
                    section_id,
                    desks,
                    players,
                });
            }
            let slot = candidate.section_mut(&section_id).ok_or_else(|| {
                OrchestralEnsembleError::SectionNotFound {
                    section_id: section_id.clone(),
                }
            })?;
            slot.players = players;
            slot.desks = desks;
        }
        OrchestralEnsembleCommand::BindSectionTrack {
            section_id,
            track_id,
        } => {
            let slot = candidate.section_mut(&section_id).ok_or_else(|| {
                OrchestralEnsembleError::SectionNotFound {
                    section_id: section_id.clone(),
                }
            })?;
            slot.bound_track_id = track_id;
        }
        OrchestralEnsembleCommand::AddSection { slot } => {
            slot.validate()?;
            if candidate.section(&slot.section_id).is_some() {
                return Err(OrchestralEnsembleError::DuplicateSectionId {
                    section_id: slot.section_id,
                });
            }
            candidate.sections.push(slot);
        }
        OrchestralEnsembleCommand::RemoveSection { section_id } => {
            let Some(index) = candidate
                .sections
                .iter()
                .position(|slot| slot.section_id == section_id)
            else {
                return Err(OrchestralEnsembleError::SectionNotFound { section_id });
            };
            candidate.sections.remove(index);
        }
    }

    candidate.validate()?;
    *state = candidate.clone();
    Ok(OrchestralEnsembleUndoRecord {
        description_zh,
        before,
        after: candidate,
    })
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OrchestralEnsembleHistory {
    undo_stack: Vec<OrchestralEnsembleUndoRecord>,
    redo_stack: Vec<OrchestralEnsembleUndoRecord>,
    max_entries: usize,
}

impl OrchestralEnsembleHistory {
    pub fn new(max_entries: usize) -> Self {
        Self {
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_entries: max_entries.max(1),
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn undo_len(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_len(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn execute(
        &mut self,
        state: &mut OrchestralEnsembleState,
        command: OrchestralEnsembleCommand,
    ) -> Result<OrchestralEnsembleUndoRecord, OrchestralEnsembleError> {
        let record = apply_ensemble_command(state, command)?;
        self.redo_stack.clear();
        if self.undo_stack.len() >= self.max_entries {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(record.clone());
        Ok(record)
    }

    pub fn undo(
        &mut self,
        state: &mut OrchestralEnsembleState,
    ) -> Result<OrchestralEnsembleUndoRecord, OrchestralEnsembleError> {
        let record = self
            .undo_stack
            .pop()
            .ok_or(OrchestralEnsembleError::NothingToUndo)?;
        *state = record.before.clone();
        self.redo_stack.push(record.clone());
        Ok(record)
    }

    pub fn redo(
        &mut self,
        state: &mut OrchestralEnsembleState,
    ) -> Result<OrchestralEnsembleUndoRecord, OrchestralEnsembleError> {
        let record = self
            .redo_stack
            .pop()
            .ok_or(OrchestralEnsembleError::NothingToRedo)?;
        *state = record.after.clone();
        self.undo_stack.push(record.clone());
        Ok(record)
    }
}
