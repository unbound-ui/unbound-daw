use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::bleed_config::{PhaseAlignConfig, SuppressedBleedConfig};
use super::persistence::{canonicalize_state, validate_state};
use super::types::{
    DrumTriggerChannel, DrumTriggerStudioState, RoundRobinMode, TriggerSampleSlot,
    VelocityLayerSlot,
};

#[derive(Debug, Clone, PartialEq, Error)]
pub enum DrumTriggerError {
    #[error("不支持的鼓组触发模型版本: {version}（当前支持 1..={max_supported}）")]
    UnsupportedSchemaVersion { version: u32, max_supported: u32 },
    #[error("参数 {field} 包含非有限数值（NaN 或无穷大）")]
    NonFiniteParameter { field: String },
    #[error("参数 {field} 超出合法范围 [{min}, {max}]，实际值: {value}")]
    OutOfRange {
        field: String,
        value: f64,
        min: f64,
        max: f64,
    },
    #[error("参数 {field} 频率范围非法: low={low_hz} Hz >= high={high_hz} Hz")]
    InvalidFrequencyOrder {
        field: String,
        low_hz: f32,
        high_hz: f32,
    },
    #[error("字段 {field} 不能为空")]
    EmptyField { field: String },
    #[error("鼓件通道数量 {count} 超出上限 {max}")]
    ChannelLimitExceeded { count: usize, max: usize },
    #[error("鼓件通道 {channel_id} 已存在")]
    ChannelAlreadyExists { channel_id: u32 },
    #[error("未找到鼓件通道 {channel_id}")]
    ChannelNotFound { channel_id: u32 },
    #[error("鼓件通道键 {key} 与内部 channel_id {inner_id} 不一致")]
    MismatchedChannelKey { key: u32, inner_id: u32 },
    #[error("采样槽索引 {slot_index} 越界（允许 0..{max}）")]
    InvalidSlotIndex { slot_index: u8, max: usize },
    #[error("通道 {channel_id} 存在重复采样槽索引 {slot_index}")]
    DuplicateSlotIndex { channel_id: u32, slot_index: u8 },
    #[error("通道 {channel_id} 采样槽数量 {count} 超出上限 {max}")]
    SlotLimitExceeded {
        channel_id: u32,
        count: usize,
        max: usize,
    },
    #[error("未找到通道 {channel_id} 的采样槽 {slot_index}")]
    SlotNotFound { channel_id: u32, slot_index: u8 },
    #[error("通道 {channel_id} 采样槽 {slot_index} 的力度层数量 {count} 超出上限 {max}")]
    VelocityLayerLimitExceeded {
        channel_id: u32,
        slot_index: u8,
        count: usize,
        max: usize,
    },
    #[error(
        "通道 {channel_id} 采样槽 {slot_index} 力度层 {layer_index} 的 RR 变体数 {count} 超出上限 {max}"
    )]
    RoundRobinLimitExceeded {
        channel_id: u32,
        slot_index: u8,
        layer_index: usize,
        count: usize,
        max: usize,
    },
    #[error(
        "通道 {channel_id} 采样槽 {slot_index} 力度层 {layer_index} 力度边界非法: {min_velocity}..={max_velocity}"
    )]
    InvalidVelocityBounds {
        channel_id: u32,
        slot_index: u8,
        layer_index: usize,
        min_velocity: u8,
        max_velocity: u8,
    },
    #[error(
        "通道 {channel_id} 采样槽 {slot_index} 力度层存在重叠: 前层上限 {prev_max} >= 后层下限 {next_min}"
    )]
    OverlappingVelocityLayers {
        channel_id: u32,
        slot_index: u8,
        prev_max: u8,
        next_min: u8,
    },
    #[error(
        "通道 {channel_id} 采样槽 {slot_index} 力度层存在空洞: 期望起始 {expected_start}，实际起始 {actual_start}"
    )]
    VelocityLayerGap {
        channel_id: u32,
        slot_index: u8,
        expected_start: u8,
        actual_start: u8,
    },
    #[error("通道 {channel_id} 串音侧链不能引用自身")]
    InvalidSidechainSelfReference { channel_id: u32 },
    #[error("鼓组触发模型序列化失败: {reason}")]
    SerializationFailed { reason: String },
    #[error("鼓组触发模型反序列化失败: {reason}")]
    DeserializationFailed { reason: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DrumTriggerCommand {
    AddChannel {
        channel: Box<DrumTriggerChannel>,
    },
    RemoveChannel {
        channel_id: u32,
    },
    SetChannelEnabled {
        channel_id: u32,
        enabled: bool,
    },
    UpsertSlot {
        channel_id: u32,
        slot: Box<TriggerSampleSlot>,
    },
    RemoveSlot {
        channel_id: u32,
        slot_index: u8,
    },
    SetSlotMute {
        channel_id: u32,
        slot_index: u8,
        mute: bool,
    },
    SetSlotSolo {
        channel_id: u32,
        slot_index: u8,
        solo: bool,
    },
    SetSlotPolarity {
        channel_id: u32,
        slot_index: u8,
        polarity_inverted: bool,
    },
    SetSlotGainDbMilli {
        channel_id: u32,
        slot_index: u8,
        gain_db_milli: i32,
    },
    SetSlotPanMilli {
        channel_id: u32,
        slot_index: u8,
        pan_milli: i16,
    },
    SetSlotFineDelay {
        channel_id: u32,
        slot_index: u8,
        fine_delay_samples: f32,
    },
    SetSlotRoundRobinMode {
        channel_id: u32,
        slot_index: u8,
        rr_mode: RoundRobinMode,
    },
    SetSlotVelocityLayers {
        channel_id: u32,
        slot_index: u8,
        velocity_layers: Vec<VelocityLayerSlot>,
    },
    UpdateBleedConfig {
        channel_id: u32,
        bleed_config: Box<SuppressedBleedConfig>,
    },
    UpdatePhaseConfig {
        channel_id: u32,
        phase_config: PhaseAlignConfig,
    },
    SetRetriggerGuard {
        channel_id: u32,
        retrigger_holdoff_ms: f32,
        retrigger_mask_slope_db_per_ms: f32,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DrumTriggerUndoPatch {
    pub before: DrumTriggerStudioState,
    pub after: DrumTriggerStudioState,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DrumTriggerHistory {
    undo_stack: Vec<DrumTriggerUndoPatch>,
    redo_stack: Vec<DrumTriggerUndoPatch>,
}

impl DrumTriggerHistory {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, patch: DrumTriggerUndoPatch) {
        self.undo_stack.push(patch);
        self.redo_stack.clear();
    }

    pub fn undo(&mut self, state: &mut DrumTriggerStudioState) -> Result<bool, DrumTriggerError> {
        let Some(patch) = self.undo_stack.pop() else {
            return Ok(false);
        };
        undo_drum_trigger_patch(state, &patch)?;
        self.redo_stack.push(patch);
        Ok(true)
    }

    pub fn redo(&mut self, state: &mut DrumTriggerStudioState) -> Result<bool, DrumTriggerError> {
        let Some(patch) = self.redo_stack.pop() else {
            return Ok(false);
        };
        redo_drum_trigger_patch(state, &patch)?;
        self.undo_stack.push(patch);
        Ok(true)
    }

    pub fn undo_len(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_len(&self) -> usize {
        self.redo_stack.len()
    }
}

pub fn apply_drum_trigger_command(
    state: &mut DrumTriggerStudioState,
    command: DrumTriggerCommand,
) -> Result<DrumTriggerUndoPatch, DrumTriggerError> {
    let before = canonicalize_state(state);
    let mut candidate = before.clone();

    match command {
        DrumTriggerCommand::AddChannel { channel } => {
            let channel_id = channel.channel_id;
            if candidate.channels.contains_key(&channel_id) {
                return Err(DrumTriggerError::ChannelAlreadyExists { channel_id });
            }
            candidate.channels.insert(channel_id, *channel);
        }
        DrumTriggerCommand::RemoveChannel { channel_id } => {
            if candidate.channels.remove(&channel_id).is_none() {
                return Err(DrumTriggerError::ChannelNotFound { channel_id });
            }
        }
        DrumTriggerCommand::SetChannelEnabled {
            channel_id,
            enabled,
        } => {
            let channel = get_channel_mut(&mut candidate, channel_id)?;
            channel.enabled = enabled;
        }
        DrumTriggerCommand::UpsertSlot { channel_id, slot } => {
            let channel = get_channel_mut(&mut candidate, channel_id)?;
            let target_index = slot.slot_index;
            if let Some(existing) = channel
                .slots
                .iter_mut()
                .find(|entry| entry.slot_index == target_index)
            {
                *existing = *slot;
            } else {
                channel.slots.push(*slot);
            }
        }
        DrumTriggerCommand::RemoveSlot {
            channel_id,
            slot_index,
        } => {
            let channel = get_channel_mut(&mut candidate, channel_id)?;
            let Some(pos) = channel
                .slots
                .iter()
                .position(|entry| entry.slot_index == slot_index)
            else {
                return Err(DrumTriggerError::SlotNotFound {
                    channel_id,
                    slot_index,
                });
            };
            channel.slots.remove(pos);
        }
        DrumTriggerCommand::SetSlotMute {
            channel_id,
            slot_index,
            mute,
        } => {
            get_slot_mut(&mut candidate, channel_id, slot_index)?.mute = mute;
        }
        DrumTriggerCommand::SetSlotSolo {
            channel_id,
            slot_index,
            solo,
        } => {
            get_slot_mut(&mut candidate, channel_id, slot_index)?.solo = solo;
        }
        DrumTriggerCommand::SetSlotPolarity {
            channel_id,
            slot_index,
            polarity_inverted,
        } => {
            get_slot_mut(&mut candidate, channel_id, slot_index)?.polarity_inverted =
                polarity_inverted;
        }
        DrumTriggerCommand::SetSlotGainDbMilli {
            channel_id,
            slot_index,
            gain_db_milli,
        } => {
            get_slot_mut(&mut candidate, channel_id, slot_index)?.gain_db_milli = gain_db_milli;
        }
        DrumTriggerCommand::SetSlotPanMilli {
            channel_id,
            slot_index,
            pan_milli,
        } => {
            get_slot_mut(&mut candidate, channel_id, slot_index)?.pan_milli = pan_milli;
        }
        DrumTriggerCommand::SetSlotFineDelay {
            channel_id,
            slot_index,
            fine_delay_samples,
        } => {
            get_slot_mut(&mut candidate, channel_id, slot_index)?.fine_delay_samples =
                fine_delay_samples;
        }
        DrumTriggerCommand::SetSlotRoundRobinMode {
            channel_id,
            slot_index,
            rr_mode,
        } => {
            get_slot_mut(&mut candidate, channel_id, slot_index)?.rr_mode = rr_mode;
        }
        DrumTriggerCommand::SetSlotVelocityLayers {
            channel_id,
            slot_index,
            velocity_layers,
        } => {
            get_slot_mut(&mut candidate, channel_id, slot_index)?.velocity_layers = velocity_layers;
        }
        DrumTriggerCommand::UpdateBleedConfig {
            channel_id,
            bleed_config,
        } => {
            get_channel_mut(&mut candidate, channel_id)?.bleed_config = *bleed_config;
        }
        DrumTriggerCommand::UpdatePhaseConfig {
            channel_id,
            phase_config,
        } => {
            get_channel_mut(&mut candidate, channel_id)?.phase_config = phase_config;
        }
        DrumTriggerCommand::SetRetriggerGuard {
            channel_id,
            retrigger_holdoff_ms,
            retrigger_mask_slope_db_per_ms,
        } => {
            let channel = get_channel_mut(&mut candidate, channel_id)?;
            channel.retrigger_holdoff_ms = retrigger_holdoff_ms;
            channel.retrigger_mask_slope_db_per_ms = retrigger_mask_slope_db_per_ms;
        }
    }

    let after = canonicalize_state(&candidate);
    validate_state(&after)?;
    *state = after.clone();
    Ok(DrumTriggerUndoPatch { before, after })
}

pub fn undo_drum_trigger_patch(
    state: &mut DrumTriggerStudioState,
    patch: &DrumTriggerUndoPatch,
) -> Result<(), DrumTriggerError> {
    let canonical = canonicalize_state(&patch.before);
    validate_state(&canonical)?;
    *state = canonical;
    Ok(())
}

pub fn redo_drum_trigger_patch(
    state: &mut DrumTriggerStudioState,
    patch: &DrumTriggerUndoPatch,
) -> Result<(), DrumTriggerError> {
    let canonical = canonicalize_state(&patch.after);
    validate_state(&canonical)?;
    *state = canonical;
    Ok(())
}

fn get_channel_mut(
    state: &mut DrumTriggerStudioState,
    channel_id: u32,
) -> Result<&mut DrumTriggerChannel, DrumTriggerError> {
    state
        .channels
        .get_mut(&channel_id)
        .ok_or(DrumTriggerError::ChannelNotFound { channel_id })
}

fn get_slot_mut(
    state: &mut DrumTriggerStudioState,
    channel_id: u32,
    slot_index: u8,
) -> Result<&mut TriggerSampleSlot, DrumTriggerError> {
    let channel = get_channel_mut(state, channel_id)?;
    channel
        .slots
        .iter_mut()
        .find(|entry| entry.slot_index == slot_index)
        .ok_or(DrumTriggerError::SlotNotFound {
            channel_id,
            slot_index,
        })
}
