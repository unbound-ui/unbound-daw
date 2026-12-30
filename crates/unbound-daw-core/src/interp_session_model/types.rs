use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub const INTERP_SESSION_SCHEMA_KEY: &str = "interp_session_model_v1";
pub const INTERP_SESSION_SCHEMA_VERSION: u32 = 1;
pub const MAX_LANGUAGE_CHANNELS: usize = 32;
pub const MAX_OPEN_MICS_LIMIT: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SeatRole {
    Chairman,
    Delegate,
    VipGuest,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum MicState {
    Off,
    Queued,
    Live,
    PriorityOverride,
    MutedByChairman,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum OutputBusSlot {
    ChannelA,
    ChannelB,
    ChannelC,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum InputSourceRef {
    Floor,
    LanguageChannel(u8),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConferenceSeat {
    pub seat_id: u16,
    pub display_name: String,
    pub delegation_code: String,
    pub role: SeatRole,
    pub mic_state: MicState,
    pub time_limit_secs: u32,
    pub elapsed_secs: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LanguageChannelSpec {
    pub channel_index: u8,
    pub iso_639_code: String,
    pub display_label: String,
    pub active_booth_id: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InterpreterBoothSpec {
    pub booth_id: u8,
    pub booth_label: String,
    pub listening_source: InputSourceRef,
    pub active_output_slot: OutputBusSlot,
    pub output_channels: BTreeMap<OutputBusSlot, u8>,
    pub cough_muted: bool,
    pub active_interpreter_index: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InterpSessionModel {
    pub schema_version: u32,
    pub conference_title: String,
    pub max_open_mics: usize,
    pub chairman_override_active: bool,
    pub seats: BTreeMap<u16, ConferenceSeat>,
    pub request_queue: VecDeque<u16>,
    pub languages: BTreeMap<u8, LanguageChannelSpec>,
    pub booths: BTreeMap<u8, InterpreterBoothSpec>,
    pub checksum_fnv1a_64: u64,
}

impl InterpSessionModel {
    pub fn new(
        conference_title: impl Into<String>,
        max_open_mics: usize,
    ) -> Result<Self, InterpSessionError> {
        if max_open_mics == 0 || max_open_mics > MAX_OPEN_MICS_LIMIT {
            return Err(InterpSessionError::InvalidOpenMicLimit(max_open_mics));
        }
        let mut model = Self {
            schema_version: INTERP_SESSION_SCHEMA_VERSION,
            conference_title: conference_title.into(),
            max_open_mics,
            chairman_override_active: false,
            seats: BTreeMap::new(),
            request_queue: VecDeque::new(),
            languages: BTreeMap::new(),
            booths: BTreeMap::new(),
            checksum_fnv1a_64: 0,
        };
        model.recompute_checksum()?;
        Ok(model)
    }

    pub fn register_seat(&mut self, seat: ConferenceSeat) -> Result<(), InterpSessionError> {
        if self.seats.contains_key(&seat.seat_id) {
            return Err(InterpSessionError::DuplicateSeatId(seat.seat_id));
        }
        self.seats.insert(seat.seat_id, seat);
        Ok(())
    }

    pub fn register_language(
        &mut self,
        spec: LanguageChannelSpec,
    ) -> Result<(), InterpSessionError> {
        if spec.channel_index == 0 || usize::from(spec.channel_index) > MAX_LANGUAGE_CHANNELS {
            return Err(InterpSessionError::ChannelIndexOutOfRange(
                spec.channel_index,
            ));
        }
        if !self.languages.contains_key(&spec.channel_index)
            && self.languages.len() >= MAX_LANGUAGE_CHANNELS
        {
            return Err(InterpSessionError::LanguageCapacityExceeded(
                self.languages.len() + 1,
            ));
        }
        if let Some(booth_id) = spec.active_booth_id
            && !self.booths.contains_key(&booth_id)
        {
            return Err(InterpSessionError::BoothNotFound(booth_id));
        }
        self.languages.insert(spec.channel_index, spec);
        Ok(())
    }

    pub fn register_booth(
        &mut self,
        booth: InterpreterBoothSpec,
    ) -> Result<(), InterpSessionError> {
        for channel in booth.output_channels.values() {
            if *channel == 0 || usize::from(*channel) > MAX_LANGUAGE_CHANNELS {
                return Err(InterpSessionError::ChannelIndexOutOfRange(*channel));
            }
        }
        if let InputSourceRef::LanguageChannel(source_ch) = booth.listening_source
            && (source_ch == 0 || usize::from(source_ch) > MAX_LANGUAGE_CHANNELS)
        {
            return Err(InterpSessionError::ChannelIndexOutOfRange(source_ch));
        }
        self.booths.insert(booth.booth_id, booth);
        Ok(())
    }

    pub fn set_booth_listening_source(
        &mut self,
        booth_id: u8,
        source: InputSourceRef,
    ) -> Result<(), InterpSessionError> {
        if let InputSourceRef::LanguageChannel(source_ch) = source
            && (source_ch == 0 || usize::from(source_ch) > MAX_LANGUAGE_CHANNELS)
        {
            return Err(InterpSessionError::ChannelIndexOutOfRange(source_ch));
        }
        let booth = self
            .booths
            .get_mut(&booth_id)
            .ok_or(InterpSessionError::BoothNotFound(booth_id))?;
        booth.listening_source = source;
        Ok(())
    }

    pub fn set_booth_cough_mute(
        &mut self,
        booth_id: u8,
        muted: bool,
    ) -> Result<(), InterpSessionError> {
        let booth = self
            .booths
            .get_mut(&booth_id)
            .ok_or(InterpSessionError::BoothNotFound(booth_id))?;
        booth.cough_muted = muted;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InterpSessionError {
    SeatNotFound(u16),
    DuplicateSeatId(u16),
    ChannelIndexOutOfRange(u8),
    LanguageCapacityExceeded(usize),
    BoothNotFound(u8),
    RelayCycleDetected(Vec<u8>),
    RelayHopLimitExceeded {
        channel: u8,
        hops: usize,
        max_hops: usize,
    },
    ChairmanPrivilegeRequired(u16),
    InvalidOpenMicLimit(usize),
    ChecksumMismatch {
        expected: u64,
        actual: u64,
    },
    SerializationFailed(String),
}

impl std::fmt::Display for InterpSessionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::SeatNotFound(id) => write!(f, "未找到编号为 {} 的会议席位", id),
            Self::DuplicateSeatId(id) => write!(f, "会议席位编号 {} 重复注册", id),
            Self::ChannelIndexOutOfRange(ch) => {
                write!(f, "语种信道编号 {} 超出允许范围（1..=32）", ch)
            }
            Self::LanguageCapacityExceeded(n) => {
                write!(f, "语种信道数量 {} 超过最大容量 32 路", n)
            }
            Self::BoothNotFound(id) => write!(f, "未找到编号为 {} 的同传译员间", id),
            Self::RelayCycleDetected(path) => write!(f, "检测到译员中继路由闭环：{:?}", path),
            Self::RelayHopLimitExceeded {
                channel,
                hops,
                max_hops,
            } => write!(
                f,
                "语种信道 {} 的中继跳数 {} 超出上限 {}",
                channel, hops, max_hops
            ),
            Self::ChairmanPrivilegeRequired(id) => write!(f, "席位 {} 无主席优先插话权限", id),
            Self::InvalidOpenMicLimit(n) => write!(f, "最大同时开麦数 {} 无效（允许 1..=8）", n),
            Self::ChecksumMismatch { expected, actual } => write!(
                f,
                "同传会话数据校验失败：期望 {:#018x}，实际 {:#018x}",
                expected, actual
            ),
            Self::SerializationFailed(msg) => write!(f, "同传会话序列化失败：{}", msg),
        }
    }
}

impl std::error::Error for InterpSessionError {}

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

pub trait SessionArbitrator {
    fn request_floor(&mut self, seat_id: u16) -> Result<MicState, InterpSessionError>;
    fn release_floor(&mut self, seat_id: u16) -> Result<Option<u16>, InterpSessionError>;
    fn trigger_chairman_override(
        &mut self,
        chairman_seat_id: u16,
        active: bool,
    ) -> Result<usize, InterpSessionError>;
    fn advance_speaker_clocks(&mut self, delta_secs: u32) -> Vec<u16>;
    fn validate_relay_dag(
        &self,
        max_hops: usize,
    ) -> Result<BTreeMap<u8, usize>, InterpSessionError>;
    fn recompute_checksum(&mut self) -> Result<u64, InterpSessionError>;
    fn verify_checksum(&self) -> Result<(), InterpSessionError>;
    fn export_extra_field_json(&self) -> Result<String, InterpSessionError>;
    fn import_extra_field_json(payload: &str) -> Result<InterpSessionModel, InterpSessionError>;
}

pub fn active_live_seat_ids(model: &InterpSessionModel) -> BTreeSet<u16> {
    model
        .seats
        .iter()
        .filter(|(_, seat)| matches!(seat.mic_state, MicState::Live | MicState::PriorityOverride))
        .map(|(id, _)| *id)
        .collect()
}
