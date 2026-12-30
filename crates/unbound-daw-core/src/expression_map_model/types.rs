use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::error::ExpressionMapError;

pub const MAX_MUTUAL_EXCLUSION_GROUPS: usize = 8;
pub const MAX_TRIGGERS_PER_SLOT: usize = 8;
pub const MAX_MIDI_VALUE: u8 = 127;
pub const MAX_MIDI_CHANNEL: u8 = 15;
pub const MAX_COLOR_ROLE_INDEX: u8 = 7;
pub const MIN_CC1_GAMMA: f64 = 0.25;
pub const MAX_CC1_GAMMA: f64 = 4.0;
pub const MAX_LOOKAHEAD_MS: f64 = 2_000.0;
pub const MAX_LOOKAHEAD_SAMPLES: u32 = 192_000;
pub const MAX_LOOKAHEAD_TICKS: u32 = 3_840;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArticulationMode {
    Attribute,
    Direction,
}

impl ArticulationMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Attribute => "attribute",
            Self::Direction => "direction",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ArticulationGroupId(pub u8);

impl ArticulationGroupId {
    pub fn new(raw: u8) -> Result<Self, ExpressionMapError> {
        if usize::from(raw) >= MAX_MUTUAL_EXCLUSION_GROUPS {
            return Err(ExpressionMapError::GroupIdOutOfRange {
                group_id: raw,
                max_exclusive: MAX_MUTUAL_EXCLUSION_GROUPS,
            });
        }
        Ok(Self(raw))
    }

    pub const fn get(self) -> u8 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArticulationGroupModePolicy {
    AllowBoth,
    DirectionOnly,
    AttributeOnly,
}

impl ArticulationGroupModePolicy {
    pub const fn allows(self, mode: ArticulationMode) -> bool {
        matches!(
            (self, mode),
            (Self::AllowBoth, _)
                | (Self::DirectionOnly, ArticulationMode::Direction)
                | (Self::AttributeOnly, ArticulationMode::Attribute)
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArticulationGroup {
    pub id: ArticulationGroupId,
    pub name: String,
    pub mode_policy: ArticulationGroupModePolicy,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_slot_id: Option<u32>,
    pub color_role_index: u8,
}

impl ArticulationGroup {
    pub fn validate(&self) -> Result<(), ExpressionMapError> {
        if usize::from(self.id.get()) >= MAX_MUTUAL_EXCLUSION_GROUPS {
            return Err(ExpressionMapError::GroupIdOutOfRange {
                group_id: self.id.get(),
                max_exclusive: MAX_MUTUAL_EXCLUSION_GROUPS,
            });
        }
        if self.name.trim().is_empty() {
            return Err(ExpressionMapError::EmptyGroupName {
                group_id: self.id.get(),
            });
        }
        if self.color_role_index > MAX_COLOR_ROLE_INDEX {
            return Err(ExpressionMapError::ValueOutOfRange {
                field: "group.color_role_index",
                value: f64::from(self.color_role_index),
                min: 0.0,
                max: f64::from(MAX_COLOR_ROLE_INDEX),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TriggerAction {
    KeyswitchNote {
        pitch: u8,
        velocity: u8,
        latch: bool,
    },
    ControlChange {
        controller: u8,
        value: u8,
    },
    ProgramChange {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bank_msb: Option<u8>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bank_lsb: Option<u8>,
        program: u8,
    },
    MidiChannelRoute {
        channel: u8,
    },
}

impl TriggerAction {
    pub fn validate(&self) -> Result<(), ExpressionMapError> {
        match *self {
            Self::KeyswitchNote {
                pitch, velocity, ..
            } => {
                validate_midi_value("trigger.keyswitch_pitch", pitch)?;
                validate_midi_value("trigger.keyswitch_velocity", velocity)?;
            }
            Self::ControlChange { controller, value } => {
                validate_midi_value("trigger.cc_controller", controller)?;
                validate_midi_value("trigger.cc_value", value)?;
            }
            Self::ProgramChange {
                bank_msb,
                bank_lsb,
                program,
            } => {
                if let Some(msb) = bank_msb {
                    validate_midi_value("trigger.bank_msb", msb)?;
                }
                if let Some(lsb) = bank_lsb {
                    validate_midi_value("trigger.bank_lsb", lsb)?;
                }
                validate_midi_value("trigger.program", program)?;
            }
            Self::MidiChannelRoute { channel } => {
                if channel > MAX_MIDI_CHANNEL {
                    return Err(ExpressionMapError::InvalidMidiChannel {
                        channel,
                        max: MAX_MIDI_CHANNEL,
                    });
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "unit", content = "value", rename_all = "snake_case")]
pub enum LookaheadUnit {
    Milliseconds(f64),
    Samples(u32),
    Ticks(u32),
}

impl LookaheadUnit {
    pub fn validate(&self, field: &'static str) -> Result<(), ExpressionMapError> {
        match *self {
            Self::Milliseconds(ms) => {
                if !ms.is_finite() {
                    return Err(ExpressionMapError::NonFiniteValue { field });
                }
                if ms < 0.0 {
                    return Err(ExpressionMapError::NegativeValue { field, value: ms });
                }
                if ms > MAX_LOOKAHEAD_MS {
                    return Err(ExpressionMapError::ValueOutOfRange {
                        field,
                        value: ms,
                        min: 0.0,
                        max: MAX_LOOKAHEAD_MS,
                    });
                }
            }
            Self::Samples(samples) => {
                if samples > MAX_LOOKAHEAD_SAMPLES {
                    return Err(ExpressionMapError::ValueOutOfRange {
                        field,
                        value: f64::from(samples),
                        min: 0.0,
                        max: f64::from(MAX_LOOKAHEAD_SAMPLES),
                    });
                }
            }
            Self::Ticks(ticks) => {
                if ticks > MAX_LOOKAHEAD_TICKS {
                    return Err(ExpressionMapError::ValueOutOfRange {
                        field,
                        value: f64::from(ticks),
                        min: 0.0,
                        max: f64::from(MAX_LOOKAHEAD_TICKS),
                    });
                }
            }
        }
        Ok(())
    }

    pub fn to_ms(self, sample_rate_hz: f64, bpm: f64, ppq: u32) -> Result<f64, ExpressionMapError> {
        match self {
            Self::Milliseconds(ms) => {
                self.validate("lookahead.ms")?;
                Ok(ms)
            }
            Self::Samples(samples) => {
                if !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
                    return Err(ExpressionMapError::ValueOutOfRange {
                        field: "sample_rate_hz",
                        value: sample_rate_hz,
                        min: 1.0,
                        max: 384_000.0,
                    });
                }
                Ok(f64::from(samples) * 1_000.0 / sample_rate_hz)
            }
            Self::Ticks(ticks) => {
                if !bpm.is_finite() || bpm <= 0.0 {
                    return Err(ExpressionMapError::ValueOutOfRange {
                        field: "bpm",
                        value: bpm,
                        min: 1.0,
                        max: 999.0,
                    });
                }
                if ppq == 0 {
                    return Err(ExpressionMapError::ValueOutOfRange {
                        field: "ppq",
                        value: 0.0,
                        min: 1.0,
                        max: 96_000.0,
                    });
                }
                let ms_per_tick = 60_000.0 / (bpm * f64::from(ppq));
                Ok(f64::from(ticks) * ms_per_tick)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LookaheadClampPolicy {
    ClampToFloor,
    DropPreDelayPreserveKeyswitch,
    RejectOnOverflow,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LookaheadCompensationSpec {
    pub note_pre_delay: LookaheadUnit,
    pub keyswitch_lead: LookaheadUnit,
    pub clamp_policy: LookaheadClampPolicy,
}

impl Default for LookaheadCompensationSpec {
    fn default() -> Self {
        Self {
            note_pre_delay: LookaheadUnit::Milliseconds(0.0),
            keyswitch_lead: LookaheadUnit::Milliseconds(2.0),
            clamp_policy: LookaheadClampPolicy::ClampToFloor,
        }
    }
}

impl LookaheadCompensationSpec {
    pub fn validate(&self) -> Result<(), ExpressionMapError> {
        self.note_pre_delay.validate("lookahead.note_pre_delay")?;
        self.keyswitch_lead.validate("lookahead.keyswitch_lead")?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DynamicCrossfadeRule {
    pub enable_velocity_to_cc1: bool,
    pub enable_velocity_to_cc11: bool,
    pub cc1_gamma: f64,
    pub cc11_floor: u8,
    pub cc11_ceil: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cc21_vibrato_default: Option<u8>,
}

impl Default for DynamicCrossfadeRule {
    fn default() -> Self {
        Self {
            enable_velocity_to_cc1: false,
            enable_velocity_to_cc11: false,
            cc1_gamma: 1.0,
            cc11_floor: 24,
            cc11_ceil: 127,
            cc21_vibrato_default: None,
        }
    }
}

impl DynamicCrossfadeRule {
    pub fn validate(&self) -> Result<(), ExpressionMapError> {
        if !self.cc1_gamma.is_finite() {
            return Err(ExpressionMapError::NonFiniteValue {
                field: "dynamic_rule.cc1_gamma",
            });
        }
        if self.cc1_gamma < MIN_CC1_GAMMA || self.cc1_gamma > MAX_CC1_GAMMA {
            return Err(ExpressionMapError::ValueOutOfRange {
                field: "dynamic_rule.cc1_gamma",
                value: self.cc1_gamma,
                min: MIN_CC1_GAMMA,
                max: MAX_CC1_GAMMA,
            });
        }
        validate_midi_value("dynamic_rule.cc11_floor", self.cc11_floor)?;
        validate_midi_value("dynamic_rule.cc11_ceil", self.cc11_ceil)?;
        if self.cc11_floor > self.cc11_ceil {
            return Err(ExpressionMapError::InvalidCc11Range {
                floor: self.cc11_floor,
                ceil: self.cc11_ceil,
            });
        }
        if let Some(cc21) = self.cc21_vibrato_default {
            validate_midi_value("dynamic_rule.cc21_vibrato_default", cc21)?;
        }
        Ok(())
    }

    pub fn map_velocity_to_cc1(&self, velocity: u8) -> Option<u8> {
        if !self.enable_velocity_to_cc1 {
            return None;
        }
        let clamped_vel = velocity.min(MAX_MIDI_VALUE);
        let norm = f64::from(clamped_vel) / f64::from(MAX_MIDI_VALUE);
        let curved = norm.powf(self.cc1_gamma).clamp(0.0, 1.0);
        let scaled = (curved * f64::from(MAX_MIDI_VALUE)).round();
        Some(scaled.clamp(0.0, f64::from(MAX_MIDI_VALUE)) as u8)
    }

    pub fn map_velocity_to_cc11(&self, velocity: u8) -> Option<u8> {
        if !self.enable_velocity_to_cc11 {
            return None;
        }
        let clamped_vel = velocity.min(MAX_MIDI_VALUE);
        let norm = f64::from(clamped_vel) / f64::from(MAX_MIDI_VALUE);
        let floor = f64::from(self.cc11_floor);
        let ceil = f64::from(self.cc11_ceil);
        let scaled = (floor + (ceil - floor) * norm).round();
        Some(scaled.clamp(floor, ceil) as u8)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArticulationSlot {
    pub id: u32,
    pub name: String,
    pub short_label: String,
    pub score_symbol_key: String,
    pub group_id: ArticulationGroupId,
    pub mode: ArticulationMode,
    pub triggers: Vec<TriggerAction>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub release_triggers: Vec<TriggerAction>,
    pub lookahead: LookaheadCompensationSpec,
    pub dynamic_rule: DynamicCrossfadeRule,
    pub retrigger_on_same_slot: bool,
    pub legato_eligible: bool,
    pub priority: u16,
}

impl ArticulationSlot {
    pub fn validate(&self) -> Result<(), ExpressionMapError> {
        if self.name.trim().is_empty() {
            return Err(ExpressionMapError::EmptySlotName { slot_id: self.id });
        }
        if self.short_label.trim().is_empty() {
            return Err(ExpressionMapError::EmptySlotShortLabel { slot_id: self.id });
        }
        if usize::from(self.group_id.get()) >= MAX_MUTUAL_EXCLUSION_GROUPS {
            return Err(ExpressionMapError::GroupIdOutOfRange {
                group_id: self.group_id.get(),
                max_exclusive: MAX_MUTUAL_EXCLUSION_GROUPS,
            });
        }
        if self.triggers.len() > MAX_TRIGGERS_PER_SLOT {
            return Err(ExpressionMapError::TooManyTriggers {
                slot_id: self.id,
                kind: "triggers",
                count: self.triggers.len(),
                max: MAX_TRIGGERS_PER_SLOT,
            });
        }
        if self.release_triggers.len() > MAX_TRIGGERS_PER_SLOT {
            return Err(ExpressionMapError::TooManyTriggers {
                slot_id: self.id,
                kind: "release_triggers",
                count: self.release_triggers.len(),
                max: MAX_TRIGGERS_PER_SLOT,
            });
        }
        for trigger in &self.triggers {
            trigger.validate()?;
        }
        for trigger in &self.release_triggers {
            trigger.validate()?;
        }
        self.lookahead.validate()?;
        self.dynamic_rule.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OrchestralSectionPreset {
    StringsSoloAndEnsemble,
    Woodwinds,
    Brass,
    PercussionAndTimpani,
    ChoirAndHarp,
}

impl OrchestralSectionPreset {
    pub const ALL: [Self; 5] = [
        Self::StringsSoloAndEnsemble,
        Self::Woodwinds,
        Self::Brass,
        Self::PercussionAndTimpani,
        Self::ChoirAndHarp,
    ];

    pub const fn preset_id(self) -> &'static str {
        match self {
            Self::StringsSoloAndEnsemble => "builtin.strings.solo_and_ensemble.v1",
            Self::Woodwinds => "builtin.woodwinds.v1",
            Self::Brass => "builtin.brass.v1",
            Self::PercussionAndTimpani => "builtin.percussion.timpani.v1",
            Self::ChoirAndHarp => "builtin.choir.harp.v1",
        }
    }

    pub const fn display_name_zh(self) -> &'static str {
        match self {
            Self::StringsSoloAndEnsemble => "弦乐（独奏与合奏）",
            Self::Woodwinds => "木管组",
            Self::Brass => "铜管组",
            Self::PercussionAndTimpani => "打击乐与定音鼓",
            Self::ChoirAndHarp => "合唱与竖琴",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExpressionMapPreset {
    pub preset_id: String,
    pub name: String,
    pub section: OrchestralSectionPreset,
    pub description: String,
    pub groups: BTreeMap<ArticulationGroupId, ArticulationGroup>,
    pub slots: BTreeMap<u32, ArticulationSlot>,
}

impl ExpressionMapPreset {
    pub fn validate(&self) -> Result<(), ExpressionMapError> {
        if self.preset_id.trim().is_empty() {
            return Err(ExpressionMapError::EmptyPresetId);
        }
        if self.name.trim().is_empty() {
            return Err(ExpressionMapError::EmptyPresetName);
        }
        if self.groups.len() > MAX_MUTUAL_EXCLUSION_GROUPS {
            return Err(ExpressionMapError::GroupLimitExceeded {
                count: self.groups.len(),
                max: MAX_MUTUAL_EXCLUSION_GROUPS,
            });
        }
        for (&key, group) in &self.groups {
            if key != group.id {
                return Err(ExpressionMapError::GroupKeyMismatch {
                    key: key.get(),
                    field: group.id.get(),
                });
            }
            group.validate()?;
            if let Some(default_slot_id) = group.default_slot_id {
                let slot = self.slots.get(&default_slot_id).ok_or(
                    ExpressionMapError::UnknownDefaultSlot {
                        group_id: group.id.get(),
                        slot_id: default_slot_id,
                    },
                )?;
                if slot.group_id != group.id {
                    return Err(ExpressionMapError::DefaultSlotGroupMismatch {
                        group_id: group.id.get(),
                        slot_id: default_slot_id,
                        actual_group_id: slot.group_id.get(),
                    });
                }
            }
        }
        for (&key, slot) in &self.slots {
            if key != slot.id {
                return Err(ExpressionMapError::SlotKeyMismatch {
                    key,
                    field: slot.id,
                });
            }
            slot.validate()?;
            let group = self.groups.get(&slot.group_id).ok_or(
                ExpressionMapError::UnknownGroupReference {
                    slot_id: slot.id,
                    group_id: slot.group_id.get(),
                },
            )?;
            if !group.mode_policy.allows(slot.mode) {
                return Err(ExpressionMapError::SlotModeDisallowedByGroup {
                    slot_id: slot.id,
                    group_id: group.id.get(),
                    mode: slot.mode.as_str(),
                });
            }
        }
        Ok(())
    }

    pub fn slots_in_group(&self, group_id: ArticulationGroupId) -> Vec<&ArticulationSlot> {
        self.slots
            .values()
            .filter(|slot| slot.group_id == group_id)
            .collect()
    }

    pub fn resolve_effective_slot(
        &self,
        group_id: ArticulationGroupId,
        active_direction_slot_id: Option<u32>,
        attribute_candidates: &[u32],
    ) -> Option<u32> {
        let mut best_attr: Option<(u16, u32)> = None;
        for &slot_id in attribute_candidates {
            if let Some(slot) = self.slots.get(&slot_id)
                && slot.group_id == group_id
                && slot.mode == ArticulationMode::Attribute
            {
                let should_replace = match best_attr {
                    None => true,
                    Some((best_prio, best_id)) => {
                        slot.priority > best_prio
                            || (slot.priority == best_prio && slot.id < best_id)
                    }
                };
                if should_replace {
                    best_attr = Some((slot.priority, slot.id));
                }
            }
        }
        if let Some((_, winner_id)) = best_attr {
            return Some(winner_id);
        }
        if let Some(dir_id) = active_direction_slot_id
            && let Some(slot) = self.slots.get(&dir_id)
            && slot.group_id == group_id
            && slot.mode == ArticulationMode::Direction
        {
            return Some(slot.id);
        }
        self.groups.get(&group_id).and_then(|g| g.default_slot_id)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrackExpressionMapBinding {
    pub preset_id: String,
    pub enabled: bool,
    pub active_direction_slots: BTreeMap<ArticulationGroupId, u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub track_lookahead_override_ms: Option<f64>,
}

impl TrackExpressionMapBinding {
    pub fn validate_against(
        &self,
        track_id: u64,
        presets: &BTreeMap<String, ExpressionMapPreset>,
    ) -> Result<(), ExpressionMapError> {
        let preset = presets.get(&self.preset_id).ok_or_else(|| {
            ExpressionMapError::UnknownPresetReference {
                track_id,
                preset_id: self.preset_id.clone(),
            }
        })?;
        if let Some(override_ms) = self.track_lookahead_override_ms {
            LookaheadUnit::Milliseconds(override_ms)
                .validate("binding.track_lookahead_override_ms")?;
        }
        for (&group_id, &slot_id) in &self.active_direction_slots {
            let slot = preset
                .slots
                .get(&slot_id)
                .ok_or(ExpressionMapError::UnknownActiveDirectionSlot { track_id, slot_id })?;
            if slot.mode != ArticulationMode::Direction {
                return Err(ExpressionMapError::ActiveDirectionSlotWrongMode { track_id, slot_id });
            }
            if slot.group_id != group_id {
                return Err(ExpressionMapError::ActiveDirectionSlotGroupMismatch {
                    track_id,
                    group_id: group_id.get(),
                    slot_id,
                    actual_group_id: slot.group_id.get(),
                });
            }
        }
        Ok(())
    }
}

fn validate_midi_value(field: &'static str, value: u8) -> Result<(), ExpressionMapError> {
    if value > MAX_MIDI_VALUE {
        return Err(ExpressionMapError::InvalidMidiValue {
            field,
            value,
            max: MAX_MIDI_VALUE,
        });
    }
    Ok(())
}
