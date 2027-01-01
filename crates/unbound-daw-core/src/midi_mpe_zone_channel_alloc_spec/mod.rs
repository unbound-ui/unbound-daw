use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

const MIN_MIDI_CHANNEL: u8 = 0;
const MAX_MIDI_CHANNEL: u8 = 15;
const LOWER_MASTER_CHANNEL: u8 = 0;
const UPPER_MASTER_CHANNEL: u8 = 15;
const MAX_SINGLE_ZONE_MEMBERS: u8 = 15;
const MAX_DUAL_ZONE_TOTAL_MEMBERS: u8 = 14;
const MAX_NOTE: u8 = 127;
const MAX_VELOCITY: u8 = 127;
const MAX_CC74: u8 = 127;
const MAX_PRESSURE: u8 = 127;
const MAX_PITCH_BEND_RAW: u16 = 16383;
const PITCH_BEND_CENTER: u16 = 8192;
const PITCH_BEND_NEG_SPAN: f64 = 8192.0;
const PITCH_BEND_POS_SPAN: f64 = 8191.0;
const MIN_PITCH_BEND_RANGE: u8 = 1;
const MAX_PITCH_BEND_RANGE: u8 = 96;
const FNV1A_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MpeZoneKind {
    Lower,
    Upper,
}

impl MpeZoneKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Lower => "下分区",
            Self::Upper => "上分区",
        }
    }

    pub fn master_channel(self) -> u8 {
        match self {
            Self::Lower => LOWER_MASTER_CHANNEL,
            Self::Upper => UPPER_MASTER_CHANNEL,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StealPolicy {
    Lru,
    LowestVelocity,
    SamePitchReuse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceState {
    Idle,
    Active,
    Released,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MpeAllocError {
    ZoneKindMismatch {
        expected: MpeZoneKind,
        actual: MpeZoneKind,
    },
    MemberCountOutOfRange {
        zone: MpeZoneKind,
        count: u8,
        max: u8,
    },
    ZoneChannelOverlap {
        lower_members: u8,
        upper_members: u8,
    },
    ZoneDisabled {
        zone: MpeZoneKind,
    },
    InvalidChannel {
        channel: u8,
    },
    NotMemberChannel {
        channel: u8,
    },
    ChannelOutOfZone {
        zone: MpeZoneKind,
        channel: u8,
    },
    InvalidNote {
        note: u8,
    },
    InvalidVelocity {
        velocity: u8,
    },
    InvalidPitchBendRaw {
        value: u16,
    },
    InvalidPitchBendRange {
        range: u8,
    },
    InvalidCc74Value {
        value: u8,
    },
    InvalidPressureValue {
        value: u8,
    },
}

impl fmt::Display for MpeAllocError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZoneKindMismatch { expected, actual } => write!(
                f,
                "分区类型不匹配：期望{}，实际为{}",
                expected.label(),
                actual.label()
            ),
            Self::MemberCountOutOfRange { zone, count, max } => write!(
                f,
                "{}成员通道数量越界：{}，允许范围为 0..={}",
                zone.label(),
                count,
                max
            ),
            Self::ZoneChannelOverlap {
                lower_members,
                upper_members,
            } => write!(
                f,
                "上下分区通道重叠：下分区成员 {} 个，上分区成员 {} 个，双分区合计不得超过 {}",
                lower_members, upper_members, MAX_DUAL_ZONE_TOTAL_MEMBERS
            ),
            Self::ZoneDisabled { zone } => write!(f, "{}未启用，无法分配或操作音符", zone.label()),
            Self::InvalidChannel { channel } => write!(
                f,
                "MIDI 通道编号无效：{}，允许范围为 {}..={}",
                channel, MIN_MIDI_CHANNEL, MAX_MIDI_CHANNEL
            ),
            Self::NotMemberChannel { channel } => {
                write!(f, "通道 {} 不是已启用的 MPE 成员通道", channel)
            }
            Self::ChannelOutOfZone { zone, channel } => {
                write!(f, "通道 {} 不属于{}", channel, zone.label())
            }
            Self::InvalidNote { note } => {
                write!(f, "音符编号无效：{}，允许范围为 0..={}", note, MAX_NOTE)
            }
            Self::InvalidVelocity { velocity } => write!(
                f,
                "力度值无效：{}，允许范围为 0..={}",
                velocity, MAX_VELOCITY
            ),
            Self::InvalidPitchBendRaw { value } => write!(
                f,
                "14 位弯音值无效：{}，允许范围为 0..={}",
                value, MAX_PITCH_BEND_RAW
            ),
            Self::InvalidPitchBendRange { range } => write!(
                f,
                "弯音范围无效：{}，允许范围为 {}..={}",
                range, MIN_PITCH_BEND_RANGE, MAX_PITCH_BEND_RANGE
            ),
            Self::InvalidCc74Value { value } => {
                write!(f, "CC74 滑音值无效：{}，允许范围为 0..={}", value, MAX_CC74)
            }
            Self::InvalidPressureValue { value } => write!(
                f,
                "通道压力值无效：{}，允许范围为 0..={}",
                value, MAX_PRESSURE
            ),
        }
    }
}

impl Error for MpeAllocError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ZoneConfig {
    pub kind: MpeZoneKind,
    pub member_count: u8,
    pub master_pitch_bend_range: u8,
    pub member_pitch_bend_range: u8,
    pub default_cc74: u8,
}

impl ZoneConfig {
    pub fn new(
        kind: MpeZoneKind,
        member_count: u8,
        master_pitch_bend_range: u8,
        member_pitch_bend_range: u8,
        default_cc74: u8,
    ) -> Result<Self, MpeAllocError> {
        let cfg = Self {
            kind,
            member_count,
            master_pitch_bend_range,
            member_pitch_bend_range,
            default_cc74,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), MpeAllocError> {
        if self.member_count > MAX_SINGLE_ZONE_MEMBERS {
            return Err(MpeAllocError::MemberCountOutOfRange {
                zone: self.kind,
                count: self.member_count,
                max: MAX_SINGLE_ZONE_MEMBERS,
            });
        }
        if self.master_pitch_bend_range < MIN_PITCH_BEND_RANGE
            || self.master_pitch_bend_range > MAX_PITCH_BEND_RANGE
        {
            return Err(MpeAllocError::InvalidPitchBendRange {
                range: self.master_pitch_bend_range,
            });
        }
        if self.member_pitch_bend_range < MIN_PITCH_BEND_RANGE
            || self.member_pitch_bend_range > MAX_PITCH_BEND_RANGE
        {
            return Err(MpeAllocError::InvalidPitchBendRange {
                range: self.member_pitch_bend_range,
            });
        }
        if self.default_cc74 > MAX_CC74 {
            return Err(MpeAllocError::InvalidCc74Value {
                value: self.default_cc74,
            });
        }
        Ok(())
    }

    pub fn is_enabled(&self) -> bool {
        self.member_count > 0
    }

    pub fn master_channel(&self) -> u8 {
        self.kind.master_channel()
    }

    pub fn member_range(&self) -> Option<(u8, u8)> {
        if self.member_count == 0 {
            return None;
        }
        match self.kind {
            MpeZoneKind::Lower => Some((1, self.member_count)),
            MpeZoneKind::Upper => Some((UPPER_MASTER_CHANNEL - self.member_count, 14)),
        }
    }

    pub fn contains_master(&self, channel: u8) -> bool {
        self.is_enabled() && channel == self.master_channel()
    }

    pub fn contains_member(&self, channel: u8) -> bool {
        match self.member_range() {
            Some((start, end)) => channel >= start && channel <= end,
            None => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MpeZoneLayout {
    pub lower: ZoneConfig,
    pub upper: ZoneConfig,
}

impl MpeZoneLayout {
    pub fn new(lower: ZoneConfig, upper: ZoneConfig) -> Result<Self, MpeAllocError> {
        let layout = Self { lower, upper };
        layout.validate()?;
        Ok(layout)
    }

    pub fn validate(&self) -> Result<(), MpeAllocError> {
        if self.lower.kind != MpeZoneKind::Lower {
            return Err(MpeAllocError::ZoneKindMismatch {
                expected: MpeZoneKind::Lower,
                actual: self.lower.kind,
            });
        }
        if self.upper.kind != MpeZoneKind::Upper {
            return Err(MpeAllocError::ZoneKindMismatch {
                expected: MpeZoneKind::Upper,
                actual: self.upper.kind,
            });
        }
        self.lower.validate()?;
        self.upper.validate()?;
        if self.lower.is_enabled() && self.upper.is_enabled() {
            let total = u16::from(self.lower.member_count) + u16::from(self.upper.member_count);
            if total > u16::from(MAX_DUAL_ZONE_TOTAL_MEMBERS) {
                return Err(MpeAllocError::ZoneChannelOverlap {
                    lower_members: self.lower.member_count,
                    upper_members: self.upper.member_count,
                });
            }
        }
        Ok(())
    }

    pub fn zone_config(&self, zone: MpeZoneKind) -> &ZoneConfig {
        match zone {
            MpeZoneKind::Lower => &self.lower,
            MpeZoneKind::Upper => &self.upper,
        }
    }

    pub fn zone_for_channel(&self, channel: u8) -> Option<(MpeZoneKind, bool)> {
        if self.lower.contains_master(channel) {
            return Some((MpeZoneKind::Lower, true));
        }
        if self.upper.contains_master(channel) {
            return Some((MpeZoneKind::Upper, true));
        }
        if self.lower.contains_member(channel) {
            return Some((MpeZoneKind::Lower, false));
        }
        if self.upper.contains_member(channel) {
            return Some((MpeZoneKind::Upper, false));
        }
        None
    }

    pub fn is_member_channel(&self, zone: MpeZoneKind, channel: u8) -> bool {
        self.zone_config(zone).contains_member(channel)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MemberChannelState {
    pub channel: u8,
    pub zone: MpeZoneKind,
    pub state: VoiceState,
    pub note: Option<u8>,
    pub velocity: u8,
    pub note_on_seq: u64,
    pub last_touch_seq: u64,
    pub pitch_bend_raw: u16,
    pub pitch_bend_semitones: f64,
    pub cc74_slide: u8,
    pub cc74_normalized: f64,
    pub channel_pressure: u8,
}

impl MemberChannelState {
    fn new_idle(channel: u8, zone: MpeZoneKind, default_cc74: u8) -> Self {
        Self {
            channel,
            zone,
            state: VoiceState::Idle,
            note: None,
            velocity: 0,
            note_on_seq: 0,
            last_touch_seq: 0,
            pitch_bend_raw: PITCH_BEND_CENTER,
            pitch_bend_semitones: 0.0,
            cc74_slide: default_cc74,
            cc74_normalized: normalize_cc74(default_cc74),
            channel_pressure: 0,
        }
    }

    fn reset_expression(&mut self, default_cc74: u8) {
        self.pitch_bend_raw = PITCH_BEND_CENTER;
        self.pitch_bend_semitones = 0.0;
        self.cc74_slide = default_cc74;
        self.cc74_normalized = normalize_cc74(default_cc74);
        self.channel_pressure = 0;
    }

    fn reset_to_idle(&mut self, default_cc74: u8) {
        self.state = VoiceState::Idle;
        self.note = None;
        self.velocity = 0;
        self.note_on_seq = 0;
        self.last_touch_seq = 0;
        self.reset_expression(default_cc74);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AllocationOutcome {
    pub channel: u8,
    pub zone: MpeZoneKind,
    pub stolen_note: Option<u8>,
    pub reused_same_pitch: bool,
    pub reset_applied: bool,
}

#[derive(Debug, Clone)]
pub struct MpeZoneChannelAllocator {
    layout: MpeZoneLayout,
    policy: StealPolicy,
    seq: u64,
    channels: BTreeMap<u8, MemberChannelState>,
}

impl MpeZoneChannelAllocator {
    pub fn new(layout: MpeZoneLayout, policy: StealPolicy) -> Result<Self, MpeAllocError> {
        layout.validate()?;
        let channels = build_channel_map(&layout);
        Ok(Self {
            layout,
            policy,
            seq: 0,
            channels,
        })
    }

    pub fn layout(&self) -> &MpeZoneLayout {
        &self.layout
    }

    pub fn policy(&self) -> StealPolicy {
        self.policy
    }

    pub fn set_policy(&mut self, policy: StealPolicy) {
        self.policy = policy;
    }

    pub fn allocate_note(
        &mut self,
        zone: MpeZoneKind,
        note: u8,
        velocity: u8,
    ) -> Result<AllocationOutcome, MpeAllocError> {
        if note > MAX_NOTE {
            return Err(MpeAllocError::InvalidNote { note });
        }
        if velocity > MAX_VELOCITY {
            return Err(MpeAllocError::InvalidVelocity { velocity });
        }
        let cfg = *self.layout.zone_config(zone);
        if !cfg.is_enabled() {
            return Err(MpeAllocError::ZoneDisabled { zone });
        }
        let (target_ch, stolen_note, reused_same_pitch, reset_applied) =
            self.select_channel(zone, note)?;
        self.seq = self.seq.saturating_add(1);
        let stamp = self.seq;
        let entry = self
            .channels
            .get_mut(&target_ch)
            .ok_or(MpeAllocError::ChannelOutOfZone {
                zone,
                channel: target_ch,
            })?;
        entry.reset_expression(cfg.default_cc74);
        entry.state = VoiceState::Active;
        entry.note = Some(note);
        entry.velocity = velocity;
        entry.note_on_seq = stamp;
        entry.last_touch_seq = stamp;
        Ok(AllocationOutcome {
            channel: target_ch,
            zone,
            stolen_note,
            reused_same_pitch,
            reset_applied,
        })
    }

    pub fn release_note(
        &mut self,
        zone: MpeZoneKind,
        note: u8,
    ) -> Result<Option<u8>, MpeAllocError> {
        if note > MAX_NOTE {
            return Err(MpeAllocError::InvalidNote { note });
        }
        let cfg = *self.layout.zone_config(zone);
        if !cfg.is_enabled() {
            return Err(MpeAllocError::ZoneDisabled { zone });
        }
        let matched = self
            .channels
            .values()
            .filter(|st| st.zone == zone && st.state == VoiceState::Active && st.note == Some(note))
            .min_by_key(|st| (st.note_on_seq, st.channel))
            .map(|st| st.channel);
        if let Some(ch) = matched {
            self.seq = self.seq.saturating_add(1);
            let stamp = self.seq;
            if let Some(st) = self.channels.get_mut(&ch) {
                st.state = VoiceState::Released;
                st.last_touch_seq = stamp;
                st.reset_expression(cfg.default_cc74);
            }
            return Ok(Some(ch));
        }
        Ok(None)
    }

    pub fn release_channel(&mut self, channel: u8) -> Result<(), MpeAllocError> {
        self.validate_member_channel(channel)?;
        let zone = self
            .channels
            .get(&channel)
            .map(|st| st.zone)
            .ok_or(MpeAllocError::NotMemberChannel { channel })?;
        let default_cc74 = self.layout.zone_config(zone).default_cc74;
        self.seq = self.seq.saturating_add(1);
        let stamp = self.seq;
        let entry = self
            .channels
            .get_mut(&channel)
            .ok_or(MpeAllocError::NotMemberChannel { channel })?;
        entry.reset_to_idle(default_cc74);
        entry.last_touch_seq = stamp;
        Ok(())
    }

    pub fn set_pitch_bend(&mut self, channel: u8, raw_14bit: u16) -> Result<f64, MpeAllocError> {
        if raw_14bit > MAX_PITCH_BEND_RAW {
            return Err(MpeAllocError::InvalidPitchBendRaw { value: raw_14bit });
        }
        self.validate_member_channel(channel)?;
        let zone = self
            .channels
            .get(&channel)
            .map(|st| st.zone)
            .ok_or(MpeAllocError::NotMemberChannel { channel })?;
        let range = self.layout.zone_config(zone).member_pitch_bend_range;
        let semitones = pitch_bend_raw_to_semitones(raw_14bit, range);
        self.seq = self.seq.saturating_add(1);
        let stamp = self.seq;
        let entry = self
            .channels
            .get_mut(&channel)
            .ok_or(MpeAllocError::NotMemberChannel { channel })?;
        entry.pitch_bend_raw = raw_14bit;
        entry.pitch_bend_semitones = semitones;
        entry.last_touch_seq = stamp;
        Ok(semitones)
    }

    pub fn set_cc74_slide(&mut self, channel: u8, value: u8) -> Result<f64, MpeAllocError> {
        if value > MAX_CC74 {
            return Err(MpeAllocError::InvalidCc74Value { value });
        }
        self.validate_member_channel(channel)?;
        let norm = normalize_cc74(value);
        self.seq = self.seq.saturating_add(1);
        let stamp = self.seq;
        let entry = self
            .channels
            .get_mut(&channel)
            .ok_or(MpeAllocError::NotMemberChannel { channel })?;
        entry.cc74_slide = value;
        entry.cc74_normalized = norm;
        entry.last_touch_seq = stamp;
        Ok(norm)
    }

    pub fn set_channel_pressure(&mut self, channel: u8, value: u8) -> Result<(), MpeAllocError> {
        if value > MAX_PRESSURE {
            return Err(MpeAllocError::InvalidPressureValue { value });
        }
        self.validate_member_channel(channel)?;
        self.seq = self.seq.saturating_add(1);
        let stamp = self.seq;
        let entry = self
            .channels
            .get_mut(&channel)
            .ok_or(MpeAllocError::NotMemberChannel { channel })?;
        entry.channel_pressure = value;
        entry.last_touch_seq = stamp;
        Ok(())
    }

    pub fn channel_state(&self, channel: u8) -> Result<&MemberChannelState, MpeAllocError> {
        self.validate_member_channel(channel)?;
        self.channels
            .get(&channel)
            .ok_or(MpeAllocError::NotMemberChannel { channel })
    }

    pub fn active_count(&self, zone: MpeZoneKind) -> usize {
        self.channels
            .values()
            .filter(|st| st.zone == zone && st.state == VoiceState::Active)
            .count()
    }

    pub fn idle_count(&self, zone: MpeZoneKind) -> usize {
        self.channels
            .values()
            .filter(|st| st.zone == zone && st.state == VoiceState::Idle)
            .count()
    }

    pub fn reset_channel(&mut self, channel: u8) -> Result<(), MpeAllocError> {
        self.validate_member_channel(channel)?;
        let zone = self
            .channels
            .get(&channel)
            .map(|st| st.zone)
            .ok_or(MpeAllocError::NotMemberChannel { channel })?;
        let default_cc74 = self.layout.zone_config(zone).default_cc74;
        if let Some(entry) = self.channels.get_mut(&channel) {
            entry.reset_to_idle(default_cc74);
        }
        Ok(())
    }

    pub fn reset_zone(&mut self, zone: MpeZoneKind) -> Result<(), MpeAllocError> {
        let cfg = *self.layout.zone_config(zone);
        if !cfg.is_enabled() {
            return Err(MpeAllocError::ZoneDisabled { zone });
        }
        for entry in self.channels.values_mut() {
            if entry.zone == zone {
                entry.reset_to_idle(cfg.default_cc74);
            }
        }
        Ok(())
    }

    pub fn reset_all(&mut self) {
        for entry in self.channels.values_mut() {
            let default_cc74 = self.layout.zone_config(entry.zone).default_cc74;
            entry.reset_to_idle(default_cc74);
        }
        self.seq = 0;
    }

    pub fn reconfigure_layout(&mut self, layout: MpeZoneLayout) -> Result<(), MpeAllocError> {
        layout.validate()?;
        self.layout = layout;
        self.seq = 0;
        self.channels = build_channel_map(&self.layout);
        Ok(())
    }

    pub fn update_pitch_bend_range(
        &mut self,
        zone: MpeZoneKind,
        member_range: u8,
    ) -> Result<(), MpeAllocError> {
        if member_range < MIN_PITCH_BEND_RANGE || member_range > MAX_PITCH_BEND_RANGE {
            return Err(MpeAllocError::InvalidPitchBendRange {
                range: member_range,
            });
        }
        match zone {
            MpeZoneKind::Lower => self.layout.lower.member_pitch_bend_range = member_range,
            MpeZoneKind::Upper => self.layout.upper.member_pitch_bend_range = member_range,
        }
        for entry in self.channels.values_mut() {
            if entry.zone == zone {
                entry.pitch_bend_semitones =
                    pitch_bend_raw_to_semitones(entry.pitch_bend_raw, member_range);
            }
        }
        Ok(())
    }

    pub fn state_digest(&self) -> u64 {
        let mut h = FNV1A_OFFSET;
        h = fnv_byte(h, self.layout.lower.member_count);
        h = fnv_byte(h, self.layout.upper.member_count);
        h = fnv_byte(h, self.layout.lower.member_pitch_bend_range);
        h = fnv_byte(h, self.layout.upper.member_pitch_bend_range);
        let policy_tag = match self.policy {
            StealPolicy::Lru => 1,
            StealPolicy::LowestVelocity => 2,
            StealPolicy::SamePitchReuse => 3,
        };
        h = fnv_byte(h, policy_tag);
        for st in self.channels.values() {
            h = fnv_byte(h, st.channel);
            let zone_tag = match st.zone {
                MpeZoneKind::Lower => 0,
                MpeZoneKind::Upper => 1,
            };
            h = fnv_byte(h, zone_tag);
            let state_tag = match st.state {
                VoiceState::Idle => 0,
                VoiceState::Active => 1,
                VoiceState::Released => 2,
            };
            h = fnv_byte(h, state_tag);
            h = fnv_byte(h, st.note.unwrap_or(255));
            h = fnv_byte(h, st.velocity);
            for b in st.pitch_bend_raw.to_le_bytes() {
                h = fnv_byte(h, b);
            }
            h = fnv_byte(h, st.cc74_slide);
            h = fnv_byte(h, st.channel_pressure);
        }
        h
    }

    fn validate_member_channel(&self, channel: u8) -> Result<(), MpeAllocError> {
        if channel > MAX_MIDI_CHANNEL {
            return Err(MpeAllocError::InvalidChannel { channel });
        }
        if !self.channels.contains_key(&channel) {
            return Err(MpeAllocError::NotMemberChannel { channel });
        }
        Ok(())
    }

    fn select_channel(
        &self,
        zone: MpeZoneKind,
        note: u8,
    ) -> Result<(u8, Option<u8>, bool, bool), MpeAllocError> {
        if self.policy == StealPolicy::SamePitchReuse {
            if let Some(st) = self
                .channels
                .values()
                .filter(|st| {
                    st.zone == zone && st.note == Some(note) && st.state != VoiceState::Idle
                })
                .min_by_key(|st| (st.last_touch_seq, st.channel))
            {
                return Ok((st.channel, st.note, true, true));
            }
        }
        if let Some(st) = self
            .channels
            .values()
            .filter(|st| st.zone == zone && st.state == VoiceState::Idle)
            .min_by_key(|st| (st.last_touch_seq, st.channel))
        {
            return Ok((st.channel, None, false, true));
        }
        if let Some(st) = self
            .channels
            .values()
            .filter(|st| st.zone == zone && st.state == VoiceState::Released)
            .min_by_key(|st| (st.last_touch_seq, st.channel))
        {
            return Ok((st.channel, st.note, false, true));
        }
        let victim = match self.policy {
            StealPolicy::Lru | StealPolicy::SamePitchReuse => self
                .channels
                .values()
                .filter(|st| st.zone == zone)
                .min_by_key(|st| (st.last_touch_seq, st.note_on_seq, st.channel)),
            StealPolicy::LowestVelocity => self
                .channels
                .values()
                .filter(|st| st.zone == zone)
                .min_by_key(|st| (st.velocity, st.last_touch_seq, st.channel)),
        }
        .ok_or(MpeAllocError::ZoneDisabled { zone })?;
        Ok((victim.channel, victim.note, false, true))
    }
}

fn build_channel_map(layout: &MpeZoneLayout) -> BTreeMap<u8, MemberChannelState> {
    let mut map = BTreeMap::new();
    if let Some((start, end)) = layout.lower.member_range() {
        for ch in start..=end {
            map.insert(
                ch,
                MemberChannelState::new_idle(ch, MpeZoneKind::Lower, layout.lower.default_cc74),
            );
        }
    }
    if let Some((start, end)) = layout.upper.member_range() {
        for ch in start..=end {
            map.insert(
                ch,
                MemberChannelState::new_idle(ch, MpeZoneKind::Upper, layout.upper.default_cc74),
            );
        }
    }
    map
}

fn normalize_cc74(value: u8) -> f64 {
    f64::from(value) / f64::from(MAX_CC74)
}

fn pitch_bend_raw_to_semitones(raw_14bit: u16, range: u8) -> f64 {
    let range_f = f64::from(range);
    if raw_14bit >= PITCH_BEND_CENTER {
        let delta = f64::from(raw_14bit - PITCH_BEND_CENTER);
        (delta / PITCH_BEND_POS_SPAN) * range_f
    } else {
        let delta = f64::from(PITCH_BEND_CENTER - raw_14bit);
        -(delta / PITCH_BEND_NEG_SPAN) * range_f
    }
}

fn fnv_byte(mut hash: u64, byte: u8) -> u64 {
    hash ^= u64::from(byte);
    hash.wrapping_mul(FNV1A_PRIME)
}

#[cfg(test)]
mod tests;
