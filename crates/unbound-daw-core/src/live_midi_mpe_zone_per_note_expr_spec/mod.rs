use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MIDI_CHANNEL_MIN: u8 = 1;
const MIDI_CHANNEL_MAX: u8 = 16;
const LOWER_MASTER_CHANNEL: u8 = 1;
const UPPER_MASTER_CHANNEL: u8 = 16;
const MAX_MEMBER_CHANNELS: u8 = 14;
const MAX_PITCH_BEND_RANGE_SEMITONES: u8 = 96;
const DEFAULT_MASTER_PITCH_BEND_SEMITONES: u8 = 2;
const DEFAULT_PER_NOTE_PITCH_BEND_SEMITONES: u8 = 48;
const MIDI_DATA_MAX_7BIT: u8 = 127;
const MIDI_PITCH_BEND_CENTER: u16 = 8192;
const MIDI_PITCH_BEND_MAX: u16 = 16383;
const MIDI_SLIDE_CENTER: u8 = 64;
const MCM_RPN_MSB: u8 = 0;
const MCM_RPN_LSB: u8 = 6;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x100000001b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MpeZoneKind {
    Lower,
    Upper,
}

impl MpeZoneKind {
    pub fn master_channel(self) -> u8 {
        match self {
            Self::Lower => LOWER_MASTER_CHANNEL,
            Self::Upper => UPPER_MASTER_CHANNEL,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Lower => "下区",
            Self::Upper => "上区",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelRole {
    Master(MpeZoneKind),
    Member(MpeZoneKind),
    Unassigned,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlidePolarity {
    Unipolar,
    BipolarCentered,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AllocationPolicy {
    RoundRobin,
    LeastRecentlyUsed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StealPolicy {
    StealOldestReleasingFallbackActive,
    ProtectReleaseThenStealActive,
    RejectIfProtected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoicePhase {
    Idle,
    Active,
    Releasing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AllocationReason {
    SamePitchReused,
    IdleAllocated,
    StoleExpiredRelease,
    StoleProtectedRelease,
    StoleActiveVoice,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MpeError {
    InvalidChannel {
        channel: u8,
    },
    UnassignedChannel {
        channel: u8,
    },
    InvalidMcmRpn {
        msb: u8,
        lsb: u8,
    },
    InvalidMcmMasterChannel {
        channel: u8,
    },
    McmMemberCountOutOfRange {
        zone: MpeZoneKind,
        member_count: u8,
    },
    InvalidZoneMasterChannel {
        zone: MpeZoneKind,
        actual: u8,
    },
    ZoneOverlap {
        lower_members: u8,
        upper_members: u8,
    },
    ZoneDisabled {
        zone: MpeZoneKind,
    },
    PitchBendRangeOutOfRange {
        semitones: u8,
    },
    InvalidNoteNumber {
        note: u8,
    },
    InvalidVelocity {
        velocity: u8,
    },
    InvalidPitchBendValue {
        raw: u16,
    },
    InvalidControllerValue {
        value: u8,
    },
    InvalidExpressionConfig {
        detail: String,
    },
    ChannelZoneMismatch {
        channel: u8,
        expected: MpeZoneKind,
    },
    VoiceNotActiveOnChannel {
        channel: u8,
    },
    NoteMismatchOnChannel {
        channel: u8,
        expected_note: u8,
        actual_note: u8,
    },
    AllVoicesProtected {
        zone: MpeZoneKind,
    },
    SnapshotChecksumMismatch {
        expected: u64,
        actual: u64,
    },
    SnapshotFormatInvalid {
        detail: String,
    },
}

impl fmt::Display for MpeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel { channel } => {
                write!(f, "通道编号 {} 超出有效范围（允许 1 至 16）", channel)
            }
            Self::UnassignedChannel { channel } => {
                write!(f, "通道 {} 未归属任何已启用的多维表达分区", channel)
            }
            Self::InvalidMcmRpn { msb, lsb } => {
                write!(
                    f,
                    "分区配置消息参数编号无效（收到高位 {}、低位 {}，应为高位 0、低位 6）",
                    msb, lsb
                )
            }
            Self::InvalidMcmMasterChannel { channel } => {
                write!(
                    f,
                    "分区配置消息必须发送到主通道 1 或 16，收到无效通道 {}",
                    channel
                )
            }
            Self::McmMemberCountOutOfRange { zone, member_count } => {
                write!(
                    f,
                    "{}成员通道数量 {} 超出有效范围（允许 0 至 14）",
                    zone.label_zh(),
                    member_count
                )
            }
            Self::InvalidZoneMasterChannel { zone, actual } => {
                write!(
                    f,
                    "{}主通道编号无效：期望 {}，实际 {}",
                    zone.label_zh(),
                    zone.master_channel(),
                    actual
                )
            }
            Self::ZoneOverlap {
                lower_members,
                upper_members,
            } => {
                write!(
                    f,
                    "双区成员通道存在重叠：下区 {} 个与上区 {} 个合计超过 14 个可用成员通道",
                    lower_members, upper_members
                )
            }
            Self::ZoneDisabled { zone } => {
                write!(f, "{}尚未启用，无法分配音符通道", zone.label_zh())
            }
            Self::PitchBendRangeOutOfRange { semitones } => {
                write!(f, "弯音范围 {} 半音超出允许上限（0 至 96 半音）", semitones)
            }
            Self::InvalidNoteNumber { note } => {
                write!(f, "音符编号 {} 超出有效范围（允许 0 至 127）", note)
            }
            Self::InvalidVelocity { velocity } => {
                write!(f, "力度值 {} 超出有效范围（允许 0 至 127）", velocity)
            }
            Self::InvalidPitchBendValue { raw } => {
                write!(f, "弯音原始值 {} 超出有效范围（允许 0 至 16383）", raw)
            }
            Self::InvalidControllerValue { value } => {
                write!(f, "控制器或触后值 {} 超出有效范围（允许 0 至 127）", value)
            }
            Self::InvalidExpressionConfig { detail } => {
                write!(f, "表达量化与平滑配置无效：{}", detail)
            }
            Self::ChannelZoneMismatch { channel, expected } => {
                write!(
                    f,
                    "通道 {} 不属于目标{}的成员通道范围",
                    channel,
                    expected.label_zh()
                )
            }
            Self::VoiceNotActiveOnChannel { channel } => {
                write!(f, "通道 {} 当前没有发声中的音符", channel)
            }
            Self::NoteMismatchOnChannel {
                channel,
                expected_note,
                actual_note,
            } => {
                write!(
                    f,
                    "通道 {} 音符不匹配：当前为 {}，请求释放 {}",
                    channel, expected_note, actual_note
                )
            }
            Self::AllVoicesProtected { zone } => {
                write!(f, "{}所有通道均处于尾音保护期，拒绝抢占", zone.label_zh())
            }
            Self::SnapshotChecksumMismatch { expected, actual } => {
                write!(
                    f,
                    "快照校验和不匹配：期望 {:016x}，实际 {:016x}",
                    expected, actual
                )
            }
            Self::SnapshotFormatInvalid { detail } => {
                write!(f, "快照格式校验失败：{}", detail)
            }
        }
    }
}

impl std::error::Error for MpeError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MpeZoneConfig {
    pub kind: MpeZoneKind,
    pub master_channel: u8,
    pub member_count: u8,
    pub master_pitch_bend_range_semitones: u8,
    pub per_note_pitch_bend_range_semitones: u8,
}

impl MpeZoneConfig {
    pub fn new(kind: MpeZoneKind, member_count: u8) -> Result<Self, MpeError> {
        let cfg = Self {
            kind,
            master_channel: kind.master_channel(),
            member_count,
            master_pitch_bend_range_semitones: DEFAULT_MASTER_PITCH_BEND_SEMITONES,
            per_note_pitch_bend_range_semitones: DEFAULT_PER_NOTE_PITCH_BEND_SEMITONES,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn disabled(kind: MpeZoneKind) -> Self {
        Self {
            kind,
            master_channel: kind.master_channel(),
            member_count: 0,
            master_pitch_bend_range_semitones: DEFAULT_MASTER_PITCH_BEND_SEMITONES,
            per_note_pitch_bend_range_semitones: DEFAULT_PER_NOTE_PITCH_BEND_SEMITONES,
        }
    }

    pub fn with_pitch_bend_ranges(
        mut self,
        master_semitones: u8,
        per_note_semitones: u8,
    ) -> Result<Self, MpeError> {
        self.master_pitch_bend_range_semitones = master_semitones;
        self.per_note_pitch_bend_range_semitones = per_note_semitones;
        self.validate()?;
        Ok(self)
    }

    pub fn is_enabled(&self) -> bool {
        self.member_count > 0
    }

    pub fn member_channels(&self) -> Vec<u8> {
        if self.member_count == 0 {
            return Vec::new();
        }
        match self.kind {
            MpeZoneKind::Lower => {
                let end = LOWER_MASTER_CHANNEL.saturating_add(self.member_count);
                (2..=end).collect()
            }
            MpeZoneKind::Upper => {
                let start = UPPER_MASTER_CHANNEL.saturating_sub(self.member_count);
                (start..=15).rev().collect()
            }
        }
    }

    pub fn contains_member_channel(&self, channel: u8) -> bool {
        if self.member_count == 0 {
            return false;
        }
        match self.kind {
            MpeZoneKind::Lower => {
                let end = LOWER_MASTER_CHANNEL.saturating_add(self.member_count);
                channel >= 2 && channel <= end
            }
            MpeZoneKind::Upper => {
                let start = UPPER_MASTER_CHANNEL.saturating_sub(self.member_count);
                channel >= start && channel <= 15
            }
        }
    }

    pub fn validate(&self) -> Result<(), MpeError> {
        if self.master_channel != self.kind.master_channel() {
            return Err(MpeError::InvalidZoneMasterChannel {
                zone: self.kind,
                actual: self.master_channel,
            });
        }
        if self.member_count > MAX_MEMBER_CHANNELS {
            return Err(MpeError::McmMemberCountOutOfRange {
                zone: self.kind,
                member_count: self.member_count,
            });
        }
        if self.master_pitch_bend_range_semitones > MAX_PITCH_BEND_RANGE_SEMITONES {
            return Err(MpeError::PitchBendRangeOutOfRange {
                semitones: self.master_pitch_bend_range_semitones,
            });
        }
        if self.per_note_pitch_bend_range_semitones > MAX_PITCH_BEND_RANGE_SEMITONES {
            return Err(MpeError::PitchBendRangeOutOfRange {
                semitones: self.per_note_pitch_bend_range_semitones,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct McmMessage {
    pub channel: u8,
    pub rpn_msb: u8,
    pub rpn_lsb: u8,
    pub data_entry_msb: u8,
}

impl McmMessage {
    pub fn new(zone: MpeZoneKind, member_count: u8) -> Self {
        Self {
            channel: zone.master_channel(),
            rpn_msb: MCM_RPN_MSB,
            rpn_lsb: MCM_RPN_LSB,
            data_entry_msb: member_count,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct McmApplyOutcome {
    pub zone: MpeZoneKind,
    pub previous_member_count: u8,
    pub new_member_count: u8,
    pub enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MpeLayoutConfig {
    pub lower: MpeZoneConfig,
    pub upper: MpeZoneConfig,
}

impl MpeLayoutConfig {
    pub fn new(lower: MpeZoneConfig, upper: MpeZoneConfig) -> Result<Self, MpeError> {
        let layout = Self { lower, upper };
        layout.validate()?;
        Ok(layout)
    }

    pub fn default_lower_full() -> Self {
        Self {
            lower: MpeZoneConfig {
                kind: MpeZoneKind::Lower,
                master_channel: LOWER_MASTER_CHANNEL,
                member_count: MAX_MEMBER_CHANNELS,
                master_pitch_bend_range_semitones: DEFAULT_MASTER_PITCH_BEND_SEMITONES,
                per_note_pitch_bend_range_semitones: DEFAULT_PER_NOTE_PITCH_BEND_SEMITONES,
            },
            upper: MpeZoneConfig::disabled(MpeZoneKind::Upper),
        }
    }

    pub fn zone(&self, kind: MpeZoneKind) -> &MpeZoneConfig {
        match kind {
            MpeZoneKind::Lower => &self.lower,
            MpeZoneKind::Upper => &self.upper,
        }
    }

    pub fn validate(&self) -> Result<(), MpeError> {
        if self.lower.kind != MpeZoneKind::Lower {
            return Err(MpeError::InvalidZoneMasterChannel {
                zone: MpeZoneKind::Lower,
                actual: self.lower.master_channel,
            });
        }
        if self.upper.kind != MpeZoneKind::Upper {
            return Err(MpeError::InvalidZoneMasterChannel {
                zone: MpeZoneKind::Upper,
                actual: self.upper.master_channel,
            });
        }
        self.lower.validate()?;
        self.upper.validate()?;
        let total = u16::from(self.lower.member_count) + u16::from(self.upper.member_count);
        if total > u16::from(MAX_MEMBER_CHANNELS) {
            return Err(MpeError::ZoneOverlap {
                lower_members: self.lower.member_count,
                upper_members: self.upper.member_count,
            });
        }
        Ok(())
    }

    pub fn apply_mcm(&mut self, msg: McmMessage) -> Result<McmApplyOutcome, MpeError> {
        if msg.rpn_msb != MCM_RPN_MSB || msg.rpn_lsb != MCM_RPN_LSB {
            return Err(MpeError::InvalidMcmRpn {
                msb: msg.rpn_msb,
                lsb: msg.rpn_lsb,
            });
        }
        let target_zone = match msg.channel {
            LOWER_MASTER_CHANNEL => MpeZoneKind::Lower,
            UPPER_MASTER_CHANNEL => MpeZoneKind::Upper,
            _ => {
                return Err(MpeError::InvalidMcmMasterChannel {
                    channel: msg.channel,
                });
            }
        };
        if msg.data_entry_msb > MAX_MEMBER_CHANNELS {
            return Err(MpeError::McmMemberCountOutOfRange {
                zone: target_zone,
                member_count: msg.data_entry_msb,
            });
        }
        let mut candidate = *self;
        let previous = match target_zone {
            MpeZoneKind::Lower => {
                let prev = candidate.lower.member_count;
                candidate.lower.member_count = msg.data_entry_msb;
                prev
            }
            MpeZoneKind::Upper => {
                let prev = candidate.upper.member_count;
                candidate.upper.member_count = msg.data_entry_msb;
                prev
            }
        };
        candidate.validate()?;
        *self = candidate;
        Ok(McmApplyOutcome {
            zone: target_zone,
            previous_member_count: previous,
            new_member_count: msg.data_entry_msb,
            enabled: msg.data_entry_msb > 0,
        })
    }

    pub fn channel_role(&self, channel: u8) -> Result<ChannelRole, MpeError> {
        validate_channel_number(channel)?;
        if self.lower.is_enabled() {
            if channel == self.lower.master_channel {
                return Ok(ChannelRole::Master(MpeZoneKind::Lower));
            }
            if self.lower.contains_member_channel(channel) {
                return Ok(ChannelRole::Member(MpeZoneKind::Lower));
            }
        }
        if self.upper.is_enabled() {
            if channel == self.upper.master_channel {
                return Ok(ChannelRole::Master(MpeZoneKind::Upper));
            }
            if self.upper.contains_member_channel(channel) {
                return Ok(ChannelRole::Member(MpeZoneKind::Upper));
            }
        }
        Ok(ChannelRole::Unassigned)
    }

    pub fn all_member_channels_set(&self) -> BTreeSet<u8> {
        let mut set = BTreeSet::new();
        for ch in self.lower.member_channels() {
            set.insert(ch);
        }
        for ch in self.upper.member_channels() {
            set.insert(ch);
        }
        set
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExpressionQuantizeConfig {
    pub pitch_bend_deadzone: f64,
    pub pressure_deadzone: f64,
    pub slide_deadzone: f64,
    pub smoothing_alpha: f64,
    pub quantize_steps: u16,
    pub slide_polarity: SlidePolarity,
}

impl ExpressionQuantizeConfig {
    pub fn default_config() -> Self {
        Self {
            pitch_bend_deadzone: 0.002,
            pressure_deadzone: 0.005,
            slide_deadzone: 0.005,
            smoothing_alpha: 0.5,
            quantize_steps: 1024,
            slide_polarity: SlidePolarity::BipolarCentered,
        }
    }

    pub fn validate(&self) -> Result<(), MpeError> {
        if !self.pitch_bend_deadzone.is_finite()
            || self.pitch_bend_deadzone < 0.0
            || self.pitch_bend_deadzone >= 0.5
        {
            return Err(MpeError::InvalidExpressionConfig {
                detail: String::from("弯音死区必须为有限数值且位于 0.0 到 0.5 之间"),
            });
        }
        if !self.pressure_deadzone.is_finite()
            || self.pressure_deadzone < 0.0
            || self.pressure_deadzone >= 0.5
        {
            return Err(MpeError::InvalidExpressionConfig {
                detail: String::from("触后死区必须为有限数值且位于 0.0 到 0.5 之间"),
            });
        }
        if !self.slide_deadzone.is_finite()
            || self.slide_deadzone < 0.0
            || self.slide_deadzone >= 0.5
        {
            return Err(MpeError::InvalidExpressionConfig {
                detail: String::from("滑音控制器死区必须为有限数值且位于 0.0 到 0.5 之间"),
            });
        }
        if !self.smoothing_alpha.is_finite()
            || self.smoothing_alpha <= 0.0
            || self.smoothing_alpha > 1.0
        {
            return Err(MpeError::InvalidExpressionConfig {
                detail: String::from("平滑系数必须为有限数值且大于 0.0 且不超过 1.0"),
            });
        }
        Ok(())
    }
}

pub fn normalize_pitch_bend_14bit(raw: u16) -> Result<f64, MpeError> {
    if raw > MIDI_PITCH_BEND_MAX {
        return Err(MpeError::InvalidPitchBendValue { raw });
    }
    if raw == MIDI_PITCH_BEND_CENTER {
        return Ok(0.0);
    }
    if raw < MIDI_PITCH_BEND_CENTER {
        let delta = f64::from(MIDI_PITCH_BEND_CENTER - raw);
        Ok(-(delta / f64::from(MIDI_PITCH_BEND_CENTER)))
    } else {
        let delta = f64::from(raw - MIDI_PITCH_BEND_CENTER);
        Ok(delta / f64::from(MIDI_PITCH_BEND_MAX - MIDI_PITCH_BEND_CENTER))
    }
}

pub fn normalize_u7_unipolar(raw: u8) -> Result<f64, MpeError> {
    if raw > MIDI_DATA_MAX_7BIT {
        return Err(MpeError::InvalidControllerValue { value: raw });
    }
    Ok(f64::from(raw) / f64::from(MIDI_DATA_MAX_7BIT))
}

pub fn normalize_slide_cc74(raw: u8, polarity: SlidePolarity) -> Result<f64, MpeError> {
    if raw > MIDI_DATA_MAX_7BIT {
        return Err(MpeError::InvalidControllerValue { value: raw });
    }
    match polarity {
        SlidePolarity::Unipolar => Ok(f64::from(raw) / f64::from(MIDI_DATA_MAX_7BIT)),
        SlidePolarity::BipolarCentered => {
            if raw == MIDI_SLIDE_CENTER {
                Ok(0.0)
            } else if raw < MIDI_SLIDE_CENTER {
                let delta = f64::from(MIDI_SLIDE_CENTER - raw);
                Ok(-(delta / f64::from(MIDI_SLIDE_CENTER)))
            } else {
                let delta = f64::from(raw - MIDI_SLIDE_CENTER);
                Ok(delta / f64::from(MIDI_DATA_MAX_7BIT - MIDI_SLIDE_CENTER))
            }
        }
    }
}

fn apply_bipolar_deadzone(value: f64, deadzone: f64) -> f64 {
    let clamped = value.clamp(-1.0, 1.0);
    if clamped.abs() <= deadzone {
        return 0.0;
    }
    let scale = 1.0 - deadzone;
    if clamped > 0.0 {
        ((clamped - deadzone) / scale).clamp(0.0, 1.0)
    } else {
        ((clamped + deadzone) / scale).clamp(-1.0, 0.0)
    }
}

fn apply_unipolar_deadzone(value: f64, deadzone: f64) -> f64 {
    let clamped = value.clamp(0.0, 1.0);
    if clamped <= deadzone {
        return 0.0;
    }
    ((clamped - deadzone) / (1.0 - deadzone)).clamp(0.0, 1.0)
}

fn quantize_value(value: f64, steps: u16, min_val: f64, max_val: f64) -> f64 {
    if steps == 0 {
        return value.clamp(min_val, max_val);
    }
    let s = f64::from(steps);
    let q = (value * s).round() / s;
    let clamped = q.clamp(min_val, max_val);
    if clamped == 0.0 { 0.0 } else { clamped }
}

fn smooth_step(prev: f64, target: f64, alpha: f64) -> f64 {
    let next = prev + alpha * (target - prev);
    if next == 0.0 { 0.0 } else { next }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PerNoteExpressionState {
    pub raw_pitch_bend: u16,
    pub raw_pressure: u8,
    pub raw_slide_cc74: u8,
    pub pitch_bend_norm: f64,
    pub pressure_norm: f64,
    pub slide_norm: f64,
}

impl PerNoteExpressionState {
    pub fn neutral(polarity: SlidePolarity) -> Self {
        let raw_slide = match polarity {
            SlidePolarity::Unipolar => 0,
            SlidePolarity::BipolarCentered => MIDI_SLIDE_CENTER,
        };
        Self {
            raw_pitch_bend: MIDI_PITCH_BEND_CENTER,
            raw_pressure: 0,
            raw_slide_cc74: raw_slide,
            pitch_bend_norm: 0.0,
            pressure_norm: 0.0,
            slide_norm: 0.0,
        }
    }

    pub fn update_pitch_bend(
        &mut self,
        raw: u16,
        cfg: &ExpressionQuantizeConfig,
    ) -> Result<f64, MpeError> {
        let norm = normalize_pitch_bend_14bit(raw)?;
        let dz = apply_bipolar_deadzone(norm, cfg.pitch_bend_deadzone);
        let smoothed = smooth_step(self.pitch_bend_norm, dz, cfg.smoothing_alpha);
        let quantized = quantize_value(smoothed, cfg.quantize_steps, -1.0, 1.0);
        self.raw_pitch_bend = raw;
        self.pitch_bend_norm = quantized;
        Ok(quantized)
    }

    pub fn update_pressure(
        &mut self,
        raw: u8,
        cfg: &ExpressionQuantizeConfig,
    ) -> Result<f64, MpeError> {
        let norm = normalize_u7_unipolar(raw)?;
        let dz = apply_unipolar_deadzone(norm, cfg.pressure_deadzone);
        let smoothed = smooth_step(self.pressure_norm, dz, cfg.smoothing_alpha);
        let quantized = quantize_value(smoothed, cfg.quantize_steps, 0.0, 1.0);
        self.raw_pressure = raw;
        self.pressure_norm = quantized;
        Ok(quantized)
    }

    pub fn update_slide_cc74(
        &mut self,
        raw: u8,
        cfg: &ExpressionQuantizeConfig,
    ) -> Result<f64, MpeError> {
        let norm = normalize_slide_cc74(raw, cfg.slide_polarity)?;
        let (dz, min_val) = match cfg.slide_polarity {
            SlidePolarity::Unipolar => (apply_unipolar_deadzone(norm, cfg.slide_deadzone), 0.0),
            SlidePolarity::BipolarCentered => {
                (apply_bipolar_deadzone(norm, cfg.slide_deadzone), -1.0)
            }
        };
        let smoothed = smooth_step(self.slide_norm, dz, cfg.smoothing_alpha);
        let quantized = quantize_value(smoothed, cfg.quantize_steps, min_val, 1.0);
        self.raw_slide_cc74 = raw;
        self.slide_norm = quantized;
        Ok(quantized)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VoiceAllocatorConfig {
    pub policy: AllocationPolicy,
    pub same_pitch_reuse: bool,
    pub release_tail_protection_ticks: u64,
    pub steal_policy: StealPolicy,
}

impl VoiceAllocatorConfig {
    pub fn default_config() -> Self {
        Self {
            policy: AllocationPolicy::RoundRobin,
            same_pitch_reuse: true,
            release_tail_protection_ticks: 120,
            steal_policy: StealPolicy::ProtectReleaseThenStealActive,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MemberChannelSlot {
    pub channel: u8,
    pub zone: MpeZoneKind,
    pub phase: VoicePhase,
    pub note: Option<u8>,
    pub velocity: u8,
    pub release_velocity: u8,
    pub note_on_tick: u64,
    pub released_at_tick: Option<u64>,
    pub last_used_tick: u64,
    pub order_seq: u64,
    pub expression: PerNoteExpressionState,
}

impl MemberChannelSlot {
    fn idle(channel: u8, zone: MpeZoneKind, polarity: SlidePolarity) -> Self {
        Self {
            channel,
            zone,
            phase: VoicePhase::Idle,
            note: None,
            velocity: 0,
            release_velocity: 0,
            note_on_tick: 0,
            released_at_tick: None,
            last_used_tick: 0,
            order_seq: 0,
            expression: PerNoteExpressionState::neutral(polarity),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoteAllocationOutcome {
    pub zone: MpeZoneKind,
    pub channel: u8,
    pub note: u8,
    pub velocity: u8,
    pub reason: AllocationReason,
    pub stolen_note: Option<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MpeDiagnostics {
    pub active_voice_count: usize,
    pub releasing_voice_count: usize,
    pub idle_member_count: usize,
    pub total_note_on_count: u64,
    pub same_pitch_reuse_count: u64,
    pub steal_count: u64,
    pub steal_releasing_count: u64,
    pub steal_active_count: u64,
    pub invalid_channel_reject_count: u64,
    pub out_of_range_reject_count: u64,
    pub mcm_reject_count: u64,
    pub protected_release_reject_count: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MpeEngineSnapshot {
    pub canonical_payload: String,
    pub checksum_fnv1a64: u64,
}

pub struct MpeZoneStateMachine {
    layout: MpeLayoutConfig,
    expr_config: ExpressionQuantizeConfig,
    allocator_config: VoiceAllocatorConfig,
    master_expr: BTreeMap<MpeZoneKind, PerNoteExpressionState>,
    slots: BTreeMap<u8, MemberChannelSlot>,
    round_robin_cursor: BTreeMap<MpeZoneKind, usize>,
    next_order_seq: u64,
    diagnostics: MpeDiagnostics,
}

impl MpeZoneStateMachine {
    pub fn new(
        layout: MpeLayoutConfig,
        expr_config: ExpressionQuantizeConfig,
        allocator_config: VoiceAllocatorConfig,
    ) -> Result<Self, MpeError> {
        layout.validate()?;
        expr_config.validate()?;
        let mut master_expr = BTreeMap::new();
        master_expr.insert(
            MpeZoneKind::Lower,
            PerNoteExpressionState::neutral(expr_config.slide_polarity),
        );
        master_expr.insert(
            MpeZoneKind::Upper,
            PerNoteExpressionState::neutral(expr_config.slide_polarity),
        );
        let mut round_robin_cursor = BTreeMap::new();
        round_robin_cursor.insert(MpeZoneKind::Lower, 0);
        round_robin_cursor.insert(MpeZoneKind::Upper, 0);
        let mut machine = Self {
            layout,
            expr_config,
            allocator_config,
            master_expr,
            slots: BTreeMap::new(),
            round_robin_cursor,
            next_order_seq: 1,
            diagnostics: MpeDiagnostics::default(),
        };
        machine.rebuild_member_slots();
        Ok(machine)
    }

    pub fn layout(&self) -> &MpeLayoutConfig {
        &self.layout
    }

    pub fn expression_config(&self) -> &ExpressionQuantizeConfig {
        &self.expr_config
    }

    pub fn allocator_config(&self) -> &VoiceAllocatorConfig {
        &self.allocator_config
    }

    pub fn set_allocator_config(&mut self, config: VoiceAllocatorConfig) {
        self.allocator_config = config;
    }

    pub fn slot(&self, channel: u8) -> Option<&MemberChannelSlot> {
        self.slots.get(&channel)
    }

    pub fn master_expression(&self, zone: MpeZoneKind) -> Option<&PerNoteExpressionState> {
        self.master_expr.get(&zone)
    }

    pub fn diagnostics(&self) -> MpeDiagnostics {
        let mut d = self.diagnostics;
        let mut active = 0usize;
        let mut releasing = 0usize;
        let mut idle = 0usize;
        for slot in self.slots.values() {
            match slot.phase {
                VoicePhase::Active => active += 1,
                VoicePhase::Releasing => releasing += 1,
                VoicePhase::Idle => idle += 1,
            }
        }
        d.active_voice_count = active;
        d.releasing_voice_count = releasing;
        d.idle_member_count = idle;
        d
    }

    pub fn apply_mcm(&mut self, msg: McmMessage) -> Result<McmApplyOutcome, MpeError> {
        match self.layout.apply_mcm(msg) {
            Ok(outcome) => {
                self.rebuild_member_slots();
                Ok(outcome)
            }
            Err(err) => {
                self.diagnostics.mcm_reject_count += 1;
                match err {
                    MpeError::InvalidMcmMasterChannel { .. } => {
                        self.diagnostics.invalid_channel_reject_count += 1;
                    }
                    MpeError::McmMemberCountOutOfRange { .. }
                    | MpeError::ZoneOverlap { .. }
                    | MpeError::InvalidMcmRpn { .. } => {
                        self.diagnostics.out_of_range_reject_count += 1;
                    }
                    _ => {}
                }
                Err(err)
            }
        }
    }

    pub fn note_on(
        &mut self,
        zone: MpeZoneKind,
        note: u8,
        velocity: u8,
        tick: u64,
    ) -> Result<NoteAllocationOutcome, MpeError> {
        if note > MIDI_DATA_MAX_7BIT {
            self.diagnostics.out_of_range_reject_count += 1;
            return Err(MpeError::InvalidNoteNumber { note });
        }
        if velocity > MIDI_DATA_MAX_7BIT {
            self.diagnostics.out_of_range_reject_count += 1;
            return Err(MpeError::InvalidVelocity { velocity });
        }
        let zone_cfg = *self.layout.zone(zone);
        if !zone_cfg.is_enabled() {
            self.diagnostics.invalid_channel_reject_count += 1;
            return Err(MpeError::ZoneDisabled { zone });
        }
        let members = zone_cfg.member_channels();
        if velocity == 0 {
            if let Some(ch) = self.find_active_channel_by_note(&members, note) {
                self.note_off(zone, ch, note, 0, tick)?;
                return Ok(NoteAllocationOutcome {
                    zone,
                    channel: ch,
                    note,
                    velocity: 0,
                    reason: AllocationReason::SamePitchReused,
                    stolen_note: None,
                });
            }
            return Err(MpeError::VoiceNotActiveOnChannel {
                channel: zone.master_channel(),
            });
        }

        if self.allocator_config.same_pitch_reuse
            && let Some(reused_ch) = self.find_same_pitch_channel(&members, note)
        {
            let seq = self.take_order_seq();
            if let Some(slot) = self.slots.get_mut(&reused_ch) {
                slot.phase = VoicePhase::Active;
                slot.note = Some(note);
                slot.velocity = velocity;
                slot.release_velocity = 0;
                slot.note_on_tick = tick;
                slot.released_at_tick = None;
                slot.last_used_tick = tick;
                slot.order_seq = seq;
                slot.expression = PerNoteExpressionState::neutral(self.expr_config.slide_polarity);
            }
            self.diagnostics.total_note_on_count += 1;
            self.diagnostics.same_pitch_reuse_count += 1;
            return Ok(NoteAllocationOutcome {
                zone,
                channel: reused_ch,
                note,
                velocity,
                reason: AllocationReason::SamePitchReused,
                stolen_note: None,
            });
        }

        if let Some(idle_ch) = self.pick_idle_channel(zone, &members) {
            let seq = self.take_order_seq();
            if let Some(slot) = self.slots.get_mut(&idle_ch) {
                slot.phase = VoicePhase::Active;
                slot.note = Some(note);
                slot.velocity = velocity;
                slot.release_velocity = 0;
                slot.note_on_tick = tick;
                slot.released_at_tick = None;
                slot.last_used_tick = tick;
                slot.order_seq = seq;
                slot.expression = PerNoteExpressionState::neutral(self.expr_config.slide_polarity);
            }
            self.diagnostics.total_note_on_count += 1;
            return Ok(NoteAllocationOutcome {
                zone,
                channel: idle_ch,
                note,
                velocity,
                reason: AllocationReason::IdleAllocated,
                stolen_note: None,
            });
        }

        let (victim_ch, reason) = self.pick_steal_victim(zone, &members, tick)?;
        let stolen_note = self.slots.get(&victim_ch).and_then(|s| s.note);
        let seq = self.take_order_seq();
        if let Some(slot) = self.slots.get_mut(&victim_ch) {
            slot.phase = VoicePhase::Active;
            slot.note = Some(note);
            slot.velocity = velocity;
            slot.release_velocity = 0;
            slot.note_on_tick = tick;
            slot.released_at_tick = None;
            slot.last_used_tick = tick;
            slot.order_seq = seq;
            slot.expression = PerNoteExpressionState::neutral(self.expr_config.slide_polarity);
        }
        self.diagnostics.total_note_on_count += 1;
        self.diagnostics.steal_count += 1;
        match reason {
            AllocationReason::StoleExpiredRelease | AllocationReason::StoleProtectedRelease => {
                self.diagnostics.steal_releasing_count += 1;
            }
            AllocationReason::StoleActiveVoice => {
                self.diagnostics.steal_active_count += 1;
            }
            AllocationReason::SamePitchReused | AllocationReason::IdleAllocated => {}
        }
        Ok(NoteAllocationOutcome {
            zone,
            channel: victim_ch,
            note,
            velocity,
            reason,
            stolen_note,
        })
    }

    pub fn note_off(
        &mut self,
        zone: MpeZoneKind,
        channel: u8,
        note: u8,
        release_velocity: u8,
        tick: u64,
    ) -> Result<(), MpeError> {
        if let Err(err) = validate_channel_number(channel) {
            self.diagnostics.invalid_channel_reject_count += 1;
            return Err(err);
        }
        if note > MIDI_DATA_MAX_7BIT {
            self.diagnostics.out_of_range_reject_count += 1;
            return Err(MpeError::InvalidNoteNumber { note });
        }
        if release_velocity > MIDI_DATA_MAX_7BIT {
            self.diagnostics.out_of_range_reject_count += 1;
            return Err(MpeError::InvalidVelocity {
                velocity: release_velocity,
            });
        }
        let Some(slot) = self.slots.get_mut(&channel) else {
            self.diagnostics.invalid_channel_reject_count += 1;
            return Err(MpeError::UnassignedChannel { channel });
        };
        if slot.zone != zone {
            self.diagnostics.invalid_channel_reject_count += 1;
            return Err(MpeError::ChannelZoneMismatch {
                channel,
                expected: zone,
            });
        }
        if slot.phase != VoicePhase::Active {
            return Err(MpeError::VoiceNotActiveOnChannel { channel });
        }
        if let Some(active_note) = slot.note
            && active_note != note
        {
            return Err(MpeError::NoteMismatchOnChannel {
                channel,
                expected_note: active_note,
                actual_note: note,
            });
        }
        slot.phase = VoicePhase::Releasing;
        slot.release_velocity = release_velocity;
        slot.released_at_tick = Some(tick);
        slot.last_used_tick = tick;
        Ok(())
    }

    pub fn finish_release(&mut self, channel: u8, tick: u64) -> Result<(), MpeError> {
        if let Err(err) = validate_channel_number(channel) {
            self.diagnostics.invalid_channel_reject_count += 1;
            return Err(err);
        }
        let Some(slot) = self.slots.get_mut(&channel) else {
            self.diagnostics.invalid_channel_reject_count += 1;
            return Err(MpeError::UnassignedChannel { channel });
        };
        slot.phase = VoicePhase::Idle;
        slot.note = None;
        slot.velocity = 0;
        slot.release_velocity = 0;
        slot.released_at_tick = None;
        slot.last_used_tick = tick;
        slot.expression = PerNoteExpressionState::neutral(self.expr_config.slide_polarity);
        Ok(())
    }

    pub fn reap_expired_releases(&mut self, current_tick: u64) -> usize {
        let protection = self.allocator_config.release_tail_protection_ticks;
        let polarity = self.expr_config.slide_polarity;
        let mut reaped = 0usize;
        for slot in self.slots.values_mut() {
            if slot.phase == VoicePhase::Releasing
                && let Some(released_at) = slot.released_at_tick
                && current_tick.saturating_sub(released_at) >= protection
            {
                slot.phase = VoicePhase::Idle;
                slot.note = None;
                slot.velocity = 0;
                slot.release_velocity = 0;
                slot.released_at_tick = None;
                slot.last_used_tick = current_tick;
                slot.expression = PerNoteExpressionState::neutral(polarity);
                reaped += 1;
            }
        }
        reaped
    }

    pub fn set_pitch_bend(&mut self, channel: u8, raw_14bit: u16) -> Result<f64, MpeError> {
        let role = match self.layout.channel_role(channel) {
            Ok(r) => r,
            Err(err) => {
                self.diagnostics.invalid_channel_reject_count += 1;
                return Err(err);
            }
        };
        let cfg = self.expr_config;
        match role {
            ChannelRole::Master(zone) => {
                let Some(state) = self.master_expr.get_mut(&zone) else {
                    self.diagnostics.invalid_channel_reject_count += 1;
                    return Err(MpeError::ZoneDisabled { zone });
                };
                match state.update_pitch_bend(raw_14bit, &cfg) {
                    Ok(v) => Ok(v),
                    Err(err) => {
                        self.diagnostics.out_of_range_reject_count += 1;
                        Err(err)
                    }
                }
            }
            ChannelRole::Member(_) => {
                let Some(slot) = self.slots.get_mut(&channel) else {
                    self.diagnostics.invalid_channel_reject_count += 1;
                    return Err(MpeError::UnassignedChannel { channel });
                };
                match slot.expression.update_pitch_bend(raw_14bit, &cfg) {
                    Ok(v) => Ok(v),
                    Err(err) => {
                        self.diagnostics.out_of_range_reject_count += 1;
                        Err(err)
                    }
                }
            }
            ChannelRole::Unassigned => {
                self.diagnostics.invalid_channel_reject_count += 1;
                Err(MpeError::UnassignedChannel { channel })
            }
        }
    }

    pub fn set_channel_pressure(&mut self, channel: u8, raw_7bit: u8) -> Result<f64, MpeError> {
        let role = match self.layout.channel_role(channel) {
            Ok(r) => r,
            Err(err) => {
                self.diagnostics.invalid_channel_reject_count += 1;
                return Err(err);
            }
        };
        let cfg = self.expr_config;
        match role {
            ChannelRole::Master(zone) => {
                let Some(state) = self.master_expr.get_mut(&zone) else {
                    self.diagnostics.invalid_channel_reject_count += 1;
                    return Err(MpeError::ZoneDisabled { zone });
                };
                match state.update_pressure(raw_7bit, &cfg) {
                    Ok(v) => Ok(v),
                    Err(err) => {
                        self.diagnostics.out_of_range_reject_count += 1;
                        Err(err)
                    }
                }
            }
            ChannelRole::Member(_) => {
                let Some(slot) = self.slots.get_mut(&channel) else {
                    self.diagnostics.invalid_channel_reject_count += 1;
                    return Err(MpeError::UnassignedChannel { channel });
                };
                match slot.expression.update_pressure(raw_7bit, &cfg) {
                    Ok(v) => Ok(v),
                    Err(err) => {
                        self.diagnostics.out_of_range_reject_count += 1;
                        Err(err)
                    }
                }
            }
            ChannelRole::Unassigned => {
                self.diagnostics.invalid_channel_reject_count += 1;
                Err(MpeError::UnassignedChannel { channel })
            }
        }
    }

    pub fn set_slide_cc74(&mut self, channel: u8, raw_7bit: u8) -> Result<f64, MpeError> {
        let role = match self.layout.channel_role(channel) {
            Ok(r) => r,
            Err(err) => {
                self.diagnostics.invalid_channel_reject_count += 1;
                return Err(err);
            }
        };
        let cfg = self.expr_config;
        match role {
            ChannelRole::Master(zone) => {
                let Some(state) = self.master_expr.get_mut(&zone) else {
                    self.diagnostics.invalid_channel_reject_count += 1;
                    return Err(MpeError::ZoneDisabled { zone });
                };
                match state.update_slide_cc74(raw_7bit, &cfg) {
                    Ok(v) => Ok(v),
                    Err(err) => {
                        self.diagnostics.out_of_range_reject_count += 1;
                        Err(err)
                    }
                }
            }
            ChannelRole::Member(_) => {
                let Some(slot) = self.slots.get_mut(&channel) else {
                    self.diagnostics.invalid_channel_reject_count += 1;
                    return Err(MpeError::UnassignedChannel { channel });
                };
                match slot.expression.update_slide_cc74(raw_7bit, &cfg) {
                    Ok(v) => Ok(v),
                    Err(err) => {
                        self.diagnostics.out_of_range_reject_count += 1;
                        Err(err)
                    }
                }
            }
            ChannelRole::Unassigned => {
                self.diagnostics.invalid_channel_reject_count += 1;
                Err(MpeError::UnassignedChannel { channel })
            }
        }
    }

    pub fn effective_pitch_semitones(&self, channel: u8) -> Result<f64, MpeError> {
        validate_channel_number(channel)?;
        let Some(slot) = self.slots.get(&channel) else {
            return Err(MpeError::UnassignedChannel { channel });
        };
        let Some(base_note) = slot.note else {
            return Err(MpeError::VoiceNotActiveOnChannel { channel });
        };
        let zone_cfg = self.layout.zone(slot.zone);
        let master_norm = self
            .master_expr
            .get(&slot.zone)
            .map_or(0.0, |m| m.pitch_bend_norm);
        let per_note_bend = slot.expression.pitch_bend_norm
            * f64::from(zone_cfg.per_note_pitch_bend_range_semitones);
        let master_bend = master_norm * f64::from(zone_cfg.master_pitch_bend_range_semitones);
        Ok(f64::from(base_note) + per_note_bend + master_bend)
    }

    pub fn snapshot(&self) -> MpeEngineSnapshot {
        let diag = self.diagnostics();
        let mut out = String::new();
        out.push_str("MPE_SPEC_V1\n");
        out.push_str(&format!(
            "ZONE_LOWER:master={};members={};m_pb={};n_pb={}\n",
            self.layout.lower.master_channel,
            self.layout.lower.member_count,
            self.layout.lower.master_pitch_bend_range_semitones,
            self.layout.lower.per_note_pitch_bend_range_semitones
        ));
        out.push_str(&format!(
            "ZONE_UPPER:master={};members={};m_pb={};n_pb={}\n",
            self.layout.upper.master_channel,
            self.layout.upper.member_count,
            self.layout.upper.master_pitch_bend_range_semitones,
            self.layout.upper.per_note_pitch_bend_range_semitones
        ));
        for (zone, m) in &self.master_expr {
            out.push_str(&format!(
                "MASTER:{:?}:pb={:.6};pr={:.6};sl={:.6}\n",
                zone, m.pitch_bend_norm, m.pressure_norm, m.slide_norm
            ));
        }
        for (ch, slot) in &self.slots {
            let note_str = match slot.note {
                Some(n) => n.to_string(),
                None => String::from("-"),
            };
            let rel_str = match slot.released_at_tick {
                Some(t) => t.to_string(),
                None => String::from("-"),
            };
            out.push_str(&format!(
                "SLOT:{}:zone={:?};phase={:?};note={};vel={};rvel={};on={};rel={};pb={:.6};pr={:.6};sl={:.6}\n",
                ch,
                slot.zone,
                slot.phase,
                note_str,
                slot.velocity,
                slot.release_velocity,
                slot.note_on_tick,
                rel_str,
                slot.expression.pitch_bend_norm,
                slot.expression.pressure_norm,
                slot.expression.slide_norm
            ));
        }
        out.push_str(&format!(
            "DIAG:act={};rel={};idle={};on={};reuse={};steal={};srel={};sact={};invch={};oor={};mcmr={};protr={}\n",
            diag.active_voice_count,
            diag.releasing_voice_count,
            diag.idle_member_count,
            diag.total_note_on_count,
            diag.same_pitch_reuse_count,
            diag.steal_count,
            diag.steal_releasing_count,
            diag.steal_active_count,
            diag.invalid_channel_reject_count,
            diag.out_of_range_reject_count,
            diag.mcm_reject_count,
            diag.protected_release_reject_count
        ));
        let checksum = compute_fnv1a64(out.as_bytes());
        MpeEngineSnapshot {
            canonical_payload: out,
            checksum_fnv1a64: checksum,
        }
    }

    fn rebuild_member_slots(&mut self) {
        let mut desired: BTreeMap<u8, MpeZoneKind> = BTreeMap::new();
        for ch in self.layout.lower.member_channels() {
            desired.insert(ch, MpeZoneKind::Lower);
        }
        for ch in self.layout.upper.member_channels() {
            desired.insert(ch, MpeZoneKind::Upper);
        }
        let existing_keys: Vec<u8> = self.slots.keys().copied().collect();
        for ch in existing_keys {
            let keep = match (desired.get(&ch), self.slots.get(&ch)) {
                (Some(expected_zone), Some(slot)) => slot.zone == *expected_zone,
                _ => false,
            };
            if !keep {
                self.slots.remove(&ch);
            }
        }
        let polarity = self.expr_config.slide_polarity;
        for (ch, zone) in desired {
            self.slots
                .entry(ch)
                .or_insert_with(|| MemberChannelSlot::idle(ch, zone, polarity));
        }
    }

    fn take_order_seq(&mut self) -> u64 {
        let current = self.next_order_seq;
        self.next_order_seq = self.next_order_seq.saturating_add(1);
        current
    }

    fn find_active_channel_by_note(&self, members: &[u8], note: u8) -> Option<u8> {
        for &ch in members {
            if let Some(slot) = self.slots.get(&ch)
                && slot.phase == VoicePhase::Active
                && slot.note == Some(note)
            {
                return Some(ch);
            }
        }
        None
    }

    fn find_same_pitch_channel(&self, members: &[u8], note: u8) -> Option<u8> {
        for &ch in members {
            if let Some(slot) = self.slots.get(&ch)
                && slot.phase != VoicePhase::Idle
                && slot.note == Some(note)
            {
                return Some(ch);
            }
        }
        None
    }

    fn pick_idle_channel(&mut self, zone: MpeZoneKind, members: &[u8]) -> Option<u8> {
        let idle_list: Vec<(usize, u8)> = members
            .iter()
            .enumerate()
            .filter_map(|(idx, &ch)| {
                self.slots
                    .get(&ch)
                    .filter(|s| s.phase == VoicePhase::Idle)
                    .map(|_| (idx, ch))
            })
            .collect();
        if idle_list.is_empty() {
            return None;
        }
        match self.allocator_config.policy {
            AllocationPolicy::RoundRobin => {
                let cursor = match self.round_robin_cursor.get(&zone) {
                    Some(&c) => c,
                    None => 0,
                };
                let total = members.len();
                let mut picked = None;
                for offset in 0..total {
                    let idx = (cursor + offset) % total;
                    let ch = members[idx];
                    if let Some(slot) = self.slots.get(&ch)
                        && slot.phase == VoicePhase::Idle
                    {
                        picked = Some((idx, ch));
                        break;
                    }
                }
                if let Some((picked_idx, ch)) = picked {
                    self.round_robin_cursor
                        .insert(zone, (picked_idx + 1) % total);
                    Some(ch)
                } else {
                    None
                }
            }
            AllocationPolicy::LeastRecentlyUsed => {
                let mut best: Option<(u64, u64, u8)> = None;
                for &(_, ch) in &idle_list {
                    if let Some(slot) = self.slots.get(&ch) {
                        let key = (slot.last_used_tick, slot.order_seq, ch);
                        let should_replace = match best {
                            None => true,
                            Some(cur) => key < cur,
                        };
                        if should_replace {
                            best = Some(key);
                        }
                    }
                }
                best.map(|(_, _, ch)| ch)
            }
        }
    }

    fn pick_steal_victim(
        &mut self,
        zone: MpeZoneKind,
        members: &[u8],
        current_tick: u64,
    ) -> Result<(u8, AllocationReason), MpeError> {
        let protection = self.allocator_config.release_tail_protection_ticks;
        let mut oldest_expired: Option<(u64, u64, u8)> = None;
        let mut oldest_protected: Option<(u64, u64, u8)> = None;
        let mut oldest_active: Option<(u64, u64, u8)> = None;

        for &ch in members {
            if let Some(slot) = self.slots.get(&ch) {
                match slot.phase {
                    VoicePhase::Releasing => {
                        let rel_tick = match slot.released_at_tick {
                            Some(t) => t,
                            None => slot.last_used_tick,
                        };
                        let elapsed = current_tick.saturating_sub(rel_tick);
                        let key = (rel_tick, slot.order_seq, ch);
                        if elapsed >= protection {
                            if oldest_expired.map_or(true, |cur| key < cur) {
                                oldest_expired = Some(key);
                            }
                        } else if oldest_protected.map_or(true, |cur| key < cur) {
                            oldest_protected = Some(key);
                        }
                    }
                    VoicePhase::Active => {
                        let key = (slot.note_on_tick, slot.order_seq, ch);
                        if oldest_active.map_or(true, |cur| key < cur) {
                            oldest_active = Some(key);
                        }
                    }
                    VoicePhase::Idle => {}
                }
            }
        }

        if let Some((_, _, ch)) = oldest_expired {
            return Ok((ch, AllocationReason::StoleExpiredRelease));
        }

        match self.allocator_config.steal_policy {
            StealPolicy::StealOldestReleasingFallbackActive => {
                if let Some((_, _, ch)) = oldest_protected {
                    return Ok((ch, AllocationReason::StoleProtectedRelease));
                }
                if let Some((_, _, ch)) = oldest_active {
                    return Ok((ch, AllocationReason::StoleActiveVoice));
                }
            }
            StealPolicy::ProtectReleaseThenStealActive => {
                if let Some((_, _, ch)) = oldest_active {
                    return Ok((ch, AllocationReason::StoleActiveVoice));
                }
                if let Some((_, _, ch)) = oldest_protected {
                    return Ok((ch, AllocationReason::StoleProtectedRelease));
                }
            }
            StealPolicy::RejectIfProtected => {
                if oldest_protected.is_some() && oldest_active.is_none() {
                    self.diagnostics.protected_release_reject_count += 1;
                    return Err(MpeError::AllVoicesProtected { zone });
                }
                if let Some((_, _, ch)) = oldest_active {
                    return Ok((ch, AllocationReason::StoleActiveVoice));
                }
            }
        }

        self.diagnostics.protected_release_reject_count += 1;
        Err(MpeError::AllVoicesProtected { zone })
    }
}

pub fn verify_snapshot_integrity(snapshot: &MpeEngineSnapshot) -> Result<(), MpeError> {
    if !snapshot.canonical_payload.starts_with("MPE_SPEC_V1\n") {
        return Err(MpeError::SnapshotFormatInvalid {
            detail: String::from("缺少标准版本头标识"),
        });
    }
    if !snapshot.canonical_payload.contains("DIAG:") {
        return Err(MpeError::SnapshotFormatInvalid {
            detail: String::from("缺少诊断统计段落"),
        });
    }
    let actual = compute_fnv1a64(snapshot.canonical_payload.as_bytes());
    if actual != snapshot.checksum_fnv1a64 {
        return Err(MpeError::SnapshotChecksumMismatch {
            expected: snapshot.checksum_fnv1a64,
            actual,
        });
    }
    Ok(())
}

fn validate_channel_number(channel: u8) -> Result<(), MpeError> {
    if !(MIDI_CHANNEL_MIN..=MIDI_CHANNEL_MAX).contains(&channel) {
        return Err(MpeError::InvalidChannel { channel });
    }
    Ok(())
}

fn compute_fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

#[cfg(test)]
mod tests;
