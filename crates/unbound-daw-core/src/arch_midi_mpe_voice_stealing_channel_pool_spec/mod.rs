use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIDI_CHANNEL_COUNT: u8 = 16;
const LOWER_MASTER_CHANNEL: u8 = 0;
const UPPER_MASTER_CHANNEL: u8 = 15;
const MAX_MEMBER_COUNT_SINGLE_ZONE: u8 = 15;
const MAX_COMBINED_MEMBER_COUNT: u8 = 14;
const MAX_MIDI_DATA_VALUE: u8 = 127;
const DEFAULT_TIMBRE_CC74: u8 = 64;
const MIN_PITCH_BEND: i16 = -8192;
const MAX_PITCH_BEND: i16 = 8191;
const MAX_MEMBER_BEND_SEMITONES: u8 = 96;
const MAX_MASTER_BEND_SEMITONES: u8 = 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MpeZoneKind {
    Lower,
    Upper,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelRole {
    Master(MpeZoneKind),
    Member(MpeZoneKind),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelAllocationPolicy {
    RoundRobin,
    LeastRecentlyReleased,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceStealingPolicy {
    Oldest,
    Quietest,
    ReleasingFirst,
    SameNoteRetrigger,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MpeZoneConfig {
    pub lower_member_count: u8,
    pub upper_member_count: u8,
    pub lower_pitch_bend_range_semitones: u8,
    pub upper_pitch_bend_range_semitones: u8,
    pub master_pitch_bend_range_semitones: u8,
}

impl MpeZoneConfig {
    pub fn single_lower(member_count: u8) -> Self {
        Self {
            lower_member_count: member_count,
            upper_member_count: 0,
            lower_pitch_bend_range_semitones: 48,
            upper_pitch_bend_range_semitones: 48,
            master_pitch_bend_range_semitones: 2,
        }
    }

    pub fn dual_zone(lower_member_count: u8, upper_member_count: u8) -> Self {
        Self {
            lower_member_count,
            upper_member_count,
            lower_pitch_bend_range_semitones: 48,
            upper_pitch_bend_range_semitones: 48,
            master_pitch_bend_range_semitones: 2,
        }
    }

    pub fn validate(&self) -> Result<(), MpePoolError> {
        if self.lower_member_count == 0 && self.upper_member_count == 0 {
            return Err(MpePoolError::NoActiveZone);
        }
        if self.lower_member_count > MAX_MEMBER_COUNT_SINGLE_ZONE {
            return Err(MpePoolError::MemberCountOutOfRange {
                zone: MpeZoneKind::Lower,
                requested: self.lower_member_count,
                maximum: MAX_MEMBER_COUNT_SINGLE_ZONE,
            });
        }
        if self.upper_member_count > MAX_MEMBER_COUNT_SINGLE_ZONE {
            return Err(MpePoolError::MemberCountOutOfRange {
                zone: MpeZoneKind::Upper,
                requested: self.upper_member_count,
                maximum: MAX_MEMBER_COUNT_SINGLE_ZONE,
            });
        }
        if self.lower_member_count > 0
            && self.upper_member_count > 0
            && u16::from(self.lower_member_count) + u16::from(self.upper_member_count)
                > u16::from(MAX_COMBINED_MEMBER_COUNT)
        {
            return Err(MpePoolError::ZoneChannelOverlap {
                lower_member_count: self.lower_member_count,
                upper_member_count: self.upper_member_count,
            });
        }
        if self.lower_member_count > 0
            && (self.lower_pitch_bend_range_semitones == 0
                || self.lower_pitch_bend_range_semitones > MAX_MEMBER_BEND_SEMITONES)
        {
            return Err(MpePoolError::InvalidPitchBendRange {
                semitones: self.lower_pitch_bend_range_semitones,
                maximum: MAX_MEMBER_BEND_SEMITONES,
            });
        }
        if self.upper_member_count > 0
            && (self.upper_pitch_bend_range_semitones == 0
                || self.upper_pitch_bend_range_semitones > MAX_MEMBER_BEND_SEMITONES)
        {
            return Err(MpePoolError::InvalidPitchBendRange {
                semitones: self.upper_pitch_bend_range_semitones,
                maximum: MAX_MEMBER_BEND_SEMITONES,
            });
        }
        if self.master_pitch_bend_range_semitones == 0
            || self.master_pitch_bend_range_semitones > MAX_MASTER_BEND_SEMITONES
        {
            return Err(MpePoolError::InvalidPitchBendRange {
                semitones: self.master_pitch_bend_range_semitones,
                maximum: MAX_MASTER_BEND_SEMITONES,
            });
        }
        Ok(())
    }

    pub fn is_zone_enabled(&self, zone: MpeZoneKind) -> bool {
        match zone {
            MpeZoneKind::Lower => self.lower_member_count > 0,
            MpeZoneKind::Upper => self.upper_member_count > 0,
        }
    }

    pub fn master_channel(&self, zone: MpeZoneKind) -> Option<u8> {
        if !self.is_zone_enabled(zone) {
            return None;
        }
        match zone {
            MpeZoneKind::Lower => Some(LOWER_MASTER_CHANNEL),
            MpeZoneKind::Upper => Some(UPPER_MASTER_CHANNEL),
        }
    }

    pub fn member_channels(&self, zone: MpeZoneKind) -> BTreeSet<u8> {
        let mut channels = BTreeSet::new();
        match zone {
            MpeZoneKind::Lower => {
                for offset in 1..=self.lower_member_count {
                    if offset < MIDI_CHANNEL_COUNT {
                        channels.insert(offset);
                    }
                }
            }
            MpeZoneKind::Upper => {
                if self.upper_member_count > 0
                    && self.upper_member_count <= MAX_MEMBER_COUNT_SINGLE_ZONE
                {
                    let start = UPPER_MASTER_CHANNEL - self.upper_member_count;
                    for channel in start..UPPER_MASTER_CHANNEL {
                        channels.insert(channel);
                    }
                }
            }
        }
        channels
    }

    pub fn resolve_channel_role(&self, channel: u8) -> Option<ChannelRole> {
        if channel >= MIDI_CHANNEL_COUNT {
            return None;
        }
        if self.master_channel(MpeZoneKind::Lower) == Some(channel) {
            return Some(ChannelRole::Master(MpeZoneKind::Lower));
        }
        if self.master_channel(MpeZoneKind::Upper) == Some(channel) {
            return Some(ChannelRole::Master(MpeZoneKind::Upper));
        }
        if self.member_channels(MpeZoneKind::Lower).contains(&channel) {
            return Some(ChannelRole::Member(MpeZoneKind::Lower));
        }
        if self.member_channels(MpeZoneKind::Upper).contains(&channel) {
            return Some(ChannelRole::Member(MpeZoneKind::Upper));
        }
        None
    }

    fn member_bend_range(&self, zone: MpeZoneKind) -> u8 {
        match zone {
            MpeZoneKind::Lower => self.lower_pitch_bend_range_semitones,
            MpeZoneKind::Upper => self.upper_pitch_bend_range_semitones,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MpePoolPolicy {
    pub allocation: ChannelAllocationPolicy,
    pub stealing: VoiceStealingPolicy,
    pub auto_reclaim_on_sustain_up: bool,
}

impl MpePoolPolicy {
    pub fn new(
        allocation: ChannelAllocationPolicy,
        stealing: VoiceStealingPolicy,
        auto_reclaim_on_sustain_up: bool,
    ) -> Self {
        Self {
            allocation,
            stealing,
            auto_reclaim_on_sustain_up,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExpressionState {
    pub pitch_bend: i16,
    pub timbre_cc74: u8,
    pub channel_pressure: u8,
}

impl ExpressionState {
    pub fn neutral() -> Self {
        Self {
            pitch_bend: 0,
            timbre_cc74: DEFAULT_TIMBRE_CC74,
            channel_pressure: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MasterExpressionState {
    pub expression: ExpressionState,
    pub sustain_pedal: bool,
}

impl MasterExpressionState {
    fn neutral() -> Self {
        Self {
            expression: ExpressionState::neutral(),
            sustain_pedal: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EffectiveExpression {
    pub channel: u8,
    pub zone: MpeZoneKind,
    pub combined_pitch_offset_semitones: f64,
    pub member_pitch_bend: i16,
    pub master_pitch_bend: i16,
    pub member_timbre_cc74: u8,
    pub master_timbre_cc74: u8,
    pub member_pressure: u8,
    pub master_pressure: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceStage {
    Idle {
        last_released_tick: u64,
    },
    Active {
        voice_id: u64,
        note: u8,
        velocity: u8,
        current_level: u8,
        allocated_tick: u64,
    },
    Sustained {
        voice_id: u64,
        note: u8,
        velocity: u8,
        current_level: u8,
        allocated_tick: u64,
        sustained_tick: u64,
    },
    Releasing {
        voice_id: u64,
        note: u8,
        velocity: u8,
        current_level: u8,
        allocated_tick: u64,
        released_tick: u64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelSlot {
    pub channel: u8,
    pub zone: MpeZoneKind,
    pub stage: VoiceStage,
    pub expression: ExpressionState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StolenVoiceInfo {
    pub previous_voice_id: u64,
    pub previous_note: u8,
    pub previous_stage_label: String,
    pub policy_used: VoiceStealingPolicy,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AllocationOutcome {
    pub voice_id: u64,
    pub zone: MpeZoneKind,
    pub channel: u8,
    pub note: u8,
    pub velocity: u8,
    pub stolen: Option<StolenVoiceInfo>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceTransition {
    pub voice_id: u64,
    pub zone: MpeZoneKind,
    pub channel: u8,
    pub note: u8,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZoneDiagnostics {
    pub zone: MpeZoneKind,
    pub total_member_channels: usize,
    pub idle_count: usize,
    pub active_count: usize,
    pub sustained_count: usize,
    pub releasing_count: usize,
    pub sustain_pedal_pressed: bool,
    pub total_steals: u64,
    pub summary: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MpePoolError {
    NoActiveZone,
    MemberCountOutOfRange {
        zone: MpeZoneKind,
        requested: u8,
        maximum: u8,
    },
    ZoneChannelOverlap {
        lower_member_count: u8,
        upper_member_count: u8,
    },
    InvalidPitchBendRange {
        semitones: u8,
        maximum: u8,
    },
    ZoneDisabled(MpeZoneKind),
    InvalidMidiValue {
        field: &'static str,
        value: i32,
        min: i32,
        max: i32,
    },
    NotAMemberChannel(u8),
    ChannelNotReleasing(u8),
    NoMatchingNote {
        zone: MpeZoneKind,
        note: u8,
    },
}

impl fmt::Display for MpePoolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoActiveZone => {
                write!(f, "配置无效：必须至少启用下分区或上分区中的一个成员通道区")
            }
            Self::MemberCountOutOfRange {
                zone,
                requested,
                maximum,
            } => write!(
                f,
                "{}成员通道数超界：请求 {}，允许上限 {}",
                zone_cn(*zone),
                requested,
                maximum
            ),
            Self::ZoneChannelOverlap {
                lower_member_count,
                upper_member_count,
            } => write!(
                f,
                "上下分区通道重叠：下分区成员数 {} 与上分区成员数 {} 之和超过双分区上限 14",
                lower_member_count, upper_member_count
            ),
            Self::InvalidPitchBendRange { semitones, maximum } => write!(
                f,
                "弯音范围无效：请求 {} 半音，允许区间为 1..={}",
                semitones, maximum
            ),
            Self::ZoneDisabled(zone) => write!(f, "{}未启用，无法执行该操作", zone_cn(*zone)),
            Self::InvalidMidiValue {
                field,
                value,
                min,
                max,
            } => write!(
                f,
                "参数 {} 数值 {} 超出合法范围 {}..={}",
                field, value, min, max
            ),
            Self::NotAMemberChannel(channel) => {
                write!(f, "通道 {} 不是已启用的成员通道", channel)
            }
            Self::ChannelNotReleasing(channel) => {
                write!(f, "通道 {} 当前未处于释音状态，无法执行尾音回收", channel)
            }
            Self::NoMatchingNote { zone, note } => {
                write!(f, "{}中未找到正在保持的音符 {}", zone_cn(*zone), note)
            }
        }
    }
}

impl std::error::Error for MpePoolError {}

fn zone_cn(zone: MpeZoneKind) -> &'static str {
    match zone {
        MpeZoneKind::Lower => "下分区",
        MpeZoneKind::Upper => "上分区",
    }
}

fn stage_cn(stage: VoiceStage) -> &'static str {
    match stage {
        VoiceStage::Idle { .. } => "空闲态",
        VoiceStage::Active { .. } => "按键保持态",
        VoiceStage::Sustained { .. } => "延音踏板保持态",
        VoiceStage::Releasing { .. } => "包络释音态",
    }
}

fn validate_midi_u8(field: &'static str, value: u8) -> Result<(), MpePoolError> {
    if value > MAX_MIDI_DATA_VALUE {
        return Err(MpePoolError::InvalidMidiValue {
            field,
            value: i32::from(value),
            min: 0,
            max: i32::from(MAX_MIDI_DATA_VALUE),
        });
    }
    Ok(())
}

fn validate_pitch_bend(value: i16) -> Result<(), MpePoolError> {
    if !(MIN_PITCH_BEND..=MAX_PITCH_BEND).contains(&value) {
        return Err(MpePoolError::InvalidMidiValue {
            field: "弯音值",
            value: i32::from(value),
            min: i32::from(MIN_PITCH_BEND),
            max: i32::from(MAX_PITCH_BEND),
        });
    }
    Ok(())
}

fn normalized_bend_semitones(bend: i16, range_semitones: u8) -> f64 {
    let scale = if bend >= 0 {
        f64::from(MAX_PITCH_BEND)
    } else {
        f64::from(MIN_PITCH_BEND).abs()
    };
    (f64::from(bend) / scale) * f64::from(range_semitones)
}

#[derive(Debug, Clone)]
pub struct MpeChannelPool {
    config: MpeZoneConfig,
    policy: MpePoolPolicy,
    slots: BTreeMap<u8, ChannelSlot>,
    masters: BTreeMap<MpeZoneKind, MasterExpressionState>,
    round_robin_cursor: BTreeMap<MpeZoneKind, usize>,
    steal_counters: BTreeMap<MpeZoneKind, u64>,
    next_voice_id: u64,
}

impl MpeChannelPool {
    pub fn new(config: MpeZoneConfig, policy: MpePoolPolicy) -> Result<Self, MpePoolError> {
        config.validate()?;
        let mut slots = BTreeMap::new();
        let mut masters = BTreeMap::new();
        let mut round_robin_cursor = BTreeMap::new();
        let mut steal_counters = BTreeMap::new();

        for zone in [MpeZoneKind::Lower, MpeZoneKind::Upper] {
            if config.is_zone_enabled(zone) {
                masters.insert(zone, MasterExpressionState::neutral());
                round_robin_cursor.insert(zone, 0);
                steal_counters.insert(zone, 0);
                for channel in config.member_channels(zone) {
                    slots.insert(
                        channel,
                        ChannelSlot {
                            channel,
                            zone,
                            stage: VoiceStage::Idle {
                                last_released_tick: 0,
                            },
                            expression: ExpressionState::neutral(),
                        },
                    );
                }
            }
        }

        Ok(Self {
            config,
            policy,
            slots,
            masters,
            round_robin_cursor,
            steal_counters,
            next_voice_id: 1,
        })
    }

    pub fn config(&self) -> &MpeZoneConfig {
        &self.config
    }

    pub fn policy(&self) -> MpePoolPolicy {
        self.policy
    }

    pub fn channel_slot(&self, channel: u8) -> Option<&ChannelSlot> {
        self.slots.get(&channel)
    }

    pub fn note_on(
        &mut self,
        zone: MpeZoneKind,
        note: u8,
        velocity: u8,
        tick: u64,
    ) -> Result<AllocationOutcome, MpePoolError> {
        self.ensure_zone_enabled(zone)?;
        validate_midi_u8("音符号", note)?;
        if velocity == 0 || velocity > MAX_MIDI_DATA_VALUE {
            return Err(MpePoolError::InvalidMidiValue {
                field: "触发力度",
                value: i32::from(velocity),
                min: 1,
                max: i32::from(MAX_MIDI_DATA_VALUE),
            });
        }

        let ordered_channels: Vec<u8> = self.config.member_channels(zone).into_iter().collect();
        let (target_channel, stolen) =
            if let Some(idle_ch) = self.select_idle_channel(zone, &ordered_channels) {
                (idle_ch, None)
            } else {
                let (victim_ch, stolen_info) =
                    self.select_steal_victim(zone, note, &ordered_channels)?;
                if let Some(counter) = self.steal_counters.get_mut(&zone) {
                    *counter += 1;
                }
                (victim_ch, Some(stolen_info))
            };

        let voice_id = self.next_voice_id;
        self.next_voice_id += 1;

        if let Some(slot) = self.slots.get_mut(&target_channel) {
            slot.stage = VoiceStage::Active {
                voice_id,
                note,
                velocity,
                current_level: velocity,
                allocated_tick: tick,
            };
            slot.expression = ExpressionState::neutral();
        }

        if let Some(pos) = ordered_channels.iter().position(|ch| *ch == target_channel) {
            let next_pos = (pos + 1) % ordered_channels.len();
            self.round_robin_cursor.insert(zone, next_pos);
        }

        Ok(AllocationOutcome {
            voice_id,
            zone,
            channel: target_channel,
            note,
            velocity,
            stolen,
        })
    }

    pub fn note_off(
        &mut self,
        zone: MpeZoneKind,
        note: u8,
        tick: u64,
    ) -> Result<Vec<VoiceTransition>, MpePoolError> {
        self.ensure_zone_enabled(zone)?;
        validate_midi_u8("音符号", note)?;

        let sustain_pressed = match self.masters.get(&zone) {
            Some(state) => state.sustain_pedal,
            None => false,
        };

        let mut transitions = Vec::new();
        for slot in self.slots.values_mut() {
            if slot.zone != zone {
                continue;
            }
            if let VoiceStage::Active {
                voice_id,
                note: slot_note,
                velocity,
                current_level,
                allocated_tick,
            } = slot.stage
            {
                if slot_note == note {
                    if sustain_pressed {
                        slot.stage = VoiceStage::Sustained {
                            voice_id,
                            note: slot_note,
                            velocity,
                            current_level,
                            allocated_tick,
                            sustained_tick: tick,
                        };
                        transitions.push(VoiceTransition {
                            voice_id,
                            zone,
                            channel: slot.channel,
                            note: slot_note,
                            detail: format!(
                                "通道 {} 音符 {} 转入延音踏板保持态",
                                slot.channel, slot_note
                            ),
                        });
                    } else {
                        slot.stage = VoiceStage::Releasing {
                            voice_id,
                            note: slot_note,
                            velocity,
                            current_level,
                            allocated_tick,
                            released_tick: tick,
                        };
                        transitions.push(VoiceTransition {
                            voice_id,
                            zone,
                            channel: slot.channel,
                            note: slot_note,
                            detail: format!(
                                "通道 {} 音符 {} 转入包络释音态",
                                slot.channel, slot_note
                            ),
                        });
                    }
                }
            }
        }

        if transitions.is_empty() {
            return Err(MpePoolError::NoMatchingNote { zone, note });
        }

        Ok(transitions)
    }

    pub fn finish_release(
        &mut self,
        channel: u8,
        tick: u64,
    ) -> Result<VoiceTransition, MpePoolError> {
        let Some(slot) = self.slots.get_mut(&channel) else {
            return Err(MpePoolError::NotAMemberChannel(channel));
        };
        let VoiceStage::Releasing { voice_id, note, .. } = slot.stage else {
            return Err(MpePoolError::ChannelNotReleasing(channel));
        };
        let zone = slot.zone;
        slot.stage = VoiceStage::Idle {
            last_released_tick: tick,
        };
        slot.expression = ExpressionState::neutral();
        Ok(VoiceTransition {
            voice_id,
            zone,
            channel,
            note,
            detail: format!("通道 {} 音符 {} 完成释音并回收为空闲态", channel, note),
        })
    }

    pub fn set_sustain_pedal(
        &mut self,
        zone: MpeZoneKind,
        pressed: bool,
        tick: u64,
    ) -> Result<Vec<VoiceTransition>, MpePoolError> {
        self.ensure_zone_enabled(zone)?;
        if let Some(master) = self.masters.get_mut(&zone) {
            master.sustain_pedal = pressed;
        }
        if pressed {
            return Ok(Vec::new());
        }

        let auto_reclaim = self.policy.auto_reclaim_on_sustain_up;
        let mut transitions = Vec::new();
        for slot in self.slots.values_mut() {
            if slot.zone != zone {
                continue;
            }
            if let VoiceStage::Sustained {
                voice_id,
                note,
                velocity,
                current_level,
                allocated_tick,
                ..
            } = slot.stage
            {
                if auto_reclaim {
                    slot.stage = VoiceStage::Idle {
                        last_released_tick: tick,
                    };
                    slot.expression = ExpressionState::neutral();
                    transitions.push(VoiceTransition {
                        voice_id,
                        zone,
                        channel: slot.channel,
                        note,
                        detail: format!(
                            "延音踏板抬起，通道 {} 音符 {} 已直接回收为空闲态",
                            slot.channel, note
                        ),
                    });
                } else {
                    slot.stage = VoiceStage::Releasing {
                        voice_id,
                        note,
                        velocity,
                        current_level,
                        allocated_tick,
                        released_tick: tick,
                    };
                    transitions.push(VoiceTransition {
                        voice_id,
                        zone,
                        channel: slot.channel,
                        note,
                        detail: format!(
                            "延音踏板抬起，通道 {} 音符 {} 转入包络释音态",
                            slot.channel, note
                        ),
                    });
                }
            }
        }
        Ok(transitions)
    }

    pub fn update_member_pitch_bend(
        &mut self,
        channel: u8,
        pitch_bend: i16,
    ) -> Result<(), MpePoolError> {
        validate_pitch_bend(pitch_bend)?;
        let Some(slot) = self.slots.get_mut(&channel) else {
            return Err(MpePoolError::NotAMemberChannel(channel));
        };
        slot.expression.pitch_bend = pitch_bend;
        Ok(())
    }

    pub fn update_member_timbre(
        &mut self,
        channel: u8,
        timbre_cc74: u8,
    ) -> Result<(), MpePoolError> {
        validate_midi_u8("音色控制器", timbre_cc74)?;
        let Some(slot) = self.slots.get_mut(&channel) else {
            return Err(MpePoolError::NotAMemberChannel(channel));
        };
        slot.expression.timbre_cc74 = timbre_cc74;
        Ok(())
    }

    pub fn update_member_pressure(
        &mut self,
        channel: u8,
        pressure: u8,
    ) -> Result<(), MpePoolError> {
        validate_midi_u8("通道触后压力", pressure)?;
        let Some(slot) = self.slots.get_mut(&channel) else {
            return Err(MpePoolError::NotAMemberChannel(channel));
        };
        slot.expression.channel_pressure = pressure;
        Ok(())
    }

    pub fn update_master_pitch_bend(
        &mut self,
        zone: MpeZoneKind,
        pitch_bend: i16,
    ) -> Result<(), MpePoolError> {
        self.ensure_zone_enabled(zone)?;
        validate_pitch_bend(pitch_bend)?;
        if let Some(master) = self.masters.get_mut(&zone) {
            master.expression.pitch_bend = pitch_bend;
        }
        Ok(())
    }

    pub fn update_master_timbre(
        &mut self,
        zone: MpeZoneKind,
        timbre_cc74: u8,
    ) -> Result<(), MpePoolError> {
        self.ensure_zone_enabled(zone)?;
        validate_midi_u8("主控音色控制器", timbre_cc74)?;
        if let Some(master) = self.masters.get_mut(&zone) {
            master.expression.timbre_cc74 = timbre_cc74;
        }
        Ok(())
    }

    pub fn update_master_pressure(
        &mut self,
        zone: MpeZoneKind,
        pressure: u8,
    ) -> Result<(), MpePoolError> {
        self.ensure_zone_enabled(zone)?;
        validate_midi_u8("主控通道触后压力", pressure)?;
        if let Some(master) = self.masters.get_mut(&zone) {
            master.expression.channel_pressure = pressure;
        }
        Ok(())
    }

    pub fn update_voice_level(&mut self, channel: u8, level: u8) -> Result<(), MpePoolError> {
        validate_midi_u8("实时包络电平", level)?;
        let Some(slot) = self.slots.get_mut(&channel) else {
            return Err(MpePoolError::NotAMemberChannel(channel));
        };
        match &mut slot.stage {
            VoiceStage::Active { current_level, .. }
            | VoiceStage::Sustained { current_level, .. }
            | VoiceStage::Releasing { current_level, .. } => {
                *current_level = level;
            }
            VoiceStage::Idle { .. } => {}
        }
        Ok(())
    }

    pub fn effective_expression(&self, channel: u8) -> Result<EffectiveExpression, MpePoolError> {
        let Some(slot) = self.slots.get(&channel) else {
            return Err(MpePoolError::NotAMemberChannel(channel));
        };
        let master = match self.masters.get(&slot.zone) {
            Some(state) => *state,
            None => MasterExpressionState::neutral(),
        };
        let member_semitones = normalized_bend_semitones(
            slot.expression.pitch_bend,
            self.config.member_bend_range(slot.zone),
        );
        let master_semitones = normalized_bend_semitones(
            master.expression.pitch_bend,
            self.config.master_pitch_bend_range_semitones,
        );
        Ok(EffectiveExpression {
            channel,
            zone: slot.zone,
            combined_pitch_offset_semitones: member_semitones + master_semitones,
            member_pitch_bend: slot.expression.pitch_bend,
            master_pitch_bend: master.expression.pitch_bend,
            member_timbre_cc74: slot.expression.timbre_cc74,
            master_timbre_cc74: master.expression.timbre_cc74,
            member_pressure: slot.expression.channel_pressure,
            master_pressure: master.expression.channel_pressure,
        })
    }

    pub fn zone_diagnostics(&self, zone: MpeZoneKind) -> Result<ZoneDiagnostics, MpePoolError> {
        self.ensure_zone_enabled(zone)?;
        let mut total_member_channels = 0;
        let mut idle_count = 0;
        let mut active_count = 0;
        let mut sustained_count = 0;
        let mut releasing_count = 0;

        for slot in self.slots.values() {
            if slot.zone != zone {
                continue;
            }
            total_member_channels += 1;
            match slot.stage {
                VoiceStage::Idle { .. } => idle_count += 1,
                VoiceStage::Active { .. } => active_count += 1,
                VoiceStage::Sustained { .. } => sustained_count += 1,
                VoiceStage::Releasing { .. } => releasing_count += 1,
            }
        }

        let sustain_pedal_pressed = match self.masters.get(&zone) {
            Some(state) => state.sustain_pedal,
            None => false,
        };
        let total_steals = match self.steal_counters.get(&zone) {
            Some(count) => *count,
            None => 0,
        };

        let summary = format!(
            "{}通道池状态：总计 {}，空闲 {}，活跃 {}，延音 {}，释音 {}，累计抢占 {}",
            zone_cn(zone),
            total_member_channels,
            idle_count,
            active_count,
            sustained_count,
            releasing_count,
            total_steals
        );

        Ok(ZoneDiagnostics {
            zone,
            total_member_channels,
            idle_count,
            active_count,
            sustained_count,
            releasing_count,
            sustain_pedal_pressed,
            total_steals,
            summary,
        })
    }

    fn ensure_zone_enabled(&self, zone: MpeZoneKind) -> Result<(), MpePoolError> {
        if !self.config.is_zone_enabled(zone) {
            return Err(MpePoolError::ZoneDisabled(zone));
        }
        Ok(())
    }

    fn select_idle_channel(&self, zone: MpeZoneKind, ordered_channels: &[u8]) -> Option<u8> {
        match self.policy.allocation {
            ChannelAllocationPolicy::RoundRobin => {
                let len = ordered_channels.len();
                if len == 0 {
                    return None;
                }
                let cursor = match self.round_robin_cursor.get(&zone) {
                    Some(idx) => *idx,
                    None => 0,
                };
                let start = cursor % len;
                for offset in 0..len {
                    let ch = ordered_channels[(start + offset) % len];
                    if let Some(slot) = self.slots.get(&ch) {
                        if matches!(slot.stage, VoiceStage::Idle { .. }) {
                            return Some(ch);
                        }
                    }
                }
                None
            }
            ChannelAllocationPolicy::LeastRecentlyReleased => {
                let mut best: Option<(u64, u8)> = None;
                for &ch in ordered_channels {
                    if let Some(slot) = self.slots.get(&ch) {
                        if let VoiceStage::Idle { last_released_tick } = slot.stage {
                            let key = (last_released_tick, ch);
                            if let Some(current_best) = best {
                                if key < current_best {
                                    best = Some(key);
                                }
                            } else {
                                best = Some(key);
                            }
                        }
                    }
                }
                best.map(|(_, ch)| ch)
            }
        }
    }

    fn select_steal_victim(
        &self,
        zone: MpeZoneKind,
        incoming_note: u8,
        ordered_channels: &[u8],
    ) -> Result<(u8, StolenVoiceInfo), MpePoolError> {
        let mut best: Option<((u8, u8, u64, u8), u8, StolenVoiceInfo)> = None;

        for &ch in ordered_channels {
            let Some(slot) = self.slots.get(&ch) else {
                continue;
            };
            let Some((voice_id, note, rank_key)) =
                self.steal_rank_key(slot.stage, ch, incoming_note)
            else {
                continue;
            };
            let info = StolenVoiceInfo {
                previous_voice_id: voice_id,
                previous_note: note,
                previous_stage_label: String::from(stage_cn(slot.stage)),
                policy_used: self.policy.stealing,
            };
            if let Some((best_key, _, _)) = &best {
                if rank_key < *best_key {
                    best = Some((rank_key, ch, info));
                }
            } else {
                best = Some((rank_key, ch, info));
            }
        }

        if let Some((_, ch, info)) = best {
            Ok((ch, info))
        } else {
            Err(MpePoolError::ZoneDisabled(zone))
        }
    }

    fn steal_rank_key(
        &self,
        stage: VoiceStage,
        channel: u8,
        incoming_note: u8,
    ) -> Option<(u64, u8, (u8, u8, u64, u8))> {
        let (voice_id, note, current_level, allocated_tick, stage_tier, secondary_tick) =
            match stage {
                VoiceStage::Idle { .. } => return None,
                VoiceStage::Releasing {
                    voice_id,
                    note,
                    current_level,
                    allocated_tick,
                    released_tick,
                    ..
                } => (
                    voice_id,
                    note,
                    current_level,
                    allocated_tick,
                    0u8,
                    released_tick,
                ),
                VoiceStage::Sustained {
                    voice_id,
                    note,
                    current_level,
                    allocated_tick,
                    sustained_tick,
                    ..
                } => (
                    voice_id,
                    note,
                    current_level,
                    allocated_tick,
                    1u8,
                    sustained_tick,
                ),
                VoiceStage::Active {
                    voice_id,
                    note,
                    current_level,
                    allocated_tick,
                    ..
                } => (
                    voice_id,
                    note,
                    current_level,
                    allocated_tick,
                    2u8,
                    allocated_tick,
                ),
            };

        let key = match self.policy.stealing {
            VoiceStealingPolicy::Oldest => (0, 0, allocated_tick, channel),
            VoiceStealingPolicy::Quietest => (0, current_level, allocated_tick, channel),
            VoiceStealingPolicy::ReleasingFirst => {
                let level_key = if stage_tier < 2 { current_level } else { 0 };
                (stage_tier, level_key, secondary_tick, channel)
            }
            VoiceStealingPolicy::SameNoteRetrigger => {
                let note_group = if note == incoming_note {
                    stage_tier
                } else {
                    stage_tier + 3
                };
                let level_key = if stage_tier < 2 { current_level } else { 0 };
                (note_group, level_key, secondary_tick, channel)
            }
        };

        Some((voice_id, note, key))
    }
}

#[cfg(test)]
mod tests;
