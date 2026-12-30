use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::id::TrackId;
use crate::model::Project;

use super::catalog::{InstrumentFamily, PitchZoneStatus, find_instrument_spec};
use super::layout::{
    STAGE_X_MAX_METERS, STAGE_X_MIN_METERS, STAGE_Y_MAX_METERS, STAGE_Y_MIN_METERS,
    SeatingLayoutStyle,
};
use super::presets::find_orchestral_preset;

pub const ORCHESTRAL_CONDUCTOR_EXTENSION_KEY: &str = "orchestral_conductor_v1";

#[derive(Debug, Error, Clone, PartialEq)]
pub enum OrchestralEnsembleError {
    #[error("音高值 {pitch} 超出有效范围（0..=127）")]
    InvalidMidiPitch { pitch: u8 },

    #[error(
        "乐器 {instrument_id} 移调换算越界：输入音高 {input_pitch}，移调 {transposition_semitones} 半音，结果 {computed_pitch}"
    )]
    TranspositionOutOfBounds {
        instrument_id: String,
        input_pitch: u8,
        transposition_semitones: i8,
        computed_pitch: i16,
    },

    #[error("未找到编号为 {preset_id} 的管弦乐团模板")]
    UnknownPreset { preset_id: String },

    #[error("未找到编号为 {instrument_id} 的管弦乐器规格")]
    UnknownInstrument { instrument_id: String },

    #[error("声部 {section_id} 所属家族与乐器 {instrument_id} 规格不一致")]
    FamilyMismatch {
        section_id: String,
        instrument_id: String,
    },

    #[error("声部编号重复：{section_id}")]
    DuplicateSectionId { section_id: String },

    #[error("未找到编号为 {section_id} 的声部")]
    SectionNotFound { section_id: String },

    #[error("声部编号不能为空")]
    EmptySectionId,

    #[error("声部 {section_id} 的中文名称不能为空")]
    EmptySectionLabel { section_id: String },

    #[error("声部 {section_id} 演奏人数必须至少为 1，当前为 {players}")]
    InvalidPlayerCount { section_id: String, players: u8 },

    #[error("声部 {section_id} 谱台数 {desks} 无效（需在 1..={players} 范围内）")]
    InvalidDeskCount {
        section_id: String,
        desks: u8,
        players: u8,
    },

    #[error("声部 {section_id} 舞台坐标包含非有限数值")]
    NonFiniteStageCoordinate { section_id: String },

    #[error("声部 {section_id} 舞台坐标 ({x}, {y}) 超出允许边界")]
    StageCoordinateOutOfBounds { section_id: String, x: f32, y: f32 },

    #[error("序列化管弦乐团编制状态失败：{0}")]
    SerializationFailed(String),

    #[error("反序列化管弦乐团编制状态失败：{0}")]
    DeserializationFailed(String),

    #[error("当前没有可撤销的编制操作")]
    NothingToUndo,

    #[error("当前没有可重做的编制操作")]
    NothingToRedo,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SectionSlot {
    pub section_id: String,
    pub instrument_id: String,
    pub label_zh: String,
    pub family: InstrumentFamily,
    pub players: u8,
    pub desks: u8,
    pub stage_x_meters: f32,
    pub stage_y_meters: f32,
    pub bound_track_id: Option<TrackId>,
}

impl SectionSlot {
    pub fn validate(&self) -> Result<(), OrchestralEnsembleError> {
        if self.section_id.trim().is_empty() {
            return Err(OrchestralEnsembleError::EmptySectionId);
        }
        if self.label_zh.trim().is_empty() {
            return Err(OrchestralEnsembleError::EmptySectionLabel {
                section_id: self.section_id.clone(),
            });
        }
        let spec = find_instrument_spec(&self.instrument_id).ok_or_else(|| {
            OrchestralEnsembleError::UnknownInstrument {
                instrument_id: self.instrument_id.clone(),
            }
        })?;
        if spec.family != self.family {
            return Err(OrchestralEnsembleError::FamilyMismatch {
                section_id: self.section_id.clone(),
                instrument_id: self.instrument_id.clone(),
            });
        }
        if self.players == 0 {
            return Err(OrchestralEnsembleError::InvalidPlayerCount {
                section_id: self.section_id.clone(),
                players: self.players,
            });
        }
        if self.desks == 0 || self.desks > self.players {
            return Err(OrchestralEnsembleError::InvalidDeskCount {
                section_id: self.section_id.clone(),
                desks: self.desks,
                players: self.players,
            });
        }
        if !self.stage_x_meters.is_finite() || !self.stage_y_meters.is_finite() {
            return Err(OrchestralEnsembleError::NonFiniteStageCoordinate {
                section_id: self.section_id.clone(),
            });
        }
        if !(STAGE_X_MIN_METERS..=STAGE_X_MAX_METERS).contains(&self.stage_x_meters)
            || !(STAGE_Y_MIN_METERS..=STAGE_Y_MAX_METERS).contains(&self.stage_y_meters)
        {
            return Err(OrchestralEnsembleError::StageCoordinateOutOfBounds {
                section_id: self.section_id.clone(),
                x: self.stage_x_meters,
                y: self.stage_y_meters,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OrchestralEnsembleState {
    pub active_preset_id: String,
    pub layout_style: SeatingLayoutStyle,
    pub sections: Vec<SectionSlot>,
}

impl OrchestralEnsembleState {
    pub fn from_preset(preset_id: &str) -> Result<Self, OrchestralEnsembleError> {
        let preset = find_orchestral_preset(preset_id).ok_or_else(|| {
            OrchestralEnsembleError::UnknownPreset {
                preset_id: preset_id.to_owned(),
            }
        })?;
        let state = Self {
            active_preset_id: preset.preset_id,
            layout_style: preset.layout_style,
            sections: preset.sections,
        };
        state.validate()?;
        Ok(state)
    }

    pub fn validate(&self) -> Result<(), OrchestralEnsembleError> {
        let mut seen_ids = BTreeSet::new();
        for section in &self.sections {
            section.validate()?;
            if !seen_ids.insert(section.section_id.as_str()) {
                return Err(OrchestralEnsembleError::DuplicateSectionId {
                    section_id: section.section_id.clone(),
                });
            }
        }
        Ok(())
    }

    pub fn section(&self, section_id: &str) -> Option<&SectionSlot> {
        self.sections
            .iter()
            .find(|slot| slot.section_id == section_id)
    }

    pub fn section_mut(&mut self, section_id: &str) -> Option<&mut SectionSlot> {
        self.sections
            .iter_mut()
            .find(|slot| slot.section_id == section_id)
    }

    pub fn total_players(&self) -> u32 {
        self.sections
            .iter()
            .map(|slot| u32::from(slot.players))
            .sum()
    }

    pub fn players_by_family(&self) -> BTreeMap<InstrumentFamily, u32> {
        let mut counts = BTreeMap::new();
        for slot in &self.sections {
            *counts.entry(slot.family).or_insert(0) += u32::from(slot.players);
        }
        counts
    }

    pub fn guard_section_pitch(
        &self,
        section_id: &str,
        sounding_pitch: u8,
    ) -> Result<PitchZoneStatus, OrchestralEnsembleError> {
        let slot =
            self.section(section_id)
                .ok_or_else(|| OrchestralEnsembleError::SectionNotFound {
                    section_id: section_id.to_owned(),
                })?;
        let spec = find_instrument_spec(&slot.instrument_id).ok_or_else(|| {
            OrchestralEnsembleError::UnknownInstrument {
                instrument_id: slot.instrument_id.clone(),
            }
        })?;
        Ok(spec.classify_sounding_pitch(sounding_pitch))
    }
}

pub fn save_ensemble_to_project(
    project: &mut Project,
    state: &OrchestralEnsembleState,
) -> Result<(), OrchestralEnsembleError> {
    state.validate()?;
    let encoded = serde_json::to_value(state)
        .map_err(|err| OrchestralEnsembleError::SerializationFailed(err.to_string()))?;
    project
        .extra_fields
        .insert(ORCHESTRAL_CONDUCTOR_EXTENSION_KEY.to_owned(), encoded);
    Ok(())
}

pub fn load_ensemble_from_project(
    project: &Project,
) -> Result<Option<OrchestralEnsembleState>, OrchestralEnsembleError> {
    let Some(raw) = project.extra_fields.get(ORCHESTRAL_CONDUCTOR_EXTENSION_KEY) else {
        return Ok(None);
    };
    let state: OrchestralEnsembleState = serde_json::from_value(raw.clone())
        .map_err(|err| OrchestralEnsembleError::DeserializationFailed(err.to_string()))?;
    state.validate()?;
    Ok(Some(state))
}

pub fn clear_ensemble_from_project(project: &mut Project) -> bool {
    project
        .extra_fields
        .remove(ORCHESTRAL_CONDUCTOR_EXTENSION_KEY)
        .is_some()
}
