use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MpeZoneId {
    Lower,
    Upper,
}

impl MpeZoneId {
    pub fn master_channel(self) -> u8 {
        match self {
            MpeZoneId::Lower => 0,
            MpeZoneId::Upper => 15,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            MpeZoneId::Lower => "下分区",
            MpeZoneId::Upper => "上分区",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MpeChannelRole {
    LowerMaster,
    LowerMember,
    UpperMaster,
    UpperMember,
    Unassigned,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum VoiceStealPolicy {
    Oldest,
    LowestVelocity,
    ReleasedFirstThenOldest,
    LowestPitch,
    HighestPitch,
    StackSameNote,
    Reject,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum VoicePhase {
    Active,
    SustainHeld,
    Released,
}

impl VoicePhase {
    fn steal_priority_rank(self) -> u8 {
        match self {
            VoicePhase::Released => 0,
            VoicePhase::SustainHeld => 1,
            VoicePhase::Active => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VoiceId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GlobalControlKind {
    ProgramChange,
    BankSelectMsb,
    BankSelectLsb,
    Volume,
    Pan,
    Expression,
    SustainPedal,
    SostenutoPedal,
    SoftPedal,
    ModWheel,
    MasterPitchBend,
    MasterChannelPressure,
    OtherGlobalCc(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MemberControlKind {
    PitchBend,
    SlideCc74,
    ChannelPressure,
    PolyPressure(u8),
    OtherMemberCc(u8),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MpeAllocError {
    InvalidMemberCount {
        zone: MpeZoneId,
        count: u8,
    },
    ZoneOverlap {
        lower_members: u8,
        upper_members: u8,
    },
    InvalidPitchBendRange {
        range: u8,
    },
    InvalidPerChannelNoteLimit {
        limit: u8,
    },
    InvalidChannel {
        channel: u8,
    },
    InvalidNote {
        note: u8,
    },
    InvalidVelocity {
        velocity: u8,
    },
    InvalidPitchBend {
        value: i16,
    },
    InvalidControlValue {
        value: u8,
    },
    InvalidController {
        controller: u8,
    },
    ZoneInactive {
        zone: MpeZoneId,
    },
    NoAvailableMemberChannel {
        zone: MpeZoneId,
    },
    ChannelNotMember {
        channel: u8,
    },
    InvariantViolation {
        detail: String,
    },
}

impl fmt::Display for MpeAllocError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MpeAllocError::InvalidMemberCount { zone, count } => {
                write!(
                    f,
                    "{}成员通道数量无效：{}，有效范围为 0..=15",
                    zone.label_zh(),
                    count
                )
            }
            MpeAllocError::ZoneOverlap {
                lower_members,
                upper_members,
            } => {
                write!(
                    f,
                    "下分区成员数 {} 与上分区成员数 {} 之和超过 14，存在通道重叠",
                    lower_members, upper_members
                )
            }
            MpeAllocError::InvalidPitchBendRange { range } => {
                write!(f, "弯音范围无效：{} 半音，有效范围为 0..=96", range)
            }
            MpeAllocError::InvalidPerChannelNoteLimit { limit } => {
                write!(f, "单通道复音上限无效：{}，必须大于等于 1", limit)
            }
            MpeAllocError::InvalidChannel { channel } => {
                write!(f, "MIDI 通道索引无效：{}，有效范围为 0..=15", channel)
            }
            MpeAllocError::InvalidNote { note } => {
                write!(f, "MIDI 音符编号无效：{}，有效范围为 0..=127", note)
            }
            MpeAllocError::InvalidVelocity { velocity } => {
                write!(f, "MIDI 力度无效：{}，有效范围为 0..=127", velocity)
            }
            MpeAllocError::InvalidPitchBend { value } => {
                write!(f, "弯音数值无效：{}，有效范围为 -8192..=8191", value)
            }
            MpeAllocError::InvalidControlValue { value } => {
                write!(f, "控制数值无效：{}，有效范围为 0..=127", value)
            }
            MpeAllocError::InvalidController { controller } => {
                write!(f, "控制器编号无效：{}，有效范围为 0..=127", controller)
            }
            MpeAllocError::ZoneInactive { zone } => {
                write!(f, "{}未启用，无法分配或控制", zone.label_zh())
            }
            MpeAllocError::NoAvailableMemberChannel { zone } => {
                write!(f, "{}无可用成员通道且当前策略禁止抢占", zone.label_zh())
            }
            MpeAllocError::ChannelNotMember { channel } => {
                write!(f, "通道 {} 不是任何已启用分区的成员通道", channel)
            }
            MpeAllocError::InvariantViolation { detail } => {
                write!(f, "MPE 分配不变量被破坏：{}", detail)
            }
        }
    }
}

impl std::error::Error for MpeAllocError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MpeZoneConfig {
    pub lower_member_count: u8,
    pub upper_member_count: u8,
    pub lower_pitch_bend_range_semitones: u8,
    pub upper_pitch_bend_range_semitones: u8,
    pub lower_master_pitch_bend_range_semitones: u8,
    pub upper_master_pitch_bend_range_semitones: u8,
    pub steal_policy: VoiceStealPolicy,
    pub round_robin_on_tie: bool,
    pub per_channel_note_limit: u8,
}

impl Default for MpeZoneConfig {
    fn default() -> Self {
        Self {
            lower_member_count: 15,
            upper_member_count: 0,
            lower_pitch_bend_range_semitones: 48,
            upper_pitch_bend_range_semitones: 48,
            lower_master_pitch_bend_range_semitones: 2,
            upper_master_pitch_bend_range_semitones: 2,
            steal_policy: VoiceStealPolicy::ReleasedFirstThenOldest,
            round_robin_on_tie: true,
            per_channel_note_limit: 1,
        }
    }
}

impl MpeZoneConfig {
    pub fn validate(&self) -> Result<(), MpeAllocError> {
        if self.lower_member_count > 15 {
            return Err(MpeAllocError::InvalidMemberCount {
                zone: MpeZoneId::Lower,
                count: self.lower_member_count,
            });
        }
        if self.upper_member_count > 15 {
            return Err(MpeAllocError::InvalidMemberCount {
                zone: MpeZoneId::Upper,
                count: self.upper_member_count,
            });
        }
        if self.lower_member_count > 0
            && self.upper_member_count > 0
            && self.lower_member_count + self.upper_member_count > 14
        {
            return Err(MpeAllocError::ZoneOverlap {
                lower_members: self.lower_member_count,
                upper_members: self.upper_member_count,
            });
        }
        if self.lower_pitch_bend_range_semitones > 96 {
            return Err(MpeAllocError::InvalidPitchBendRange {
                range: self.lower_pitch_bend_range_semitones,
            });
        }
        if self.upper_pitch_bend_range_semitones > 96 {
            return Err(MpeAllocError::InvalidPitchBendRange {
                range: self.upper_pitch_bend_range_semitones,
            });
        }
        if self.lower_master_pitch_bend_range_semitones > 96 {
            return Err(MpeAllocError::InvalidPitchBendRange {
                range: self.lower_master_pitch_bend_range_semitones,
            });
        }
        if self.upper_master_pitch_bend_range_semitones > 96 {
            return Err(MpeAllocError::InvalidPitchBendRange {
                range: self.upper_master_pitch_bend_range_semitones,
            });
        }
        if self.per_channel_note_limit == 0 {
            return Err(MpeAllocError::InvalidPerChannelNoteLimit {
                limit: self.per_channel_note_limit,
            });
        }
        Ok(())
    }

    pub fn is_zone_active(&self, zone: MpeZoneId) -> bool {
        match zone {
            MpeZoneId::Lower => self.lower_member_count > 0,
            MpeZoneId::Upper => self.upper_member_count > 0,
        }
    }

    pub fn member_channels(&self, zone: MpeZoneId) -> Vec<u8> {
        let mut channels = Vec::new();
        match zone {
            MpeZoneId::Lower => {
                for offset in 1..=self.lower_member_count {
                    channels.push(offset);
                }
            }
            MpeZoneId::Upper => {
                for offset in 1..=self.upper_member_count {
                    channels.push(15 - offset);
                }
            }
        }
        channels
    }

    pub fn channel_role(&self, channel: u8) -> Result<MpeChannelRole, MpeAllocError> {
        if channel > 15 {
            return Err(MpeAllocError::InvalidChannel { channel });
        }
        if self.lower_member_count > 0 {
            if channel == 0 {
                return Ok(MpeChannelRole::LowerMaster);
            }
            if channel <= self.lower_member_count {
                return Ok(MpeChannelRole::LowerMember);
            }
        }
        if self.upper_member_count > 0 {
            if channel == 15 {
                return Ok(MpeChannelRole::UpperMaster);
            }
            if channel >= 15 - self.upper_member_count && channel < 15 {
                return Ok(MpeChannelRole::UpperMember);
            }
        }
        Ok(MpeChannelRole::Unassigned)
    }

    pub fn member_pitch_bend_range(&self, zone: MpeZoneId) -> u8 {
        match zone {
            MpeZoneId::Lower => self.lower_pitch_bend_range_semitones,
            MpeZoneId::Upper => self.upper_pitch_bend_range_semitones,
        }
    }

    pub fn master_pitch_bend_range(&self, zone: MpeZoneId) -> u8 {
        match zone {
            MpeZoneId::Lower => self.lower_master_pitch_bend_range_semitones,
            MpeZoneId::Upper => self.upper_master_pitch_bend_range_semitones,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemberExpression {
    pub pitch_bend: i16,
    pub slide_cc74: u8,
    pub pressure: u8,
    pub poly_pressure: BTreeMap<u8, u8>,
}

impl Default for MemberExpression {
    fn default() -> Self {
        Self {
            pitch_bend: 0,
            slide_cc74: 0,
            pressure: 0,
            poly_pressure: BTreeMap::new(),
        }
    }
}

impl MemberExpression {
    pub fn reset(&mut self) {
        self.pitch_bend = 0;
        self.slide_cc74 = 0;
        self.pressure = 0;
        self.poly_pressure.clear();
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveVoice {
    pub voice_id: VoiceId,
    pub zone: MpeZoneId,
    pub channel: u8,
    pub note: u8,
    pub velocity: u8,
    pub phase: VoicePhase,
    pub started_at_tick: u64,
    pub last_touched_tick: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemberChannelState {
    pub channel: u8,
    pub zone: MpeZoneId,
    pub voices: Vec<ActiveVoice>,
    pub expression: MemberExpression,
    pub last_released_tick: u64,
    pub last_note: Option<u8>,
    pub note_off_count: u64,
}

impl MemberChannelState {
    fn new(zone: MpeZoneId, channel: u8) -> Self {
        Self {
            channel,
            zone,
            voices: Vec::new(),
            expression: MemberExpression::default(),
            last_released_tick: 0,
            last_note: None,
            note_off_count: 0,
        }
    }

    pub fn is_free(&self) -> bool {
        self.voices.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlobalZoneControlState {
    pub program: Option<u8>,
    pub bank_msb: u8,
    pub bank_lsb: u8,
    pub volume_cc7: u8,
    pub pan_cc10: u8,
    pub expression_cc11: u8,
    pub sustain_cc64: bool,
    pub sostenuto_cc66: bool,
    pub soft_cc67: bool,
    pub master_pitch_bend: i16,
    pub master_pressure: u8,
    pub master_mod_wheel_cc1: u8,
    pub general_ccs: BTreeMap<u8, u8>,
}

impl Default for GlobalZoneControlState {
    fn default() -> Self {
        Self {
            program: None,
            bank_msb: 0,
            bank_lsb: 0,
            volume_cc7: 100,
            pan_cc10: 64,
            expression_cc11: 127,
            sustain_cc64: false,
            sostenuto_cc66: false,
            soft_cc67: false,
            master_pitch_bend: 0,
            master_pressure: 0,
            master_mod_wheel_cc1: 0,
            general_ccs: BTreeMap::new(),
        }
    }
}

impl GlobalZoneControlState {
    pub fn reset_controllers(&mut self) {
        self.expression_cc11 = 127;
        self.sustain_cc64 = false;
        self.sostenuto_cc66 = false;
        self.soft_cc67 = false;
        self.master_pitch_bend = 0;
        self.master_pressure = 0;
        self.master_mod_wheel_cc1 = 0;
        self.general_ccs.clear();
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StolenVoiceRecord {
    pub voice_id: VoiceId,
    pub channel: u8,
    pub note: u8,
    pub velocity: u8,
    pub phase: VoicePhase,
    pub policy: VoiceStealPolicy,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoteOnDecision {
    AllocatedFree {
        voice_id: VoiceId,
        zone: MpeZoneId,
        channel: u8,
        reused_same_note_channel: bool,
    },
    RetriggeredSameNote {
        voice_id: VoiceId,
        zone: MpeZoneId,
        channel: u8,
        replaced_voice_id: VoiceId,
    },
    StackedOnMember {
        voice_id: VoiceId,
        zone: MpeZoneId,
        channel: u8,
        channel_voice_count: usize,
    },
    StolenAndAllocated {
        voice_id: VoiceId,
        zone: MpeZoneId,
        channel: u8,
        stolen: StolenVoiceRecord,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoteOffDecision {
    Released {
        zone: MpeZoneId,
        channel: u8,
        note: u8,
        voice_id: VoiceId,
    },
    HeldBySustain {
        zone: MpeZoneId,
        channel: u8,
        note: u8,
        voice_id: VoiceId,
    },
    NotFound {
        zone: MpeZoneId,
        note: u8,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MpeControlEvent {
    PitchBend {
        channel: u8,
        value: i16,
    },
    ChannelPressure {
        channel: u8,
        value: u8,
    },
    PolyPressure {
        channel: u8,
        note: u8,
        value: u8,
    },
    ControlChange {
        channel: u8,
        controller: u8,
        value: u8,
    },
    ProgramChange {
        channel: u8,
        program: u8,
    },
    AllNotesOff {
        channel: u8,
    },
    AllSoundOff {
        channel: u8,
    },
    ResetAllControllers {
        channel: u8,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ControlRouteResult {
    GlobalApplied {
        zone: MpeZoneId,
        controller_kind: GlobalControlKind,
        affected_members: Vec<u8>,
    },
    MemberApplied {
        zone: MpeZoneId,
        channel: u8,
        controller_kind: MemberControlKind,
    },
    IgnoredMasterOnlyOnMember {
        zone: MpeZoneId,
        channel: u8,
        controller_kind: GlobalControlKind,
    },
    IgnoredUnassignedChannel {
        channel: u8,
    },
    ZoneReset {
        zone: MpeZoneId,
        released_voices: usize,
    },
    SustainReleased {
        zone: MpeZoneId,
        released_notes: Vec<(u8, u8)>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McmRpnSequence {
    pub master_channel: u8,
    pub cc101_rpn_msb: u8,
    pub cc100_rpn_lsb: u8,
    pub cc6_data_msb: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MpeZoneSnapshot {
    pub zone: MpeZoneId,
    pub master_channel: u8,
    pub member_channels: Vec<u8>,
    pub active_voice_count: usize,
    pub sustain_held_count: usize,
    pub free_member_count: usize,
    pub global_controls: GlobalZoneControlState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MpeZoneAllocator {
    config: MpeZoneConfig,
    members: BTreeMap<u8, MemberChannelState>,
    global_controls: BTreeMap<MpeZoneId, GlobalZoneControlState>,
    next_voice_seq: u64,
    rr_cursors: BTreeMap<MpeZoneId, usize>,
}

impl MpeZoneAllocator {
    pub fn new(config: MpeZoneConfig) -> Result<Self, MpeAllocError> {
        config.validate()?;
        let mut members = BTreeMap::new();
        let mut global_controls = BTreeMap::new();
        let mut rr_cursors = BTreeMap::new();

        for zone in [MpeZoneId::Lower, MpeZoneId::Upper] {
            if config.is_zone_active(zone) {
                global_controls.insert(zone, GlobalZoneControlState::default());
                rr_cursors.insert(zone, 0);
                for ch in config.member_channels(zone) {
                    members.insert(ch, MemberChannelState::new(zone, ch));
                }
            }
        }

        Ok(Self {
            config,
            members,
            global_controls,
            next_voice_seq: 1,
            rr_cursors,
        })
    }

    pub fn config(&self) -> &MpeZoneConfig {
        &self.config
    }

    pub fn member_state(&self, channel: u8) -> Option<&MemberChannelState> {
        self.members.get(&channel)
    }

    pub fn global_state(&self, zone: MpeZoneId) -> Option<&GlobalZoneControlState> {
        self.global_controls.get(&zone)
    }

    pub fn build_mcm_rpn(
        zone: MpeZoneId,
        member_count: u8,
    ) -> Result<McmRpnSequence, MpeAllocError> {
        if member_count > 15 {
            return Err(MpeAllocError::InvalidMemberCount {
                zone,
                count: member_count,
            });
        }
        Ok(McmRpnSequence {
            master_channel: zone.master_channel(),
            cc101_rpn_msb: 0,
            cc100_rpn_lsb: 6,
            cc6_data_msb: member_count,
        })
    }

    pub fn note_on(
        &mut self,
        zone: MpeZoneId,
        note: u8,
        velocity: u8,
        tick: u64,
    ) -> Result<NoteOnDecision, MpeAllocError> {
        if note > 127 {
            return Err(MpeAllocError::InvalidNote { note });
        }
        if velocity > 127 {
            return Err(MpeAllocError::InvalidVelocity { velocity });
        }
        if !self.config.is_zone_active(zone) {
            return Err(MpeAllocError::ZoneInactive { zone });
        }
        if velocity == 0 {
            let _ = self.note_off(zone, note, tick)?;
            return Err(MpeAllocError::InvalidVelocity { velocity });
        }

        let member_channels = self.config.member_channels(zone);

        for ch in &member_channels {
            if let Some(state) = self.members.get_mut(ch) {
                if let Some(idx) = state.voices.iter().position(|v| v.note == note) {
                    let old_id = state.voices[idx].voice_id;
                    let new_id = VoiceId(self.next_voice_seq);
                    self.next_voice_seq += 1;
                    state.voices[idx] = ActiveVoice {
                        voice_id: new_id,
                        zone,
                        channel: *ch,
                        note,
                        velocity,
                        phase: VoicePhase::Active,
                        started_at_tick: tick,
                        last_touched_tick: tick,
                    };
                    state.expression.reset();
                    state.last_note = Some(note);
                    return Ok(NoteOnDecision::RetriggeredSameNote {
                        voice_id: new_id,
                        zone,
                        channel: *ch,
                        replaced_voice_id: old_id,
                    });
                }
            }
        }

        if let Some((chosen_ch, reused_same_note)) =
            self.pick_free_channel(zone, &member_channels, note)
        {
            let new_id = VoiceId(self.next_voice_seq);
            self.next_voice_seq += 1;
            if let Some(state) = self.members.get_mut(&chosen_ch) {
                state.expression.reset();
                state.voices.push(ActiveVoice {
                    voice_id: new_id,
                    zone,
                    channel: chosen_ch,
                    note,
                    velocity,
                    phase: VoicePhase::Active,
                    started_at_tick: tick,
                    last_touched_tick: tick,
                });
                state.last_note = Some(note);
            }
            self.advance_rr_cursor(zone, &member_channels, chosen_ch);
            return Ok(NoteOnDecision::AllocatedFree {
                voice_id: new_id,
                zone,
                channel: chosen_ch,
                reused_same_note_channel: reused_same_note,
            });
        }

        if self.config.steal_policy == VoiceStealPolicy::StackSameNote {
            if let Some(stack_ch) = self.pick_stack_channel(&member_channels) {
                let new_id = VoiceId(self.next_voice_seq);
                self.next_voice_seq += 1;
                let mut count = 0;
                if let Some(state) = self.members.get_mut(&stack_ch) {
                    state.voices.push(ActiveVoice {
                        voice_id: new_id,
                        zone,
                        channel: stack_ch,
                        note,
                        velocity,
                        phase: VoicePhase::Active,
                        started_at_tick: tick,
                        last_touched_tick: tick,
                    });
                    state.last_note = Some(note);
                    count = state.voices.len();
                }
                return Ok(NoteOnDecision::StackedOnMember {
                    voice_id: new_id,
                    zone,
                    channel: stack_ch,
                    channel_voice_count: count,
                });
            }
        }

        if self.config.steal_policy == VoiceStealPolicy::Reject {
            return Err(MpeAllocError::NoAvailableMemberChannel { zone });
        }

        let (victim_ch, victim_idx) = self
            .pick_victim(zone, &member_channels)
            .ok_or(MpeAllocError::NoAvailableMemberChannel { zone })?;

        let new_id = VoiceId(self.next_voice_seq);
        self.next_voice_seq += 1;
        let stolen = if let Some(state) = self.members.get_mut(&victim_ch) {
            let removed = state.voices.remove(victim_idx);
            state.expression.reset();
            state.voices.push(ActiveVoice {
                voice_id: new_id,
                zone,
                channel: victim_ch,
                note,
                velocity,
                phase: VoicePhase::Active,
                started_at_tick: tick,
                last_touched_tick: tick,
            });
            state.last_note = Some(note);
            StolenVoiceRecord {
                voice_id: removed.voice_id,
                channel: removed.channel,
                note: removed.note,
                velocity: removed.velocity,
                phase: removed.phase,
                policy: self.config.steal_policy,
            }
        } else {
            return Err(MpeAllocError::NoAvailableMemberChannel { zone });
        };

        Ok(NoteOnDecision::StolenAndAllocated {
            voice_id: new_id,
            zone,
            channel: victim_ch,
            stolen,
        })
    }

    pub fn note_off(
        &mut self,
        zone: MpeZoneId,
        note: u8,
        tick: u64,
    ) -> Result<NoteOffDecision, MpeAllocError> {
        if note > 127 {
            return Err(MpeAllocError::InvalidNote { note });
        }
        if !self.config.is_zone_active(zone) {
            return Err(MpeAllocError::ZoneInactive { zone });
        }
        let sustain_on = match self.global_controls.get(&zone) {
            Some(g) => g.sustain_cc64,
            None => false,
        };
        let member_channels = self.config.member_channels(zone);
        for ch in member_channels {
            if let Some(state) = self.members.get_mut(&ch) {
                if let Some(idx) = state.voices.iter().position(|v| v.note == note) {
                    if sustain_on {
                        state.voices[idx].phase = VoicePhase::SustainHeld;
                        state.voices[idx].last_touched_tick = tick;
                        let vid = state.voices[idx].voice_id;
                        return Ok(NoteOffDecision::HeldBySustain {
                            zone,
                            channel: ch,
                            note,
                            voice_id: vid,
                        });
                    }
                    let removed = state.voices.remove(idx);
                    state.last_released_tick = tick;
                    state.note_off_count += 1;
                    return Ok(NoteOffDecision::Released {
                        zone,
                        channel: ch,
                        note,
                        voice_id: removed.voice_id,
                    });
                }
            }
        }
        Ok(NoteOffDecision::NotFound { zone, note })
    }

    pub fn mark_voice_released(
        &mut self,
        channel: u8,
        note: u8,
        tick: u64,
    ) -> Result<bool, MpeAllocError> {
        if channel > 15 {
            return Err(MpeAllocError::InvalidChannel { channel });
        }
        if note > 127 {
            return Err(MpeAllocError::InvalidNote { note });
        }
        let state = self
            .members
            .get_mut(&channel)
            .ok_or(MpeAllocError::ChannelNotMember { channel })?;
        if let Some(voice) = state.voices.iter_mut().find(|v| v.note == note) {
            voice.phase = VoicePhase::Released;
            voice.last_touched_tick = tick;
            return Ok(true);
        }
        Ok(false)
    }

    pub fn route_control(
        &mut self,
        event: MpeControlEvent,
        tick: u64,
    ) -> Result<ControlRouteResult, MpeAllocError> {
        match event {
            MpeControlEvent::PitchBend { channel, value } => {
                if !(-8192..=8191).contains(&value) {
                    return Err(MpeAllocError::InvalidPitchBend { value });
                }
                match self.config.channel_role(channel)? {
                    MpeChannelRole::LowerMaster => {
                        self.apply_master_pitch_bend(MpeZoneId::Lower, value)
                    }
                    MpeChannelRole::UpperMaster => {
                        self.apply_master_pitch_bend(MpeZoneId::Upper, value)
                    }
                    MpeChannelRole::LowerMember => {
                        self.apply_member_pitch_bend(MpeZoneId::Lower, channel, value, tick)
                    }
                    MpeChannelRole::UpperMember => {
                        self.apply_member_pitch_bend(MpeZoneId::Upper, channel, value, tick)
                    }
                    MpeChannelRole::Unassigned => {
                        Ok(ControlRouteResult::IgnoredUnassignedChannel { channel })
                    }
                }
            }
            MpeControlEvent::ChannelPressure { channel, value } => {
                if value > 127 {
                    return Err(MpeAllocError::InvalidControlValue { value });
                }
                match self.config.channel_role(channel)? {
                    MpeChannelRole::LowerMaster => {
                        self.apply_master_pressure(MpeZoneId::Lower, value)
                    }
                    MpeChannelRole::UpperMaster => {
                        self.apply_master_pressure(MpeZoneId::Upper, value)
                    }
                    MpeChannelRole::LowerMember => {
                        self.apply_member_pressure(MpeZoneId::Lower, channel, value, tick)
                    }
                    MpeChannelRole::UpperMember => {
                        self.apply_member_pressure(MpeZoneId::Upper, channel, value, tick)
                    }
                    MpeChannelRole::Unassigned => {
                        Ok(ControlRouteResult::IgnoredUnassignedChannel { channel })
                    }
                }
            }
            MpeControlEvent::PolyPressure {
                channel,
                note,
                value,
            } => {
                if note > 127 {
                    return Err(MpeAllocError::InvalidNote { note });
                }
                if value > 127 {
                    return Err(MpeAllocError::InvalidControlValue { value });
                }
                match self.config.channel_role(channel)? {
                    MpeChannelRole::LowerMember => {
                        self.apply_poly_pressure(MpeZoneId::Lower, channel, note, value, tick)
                    }
                    MpeChannelRole::UpperMember => {
                        self.apply_poly_pressure(MpeZoneId::Upper, channel, note, value, tick)
                    }
                    MpeChannelRole::LowerMaster => Ok(ControlRouteResult::GlobalApplied {
                        zone: MpeZoneId::Lower,
                        controller_kind: GlobalControlKind::MasterChannelPressure,
                        affected_members: self.config.member_channels(MpeZoneId::Lower),
                    }),
                    MpeChannelRole::UpperMaster => Ok(ControlRouteResult::GlobalApplied {
                        zone: MpeZoneId::Upper,
                        controller_kind: GlobalControlKind::MasterChannelPressure,
                        affected_members: self.config.member_channels(MpeZoneId::Upper),
                    }),
                    MpeChannelRole::Unassigned => {
                        Ok(ControlRouteResult::IgnoredUnassignedChannel { channel })
                    }
                }
            }
            MpeControlEvent::ProgramChange { channel, program } => {
                if program > 127 {
                    return Err(MpeAllocError::InvalidControlValue { value: program });
                }
                match self.config.channel_role(channel)? {
                    MpeChannelRole::LowerMaster => {
                        self.apply_program_change(MpeZoneId::Lower, program)
                    }
                    MpeChannelRole::UpperMaster => {
                        self.apply_program_change(MpeZoneId::Upper, program)
                    }
                    MpeChannelRole::LowerMember => {
                        Ok(ControlRouteResult::IgnoredMasterOnlyOnMember {
                            zone: MpeZoneId::Lower,
                            channel,
                            controller_kind: GlobalControlKind::ProgramChange,
                        })
                    }
                    MpeChannelRole::UpperMember => {
                        Ok(ControlRouteResult::IgnoredMasterOnlyOnMember {
                            zone: MpeZoneId::Upper,
                            channel,
                            controller_kind: GlobalControlKind::ProgramChange,
                        })
                    }
                    MpeChannelRole::Unassigned => {
                        Ok(ControlRouteResult::IgnoredUnassignedChannel { channel })
                    }
                }
            }
            MpeControlEvent::ControlChange {
                channel,
                controller,
                value,
            } => {
                if controller > 127 {
                    return Err(MpeAllocError::InvalidController { controller });
                }
                if value > 127 {
                    return Err(MpeAllocError::InvalidControlValue { value });
                }
                if controller == 120 {
                    return self.route_control(MpeControlEvent::AllSoundOff { channel }, tick);
                }
                if controller == 121 {
                    return self
                        .route_control(MpeControlEvent::ResetAllControllers { channel }, tick);
                }
                if controller == 123 {
                    return self.route_control(MpeControlEvent::AllNotesOff { channel }, tick);
                }
                match self.config.channel_role(channel)? {
                    MpeChannelRole::LowerMaster => {
                        self.apply_master_cc(MpeZoneId::Lower, controller, value, tick)
                    }
                    MpeChannelRole::UpperMaster => {
                        self.apply_master_cc(MpeZoneId::Upper, controller, value, tick)
                    }
                    MpeChannelRole::LowerMember => {
                        self.apply_member_cc(MpeZoneId::Lower, channel, controller, value, tick)
                    }
                    MpeChannelRole::UpperMember => {
                        self.apply_member_cc(MpeZoneId::Upper, channel, controller, value, tick)
                    }
                    MpeChannelRole::Unassigned => {
                        Ok(ControlRouteResult::IgnoredUnassignedChannel { channel })
                    }
                }
            }
            MpeControlEvent::AllNotesOff { channel } | MpeControlEvent::AllSoundOff { channel } => {
                match self.config.channel_role(channel)? {
                    MpeChannelRole::LowerMaster => self.reset_zone_voices(MpeZoneId::Lower, tick),
                    MpeChannelRole::UpperMaster => self.reset_zone_voices(MpeZoneId::Upper, tick),
                    MpeChannelRole::LowerMember => {
                        self.reset_member_voices(MpeZoneId::Lower, channel, tick)
                    }
                    MpeChannelRole::UpperMember => {
                        self.reset_member_voices(MpeZoneId::Upper, channel, tick)
                    }
                    MpeChannelRole::Unassigned => {
                        Ok(ControlRouteResult::IgnoredUnassignedChannel { channel })
                    }
                }
            }
            MpeControlEvent::ResetAllControllers { channel } => {
                match self.config.channel_role(channel)? {
                    MpeChannelRole::LowerMaster => self.reset_zone_controllers(MpeZoneId::Lower),
                    MpeChannelRole::UpperMaster => self.reset_zone_controllers(MpeZoneId::Upper),
                    MpeChannelRole::LowerMember => {
                        self.reset_member_controllers(MpeZoneId::Lower, channel)
                    }
                    MpeChannelRole::UpperMember => {
                        self.reset_member_controllers(MpeZoneId::Upper, channel)
                    }
                    MpeChannelRole::Unassigned => {
                        Ok(ControlRouteResult::IgnoredUnassignedChannel { channel })
                    }
                }
            }
        }
    }

    pub fn effective_pitch_bend_semitones(&self, channel: u8) -> Result<f64, MpeAllocError> {
        let member = self
            .members
            .get(&channel)
            .ok_or(MpeAllocError::ChannelNotMember { channel })?;
        let zone = member.zone;
        let master_pb = match self.global_controls.get(&zone) {
            Some(g) => g.master_pitch_bend as f64,
            None => 0.0,
        };
        let member_pb = member.expression.pitch_bend as f64;
        let master_range = self.config.master_pitch_bend_range(zone) as f64;
        let member_range = self.config.member_pitch_bend_range(zone) as f64;
        Ok((master_pb / 8192.0) * master_range + (member_pb / 8192.0) * member_range)
    }

    pub fn zone_snapshot(&self, zone: MpeZoneId) -> Result<MpeZoneSnapshot, MpeAllocError> {
        if !self.config.is_zone_active(zone) {
            return Err(MpeAllocError::ZoneInactive { zone });
        }
        let member_channels = self.config.member_channels(zone);
        let mut active_voice_count = 0usize;
        let mut sustain_held_count = 0usize;
        let mut free_member_count = 0usize;
        for ch in &member_channels {
            if let Some(state) = self.members.get(ch) {
                if state.is_free() {
                    free_member_count += 1;
                }
                for voice in &state.voices {
                    active_voice_count += 1;
                    if voice.phase == VoicePhase::SustainHeld {
                        sustain_held_count += 1;
                    }
                }
            }
        }
        let global_controls = match self.global_controls.get(&zone) {
            Some(g) => g.clone(),
            None => GlobalZoneControlState::default(),
        };
        Ok(MpeZoneSnapshot {
            zone,
            master_channel: zone.master_channel(),
            member_channels,
            active_voice_count,
            sustain_held_count,
            free_member_count,
            global_controls,
        })
    }

    pub fn invariants_check(&self) -> Result<(), MpeAllocError> {
        self.config.validate()?;
        let mut seen = BTreeSet::new();
        for zone in [MpeZoneId::Lower, MpeZoneId::Upper] {
            if !self.config.is_zone_active(zone) {
                continue;
            }
            let master = zone.master_channel();
            if self.members.contains_key(&master) {
                return Err(MpeAllocError::InvariantViolation {
                    detail: format!("主通道 {} 不得出现在成员通道表中", master),
                });
            }
            if !seen.insert(master) {
                return Err(MpeAllocError::InvariantViolation {
                    detail: format!("主通道 {} 出现重复占用", master),
                });
            }
            for ch in self.config.member_channels(zone) {
                if !seen.insert(ch) {
                    return Err(MpeAllocError::InvariantViolation {
                        detail: format!("成员通道 {} 在分区间发生重叠", ch),
                    });
                }
                let state = match self.members.get(&ch) {
                    Some(s) => s,
                    None => {
                        return Err(MpeAllocError::InvariantViolation {
                            detail: format!("成员通道 {} 缺失状态记录", ch),
                        });
                    }
                };
                if state.zone != zone {
                    return Err(MpeAllocError::InvariantViolation {
                        detail: format!("成员通道 {} 归属分区不一致", ch),
                    });
                }
                for voice in &state.voices {
                    if voice.channel != ch || voice.zone != zone {
                        return Err(MpeAllocError::InvariantViolation {
                            detail: format!(
                                "复音 {} 的通道或分区与所在成员状态不一致",
                                voice.voice_id.0
                            ),
                        });
                    }
                }
            }
        }
        Ok(())
    }

    fn pick_free_channel(
        &self,
        zone: MpeZoneId,
        member_channels: &[u8],
        note: u8,
    ) -> Option<(u8, bool)> {
        let len = member_channels.len();
        if len == 0 {
            return None;
        }
        let cursor = match self.rr_cursors.get(&zone) {
            Some(c) => *c % len,
            None => 0,
        };

        let mut best_same_note: Option<(u64, usize, u8)> = None;
        let mut best_lru: Option<(u64, usize, u8)> = None;

        for offset in 0..len {
            let idx = (cursor + offset) % len;
            let ch = member_channels[idx];
            if let Some(state) = self.members.get(&ch) {
                if state.is_free() {
                    let tie = if self.config.round_robin_on_tie {
                        offset
                    } else {
                        idx
                    };
                    if state.last_note == Some(note) {
                        let cand = (state.last_released_tick, tie, ch);
                        let replace = match best_same_note {
                            None => true,
                            Some(cur) => cand < cur,
                        };
                        if replace {
                            best_same_note = Some(cand);
                        }
                    }
                    let cand = (state.last_released_tick, tie, ch);
                    let replace = match best_lru {
                        None => true,
                        Some(cur) => cand < cur,
                    };
                    if replace {
                        best_lru = Some(cand);
                    }
                }
            }
        }

        if let Some((_, _, ch)) = best_same_note {
            return Some((ch, true));
        }
        best_lru.map(|(_, _, ch)| (ch, false))
    }

    fn advance_rr_cursor(&mut self, zone: MpeZoneId, member_channels: &[u8], chosen: u8) {
        if let Some(pos) = member_channels.iter().position(|c| *c == chosen) {
            let next = (pos + 1) % member_channels.len();
            self.rr_cursors.insert(zone, next);
        }
    }

    fn pick_stack_channel(&self, member_channels: &[u8]) -> Option<u8> {
        let mut best: Option<(usize, u64, u8)> = None;
        for ch in member_channels {
            if let Some(state) = self.members.get(ch) {
                if state.voices.len() < self.config.per_channel_note_limit as usize {
                    let oldest = state
                        .voices
                        .iter()
                        .map(|v| v.started_at_tick)
                        .min()
                        .unwrap_or(0);
                    let cand = (state.voices.len(), oldest, *ch);
                    let replace = match best {
                        None => true,
                        Some(cur) => cand < cur,
                    };
                    if replace {
                        best = Some(cand);
                    }
                }
            }
        }
        best.map(|(_, _, ch)| ch)
    }

    fn pick_victim(&self, _zone: MpeZoneId, member_channels: &[u8]) -> Option<(u8, usize)> {
        let mut best_key: Option<(u64, u64, u64, u64)> = None;
        let mut best_loc: Option<(u8, usize)> = None;

        for ch in member_channels {
            if let Some(state) = self.members.get(ch) {
                for (idx, v) in state.voices.iter().enumerate() {
                    let key = match self.config.steal_policy {
                        VoiceStealPolicy::Oldest => (v.started_at_tick, v.voice_id.0, 0, 0),
                        VoiceStealPolicy::LowestVelocity => {
                            (v.velocity as u64, v.started_at_tick, v.voice_id.0, 0)
                        }
                        VoiceStealPolicy::ReleasedFirstThenOldest => (
                            v.phase.steal_priority_rank() as u64,
                            v.started_at_tick,
                            v.voice_id.0,
                            0,
                        ),
                        VoiceStealPolicy::LowestPitch => {
                            (v.note as u64, v.started_at_tick, v.voice_id.0, 0)
                        }
                        VoiceStealPolicy::HighestPitch => {
                            ((127 - v.note) as u64, v.started_at_tick, v.voice_id.0, 0)
                        }
                        VoiceStealPolicy::StackSameNote => (v.started_at_tick, v.voice_id.0, 0, 0),
                        VoiceStealPolicy::Reject => return None,
                    };
                    let replace = match best_key {
                        None => true,
                        Some(cur) => key < cur,
                    };
                    if replace {
                        best_key = Some(key);
                        best_loc = Some((*ch, idx));
                    }
                }
            }
        }
        best_loc
    }

    fn apply_master_pitch_bend(
        &mut self,
        zone: MpeZoneId,
        value: i16,
    ) -> Result<ControlRouteResult, MpeAllocError> {
        if let Some(g) = self.global_controls.get_mut(&zone) {
            g.master_pitch_bend = value;
        }
        Ok(ControlRouteResult::GlobalApplied {
            zone,
            controller_kind: GlobalControlKind::MasterPitchBend,
            affected_members: self.config.member_channels(zone),
        })
    }

    fn apply_member_pitch_bend(
        &mut self,
        zone: MpeZoneId,
        channel: u8,
        value: i16,
        tick: u64,
    ) -> Result<ControlRouteResult, MpeAllocError> {
        if let Some(state) = self.members.get_mut(&channel) {
            state.expression.pitch_bend = value;
            for v in &mut state.voices {
                v.last_touched_tick = tick;
            }
        }
        Ok(ControlRouteResult::MemberApplied {
            zone,
            channel,
            controller_kind: MemberControlKind::PitchBend,
        })
    }

    fn apply_master_pressure(
        &mut self,
        zone: MpeZoneId,
        value: u8,
    ) -> Result<ControlRouteResult, MpeAllocError> {
        if let Some(g) = self.global_controls.get_mut(&zone) {
            g.master_pressure = value;
        }
        Ok(ControlRouteResult::GlobalApplied {
            zone,
            controller_kind: GlobalControlKind::MasterChannelPressure,
            affected_members: self.config.member_channels(zone),
        })
    }

    fn apply_member_pressure(
        &mut self,
        zone: MpeZoneId,
        channel: u8,
        value: u8,
        tick: u64,
    ) -> Result<ControlRouteResult, MpeAllocError> {
        if let Some(state) = self.members.get_mut(&channel) {
            state.expression.pressure = value;
            for v in &mut state.voices {
                v.last_touched_tick = tick;
            }
        }
        Ok(ControlRouteResult::MemberApplied {
            zone,
            channel,
            controller_kind: MemberControlKind::ChannelPressure,
        })
    }

    fn apply_poly_pressure(
        &mut self,
        zone: MpeZoneId,
        channel: u8,
        note: u8,
        value: u8,
        tick: u64,
    ) -> Result<ControlRouteResult, MpeAllocError> {
        if let Some(state) = self.members.get_mut(&channel) {
            state.expression.poly_pressure.insert(note, value);
            for v in &mut state.voices {
                if v.note == note {
                    v.last_touched_tick = tick;
                }
            }
        }
        Ok(ControlRouteResult::MemberApplied {
            zone,
            channel,
            controller_kind: MemberControlKind::PolyPressure(note),
        })
    }

    fn apply_program_change(
        &mut self,
        zone: MpeZoneId,
        program: u8,
    ) -> Result<ControlRouteResult, MpeAllocError> {
        if let Some(g) = self.global_controls.get_mut(&zone) {
            g.program = Some(program);
        }
        Ok(ControlRouteResult::GlobalApplied {
            zone,
            controller_kind: GlobalControlKind::ProgramChange,
            affected_members: self.config.member_channels(zone),
        })
    }

    fn apply_master_cc(
        &mut self,
        zone: MpeZoneId,
        controller: u8,
        value: u8,
        tick: u64,
    ) -> Result<ControlRouteResult, MpeAllocError> {
        let mut released_notes = Vec::new();
        let kind = match controller {
            0 => {
                if let Some(g) = self.global_controls.get_mut(&zone) {
                    g.bank_msb = value;
                }
                GlobalControlKind::BankSelectMsb
            }
            1 => {
                if let Some(g) = self.global_controls.get_mut(&zone) {
                    g.master_mod_wheel_cc1 = value;
                }
                GlobalControlKind::ModWheel
            }
            7 => {
                if let Some(g) = self.global_controls.get_mut(&zone) {
                    g.volume_cc7 = value;
                }
                GlobalControlKind::Volume
            }
            10 => {
                if let Some(g) = self.global_controls.get_mut(&zone) {
                    g.pan_cc10 = value;
                }
                GlobalControlKind::Pan
            }
            11 => {
                if let Some(g) = self.global_controls.get_mut(&zone) {
                    g.expression_cc11 = value;
                }
                GlobalControlKind::Expression
            }
            32 => {
                if let Some(g) = self.global_controls.get_mut(&zone) {
                    g.bank_lsb = value;
                }
                GlobalControlKind::BankSelectLsb
            }
            64 => {
                let was_on = match self.global_controls.get(&zone) {
                    Some(g) => g.sustain_cc64,
                    None => false,
                };
                let now_on = value >= 64;
                if let Some(g) = self.global_controls.get_mut(&zone) {
                    g.sustain_cc64 = now_on;
                }
                if was_on && !now_on {
                    for ch in self.config.member_channels(zone) {
                        if let Some(state) = self.members.get_mut(&ch) {
                            let mut kept = Vec::new();
                            let mut removed_any = false;
                            for v in state.voices.drain(..) {
                                if v.phase == VoicePhase::SustainHeld {
                                    released_notes.push((ch, v.note));
                                    removed_any = true;
                                } else {
                                    kept.push(v);
                                }
                            }
                            state.voices = kept;
                            if removed_any {
                                state.last_released_tick = tick;
                            }
                        }
                    }
                    return Ok(ControlRouteResult::SustainReleased {
                        zone,
                        released_notes,
                    });
                }
                GlobalControlKind::SustainPedal
            }
            66 => {
                if let Some(g) = self.global_controls.get_mut(&zone) {
                    g.sostenuto_cc66 = value >= 64;
                }
                GlobalControlKind::SostenutoPedal
            }
            67 => {
                if let Some(g) = self.global_controls.get_mut(&zone) {
                    g.soft_cc67 = value >= 64;
                }
                GlobalControlKind::SoftPedal
            }
            other => {
                if let Some(g) = self.global_controls.get_mut(&zone) {
                    g.general_ccs.insert(other, value);
                }
                GlobalControlKind::OtherGlobalCc(other)
            }
        };

        Ok(ControlRouteResult::GlobalApplied {
            zone,
            controller_kind: kind,
            affected_members: self.config.member_channels(zone),
        })
    }

    fn apply_member_cc(
        &mut self,
        zone: MpeZoneId,
        channel: u8,
        controller: u8,
        value: u8,
        tick: u64,
    ) -> Result<ControlRouteResult, MpeAllocError> {
        let master_only = match controller {
            0 => Some(GlobalControlKind::BankSelectMsb),
            7 => Some(GlobalControlKind::Volume),
            10 => Some(GlobalControlKind::Pan),
            32 => Some(GlobalControlKind::BankSelectLsb),
            64 => Some(GlobalControlKind::SustainPedal),
            66 => Some(GlobalControlKind::SostenutoPedal),
            67 => Some(GlobalControlKind::SoftPedal),
            _ => None,
        };
        if let Some(kind) = master_only {
            return Ok(ControlRouteResult::IgnoredMasterOnlyOnMember {
                zone,
                channel,
                controller_kind: kind,
            });
        }
        let kind = match controller {
            74 => {
                if let Some(state) = self.members.get_mut(&channel) {
                    state.expression.slide_cc74 = value;
                    for v in &mut state.voices {
                        v.last_touched_tick = tick;
                    }
                }
                MemberControlKind::SlideCc74
            }
            other => MemberControlKind::OtherMemberCc(other),
        };
        Ok(ControlRouteResult::MemberApplied {
            zone,
            channel,
            controller_kind: kind,
        })
    }

    fn reset_zone_voices(
        &mut self,
        zone: MpeZoneId,
        tick: u64,
    ) -> Result<ControlRouteResult, MpeAllocError> {
        let mut released_voices = 0usize;
        for ch in self.config.member_channels(zone) {
            if let Some(state) = self.members.get_mut(&ch) {
                released_voices += state.voices.len();
                state.voices.clear();
                state.expression.reset();
                state.last_released_tick = tick;
            }
        }
        Ok(ControlRouteResult::ZoneReset {
            zone,
            released_voices,
        })
    }

    fn reset_member_voices(
        &mut self,
        zone: MpeZoneId,
        channel: u8,
        tick: u64,
    ) -> Result<ControlRouteResult, MpeAllocError> {
        let mut released_voices = 0usize;
        if let Some(state) = self.members.get_mut(&channel) {
            released_voices = state.voices.len();
            state.voices.clear();
            state.expression.reset();
            state.last_released_tick = tick;
        }
        let _ = released_voices;
        Ok(ControlRouteResult::MemberApplied {
            zone,
            channel,
            controller_kind: MemberControlKind::OtherMemberCc(123),
        })
    }

    fn reset_zone_controllers(
        &mut self,
        zone: MpeZoneId,
    ) -> Result<ControlRouteResult, MpeAllocError> {
        if let Some(g) = self.global_controls.get_mut(&zone) {
            g.reset_controllers();
        }
        let affected = self.config.member_channels(zone);
        for ch in &affected {
            if let Some(state) = self.members.get_mut(ch) {
                state.expression.reset();
            }
        }
        Ok(ControlRouteResult::GlobalApplied {
            zone,
            controller_kind: GlobalControlKind::OtherGlobalCc(121),
            affected_members: affected,
        })
    }

    fn reset_member_controllers(
        &mut self,
        zone: MpeZoneId,
        channel: u8,
    ) -> Result<ControlRouteResult, MpeAllocError> {
        if let Some(state) = self.members.get_mut(&channel) {
            state.expression.reset();
        }
        Ok(ControlRouteResult::MemberApplied {
            zone,
            channel,
            controller_kind: MemberControlKind::OtherMemberCc(121),
        })
    }
}

#[cfg(test)]
mod tests;
