use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const DMX_CHANNELS_PER_UNIVERSE: usize = 512;
const DMX_START_CODE_DEFAULT: u8 = 0x00;
const ARTNET_HEADER_LEN: usize = 18;
const ARTNET_OPCODE_DMX: u16 = 0x5000;
const ARTNET_PROTOCOL_VERSION: u16 = 14;
const ARTNET_MAX_UNIVERSE: u16 = 32767;
const SACN_MIN_UNIVERSE: u16 = 1;
const SACN_MAX_UNIVERSE: u16 = 63999;
const SACN_MAX_PRIORITY: u8 = 200;
const SACN_DEFAULT_PRIORITY: u8 = 100;
const MAX_HISTORY_EVENTS: usize = 256;
const DMX512_MAX_PORT_UNIVERSE: u16 = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LightingProtocol {
    Dmx512,
    ArtNet4,
    SacnE131,
}

impl LightingProtocol {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Dmx512 => "DMX512-A",
            Self::ArtNet4 => "Art-Net 4",
            Self::SacnE131 => "sACN E1.31",
        }
    }

    pub fn validate_universe(self, universe: u16) -> Result<(), LightingSyncError> {
        match self {
            Self::Dmx512 => {
                if universe > DMX512_MAX_PORT_UNIVERSE {
                    return Err(LightingSyncError::UniverseOutOfRange {
                        protocol: self,
                        universe,
                        min: 0,
                        max: DMX512_MAX_PORT_UNIVERSE,
                    });
                }
            }
            Self::ArtNet4 => {
                if universe > ARTNET_MAX_UNIVERSE {
                    return Err(LightingSyncError::UniverseOutOfRange {
                        protocol: self,
                        universe,
                        min: 0,
                        max: ARTNET_MAX_UNIVERSE,
                    });
                }
            }
            Self::SacnE131 => {
                if !(SACN_MIN_UNIVERSE..=SACN_MAX_UNIVERSE).contains(&universe) {
                    return Err(LightingSyncError::UniverseOutOfRange {
                        protocol: self,
                        universe,
                        min: SACN_MIN_UNIVERSE,
                        max: SACN_MAX_UNIVERSE,
                    });
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct UniverseKey {
    pub protocol: LightingProtocol,
    pub universe: u16,
}

impl UniverseKey {
    pub fn new(protocol: LightingProtocol, universe: u16) -> Result<Self, LightingSyncError> {
        protocol.validate_universe(universe)?;
        Ok(Self { protocol, universe })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DmxAddress {
    pub protocol: LightingProtocol,
    pub universe: u16,
    pub start_channel: u16,
    pub channel_count: u16,
}

impl DmxAddress {
    pub fn new(
        protocol: LightingProtocol,
        universe: u16,
        start_channel: u16,
        channel_count: u16,
    ) -> Result<Self, LightingSyncError> {
        protocol.validate_universe(universe)?;
        if start_channel == 0 || start_channel as usize > DMX_CHANNELS_PER_UNIVERSE {
            return Err(LightingSyncError::InvalidChannelRange {
                start_channel,
                channel_count,
            });
        }
        if channel_count == 0 || channel_count as usize > DMX_CHANNELS_PER_UNIVERSE {
            return Err(LightingSyncError::InvalidChannelRange {
                start_channel,
                channel_count,
            });
        }
        let end = start_channel
            .checked_add(channel_count)
            .and_then(|v| v.checked_sub(1))
            .ok_or(LightingSyncError::InvalidChannelRange {
                start_channel,
                channel_count,
            })?;
        if end as usize > DMX_CHANNELS_PER_UNIVERSE {
            return Err(LightingSyncError::InvalidChannelRange {
                start_channel,
                channel_count,
            });
        }
        Ok(Self {
            protocol,
            universe,
            start_channel,
            channel_count,
        })
    }

    pub fn end_channel(self) -> u16 {
        self.start_channel
            .saturating_add(self.channel_count)
            .saturating_sub(1)
    }

    pub fn overlaps(self, other: Self) -> bool {
        if self.protocol != other.protocol || self.universe != other.universe {
            return false;
        }
        self.start_channel <= other.end_channel() && other.start_channel <= self.end_channel()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MergePolicy {
    Htp,
    Ltp,
    PriorityThenHtp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FixtureKind {
    Dimmer,
    RgbWash,
    RgbaPar,
    MovingHead,
    Strobe,
    Blinder,
    LaserSafeZone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelRole {
    Dimmer,
    Red,
    Green,
    Blue,
    White,
    Amber,
    Pan,
    Tilt,
    Shutter,
    Gobo,
    Zoom,
    Speed,
    Control,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixtureProfile {
    pub id: String,
    pub name: String,
    pub kind: FixtureKind,
    pub channel_roles: Vec<ChannelRole>,
}

impl FixtureProfile {
    pub fn validate(&self) -> Result<(), LightingSyncError> {
        if self.id.trim().is_empty() {
            return Err(LightingSyncError::EmptyIdentifier(
                "灯具规格标识".to_string(),
            ));
        }
        if self.name.trim().is_empty() {
            return Err(LightingSyncError::EmptyIdentifier(
                "灯具规格名称".to_string(),
            ));
        }
        if self.channel_roles.is_empty() || self.channel_roles.len() > DMX_CHANNELS_PER_UNIVERSE {
            return Err(LightingSyncError::InvalidProfileChannelCount {
                profile_id: self.id.clone(),
                count: self.channel_roles.len(),
            });
        }
        Ok(())
    }

    pub fn channel_offset(&self, role: ChannelRole) -> Option<u16> {
        self.channel_roles
            .iter()
            .position(|candidate| *candidate == role)
            .and_then(|idx| u16::try_from(idx).ok())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixturePatch {
    pub fixture_id: String,
    pub label: String,
    pub profile_id: String,
    pub address: DmxAddress,
    pub enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FadeCurve {
    Linear,
    EqualPower,
    SCurve,
    SnapStart,
    SnapEnd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CueTriggerMode {
    Immediate,
    BeatQuantized { numerator: u8, denominator: u8 },
    Timecode { frame_ms: u32 },
    FollowAfterMs { delay_ms: u32 },
    ManualArmOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CuePriority {
    Background,
    Normal,
    Override,
    Blackout,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueTargetValue {
    pub fixture_id: String,
    pub channel_role: ChannelRole,
    pub target_value: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LightingCue {
    pub cue_id: String,
    pub cue_number: u32,
    pub label: String,
    pub trigger_mode: CueTriggerMode,
    pub priority: CuePriority,
    pub fade_in_ms: u32,
    pub hold_ms: u32,
    pub fade_out_ms: u32,
    pub curve: FadeCurve,
    pub pre_blackout: bool,
    pub follow_cue_id: Option<String>,
    pub targets: Vec<CueTargetValue>,
}

impl LightingCue {
    pub fn validate(&self) -> Result<(), LightingSyncError> {
        if self.cue_id.trim().is_empty() {
            return Err(LightingSyncError::EmptyIdentifier("Cue 标识".to_string()));
        }
        if self.label.trim().is_empty() {
            return Err(LightingSyncError::EmptyIdentifier("Cue 名称".to_string()));
        }
        if let CueTriggerMode::BeatQuantized {
            numerator,
            denominator,
        } = self.trigger_mode
        {
            if numerator == 0 || denominator == 0 || !denominator.is_power_of_two() {
                return Err(LightingSyncError::InvalidTimeSignature {
                    numerator,
                    denominator,
                });
            }
        }
        if let Some(ref follow_id) = self.follow_cue_id {
            if follow_id == &self.cue_id {
                return Err(LightingSyncError::SelfReferencingFollowCue(
                    self.cue_id.clone(),
                ));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimecodeFrameRate {
    Fps24,
    Fps25,
    Fps2997Drop,
    Fps30,
}

impl TimecodeFrameRate {
    pub fn max_frames_per_second(self) -> u8 {
        match self {
            Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps2997Drop | Self::Fps30 => 30,
        }
    }

    pub fn nominal_ms_per_frame(self) -> f64 {
        match self {
            Self::Fps24 => 1000.0 / 24.0,
            Self::Fps25 => 40.0,
            Self::Fps2997Drop => 1001.0 / 30.0,
            Self::Fps30 => 1000.0 / 30.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimecodePosition {
    pub hours: u8,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
    pub rate: TimecodeFrameRate,
}

impl TimecodePosition {
    pub fn new(
        hours: u8,
        minutes: u8,
        seconds: u8,
        frames: u8,
        rate: TimecodeFrameRate,
    ) -> Result<Self, LightingSyncError> {
        if hours > 23 || minutes > 59 || seconds > 59 || frames >= rate.max_frames_per_second() {
            return Err(LightingSyncError::InvalidTimecode {
                hours,
                minutes,
                seconds,
                frames,
            });
        }
        Ok(Self {
            hours,
            minutes,
            seconds,
            frames,
            rate,
        })
    }

    pub fn to_millis(self) -> u64 {
        let total_secs =
            (self.hours as u64) * 3600 + (self.minutes as u64) * 60 + (self.seconds as u64);
        let frame_ms = (self.frames as f64 * self.rate.nominal_ms_per_frame()).round();
        let clamped_frame_ms = if frame_ms.is_finite() && frame_ms >= 0.0 {
            frame_ms as u64
        } else {
            0
        };
        total_secs
            .saturating_mul(1000)
            .saturating_add(clamped_frame_ms)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SyncClockState {
    pub bpm: f64,
    pub sample_rate_hz: u32,
    pub current_sample: u64,
    pub drift_tolerance_ms: f64,
    pub offset_ms: f64,
}

impl SyncClockState {
    pub fn new(
        bpm: f64,
        sample_rate_hz: u32,
        drift_tolerance_ms: f64,
        offset_ms: f64,
    ) -> Result<Self, LightingSyncError> {
        if !bpm.is_finite() || !(20.0..=300.0).contains(&bpm) {
            return Err(LightingSyncError::InvalidSyncClock(
                "BPM 超出 20..=300 范围",
            ));
        }
        if sample_rate_hz == 0 {
            return Err(LightingSyncError::InvalidSyncClock("采样率不能为 0"));
        }
        if !drift_tolerance_ms.is_finite() || drift_tolerance_ms < 0.0 {
            return Err(LightingSyncError::InvalidSyncClock(
                "漂移容差必须为非负有限数",
            ));
        }
        if !offset_ms.is_finite() {
            return Err(LightingSyncError::InvalidSyncClock(
                "时钟偏移量必须为有限数",
            ));
        }
        Ok(Self {
            bpm,
            sample_rate_hz,
            current_sample: 0,
            drift_tolerance_ms,
            offset_ms,
        })
    }

    pub fn current_ms(self) -> f64 {
        (self.current_sample as f64 * 1000.0) / (self.sample_rate_hz as f64) + self.offset_ms
    }

    pub fn current_beat(self) -> f64 {
        let secs = (self.current_sample as f64) / (self.sample_rate_hz as f64);
        secs * (self.bpm / 60.0)
    }

    pub fn drift_exceeds_tolerance(self, measured_ms: f64) -> bool {
        if !measured_ms.is_finite() {
            return true;
        }
        (measured_ms - self.current_ms()).abs() > self.drift_tolerance_ms
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SacnFramingConfig {
    pub cid: [u8; 16],
    pub source_name: String,
    pub priority: u8,
    pub universe: u16,
    pub sync_universe: Option<u16>,
    pub preview_data: bool,
    pub stream_terminated: bool,
    pub force_sync: bool,
}

impl SacnFramingConfig {
    pub fn new(
        cid: [u8; 16],
        source_name: String,
        priority: u8,
        universe: u16,
        sync_universe: Option<u16>,
    ) -> Result<Self, LightingSyncError> {
        LightingProtocol::SacnE131.validate_universe(universe)?;
        if let Some(sync_u) = sync_universe {
            LightingProtocol::SacnE131.validate_universe(sync_u)?;
        }
        if priority > SACN_MAX_PRIORITY {
            return Err(LightingSyncError::InvalidSacnPriority(priority));
        }
        if source_name.trim().is_empty() || source_name.len() > 64 {
            return Err(LightingSyncError::InvalidSourceName);
        }
        Ok(Self {
            cid,
            source_name,
            priority,
            universe,
            sync_universe,
            preview_data: false,
            stream_terminated: false,
            force_sync: false,
        })
    }

    pub fn default_priority() -> u8 {
        SACN_DEFAULT_PRIORITY
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtNetDmxPacket {
    pub sequence: u8,
    pub physical: u8,
    pub sub_uni: u8,
    pub net: u8,
    pub universe: u16,
    pub payload: Vec<u8>,
}

pub fn build_dmx512_frame(start_code: u8, channels: &[u8; DMX_CHANNELS_PER_UNIVERSE]) -> [u8; 513] {
    let mut frame = [0u8; 513];
    frame[0] = start_code;
    frame[1..513].copy_from_slice(channels);
    frame
}

pub fn build_artnet_dmx_packet(
    universe: u16,
    sequence: u8,
    physical: u8,
    channels: &[u8],
) -> Result<Vec<u8>, LightingSyncError> {
    LightingProtocol::ArtNet4.validate_universe(universe)?;
    if channels.is_empty() || channels.len() > DMX_CHANNELS_PER_UNIVERSE {
        return Err(LightingSyncError::InvalidPayloadLength(channels.len()));
    }
    let mut padded_len = channels.len();
    if padded_len < 2 || padded_len % 2 != 0 {
        padded_len += 1;
    }
    let mut out = Vec::with_capacity(ARTNET_HEADER_LEN + padded_len);
    out.extend_from_slice(b"Art-Net\0");
    out.extend_from_slice(&ARTNET_OPCODE_DMX.to_le_bytes());
    out.extend_from_slice(&ARTNET_PROTOCOL_VERSION.to_be_bytes());
    out.push(sequence);
    out.push(physical);
    let sub_uni = (universe & 0x00FF) as u8;
    let net = ((universe >> 8) & 0x007F) as u8;
    out.push(sub_uni);
    out.push(net);
    out.extend_from_slice(&(padded_len as u16).to_be_bytes());
    out.extend_from_slice(channels);
    if padded_len > channels.len() {
        out.push(0);
    }
    Ok(out)
}

pub fn parse_artnet_dmx_packet(bytes: &[u8]) -> Result<ArtNetDmxPacket, LightingSyncError> {
    if bytes.len() < ARTNET_HEADER_LEN + 2 {
        return Err(LightingSyncError::InvalidPacketHeader("Art-Net 报文过短"));
    }
    if &bytes[0..8] != b"Art-Net\0" {
        return Err(LightingSyncError::InvalidPacketHeader("Art-Net 魔数不匹配"));
    }
    let opcode = u16::from_le_bytes([bytes[8], bytes[9]]);
    if opcode != ARTNET_OPCODE_DMX {
        return Err(LightingSyncError::InvalidPacketHeader(
            "Art-Net 操作码不是 ArtDmx",
        ));
    }
    let version = u16::from_be_bytes([bytes[10], bytes[11]]);
    if version < ARTNET_PROTOCOL_VERSION {
        return Err(LightingSyncError::InvalidPacketHeader(
            "Art-Net 协议版本过低",
        ));
    }
    let sequence = bytes[12];
    let physical = bytes[13];
    let sub_uni = bytes[14];
    let net = bytes[15];
    let declared_len = u16::from_be_bytes([bytes[16], bytes[17]]) as usize;
    if declared_len < 2 || declared_len > DMX_CHANNELS_PER_UNIVERSE || declared_len % 2 != 0 {
        return Err(LightingSyncError::InvalidPayloadLength(declared_len));
    }
    if bytes.len() < ARTNET_HEADER_LEN + declared_len {
        return Err(LightingSyncError::InvalidPacketHeader(
            "Art-Net 载荷长度不足",
        ));
    }
    let universe = ((net as u16 & 0x7F) << 8) | (sub_uni as u16);
    let payload = bytes[ARTNET_HEADER_LEN..ARTNET_HEADER_LEN + declared_len].to_vec();
    Ok(ArtNetDmxPacket {
        sequence,
        physical,
        sub_uni,
        net,
        universe,
        payload,
    })
}

pub fn build_sacn_metadata_frame(
    config: &SacnFramingConfig,
    sequence: u8,
    channels: &[u8],
) -> Result<Vec<u8>, LightingSyncError> {
    if channels.is_empty() || channels.len() > DMX_CHANNELS_PER_UNIVERSE {
        return Err(LightingSyncError::InvalidPayloadLength(channels.len()));
    }
    let mut flags: u8 = 0;
    if config.preview_data {
        flags |= 0x80;
    }
    if config.stream_terminated {
        flags |= 0x40;
    }
    if config.force_sync {
        flags |= 0x20;
    }
    let mut name_buf = [0u8; 64];
    let src_bytes = config.source_name.as_bytes();
    let copy_len = src_bytes.len().min(64);
    name_buf[..copy_len].copy_from_slice(&src_bytes[..copy_len]);
    let mut packet = Vec::with_capacity(16 + 64 + 8 + 1 + channels.len());
    packet.extend_from_slice(&config.cid);
    packet.extend_from_slice(&name_buf);
    packet.push(config.priority);
    packet.extend_from_slice(&config.sync_universe.unwrap_or(0).to_be_bytes());
    packet.push(sequence);
    packet.push(flags);
    packet.extend_from_slice(&config.universe.to_be_bytes());
    packet.push(DMX_START_CODE_DEFAULT);
    packet.extend_from_slice(channels);
    let checksum = packet.iter().fold(0u8, |acc, byte| acc.wrapping_add(*byte));
    packet.push(checksum);
    Ok(packet)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DmxSourceInput {
    pub source_id: String,
    pub protocol: LightingProtocol,
    pub universe: u16,
    pub priority: u8,
    pub timestamp_ms: u64,
    pub channels: [u8; DMX_CHANNELS_PER_UNIVERSE],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UniverseFrameState {
    pub key: UniverseKey,
    pub channels: [u8; DMX_CHANNELS_PER_UNIVERSE],
    pub last_update_ms: [u64; DMX_CHANNELS_PER_UNIVERSE],
    pub last_source_priority: [u8; DMX_CHANNELS_PER_UNIVERSE],
    pub sequence: u8,
}

impl UniverseFrameState {
    pub fn new(key: UniverseKey) -> Self {
        Self {
            key,
            channels: [0u8; DMX_CHANNELS_PER_UNIVERSE],
            last_update_ms: [0u64; DMX_CHANNELS_PER_UNIVERSE],
            last_source_priority: [0u8; DMX_CHANNELS_PER_UNIVERSE],
            sequence: 0,
        }
    }
}

pub fn merge_universe_frame(
    policy: MergePolicy,
    state: &mut UniverseFrameState,
    input: &DmxSourceInput,
) -> Result<usize, LightingSyncError> {
    let incoming_key = UniverseKey::new(input.protocol, input.universe)?;
    if incoming_key != state.key {
        return Err(LightingSyncError::UniverseMismatch {
            expected: state.key,
            actual: incoming_key,
        });
    }
    let mut changed = 0usize;
    for idx in 0..DMX_CHANNELS_PER_UNIVERSE {
        let next_val = input.channels[idx];
        let prev_val = state.channels[idx];
        let prev_ts = state.last_update_ms[idx];
        let prev_prio = state.last_source_priority[idx];
        let apply = match policy {
            MergePolicy::Htp => next_val >= prev_val,
            MergePolicy::Ltp => input.timestamp_ms >= prev_ts,
            MergePolicy::PriorityThenHtp => {
                if input.priority > prev_prio {
                    true
                } else if input.priority == prev_prio {
                    next_val >= prev_val
                } else {
                    false
                }
            }
        };
        if apply {
            if next_val != prev_val {
                changed += 1;
            }
            state.channels[idx] = next_val;
            state.last_update_ms[idx] = input.timestamp_ms;
            state.last_source_priority[idx] = input.priority;
        }
    }
    state.sequence = state.sequence.wrapping_add(1);
    Ok(changed)
}

pub fn evaluate_fade(start: u8, target: u8, progress: f64, curve: FadeCurve) -> u8 {
    let t = if progress.is_finite() {
        progress.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let shaped = match curve {
        FadeCurve::Linear => t,
        FadeCurve::EqualPower => (t * std::f64::consts::FRAC_PI_2).sin(),
        FadeCurve::SCurve => t * t * (3.0 - 2.0 * t),
        FadeCurve::SnapStart => {
            if t > 0.0 {
                1.0
            } else {
                0.0
            }
        }
        FadeCurve::SnapEnd => {
            if t >= 1.0 {
                1.0
            } else {
                0.0
            }
        }
    };
    let s = start as f64;
    let e = target as f64;
    let val = (s + (e - s) * shaped).round();
    if !val.is_finite() {
        return start;
    }
    val.clamp(0.0, 255.0) as u8
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveFade {
    pub cue_id: String,
    pub key: UniverseKey,
    pub channel_index: usize,
    pub start_value: u8,
    pub target_value: u8,
    pub start_ms: u64,
    pub duration_ms: u32,
    pub curve: FadeCurve,
    pub priority: CuePriority,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueExecutionEvent {
    pub cue_id: String,
    pub cue_number: u32,
    pub triggered_at_ms: u64,
    pub scheduled_fades: usize,
    pub pre_blackout_applied: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UniverseFrameSnapshot {
    pub key: UniverseKey,
    pub sequence: u8,
    pub non_zero_channels: usize,
    pub checksum: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationReport {
    pub profile_count: usize,
    pub patch_count: usize,
    pub cue_count: usize,
    pub universe_count: usize,
    pub has_overlap: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncDiagnostics {
    pub blackout_active: bool,
    pub active_fade_count: usize,
    pub history_len: usize,
    pub tracked_universes: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LightingSyncError {
    UniverseOutOfRange {
        protocol: LightingProtocol,
        universe: u16,
        min: u16,
        max: u16,
    },
    InvalidChannelRange {
        start_channel: u16,
        channel_count: u16,
    },
    EmptyIdentifier(String),
    InvalidProfileChannelCount {
        profile_id: String,
        count: usize,
    },
    DuplicateProfile(String),
    MissingProfile(String),
    DuplicateFixture(String),
    MissingFixture(String),
    ChannelOverlap {
        existing_fixture: String,
        incoming_fixture: String,
        protocol: LightingProtocol,
        universe: u16,
    },
    DuplicateCue(String),
    MissingCue(String),
    MissingChannelRole {
        profile_id: String,
        role: ChannelRole,
    },
    InvalidTimeSignature {
        numerator: u8,
        denominator: u8,
    },
    SelfReferencingFollowCue(String),
    FollowCueCycle(String),
    InvalidTimecode {
        hours: u8,
        minutes: u8,
        seconds: u8,
        frames: u8,
    },
    InvalidSyncClock(&'static str),
    InvalidSacnPriority(u8),
    InvalidSourceName,
    InvalidPayloadLength(usize),
    InvalidPacketHeader(&'static str),
    UniverseMismatch {
        expected: UniverseKey,
        actual: UniverseKey,
    },
    UniverseNotFound(UniverseKey),
}

impl LightingSyncError {
    pub fn message(&self) -> String {
        match self {
            Self::UniverseOutOfRange {
                protocol,
                universe,
                min,
                max,
            } => format!(
                "{} 宇宙编号 {} 超出允许范围 {}..={}",
                protocol.label_zh(),
                universe,
                min,
                max
            ),
            Self::InvalidChannelRange {
                start_channel,
                channel_count,
            } => format!(
                "DMX 通道范围非法：起始通道 {}，通道数 {}",
                start_channel, channel_count
            ),
            Self::EmptyIdentifier(kind) => format!("{} 不能为空", kind),
            Self::InvalidProfileChannelCount { profile_id, count } => {
                format!("灯具规格 {} 的通道数 {} 非法", profile_id, count)
            }
            Self::DuplicateProfile(id) => format!("灯具规格 {} 已存在", id),
            Self::MissingProfile(id) => format!("未找到灯具规格 {}", id),
            Self::DuplicateFixture(id) => format!("灯具 {} 已配接", id),
            Self::MissingFixture(id) => format!("未找到已配接灯具 {}", id),
            Self::ChannelOverlap {
                existing_fixture,
                incoming_fixture,
                protocol,
                universe,
            } => format!(
                "通道冲突：{} 宇宙 {} 中灯具 {} 与 {} 地址重叠",
                protocol.label_zh(),
                universe,
                existing_fixture,
                incoming_fixture
            ),
            Self::DuplicateCue(id) => format!("Cue {} 已存在", id),
            Self::MissingCue(id) => format!("未找到 Cue {}", id),
            Self::MissingChannelRole { profile_id, role } => {
                format!("灯具规格 {} 不包含通道功能 {:?}", profile_id, role)
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => format!("拍号非法：{}/{}", numerator, denominator),
            Self::SelfReferencingFollowCue(id) => format!("Cue {} 不能自引用后续 Cue", id),
            Self::FollowCueCycle(id) => format!("Cue 后续链检测到循环：{}", id),
            Self::InvalidTimecode {
                hours,
                minutes,
                seconds,
                frames,
            } => format!(
                "时间码非法：{:02}:{:02}:{:02}:{:02}",
                hours, minutes, seconds, frames
            ),
            Self::InvalidSyncClock(reason) => format!("同步时钟参数非法：{}", reason),
            Self::InvalidSacnPriority(prio) => format!("sACN 优先级 {} 超出 0..=200", prio),
            Self::InvalidSourceName => "sACN 源名称不能为空且长度不能超过 64 字节".to_string(),
            Self::InvalidPayloadLength(len) => format!("DMX 载荷长度 {} 非法", len),
            Self::InvalidPacketHeader(reason) => format!("报文头校验失败：{}", reason),
            Self::UniverseMismatch { expected, actual } => format!(
                "宇宙键不匹配：期望 {:?}/{}，实际 {:?}/{}",
                expected.protocol, expected.universe, actual.protocol, actual.universe
            ),
            Self::UniverseNotFound(key) => {
                format!("未找到宇宙：{} {}", key.protocol.label_zh(), key.universe)
            }
        }
    }
}

impl fmt::Display for LightingSyncError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message())
    }
}

impl std::error::Error for LightingSyncError {}

#[derive(Debug, Clone)]
pub struct LightingCueSyncEngine {
    profiles: BTreeMap<String, FixtureProfile>,
    patches: BTreeMap<String, FixturePatch>,
    cues: BTreeMap<String, LightingCue>,
    universes: BTreeMap<UniverseKey, UniverseFrameState>,
    active_fades: Vec<ActiveFade>,
    history: Vec<CueExecutionEvent>,
    blackout_active: bool,
    merge_policy: MergePolicy,
}

impl LightingCueSyncEngine {
    pub fn new(merge_policy: MergePolicy) -> Self {
        Self {
            profiles: BTreeMap::new(),
            patches: BTreeMap::new(),
            cues: BTreeMap::new(),
            universes: BTreeMap::new(),
            active_fades: Vec::new(),
            history: Vec::new(),
            blackout_active: false,
            merge_policy,
        }
    }

    pub fn merge_policy(&self) -> MergePolicy {
        self.merge_policy
    }

    pub fn register_profile(&mut self, profile: FixtureProfile) -> Result<(), LightingSyncError> {
        profile.validate()?;
        if self.profiles.contains_key(&profile.id) {
            return Err(LightingSyncError::DuplicateProfile(profile.id));
        }
        self.profiles.insert(profile.id.clone(), profile);
        Ok(())
    }

    pub fn patch_fixture(&mut self, patch: FixturePatch) -> Result<(), LightingSyncError> {
        if patch.fixture_id.trim().is_empty() {
            return Err(LightingSyncError::EmptyIdentifier("灯具标识".to_string()));
        }
        if patch.label.trim().is_empty() {
            return Err(LightingSyncError::EmptyIdentifier("灯具名称".to_string()));
        }
        if self.patches.contains_key(&patch.fixture_id) {
            return Err(LightingSyncError::DuplicateFixture(patch.fixture_id));
        }
        let profile = self
            .profiles
            .get(&patch.profile_id)
            .ok_or_else(|| LightingSyncError::MissingProfile(patch.profile_id.clone()))?;
        let expected_len = u16::try_from(profile.channel_roles.len()).map_err(|_| {
            LightingSyncError::InvalidProfileChannelCount {
                profile_id: profile.id.clone(),
                count: profile.channel_roles.len(),
            }
        })?;
        if patch.address.channel_count != expected_len {
            return Err(LightingSyncError::InvalidChannelRange {
                start_channel: patch.address.start_channel,
                channel_count: patch.address.channel_count,
            });
        }
        for existing in self.patches.values() {
            if existing.address.overlaps(patch.address) {
                return Err(LightingSyncError::ChannelOverlap {
                    existing_fixture: existing.fixture_id.clone(),
                    incoming_fixture: patch.fixture_id.clone(),
                    protocol: patch.address.protocol,
                    universe: patch.address.universe,
                });
            }
        }
        let key = UniverseKey::new(patch.address.protocol, patch.address.universe)?;
        self.universes
            .entry(key)
            .or_insert_with(|| UniverseFrameState::new(key));
        self.patches.insert(patch.fixture_id.clone(), patch);
        Ok(())
    }

    pub fn register_cue(&mut self, cue: LightingCue) -> Result<(), LightingSyncError> {
        cue.validate()?;
        if self.cues.contains_key(&cue.cue_id) {
            return Err(LightingSyncError::DuplicateCue(cue.cue_id));
        }
        for target in &cue.targets {
            let patch = self
                .patches
                .get(&target.fixture_id)
                .ok_or_else(|| LightingSyncError::MissingFixture(target.fixture_id.clone()))?;
            let profile = self
                .profiles
                .get(&patch.profile_id)
                .ok_or_else(|| LightingSyncError::MissingProfile(patch.profile_id.clone()))?;
            if profile.channel_offset(target.channel_role).is_none() {
                return Err(LightingSyncError::MissingChannelRole {
                    profile_id: profile.id.clone(),
                    role: target.channel_role,
                });
            }
        }
        self.cues.insert(cue.cue_id.clone(), cue);
        Ok(())
    }

    pub fn trigger_cue(
        &mut self,
        cue_id: &str,
        now_ms: u64,
    ) -> Result<CueExecutionEvent, LightingSyncError> {
        let cue = self
            .cues
            .get(cue_id)
            .cloned()
            .ok_or_else(|| LightingSyncError::MissingCue(cue_id.to_string()))?;
        if cue.pre_blackout {
            self.zero_all_universes(now_ms);
        }
        let mut scheduled = 0usize;
        for target in &cue.targets {
            let patch = self
                .patches
                .get(&target.fixture_id)
                .ok_or_else(|| LightingSyncError::MissingFixture(target.fixture_id.clone()))?;
            if !patch.enabled {
                continue;
            }
            let profile = self
                .profiles
                .get(&patch.profile_id)
                .ok_or_else(|| LightingSyncError::MissingProfile(patch.profile_id.clone()))?;
            let offset = profile.channel_offset(target.channel_role).ok_or(
                LightingSyncError::MissingChannelRole {
                    profile_id: profile.id.clone(),
                    role: target.channel_role,
                },
            )?;
            let channel_index = (patch.address.start_channel - 1 + offset) as usize;
            let key = UniverseKey::new(patch.address.protocol, patch.address.universe)?;
            let state = self
                .universes
                .entry(key)
                .or_insert_with(|| UniverseFrameState::new(key));
            let current_val = state.channels[channel_index];
            self.active_fades.retain(|fade| {
                !(fade.key == key
                    && fade.channel_index == channel_index
                    && fade.priority <= cue.priority)
            });
            if cue.fade_in_ms == 0 {
                if !self.blackout_active || cue.priority == CuePriority::Blackout {
                    state.channels[channel_index] = target.target_value;
                    state.last_update_ms[channel_index] = now_ms;
                    state.sequence = state.sequence.wrapping_add(1);
                }
            } else {
                self.active_fades.push(ActiveFade {
                    cue_id: cue.cue_id.clone(),
                    key,
                    channel_index,
                    start_value: current_val,
                    target_value: target.target_value,
                    start_ms: now_ms,
                    duration_ms: cue.fade_in_ms,
                    curve: cue.curve,
                    priority: cue.priority,
                });
            }
            scheduled += 1;
        }
        let event = CueExecutionEvent {
            cue_id: cue.cue_id,
            cue_number: cue.cue_number,
            triggered_at_ms: now_ms,
            scheduled_fades: scheduled,
            pre_blackout_applied: cue.pre_blackout,
        };
        if self.history.len() >= MAX_HISTORY_EVENTS {
            self.history.remove(0);
        }
        self.history.push(event.clone());
        Ok(event)
    }

    pub fn step(&mut self, now_ms: u64) -> Result<Vec<UniverseFrameSnapshot>, LightingSyncError> {
        let mut remaining = Vec::with_capacity(self.active_fades.len());
        for fade in self.active_fades.drain(..) {
            let elapsed = now_ms.saturating_sub(fade.start_ms);
            let progress = if fade.duration_ms == 0 {
                1.0
            } else {
                (elapsed as f64) / (fade.duration_ms as f64)
            };
            let next_val = evaluate_fade(fade.start_value, fade.target_value, progress, fade.curve);
            let state = self
                .universes
                .entry(fade.key)
                .or_insert_with(|| UniverseFrameState::new(fade.key));
            if !self.blackout_active || fade.priority == CuePriority::Blackout {
                state.channels[fade.channel_index] = next_val;
                state.last_update_ms[fade.channel_index] = now_ms;
                state.sequence = state.sequence.wrapping_add(1);
            }
            if elapsed < fade.duration_ms as u64 {
                remaining.push(fade);
            }
        }
        self.active_fades = remaining;
        let mut snapshots = Vec::with_capacity(self.universes.len());
        for state in self.universes.values() {
            let non_zero_channels = state.channels.iter().filter(|v| **v > 0).count();
            let checksum = state
                .channels
                .iter()
                .fold(0u8, |acc, byte| acc.wrapping_add(*byte));
            snapshots.push(UniverseFrameSnapshot {
                key: state.key,
                sequence: state.sequence,
                non_zero_channels,
                checksum,
            });
        }
        Ok(snapshots)
    }

    pub fn set_blackout(&mut self, active: bool, now_ms: u64) {
        self.blackout_active = active;
        if active {
            self.zero_all_universes(now_ms);
        }
    }

    pub fn cancel_all_fades(&mut self) {
        self.active_fades.clear();
    }

    pub fn universe_channels(
        &self,
        key: UniverseKey,
    ) -> Result<&[u8; DMX_CHANNELS_PER_UNIVERSE], LightingSyncError> {
        self.universes
            .get(&key)
            .map(|state| &state.channels)
            .ok_or(LightingSyncError::UniverseNotFound(key))
    }

    pub fn export_dmx512_frame(&self, key: UniverseKey) -> Result<[u8; 513], LightingSyncError> {
        let channels = self.universe_channels(key)?;
        Ok(build_dmx512_frame(DMX_START_CODE_DEFAULT, channels))
    }

    pub fn export_artnet_packet(
        &self,
        key: UniverseKey,
        physical: u8,
    ) -> Result<Vec<u8>, LightingSyncError> {
        let state = self
            .universes
            .get(&key)
            .ok_or(LightingSyncError::UniverseNotFound(key))?;
        build_artnet_dmx_packet(key.universe, state.sequence, physical, &state.channels)
    }

    pub fn apply_external_input(
        &mut self,
        input: &DmxSourceInput,
    ) -> Result<usize, LightingSyncError> {
        let key = UniverseKey::new(input.protocol, input.universe)?;
        let state = self
            .universes
            .entry(key)
            .or_insert_with(|| UniverseFrameState::new(key));
        merge_universe_frame(self.merge_policy, state, input)
    }

    pub fn validate_all(&self) -> Result<ValidationReport, LightingSyncError> {
        for cue in self.cues.values() {
            let mut visited = BTreeSet::new();
            let mut current = Some(cue.cue_id.as_str());
            while let Some(id) = current {
                if !visited.insert(id.to_string()) {
                    return Err(LightingSyncError::FollowCueCycle(id.to_string()));
                }
                current = self
                    .cues
                    .get(id)
                    .and_then(|item| item.follow_cue_id.as_deref());
            }
        }
        Ok(ValidationReport {
            profile_count: self.profiles.len(),
            patch_count: self.patches.len(),
            cue_count: self.cues.len(),
            universe_count: self.universes.len(),
            has_overlap: false,
        })
    }

    pub fn sync_diagnostics(&self) -> SyncDiagnostics {
        SyncDiagnostics {
            blackout_active: self.blackout_active,
            active_fade_count: self.active_fades.len(),
            history_len: self.history.len(),
            tracked_universes: self.universes.len(),
        }
    }

    pub fn history(&self) -> &[CueExecutionEvent] {
        &self.history
    }

    fn zero_all_universes(&mut self, now_ms: u64) {
        for state in self.universes.values_mut() {
            state.channels = [0u8; DMX_CHANNELS_PER_UNIVERSE];
            state.last_update_ms = [now_ms; DMX_CHANNELS_PER_UNIVERSE];
            state.sequence = state.sequence.wrapping_add(1);
        }
    }
}

#[cfg(test)]
mod tests;
