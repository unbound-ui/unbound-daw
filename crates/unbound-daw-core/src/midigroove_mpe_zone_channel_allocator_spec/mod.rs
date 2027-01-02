use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt::{self, Display, Formatter};

const MIDI_CH_COUNT: u8 = 16;
const LOWER_MASTER: u8 = 0;
const UPPER_MASTER: u8 = 15;
const MAX_SINGLE_MEMBERS: u8 = 15;
const MAX_DUAL_MEMBERS: u8 = 14;
const MAX_DATA: u8 = 127;
const MAX_PB: u16 = 16_383;
const PB_CENTER: u16 = 8_192;
const DEF_TIMBRE: u8 = 64;
const MAX_TAIL: u64 = 960_000;
const RPN_NULL: u8 = 0x7F;

type Res<T> = Result<T, MpeAllocatorError>;
type EmitLog = (Vec<PreemptedVoiceRecord>, Vec<EmittedMpeMessage>);
use AllocationReason as AR;
use ChannelOverflowPolicy as OP;
use EmittedMpeMessage as M;
use McmDecodeOutcome as MO;
use MpeAllocatorError as E;
use MpeZoneKind as Z;
use SamePitchRetriggerPolicy as SP;

use MpeZoneRole as R;
use VoiceLifecycleState as V;

fn bump(x: &mut u64, d: u64) {
    *x = x.saturating_add(d);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MpeZoneKind {
    Lower,
    Upper,
}

impl MpeZoneKind {
    pub fn master_channel(self) -> u8 {
        match self {
            Self::Lower => LOWER_MASTER,
            Self::Upper => UPPER_MASTER,
        }
    }
}

impl Display for MpeZoneKind {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Lower => "下分区(Lower Zone)",
            Self::Upper => "上分区(Upper Zone)",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MpeZoneRole {
    Master,
    Member,
    Unassigned,
}

impl Display for MpeZoneRole {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Master => "主通道(Master)",
            Self::Member => "成员通道(Member)",
            Self::Unassigned => "未分配通道",
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MpeAllocatorError {
    InvalidParameter(&'static str, u64, String),
    InvalidZoneMasterChannel(MpeZoneKind, u8),
    InvalidZoneMemberCount(MpeZoneKind, u8, u8),
    ZoneChannelOverlap(u8, u8),
    ZoneDisabled(MpeZoneKind),
    ChannelNotInZone(u8, MpeZoneKind),
    PitchBendRangeMismatch(MpeZoneKind, MpeZoneRole, u8, u8),
    VoiceNotFound(u64),
    TimestampRegression(u64, u64),
    VoicePoolExhausted(MpeZoneKind, usize),
    SameChannelPitchConflict(u8, u8),
    InvalidRpnSequence(u8, String),
}

impl Display for MpeAllocatorError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidParameter(k, v, d) => write!(f, "参数「{k}」数值 {v} 非法：{d}"),
            Self::InvalidZoneMasterChannel(z, c) => write!(
                f,
                "{z}主通道错误：收到通道 {}，要求通道 {}",
                c + 1,
                z.master_channel() + 1
            ),
            Self::InvalidZoneMemberCount(z, r, m) => {
                write!(f, "{z}成员通道数 {r} 越界，上限为 {m}")
            }
            Self::ZoneChannelOverlap(l, u) => {
                write!(f, "上下分区成员通道重叠：下分区 {l} 与上分区 {u} 之和超 14")
            }
            Self::ZoneDisabled(z) => write!(f, "{z}当前未启用，无法执行分配或控制"),
            Self::ChannelNotInZone(c, z) => write!(f, "通道 {} 不属于{z}", c + 1),
            Self::PitchBendRangeMismatch(z, r, s, d) => {
                write!(f, "{z}{r}弯音范围失配：发送端 ±{s} 半音，接收端 ±{d} 半音")
            }
            Self::VoiceNotFound(id) => write!(f, "未找到编号 {id} 的复音记录"),
            Self::TimestampRegression(p, n) => {
                write!(f, "时间戳发生回退：当前 {p} tick，输入 {n} tick")
            }
            Self::VoicePoolExhausted(z, n) => {
                write!(f, "{z}成员声道池已饱和（活跃复音 {n}），策略禁止溢出")
            }
            Self::SameChannelPitchConflict(c, p) => {
                write!(f, "通道 {} 已存在音高 {p} 活跃音符，触发重击保护", c + 1)
            }
            Self::InvalidRpnSequence(c, d) => write!(f, "通道 {} 的 RPN 序列非法：{d}", c + 1),
        }
    }
}

impl Error for MpeAllocatorError {}

fn chk_u8(k: &'static str, v: u8, max: u8, hint: &str) -> Res<()> {
    if v > max {
        Err(E::InvalidParameter(k, u64::from(v), hint.into()))
    } else {
        Ok(())
    }
}

fn chk_ch(c: u8) -> Res<()> {
    chk_u8(
        "channel",
        c,
        MIDI_CH_COUNT - 1,
        "MIDI 通道合法范围为 0..=15",
    )
}

fn chk_pb(v: u16) -> Res<()> {
    if v > MAX_PB {
        Err(E::InvalidParameter(
            "pitch_bend",
            u64::from(v),
            "14-bit 弯音值合法范围为 0..=16383".into(),
        ))
    } else {
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PitchBendRange {
    pub semitones: u8,
    pub cents: u8,
}

impl PitchBendRange {
    pub fn new(semitones: u8, cents: u8) -> Res<Self> {
        chk_u8("semitones", semitones, 96, "弯音半音数上限 96")?;
        chk_u8("cents", cents, 99, "弯音音分数上限 99")?;
        Ok(Self { semitones, cents })
    }

    pub fn default_master() -> Self {
        Self {
            semitones: 2,
            cents: 0,
        }
    }

    pub fn default_member() -> Self {
        Self {
            semitones: 48,
            cents: 0,
        }
    }

    pub fn total_cents(self) -> f64 {
        f64::from(self.semitones) * 100.0 + f64::from(self.cents)
    }

    pub fn bend_to_cents(self, raw: u16) -> Res<f64> {
        chk_pb(raw)?;
        let n = if raw == PB_CENTER {
            0.0
        } else if raw > PB_CENTER {
            f64::from(raw - PB_CENTER) / f64::from(MAX_PB - PB_CENTER)
        } else {
            -f64::from(PB_CENTER - raw) / f64::from(PB_CENTER)
        };
        Ok(n * self.total_cents())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MpeZoneConfig {
    pub zone: MpeZoneKind,
    pub master_channel: u8,
    pub member_count: u8,
    pub master_pitch_bend_range: PitchBendRange,
    pub member_pitch_bend_range: PitchBendRange,
}

impl MpeZoneConfig {
    pub fn new(zone: MpeZoneKind, member_count: u8) -> Res<Self> {
        if member_count > MAX_SINGLE_MEMBERS {
            return Err(E::InvalidZoneMemberCount(
                zone,
                member_count,
                MAX_SINGLE_MEMBERS,
            ));
        }
        Ok(Self {
            zone,
            master_channel: zone.master_channel(),
            member_count,
            master_pitch_bend_range: PitchBendRange::default_master(),
            member_pitch_bend_range: PitchBendRange::default_member(),
        })
    }

    pub fn is_enabled(&self) -> bool {
        self.member_count > 0
    }

    pub fn validate(&self) -> Res<()> {
        if self.master_channel != self.zone.master_channel() {
            return Err(E::InvalidZoneMasterChannel(self.zone, self.master_channel));
        }
        if self.member_count > MAX_SINGLE_MEMBERS {
            return Err(E::InvalidZoneMemberCount(
                self.zone,
                self.member_count,
                MAX_SINGLE_MEMBERS,
            ));
        }
        let (m, p) = (self.master_pitch_bend_range, self.member_pitch_bend_range);
        PitchBendRange::new(m.semitones, m.cents)?;
        PitchBendRange::new(p.semitones, p.cents)?;
        Ok(())
    }

    pub fn member_channels(&self) -> Vec<u8> {
        match self.zone {
            Z::Lower => (1..=self.member_count).collect(),
            Z::Upper => (1..=self.member_count).map(|o| UPPER_MASTER - o).collect(),
        }
    }

    pub fn channel_role(&self, ch: u8) -> MpeZoneRole {
        if !self.is_enabled() || ch >= MIDI_CH_COUNT {
            return R::Unassigned;
        }
        if ch == self.master_channel {
            return R::Master;
        }
        let m = match self.zone {
            Z::Lower => ch >= 1 && ch <= self.member_count,
            Z::Upper => ch >= UPPER_MASTER - self.member_count && ch < UPPER_MASTER,
        };
        if m { R::Member } else { R::Unassigned }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MpeZoneLayout {
    pub lower: MpeZoneConfig,
    pub upper: MpeZoneConfig,
}

impl MpeZoneLayout {
    pub fn single_lower(members: u8) -> Res<Self> {
        Self::dual(members, 0)
    }

    pub fn single_upper(members: u8) -> Res<Self> {
        Self::dual(0, members)
    }

    pub fn dual(lower_members: u8, upper_members: u8) -> Res<Self> {
        let layout = Self {
            lower: MpeZoneConfig::new(Z::Lower, lower_members)?,
            upper: MpeZoneConfig::new(Z::Upper, upper_members)?,
        };
        layout.validate()?;
        Ok(layout)
    }

    pub fn validate(&self) -> Res<()> {
        self.lower.validate()?;
        self.upper.validate()?;
        let (l, u) = (self.lower.member_count, self.upper.member_count);
        if l > 0 && u > 0 && l.saturating_add(u) > MAX_DUAL_MEMBERS {
            return Err(E::ZoneChannelOverlap(l, u));
        }
        Ok(())
    }

    pub fn zone_config(&self, zone: MpeZoneKind) -> &MpeZoneConfig {
        match zone {
            Z::Lower => &self.lower,
            Z::Upper => &self.upper,
        }
    }

    pub fn zone_config_mut(&mut self, zone: MpeZoneKind) -> &mut MpeZoneConfig {
        match zone {
            Z::Lower => &mut self.lower,
            Z::Upper => &mut self.upper,
        }
    }

    pub fn classify_channel(&self, ch: u8) -> Res<(Option<MpeZoneKind>, MpeZoneRole)> {
        chk_ch(ch)?;
        let (lr, ur) = (self.lower.channel_role(ch), self.upper.channel_role(ch));
        if lr != R::Unassigned {
            return Ok((Some(Z::Lower), lr));
        }
        if ur != R::Unassigned {
            return Ok((Some(Z::Upper), ur));
        }
        Ok((None, R::Unassigned))
    }

    pub fn unassigned_channels(&self) -> Vec<u8> {
        (0..MIDI_CH_COUNT)
            .filter(|&c| {
                self.lower.channel_role(c) == R::Unassigned
                    && self.upper.channel_role(c) == R::Unassigned
            })
            .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum McmOverlapPolicy {
    TrimPeerZone,
    RejectOnOverlap,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SamePitchRetriggerPolicy {
    ReuseSameChannelAndCutPrevious,
    AllocateFreshChannelAndReleasePrevious,
    AllowStackedOnDistinctChannel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelOverflowPolicy {
    StealQuietestReleasingFirst,
    StealOldestVoice,
    StealLowestVelocity,
    ShareLeastLoadedChannel,
    RejectOnSaturation,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MpeAllocatorPolicy {
    pub mcm_overlap_policy: McmOverlapPolicy,
    pub same_pitch_policy: SamePitchRetriggerPolicy,
    pub overflow_policy: ChannelOverflowPolicy,
    pub default_release_tail_ticks: u64,
    pub reset_expression_on_channel_alloc: bool,
}

impl Default for MpeAllocatorPolicy {
    fn default() -> Self {
        Self {
            mcm_overlap_policy: McmOverlapPolicy::TrimPeerZone,
            same_pitch_policy: SP::AllocateFreshChannelAndReleasePrevious,
            overflow_policy: OP::StealQuietestReleasingFirst,
            default_release_tail_ticks: 480,
            reset_expression_on_channel_alloc: true,
        }
    }
}

impl MpeAllocatorPolicy {
    pub fn validate(&self) -> Res<()> {
        let t = self.default_release_tail_ticks;
        if t == 0 || t > MAX_TAIL {
            return Err(E::InvalidParameter(
                "default_release_tail_ticks",
                t,
                "离键尾音时长需在 1..=960000 tick 内".into(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceLifecycleState {
    Active,
    Sustained,
    Releasing(u64, u64),
    Reclaimed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AllocatedVoice {
    pub voice_id: u64,
    pub external_note_id: u64,
    pub zone: MpeZoneKind,
    pub channel: u8,
    pub pitch: u8,
    pub velocity: u8,
    pub note_on_tick: u64,
    pub release_tail_ticks: u64,
    pub state: VoiceLifecycleState,
}

impl AllocatedVoice {
    pub fn tail_energy_permille(&self, now: u64) -> u16 {
        match self.state {
            V::Active => 1_000,
            V::Sustained => 850,
            V::Releasing(s, e) => {
                let d = e.saturating_sub(s);
                if now >= e || d == 0 {
                    0
                } else {
                    e.saturating_sub(now)
                        .saturating_mul(1_000)
                        .div_euclid(d)
                        .min(1_000) as u16
                }
            }
            V::Reclaimed => 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemberChannelState {
    pub channel: u8,
    pub zone: MpeZoneKind,
    pub voices: Vec<AllocatedVoice>,
    pub last_became_idle_tick: u64,
    pub total_allocations: u64,
    pub current_pitch_bend: u16,
    pub current_timbre_cc74: u8,
    pub current_pressure: u8,
}

impl MemberChannelState {
    pub fn new(channel: u8, zone: MpeZoneKind) -> Self {
        Self {
            channel,
            zone,
            voices: Vec::new(),
            last_became_idle_tick: 0,
            total_allocations: 0,
            current_pitch_bend: PB_CENTER,
            current_timbre_cc74: DEF_TIMBRE,
            current_pressure: 0,
        }
    }

    pub fn active_count(&self) -> usize {
        self.voices
            .iter()
            .filter(|v| matches!(v.state, V::Active))
            .count()
    }

    pub fn releasing_count(&self) -> usize {
        self.voices
            .iter()
            .filter(|v| matches!(v.state, V::Releasing(_, _)))
            .count()
    }

    pub fn is_completely_idle(&self) -> bool {
        self.voices.is_empty()
    }

    pub fn reset_expression(&mut self) {
        self.current_pitch_bend = PB_CENTER;
        self.current_timbre_cc74 = DEF_TIMBRE;
        self.current_pressure = 0;
    }

    fn has_held(&self, p: u8) -> bool {
        self.voices
            .iter()
            .any(|v| v.pitch == p && matches!(v.state, V::Active | V::Sustained))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZoneMasterExpressionState {
    pub zone: MpeZoneKind,
    pub master_channel: u8,
    pub pitch_bend: u16,
    pub timbre_cc74: u8,
    pub pressure: u8,
    pub sustain_pedal_down: bool,
    pub sostenuto_pedal_down: bool,
}

impl ZoneMasterExpressionState {
    pub fn new(zone: MpeZoneKind) -> Self {
        Self {
            zone,
            master_channel: zone.master_channel(),
            pitch_bend: PB_CENTER,
            timbre_cc74: DEF_TIMBRE,
            pressure: 0,
            sustain_pedal_down: false,
            sostenuto_pedal_down: false,
        }
    }

    pub fn reset_controllers(&mut self) {
        *self = Self::new(self.zone);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmittedMpeMessage {
    NoteOn(u8, u8, u8),
    NoteOff(u8, u8, u8),
    PitchBend(u8, u16),
    ControlChange(u8, u8, u8),
    ChannelPressure(u8, u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AllocationReason {
    LongestIdleChannel,
    LeastLoadedReleasingChannel,
    SamePitchReuseCutPrevious,
    SamePitchFreshChannel,
    OverflowStoleReleasingVoice,
    OverflowStoleOldestVoice,
    OverflowStoleLowestVelocityVoice,
    OverflowSharedLeastLoadedChannel,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreemptedVoiceRecord {
    pub voice_id: u64,
    pub external_note_id: u64,
    pub channel: u8,
    pub pitch: u8,
    pub previous_state: VoiceLifecycleState,
    pub reason_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AllocationDecision {
    pub voice_id: u64,
    pub external_note_id: u64,
    pub zone: MpeZoneKind,
    pub assigned_channel: u8,
    pub pitch: u8,
    pub velocity: u8,
    pub tick: u64,
    pub reason: AllocationReason,
    pub preempted_voices: Vec<PreemptedVoiceRecord>,
    pub emitted_messages: Vec<EmittedMpeMessage>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteOffOutcome {
    pub zone: MpeZoneKind,
    pub affected_voice_ids: Vec<u64>,
    pub transitioned_to_sustained: Vec<u64>,
    pub transitioned_to_releasing: Vec<u64>,
    pub emitted_messages: Vec<EmittedMpeMessage>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReclaimSummary {
    pub tick: u64,
    pub reclaimed_voice_ids: Vec<u64>,
    pub newly_idle_channels: Vec<u8>,
    pub remaining_releasing_voices: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RpnChannelParserState {
    pub rpn_msb: Option<u8>,
    pub rpn_lsb: Option<u8>,
    pub data_entry_msb: Option<u8>,
    pub data_entry_lsb: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum McmDecodeOutcome {
    PendingRpnParameter(u8),
    ZoneConfigured {
        zone: MpeZoneKind,
        member_count: u8,
        auto_trimmed_peer: Option<(MpeZoneKind, u8)>,
        reclaimed_voice_ids: Vec<u64>,
    },
    PitchBendRangeUpdated(MpeZoneKind, MpeZoneRole, u8, PitchBendRange),
    RpnNullReset(u8),
    IgnoredNonMpeRpn(u8, u8, u8),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PitchBendNegotiationEndpoint {
    pub zone: MpeZoneKind,
    pub master_range: PitchBendRange,
    pub member_range: PitchBendRange,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PitchBendNegotiationReport {
    pub zone: MpeZoneKind,
    pub negotiated_master_range: PitchBendRange,
    pub negotiated_member_range: PitchBendRange,
    pub master_matched: bool,
    pub member_matched: bool,
    pub sync_messages: Vec<EmittedMpeMessage>,
    pub summary_zh: String,
}

pub fn encode_rpn_mcm(zone: MpeZoneKind, member_count: u8) -> Res<Vec<EmittedMpeMessage>> {
    if member_count > MAX_SINGLE_MEMBERS {
        return Err(E::InvalidZoneMemberCount(
            zone,
            member_count,
            MAX_SINGLE_MEMBERS,
        ));
    }
    let c = zone.master_channel();
    Ok(vec![
        M::ControlChange(c, 100, 6),
        M::ControlChange(c, 101, 0),
        M::ControlChange(c, 6, member_count),
        M::ControlChange(c, 100, RPN_NULL),
        M::ControlChange(c, 101, RPN_NULL),
    ])
}

pub fn encode_rpn_pitch_bend_range(ch: u8, range: PitchBendRange) -> Res<Vec<EmittedMpeMessage>> {
    chk_ch(ch)?;
    PitchBendRange::new(range.semitones, range.cents)?;
    Ok(vec![
        M::ControlChange(ch, 100, 0),
        M::ControlChange(ch, 101, 0),
        M::ControlChange(ch, 6, range.semitones),
        M::ControlChange(ch, 38, range.cents),
        M::ControlChange(ch, 100, RPN_NULL),
        M::ControlChange(ch, 101, RPN_NULL),
    ])
}

pub fn negotiate_pitch_bend_ranges(
    layout: &MpeZoneLayout,
    s: &PitchBendNegotiationEndpoint,
    r: &PitchBendNegotiationEndpoint,
    strict: bool,
) -> Res<PitchBendNegotiationReport> {
    if s.zone != r.zone {
        return Err(E::InvalidRpnSequence(
            s.zone.master_channel(),
            "弯音范围协商两端分区不一致".into(),
        ));
    }
    let (z, cfg) = (s.zone, layout.zone_config(s.zone));
    if !cfg.is_enabled() {
        return Err(E::ZoneDisabled(z));
    }
    for x in [
        s.master_range,
        s.member_range,
        r.master_range,
        r.member_range,
    ] {
        PitchBendRange::new(x.semitones, x.cents)?;
    }
    let (mm, pm) = (
        s.master_range == r.master_range,
        s.member_range == r.member_range,
    );
    if strict && !mm {
        return Err(E::PitchBendRangeMismatch(
            z,
            R::Master,
            s.master_range.semitones,
            r.master_range.semitones,
        ));
    }
    if strict && !pm {
        return Err(E::PitchBendRangeMismatch(
            z,
            R::Member,
            s.member_range.semitones,
            r.member_range.semitones,
        ));
    }
    let nm = if s.master_range.total_cents() <= r.master_range.total_cents() {
        s.master_range
    } else {
        r.master_range
    };
    let np = if s.member_range.total_cents() <= r.member_range.total_cents() {
        s.member_range
    } else {
        r.member_range
    };
    let mut sync_messages = encode_rpn_pitch_bend_range(cfg.master_channel, nm)?;
    for mch in cfg.member_channels() {
        sync_messages.extend(encode_rpn_pitch_bend_range(mch, np)?);
    }
    let mode = if mm && pm {
        "完全一致"
    } else {
        "按保守交集收敛"
    };
    let summary_zh = format!(
        "{z}弯音范围协商{mode}：主通道 ±{} 半音，成员通道 ±{} 半音",
        nm.semitones, np.semitones
    );
    Ok(PitchBendNegotiationReport {
        zone: z,
        negotiated_master_range: nm,
        negotiated_member_range: np,
        master_matched: mm,
        member_matched: pm,
        sync_messages,
        summary_zh,
    })
}

fn push_preempted(log: &mut EmitLog, v: &AllocatedVoice, ch: u8, msg: &str) {
    log.1.push(M::NoteOff(ch, v.pitch, 0));
    log.0.push(PreemptedVoiceRecord {
        voice_id: v.voice_id,
        external_note_id: v.external_note_id,
        channel: ch,
        pitch: v.pitch,
        previous_state: v.state,
        reason_zh: msg.into(),
    });
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelLoadSnapshot {
    pub channel: u8,
    pub zone: MpeZoneKind,
    pub active_voices: usize,
    pub sustained_voices: usize,
    pub releasing_voices: usize,
    pub total_allocations: u64,
    pub last_became_idle_tick: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MpeAllocatorMetrics {
    pub total_allocations: u64,
    pub same_pitch_retriggers: u64,
    pub overflow_steals: u64,
    pub overflow_shares: u64,
    pub release_reclaims: u64,
    pub mcm_reconfigurations: u64,
    pub pitch_bend_range_updates: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MpeAllocatorDiagnosticsReport {
    pub current_tick: u64,
    pub lower_member_count: u8,
    pub upper_member_count: u8,
    pub unassigned_channels: Vec<u8>,
    pub channel_snapshots: Vec<ChannelLoadSnapshot>,
    pub metrics: MpeAllocatorMetrics,
    pub max_allocation_skew: u64,
    pub summary_zh: String,
    pub advisories_zh: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct MpeZoneChannelAllocator {
    layout: MpeZoneLayout,
    policy: MpeAllocatorPolicy,
    current_tick: u64,
    next_voice_id: u64,
    rr_cursor: BTreeMap<MpeZoneKind, usize>,
    members: BTreeMap<u8, MemberChannelState>,
    masters: BTreeMap<MpeZoneKind, ZoneMasterExpressionState>,
    rpn: BTreeMap<u8, RpnChannelParserState>,
    metrics: MpeAllocatorMetrics,
}

impl MpeZoneChannelAllocator {
    pub fn new(layout: MpeZoneLayout, policy: MpeAllocatorPolicy) -> Res<Self> {
        layout.validate()?;
        policy.validate()?;
        let mut members = BTreeMap::new();
        for z in [Z::Lower, Z::Upper] {
            for ch in layout.zone_config(z).member_channels() {
                members.insert(ch, MemberChannelState::new(ch, z));
            }
        }
        Ok(Self {
            layout,
            policy,
            current_tick: 0,
            next_voice_id: 1,
            rr_cursor: BTreeMap::from([(Z::Lower, 0), (Z::Upper, 0)]),
            members,
            masters: BTreeMap::from([
                (Z::Lower, ZoneMasterExpressionState::new(Z::Lower)),
                (Z::Upper, ZoneMasterExpressionState::new(Z::Upper)),
            ]),
            rpn: (0..MIDI_CH_COUNT)
                .map(|c| (c, RpnChannelParserState::default()))
                .collect(),
            metrics: MpeAllocatorMetrics::default(),
        })
    }

    pub fn layout(&self) -> &MpeZoneLayout {
        &self.layout
    }

    pub fn metrics(&self) -> &MpeAllocatorMetrics {
        &self.metrics
    }

    pub fn member_state(&self, ch: u8) -> Option<&MemberChannelState> {
        self.members.get(&ch)
    }

    pub fn master_state(&self, zone: MpeZoneKind) -> Option<&ZoneMasterExpressionState> {
        self.masters.get(&zone)
    }

    fn tick_to(&mut self, tick: u64) -> Res<()> {
        if tick < self.current_tick {
            return Err(E::TimestampRegression(self.current_tick, tick));
        }
        self.current_tick = tick;
        Ok(())
    }

    pub fn advance_clock(&mut self, tick: u64) -> Res<ReclaimSummary> {
        self.tick_to(tick)?;
        Ok(self.reclaim_releases(tick))
    }

    fn reclaim_releases(&mut self, tick: u64) -> ReclaimSummary {
        let (mut ids, mut idle, mut rem) = (Vec::new(), Vec::new(), 0_usize);
        for (&ch, st) in &mut self.members {
            let was_idle = st.voices.is_empty();
            st.voices.retain(|v| match v.state {
                V::Releasing(_, end) if tick >= end => {
                    ids.push(v.voice_id);
                    false
                }
                V::Reclaimed => {
                    ids.push(v.voice_id);
                    false
                }
                V::Releasing(_, _) => {
                    rem += 1;
                    true
                }
                _ => true,
            });
            if !was_idle && st.voices.is_empty() {
                st.last_became_idle_tick = tick;
                idle.push(ch);
            }
        }
        bump(&mut self.metrics.release_reclaims, ids.len() as u64);
        ReclaimSummary {
            tick,
            reclaimed_voice_ids: ids,
            newly_idle_channels: idle,
            remaining_releasing_voices: rem,
        }
    }

    pub fn process_control_change(
        &mut self,
        ch: u8,
        cc: u8,
        val: u8,
        tick: u64,
    ) -> Res<(Option<McmDecodeOutcome>, Vec<EmittedMpeMessage>)> {
        chk_ch(ch)?;
        chk_u8("controller", cc, MAX_DATA, "CC 控制器号范围为 0..=127")?;
        chk_u8("value", val, MAX_DATA, "CC 数值范围为 0..=127")?;
        self.tick_to(tick)?;
        let _ = self.reclaim_releases(tick);
        if matches!(cc, 6 | 38 | 100 | 101) {
            return Ok((Some(self.decode_rpn_cc(ch, cc, val, tick)?), Vec::new()));
        }
        let (Some(zone), role) = self.layout.classify_channel(ch)? else {
            return Ok((None, Vec::new()));
        };
        if role == R::Member {
            if cc == 74
                && let Some(st) = self.members.get_mut(&ch)
            {
                st.current_timbre_cc74 = val;
            }
            return Ok((None, vec![M::ControlChange(ch, cc, val)]));
        }
        if role != R::Master {
            return Ok((None, Vec::new()));
        }
        let mut out = Vec::new();
        match cc {
            120 => {
                for mch in self.layout.zone_config(zone).member_channels() {
                    let Some(st) = self.members.get_mut(&mch) else {
                        continue;
                    };
                    let n = st.voices.len() as u64;
                    out.extend(st.voices.drain(..).map(|v| M::NoteOff(mch, v.pitch, 0)));
                    if n > 0 {
                        st.last_became_idle_tick = tick;
                        bump(&mut self.metrics.release_reclaims, n);
                    }
                }
            }
            123 => self.release_zone(zone, true, tick, &mut out),
            _ => {
                out.push(M::ControlChange(ch, cc, val));
                if cc == 64 || cc == 66 {
                    let down = val >= 64;
                    let was = self.masters.get_mut(&zone).is_some_and(|st| {
                        let s = if cc == 64 {
                            &mut st.sustain_pedal_down
                        } else {
                            &mut st.sostenuto_pedal_down
                        };
                        let prev = *s;
                        *s = down;
                        prev
                    });
                    if was && !down {
                        self.release_zone(zone, false, tick, &mut out);
                    }
                } else if cc == 74 {
                    if let Some(st) = self.masters.get_mut(&zone) {
                        st.timbre_cc74 = val;
                    }
                } else if cc == 121 {
                    if let Some(st) = self.masters.get_mut(&zone) {
                        st.reset_controllers();
                    }
                    for mch in self.layout.zone_config(zone).member_channels() {
                        if let Some(st) = self.members.get_mut(&mch) {
                            st.reset_expression();
                        }
                    }
                }
            }
        }
        Ok((None, out))
    }

    fn decode_rpn_cc(&mut self, ch: u8, cc: u8, val: u8, tick: u64) -> Res<McmDecodeOutcome> {
        let p = self.rpn.entry(ch).or_default();
        if cc == 100 || cc == 101 {
            if cc == 100 {
                p.rpn_lsb = Some(val);
            } else {
                p.rpn_msb = Some(val);
            }
            if p.rpn_msb == Some(RPN_NULL) && p.rpn_lsb == Some(RPN_NULL) {
                *p = RpnChannelParserState::default();
                return Ok(MO::RpnNullReset(ch));
            }
            return Ok(MO::PendingRpnParameter(ch));
        }
        if cc == 6 {
            p.data_entry_msb = Some(val);
        } else if cc == 38 {
            p.data_entry_lsb = Some(val);
        }
        let Some((msb, lsb)) = self.rpn.get(&ch).and_then(|s| s.rpn_msb.zip(s.rpn_lsb)) else {
            return Err(E::InvalidRpnSequence(
                ch,
                "未选择有效 RPN 编号前收到数据字节".into(),
            ));
        };
        if (msb, lsb) == (0, 6) {
            if cc != 6 {
                return Ok(MO::PendingRpnParameter(ch));
            }
            let z = match ch {
                LOWER_MASTER => Z::Lower,
                UPPER_MASTER => Z::Upper,
                _ => {
                    return Err(E::InvalidRpnSequence(
                        ch,
                        "RPN 0x0006 MCM 仅允许在通道 1 或通道 16 发送".into(),
                    ));
                }
            };
            return self.apply_mcm(z, val, tick);
        }
        if (msb, lsb) == (0, 0) {
            let Some((semi, cents)) = self.rpn.get(&ch).and_then(|s| {
                s.data_entry_msb.map(|m| {
                    (
                        m,
                        match s.data_entry_lsb {
                            Some(c) => c,
                            None => 0,
                        },
                    )
                })
            }) else {
                return Ok(MO::PendingRpnParameter(ch));
            };
            let range = PitchBendRange::new(semi, cents)?;
            let (Some(z), role) = self.layout.classify_channel(ch)? else {
                return Err(E::ChannelNotInZone(ch, Z::Lower));
            };
            match role {
                R::Master => self.layout.zone_config_mut(z).master_pitch_bend_range = range,
                R::Member => self.layout.zone_config_mut(z).member_pitch_bend_range = range,
                R::Unassigned => return Err(E::ChannelNotInZone(ch, z)),
            }
            bump(&mut self.metrics.pitch_bend_range_updates, 1);
            return Ok(MO::PitchBendRangeUpdated(z, role, ch, range));
        }
        Ok(MO::IgnoredNonMpeRpn(ch, msb, lsb))
    }

    fn apply_mcm(&mut self, zone: MpeZoneKind, req: u8, tick: u64) -> Res<McmDecodeOutcome> {
        if req > MAX_SINGLE_MEMBERS {
            return Err(E::InvalidZoneMemberCount(zone, req, MAX_SINGLE_MEMBERS));
        }
        let peer = if zone == Z::Lower { Z::Upper } else { Z::Lower };
        let peer_cur = self.layout.zone_config(peer).member_count;
        let max_peer = match req {
            0 => MAX_SINGLE_MEMBERS,
            MAX_SINGLE_MEMBERS => 0,
            _ => MAX_DUAL_MEMBERS.saturating_sub(req),
        };
        let mut auto_trimmed_peer = None;
        if peer_cur > max_peer {
            if self.policy.mcm_overlap_policy == McmOverlapPolicy::RejectOnOverlap {
                let (l, u) = if zone == Z::Lower {
                    (req, peer_cur)
                } else {
                    (peer_cur, req)
                };
                return Err(E::ZoneChannelOverlap(l, u));
            }
            self.layout.zone_config_mut(peer).member_count = max_peer;
            auto_trimmed_peer = Some((peer, max_peer));
        }
        self.layout.zone_config_mut(zone).member_count = req;
        self.layout.validate()?;
        let mut desired = BTreeMap::new();
        for z in [Z::Lower, Z::Upper] {
            for ch in self.layout.zone_config(z).member_channels() {
                desired.insert(ch, z);
            }
        }
        let mut reclaimed_voice_ids = Vec::new();
        self.members.retain(|ch, st| {
            if desired.get(ch) == Some(&st.zone) {
                true
            } else {
                reclaimed_voice_ids.extend(st.voices.iter().map(|v| v.voice_id));
                false
            }
        });
        for (ch, z) in desired {
            self.members.entry(ch).or_insert_with(|| {
                let mut st = MemberChannelState::new(ch, z);
                st.last_became_idle_tick = tick;
                st
            });
        }
        self.rr_cursor.insert(Z::Lower, 0);
        self.rr_cursor.insert(Z::Upper, 0);
        bump(&mut self.metrics.mcm_reconfigurations, 1);
        Ok(MO::ZoneConfigured {
            zone,
            member_count: req,
            auto_trimmed_peer,
            reclaimed_voice_ids,
        })
    }

    pub fn process_pitch_bend(&mut self, ch: u8, val: u16, tick: u64) -> Res<EmittedMpeMessage> {
        chk_ch(ch)?;
        chk_pb(val)?;
        self.tick_to(tick)?;
        match self.layout.classify_channel(ch)? {
            (Some(z), R::Master) => {
                if let Some(s) = self.masters.get_mut(&z) {
                    s.pitch_bend = val;
                }
            }
            (Some(_), R::Member) => {
                if let Some(s) = self.members.get_mut(&ch) {
                    s.current_pitch_bend = val;
                }
            }
            _ => {}
        }
        Ok(M::PitchBend(ch, val))
    }

    pub fn process_channel_pressure(
        &mut self,
        ch: u8,
        pressure: u8,
        tick: u64,
    ) -> Res<EmittedMpeMessage> {
        chk_ch(ch)?;
        chk_u8("pressure", pressure, MAX_DATA, "触后压力合法范围为 0..=127")?;
        self.tick_to(tick)?;
        match self.layout.classify_channel(ch)? {
            (Some(z), R::Master) => {
                if let Some(s) = self.masters.get_mut(&z) {
                    s.pressure = pressure;
                }
            }
            (Some(_), R::Member) => {
                if let Some(s) = self.members.get_mut(&ch) {
                    s.current_pressure = pressure;
                }
            }
            _ => {}
        }
        Ok(M::ChannelPressure(ch, pressure))
    }

    pub fn effective_voice_pitch_cents(&self, voice_id: u64) -> Res<f64> {
        for st in self.members.values() {
            let Some(v) = st.voices.iter().find(|v| v.voice_id == voice_id) else {
                continue;
            };
            let cfg = self.layout.zone_config(v.zone);
            let mb = match self.masters.get(&v.zone) {
                Some(ms) => ms.pitch_bend,
                None => PB_CENTER,
            };
            return Ok(f64::from(v.pitch) * 100.0
                + cfg.master_pitch_bend_range.bend_to_cents(mb)?
                + cfg
                    .member_pitch_bend_range
                    .bend_to_cents(st.current_pitch_bend)?);
        }
        Err(E::VoiceNotFound(voice_id))
    }

    pub fn allocate_note_on(
        &mut self,
        zone: MpeZoneKind,
        external_note_id: u64,
        pitch: u8,
        velocity: u8,
        tick: u64,
        release_tail_override: Option<u64>,
    ) -> Res<AllocationDecision> {
        chk_u8("pitch", pitch, MAX_DATA, "音高合法范围为 0..=127")?;
        chk_u8("velocity", velocity, MAX_DATA, "力度合法范围为 0..=127")?;
        if velocity == 0 {
            return Err(E::InvalidParameter(
                "velocity",
                0,
                "NoteOn 触发力度必须大于 0".into(),
            ));
        }
        self.tick_to(tick)?;
        let _ = self.reclaim_releases(tick);
        let tail = match release_tail_override {
            Some(c) if c == 0 || c > MAX_TAIL => {
                return Err(E::InvalidParameter(
                    "release_tail_override",
                    c,
                    "离键尾音时长需在 1..=960000 tick 内".into(),
                ));
            }
            Some(c) => c,
            None => self.policy.default_release_tail_ticks,
        };
        let zchs = self.layout.zone_config(zone).member_channels();
        if zchs.is_empty() {
            return Err(E::ZoneDisabled(zone));
        }
        let mut log: EmitLog = (Vec::new(), Vec::new());
        let prev = zchs
            .iter()
            .copied()
            .find(|c| self.members.get(c).is_some_and(|s| s.has_held(pitch)));
        let (ch, reason) = if let Some(pc) = prev
            && self.policy.same_pitch_policy == SP::ReuseSameChannelAndCutPrevious
        {
            bump(&mut self.metrics.same_pitch_retriggers, 1);
            if let Some(st) = self.members.get_mut(&pc) {
                st.voices.retain(|v| {
                    if v.pitch != pitch {
                        return true;
                    }
                    push_preempted(&mut log, v, pc, "同音高重击复用原声道并截断前序音符");
                    false
                });
                if st.voices.is_empty() {
                    st.last_became_idle_tick = tick;
                }
            }
            (pc, AR::SamePitchReuseCutPrevious)
        } else {
            let mut excl = BTreeSet::new();
            let idle_r = if let Some(pc) = prev {
                bump(&mut self.metrics.same_pitch_retriggers, 1);
                if self.policy.same_pitch_policy == SP::AllocateFreshChannelAndReleasePrevious {
                    if let Some(st) = self.members.get_mut(&pc) {
                        for v in &mut st.voices {
                            if v.pitch == pitch && matches!(v.state, V::Active | V::Sustained) {
                                v.state =
                                    V::Releasing(tick, tick.saturating_add(v.release_tail_ticks));
                                log.1.push(M::NoteOff(pc, pitch, 0));
                            }
                        }
                    }
                    excl.insert(pc);
                } else {
                    for &c in &zchs {
                        if self.members.get(&c).is_some_and(|s| {
                            s.voices
                                .iter()
                                .any(|v| v.pitch == pitch && !matches!(v.state, V::Reclaimed))
                        }) {
                            excl.insert(c);
                        }
                    }
                }
                AR::SamePitchFreshChannel
            } else {
                AR::LongestIdleChannel
            };
            self.select_channel(zone, &zchs, &excl, pitch, tick, idle_r, &mut log)?
        };
        if self.members.get(&ch).is_some_and(|s| s.has_held(pitch)) {
            return Err(E::SameChannelPitchConflict(ch, pitch));
        }
        let voice_id = self.next_voice_id;
        bump(&mut self.next_voice_id, 1);
        if let Some(st) = self.members.get_mut(&ch) {
            if self.policy.reset_expression_on_channel_alloc && st.voices.is_empty() {
                st.reset_expression();
                log.1.extend([
                    M::PitchBend(ch, PB_CENTER),
                    M::ControlChange(ch, 74, DEF_TIMBRE),
                    M::ChannelPressure(ch, 0),
                ]);
            }
            st.voices.push(AllocatedVoice {
                voice_id,
                external_note_id,
                zone,
                channel: ch,
                pitch,
                velocity,
                note_on_tick: tick,
                release_tail_ticks: tail,
                state: V::Active,
            });
            bump(&mut st.total_allocations, 1);
        }
        log.1.push(M::NoteOn(ch, pitch, velocity));
        if let Some(pos) = zchs.iter().position(|&c| c == ch) {
            self.rr_cursor.insert(zone, (pos + 1) % zchs.len());
        }
        bump(&mut self.metrics.total_allocations, 1);
        Ok(AllocationDecision {
            voice_id,
            external_note_id,
            zone,
            assigned_channel: ch,
            pitch,
            velocity,
            tick,
            reason,
            preempted_voices: log.0,
            emitted_messages: log.1,
        })
    }

    fn steal(
        &mut self,
        zchs: &[u8],
        mode: u8,
        tick: u64,
        log: &mut EmitLog,
    ) -> Option<(u8, AllocationReason)> {
        const INFO: [(&str, AR); 4] = [
            (
                "无完全空闲声道，回收最弱 Release 尾音",
                AR::LeastLoadedReleasingChannel,
            ),
            (
                "声道饱和溢出，抢占最弱 Release 尾音",
                AR::OverflowStoleReleasingVoice,
            ),
            (
                "声道饱和溢出，抢占最早触发复音",
                AR::OverflowStoleOldestVoice,
            ),
            (
                "声道饱和溢出，抢占最低力度复音",
                AR::OverflowStoleLowestVelocityVoice,
            ),
        ];
        let mut best: Option<(u64, u64, u8, usize)> = None;
        for &c in zchs {
            let Some(s) = self.members.get(&c) else {
                continue;
            };
            for (i, v) in s.voices.iter().enumerate() {
                if mode <= 1 && !matches!(v.state, V::Releasing(_, _)) {
                    continue;
                }
                let (k1, k2) = match mode {
                    0 | 1 => (u64::from(v.tail_energy_permille(tick)), v.note_on_tick),
                    2 => (v.note_on_tick, v.voice_id),
                    _ => (u64::from(v.velocity), v.note_on_tick),
                };
                if best.is_none_or(|b| (k1, k2, c, i) < b) {
                    best = Some((k1, k2, c, i));
                }
            }
        }
        let (_, _, ch, idx) = best?;
        let (msg, reason) = INFO[usize::from(mode.min(3))];
        if let Some(st) = self.members.get_mut(&ch)
            && idx < st.voices.len()
        {
            let v = st.voices.remove(idx);
            push_preempted(log, &v, ch, msg);
        }
        if mode > 0 {
            bump(&mut self.metrics.overflow_steals, 1);
        }
        Some((ch, reason))
    }

    #[allow(clippy::too_many_arguments)]
    fn select_channel(
        &mut self,
        zone: MpeZoneKind,
        zchs: &[u8],
        excl: &BTreeSet<u8>,
        pitch: u8,
        tick: u64,
        idle_r: AllocationReason,
        log: &mut EmitLog,
    ) -> Res<(u8, AllocationReason)> {
        let len = zchs.len();
        let start = match self.rr_cursor.get(&zone) {
            Some(&i) if len > 0 => i % len,
            _ => 0,
        };
        if let Some((_, _, _, ch)) = (0..len)
            .filter_map(|step| {
                let c = zchs[(start + step) % len];
                let s = (!excl.contains(&c))
                    .then(|| self.members.get(&c))
                    .flatten()?;
                s.voices.is_empty().then_some((
                    s.last_became_idle_tick,
                    s.total_allocations,
                    step,
                    c,
                ))
            })
            .min()
        {
            return Ok((ch, idle_r));
        }
        if let Some((_, _, _, ch)) = zchs
            .iter()
            .copied()
            .filter(|c| !excl.contains(c))
            .filter_map(|c| {
                let s = self.members.get(&c)?;
                let ok = s.active_count() == 0
                    && !s.voices.iter().any(|v| matches!(v.state, V::Sustained))
                    && s.releasing_count() > 0;
                let max_e = match s.voices.iter().map(|v| v.tail_energy_permille(tick)).max() {
                    Some(v) => v,
                    None => 0,
                };
                ok.then_some((s.releasing_count(), max_e, s.total_allocations, c))
            })
            .min()
        {
            let _ = self.steal(&[ch], 0, tick, log);
            return Ok((ch, AR::LeastLoadedReleasingChannel));
        }
        let live: usize = zchs
            .iter()
            .filter_map(|c| self.members.get(c))
            .map(|s| s.voices.len())
            .sum();
        let err = E::VoicePoolExhausted(zone, live);
        match self.policy.overflow_policy {
            OP::RejectOnSaturation => Err(err),
            OP::ShareLeastLoadedChannel => {
                if let Some((_, _, ch)) = zchs
                    .iter()
                    .copied()
                    .filter_map(|c| {
                        let s = self.members.get(&c)?;
                        (!s.has_held(pitch) && s.voices.len() < 8).then_some((
                            s.voices.len(),
                            s.total_allocations,
                            c,
                        ))
                    })
                    .min()
                {
                    bump(&mut self.metrics.overflow_shares, 1);
                    return Ok((ch, AR::OverflowSharedLeastLoadedChannel));
                }
                self.steal(zchs, 2, tick, log).ok_or(err)
            }
            OP::StealQuietestReleasingFirst => self
                .steal(zchs, 1, tick, log)
                .or_else(|| self.steal(zchs, 2, tick, log))
                .ok_or(err),
            OP::StealOldestVoice => self.steal(zchs, 2, tick, log).ok_or(err),
            OP::StealLowestVelocity => self.steal(zchs, 3, tick, log).ok_or(err),
        }
    }

    pub fn release_note_off(
        &mut self,
        zone: MpeZoneKind,
        external_note_id: Option<u64>,
        pitch: u8,
        release_velocity: u8,
        tick: u64,
    ) -> Res<NoteOffOutcome> {
        chk_u8("pitch", pitch, MAX_DATA, "音高合法范围为 0..=127")?;
        chk_u8(
            "release_velocity",
            release_velocity,
            MAX_DATA,
            "离键力度范围为 0..=127",
        )?;
        self.tick_to(tick)?;
        let _ = self.reclaim_releases(tick);
        let zchs = self.layout.zone_config(zone).member_channels();
        if zchs.is_empty() {
            return Err(E::ZoneDisabled(zone));
        }
        let held = self
            .masters
            .get(&zone)
            .is_some_and(|m| m.sustain_pedal_down || m.sostenuto_pedal_down);
        let (mut aff, mut sus, mut rel, mut msgs) =
            (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for ch in zchs {
            let Some(st) = self.members.get_mut(&ch) else {
                continue;
            };
            for v in &mut st.voices {
                if !matches!(v.state, V::Active)
                    || v.pitch != pitch
                    || !external_note_id.is_none_or(|id| v.external_note_id == id)
                {
                    continue;
                }
                aff.push(v.voice_id);
                if held {
                    v.state = V::Sustained;
                    sus.push(v.voice_id);
                } else {
                    v.state = V::Releasing(tick, tick.saturating_add(v.release_tail_ticks));
                    rel.push(v.voice_id);
                    msgs.push(M::NoteOff(ch, pitch, release_velocity));
                }
            }
        }
        Ok(NoteOffOutcome {
            zone,
            affected_voice_ids: aff,
            transitioned_to_sustained: sus,
            transitioned_to_releasing: rel,
            emitted_messages: msgs,
        })
    }

    fn release_zone(
        &mut self,
        zone: MpeZoneKind,
        include_active: bool,
        tick: u64,
        out: &mut Vec<EmittedMpeMessage>,
    ) {
        for ch in self.layout.zone_config(zone).member_channels() {
            let Some(st) = self.members.get_mut(&ch) else {
                continue;
            };
            for v in &mut st.voices {
                if matches!(v.state, V::Sustained)
                    || (include_active && matches!(v.state, V::Active))
                {
                    v.state = V::Releasing(tick, tick.saturating_add(v.release_tail_ticks));
                    out.push(M::NoteOff(ch, v.pitch, 0));
                }
            }
        }
    }

    pub fn diagnostics_report(&self) -> MpeAllocatorDiagnosticsReport {
        let mut snaps = Vec::with_capacity(self.members.len());
        let (mut min_a, mut max_a) = (u64::MAX, 0_u64);
        for st in self.members.values() {
            min_a = min_a.min(st.total_allocations);
            max_a = max_a.max(st.total_allocations);
            snaps.push(ChannelLoadSnapshot {
                channel: st.channel,
                zone: st.zone,
                active_voices: st.active_count(),
                sustained_voices: st
                    .voices
                    .iter()
                    .filter(|v| matches!(v.state, V::Sustained))
                    .count(),
                releasing_voices: st.releasing_count(),
                total_allocations: st.total_allocations,
                last_became_idle_tick: st.last_became_idle_tick,
            });
        }
        let skew = if self.members.is_empty() {
            0
        } else {
            max_a.saturating_sub(min_a)
        };
        let mut adv = Vec::new();
        if self.metrics.overflow_steals > 0 {
            adv.push(format!(
                "已发生 {} 次声道溢出抢声，建议增加成员通道数或缩短尾音时长",
                self.metrics.overflow_steals
            ));
        }
        if self.metrics.same_pitch_retriggers > 0 {
            adv.push(format!(
                "共处理 {} 次同音高重击防冲突调度，声道隔离正常",
                self.metrics.same_pitch_retriggers
            ));
        }
        if !self.layout.lower.is_enabled() && !self.layout.upper.is_enabled() {
            adv.push("当前上下分区均未启用，请发送 RPN 0x0006 MCM 消息配置".into());
        }
        let summary_zh = format!(
            "MPE 声道分配器诊断：下分区 {} 成员，上分区 {} 成员，分配 {} 次，回收 {} 次，抢声 {} 次，偏斜 {}",
            self.layout.lower.member_count,
            self.layout.upper.member_count,
            self.metrics.total_allocations,
            self.metrics.release_reclaims,
            self.metrics.overflow_steals,
            skew
        );
        MpeAllocatorDiagnosticsReport {
            current_tick: self.current_tick,
            lower_member_count: self.layout.lower.member_count,
            upper_member_count: self.layout.upper.member_count,
            unassigned_channels: self.layout.unassigned_channels(),
            channel_snapshots: snaps,
            metrics: self.metrics.clone(),
            max_allocation_skew: skew,
            summary_zh,
            advisories_zh: adv,
        }
    }
}

#[cfg(test)]
mod tests;
