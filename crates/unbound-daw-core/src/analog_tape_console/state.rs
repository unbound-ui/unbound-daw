use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::id::TrackId;
use crate::model::Project;

use super::console_topology::ConsoleStripParams;
use super::tape_formula::TapeMachineParams;
use super::validation::validate_project_analog_tape_console;

pub const ANALOG_TAPE_CONSOLE_EXTENSION_KEY: &str = "analog_tape_console_v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SuiteRoutingOrder {
    ConsoleThenTape,
    TapeThenConsole,
}

impl SuiteRoutingOrder {
    pub const ALL: [Self; 2] = [Self::ConsoleThenTape, Self::TapeThenConsole];

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::ConsoleThenTape => "先控台后磁带",
            Self::TapeThenConsole => "先磁带后控台",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompareSlot {
    SlotA,
    SlotB,
}

impl CompareSlot {
    pub const fn other(self) -> Self {
        match self {
            Self::SlotA => Self::SlotB,
            Self::SlotB => Self::SlotA,
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::SlotA => "A 槽位",
            Self::SlotB => "B 槽位",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrackAnalogSuiteSnapshot {
    pub suite_order: SuiteRoutingOrder,
    pub master_bypass: bool,
    pub auto_loudness_match: bool,
    pub active_preset_id: Option<String>,
    pub tape: TapeMachineParams,
    pub console: ConsoleStripParams,
}

impl Default for TrackAnalogSuiteSnapshot {
    fn default() -> Self {
        Self {
            suite_order: SuiteRoutingOrder::ConsoleThenTape,
            master_bypass: false,
            auto_loudness_match: true,
            active_preset_id: None,
            tape: TapeMachineParams::default(),
            console: ConsoleStripParams::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrackAnalogSuiteState {
    pub active_slot: CompareSlot,
    pub slot_a: TrackAnalogSuiteSnapshot,
    pub slot_b: TrackAnalogSuiteSnapshot,
}

impl Default for TrackAnalogSuiteState {
    fn default() -> Self {
        let initial = TrackAnalogSuiteSnapshot::default();
        Self {
            active_slot: CompareSlot::SlotA,
            slot_a: initial.clone(),
            slot_b: initial,
        }
    }
}

impl TrackAnalogSuiteState {
    pub fn from_snapshot(snapshot: TrackAnalogSuiteSnapshot) -> Self {
        Self {
            active_slot: CompareSlot::SlotA,
            slot_a: snapshot.clone(),
            slot_b: snapshot,
        }
    }

    pub fn active_snapshot(&self) -> &TrackAnalogSuiteSnapshot {
        match self.active_slot {
            CompareSlot::SlotA => &self.slot_a,
            CompareSlot::SlotB => &self.slot_b,
        }
    }

    pub fn active_snapshot_mut(&mut self) -> &mut TrackAnalogSuiteSnapshot {
        match self.active_slot {
            CompareSlot::SlotA => &mut self.slot_a,
            CompareSlot::SlotB => &mut self.slot_b,
        }
    }

    pub fn inactive_snapshot(&self) -> &TrackAnalogSuiteSnapshot {
        match self.active_slot {
            CompareSlot::SlotA => &self.slot_b,
            CompareSlot::SlotB => &self.slot_a,
        }
    }

    pub fn copy_active_to_other_slot(&mut self) {
        let snapshot = self.active_snapshot().clone();
        match self.active_slot {
            CompareSlot::SlotA => self.slot_b = snapshot,
            CompareSlot::SlotB => self.slot_a = snapshot,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct ProjectAnalogTapeConsoleState {
    pub tracks: BTreeMap<TrackId, TrackAnalogSuiteState>,
    pub master_suite: TrackAnalogSuiteState,
}

impl ProjectAnalogTapeConsoleState {
    pub fn is_default_empty(&self) -> bool {
        self.tracks.is_empty() && self.master_suite == TrackAnalogSuiteState::default()
    }

    pub fn track_state_or_default(&self, track_id: TrackId) -> TrackAnalogSuiteState {
        self.tracks.get(&track_id).cloned().unwrap_or_default()
    }

    pub fn to_deterministic_json(&self) -> Result<String, AnalogTapeConsoleError> {
        serde_json::to_string(self).map_err(|err| AnalogTapeConsoleError::InvalidExtensionPayload {
            reason: err.to_string(),
        })
    }

    pub fn from_deterministic_json(raw: &str) -> Result<Self, AnalogTapeConsoleError> {
        serde_json::from_str(raw).map_err(|err| AnalogTapeConsoleError::InvalidExtensionPayload {
            reason: err.to_string(),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Error)]
pub enum AnalogTapeConsoleError {
    #[error("参数「{field}」必须为有效有限数值，当前为非有限值")]
    NonFiniteValue { field: &'static str },

    #[error("参数「{field}」超出允许范围 [{min}, {max}]，当前值为 {value}")]
    OutOfRange {
        field: &'static str,
        value: f64,
        min: f64,
        max: f64,
    },

    #[error("中频均衡段「{band}」仅支持钟形模式，不允许设置为架式")]
    InvalidMidBandMode { band: &'static str },

    #[error("高通滤波频点（{hpf_hz} Hz）不得高于或等于低通滤波频点（{lpf_hz} Hz）")]
    InvertedFilterCutoff { hpf_hz: f64, lpf_hz: f64 },

    #[error("未知轨道编号：{track_id:?}")]
    UnknownTrack { track_id: TrackId },

    #[error("未找到指定出厂预设：{preset_id}")]
    UnknownPreset { preset_id: String },

    #[error("预设标识或名称不能为空：{field}")]
    EmptyPresetField { field: &'static str },

    #[error("扩展状态数据格式无效：{reason}")]
    InvalidExtensionPayload { reason: String },

    #[error("工程版本号已达上限，无法继续提交变更")]
    RevisionOverflow,

    #[error("没有可撤销的历史记录")]
    NothingToUndo,

    #[error("没有可重做的历史记录")]
    NothingToRedo,
}

pub fn load_project_analog_tape_console(
    project: &Project,
) -> Result<ProjectAnalogTapeConsoleState, AnalogTapeConsoleError> {
    let Some(raw) = project.extra_fields.get(ANALOG_TAPE_CONSOLE_EXTENSION_KEY) else {
        return Ok(ProjectAnalogTapeConsoleState::default());
    };
    let state: ProjectAnalogTapeConsoleState =
        serde_json::from_value(raw.clone()).map_err(|err| {
            AnalogTapeConsoleError::InvalidExtensionPayload {
                reason: err.to_string(),
            }
        })?;
    validate_project_analog_tape_console(project, &state)?;
    Ok(state)
}

pub fn store_project_analog_tape_console(
    project: &mut Project,
    state: &ProjectAnalogTapeConsoleState,
) -> Result<(), AnalogTapeConsoleError> {
    validate_project_analog_tape_console(project, state)?;
    if state.is_default_empty() {
        project
            .extra_fields
            .remove(ANALOG_TAPE_CONSOLE_EXTENSION_KEY);
    } else {
        let value = serde_json::to_value(state).map_err(|err| {
            AnalogTapeConsoleError::InvalidExtensionPayload {
                reason: err.to_string(),
            }
        })?;
        project
            .extra_fields
            .insert(ANALOG_TAPE_CONSOLE_EXTENSION_KEY.to_string(), value);
    }
    Ok(())
}
