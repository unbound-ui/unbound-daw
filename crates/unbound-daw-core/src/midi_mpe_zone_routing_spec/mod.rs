use std::error::Error;
use std::fmt;

const LOWER_MASTER_CHANNEL: u8 = 1;
const UPPER_MASTER_CHANNEL: u8 = 16;
const MIN_CHANNEL: u8 = 1;
const MAX_CHANNEL: u8 = 16;
const MAX_SINGLE_ZONE_MEMBERS: u8 = 15;
const MAX_DUAL_ZONE_TOTAL_MEMBERS: u8 = 14;
const MIN_PITCH_BEND_SEMITONES: u8 = 1;
const MAX_PITCH_BEND_SEMITONES: u8 = 96;
const MAX_PITCH_BEND_CENTS: u8 = 99;
const DEFAULT_MEMBER_BEND_SEMITONES: u8 = 48;
const DEFAULT_MASTER_BEND_SEMITONES: u8 = 2;
const MIN_PITCH_BEND_SIGNED: i16 = -8192;
const MAX_PITCH_BEND_SIGNED: i16 = 8191;
const PITCH_BEND_CENTER_U16: u16 = 8192;
const MAX_MIDI_7BIT: u8 = 127;
const CC_RPN_MSB: u8 = 101;
const CC_RPN_LSB: u8 = 100;
const CC_DATA_ENTRY_MSB: u8 = 6;
const CC_DATA_ENTRY_LSB: u8 = 38;
const CC_SLIDE_74: u8 = 74;
const RPN_PITCH_BEND_MSB: u8 = 0;
const RPN_PITCH_BEND_LSB: u8 = 0;
const RPN_MPE_CONFIG_MSB: u8 = 0;
const RPN_MPE_CONFIG_LSB: u8 = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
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

    pub fn master_channel_zero_based(self) -> u8 {
        self.master_channel() - 1
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Lower => "下分区",
            Self::Upper => "上分区",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MpeChannelRole {
    Master { zone: MpeZoneKind },
    Member { zone: MpeZoneKind },
    Unassigned,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MpeExpressionAxis {
    PitchBend,
    SlideCc74,
    ChannelPressure,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceStealPolicy {
    OldestActive,
    LowestVelocity,
    RejectWhenFull,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MpeZoneRoutingError {
    InvalidChannel {
        channel: u8,
    },
    MemberCountOutOfRange {
        zone: MpeZoneKind,
        count: u8,
        max_allowed: u8,
    },
    ZoneOverlap {
        lower_members: u8,
        upper_members: u8,
        max_total: u8,
    },
    InvalidPitchBendRangeSemitones {
        semitones: u8,
    },
    InvalidPitchBendRangeCents {
        cents: u8,
    },
    PitchBendValueOutOfRange {
        value: i16,
    },
    InvalidNoteNumber {
        note: u8,
    },
    InvalidControlValue {
        cc: u8,
        value: u8,
    },
    InvalidRpnData {
        msb: u8,
        lsb: u8,
    },
    InvalidMcmMessage {
        master_channel: u8,
    },
    ZoneDisabled {
        zone: MpeZoneKind,
    },
    NoAvailableMemberChannel {
        zone: MpeZoneKind,
    },
    VoiceNotFound {
        zone: MpeZoneKind,
        channel: u8,
        note: u8,
    },
    ChannelNotRoutable {
        channel: u8,
    },
}

impl fmt::Display for MpeZoneRoutingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel { channel } => {
                write!(f, "MIDI 通道号无效：{}，有效范围为 1 到 16", channel)
            }
            Self::MemberCountOutOfRange {
                zone,
                count,
                max_allowed,
            } => write!(
                f,
                "{}成员通道数超限：{}，允许上限为 {}",
                zone.label_zh(),
                count,
                max_allowed
            ),
            Self::ZoneOverlap {
                lower_members,
                upper_members,
                max_total,
            } => write!(
                f,
                "上下分区成员通道重叠或超限：下分区 {} + 上分区 {} 超过双分区上限 {}",
                lower_members, upper_members, max_total
            ),
            Self::InvalidPitchBendRangeSemitones { semitones } => {
                write!(f, "音高弯音半音范围无效：{}，有效范围为 1 到 96", semitones)
            }
            Self::InvalidPitchBendRangeCents { cents } => {
                write!(f, "音高弯音音分范围无效：{}，有效范围为 0 到 99", cents)
            }
            Self::PitchBendValueOutOfRange { value } => write!(
                f,
                "14 位音高弯音值超限：{}，有效范围为 -8192 到 8191",
                value
            ),
            Self::InvalidNoteNumber { note } => {
                write!(f, "MIDI 音符编号无效：{}，有效范围为 0 到 127", note)
            }
            Self::InvalidControlValue { cc, value } => write!(
                f,
                "MIDI 控制器 CC{} 数值无效：{}，有效范围为 0 到 127",
                cc, value
            ),
            Self::InvalidRpnData { msb, lsb } => write!(
                f,
                "RPN 14 位数据字节无效：MSB={} LSB={}，有效范围为 0 到 127",
                msb, lsb
            ),
            Self::InvalidMcmMessage { master_channel } => write!(
                f,
                "MPE 配置消息主通道无效：{}，仅允许通道 1 或通道 16",
                master_channel
            ),
            Self::ZoneDisabled { zone } => {
                write!(f, "{}当前未启用，无法分配音符", zone.label_zh())
            }
            Self::NoAvailableMemberChannel { zone } => {
                write!(
                    f,
                    "{}成员通道已全部占满，且当前策略拒绝抢占",
                    zone.label_zh()
                )
            }
            Self::VoiceNotFound {
                zone,
                channel,
                note,
            } => write!(
                f,
                "{}通道 {} 未找到音符 {} 的活动发声记录",
                zone.label_zh(),
                channel,
                note
            ),
            Self::ChannelNotRoutable { channel } => {
                write!(f, "MIDI 通道 {} 未归属任何已启用的 MPE 分区", channel)
            }
        }
    }
}

impl Error for MpeZoneRoutingError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RpnPitchBendMessages {
    pub rpn_msb: u8,
    pub rpn_lsb: u8,
    pub data_msb: u8,
    pub data_lsb: u8,
}

impl RpnPitchBendMessages {
    pub fn to_cc_sequence(self) -> [(u8, u8); 4] {
        [
            (CC_RPN_MSB, self.rpn_msb),
            (CC_RPN_LSB, self.rpn_lsb),
            (CC_DATA_ENTRY_MSB, self.data_msb),
            (CC_DATA_ENTRY_LSB, self.data_lsb),
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PitchBendRangeSpec {
    pub semitones: u8,
    pub cents: u8,
}

impl PitchBendRangeSpec {
    pub fn new(semitones: u8, cents: u8) -> Result<Self, MpeZoneRoutingError> {
        if !(MIN_PITCH_BEND_SEMITONES..=MAX_PITCH_BEND_SEMITONES).contains(&semitones) {
            return Err(MpeZoneRoutingError::InvalidPitchBendRangeSemitones { semitones });
        }
        if cents > MAX_PITCH_BEND_CENTS {
            return Err(MpeZoneRoutingError::InvalidPitchBendRangeCents { cents });
        }
        Ok(Self { semitones, cents })
    }

    pub fn default_member() -> Self {
        Self {
            semitones: DEFAULT_MEMBER_BEND_SEMITONES,
            cents: 0,
        }
    }

    pub fn default_master() -> Self {
        Self {
            semitones: DEFAULT_MASTER_BEND_SEMITONES,
            cents: 0,
        }
    }

    pub fn validate(self) -> Result<(), MpeZoneRoutingError> {
        let _ = Self::new(self.semitones, self.cents)?;
        Ok(())
    }

    pub fn total_semitones(self) -> f64 {
        f64::from(self.semitones) + f64::from(self.cents) / 100.0
    }

    pub fn raw_to_semitones(self, raw_signed: i16) -> Result<f64, MpeZoneRoutingError> {
        if !(MIN_PITCH_BEND_SIGNED..=MAX_PITCH_BEND_SIGNED).contains(&raw_signed) {
            return Err(MpeZoneRoutingError::PitchBendValueOutOfRange { value: raw_signed });
        }
        let norm = if raw_signed < 0 {
            f64::from(raw_signed) / 8192.0
        } else {
            f64::from(raw_signed) / 8191.0
        };
        Ok(norm * self.total_semitones())
    }

    pub fn semitones_to_raw(self, offset_semitones: f64) -> i16 {
        let span = self.total_semitones();
        if span <= 0.0 || !offset_semitones.is_finite() {
            return 0;
        }
        let norm = (offset_semitones / span).clamp(-1.0, 1.0);
        let scaled = if norm < 0.0 {
            (norm * 8192.0).round()
        } else {
            (norm * 8191.0).round()
        };
        let clamped = scaled.clamp(
            f64::from(MIN_PITCH_BEND_SIGNED),
            f64::from(MAX_PITCH_BEND_SIGNED),
        );
        clamped as i16
    }

    pub fn to_rpn_messages(self) -> RpnPitchBendMessages {
        RpnPitchBendMessages {
            rpn_msb: RPN_PITCH_BEND_MSB,
            rpn_lsb: RPN_PITCH_BEND_LSB,
            data_msb: self.semitones,
            data_lsb: self.cents,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct McmMessageSpec {
    pub master_channel: u8,
    pub member_count: u8,
}

impl McmMessageSpec {
    pub fn new(master_channel: u8, member_count: u8) -> Result<Self, MpeZoneRoutingError> {
        let zone = match master_channel {
            LOWER_MASTER_CHANNEL => MpeZoneKind::Lower,
            UPPER_MASTER_CHANNEL => MpeZoneKind::Upper,
            _ => return Err(MpeZoneRoutingError::InvalidMcmMessage { master_channel }),
        };
        if member_count > MAX_SINGLE_ZONE_MEMBERS {
            return Err(MpeZoneRoutingError::MemberCountOutOfRange {
                zone,
                count: member_count,
                max_allowed: MAX_SINGLE_ZONE_MEMBERS,
            });
        }
        Ok(Self {
            master_channel,
            member_count,
        })
    }

    pub fn target_zone(self) -> Result<MpeZoneKind, MpeZoneRoutingError> {
        match self.master_channel {
            LOWER_MASTER_CHANNEL => Ok(MpeZoneKind::Lower),
            UPPER_MASTER_CHANNEL => Ok(MpeZoneKind::Upper),
            _ => Err(MpeZoneRoutingError::InvalidMcmMessage {
                master_channel: self.master_channel,
            }),
        }
    }

    pub fn to_cc_sequence(self) -> [(u8, u8); 4] {
        [
            (CC_RPN_MSB, RPN_MPE_CONFIG_MSB),
            (CC_RPN_LSB, RPN_MPE_CONFIG_LSB),
            (CC_DATA_ENTRY_MSB, self.member_count),
            (CC_DATA_ENTRY_LSB, 0),
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MpeZoneLayout {
    pub lower_members: u8,
    pub upper_members: u8,
    pub lower_member_bend: PitchBendRangeSpec,
    pub lower_master_bend: PitchBendRangeSpec,
    pub upper_member_bend: PitchBendRangeSpec,
    pub upper_master_bend: PitchBendRangeSpec,
}

impl MpeZoneLayout {
    pub fn new(lower_members: u8, upper_members: u8) -> Result<Self, MpeZoneRoutingError> {
        let layout = Self {
            lower_members,
            upper_members,
            lower_member_bend: PitchBendRangeSpec::default_member(),
            lower_master_bend: PitchBendRangeSpec::default_master(),
            upper_member_bend: PitchBendRangeSpec::default_member(),
            upper_master_bend: PitchBendRangeSpec::default_master(),
        };
        layout.validate()?;
        Ok(layout)
    }

    pub fn disabled() -> Self {
        Self {
            lower_members: 0,
            upper_members: 0,
            lower_member_bend: PitchBendRangeSpec::default_member(),
            lower_master_bend: PitchBendRangeSpec::default_master(),
            upper_member_bend: PitchBendRangeSpec::default_member(),
            upper_master_bend: PitchBendRangeSpec::default_master(),
        }
    }

    pub fn single_lower(members: u8) -> Result<Self, MpeZoneRoutingError> {
        Self::new(members, 0)
    }

    pub fn single_upper(members: u8) -> Result<Self, MpeZoneRoutingError> {
        Self::new(0, members)
    }

    pub fn dual(lower_members: u8, upper_members: u8) -> Result<Self, MpeZoneRoutingError> {
        if lower_members == 0 || upper_members == 0 {
            return Self::new(lower_members, upper_members);
        }
        Self::new(lower_members, upper_members)
    }

    pub fn with_pitch_bend_ranges(
        mut self,
        zone: MpeZoneKind,
        member_range: PitchBendRangeSpec,
        master_range: PitchBendRangeSpec,
    ) -> Result<Self, MpeZoneRoutingError> {
        member_range.validate()?;
        master_range.validate()?;
        match zone {
            MpeZoneKind::Lower => {
                self.lower_member_bend = member_range;
                self.lower_master_bend = master_range;
            }
            MpeZoneKind::Upper => {
                self.upper_member_bend = member_range;
                self.upper_master_bend = master_range;
            }
        }
        Ok(self)
    }

    pub fn validate(&self) -> Result<(), MpeZoneRoutingError> {
        if self.lower_members > MAX_SINGLE_ZONE_MEMBERS {
            return Err(MpeZoneRoutingError::MemberCountOutOfRange {
                zone: MpeZoneKind::Lower,
                count: self.lower_members,
                max_allowed: MAX_SINGLE_ZONE_MEMBERS,
            });
        }
        if self.upper_members > MAX_SINGLE_ZONE_MEMBERS {
            return Err(MpeZoneRoutingError::MemberCountOutOfRange {
                zone: MpeZoneKind::Upper,
                count: self.upper_members,
                max_allowed: MAX_SINGLE_ZONE_MEMBERS,
            });
        }
        if self.lower_members > 0 && self.upper_members > 0 {
            let total = self.lower_members.saturating_add(self.upper_members);
            if total > MAX_DUAL_ZONE_TOTAL_MEMBERS {
                return Err(MpeZoneRoutingError::ZoneOverlap {
                    lower_members: self.lower_members,
                    upper_members: self.upper_members,
                    max_total: MAX_DUAL_ZONE_TOTAL_MEMBERS,
                });
            }
        }
        self.lower_member_bend.validate()?;
        self.lower_master_bend.validate()?;
        self.upper_member_bend.validate()?;
        self.upper_master_bend.validate()?;
        Ok(())
    }

    pub fn is_zone_enabled(&self, zone: MpeZoneKind) -> bool {
        self.member_count(zone) > 0
    }

    pub fn member_count(&self, zone: MpeZoneKind) -> u8 {
        match zone {
            MpeZoneKind::Lower => self.lower_members,
            MpeZoneKind::Upper => self.upper_members,
        }
    }

    pub fn member_channel_bounds(&self, zone: MpeZoneKind) -> Option<(u8, u8)> {
        match zone {
            MpeZoneKind::Lower => {
                if self.lower_members == 0 {
                    None
                } else {
                    Some((2, 1 + self.lower_members))
                }
            }
            MpeZoneKind::Upper => {
                if self.upper_members == 0 {
                    None
                } else {
                    Some((16 - self.upper_members, 15))
                }
            }
        }
    }

    pub fn route_channel(&self, channel: u8) -> Result<MpeChannelRole, MpeZoneRoutingError> {
        validate_channel(channel)?;
        if self.lower_members > 0 {
            if channel == LOWER_MASTER_CHANNEL {
                return Ok(MpeChannelRole::Master {
                    zone: MpeZoneKind::Lower,
                });
            }
            if channel >= 2 && channel <= 1 + self.lower_members {
                return Ok(MpeChannelRole::Member {
                    zone: MpeZoneKind::Lower,
                });
            }
        }
        if self.upper_members > 0 {
            if channel == UPPER_MASTER_CHANNEL {
                return Ok(MpeChannelRole::Master {
                    zone: MpeZoneKind::Upper,
                });
            }
            if channel >= 16 - self.upper_members && channel <= 15 {
                return Ok(MpeChannelRole::Member {
                    zone: MpeZoneKind::Upper,
                });
            }
        }
        Ok(MpeChannelRole::Unassigned)
    }

    pub fn effective_bend_range(
        &self,
        channel: u8,
    ) -> Result<Option<PitchBendRangeSpec>, MpeZoneRoutingError> {
        match self.route_channel(channel)? {
            MpeChannelRole::Master {
                zone: MpeZoneKind::Lower,
            } => Ok(Some(self.lower_master_bend)),
            MpeChannelRole::Member {
                zone: MpeZoneKind::Lower,
            } => Ok(Some(self.lower_member_bend)),
            MpeChannelRole::Master {
                zone: MpeZoneKind::Upper,
            } => Ok(Some(self.upper_master_bend)),
            MpeChannelRole::Member {
                zone: MpeZoneKind::Upper,
            } => Ok(Some(self.upper_member_bend)),
            MpeChannelRole::Unassigned => Ok(None),
        }
    }

    pub fn mcm_for_zone(&self, zone: MpeZoneKind) -> McmMessageSpec {
        McmMessageSpec {
            master_channel: zone.master_channel(),
            member_count: self.member_count(zone),
        }
    }

    pub fn apply_mcm(&mut self, msg: McmMessageSpec) -> Result<(), MpeZoneRoutingError> {
        let zone = msg.target_zone()?;
        if msg.member_count > MAX_SINGLE_ZONE_MEMBERS {
            return Err(MpeZoneRoutingError::MemberCountOutOfRange {
                zone,
                count: msg.member_count,
                max_allowed: MAX_SINGLE_ZONE_MEMBERS,
            });
        }
        match zone {
            MpeZoneKind::Lower => {
                self.lower_members = msg.member_count;
                if msg.member_count == MAX_SINGLE_ZONE_MEMBERS {
                    self.upper_members = 0;
                } else if self.lower_members > 0 && self.upper_members > 0 {
                    let allowed_upper = MAX_DUAL_ZONE_TOTAL_MEMBERS - self.lower_members;
                    if self.upper_members > allowed_upper {
                        self.upper_members = allowed_upper;
                    }
                }
            }
            MpeZoneKind::Upper => {
                self.upper_members = msg.member_count;
                if msg.member_count == MAX_SINGLE_ZONE_MEMBERS {
                    self.lower_members = 0;
                } else if self.lower_members > 0 && self.upper_members > 0 {
                    let allowed_lower = MAX_DUAL_ZONE_TOTAL_MEMBERS - self.upper_members;
                    if self.lower_members > allowed_lower {
                        self.lower_members = allowed_lower;
                    }
                }
            }
        }
        self.validate()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MpeVoiceAllocation {
    pub zone: MpeZoneKind,
    pub channel: u8,
    pub note: u8,
    pub velocity: u8,
    pub order: u64,
    pub active: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MpeAllocationOutcome {
    pub channel: u8,
    pub evicted: Option<MpeVoiceAllocation>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoutedExpression {
    pub zone: MpeZoneKind,
    pub is_master: bool,
    pub channel: u8,
    pub axis: MpeExpressionAxis,
    pub normalized: f64,
    pub semitones: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MpeZoneRouter {
    layout: MpeZoneLayout,
    steal_policy: VoiceStealPolicy,
    slots: [Option<MpeVoiceAllocation>; 16],
    last_release_stamp: [u64; 16],
    next_order: u64,
}

impl MpeZoneRouter {
    pub fn new(
        layout: MpeZoneLayout,
        steal_policy: VoiceStealPolicy,
    ) -> Result<Self, MpeZoneRoutingError> {
        layout.validate()?;
        Ok(Self {
            layout,
            steal_policy,
            slots: [None; 16],
            last_release_stamp: [0; 16],
            next_order: 1,
        })
    }

    pub fn layout(&self) -> &MpeZoneLayout {
        &self.layout
    }

    pub fn steal_policy(&self) -> VoiceStealPolicy {
        self.steal_policy
    }

    pub fn set_layout(&mut self, layout: MpeZoneLayout) -> Result<(), MpeZoneRoutingError> {
        layout.validate()?;
        self.layout = layout;
        for idx in 0..16 {
            let channel = (idx as u8) + 1;
            let keep = match self.slots[idx] {
                Some(voice) => {
                    matches!(
                        self.layout.route_channel(channel),
                        Ok(MpeChannelRole::Member { zone }) if zone == voice.zone
                    )
                }
                None => true,
            };
            if !keep {
                self.slots[idx] = None;
            }
        }
        Ok(())
    }

    pub fn allocate_note(
        &mut self,
        zone: MpeZoneKind,
        note: u8,
        velocity: u8,
    ) -> Result<MpeAllocationOutcome, MpeZoneRoutingError> {
        if note > MAX_MIDI_7BIT {
            return Err(MpeZoneRoutingError::InvalidNoteNumber { note });
        }
        if velocity > MAX_MIDI_7BIT {
            return Err(MpeZoneRoutingError::InvalidControlValue {
                cc: 0,
                value: velocity,
            });
        }
        let (start_ch, end_ch) = self
            .layout
            .member_channel_bounds(zone)
            .ok_or(MpeZoneRoutingError::ZoneDisabled { zone })?;

        let mut best_idle: Option<(u8, u64)> = None;
        for ch in start_ch..=end_ch {
            let idx = (ch - 1) as usize;
            if self.slots[idx].is_none() {
                let stamp = self.last_release_stamp[idx];
                let pick = match best_idle {
                    None => true,
                    Some((_, best_stamp)) => stamp < best_stamp,
                };
                if pick {
                    best_idle = Some((ch, stamp));
                }
            }
        }

        let (chosen_ch, evicted) = if let Some((ch, _)) = best_idle {
            (ch, None)
        } else {
            let victim_ch = self.choose_steal_victim(zone, start_ch, end_ch)?;
            let prev = self.slots[(victim_ch - 1) as usize].take();
            (victim_ch, prev)
        };

        let order = self.next_order;
        self.next_order = self.next_order.saturating_add(1);
        self.slots[(chosen_ch - 1) as usize] = Some(MpeVoiceAllocation {
            zone,
            channel: chosen_ch,
            note,
            velocity,
            order,
            active: true,
        });
        Ok(MpeAllocationOutcome {
            channel: chosen_ch,
            evicted,
        })
    }

    pub fn release_note(
        &mut self,
        zone: MpeZoneKind,
        channel: u8,
        note: u8,
    ) -> Result<MpeVoiceAllocation, MpeZoneRoutingError> {
        validate_channel(channel)?;
        if note > MAX_MIDI_7BIT {
            return Err(MpeZoneRoutingError::InvalidNoteNumber { note });
        }
        let idx = (channel - 1) as usize;
        match self.slots[idx] {
            Some(mut voice) if voice.zone == zone && voice.note == note => {
                voice.active = false;
                self.slots[idx] = None;
                self.last_release_stamp[idx] = self.next_order;
                self.next_order = self.next_order.saturating_add(1);
                Ok(voice)
            }
            _ => Err(MpeZoneRoutingError::VoiceNotFound {
                zone,
                channel,
                note,
            }),
        }
    }

    pub fn active_voice_count(&self, zone: MpeZoneKind) -> usize {
        self.slots
            .iter()
            .filter(|slot| matches!(slot, Some(voice) if voice.zone == zone && voice.active))
            .count()
    }

    pub fn channel_state(
        &self,
        channel: u8,
    ) -> Result<Option<MpeVoiceAllocation>, MpeZoneRoutingError> {
        validate_channel(channel)?;
        Ok(self.slots[(channel - 1) as usize])
    }

    pub fn all_notes_off(&mut self, zone: MpeZoneKind) -> Result<usize, MpeZoneRoutingError> {
        if !self.layout.is_zone_enabled(zone) {
            return Err(MpeZoneRoutingError::ZoneDisabled { zone });
        }
        let mut cleared = 0usize;
        for idx in 0..16 {
            let matches_zone = matches!(self.slots[idx], Some(voice) if voice.zone == zone);
            if matches_zone {
                self.slots[idx] = None;
                self.last_release_stamp[idx] = self.next_order;
                self.next_order = self.next_order.saturating_add(1);
                cleared += 1;
            }
        }
        Ok(cleared)
    }

    pub fn route_pitch_bend(
        &self,
        channel: u8,
        raw_signed: i16,
    ) -> Result<RoutedExpression, MpeZoneRoutingError> {
        let (zone, is_master, bend_spec) = match self.layout.route_channel(channel)? {
            MpeChannelRole::Master { zone } => {
                let spec = match zone {
                    MpeZoneKind::Lower => self.layout.lower_master_bend,
                    MpeZoneKind::Upper => self.layout.upper_master_bend,
                };
                (zone, true, spec)
            }
            MpeChannelRole::Member { zone } => {
                let spec = match zone {
                    MpeZoneKind::Lower => self.layout.lower_member_bend,
                    MpeZoneKind::Upper => self.layout.upper_member_bend,
                };
                (zone, false, spec)
            }
            MpeChannelRole::Unassigned => {
                return Err(MpeZoneRoutingError::ChannelNotRoutable { channel });
            }
        };
        let semitones = bend_spec.raw_to_semitones(raw_signed)?;
        let normalized = if raw_signed < 0 {
            f64::from(raw_signed) / 8192.0
        } else {
            f64::from(raw_signed) / 8191.0
        };
        Ok(RoutedExpression {
            zone,
            is_master,
            channel,
            axis: MpeExpressionAxis::PitchBend,
            normalized,
            semitones: Some(semitones),
        })
    }

    pub fn route_slide_cc74(
        &self,
        channel: u8,
        value: u8,
    ) -> Result<RoutedExpression, MpeZoneRoutingError> {
        if value > MAX_MIDI_7BIT {
            return Err(MpeZoneRoutingError::InvalidControlValue {
                cc: CC_SLIDE_74,
                value,
            });
        }
        let (zone, is_master) = self.resolve_zone_role(channel)?;
        Ok(RoutedExpression {
            zone,
            is_master,
            channel,
            axis: MpeExpressionAxis::SlideCc74,
            normalized: f64::from(value) / 127.0,
            semitones: None,
        })
    }

    pub fn route_pressure(
        &self,
        channel: u8,
        value: u8,
    ) -> Result<RoutedExpression, MpeZoneRoutingError> {
        if value > MAX_MIDI_7BIT {
            return Err(MpeZoneRoutingError::InvalidControlValue { cc: 0, value });
        }
        let (zone, is_master) = self.resolve_zone_role(channel)?;
        Ok(RoutedExpression {
            zone,
            is_master,
            channel,
            axis: MpeExpressionAxis::ChannelPressure,
            normalized: f64::from(value) / 127.0,
            semitones: None,
        })
    }

    fn resolve_zone_role(&self, channel: u8) -> Result<(MpeZoneKind, bool), MpeZoneRoutingError> {
        match self.layout.route_channel(channel)? {
            MpeChannelRole::Master { zone } => Ok((zone, true)),
            MpeChannelRole::Member { zone } => Ok((zone, false)),
            MpeChannelRole::Unassigned => Err(MpeZoneRoutingError::ChannelNotRoutable { channel }),
        }
    }

    fn choose_steal_victim(
        &self,
        zone: MpeZoneKind,
        start_ch: u8,
        end_ch: u8,
    ) -> Result<u8, MpeZoneRoutingError> {
        match self.steal_policy {
            VoiceStealPolicy::RejectWhenFull => {
                Err(MpeZoneRoutingError::NoAvailableMemberChannel { zone })
            }
            VoiceStealPolicy::OldestActive => {
                let mut best: Option<(u8, u64)> = None;
                for ch in start_ch..=end_ch {
                    if let Some(voice) = self.slots[(ch - 1) as usize] {
                        let pick = match best {
                            None => true,
                            Some((_, best_order)) => voice.order < best_order,
                        };
                        if pick {
                            best = Some((ch, voice.order));
                        }
                    }
                }
                match best {
                    Some((ch, _)) => Ok(ch),
                    None => Err(MpeZoneRoutingError::NoAvailableMemberChannel { zone }),
                }
            }
            VoiceStealPolicy::LowestVelocity => {
                let mut best: Option<(u8, u8, u64)> = None;
                for ch in start_ch..=end_ch {
                    if let Some(voice) = self.slots[(ch - 1) as usize] {
                        let pick = match best {
                            None => true,
                            Some((_, best_vel, best_order)) => {
                                voice.velocity < best_vel
                                    || (voice.velocity == best_vel && voice.order < best_order)
                            }
                        };
                        if pick {
                            best = Some((ch, voice.velocity, voice.order));
                        }
                    }
                }
                match best {
                    Some((ch, _, _)) => Ok(ch),
                    None => Err(MpeZoneRoutingError::NoAvailableMemberChannel { zone }),
                }
            }
        }
    }
}

pub fn decode_14bit_pitch_bend(lsb: u8, msb: u8) -> Result<i16, MpeZoneRoutingError> {
    if lsb > MAX_MIDI_7BIT || msb > MAX_MIDI_7BIT {
        return Err(MpeZoneRoutingError::InvalidRpnData { msb, lsb });
    }
    let unsigned = (u16::from(msb) << 7) | u16::from(lsb);
    Ok(unsigned as i16 - PITCH_BEND_CENTER_U16 as i16)
}

pub fn encode_14bit_pitch_bend(raw_signed: i16) -> Result<(u8, u8), MpeZoneRoutingError> {
    if !(MIN_PITCH_BEND_SIGNED..=MAX_PITCH_BEND_SIGNED).contains(&raw_signed) {
        return Err(MpeZoneRoutingError::PitchBendValueOutOfRange { value: raw_signed });
    }
    let unsigned = (i32::from(raw_signed) + i32::from(PITCH_BEND_CENTER_U16)) as u16;
    let lsb = (unsigned & 0x7F) as u8;
    let msb = ((unsigned >> 7) & 0x7F) as u8;
    Ok((lsb, msb))
}

fn validate_channel(channel: u8) -> Result<(), MpeZoneRoutingError> {
    if !(MIN_CHANNEL..=MAX_CHANNEL).contains(&channel) {
        return Err(MpeZoneRoutingError::InvalidChannel { channel });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
