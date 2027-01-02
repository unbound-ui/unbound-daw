use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MpeZoneKind {
    Lower,
    Upper,
}

impl MpeZoneKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            MpeZoneKind::Lower => "下分区",
            MpeZoneKind::Upper => "上分区",
        }
    }

    pub fn master_channel_index(self) -> u8 {
        match self {
            MpeZoneKind::Lower => 0,
            MpeZoneKind::Upper => 15,
        }
    }

    pub fn master_channel_number(self) -> u8 {
        self.master_channel_index() + 1
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AllocationStrategy {
    LeastUsedRoundRobin,
    SamePitchReuse,
    OldestReleasedReuse,
    LowestChannelFirst,
    StealOldestActive,
}

impl AllocationStrategy {
    pub fn label_zh(self) -> &'static str {
        match self {
            AllocationStrategy::LeastUsedRoundRobin => "最少使用轮询",
            AllocationStrategy::SamePitchReuse => "同音高复用",
            AllocationStrategy::OldestReleasedReuse => "最早释放复用",
            AllocationStrategy::LowestChannelFirst => "低通道号优先",
            AllocationStrategy::StealOldestActive => "抢占最早活动音符",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteLifecycle {
    Active,
    Sustained,
    Releasing,
    Free,
}

impl NoteLifecycle {
    pub fn label_zh(self) -> &'static str {
        match self {
            NoteLifecycle::Active => "发声中",
            NoteLifecycle::Sustained => "延音保持",
            NoteLifecycle::Releasing => "释放中",
            NoteLifecycle::Free => "已释放",
        }
    }

    pub fn is_sounding(self) -> bool {
        matches!(self, NoteLifecycle::Active | NoteLifecycle::Sustained)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MpeError {
    InvalidMemberChannelCount {
        zone: MpeZoneKind,
        count: u8,
    },
    OverlappingZones {
        lower_members: u8,
        upper_members: u8,
    },
    InvalidPitchBendRange {
        semitones: u8,
    },
    InvalidPitchBendRaw {
        raw: u16,
    },
    InvalidMidiChannel {
        channel: u8,
    },
    InvalidMidiNote {
        pitch: u8,
    },
    InvalidMidiVelocity {
        velocity: u8,
    },
    InvalidControlValue {
        value: u8,
    },
    ZoneInactive {
        zone: MpeZoneKind,
    },
    ChannelNotInMemberPool {
        channel: u8,
    },
    ChannelExhausted {
        zone: MpeZoneKind,
    },
    NoteNotFound {
        note_id: u64,
    },
    NonMonotonicTick {
        current: u64,
        incoming: u64,
    },
    InvalidNoteTransition {
        from: NoteLifecycle,
        to: NoteLifecycle,
    },
}

impl MpeError {
    pub fn message_zh(&self) -> String {
        match self {
            MpeError::InvalidMemberChannelCount { zone, count } => {
                format!(
                    "{}成员通道数量非法：{}（合法范围 0..=15）",
                    zone.label_zh(),
                    count
                )
            }
            MpeError::OverlappingZones {
                lower_members,
                upper_members,
            } => format!(
                "上下分区成员通道重叠：下分区 {} 个与上分区 {} 个超出可用成员容量",
                lower_members, upper_members
            ),
            MpeError::InvalidPitchBendRange { semitones } => {
                format!("弯音范围非法：{} 半音（合法范围 0..=96）", semitones)
            }
            MpeError::InvalidPitchBendRaw { raw } => {
                format!("14 位弯音原始值非法：{}（合法范围 0..=16383）", raw)
            }
            MpeError::InvalidMidiChannel { channel } => {
                format!("MIDI 通道索引非法：{}（合法范围 0..=15）", channel)
            }
            MpeError::InvalidMidiNote { pitch } => {
                format!("MIDI 音高非法：{}（合法范围 0..=127）", pitch)
            }
            MpeError::InvalidMidiVelocity { velocity } => {
                format!("MIDI 力度非法：{}（合法范围 1..=127）", velocity)
            }
            MpeError::InvalidControlValue { value } => {
                format!("MIDI 控制器数值非法：{}（合法范围 0..=127）", value)
            }
            MpeError::ZoneInactive { zone } => {
                format!("{}当前未启用", zone.label_zh())
            }
            MpeError::ChannelNotInMemberPool { channel } => {
                format!("通道 {} 不属于任何活动 MPE 分区的成员通道池", channel + 1)
            }
            MpeError::ChannelExhausted { zone } => {
                format!(
                    "{}成员通道池已耗尽，无法为新音符分配独立通道",
                    zone.label_zh()
                )
            }
            MpeError::NoteNotFound { note_id } => {
                format!("未找到音符编号：{}", note_id)
            }
            MpeError::NonMonotonicTick { current, incoming } => {
                format!("时间戳非单调递增：当前 {}，收到 {}", current, incoming)
            }
            MpeError::InvalidNoteTransition { from, to } => {
                format!(
                    "音符生命周期状态迁移非法：{} -> {}",
                    from.label_zh(),
                    to.label_zh()
                )
            }
        }
    }
}

impl fmt::Display for MpeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PitchBend14 {
    raw: u16,
}

impl PitchBend14 {
    pub fn center() -> Self {
        Self { raw: 8192 }
    }

    pub fn from_raw(raw: u16) -> Result<Self, MpeError> {
        if raw > 16383 {
            return Err(MpeError::InvalidPitchBendRaw { raw });
        }
        Ok(Self { raw })
    }

    pub fn from_signed(offset: i16) -> Self {
        let clamped = offset.clamp(-8192, 8191) as i32;
        Self {
            raw: (clamped + 8192) as u16,
        }
    }

    pub fn from_normalized(value: f64) -> Self {
        if !value.is_finite() {
            return Self::center();
        }
        let clamped = value.clamp(-1.0, 1.0);
        let scaled = if clamped >= 0.0 {
            8192.0 + clamped * 8191.0
        } else {
            8192.0 + clamped * 8192.0
        };
        Self {
            raw: scaled.round().clamp(0.0, 16383.0) as u16,
        }
    }

    pub fn from_semitones(offset_semitones: f64, range_semitones: u8) -> Result<Self, MpeError> {
        if range_semitones > 96 {
            return Err(MpeError::InvalidPitchBendRange {
                semitones: range_semitones,
            });
        }
        if range_semitones == 0 || !offset_semitones.is_finite() {
            return Ok(Self::center());
        }
        let normalized = offset_semitones / (range_semitones as f64);
        Ok(Self::from_normalized(normalized))
    }

    pub fn raw(self) -> u16 {
        self.raw
    }

    pub fn signed_offset(self) -> i16 {
        (self.raw as i32 - 8192) as i16
    }

    pub fn normalized(self) -> f64 {
        let signed = self.signed_offset() as f64;
        if signed >= 0.0 {
            signed / 8191.0
        } else {
            signed / 8192.0
        }
    }

    pub fn to_semitones(self, range_semitones: u8) -> f64 {
        self.normalized() * (range_semitones as f64)
    }

    pub fn to_cents(self, range_semitones: u8) -> f64 {
        self.to_semitones(range_semitones) * 100.0
    }

    pub fn lsb_msb(self) -> (u8, u8) {
        ((self.raw & 0x7F) as u8, ((self.raw >> 7) & 0x7F) as u8)
    }

    pub fn from_lsb_msb(lsb: u8, msb: u8) -> Result<Self, MpeError> {
        if lsb > 127 || msb > 127 {
            let raw = ((msb as u16) << 7) | (lsb as u16);
            return Err(MpeError::InvalidPitchBendRaw { raw });
        }
        Self::from_raw(((msb as u16) << 7) | (lsb as u16))
    }
}

impl Default for PitchBend14 {
    fn default() -> Self {
        Self::center()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiMessage3 {
    pub status: u8,
    pub data1: u8,
    pub data2: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MpeZoneConfig {
    pub kind: MpeZoneKind,
    pub member_channel_count: u8,
    pub master_pitch_bend_range_semitones: u8,
    pub member_pitch_bend_range_semitones: u8,
}

impl MpeZoneConfig {
    pub fn new(
        kind: MpeZoneKind,
        member_channel_count: u8,
        master_pitch_bend_range_semitones: u8,
        member_pitch_bend_range_semitones: u8,
    ) -> Result<Self, MpeError> {
        let cfg = Self {
            kind,
            member_channel_count,
            master_pitch_bend_range_semitones,
            member_pitch_bend_range_semitones,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn default_lower(member_channel_count: u8) -> Result<Self, MpeError> {
        Self::new(MpeZoneKind::Lower, member_channel_count, 2, 48)
    }

    pub fn default_upper(member_channel_count: u8) -> Result<Self, MpeError> {
        Self::new(MpeZoneKind::Upper, member_channel_count, 2, 48)
    }

    pub fn validate(&self) -> Result<(), MpeError> {
        if self.member_channel_count > 15 {
            return Err(MpeError::InvalidMemberChannelCount {
                zone: self.kind,
                count: self.member_channel_count,
            });
        }
        if self.master_pitch_bend_range_semitones > 96 {
            return Err(MpeError::InvalidPitchBendRange {
                semitones: self.master_pitch_bend_range_semitones,
            });
        }
        if self.member_pitch_bend_range_semitones > 96 {
            return Err(MpeError::InvalidPitchBendRange {
                semitones: self.member_pitch_bend_range_semitones,
            });
        }
        Ok(())
    }

    pub fn is_active(&self) -> bool {
        self.member_channel_count > 0
    }

    pub fn member_channels(&self) -> Vec<u8> {
        let mut channels = Vec::with_capacity(self.member_channel_count as usize);
        match self.kind {
            MpeZoneKind::Lower => {
                for offset in 1..=self.member_channel_count {
                    channels.push(offset);
                }
            }
            MpeZoneKind::Upper => {
                for offset in 1..=self.member_channel_count {
                    channels.push(15 - offset);
                }
            }
        }
        channels
    }

    pub fn contains_member(&self, channel: u8) -> bool {
        if !self.is_active() {
            return false;
        }
        match self.kind {
            MpeZoneKind::Lower => channel >= 1 && channel <= self.member_channel_count,
            MpeZoneKind::Upper => channel <= 14 && channel >= 15 - self.member_channel_count,
        }
    }

    pub fn mcm_rpn_messages(&self) -> Vec<MidiMessage3> {
        let cc_status = 0xB0 | self.kind.master_channel_index();
        vec![
            MidiMessage3 {
                status: cc_status,
                data1: 101,
                data2: 0,
            },
            MidiMessage3 {
                status: cc_status,
                data1: 100,
                data2: 6,
            },
            MidiMessage3 {
                status: cc_status,
                data1: 6,
                data2: self.member_channel_count,
            },
            MidiMessage3 {
                status: cc_status,
                data1: 38,
                data2: 0,
            },
        ]
    }

    pub fn pitch_bend_sensitivity_rpn(&self, is_master: bool) -> Vec<MidiMessage3> {
        let target_channel = if is_master {
            self.kind.master_channel_index()
        } else {
            self.member_channels()
                .into_iter()
                .next()
                .unwrap_or(self.kind.master_channel_index())
        };
        let semitones = if is_master {
            self.master_pitch_bend_range_semitones
        } else {
            self.member_pitch_bend_range_semitones
        };
        let cc_status = 0xB0 | target_channel;
        vec![
            MidiMessage3 {
                status: cc_status,
                data1: 101,
                data2: 0,
            },
            MidiMessage3 {
                status: cc_status,
                data1: 100,
                data2: 0,
            },
            MidiMessage3 {
                status: cc_status,
                data1: 6,
                data2: semitones,
            },
            MidiMessage3 {
                status: cc_status,
                data1: 38,
                data2: 0,
            },
        ]
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MpeZoneLayout {
    pub lower: Option<MpeZoneConfig>,
    pub upper: Option<MpeZoneConfig>,
}

impl MpeZoneLayout {
    pub fn single_lower(member_channel_count: u8) -> Result<Self, MpeError> {
        let lower = MpeZoneConfig::default_lower(member_channel_count)?;
        let layout = Self {
            lower: Some(lower),
            upper: None,
        };
        layout.validate()?;
        Ok(layout)
    }

    pub fn single_upper(member_channel_count: u8) -> Result<Self, MpeError> {
        let upper = MpeZoneConfig::default_upper(member_channel_count)?;
        let layout = Self {
            lower: None,
            upper: Some(upper),
        };
        layout.validate()?;
        Ok(layout)
    }

    pub fn dual(lower_members: u8, upper_members: u8) -> Result<Self, MpeError> {
        let lower = MpeZoneConfig::default_lower(lower_members)?;
        let upper = MpeZoneConfig::default_upper(upper_members)?;
        let layout = Self {
            lower: if lower.is_active() { Some(lower) } else { None },
            upper: if upper.is_active() { Some(upper) } else { None },
        };
        layout.validate()?;
        Ok(layout)
    }

    pub fn validate(&self) -> Result<(), MpeError> {
        let mut lower_count: u8 = 0;
        let mut upper_count: u8 = 0;
        if let Some(ref lower) = self.lower {
            if lower.kind != MpeZoneKind::Lower {
                return Err(MpeError::InvalidMemberChannelCount {
                    zone: MpeZoneKind::Lower,
                    count: lower.member_channel_count,
                });
            }
            lower.validate()?;
            lower_count = lower.member_channel_count;
        }
        if let Some(ref upper) = self.upper {
            if upper.kind != MpeZoneKind::Upper {
                return Err(MpeError::InvalidMemberChannelCount {
                    zone: MpeZoneKind::Upper,
                    count: upper.member_channel_count,
                });
            }
            upper.validate()?;
            upper_count = upper.member_channel_count;
        }
        if lower_count > 0 && upper_count > 0 && (lower_count as u16 + upper_count as u16) > 14 {
            return Err(MpeError::OverlappingZones {
                lower_members: lower_count,
                upper_members: upper_count,
            });
        }
        Ok(())
    }

    pub fn zone_config(&self, kind: MpeZoneKind) -> Option<&MpeZoneConfig> {
        match kind {
            MpeZoneKind::Lower => self.lower.as_ref().filter(|z| z.is_active()),
            MpeZoneKind::Upper => self.upper.as_ref().filter(|z| z.is_active()),
        }
    }

    pub fn zone_for_member_channel(&self, channel: u8) -> Option<MpeZoneKind> {
        if let Some(ref lower) = self.lower
            && lower.contains_member(channel)
        {
            return Some(MpeZoneKind::Lower);
        }
        if let Some(ref upper) = self.upper
            && upper.contains_member(channel)
        {
            return Some(MpeZoneKind::Upper);
        }
        None
    }

    pub fn is_master_channel(&self, channel: u8) -> Option<MpeZoneKind> {
        if channel == 0 && self.zone_config(MpeZoneKind::Lower).is_some() {
            return Some(MpeZoneKind::Lower);
        }
        if channel == 15 && self.zone_config(MpeZoneKind::Upper).is_some() {
            return Some(MpeZoneKind::Upper);
        }
        None
    }

    pub fn all_member_channels(&self) -> BTreeMap<u8, MpeZoneKind> {
        let mut map = BTreeMap::new();
        if let Some(lower) = self.zone_config(MpeZoneKind::Lower) {
            for ch in lower.member_channels() {
                map.insert(ch, MpeZoneKind::Lower);
            }
        }
        if let Some(upper) = self.zone_config(MpeZoneKind::Upper) {
            for ch in upper.member_channels() {
                map.insert(ch, MpeZoneKind::Upper);
            }
        }
        map
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemberExpressionState {
    pub pitch_bend: PitchBend14,
    pub pressure: u8,
    pub timbre_cc74: u8,
}

impl Default for MemberExpressionState {
    fn default() -> Self {
        Self {
            pitch_bend: PitchBend14::center(),
            pressure: 0,
            timbre_cc74: 64,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MasterExpressionState {
    pub pitch_bend: PitchBend14,
    pub pressure: u8,
    pub timbre_cc74: u8,
    pub sustain_cc64: bool,
    pub all_notes_off_epoch: u64,
}

impl Default for MasterExpressionState {
    fn default() -> Self {
        Self {
            pitch_bend: PitchBend14::center(),
            pressure: 0,
            timbre_cc74: 64,
            sustain_cc64: false,
            all_notes_off_epoch: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AllocatedNote {
    pub note_id: u64,
    pub zone: MpeZoneKind,
    pub channel: u8,
    pub pitch: u8,
    pub velocity: u8,
    pub start_tick: u64,
    pub release_tick: Option<u64>,
    pub lifecycle: NoteLifecycle,
    pub expression: MemberExpressionState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelSlot {
    pub channel: u8,
    pub zone: MpeZoneKind,
    pub active_note_ids: BTreeSet<u64>,
    pub sustained_note_ids: BTreeSet<u64>,
    pub releasing_note_ids: BTreeSet<u64>,
    pub last_used_tick: u64,
    pub last_pitch: Option<u8>,
    pub allocation_count: u64,
    pub reset_count: u64,
    pub expression: MemberExpressionState,
}

impl ChannelSlot {
    fn new(channel: u8, zone: MpeZoneKind) -> Self {
        Self {
            channel,
            zone,
            active_note_ids: BTreeSet::new(),
            sustained_note_ids: BTreeSet::new(),
            releasing_note_ids: BTreeSet::new(),
            last_used_tick: 0,
            last_pitch: None,
            allocation_count: 0,
            reset_count: 0,
            expression: MemberExpressionState::default(),
        }
    }

    pub fn is_idle(&self) -> bool {
        self.active_note_ids.is_empty()
            && self.sustained_note_ids.is_empty()
            && self.releasing_note_ids.is_empty()
    }

    pub fn is_free_for_fresh_note(&self) -> bool {
        self.active_note_ids.is_empty() && self.sustained_note_ids.is_empty()
    }

    pub fn sounding_count(&self) -> usize {
        self.active_note_ids.len() + self.sustained_note_ids.len()
    }

    fn reset_expression(&mut self) {
        self.expression = MemberExpressionState::default();
        self.reset_count = self.reset_count.saturating_add(1);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AllocationOutcome {
    pub note_id: u64,
    pub zone: MpeZoneKind,
    pub channel: u8,
    pub stolen_note_ids: Vec<u64>,
    pub reused_same_pitch: bool,
    pub expression_reset: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseOutcome {
    pub note_id: u64,
    pub channel: u8,
    pub lifecycle: NoteLifecycle,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EffectivePitchReport {
    pub note_id: u64,
    pub channel: u8,
    pub base_pitch: u8,
    pub master_bend_semitones: f64,
    pub member_bend_semitones: f64,
    pub effective_midi_pitch: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MpeAuditReport {
    pub is_valid: bool,
    pub lower_member_count: usize,
    pub upper_member_count: usize,
    pub active_note_count: usize,
    pub sustained_note_count: usize,
    pub releasing_note_count: usize,
    pub idle_channel_count: usize,
    pub total_steals: u64,
    pub issues_zh: Vec<String>,
    pub state_fingerprint: u64,
}

#[derive(Debug, Clone)]
pub struct MpeZoneAllocator {
    layout: MpeZoneLayout,
    strategy: AllocationStrategy,
    slots: BTreeMap<u8, ChannelSlot>,
    masters: BTreeMap<MpeZoneKind, MasterExpressionState>,
    notes: BTreeMap<u64, AllocatedNote>,
    next_note_id: u64,
    last_tick: u64,
    round_robin_cursor: BTreeMap<MpeZoneKind, usize>,
    total_steals: u64,
}

impl MpeZoneAllocator {
    pub fn new(layout: MpeZoneLayout, strategy: AllocationStrategy) -> Result<Self, MpeError> {
        layout.validate()?;
        let mut slots = BTreeMap::new();
        for (ch, zone) in layout.all_member_channels() {
            slots.insert(ch, ChannelSlot::new(ch, zone));
        }
        let mut masters = BTreeMap::new();
        if layout.zone_config(MpeZoneKind::Lower).is_some() {
            masters.insert(MpeZoneKind::Lower, MasterExpressionState::default());
        }
        if layout.zone_config(MpeZoneKind::Upper).is_some() {
            masters.insert(MpeZoneKind::Upper, MasterExpressionState::default());
        }
        Ok(Self {
            layout,
            strategy,
            slots,
            masters,
            notes: BTreeMap::new(),
            next_note_id: 1,
            last_tick: 0,
            round_robin_cursor: BTreeMap::new(),
            total_steals: 0,
        })
    }

    pub fn layout(&self) -> &MpeZoneLayout {
        &self.layout
    }

    pub fn strategy(&self) -> AllocationStrategy {
        self.strategy
    }

    pub fn set_strategy(&mut self, strategy: AllocationStrategy) {
        self.strategy = strategy;
    }

    pub fn channel_slot(&self, channel: u8) -> Option<&ChannelSlot> {
        self.slots.get(&channel)
    }

    pub fn note(&self, note_id: u64) -> Option<&AllocatedNote> {
        self.notes.get(&note_id)
    }

    pub fn master_expression(&self, zone: MpeZoneKind) -> Option<&MasterExpressionState> {
        self.masters.get(&zone)
    }

    pub fn reconfigure_layout(&mut self, new_layout: MpeZoneLayout) -> Result<Vec<u64>, MpeError> {
        new_layout.validate()?;
        let new_members = new_layout.all_member_channels();
        let mut displaced_notes = Vec::new();
        let existing_channels: Vec<u8> = self.slots.keys().copied().collect();
        for ch in existing_channels {
            let keep = matches!(new_members.get(&ch), Some(new_zone) if self.slots.get(&ch).is_some_and(|s| s.zone == *new_zone));
            if !keep {
                if let Some(slot) = self.slots.remove(&ch) {
                    for id in slot
                        .active_note_ids
                        .into_iter()
                        .chain(slot.sustained_note_ids.into_iter())
                        .chain(slot.releasing_note_ids.into_iter())
                    {
                        self.notes.remove(&id);
                        displaced_notes.push(id);
                    }
                }
            }
        }
        for (ch, zone) in new_members {
            self.slots
                .entry(ch)
                .or_insert_with(|| ChannelSlot::new(ch, zone));
        }
        for kind in [MpeZoneKind::Lower, MpeZoneKind::Upper] {
            if new_layout.zone_config(kind).is_some() {
                self.masters.entry(kind).or_default();
            } else {
                self.masters.remove(&kind);
            }
        }
        self.layout = new_layout;
        displaced_notes.sort_unstable();
        Ok(displaced_notes)
    }

    fn advance_tick(&mut self, tick: u64) -> Result<(), MpeError> {
        if tick < self.last_tick {
            return Err(MpeError::NonMonotonicTick {
                current: self.last_tick,
                incoming: tick,
            });
        }
        self.last_tick = tick;
        Ok(())
    }

    pub fn note_on(
        &mut self,
        zone: MpeZoneKind,
        pitch: u8,
        velocity: u8,
        tick: u64,
    ) -> Result<AllocationOutcome, MpeError> {
        if pitch > 127 {
            return Err(MpeError::InvalidMidiNote { pitch });
        }
        if velocity == 0 || velocity > 127 {
            return Err(MpeError::InvalidMidiVelocity { velocity });
        }
        let zone_cfg = self
            .layout
            .zone_config(zone)
            .ok_or(MpeError::ZoneInactive { zone })?
            .clone();
        self.advance_tick(tick)?;

        let member_list = zone_cfg.member_channels();
        let (chosen_ch, reused_same_pitch, stolen_ids) =
            self.select_channel(zone, &member_list, pitch)?;

        let note_id = self.next_note_id;
        self.next_note_id = self.next_note_id.saturating_add(1);

        let mut expression_reset = false;
        if let Some(slot) = self.slots.get_mut(&chosen_ch) {
            if !slot.releasing_note_ids.is_empty() && !reused_same_pitch {
                slot.releasing_note_ids.clear();
            }
            if slot.is_free_for_fresh_note() {
                slot.reset_expression();
                expression_reset = true;
            }
            slot.active_note_ids.insert(note_id);
            slot.last_used_tick = tick;
            slot.last_pitch = Some(pitch);
            slot.allocation_count = slot.allocation_count.saturating_add(1);
        }

        let allocated = AllocatedNote {
            note_id,
            zone,
            channel: chosen_ch,
            pitch,
            velocity,
            start_tick: tick,
            release_tick: None,
            lifecycle: NoteLifecycle::Active,
            expression: MemberExpressionState::default(),
        };
        self.notes.insert(note_id, allocated);

        Ok(AllocationOutcome {
            note_id,
            zone,
            channel: chosen_ch,
            stolen_note_ids: stolen_ids,
            reused_same_pitch,
            expression_reset,
        })
    }

    fn select_channel(
        &mut self,
        zone: MpeZoneKind,
        members: &[u8],
        pitch: u8,
    ) -> Result<(u8, bool, Vec<u64>), MpeError> {
        if members.is_empty() {
            return Err(MpeError::ChannelExhausted { zone });
        }

        if self.strategy == AllocationStrategy::SamePitchReuse {
            for &ch in members {
                if let Some(slot) = self.slots.get(&ch)
                    && slot.last_pitch == Some(pitch)
                    && slot.is_free_for_fresh_note()
                {
                    return Ok((ch, true, Vec::new()));
                }
            }
        }

        if self.strategy == AllocationStrategy::OldestReleasedReuse
            && let Some(ch) = members
                .iter()
                .copied()
                .filter(|ch| {
                    self.slots.get(ch).is_some_and(|s| {
                        s.is_free_for_fresh_note() && !s.releasing_note_ids.is_empty()
                    })
                })
                .min_by_key(|ch| {
                    let s = &self.slots[ch];
                    (s.last_used_tick, *ch)
                })
        {
            return Ok((ch, false, Vec::new()));
        }

        let idle_candidates: Vec<u8> = members
            .iter()
            .copied()
            .filter(|ch| self.slots.get(ch).is_some_and(|s| s.is_idle()))
            .collect();

        if !idle_candidates.is_empty() {
            let chosen = match self.strategy {
                AllocationStrategy::LowestChannelFirst => idle_candidates[0],
                AllocationStrategy::LeastUsedRoundRobin => {
                    let cursor = *self.round_robin_cursor.get(&zone).unwrap_or(&0);
                    let mut picked = idle_candidates[0];
                    for offset in 0..members.len() {
                        let idx = (cursor + offset) % members.len();
                        let ch = members[idx];
                        if self.slots.get(&ch).is_some_and(|s| s.is_idle()) {
                            picked = ch;
                            self.round_robin_cursor
                                .insert(zone, (idx + 1) % members.len());
                            break;
                        }
                    }
                    picked
                }
                _ => idle_candidates
                    .into_iter()
                    .min_by_key(|ch| {
                        let s = &self.slots[ch];
                        (s.allocation_count, s.last_used_tick, *ch)
                    })
                    .unwrap_or(members[0]),
            };
            return Ok((chosen, false, Vec::new()));
        }

        if let Some(ch) = members
            .iter()
            .copied()
            .filter(|ch| {
                self.slots
                    .get(ch)
                    .is_some_and(|s| s.is_free_for_fresh_note())
            })
            .min_by_key(|ch| {
                let s = &self.slots[ch];
                (s.last_used_tick, *ch)
            })
        {
            return Ok((ch, false, Vec::new()));
        }

        if self.strategy == AllocationStrategy::StealOldestActive
            || self.strategy == AllocationStrategy::LeastUsedRoundRobin
            || self.strategy == AllocationStrategy::SamePitchReuse
            || self.strategy == AllocationStrategy::OldestReleasedReuse
            || self.strategy == AllocationStrategy::LowestChannelFirst
        {
            let target_ch = members
                .iter()
                .copied()
                .min_by_key(|ch| {
                    let slot = &self.slots[ch];
                    let oldest_start = slot
                        .active_note_ids
                        .iter()
                        .chain(slot.sustained_note_ids.iter())
                        .filter_map(|id| self.notes.get(id).map(|n| n.start_tick))
                        .min()
                        .unwrap_or(u64::MAX);
                    (oldest_start, slot.sounding_count(), *ch)
                })
                .ok_or(MpeError::ChannelExhausted { zone })?;

            let mut stolen = Vec::new();
            if let Some(slot) = self.slots.get_mut(&target_ch) {
                let to_steal: Vec<u64> = slot
                    .active_note_ids
                    .iter()
                    .chain(slot.sustained_note_ids.iter())
                    .copied()
                    .collect();
                slot.active_note_ids.clear();
                slot.sustained_note_ids.clear();
                for id in to_steal {
                    if let Some(note) = self.notes.remove(&id) {
                        stolen.push(note.note_id);
                    }
                }
                self.total_steals = self.total_steals.saturating_add(stolen.len() as u64);
            }
            stolen.sort_unstable();
            return Ok((target_ch, false, stolen));
        }

        Err(MpeError::ChannelExhausted { zone })
    }

    pub fn note_off(&mut self, note_id: u64, tick: u64) -> Result<ReleaseOutcome, MpeError> {
        self.advance_tick(tick)?;
        let (zone, channel, prev_lifecycle) = match self.notes.get(&note_id) {
            Some(n) => (n.zone, n.channel, n.lifecycle),
            None => return Err(MpeError::NoteNotFound { note_id }),
        };

        let sustain_down = self.masters.get(&zone).is_some_and(|m| m.sustain_cc64);

        let next_lifecycle = match (prev_lifecycle, sustain_down) {
            (NoteLifecycle::Active, true) => NoteLifecycle::Sustained,
            (NoteLifecycle::Active, false) => NoteLifecycle::Releasing,
            (NoteLifecycle::Sustained, true) => NoteLifecycle::Sustained,
            (NoteLifecycle::Sustained, false) => NoteLifecycle::Releasing,
            (from, to) => {
                return Err(MpeError::InvalidNoteTransition {
                    from,
                    to: if to {
                        NoteLifecycle::Sustained
                    } else {
                        NoteLifecycle::Releasing
                    },
                });
            }
        };

        if let Some(note) = self.notes.get_mut(&note_id) {
            note.lifecycle = next_lifecycle;
            note.release_tick = Some(tick);
        }
        if let Some(slot) = self.slots.get_mut(&channel) {
            slot.active_note_ids.remove(&note_id);
            match next_lifecycle {
                NoteLifecycle::Sustained => {
                    slot.sustained_note_ids.insert(note_id);
                }
                NoteLifecycle::Releasing => {
                    slot.sustained_note_ids.remove(&note_id);
                    slot.releasing_note_ids.insert(note_id);
                }
                _ => {}
            }
            slot.last_used_tick = tick;
        }

        Ok(ReleaseOutcome {
            note_id,
            channel,
            lifecycle: next_lifecycle,
        })
    }

    pub fn finalize_release(&mut self, note_id: u64) -> Result<(), MpeError> {
        let note = self
            .notes
            .remove(&note_id)
            .ok_or(MpeError::NoteNotFound { note_id })?;
        if let Some(slot) = self.slots.get_mut(&note.channel) {
            slot.active_note_ids.remove(&note_id);
            slot.sustained_note_ids.remove(&note_id);
            slot.releasing_note_ids.remove(&note_id);
            if slot.is_idle() {
                slot.reset_expression();
            }
        }
        Ok(())
    }

    pub fn set_member_pitch_bend(
        &mut self,
        channel: u8,
        bend: PitchBend14,
    ) -> Result<Vec<EffectivePitchReport>, MpeError> {
        if channel > 15 {
            return Err(MpeError::InvalidMidiChannel { channel });
        }
        let zone = self
            .layout
            .zone_for_member_channel(channel)
            .ok_or(MpeError::ChannelNotInMemberPool { channel })?;
        let note_ids: Vec<u64> = if let Some(slot) = self.slots.get_mut(&channel) {
            slot.expression.pitch_bend = bend;
            slot.active_note_ids
                .iter()
                .chain(slot.sustained_note_ids.iter())
                .chain(slot.releasing_note_ids.iter())
                .copied()
                .collect()
        } else {
            return Err(MpeError::ChannelNotInMemberPool { channel });
        };

        for &id in &note_ids {
            if let Some(note) = self.notes.get_mut(&id) {
                note.expression.pitch_bend = bend;
            }
        }
        let _ = zone;
        let mut reports = Vec::with_capacity(note_ids.len());
        for id in note_ids {
            reports.push(self.effective_pitch_report(id)?);
        }
        Ok(reports)
    }

    pub fn set_master_pitch_bend(
        &mut self,
        zone: MpeZoneKind,
        bend: PitchBend14,
    ) -> Result<Vec<EffectivePitchReport>, MpeError> {
        if self.layout.zone_config(zone).is_none() {
            return Err(MpeError::ZoneInactive { zone });
        }
        if let Some(master) = self.masters.get_mut(&zone) {
            master.pitch_bend = bend;
        }
        let note_ids: Vec<u64> = self
            .notes
            .iter()
            .filter(|(_, n)| n.zone == zone)
            .map(|(id, _)| *id)
            .collect();
        let mut reports = Vec::with_capacity(note_ids.len());
        for id in note_ids {
            reports.push(self.effective_pitch_report(id)?);
        }
        Ok(reports)
    }

    pub fn set_member_pressure(&mut self, channel: u8, value: u8) -> Result<(), MpeError> {
        if channel > 15 {
            return Err(MpeError::InvalidMidiChannel { channel });
        }
        if value > 127 {
            return Err(MpeError::InvalidControlValue { value });
        }
        let slot = self
            .slots
            .get_mut(&channel)
            .ok_or(MpeError::ChannelNotInMemberPool { channel })?;
        slot.expression.pressure = value;
        let note_ids: Vec<u64> = slot
            .active_note_ids
            .iter()
            .chain(slot.sustained_note_ids.iter())
            .copied()
            .collect();
        for id in note_ids {
            if let Some(note) = self.notes.get_mut(&id) {
                note.expression.pressure = value;
            }
        }
        Ok(())
    }

    pub fn set_member_timbre(&mut self, channel: u8, value: u8) -> Result<(), MpeError> {
        if channel > 15 {
            return Err(MpeError::InvalidMidiChannel { channel });
        }
        if value > 127 {
            return Err(MpeError::InvalidControlValue { value });
        }
        let slot = self
            .slots
            .get_mut(&channel)
            .ok_or(MpeError::ChannelNotInMemberPool { channel })?;
        slot.expression.timbre_cc74 = value;
        let note_ids: Vec<u64> = slot
            .active_note_ids
            .iter()
            .chain(slot.sustained_note_ids.iter())
            .copied()
            .collect();
        for id in note_ids {
            if let Some(note) = self.notes.get_mut(&id) {
                note.expression.timbre_cc74 = value;
            }
        }
        Ok(())
    }

    pub fn set_master_sustain(
        &mut self,
        zone: MpeZoneKind,
        down: bool,
        tick: u64,
    ) -> Result<Vec<u64>, MpeError> {
        if self.layout.zone_config(zone).is_none() {
            return Err(MpeError::ZoneInactive { zone });
        }
        self.advance_tick(tick)?;
        if let Some(master) = self.masters.get_mut(&zone) {
            master.sustain_cc64 = down;
        }
        let mut transitioned = Vec::new();
        if !down {
            let sustained_ids: Vec<(u64, u8)> = self
                .notes
                .iter()
                .filter(|(_, n)| n.zone == zone && n.lifecycle == NoteLifecycle::Sustained)
                .map(|(id, n)| (*id, n.channel))
                .collect();
            for (id, ch) in sustained_ids {
                if let Some(note) = self.notes.get_mut(&id) {
                    note.lifecycle = NoteLifecycle::Releasing;
                    note.release_tick = Some(tick);
                }
                if let Some(slot) = self.slots.get_mut(&ch) {
                    slot.sustained_note_ids.remove(&id);
                    slot.releasing_note_ids.insert(id);
                }
                transitioned.push(id);
            }
        }
        Ok(transitioned)
    }

    pub fn all_notes_off(&mut self, zone: MpeZoneKind, tick: u64) -> Result<Vec<u64>, MpeError> {
        if self.layout.zone_config(zone).is_none() {
            return Err(MpeError::ZoneInactive { zone });
        }
        self.advance_tick(tick)?;
        if let Some(master) = self.masters.get_mut(&zone) {
            master.all_notes_off_epoch = master.all_notes_off_epoch.saturating_add(1);
            master.sustain_cc64 = false;
        }
        let target_ids: Vec<u64> = self
            .notes
            .iter()
            .filter(|(_, n)| n.zone == zone)
            .map(|(id, _)| *id)
            .collect();
        for &id in &target_ids {
            self.notes.remove(&id);
        }
        for slot in self.slots.values_mut().filter(|s| s.zone == zone) {
            slot.active_note_ids.clear();
            slot.sustained_note_ids.clear();
            slot.releasing_note_ids.clear();
            slot.reset_expression();
            slot.last_used_tick = tick;
        }
        Ok(target_ids)
    }

    pub fn effective_pitch_report(&self, note_id: u64) -> Result<EffectivePitchReport, MpeError> {
        let note = self
            .notes
            .get(&note_id)
            .ok_or(MpeError::NoteNotFound { note_id })?;
        let zone_cfg = self
            .layout
            .zone_config(note.zone)
            .ok_or(MpeError::ZoneInactive { zone: note.zone })?;
        let master_bend = self
            .masters
            .get(&note.zone)
            .map(|m| m.pitch_bend)
            .unwrap_or_default();
        let master_semi = master_bend.to_semitones(zone_cfg.master_pitch_bend_range_semitones);
        let member_semi = note
            .expression
            .pitch_bend
            .to_semitones(zone_cfg.member_pitch_bend_range_semitones);
        Ok(EffectivePitchReport {
            note_id: note.note_id,
            channel: note.channel,
            base_pitch: note.pitch,
            master_bend_semitones: master_semi,
            member_bend_semitones: member_semi,
            effective_midi_pitch: (note.pitch as f64) + master_semi + member_semi,
        })
    }

    pub fn state_fingerprint(&self) -> u64 {
        let mut hash: u64 = 0xcbf29ce484222325;
        let feed_byte = |h: &mut u64, b: u8| {
            *h ^= b as u64;
            *h = h.wrapping_mul(0x100000001b3);
        };
        let feed_u64 = |h: &mut u64, v: u64| {
            for b in v.to_le_bytes() {
                feed_byte(h, b);
            }
        };
        for (&ch, slot) in &self.slots {
            feed_byte(&mut hash, ch);
            feed_byte(&mut hash, slot.zone as u8);
            for b in slot.expression.pitch_bend.raw().to_le_bytes() {
                feed_byte(&mut hash, b);
            }
            feed_byte(&mut hash, slot.expression.pressure);
            feed_byte(&mut hash, slot.expression.timbre_cc74);
            feed_u64(&mut hash, slot.active_note_ids.len() as u64);
            feed_u64(&mut hash, slot.sustained_note_ids.len() as u64);
            feed_u64(&mut hash, slot.releasing_note_ids.len() as u64);
        }
        for (&id, note) in &self.notes {
            feed_u64(&mut hash, id);
            feed_byte(&mut hash, note.channel);
            feed_byte(&mut hash, note.pitch);
            feed_byte(&mut hash, note.lifecycle as u8);
            for b in note.expression.pitch_bend.raw().to_le_bytes() {
                feed_byte(&mut hash, b);
            }
        }
        hash
    }

    pub fn audit_invariants(&self) -> MpeAuditReport {
        let mut issues_zh = Vec::new();
        if let Err(err) = self.layout.validate() {
            issues_zh.push(err.message_zh());
        }
        let mut lower_member_count = 0usize;
        let mut upper_member_count = 0usize;
        let mut idle_channel_count = 0usize;
        for (&ch, slot) in &self.slots {
            if self.layout.zone_for_member_channel(ch) != Some(slot.zone) {
                issues_zh.push(format!("通道 {} 归属分区与当前布局不一致", ch + 1));
            }
            match slot.zone {
                MpeZoneKind::Lower => lower_member_count += 1,
                MpeZoneKind::Upper => upper_member_count += 1,
            }
            if slot.is_idle() {
                idle_channel_count += 1;
            }
            for &id in slot
                .active_note_ids
                .iter()
                .chain(slot.sustained_note_ids.iter())
                .chain(slot.releasing_note_ids.iter())
            {
                if !self.notes.contains_key(&id) {
                    issues_zh.push(format!("通道 {} 存在悬空音符引用 {}", ch + 1, id));
                }
            }
        }
        let mut active_note_count = 0usize;
        let mut sustained_note_count = 0usize;
        let mut releasing_note_count = 0usize;
        for (&id, note) in &self.notes {
            match note.lifecycle {
                NoteLifecycle::Active => active_note_count += 1,
                NoteLifecycle::Sustained => sustained_note_count += 1,
                NoteLifecycle::Releasing => releasing_note_count += 1,
                NoteLifecycle::Free => {
                    issues_zh.push(format!("音符 {} 仍滞留在活动表中但状态为已释放", id));
                }
            }
            match self.slots.get(&note.channel) {
                None => issues_zh.push(format!(
                    "音符 {} 绑定到不存在的通道 {}",
                    id,
                    note.channel + 1
                )),
                Some(slot) => {
                    let tracked = match note.lifecycle {
                        NoteLifecycle::Active => slot.active_note_ids.contains(&id),
                        NoteLifecycle::Sustained => slot.sustained_note_ids.contains(&id),
                        NoteLifecycle::Releasing => slot.releasing_note_ids.contains(&id),
                        NoteLifecycle::Free => false,
                    };
                    if !tracked {
                        issues_zh.push(format!(
                            "音符 {} 未在通道 {} 对应状态集合中登记",
                            id,
                            note.channel + 1
                        ));
                    }
                }
            }
        }

        MpeAuditReport {
            is_valid: issues_zh.is_empty(),
            lower_member_count,
            upper_member_count,
            active_note_count,
            sustained_note_count,
            releasing_note_count,
            idle_channel_count,
            total_steals: self.total_steals,
            issues_zh,
            state_fingerprint: self.state_fingerprint(),
        }
    }

    pub fn export_manifest(&self) -> String {
        let mut out = String::new();
        out.push_str("MPE_ZONE_PITCH_BEND_ALLOCATOR_SPEC_V1\n");
        out.push_str(&format!("strategy\t{}\n", self.strategy.label_zh()));
        out.push_str(&format!("fingerprint\t{:016x}\n", self.state_fingerprint()));
        for (&ch, slot) in &self.slots {
            out.push_str(&format!(
                "slot\t{}\t{}\t{}\t{}\t{}\t{}\n",
                ch,
                slot.zone.label_zh(),
                slot.expression.pitch_bend.raw(),
                slot.active_note_ids.len(),
                slot.sustained_note_ids.len(),
                slot.releasing_note_ids.len()
            ));
        }
        out
    }
}

#[cfg(test)]
mod tests;
