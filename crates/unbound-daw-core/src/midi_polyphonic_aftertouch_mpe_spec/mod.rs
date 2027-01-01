use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIDI_CHANNEL_MAX: u8 = 15;
const MIDI_DATA_MAX: u8 = 127;
const PITCH_BEND_MAX: u16 = 16383;
const PITCH_BEND_CENTER: u16 = 8192;
const MIN_BEND_RANGE_SEMITONES: f64 = 0.0;
const MAX_BEND_RANGE_SEMITONES: f64 = 96.0;
const DEFAULT_MASTER_BEND_RANGE: f64 = 2.0;
const DEFAULT_MEMBER_BEND_RANGE: f64 = 48.0;
const MAX_DEADZONE: f64 = 0.5;
const FNV1A_OFFSET_BASIS: u64 = 14695981039346656037;
const FNV1A_PRIME: u64 = 1099511628211;
const EPSILON: f64 = 1.0e-9;

#[derive(Debug, Clone, PartialEq)]
pub enum PolyAftertouchMpeError {
    InvalidChannel {
        channel: u8,
    },
    InvalidNote {
        note: u8,
    },
    InvalidDataByte {
        label: &'static str,
        value: u8,
    },
    InvalidPitchBend {
        value: u16,
    },
    InvalidMemberCount {
        count: u8,
    },
    OverlappingZones {
        lower_members: u8,
        upper_members: u8,
    },
    InvalidBendRange {
        semitones: f64,
    },
    InvalidNormalizedValue {
        label: &'static str,
        value: f64,
    },
    InvalidMappingRange {
        deadzone: f64,
        input_ceiling: f64,
    },
    InvalidOutputRange {
        floor: f64,
        ceiling: f64,
    },
    ZoneDisabled {
        zone: MpeZoneKind,
    },
    ChannelNotInZone {
        channel: u8,
        zone: MpeZoneKind,
    },
    VoiceLimitReached {
        zone: MpeZoneKind,
    },
    NoteOutOfRange {
        note: u8,
        low: u8,
        high: u8,
    },
}

impl PolyAftertouchMpeError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidChannel { channel } => {
                format!("MIDI 通道号无效：{channel}，允许范围为 0..=15")
            }
            Self::InvalidNote { note } => {
                format!("MIDI 音符号无效：{note}，允许范围为 0..=127")
            }
            Self::InvalidDataByte { label, value } => {
                format!("{label} 数值无效：{value}，允许范围为 0..=127")
            }
            Self::InvalidPitchBend { value } => {
                format!("14 位弯音值无效：{value}，允许范围为 0..=16383")
            }
            Self::InvalidMemberCount { count } => {
                format!("MPE 分区成员通道数无效：{count}，允许范围为 0..=15")
            }
            Self::OverlappingZones {
                lower_members,
                upper_members,
            } => {
                format!(
                    "MPE 下区（{lower_members} 个成员通道）与上区（{upper_members} 个成员通道）发生通道重叠，双区启用时成员总数不得超过 14"
                )
            }
            Self::InvalidBendRange { semitones } => {
                format!("弯音范围半音数无效：{semitones}，必须为有限值且位于 0.0..=96.0")
            }
            Self::InvalidNormalizedValue { label, value } => {
                format!("{label} 归一化数值无效：{value}，必须为有限值且位于 0.0..=1.0")
            }
            Self::InvalidMappingRange {
                deadzone,
                input_ceiling,
            } => {
                format!(
                    "输入映射区间无效：死区={deadzone}，输入上限={input_ceiling}，需满足 0.0 <= 死区 <= 0.5 且 死区 < 输入上限 <= 1.0"
                )
            }
            Self::InvalidOutputRange { floor, ceiling } => {
                format!(
                    "输出映射区间无效：下限={floor}，上限={ceiling}，需满足 0.0 <= 下限 <= 上限 <= 1.0"
                )
            }
            Self::ZoneDisabled { zone } => {
                format!("目标 MPE 分区（{}）当前未启用", zone.label_zh())
            }
            Self::ChannelNotInZone { channel, zone } => {
                format!("MIDI 通道 {channel} 不属于 MPE 分区（{}）", zone.label_zh())
            }
            Self::VoiceLimitReached { zone } => {
                format!("MPE 分区（{}）无可用成员通道且禁止抢占", zone.label_zh())
            }
            Self::NoteOutOfRange { note, low, high } => {
                format!("音符 {note} 超出分区音域范围 {low}..={high}")
            }
        }
    }
}

impl fmt::Display for PolyAftertouchMpeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for PolyAftertouchMpeError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MpeZoneKind {
    Lower,
    Upper,
}

impl MpeZoneKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Lower => "下区",
            Self::Upper => "上区",
        }
    }

    pub fn master_channel(self) -> u8 {
        match self {
            Self::Lower => 0,
            Self::Upper => MIDI_CHANNEL_MAX,
        }
    }

    fn tag(self) -> u8 {
        match self {
            Self::Lower => 1,
            Self::Upper => 2,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MpeZoneConfig {
    pub kind: MpeZoneKind,
    pub member_count: u8,
    pub master_pitch_bend_range_semitones: f64,
    pub member_pitch_bend_range_semitones: f64,
}

impl MpeZoneConfig {
    pub fn new(
        kind: MpeZoneKind,
        member_count: u8,
        master_pitch_bend_range_semitones: f64,
        member_pitch_bend_range_semitones: f64,
    ) -> Result<Self, PolyAftertouchMpeError> {
        let cfg = Self {
            kind,
            member_count,
            master_pitch_bend_range_semitones,
            member_pitch_bend_range_semitones,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn default_lower(member_count: u8) -> Result<Self, PolyAftertouchMpeError> {
        Self::new(
            MpeZoneKind::Lower,
            member_count,
            DEFAULT_MASTER_BEND_RANGE,
            DEFAULT_MEMBER_BEND_RANGE,
        )
    }

    pub fn default_upper(member_count: u8) -> Result<Self, PolyAftertouchMpeError> {
        Self::new(
            MpeZoneKind::Upper,
            member_count,
            DEFAULT_MASTER_BEND_RANGE,
            DEFAULT_MEMBER_BEND_RANGE,
        )
    }

    pub fn disabled(kind: MpeZoneKind) -> Self {
        Self {
            kind,
            member_count: 0,
            master_pitch_bend_range_semitones: DEFAULT_MASTER_BEND_RANGE,
            member_pitch_bend_range_semitones: DEFAULT_MEMBER_BEND_RANGE,
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.member_count > 0
    }

    pub fn master_channel(&self) -> u8 {
        self.kind.master_channel()
    }

    pub fn member_channels(&self) -> Vec<u8> {
        if self.member_count == 0 {
            return Vec::new();
        }
        match self.kind {
            MpeZoneKind::Lower => (1..=self.member_count).collect(),
            MpeZoneKind::Upper => {
                let start = MIDI_CHANNEL_MAX.saturating_sub(self.member_count);
                (start..MIDI_CHANNEL_MAX).collect()
            }
        }
    }

    pub fn is_master_channel(&self, channel: u8) -> bool {
        self.is_enabled() && channel == self.master_channel()
    }

    pub fn is_member_channel(&self, channel: u8) -> bool {
        if !self.is_enabled() {
            return false;
        }
        match self.kind {
            MpeZoneKind::Lower => channel >= 1 && channel <= self.member_count,
            MpeZoneKind::Upper => {
                let start = MIDI_CHANNEL_MAX.saturating_sub(self.member_count);
                channel >= start && channel < MIDI_CHANNEL_MAX
            }
        }
    }

    pub fn validate(&self) -> Result<(), PolyAftertouchMpeError> {
        if self.member_count > MIDI_CHANNEL_MAX {
            return Err(PolyAftertouchMpeError::InvalidMemberCount {
                count: self.member_count,
            });
        }
        validate_bend_range(self.master_pitch_bend_range_semitones)?;
        validate_bend_range(self.member_pitch_bend_range_semitones)?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MpeZoneLayout {
    pub lower: MpeZoneConfig,
    pub upper: MpeZoneConfig,
}

impl MpeZoneLayout {
    pub fn new(lower: MpeZoneConfig, upper: MpeZoneConfig) -> Result<Self, PolyAftertouchMpeError> {
        let layout = Self { lower, upper };
        layout.validate()?;
        Ok(layout)
    }

    pub fn single_lower(member_count: u8) -> Result<Self, PolyAftertouchMpeError> {
        Self::new(
            MpeZoneConfig::default_lower(member_count)?,
            MpeZoneConfig::disabled(MpeZoneKind::Upper),
        )
    }

    pub fn dual_split(
        lower_members: u8,
        upper_members: u8,
    ) -> Result<Self, PolyAftertouchMpeError> {
        Self::new(
            MpeZoneConfig::default_lower(lower_members)?,
            MpeZoneConfig::default_upper(upper_members)?,
        )
    }

    pub fn validate(&self) -> Result<(), PolyAftertouchMpeError> {
        self.lower.validate()?;
        self.upper.validate()?;
        if self.lower.is_enabled() && self.upper.is_enabled() {
            let total_members = self
                .lower
                .member_count
                .saturating_add(self.upper.member_count);
            if total_members > 14 {
                return Err(PolyAftertouchMpeError::OverlappingZones {
                    lower_members: self.lower.member_count,
                    upper_members: self.upper.member_count,
                });
            }
        }
        Ok(())
    }

    pub fn zone(&self, kind: MpeZoneKind) -> &MpeZoneConfig {
        match kind {
            MpeZoneKind::Lower => &self.lower,
            MpeZoneKind::Upper => &self.upper,
        }
    }

    pub fn zone_for_channel(
        &self,
        channel: u8,
    ) -> Result<Option<(MpeZoneKind, bool)>, PolyAftertouchMpeError> {
        validate_channel(channel)?;
        if self.lower.is_master_channel(channel) {
            return Ok(Some((MpeZoneKind::Lower, true)));
        }
        if self.lower.is_member_channel(channel) {
            return Ok(Some((MpeZoneKind::Lower, false)));
        }
        if self.upper.is_master_channel(channel) {
            return Ok(Some((MpeZoneKind::Upper, true)));
        }
        if self.upper.is_member_channel(channel) {
            return Ok(Some((MpeZoneKind::Upper, false)));
        }
        Ok(None)
    }

    pub fn used_channels(&self) -> BTreeSet<u8> {
        let mut set = BTreeSet::new();
        for cfg in [&self.lower, &self.upper] {
            if cfg.is_enabled() {
                set.insert(cfg.master_channel());
                for ch in cfg.member_channels() {
                    set.insert(ch);
                }
            }
        }
        set
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PitchBend14 {
    raw: u16,
}

impl PitchBend14 {
    pub fn center() -> Self {
        Self {
            raw: PITCH_BEND_CENTER,
        }
    }

    pub fn from_raw(raw: u16) -> Result<Self, PolyAftertouchMpeError> {
        if raw > PITCH_BEND_MAX {
            return Err(PolyAftertouchMpeError::InvalidPitchBend { value: raw });
        }
        Ok(Self { raw })
    }

    pub fn from_lsb_msb(lsb: u8, msb: u8) -> Result<Self, PolyAftertouchMpeError> {
        validate_data_byte("弯音 LSB", lsb)?;
        validate_data_byte("弯音 MSB", msb)?;
        let raw = u16::from(lsb) | (u16::from(msb) << 7);
        Self::from_raw(raw)
    }

    pub fn from_normalized(value: f64) -> Result<Self, PolyAftertouchMpeError> {
        if !value.is_finite() || !(-1.0..=1.0).contains(&value) {
            return Err(PolyAftertouchMpeError::InvalidNormalizedValue {
                label: "弯音偏移",
                value,
            });
        }
        let raw = if value >= 0.0 {
            let max_pos = f64::from(PITCH_BEND_MAX - PITCH_BEND_CENTER);
            let offset = (value * max_pos).round();
            PITCH_BEND_CENTER.saturating_add(offset as u16)
        } else {
            let max_neg = f64::from(PITCH_BEND_CENTER);
            let offset = (value.abs() * max_neg).round();
            PITCH_BEND_CENTER.saturating_sub(offset as u16)
        };
        Self::from_raw(raw)
    }

    pub fn raw(self) -> u16 {
        self.raw
    }

    pub fn to_lsb_msb(self) -> (u8, u8) {
        let lsb = (self.raw & 0x7F) as u8;
        let msb = ((self.raw >> 7) & 0x7F) as u8;
        (lsb, msb)
    }

    pub fn to_normalized(self) -> f64 {
        if self.raw >= PITCH_BEND_CENTER {
            let delta = f64::from(self.raw - PITCH_BEND_CENTER);
            let max_pos = f64::from(PITCH_BEND_MAX - PITCH_BEND_CENTER);
            (delta / max_pos).clamp(0.0, 1.0)
        } else {
            let delta = f64::from(PITCH_BEND_CENTER - self.raw);
            let max_neg = f64::from(PITCH_BEND_CENTER);
            -(delta / max_neg).clamp(0.0, 1.0)
        }
    }
}

pub fn semitones_to_pitch_bend(
    semitones: f64,
    range_semitones: f64,
) -> Result<PitchBend14, PolyAftertouchMpeError> {
    if !semitones.is_finite() {
        return Err(PolyAftertouchMpeError::InvalidBendRange { semitones });
    }
    validate_bend_range(range_semitones)?;
    if range_semitones <= EPSILON {
        return Ok(PitchBend14::center());
    }
    let normalized = (semitones / range_semitones).clamp(-1.0, 1.0);
    PitchBend14::from_normalized(normalized)
}

pub fn pitch_bend_to_semitones(
    bend: PitchBend14,
    range_semitones: f64,
) -> Result<f64, PolyAftertouchMpeError> {
    validate_bend_range(range_semitones)?;
    Ok(bend.to_normalized() * range_semitones)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RpnPitchBendSensitivity {
    pub semitones_coarse: u8,
    pub cents_fine: u8,
}

impl RpnPitchBendSensitivity {
    pub fn from_semitones(semitones: f64) -> Result<Self, PolyAftertouchMpeError> {
        validate_bend_range(semitones)?;
        let clamped = semitones.clamp(0.0, f64::from(MIDI_DATA_MAX));
        let coarse = clamped.floor() as u8;
        let frac = clamped - f64::from(coarse);
        let cents = (frac * 100.0).round().clamp(0.0, 99.0) as u8;
        Ok(Self {
            semitones_coarse: coarse.min(MIDI_DATA_MAX),
            cents_fine: cents,
        })
    }

    pub fn to_semitones(self) -> f64 {
        f64::from(self.semitones_coarse) + f64::from(self.cents_fine) / 100.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResponseCurve {
    Linear,
    Convex,
    Concave,
    SCurve,
}

impl ResponseCurve {
    fn apply(self, t: f64) -> f64 {
        let x = t.clamp(0.0, 1.0);
        match self {
            Self::Linear => x,
            Self::Convex => x * x,
            Self::Concave => 1.0 - (1.0 - x) * (1.0 - x),
            Self::SCurve => x * x * (3.0 - 2.0 * x),
        }
    }

    fn tag(self) -> u8 {
        match self {
            Self::Linear => 0,
            Self::Convex => 1,
            Self::Concave => 2,
            Self::SCurve => 3,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AftertouchMappingSpec {
    pub curve: ResponseCurve,
    pub deadzone: f64,
    pub input_ceiling: f64,
    pub output_floor: f64,
    pub output_ceiling: f64,
}

impl AftertouchMappingSpec {
    pub fn identity() -> Self {
        Self {
            curve: ResponseCurve::Linear,
            deadzone: 0.0,
            input_ceiling: 1.0,
            output_floor: 0.0,
            output_ceiling: 1.0,
        }
    }

    pub fn new(
        curve: ResponseCurve,
        deadzone: f64,
        input_ceiling: f64,
        output_floor: f64,
        output_ceiling: f64,
    ) -> Result<Self, PolyAftertouchMpeError> {
        let spec = Self {
            curve,
            deadzone,
            input_ceiling,
            output_floor,
            output_ceiling,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> Result<(), PolyAftertouchMpeError> {
        if !self.deadzone.is_finite()
            || !self.input_ceiling.is_finite()
            || self.deadzone < 0.0
            || self.deadzone > MAX_DEADZONE
            || self.input_ceiling <= self.deadzone
            || self.input_ceiling > 1.0
        {
            return Err(PolyAftertouchMpeError::InvalidMappingRange {
                deadzone: self.deadzone,
                input_ceiling: self.input_ceiling,
            });
        }
        if !self.output_floor.is_finite()
            || !self.output_ceiling.is_finite()
            || self.output_floor < 0.0
            || self.output_ceiling > 1.0
            || self.output_floor > self.output_ceiling
        {
            return Err(PolyAftertouchMpeError::InvalidOutputRange {
                floor: self.output_floor,
                ceiling: self.output_ceiling,
            });
        }
        Ok(())
    }

    pub fn evaluate_normalized(&self, raw: f64) -> Result<f64, PolyAftertouchMpeError> {
        self.validate()?;
        if !raw.is_finite() || !(0.0..=1.0).contains(&raw) {
            return Err(PolyAftertouchMpeError::InvalidNormalizedValue {
                label: "触后压力",
                value: raw,
            });
        }
        if raw <= self.deadzone {
            return Ok(self.output_floor);
        }
        if raw >= self.input_ceiling {
            return Ok(self.output_ceiling);
        }
        let span = self.input_ceiling - self.deadzone;
        let normalized_in = ((raw - self.deadzone) / span).clamp(0.0, 1.0);
        let curved = self.curve.apply(normalized_in);
        let out = self.output_floor + curved * (self.output_ceiling - self.output_floor);
        Ok(out.clamp(0.0, 1.0))
    }

    pub fn map_u7(&self, raw: u8) -> Result<u8, PolyAftertouchMpeError> {
        validate_data_byte("触后压力", raw)?;
        let norm = f64::from(raw) / f64::from(MIDI_DATA_MAX);
        let mapped = self.evaluate_normalized(norm)?;
        Ok((mapped * f64::from(MIDI_DATA_MAX))
            .round()
            .clamp(0.0, 127.0) as u8)
    }

    pub fn build_u7_lut(&self) -> Result<[u8; 128], PolyAftertouchMpeError> {
        self.validate()?;
        let mut lut = [0_u8; 128];
        for (idx, slot) in lut.iter_mut().enumerate() {
            *slot = self.map_u7(idx as u8)?;
        }
        Ok(lut)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceStealPolicy {
    RejectWhenFull,
    OldestNoteOn,
    QuietMostReleased,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelPressureAggregation {
    Max,
    Average,
    LastUpdated,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PerNoteExpressionState {
    pub zone: MpeZoneKind,
    pub note: u8,
    pub channel: u8,
    pub velocity: u8,
    pub pressure: f64,
    pub slide: f64,
    pub pitch_bend_semitones: f64,
    pub note_on_seq: u64,
    pub last_update_tick: u64,
    pub last_update_seq: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MpeChannelExpressionFrame {
    pub zone: MpeZoneKind,
    pub channel: u8,
    pub note: u8,
    pub pitch_bend: PitchBend14,
    pub channel_pressure: u8,
    pub slide_cc74: u8,
    pub tick: u64,
}

#[derive(Debug, Clone)]
pub struct PolyAftertouchMpeRouter {
    layout: MpeZoneLayout,
    pressure_spec: AftertouchMappingSpec,
    slide_spec: AftertouchMappingSpec,
    steal_policy: VoiceStealPolicy,
    active_by_note: BTreeMap<(MpeZoneKind, u8), PerNoteExpressionState>,
    channel_to_note: BTreeMap<u8, (MpeZoneKind, u8)>,
    next_seq: u64,
}

impl PolyAftertouchMpeRouter {
    pub fn new(
        layout: MpeZoneLayout,
        pressure_spec: AftertouchMappingSpec,
        slide_spec: AftertouchMappingSpec,
        steal_policy: VoiceStealPolicy,
    ) -> Result<Self, PolyAftertouchMpeError> {
        layout.validate()?;
        pressure_spec.validate()?;
        slide_spec.validate()?;
        Ok(Self {
            layout,
            pressure_spec,
            slide_spec,
            steal_policy,
            active_by_note: BTreeMap::new(),
            channel_to_note: BTreeMap::new(),
            next_seq: 1,
        })
    }

    pub fn layout(&self) -> &MpeZoneLayout {
        &self.layout
    }

    pub fn active_count(&self) -> usize {
        self.active_by_note.len()
    }

    pub fn note_state(&self, zone: MpeZoneKind, note: u8) -> Option<&PerNoteExpressionState> {
        self.active_by_note.get(&(zone, note))
    }

    pub fn note_by_channel(&self, channel: u8) -> Option<&PerNoteExpressionState> {
        let key = self.channel_to_note.get(&channel)?;
        self.active_by_note.get(key)
    }

    pub fn reset(&mut self) {
        self.active_by_note.clear();
        self.channel_to_note.clear();
        self.next_seq = 1;
    }

    pub fn note_on(
        &mut self,
        zone: MpeZoneKind,
        note: u8,
        velocity: u8,
        tick: u64,
    ) -> Result<u8, PolyAftertouchMpeError> {
        validate_note(note)?;
        validate_data_byte("力度", velocity)?;
        let cfg = self.layout.zone(zone);
        if !cfg.is_enabled() {
            return Err(PolyAftertouchMpeError::ZoneDisabled { zone });
        }

        if self.active_by_note.contains_key(&(zone, note)) {
            let seq = self.alloc_seq();
            if let Some(existing) = self.active_by_note.get_mut(&(zone, note)) {
                existing.velocity = velocity;
                existing.last_update_tick = tick;
                existing.last_update_seq = seq;
                return Ok(existing.channel);
            }
        }

        let channel = self.acquire_channel(zone)?;
        let seq = self.alloc_seq();
        let state = PerNoteExpressionState {
            zone,
            note,
            channel,
            velocity,
            pressure: 0.0,
            slide: 0.5,
            pitch_bend_semitones: 0.0,
            note_on_seq: seq,
            last_update_tick: tick,
            last_update_seq: seq,
        };
        self.channel_to_note.insert(channel, (zone, note));
        self.active_by_note.insert((zone, note), state);
        Ok(channel)
    }

    pub fn note_off(
        &mut self,
        zone: MpeZoneKind,
        note: u8,
    ) -> Result<Option<u8>, PolyAftertouchMpeError> {
        validate_note(note)?;
        if let Some(removed) = self.active_by_note.remove(&(zone, note)) {
            self.channel_to_note.remove(&removed.channel);
            return Ok(Some(removed.channel));
        }
        Ok(None)
    }

    pub fn apply_poly_aftertouch(
        &mut self,
        zone: MpeZoneKind,
        note: u8,
        raw_pressure_u7: u8,
        tick: u64,
    ) -> Result<Option<MpeChannelExpressionFrame>, PolyAftertouchMpeError> {
        validate_note(note)?;
        validate_data_byte("多音触后压力", raw_pressure_u7)?;
        let raw_norm = f64::from(raw_pressure_u7) / f64::from(MIDI_DATA_MAX);
        let mapped = self.pressure_spec.evaluate_normalized(raw_norm)?;
        let seq = self.alloc_seq();
        let bend_range = self.layout.zone(zone).member_pitch_bend_range_semitones;
        let Some(state) = self.active_by_note.get_mut(&(zone, note)) else {
            return Ok(None);
        };
        state.pressure = mapped;
        state.last_update_tick = tick;
        state.last_update_seq = seq;
        build_frame(state, bend_range, tick).map(Some)
    }

    pub fn apply_slide_cc74(
        &mut self,
        zone: MpeZoneKind,
        note: u8,
        raw_slide_u7: u8,
        tick: u64,
    ) -> Result<Option<MpeChannelExpressionFrame>, PolyAftertouchMpeError> {
        validate_note(note)?;
        validate_data_byte("滑移 CC74", raw_slide_u7)?;
        let raw_norm = f64::from(raw_slide_u7) / f64::from(MIDI_DATA_MAX);
        let mapped = self.slide_spec.evaluate_normalized(raw_norm)?;
        let seq = self.alloc_seq();
        let bend_range = self.layout.zone(zone).member_pitch_bend_range_semitones;
        let Some(state) = self.active_by_note.get_mut(&(zone, note)) else {
            return Ok(None);
        };
        state.slide = mapped;
        state.last_update_tick = tick;
        state.last_update_seq = seq;
        build_frame(state, bend_range, tick).map(Some)
    }

    pub fn apply_pitch_bend_semitones(
        &mut self,
        zone: MpeZoneKind,
        note: u8,
        semitones: f64,
        tick: u64,
    ) -> Result<Option<MpeChannelExpressionFrame>, PolyAftertouchMpeError> {
        validate_note(note)?;
        if !semitones.is_finite() {
            return Err(PolyAftertouchMpeError::InvalidBendRange { semitones });
        }
        let bend_range = self.layout.zone(zone).member_pitch_bend_range_semitones;
        let seq = self.alloc_seq();
        let Some(state) = self.active_by_note.get_mut(&(zone, note)) else {
            return Ok(None);
        };
        state.pitch_bend_semitones = semitones.clamp(-bend_range, bend_range);
        state.last_update_tick = tick;
        state.last_update_seq = seq;
        build_frame(state, bend_range, tick).map(Some)
    }

    pub fn fallback_channel_pressure(
        &self,
        zone: MpeZoneKind,
        aggregation: ChannelPressureAggregation,
    ) -> u8 {
        let mut count = 0_u64;
        let mut sum = 0.0_f64;
        let mut max_val = 0.0_f64;
        let mut last_seq = 0_u64;
        let mut last_val = 0.0_f64;

        for ((entry_zone, _), state) in &self.active_by_note {
            if *entry_zone != zone {
                continue;
            }
            count = count.saturating_add(1);
            sum += state.pressure;
            if state.pressure > max_val {
                max_val = state.pressure;
            }
            if state.last_update_seq >= last_seq {
                last_seq = state.last_update_seq;
                last_val = state.pressure;
            }
        }

        if count == 0 {
            return 0;
        }
        let aggregated = match aggregation {
            ChannelPressureAggregation::Max => max_val,
            ChannelPressureAggregation::Average => sum / (count as f64),
            ChannelPressureAggregation::LastUpdated => last_val,
        };
        (aggregated * f64::from(MIDI_DATA_MAX))
            .round()
            .clamp(0.0, 127.0) as u8
    }

    pub fn snapshot_fingerprint(&self) -> u64 {
        let mut hash = FNV1A_OFFSET_BASIS;
        hash = fnv1a_byte(hash, self.layout.lower.member_count);
        hash = fnv1a_u64(
            hash,
            self.layout
                .lower
                .member_pitch_bend_range_semitones
                .to_bits(),
        );
        hash = fnv1a_byte(hash, self.layout.upper.member_count);
        hash = fnv1a_u64(
            hash,
            self.layout
                .upper
                .member_pitch_bend_range_semitones
                .to_bits(),
        );
        hash = fnv1a_byte(hash, self.pressure_spec.curve.tag());
        hash = fnv1a_u64(hash, self.pressure_spec.deadzone.to_bits());
        hash = fnv1a_u64(hash, self.pressure_spec.output_ceiling.to_bits());
        hash = fnv1a_byte(hash, self.slide_spec.curve.tag());
        hash = fnv1a_u64(hash, self.active_by_note.len() as u64);

        for ((zone, note), state) in &self.active_by_note {
            hash = fnv1a_byte(hash, zone.tag());
            hash = fnv1a_byte(hash, *note);
            hash = fnv1a_byte(hash, state.channel);
            hash = fnv1a_byte(hash, state.velocity);
            hash = fnv1a_u64(hash, state.pressure.to_bits());
            hash = fnv1a_u64(hash, state.slide.to_bits());
            hash = fnv1a_u64(hash, state.pitch_bend_semitones.to_bits());
        }
        hash
    }

    fn alloc_seq(&mut self) -> u64 {
        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        seq
    }

    fn acquire_channel(&mut self, zone: MpeZoneKind) -> Result<u8, PolyAftertouchMpeError> {
        let members = self.layout.zone(zone).member_channels();
        for ch in &members {
            if !self.channel_to_note.contains_key(ch) {
                return Ok(*ch);
            }
        }

        let victim_key = match self.steal_policy {
            VoiceStealPolicy::RejectWhenFull => {
                return Err(PolyAftertouchMpeError::VoiceLimitReached { zone });
            }
            VoiceStealPolicy::OldestNoteOn => self
                .active_by_note
                .iter()
                .filter(|((entry_zone, _), _)| *entry_zone == zone)
                .min_by_key(|(_, state)| (state.note_on_seq, state.channel))
                .map(|(key, _)| *key),
            VoiceStealPolicy::QuietMostReleased => self
                .active_by_note
                .iter()
                .filter(|((entry_zone, _), _)| *entry_zone == zone)
                .min_by(|(_, a), (_, b)| {
                    a.pressure
                        .total_cmp(&b.pressure)
                        .then_with(|| a.note_on_seq.cmp(&b.note_on_seq))
                })
                .map(|(key, _)| *key),
        };

        let Some(key) = victim_key else {
            return Err(PolyAftertouchMpeError::VoiceLimitReached { zone });
        };
        let Some(removed) = self.active_by_note.remove(&key) else {
            return Err(PolyAftertouchMpeError::VoiceLimitReached { zone });
        };
        self.channel_to_note.remove(&removed.channel);
        Ok(removed.channel)
    }
}

fn build_frame(
    state: &PerNoteExpressionState,
    member_bend_range: f64,
    tick: u64,
) -> Result<MpeChannelExpressionFrame, PolyAftertouchMpeError> {
    let pitch_bend = semitones_to_pitch_bend(state.pitch_bend_semitones, member_bend_range)?;
    let channel_pressure = (state.pressure * f64::from(MIDI_DATA_MAX))
        .round()
        .clamp(0.0, 127.0) as u8;
    let slide_cc74 = (state.slide * f64::from(MIDI_DATA_MAX))
        .round()
        .clamp(0.0, 127.0) as u8;
    Ok(MpeChannelExpressionFrame {
        zone: state.zone,
        channel: state.channel,
        note: state.note,
        pitch_bend,
        channel_pressure,
        slide_cc74,
        tick,
    })
}

fn validate_channel(channel: u8) -> Result<(), PolyAftertouchMpeError> {
    if channel > MIDI_CHANNEL_MAX {
        return Err(PolyAftertouchMpeError::InvalidChannel { channel });
    }
    Ok(())
}

fn validate_note(note: u8) -> Result<(), PolyAftertouchMpeError> {
    if note > MIDI_DATA_MAX {
        return Err(PolyAftertouchMpeError::InvalidNote { note });
    }
    Ok(())
}

fn validate_data_byte(label: &'static str, value: u8) -> Result<(), PolyAftertouchMpeError> {
    if value > MIDI_DATA_MAX {
        return Err(PolyAftertouchMpeError::InvalidDataByte { label, value });
    }
    Ok(())
}

fn validate_bend_range(semitones: f64) -> Result<(), PolyAftertouchMpeError> {
    if !semitones.is_finite()
        || semitones < MIN_BEND_RANGE_SEMITONES
        || semitones > MAX_BEND_RANGE_SEMITONES
    {
        return Err(PolyAftertouchMpeError::InvalidBendRange { semitones });
    }
    Ok(())
}

fn fnv1a_byte(hash: u64, byte: u8) -> u64 {
    (hash ^ u64::from(byte)).wrapping_mul(FNV1A_PRIME)
}

fn fnv1a_u64(mut hash: u64, value: u64) -> u64 {
    for byte in value.to_le_bytes() {
        hash = fnv1a_byte(hash, byte);
    }
    hash
}

#[cfg(test)]
mod tests;
