use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIDI_CHANNEL_COUNT: u8 = 16;
const LOWER_MASTER_CHANNEL: u8 = 0;
const UPPER_MASTER_CHANNEL: u8 = 15;
const MAX_MEMBER_CHANNELS: u8 = 15;
const MAX_DUAL_ZONE_MEMBER_SUM: u8 = 14;
const DEFAULT_MASTER_PB_SEMITONES: u8 = 2;
const DEFAULT_MEMBER_PB_SEMITONES: u8 = 48;
const MAX_PB_SEMITONES: u8 = 96;
const MAX_PB_CENTS: u8 = 99;
const PB_14BIT_CENTER: u16 = 8192;
const PB_14BIT_MAX: u16 = 16383;
const CC_TIMBRE_SLIDE: u8 = 74;
const CC_MAX_VALUE: u8 = 127;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MpeZoneKind {
    Lower,
    Upper,
}

impl MpeZoneKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Lower => "下声部区域",
            Self::Upper => "上声部区域",
        }
    }

    pub fn master_channel(self) -> u8 {
        match self {
            Self::Lower => LOWER_MASTER_CHANNEL,
            Self::Upper => UPPER_MASTER_CHANNEL,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelRole {
    LowerMaster,
    LowerMember,
    UpperMaster,
    UpperMember,
    Unassigned,
}

impl ChannelRole {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::LowerMaster => "下区主通道",
            Self::LowerMember => "下区成员通道",
            Self::UpperMaster => "上区主通道",
            Self::UpperMember => "上区成员通道",
            Self::Unassigned => "未分配通道",
        }
    }

    pub fn zone(self) -> Option<MpeZoneKind> {
        match self {
            Self::LowerMaster | Self::LowerMember => Some(MpeZoneKind::Lower),
            Self::UpperMaster | Self::UpperMember => Some(MpeZoneKind::Upper),
            Self::Unassigned => None,
        }
    }

    pub fn is_master(self) -> bool {
        matches!(self, Self::LowerMaster | Self::UpperMaster)
    }

    pub fn is_member(self) -> bool {
        matches!(self, Self::LowerMember | Self::UpperMember)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PitchBendRange {
    pub semitones: u8,
    pub cents: u8,
}

impl PitchBendRange {
    pub fn master_default() -> Self {
        Self {
            semitones: DEFAULT_MASTER_PB_SEMITONES,
            cents: 0,
        }
    }

    pub fn member_default() -> Self {
        Self {
            semitones: DEFAULT_MEMBER_PB_SEMITONES,
            cents: 0,
        }
    }

    pub fn new(semitones: u8, cents: u8) -> Result<Self, MpeZoneSpecError> {
        let range = Self { semitones, cents };
        range.validate(None, "弯音范围")?;
        Ok(range)
    }

    pub fn total_cents(self) -> u16 {
        u16::from(self.semitones) * 100 + u16::from(self.cents)
    }

    pub fn validate(
        self,
        zone: Option<MpeZoneKind>,
        scope_zh: &'static str,
    ) -> Result<(), MpeZoneSpecError> {
        if self.semitones > MAX_PB_SEMITONES {
            return Err(MpeZoneSpecError::PitchBendSemitonesOutOfRange {
                zone,
                scope_zh,
                actual: self.semitones,
                max_allowed: MAX_PB_SEMITONES,
            });
        }
        if self.cents > MAX_PB_CENTS {
            return Err(MpeZoneSpecError::PitchBendCentsOutOfRange {
                zone,
                scope_zh,
                actual: self.cents,
                max_allowed: MAX_PB_CENTS,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MpeZoneSpec {
    pub kind: MpeZoneKind,
    pub master_channel: u8,
    pub member_count: u8,
    pub master_pitch_bend: PitchBendRange,
    pub member_pitch_bend: PitchBendRange,
}

impl MpeZoneSpec {
    pub fn lower_default(member_count: u8) -> Self {
        Self {
            kind: MpeZoneKind::Lower,
            master_channel: LOWER_MASTER_CHANNEL,
            member_count,
            master_pitch_bend: PitchBendRange::master_default(),
            member_pitch_bend: PitchBendRange::member_default(),
        }
    }

    pub fn upper_default(member_count: u8) -> Self {
        Self {
            kind: MpeZoneKind::Upper,
            master_channel: UPPER_MASTER_CHANNEL,
            member_count,
            master_pitch_bend: PitchBendRange::master_default(),
            member_pitch_bend: PitchBendRange::member_default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedZone {
    pub kind: MpeZoneKind,
    pub master_channel: u8,
    pub member_count: u8,
    pub member_channels: BTreeSet<u8>,
    pub member_start_channel: u8,
    pub member_end_channel: u8,
    pub master_pitch_bend: PitchBendRange,
    pub member_pitch_bend: PitchBendRange,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MpeDualZoneConfig {
    pub lower: Option<MpeZoneSpec>,
    pub upper: Option<MpeZoneSpec>,
}

impl MpeDualZoneConfig {
    pub fn single_lower_default() -> Self {
        Self {
            lower: Some(MpeZoneSpec::lower_default(MAX_MEMBER_CHANNELS)),
            upper: None,
        }
    }

    pub fn split_default(lower_members: u8, upper_members: u8) -> Self {
        Self {
            lower: if lower_members > 0 {
                Some(MpeZoneSpec::lower_default(lower_members))
            } else {
                None
            },
            upper: if upper_members > 0 {
                Some(MpeZoneSpec::upper_default(upper_members))
            } else {
                None
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MpeZoneLayoutReport {
    pub lower_zone: Option<ValidatedZone>,
    pub upper_zone: Option<ValidatedZone>,
    pub channel_roles: BTreeMap<u8, ChannelRole>,
    pub occupied_channels: BTreeSet<u8>,
    pub unassigned_channels: BTreeSet<u8>,
    pub total_member_channels: u8,
    pub fingerprint_fnv1a64: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MpeMessageKind {
    NoteOn,
    NoteOff,
    PitchBend { value_14bit: u16 },
    ChannelPressure { value: u8 },
    ControlChange { controller: u8, value: u8 },
    PolyKeyPressure { value: u8 },
    ProgramChange { program: u8 },
    McmRpn { member_count: u8 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MpeChannelMessage {
    pub channel: u8,
    pub kind: MpeMessageKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MpeRoutingAuditReport {
    pub total_messages: usize,
    pub zone_message_counts: BTreeMap<MpeZoneKind, usize>,
    pub master_channel_messages: usize,
    pub member_channel_messages: usize,
    pub unassigned_channel_messages: usize,
    pub slide_cc74_messages: usize,
    pub mcm_update_messages: usize,
    pub pitch_bend_messages: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MpeZoneSpecError {
    InvalidChannelIndex {
        channel: u8,
    },
    MasterChannelMismatch {
        zone: MpeZoneKind,
        expected: u8,
        actual: u8,
    },
    ZoneKindMismatch {
        expected: MpeZoneKind,
        actual: MpeZoneKind,
    },
    MemberCountOutOfRange {
        zone: MpeZoneKind,
        actual: u8,
        max_allowed: u8,
    },
    ZonesOverlap {
        lower_member_count: u8,
        upper_member_count: u8,
        max_combined_members: u8,
        overlapping_channels: BTreeSet<u8>,
    },
    PitchBendSemitonesOutOfRange {
        zone: Option<MpeZoneKind>,
        scope_zh: &'static str,
        actual: u8,
        max_allowed: u8,
    },
    PitchBendCentsOutOfRange {
        zone: Option<MpeZoneKind>,
        scope_zh: &'static str,
        actual: u8,
        max_allowed: u8,
    },
    PitchBendValueOutOfRange {
        value_14bit: u16,
    },
    ZeroPitchBendRange,
    PitchBendOffsetOutOfRange {
        offset_cents: i32,
        max_abs_cents: i32,
    },
    InvalidMcmMemberCount {
        msb: u8,
    },
    InvalidMidiDataByte {
        controller_label_zh: &'static str,
        value: u8,
    },
    NoteOnMasterChannelForbidden {
        zone: MpeZoneKind,
        channel: u8,
    },
    PolyKeyPressureForbidden {
        zone: MpeZoneKind,
        channel: u8,
    },
    McmOnNonMasterChannel {
        channel: u8,
    },
}

impl MpeZoneSpecError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidChannelIndex { channel } => {
                format!("无效的 MIDI 通道号：{channel}（合法范围为 0..=15）")
            }
            Self::MasterChannelMismatch {
                zone,
                expected,
                actual,
            } => format!(
                "{}主通道不匹配：期望通道 {expected}，实际为 {actual}",
                zone.label_zh()
            ),
            Self::ZoneKindMismatch { expected, actual } => format!(
                "区域配置槽位与区域类型不一致：期望{}，实际为{}",
                expected.label_zh(),
                actual.label_zh()
            ),
            Self::MemberCountOutOfRange {
                zone,
                actual,
                max_allowed,
            } => format!(
                "{}成员通道数量越界：实际 {actual}，允许上限为 {max_allowed}",
                zone.label_zh()
            ),
            Self::ZonesOverlap {
                lower_member_count,
                upper_member_count,
                max_combined_members,
                overlapping_channels,
            } => format!(
                "下声部区域（{lower_member_count} 个成员通道）与上声部区域（{upper_member_count} 个成员通道）重叠：双区总成员上限为 {max_combined_members}，冲突通道 {:?}",
                overlapping_channels
            ),
            Self::PitchBendSemitonesOutOfRange {
                zone,
                scope_zh,
                actual,
                max_allowed,
            } => match zone {
                Some(z) => format!(
                    "{}{}半音数越界：实际 {actual}，允许上限为 {max_allowed}",
                    z.label_zh(),
                    scope_zh
                ),
                None => format!("{scope_zh}半音数越界：实际 {actual}，允许上限为 {max_allowed}"),
            },
            Self::PitchBendCentsOutOfRange {
                zone,
                scope_zh,
                actual,
                max_allowed,
            } => match zone {
                Some(z) => format!(
                    "{}{}音分数越界：实际 {actual}，允许上限为 {max_allowed}",
                    z.label_zh(),
                    scope_zh
                ),
                None => format!("{scope_zh}音分数越界：实际 {actual}，允许上限为 {max_allowed}"),
            },
            Self::PitchBendValueOutOfRange { value_14bit } => {
                format!("14 位弯音值越界：{value_14bit}（合法范围为 0..=16383）")
            }
            Self::ZeroPitchBendRange => "弯音范围为 0，无法执行弯音编码或解码换算".to_string(),
            Self::PitchBendOffsetOutOfRange {
                offset_cents,
                max_abs_cents,
            } => format!("目标弯音偏移 {offset_cents} 音分超出当前弯音范围 ±{max_abs_cents} 音分"),
            Self::InvalidMcmMemberCount { msb } => {
                format!("MPE 配置消息成员通道数非法：{msb}（合法范围为 0..=15）")
            }
            Self::InvalidMidiDataByte {
                controller_label_zh,
                value,
            } => format!("{controller_label_zh}数据字节越界：{value}（合法范围为 0..=127）"),
            Self::NoteOnMasterChannelForbidden { zone, channel } => format!(
                "禁止向已启用的{}主通道（通道 {channel}）发送音符开关消息",
                zone.label_zh()
            ),
            Self::PolyKeyPressureForbidden { zone, channel } => format!(
                "已启用的{}（通道 {channel}）禁止使用复音触后消息，请改用通道压力",
                zone.label_zh()
            ),
            Self::McmOnNonMasterChannel { channel } => {
                format!("MPE 配置消息仅允许发送到主通道 0 或 15，实际通道为 {channel}")
            }
        }
    }
}

impl fmt::Display for MpeZoneSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for MpeZoneSpecError {}

pub fn default_master_pitch_bend_semitones() -> u8 {
    DEFAULT_MASTER_PB_SEMITONES
}

pub fn default_member_pitch_bend_semitones() -> u8 {
    DEFAULT_MEMBER_PB_SEMITONES
}

pub fn max_dual_zone_member_sum() -> u8 {
    MAX_DUAL_ZONE_MEMBER_SUM
}

pub fn parse_mcm_member_count(msb: u8) -> Result<u8, MpeZoneSpecError> {
    if msb > MAX_MEMBER_CHANNELS {
        return Err(MpeZoneSpecError::InvalidMcmMemberCount { msb });
    }
    Ok(msb)
}

pub fn validate_single_zone(
    spec: MpeZoneSpec,
    expected_kind: MpeZoneKind,
) -> Result<Option<ValidatedZone>, MpeZoneSpecError> {
    if spec.kind != expected_kind {
        return Err(MpeZoneSpecError::ZoneKindMismatch {
            expected: expected_kind,
            actual: spec.kind,
        });
    }
    let expected_master = spec.kind.master_channel();
    if spec.master_channel != expected_master {
        return Err(MpeZoneSpecError::MasterChannelMismatch {
            zone: spec.kind,
            expected: expected_master,
            actual: spec.master_channel,
        });
    }
    if spec.member_count > MAX_MEMBER_CHANNELS {
        return Err(MpeZoneSpecError::MemberCountOutOfRange {
            zone: spec.kind,
            actual: spec.member_count,
            max_allowed: MAX_MEMBER_CHANNELS,
        });
    }
    spec.master_pitch_bend
        .validate(Some(spec.kind), "主通道弯音范围")?;
    spec.member_pitch_bend
        .validate(Some(spec.kind), "成员通道弯音范围")?;
    if spec.member_count == 0 {
        return Ok(None);
    }
    let (member_start_channel, member_end_channel) = match spec.kind {
        MpeZoneKind::Lower => (1, spec.member_count),
        MpeZoneKind::Upper => (UPPER_MASTER_CHANNEL - spec.member_count, 14),
    };
    let mut member_channels = BTreeSet::new();
    for ch in member_start_channel..=member_end_channel {
        member_channels.insert(ch);
    }
    Ok(Some(ValidatedZone {
        kind: spec.kind,
        master_channel: expected_master,
        member_count: spec.member_count,
        member_channels,
        member_start_channel,
        member_end_channel,
        master_pitch_bend: spec.master_pitch_bend,
        member_pitch_bend: spec.member_pitch_bend,
    }))
}

pub fn validate_dual_zone_config(
    config: MpeDualZoneConfig,
) -> Result<MpeZoneLayoutReport, MpeZoneSpecError> {
    let lower_zone = match config.lower {
        Some(spec) => validate_single_zone(spec, MpeZoneKind::Lower)?,
        None => None,
    };
    let upper_zone = match config.upper {
        Some(spec) => validate_single_zone(spec, MpeZoneKind::Upper)?,
        None => None,
    };
    if let (Some(lower), Some(upper)) = (&lower_zone, &upper_zone) {
        let mut overlapping_channels = BTreeSet::new();
        if lower.member_channels.contains(&upper.master_channel) {
            overlapping_channels.insert(upper.master_channel);
        }
        if upper.member_channels.contains(&lower.master_channel) {
            overlapping_channels.insert(lower.master_channel);
        }
        for ch in lower.member_channels.intersection(&upper.member_channels) {
            overlapping_channels.insert(*ch);
        }
        if !overlapping_channels.is_empty() {
            return Err(MpeZoneSpecError::ZonesOverlap {
                lower_member_count: lower.member_count,
                upper_member_count: upper.member_count,
                max_combined_members: MAX_DUAL_ZONE_MEMBER_SUM,
                overlapping_channels,
            });
        }
    }

    let mut channel_roles = BTreeMap::new();
    for ch in 0..MIDI_CHANNEL_COUNT {
        channel_roles.insert(ch, ChannelRole::Unassigned);
    }
    if let Some(lower) = &lower_zone {
        channel_roles.insert(lower.master_channel, ChannelRole::LowerMaster);
        for ch in &lower.member_channels {
            channel_roles.insert(*ch, ChannelRole::LowerMember);
        }
    }
    if let Some(upper) = &upper_zone {
        channel_roles.insert(upper.master_channel, ChannelRole::UpperMaster);
        for ch in &upper.member_channels {
            channel_roles.insert(*ch, ChannelRole::UpperMember);
        }
    }

    let mut occupied_channels = BTreeSet::new();
    let mut unassigned_channels = BTreeSet::new();
    for (ch, role) in &channel_roles {
        if *role == ChannelRole::Unassigned {
            unassigned_channels.insert(*ch);
        } else {
            occupied_channels.insert(*ch);
        }
    }

    let lower_count = lower_zone.as_ref().map_or(0, |z| z.member_count);
    let upper_count = upper_zone.as_ref().map_or(0, |z| z.member_count);
    let total_member_channels = lower_count + upper_count;
    let fingerprint_fnv1a64 =
        compute_layout_fingerprint(lower_zone.as_ref(), upper_zone.as_ref(), &channel_roles);

    Ok(MpeZoneLayoutReport {
        lower_zone,
        upper_zone,
        channel_roles,
        occupied_channels,
        unassigned_channels,
        total_member_channels,
        fingerprint_fnv1a64,
    })
}

pub fn lookup_channel_role(
    report: &MpeZoneLayoutReport,
    channel: u8,
) -> Result<ChannelRole, MpeZoneSpecError> {
    if channel >= MIDI_CHANNEL_COUNT {
        return Err(MpeZoneSpecError::InvalidChannelIndex { channel });
    }
    Ok(report
        .channel_roles
        .get(&channel)
        .copied()
        .unwrap_or(ChannelRole::Unassigned))
}

pub fn encode_pitch_bend_14bit(
    offset_cents: i32,
    range: PitchBendRange,
) -> Result<u16, MpeZoneSpecError> {
    range.validate(None, "弯音编码范围")?;
    let max_abs_cents = i32::from(range.total_cents());
    if max_abs_cents == 0 {
        return Err(MpeZoneSpecError::ZeroPitchBendRange);
    }
    if offset_cents.saturating_abs() > max_abs_cents {
        return Err(MpeZoneSpecError::PitchBendOffsetOutOfRange {
            offset_cents,
            max_abs_cents,
        });
    }
    let scale = if offset_cents >= 0 {
        i64::from(PB_14BIT_MAX - PB_14BIT_CENTER)
    } else {
        i64::from(PB_14BIT_CENTER)
    };
    let numer = i64::from(offset_cents) * scale;
    let denom = i64::from(max_abs_cents);
    let delta = if numer >= 0 {
        (numer + denom / 2) / denom
    } else {
        (numer - denom / 2) / denom
    };
    let raw = (i64::from(PB_14BIT_CENTER) + delta).clamp(0, i64::from(PB_14BIT_MAX));
    u16::try_from(raw).map_err(|_| MpeZoneSpecError::PitchBendValueOutOfRange {
        value_14bit: PB_14BIT_MAX,
    })
}

pub fn decode_pitch_bend_cents(
    value_14bit: u16,
    range: PitchBendRange,
) -> Result<i32, MpeZoneSpecError> {
    range.validate(None, "弯音解码范围")?;
    if value_14bit > PB_14BIT_MAX {
        return Err(MpeZoneSpecError::PitchBendValueOutOfRange { value_14bit });
    }
    let max_abs_cents = i64::from(range.total_cents());
    if max_abs_cents == 0 {
        return Err(MpeZoneSpecError::ZeroPitchBendRange);
    }
    let delta = i64::from(value_14bit) - i64::from(PB_14BIT_CENTER);
    let denom = if delta >= 0 {
        i64::from(PB_14BIT_MAX - PB_14BIT_CENTER)
    } else {
        i64::from(PB_14BIT_CENTER)
    };
    let numer = delta * max_abs_cents;
    let rounded = if numer >= 0 {
        (numer + denom / 2) / denom
    } else {
        (numer - denom / 2) / denom
    };
    i32::try_from(rounded).map_err(|_| MpeZoneSpecError::PitchBendValueOutOfRange { value_14bit })
}

pub fn audit_message_routing(
    report: &MpeZoneLayoutReport,
    messages: &[MpeChannelMessage],
) -> Result<MpeRoutingAuditReport, MpeZoneSpecError> {
    let mut zone_message_counts = BTreeMap::new();
    let mut master_channel_messages = 0_usize;
    let mut member_channel_messages = 0_usize;
    let mut unassigned_channel_messages = 0_usize;
    let mut slide_cc74_messages = 0_usize;
    let mut mcm_update_messages = 0_usize;
    let mut pitch_bend_messages = 0_usize;

    for msg in messages {
        let role = lookup_channel_role(report, msg.channel)?;
        if let Some(zone) = role.zone() {
            *zone_message_counts.entry(zone).or_insert(0) += 1;
        }
        if role.is_master() {
            master_channel_messages += 1;
        } else if role.is_member() {
            member_channel_messages += 1;
        } else {
            unassigned_channel_messages += 1;
        }

        match msg.kind {
            MpeMessageKind::NoteOn | MpeMessageKind::NoteOff => {
                if let Some(zone) = role.zone()
                    && role.is_master()
                {
                    return Err(MpeZoneSpecError::NoteOnMasterChannelForbidden {
                        zone,
                        channel: msg.channel,
                    });
                }
            }
            MpeMessageKind::PitchBend { value_14bit } => {
                if value_14bit > PB_14BIT_MAX {
                    return Err(MpeZoneSpecError::PitchBendValueOutOfRange { value_14bit });
                }
                pitch_bend_messages += 1;
            }
            MpeMessageKind::ChannelPressure { value } => {
                if value > CC_MAX_VALUE {
                    return Err(MpeZoneSpecError::InvalidMidiDataByte {
                        controller_label_zh: "通道压力",
                        value,
                    });
                }
            }
            MpeMessageKind::ControlChange { controller, value } => {
                if controller > CC_MAX_VALUE {
                    return Err(MpeZoneSpecError::InvalidMidiDataByte {
                        controller_label_zh: "控制变更编号",
                        value: controller,
                    });
                }
                if value > CC_MAX_VALUE {
                    return Err(MpeZoneSpecError::InvalidMidiDataByte {
                        controller_label_zh: "控制变更取值",
                        value,
                    });
                }
                if controller == CC_TIMBRE_SLIDE {
                    slide_cc74_messages += 1;
                }
            }
            MpeMessageKind::PolyKeyPressure { value } => {
                if value > CC_MAX_VALUE {
                    return Err(MpeZoneSpecError::InvalidMidiDataByte {
                        controller_label_zh: "复音触后",
                        value,
                    });
                }
                if let Some(zone) = role.zone() {
                    return Err(MpeZoneSpecError::PolyKeyPressureForbidden {
                        zone,
                        channel: msg.channel,
                    });
                }
            }
            MpeMessageKind::ProgramChange { program } => {
                if program > CC_MAX_VALUE {
                    return Err(MpeZoneSpecError::InvalidMidiDataByte {
                        controller_label_zh: "音色切换编号",
                        value: program,
                    });
                }
            }
            MpeMessageKind::McmRpn { member_count } => {
                if msg.channel != LOWER_MASTER_CHANNEL && msg.channel != UPPER_MASTER_CHANNEL {
                    return Err(MpeZoneSpecError::McmOnNonMasterChannel {
                        channel: msg.channel,
                    });
                }
                parse_mcm_member_count(member_count)?;
                mcm_update_messages += 1;
            }
        }
    }

    Ok(MpeRoutingAuditReport {
        total_messages: messages.len(),
        zone_message_counts,
        master_channel_messages,
        member_channel_messages,
        unassigned_channel_messages,
        slide_cc74_messages,
        mcm_update_messages,
        pitch_bend_messages,
    })
}

fn fnv1a_update(mut hash: u64, byte: u8) -> u64 {
    hash ^= u64::from(byte);
    hash.wrapping_mul(FNV1A_PRIME)
}

fn compute_layout_fingerprint(
    lower: Option<&ValidatedZone>,
    upper: Option<&ValidatedZone>,
    roles: &BTreeMap<u8, ChannelRole>,
) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    for zone_opt in [lower, upper] {
        match zone_opt {
            Some(z) => {
                hash = fnv1a_update(hash, 1);
                hash = fnv1a_update(hash, z.master_channel);
                hash = fnv1a_update(hash, z.member_count);
                hash = fnv1a_update(hash, z.master_pitch_bend.semitones);
                hash = fnv1a_update(hash, z.master_pitch_bend.cents);
                hash = fnv1a_update(hash, z.member_pitch_bend.semitones);
                hash = fnv1a_update(hash, z.member_pitch_bend.cents);
            }
            None => {
                hash = fnv1a_update(hash, 0);
            }
        }
    }
    for (ch, role) in roles {
        hash = fnv1a_update(hash, *ch);
        let role_tag = match role {
            ChannelRole::LowerMaster => 1,
            ChannelRole::LowerMember => 2,
            ChannelRole::UpperMaster => 3,
            ChannelRole::UpperMember => 4,
            ChannelRole::Unassigned => 0,
        };
        hash = fnv1a_update(hash, role_tag);
    }
    hash
}

#[cfg(test)]
mod tests;
