use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_PPQ: u64 = 960;
const MAX_CHANNEL: u8 = 15;
const MAX_DATA_BYTE: u8 = 127;
const MAX_14BIT_VALUE: u16 = 16383;
const MIN_PITCH_BEND: i16 = -8192;
const MAX_PITCH_BEND: i16 = 8191;
const DEFAULT_MAX_EVENTS_PER_TRACK: usize = 65536;
const DEFAULT_MAX_TOTAL_EVENTS: usize = 524288;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

const CC_BANK_SELECT_MSB: u8 = 0;
const CC_MODULATION_MSB: u8 = 1;
const CC_PORTAMENTO_TIME_MSB: u8 = 5;
const CC_DATA_ENTRY_MSB: u8 = 6;
const CC_CHANNEL_VOLUME_MSB: u8 = 7;
const CC_BALANCE_MSB: u8 = 8;
const CC_PAN_MSB: u8 = 10;
const CC_EXPRESSION_MSB: u8 = 11;
const CC_BANK_SELECT_LSB: u8 = 32;
const CC_DATA_ENTRY_LSB: u8 = 38;
const CC_SUSTAIN_PEDAL: u8 = 64;
const CC_PORTAMENTO_SWITCH: u8 = 65;
const CC_SOSTENUTO_PEDAL: u8 = 66;
const CC_SOFT_PEDAL: u8 = 67;
const CC_LEGATO_FOOTSWITCH: u8 = 68;
const CC_HOLD_2: u8 = 69;
const CC_PORTAMENTO_CONTROL: u8 = 84;
const CC_REVERB_SEND: u8 = 91;
const CC_CHORUS_SEND: u8 = 93;
const CC_DATA_INC: u8 = 96;
const CC_DATA_DEC: u8 = 97;
const CC_NRPN_LSB: u8 = 98;
const CC_NRPN_MSB: u8 = 99;
const CC_RPN_LSB: u8 = 100;
const CC_RPN_MSB: u8 = 101;
const CC_ALL_SOUND_OFF: u8 = 120;
const CC_RESET_ALL_CONTROLLERS: u8 = 121;
const CC_LOCAL_CONTROL: u8 = 122;
const CC_ALL_NOTES_OFF: u8 = 123;
const CC_OMNI_OFF: u8 = 124;
const CC_OMNI_ON: u8 = 125;
const CC_MONO_ON: u8 = 126;
const CC_POLY_ON: u8 = 127;

pub fn default_ppq() -> u64 {
    DEFAULT_PPQ
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(u32);

impl TrackId {
    pub fn new(id: u32) -> Self {
        Self(id)
    }

    pub fn get(self) -> u32 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Channel(u8);

impl Channel {
    pub fn new(channel: u8) -> Result<Self, ChaseError> {
        if channel > MAX_CHANNEL {
            return Err(ChaseError::InvalidChannel { channel });
        }
        Ok(Self(channel))
    }

    pub fn get(self) -> u8 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CcNumber(u8);

impl CcNumber {
    pub fn new(cc: u8) -> Result<Self, ChaseError> {
        if cc > MAX_DATA_BYTE {
            return Err(ChaseError::InvalidCcNumber { cc });
        }
        Ok(Self(cc))
    }

    pub fn get(self) -> u8 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CcValue(u8);

impl CcValue {
    pub fn new(value: u8) -> Result<Self, ChaseError> {
        if value > MAX_DATA_BYTE {
            return Err(ChaseError::InvalidCcValue { value });
        }
        Ok(Self(value))
    }

    pub fn get(self) -> u8 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Value14Bit(u16);

impl Value14Bit {
    pub fn new(value: u16) -> Result<Self, ChaseError> {
        if value > MAX_14BIT_VALUE {
            return Err(ChaseError::Invalid14BitValue { value });
        }
        Ok(Self(value))
    }

    pub fn from_msb_lsb(msb: u8, lsb: u8) -> Result<Self, ChaseError> {
        if msb > MAX_DATA_BYTE {
            return Err(ChaseError::InvalidCcValue { value: msb });
        }
        if lsb > MAX_DATA_BYTE {
            return Err(ChaseError::InvalidCcValue { value: lsb });
        }
        Ok(Self((u16::from(msb) << 7) | u16::from(lsb)))
    }

    pub fn get(self) -> u16 {
        self.0
    }

    pub fn msb(self) -> u8 {
        ((self.0 >> 7) & 0x7f) as u8
    }

    pub fn lsb(self) -> u8 {
        (self.0 & 0x7f) as u8
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChaseError {
    InvalidChannel { channel: u8 },
    InvalidCcNumber { cc: u8 },
    InvalidCcValue { value: u8 },
    Invalid14BitValue { value: u16 },
    InvalidPitchBend { value: i16 },
    InvalidProgramNumber { program: u8 },
    InvalidPressure { pressure: u8 },
    InvalidPolyNote { note: u8 },
    InvalidCcPair { msb_cc: u8, lsb_cc: u8 },
    DuplicateEventId { event_id: u64 },
    EventLimitExceeded { limit: usize, actual: usize },
    TrackNotFound { track_id: u32 },
    InvalidRange { start_tick: u64, end_tick: u64 },
    InvalidPolicyConfig { reason: String },
}

impl fmt::Display for ChaseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel { channel } => {
                write!(f, "无效的 MIDI 通道号：{channel}（允许范围 0..=15）")
            }
            Self::InvalidCcNumber { cc } => {
                write!(f, "无效的 MIDI CC 编号：{cc}（允许范围 0..=127）")
            }
            Self::InvalidCcValue { value } => {
                write!(f, "无效的 MIDI CC 数值：{value}（允许范围 0..=127）")
            }
            Self::Invalid14BitValue { value } => {
                write!(f, "无效的 14 位控制值：{value}（允许范围 0..=16383）")
            }
            Self::InvalidPitchBend { value } => {
                write!(f, "无效的弯音值：{value}（允许范围 -8192..=8191）")
            }
            Self::InvalidProgramNumber { program } => {
                write!(f, "无效的音色编号：{program}（允许范围 0..=127）")
            }
            Self::InvalidPressure { pressure } => {
                write!(f, "无效的触后压力值：{pressure}（允许范围 0..=127）")
            }
            Self::InvalidPolyNote { note } => {
                write!(f, "无效的复音触后音高：{note}（允许范围 0..=127）")
            }
            Self::InvalidCcPair { msb_cc, lsb_cc } => {
                write!(
                    f,
                    "无效的 14 位 CC 配对：MSB={msb_cc}，LSB={lsb_cc}（要求 MSB 在 0..=31 且 LSB 等于 MSB+32）"
                )
            }
            Self::DuplicateEventId { event_id } => {
                write!(f, "检测到重复的控制事件标识：{event_id}")
            }
            Self::EventLimitExceeded { limit, actual } => {
                write!(f, "控制事件数量超过上限：实际 {actual}，上限 {limit}")
            }
            Self::TrackNotFound { track_id } => {
                write!(f, "未找到指定的轨道标识：{track_id}")
            }
            Self::InvalidRange {
                start_tick,
                end_tick,
            } => {
                write!(f, "无效的时间范围：起始 {start_tick} 大于结束 {end_tick}")
            }
            Self::InvalidPolicyConfig { reason } => {
                write!(f, "追赶恢复策略配置无效：{reason}")
            }
        }
    }
}

impl Error for ChaseError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SeekDirection {
    Forward,
    Backward,
    InPlace,
    LoopWrap,
}

impl SeekDirection {
    pub fn classify(from_tick: u64, target_tick: u64, loop_wrapped: bool) -> Self {
        if loop_wrapped {
            Self::LoopWrap
        } else if target_tick > from_tick {
            Self::Forward
        } else if target_tick < from_tick {
            Self::Backward
        } else {
            Self::InPlace
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Forward => "向前定位",
            Self::Backward => "向后定位",
            Self::InPlace => "原地定位",
            Self::LoopWrap => "循环回绕",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CcCategory {
    BankSelect,
    Modulation,
    BreathAndFoot,
    Portamento,
    DataEntry,
    ChannelVolume,
    BalanceAndPan,
    Expression,
    EffectsAndControls,
    SustainPedal,
    SostenutoAndSoftPedal,
    RpnNrpnSelect,
    ChannelMode,
    GeneralPurpose,
}

impl CcCategory {
    pub fn from_cc(cc: u8) -> Self {
        match cc {
            CC_BANK_SELECT_MSB | CC_BANK_SELECT_LSB => Self::BankSelect,
            CC_MODULATION_MSB | 33 => Self::Modulation,
            2 | 4 | 34 | 36 => Self::BreathAndFoot,
            CC_PORTAMENTO_TIME_MSB | 37 | CC_PORTAMENTO_SWITCH | CC_PORTAMENTO_CONTROL => {
                Self::Portamento
            }
            CC_DATA_ENTRY_MSB | CC_DATA_ENTRY_LSB => Self::DataEntry,
            CC_CHANNEL_VOLUME_MSB | 39 => Self::ChannelVolume,
            CC_BALANCE_MSB | CC_PAN_MSB | 40 | 42 => Self::BalanceAndPan,
            CC_EXPRESSION_MSB | 43 => Self::Expression,
            CC_SUSTAIN_PEDAL => Self::SustainPedal,
            CC_SOSTENUTO_PEDAL | CC_SOFT_PEDAL | CC_LEGATO_FOOTSWITCH | CC_HOLD_2 => {
                Self::SostenutoAndSoftPedal
            }
            CC_DATA_INC | CC_DATA_DEC | CC_NRPN_LSB | CC_NRPN_MSB | CC_RPN_LSB | CC_RPN_MSB => {
                Self::RpnNrpnSelect
            }
            CC_ALL_SOUND_OFF
            | CC_RESET_ALL_CONTROLLERS
            | CC_LOCAL_CONTROL
            | CC_ALL_NOTES_OFF
            | CC_OMNI_OFF
            | CC_OMNI_ON
            | CC_MONO_ON
            | CC_POLY_ON => Self::ChannelMode,
            12..=31 | 44..=63 | 70..=83 | 85..=95 => Self::EffectsAndControls,
            _ => Self::GeneralPurpose,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::BankSelect => "音色库选择",
            Self::Modulation => "调制轮",
            Self::BreathAndFoot => "呼吸与脚踏控制",
            Self::Portamento => "滑音控制",
            Self::DataEntry => "数据输入",
            Self::ChannelVolume => "通道音量",
            Self::BalanceAndPan => "平衡与声像",
            Self::Expression => "表情控制",
            Self::EffectsAndControls => "效果与音色控制",
            Self::SustainPedal => "延音踏板",
            Self::SostenutoAndSoftPedal => "持续音与弱音踏板",
            Self::RpnNrpnSelect => "参数号选择",
            Self::ChannelMode => "通道模式控制",
            Self::GeneralPurpose => "通用控制",
        }
    }
}

pub fn default_cc_value(cc: u8) -> u8 {
    match cc {
        CC_CHANNEL_VOLUME_MSB => 100,
        CC_BALANCE_MSB | CC_PAN_MSB => 64,
        CC_EXPRESSION_MSB => 127,
        70..=79 => 64,
        CC_REVERB_SEND => 40,
        _ => 0,
    }
}

pub fn is_reset_all_controllers_target(cc: u8) -> bool {
    matches!(
        cc,
        CC_MODULATION_MSB
            | 33
            | CC_EXPRESSION_MSB
            | 43
            | CC_SUSTAIN_PEDAL
            | CC_PORTAMENTO_SWITCH
            | CC_SOSTENUTO_PEDAL
            | CC_SOFT_PEDAL
            | CC_LEGATO_FOOTSWITCH
            | CC_HOLD_2
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CcChaseMode {
    Chase,
    Skip,
    ResetToDefault,
    ChaseIfNonDefault,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ControlEventKind {
    Cc {
        cc: CcNumber,
        value: CcValue,
    },
    CcPair14Bit {
        msb_cc: CcNumber,
        lsb_cc: CcNumber,
        value: Value14Bit,
    },
    PitchBend {
        value: i16,
    },
    ChannelPressure {
        pressure: u8,
    },
    PolyAftertouch {
        note: u8,
        pressure: u8,
    },
    ProgramChange {
        program: u8,
        bank_msb: Option<u8>,
        bank_lsb: Option<u8>,
    },
    RpnValue {
        param_msb: u8,
        param_lsb: u8,
        data_msb: u8,
        data_lsb: Option<u8>,
    },
    NrpnValue {
        param_msb: u8,
        param_lsb: u8,
        data_msb: u8,
        data_lsb: Option<u8>,
    },
}

impl ControlEventKind {
    pub fn cc(cc: u8, value: u8) -> Result<Self, ChaseError> {
        Ok(Self::Cc {
            cc: CcNumber::new(cc)?,
            value: CcValue::new(value)?,
        })
    }

    pub fn cc_pair_14bit(msb_cc: u8, lsb_cc: u8, value: u16) -> Result<Self, ChaseError> {
        if msb_cc > 31 || lsb_cc != msb_cc.saturating_add(32) {
            return Err(ChaseError::InvalidCcPair { msb_cc, lsb_cc });
        }
        Ok(Self::CcPair14Bit {
            msb_cc: CcNumber::new(msb_cc)?,
            lsb_cc: CcNumber::new(lsb_cc)?,
            value: Value14Bit::new(value)?,
        })
    }

    pub fn pitch_bend(value: i16) -> Result<Self, ChaseError> {
        if !(MIN_PITCH_BEND..=MAX_PITCH_BEND).contains(&value) {
            return Err(ChaseError::InvalidPitchBend { value });
        }
        Ok(Self::PitchBend { value })
    }

    pub fn channel_pressure(pressure: u8) -> Result<Self, ChaseError> {
        if pressure > MAX_DATA_BYTE {
            return Err(ChaseError::InvalidPressure { pressure });
        }
        Ok(Self::ChannelPressure { pressure })
    }

    pub fn poly_aftertouch(note: u8, pressure: u8) -> Result<Self, ChaseError> {
        if note > MAX_DATA_BYTE {
            return Err(ChaseError::InvalidPolyNote { note });
        }
        if pressure > MAX_DATA_BYTE {
            return Err(ChaseError::InvalidPressure { pressure });
        }
        Ok(Self::PolyAftertouch { note, pressure })
    }

    pub fn program_change(
        program: u8,
        bank_msb: Option<u8>,
        bank_lsb: Option<u8>,
    ) -> Result<Self, ChaseError> {
        if program > MAX_DATA_BYTE {
            return Err(ChaseError::InvalidProgramNumber { program });
        }
        if let Some(msb) = bank_msb
            && msb > MAX_DATA_BYTE
        {
            return Err(ChaseError::InvalidCcValue { value: msb });
        }
        if let Some(lsb) = bank_lsb
            && lsb > MAX_DATA_BYTE
        {
            return Err(ChaseError::InvalidCcValue { value: lsb });
        }
        Ok(Self::ProgramChange {
            program,
            bank_msb,
            bank_lsb,
        })
    }

    pub fn rpn_value(
        param_msb: u8,
        param_lsb: u8,
        data_msb: u8,
        data_lsb: Option<u8>,
    ) -> Result<Self, ChaseError> {
        validate_rpn_nrpn(param_msb, param_lsb, data_msb, data_lsb)?;
        Ok(Self::RpnValue {
            param_msb,
            param_lsb,
            data_msb,
            data_lsb,
        })
    }

    pub fn nrpn_value(
        param_msb: u8,
        param_lsb: u8,
        data_msb: u8,
        data_lsb: Option<u8>,
    ) -> Result<Self, ChaseError> {
        validate_rpn_nrpn(param_msb, param_lsb, data_msb, data_lsb)?;
        Ok(Self::NrpnValue {
            param_msb,
            param_lsb,
            data_msb,
            data_lsb,
        })
    }
}

fn validate_rpn_nrpn(
    param_msb: u8,
    param_lsb: u8,
    data_msb: u8,
    data_lsb: Option<u8>,
) -> Result<(), ChaseError> {
    if param_msb > MAX_DATA_BYTE {
        return Err(ChaseError::InvalidCcNumber { cc: param_msb });
    }
    if param_lsb > MAX_DATA_BYTE {
        return Err(ChaseError::InvalidCcNumber { cc: param_lsb });
    }
    if data_msb > MAX_DATA_BYTE {
        return Err(ChaseError::InvalidCcValue { value: data_msb });
    }
    if let Some(lsb) = data_lsb
        && lsb > MAX_DATA_BYTE
    {
        return Err(ChaseError::InvalidCcValue { value: lsb });
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiControlEvent {
    pub event_id: u64,
    pub track_id: TrackId,
    pub channel: Channel,
    pub tick: u64,
    pub seq: u64,
    pub kind: ControlEventKind,
    pub muted: bool,
    pub clip_id: Option<u64>,
}

impl MidiControlEvent {
    pub fn new(
        event_id: u64,
        track_id: TrackId,
        channel: Channel,
        tick: u64,
        seq: u64,
        kind: ControlEventKind,
    ) -> Self {
        Self {
            event_id,
            track_id,
            channel,
            tick,
            seq,
            kind,
            muted: false,
            clip_id: None,
        }
    }

    pub fn with_muted(mut self, muted: bool) -> Self {
        self.muted = muted;
        self
    }

    pub fn with_clip(mut self, clip_id: Option<u64>) -> Self {
        self.clip_id = clip_id;
        self
    }

    fn sort_key(&self) -> (u64, u64, u64) {
        (self.tick, self.seq, self.event_id)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChasePolicy {
    pub chase_cc: bool,
    pub chase_14bit_pairs: bool,
    pub chase_pitch_bend: bool,
    pub chase_channel_pressure: bool,
    pub chase_poly_aftertouch: bool,
    pub chase_program_change: bool,
    pub chase_bank_select: bool,
    pub chase_sustain_pedal: bool,
    pub chase_rpn_nrpn: bool,
    pub honor_reset_all_controllers: bool,
    pub ignore_muted_events: bool,
    pub dedup_unchanged_outputs: bool,
    pub include_events_at_target_tick: bool,
    pub emit_sustain_off_on_backward_seek: bool,
    pub max_events_per_track: usize,
    pub max_total_events: usize,
    pub cc_overrides: BTreeMap<u8, CcChaseMode>,
    pub category_overrides: BTreeMap<CcCategory, CcChaseMode>,
    pub custom_defaults: BTreeMap<u8, u8>,
}

impl ChasePolicy {
    pub fn daw_standard() -> Self {
        Self {
            chase_cc: true,
            chase_14bit_pairs: true,
            chase_pitch_bend: true,
            chase_channel_pressure: true,
            chase_poly_aftertouch: false,
            chase_program_change: true,
            chase_bank_select: true,
            chase_sustain_pedal: true,
            chase_rpn_nrpn: true,
            honor_reset_all_controllers: true,
            ignore_muted_events: true,
            dedup_unchanged_outputs: true,
            include_events_at_target_tick: false,
            emit_sustain_off_on_backward_seek: true,
            max_events_per_track: DEFAULT_MAX_EVENTS_PER_TRACK,
            max_total_events: DEFAULT_MAX_TOTAL_EVENTS,
            cc_overrides: BTreeMap::new(),
            category_overrides: BTreeMap::new(),
            custom_defaults: BTreeMap::new(),
        }
    }

    pub fn minimal_performance() -> Self {
        let mut policy = Self::daw_standard();
        policy.chase_program_change = false;
        policy.chase_bank_select = false;
        policy.chase_rpn_nrpn = false;
        policy.chase_poly_aftertouch = false;
        policy
    }

    pub fn live_safe() -> Self {
        let mut policy = Self::daw_standard();
        policy.chase_sustain_pedal = false;
        policy.emit_sustain_off_on_backward_seek = true;
        policy.dedup_unchanged_outputs = true;
        policy
            .category_overrides
            .insert(CcCategory::ChannelMode, CcChaseMode::Skip);
        policy
    }

    pub fn strict_reset_on_seek() -> Self {
        let mut policy = Self::daw_standard();
        policy.dedup_unchanged_outputs = false;
        policy.honor_reset_all_controllers = true;
        policy.emit_sustain_off_on_backward_seek = true;
        policy
    }

    pub fn validate(&self) -> Result<(), ChaseError> {
        if self.max_events_per_track == 0 {
            return Err(ChaseError::InvalidPolicyConfig {
                reason: "单轨最大事件数上限不能为 0".to_string(),
            });
        }
        if self.max_total_events < self.max_events_per_track {
            return Err(ChaseError::InvalidPolicyConfig {
                reason: "全局最大事件数上限不能小于单轨上限".to_string(),
            });
        }
        for &cc in self.cc_overrides.keys() {
            if cc > MAX_DATA_BYTE {
                return Err(ChaseError::InvalidCcNumber { cc });
            }
        }
        for (&cc, &value) in &self.custom_defaults {
            if cc > MAX_DATA_BYTE {
                return Err(ChaseError::InvalidCcNumber { cc });
            }
            if value > MAX_DATA_BYTE {
                return Err(ChaseError::InvalidCcValue { value });
            }
        }
        Ok(())
    }

    pub fn effective_default(&self, cc: u8) -> u8 {
        match self.custom_defaults.get(&cc) {
            Some(&val) => val,
            None => default_cc_value(cc),
        }
    }

    pub fn effective_cc_mode(&self, cc: u8) -> CcChaseMode {
        if let Some(&mode) = self.cc_overrides.get(&cc) {
            return mode;
        }
        if cc == CC_SUSTAIN_PEDAL && !self.chase_sustain_pedal {
            return CcChaseMode::Skip;
        }
        if matches!(cc, CC_BANK_SELECT_MSB | CC_BANK_SELECT_LSB) && !self.chase_bank_select {
            return CcChaseMode::Skip;
        }
        let category = CcCategory::from_cc(cc);
        if category == CcCategory::ChannelMode {
            return CcChaseMode::Skip;
        }
        if let Some(&mode) = self.category_overrides.get(&category) {
            return mode;
        }
        if self.chase_cc {
            CcChaseMode::Chase
        } else {
            CcChaseMode::Skip
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CcTimeline {
    tracks: BTreeMap<TrackId, Vec<MidiControlEvent>>,
    event_ids: BTreeSet<u64>,
}

impl CcTimeline {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(
        &mut self,
        event: MidiControlEvent,
        policy: &ChasePolicy,
    ) -> Result<(), ChaseError> {
        policy.validate()?;
        if !self.event_ids.insert(event.event_id) {
            return Err(ChaseError::DuplicateEventId {
                event_id: event.event_id,
            });
        }
        let total = self.total_events() + 1;
        if total > policy.max_total_events {
            self.event_ids.remove(&event.event_id);
            return Err(ChaseError::EventLimitExceeded {
                limit: policy.max_total_events,
                actual: total,
            });
        }
        let track_events = self.tracks.entry(event.track_id).or_default();
        if track_events.len() + 1 > policy.max_events_per_track {
            self.event_ids.remove(&event.event_id);
            return Err(ChaseError::EventLimitExceeded {
                limit: policy.max_events_per_track,
                actual: track_events.len() + 1,
            });
        }
        let key = event.sort_key();
        let insert_idx = track_events.partition_point(|e| e.sort_key() <= key);
        track_events.insert(insert_idx, event);
        Ok(())
    }

    pub fn track_events(&self, track_id: TrackId) -> Option<&[MidiControlEvent]> {
        self.tracks.get(&track_id).map(Vec::as_slice)
    }

    pub fn track_ids(&self) -> Vec<TrackId> {
        self.tracks.keys().copied().collect()
    }

    pub fn total_events(&self) -> usize {
        self.tracks.values().map(Vec::len).sum()
    }

    pub fn remove_clip(&mut self, clip_id: u64) -> usize {
        let mut removed = 0usize;
        for events in self.tracks.values_mut() {
            let before = events.len();
            events.retain(|ev| {
                let keep = ev.clip_id != Some(clip_id);
                if !keep {
                    self.event_ids.remove(&ev.event_id);
                }
                keep
            });
            removed += before - events.len();
        }
        self.tracks.retain(|_, events| !events.is_empty());
        removed
    }

    pub fn events_in_range(
        &self,
        track_id: TrackId,
        start_tick: u64,
        end_tick: u64,
    ) -> Result<Vec<&MidiControlEvent>, ChaseError> {
        if start_tick > end_tick {
            return Err(ChaseError::InvalidRange {
                start_tick,
                end_tick,
            });
        }
        let Some(events) = self.tracks.get(&track_id) else {
            return Err(ChaseError::TrackNotFound {
                track_id: track_id.get(),
            });
        };
        Ok(events
            .iter()
            .filter(|ev| ev.tick >= start_tick && ev.tick <= end_tick)
            .collect())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EmissionPriority {
    BankSelect = 0,
    ProgramChange = 1,
    RpnNrpn = 2,
    VolumePanExpression = 3,
    GeneralCc = 4,
    Pedals = 5,
    PitchBend = 6,
    Aftertouch = 7,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StateKey {
    Cc(u8),
    CcPair14Bit(u8, u8),
    PitchBend,
    ChannelPressure,
    PolyAftertouch(u8),
    BankMsb,
    BankLsb,
    ProgramChange,
    Rpn(u8, u8),
    Nrpn(u8, u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StateValue {
    U8(u8),
    U16(u16),
    I16(i16),
    Program {
        program: u8,
        bank_msb: Option<u8>,
        bank_lsb: Option<u8>,
    },
    Param {
        data_msb: u8,
        data_lsb: Option<u8>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChaseEmission {
    pub track_id: TrackId,
    pub channel: Channel,
    pub target_tick: u64,
    pub source_tick: Option<u64>,
    pub priority: EmissionPriority,
    pub kind: ControlEventKind,
    pub is_default_reset: bool,
}

impl ChaseEmission {
    fn sort_key(&self) -> (u32, u8, u8, u64) {
        let detail = match &self.kind {
            ControlEventKind::Cc { cc, .. } => u64::from(cc.get()),
            ControlEventKind::CcPair14Bit { msb_cc, .. } => 200 + u64::from(msb_cc.get()),
            ControlEventKind::ProgramChange { program, .. } => 400 + u64::from(*program),
            ControlEventKind::RpnValue {
                param_msb,
                param_lsb,
                ..
            } => 600 + (u64::from(*param_msb) << 7) + u64::from(*param_lsb),
            ControlEventKind::NrpnValue {
                param_msb,
                param_lsb,
                ..
            } => 20000 + (u64::from(*param_msb) << 7) + u64::from(*param_lsb),
            ControlEventKind::PitchBend { .. } => 40000,
            ControlEventKind::ChannelPressure { .. } => 40001,
            ControlEventKind::PolyAftertouch { note, .. } => 40100 + u64::from(*note),
        };
        (
            self.track_id.get(),
            self.channel.get(),
            self.priority as u8,
            detail,
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChaseReport {
    pub direction: SeekDirection,
    pub from_tick: u64,
    pub target_tick: u64,
    pub scanned_events: usize,
    pub skipped_muted: usize,
    pub reset_all_controllers_hits: usize,
    pub emitted_count: usize,
    pub dedup_suppressed_count: usize,
    pub default_resets_emitted: usize,
    pub affected_tracks: BTreeSet<TrackId>,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChasePlan {
    pub direction: SeekDirection,
    pub from_tick: u64,
    pub target_tick: u64,
    pub emissions: Vec<ChaseEmission>,
    pub fingerprint: u64,
    pub report: ChaseReport,
}

#[derive(Debug, Default)]
struct ChannelAccumulator {
    cc: BTreeMap<u8, (u8, Option<u64>, bool)>,
    cc_pairs: BTreeMap<(u8, u8), (u16, Option<u64>)>,
    pitch_bend: Option<(i16, Option<u64>, bool)>,
    channel_pressure: Option<(u8, Option<u64>, bool)>,
    poly_aftertouch: BTreeMap<u8, (u8, Option<u64>, bool)>,
    bank_msb: Option<(u8, Option<u64>)>,
    bank_lsb: Option<(u8, Option<u64>)>,
    program: Option<(u8, Option<u64>)>,
    rpn: BTreeMap<(u8, u8), (u8, Option<u8>, Option<u64>)>,
    nrpn: BTreeMap<(u8, u8), (u8, Option<u8>, Option<u64>)>,
}

impl ChannelAccumulator {
    fn apply_reset_all_controllers(&mut self, tick: u64, policy: &ChasePolicy) {
        let mut keys_to_reset = Vec::new();
        for &cc in self.cc.keys() {
            if is_reset_all_controllers_target(cc) {
                keys_to_reset.push(cc);
            }
        }
        for cc in keys_to_reset {
            self.cc
                .insert(cc, (policy.effective_default(cc), Some(tick), true));
        }
        if self.pitch_bend.is_some() {
            self.pitch_bend = Some((0, Some(tick), true));
        }
        if self.channel_pressure.is_some() {
            self.channel_pressure = Some((0, Some(tick), true));
        }
        for entry in self.poly_aftertouch.values_mut() {
            *entry = (0, Some(tick), true);
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct SeekRestorer {
    last_state: BTreeMap<(TrackId, Channel), BTreeMap<StateKey, StateValue>>,
}

impl SeekRestorer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reset_all_state(&mut self) {
        self.last_state.clear();
    }

    pub fn reset_track_state(&mut self, track_id: TrackId) {
        self.last_state.retain(|(tid, _), _| *tid != track_id);
    }

    pub fn snapshot_for(
        &self,
        track_id: TrackId,
        channel: Channel,
    ) -> Option<&BTreeMap<StateKey, StateValue>> {
        self.last_state.get(&(track_id, channel))
    }

    pub fn plan_seek(
        &self,
        timeline: &CcTimeline,
        from_tick: u64,
        target_tick: u64,
        loop_wrapped: bool,
        policy: &ChasePolicy,
    ) -> Result<ChasePlan, ChaseError> {
        policy.validate()?;
        let direction = SeekDirection::classify(from_tick, target_tick, loop_wrapped);

        let mut scanned_events = 0usize;
        let mut skipped_muted = 0usize;
        let mut reset_all_controllers_hits = 0usize;
        let mut dedup_suppressed_count = 0usize;
        let mut default_resets_emitted = 0usize;
        let mut affected_tracks = BTreeSet::new();
        let mut emissions = Vec::new();

        for (&track_id, events) in &timeline.tracks {
            let mut per_channel: BTreeMap<Channel, ChannelAccumulator> = BTreeMap::new();

            for ev in events {
                let within_seek = if policy.include_events_at_target_tick {
                    ev.tick <= target_tick
                } else {
                    ev.tick < target_tick
                };
                if !within_seek {
                    break;
                }
                scanned_events += 1;
                if policy.ignore_muted_events && ev.muted {
                    skipped_muted += 1;
                    continue;
                }

                let acc = per_channel.entry(ev.channel).or_default();
                match &ev.kind {
                    ControlEventKind::Cc { cc, value } => {
                        let cc_num = cc.get();
                        let val = value.get();
                        if cc_num == CC_RESET_ALL_CONTROLLERS && policy.honor_reset_all_controllers
                        {
                            reset_all_controllers_hits += 1;
                            acc.apply_reset_all_controllers(ev.tick, policy);
                            continue;
                        }
                        if cc_num == CC_BANK_SELECT_MSB {
                            acc.bank_msb = Some((val, Some(ev.tick)));
                        } else if cc_num == CC_BANK_SELECT_LSB {
                            acc.bank_lsb = Some((val, Some(ev.tick)));
                        }
                        acc.cc.insert(cc_num, (val, Some(ev.tick), false));
                    }
                    ControlEventKind::CcPair14Bit {
                        msb_cc,
                        lsb_cc,
                        value,
                    } => {
                        acc.cc_pairs
                            .insert((msb_cc.get(), lsb_cc.get()), (value.get(), Some(ev.tick)));
                    }
                    ControlEventKind::PitchBend { value } => {
                        acc.pitch_bend = Some((*value, Some(ev.tick), false));
                    }
                    ControlEventKind::ChannelPressure { pressure } => {
                        acc.channel_pressure = Some((*pressure, Some(ev.tick), false));
                    }
                    ControlEventKind::PolyAftertouch { note, pressure } => {
                        acc.poly_aftertouch
                            .insert(*note, (*pressure, Some(ev.tick), false));
                    }
                    ControlEventKind::ProgramChange {
                        program,
                        bank_msb,
                        bank_lsb,
                    } => {
                        if let Some(msb) = bank_msb {
                            acc.bank_msb = Some((*msb, Some(ev.tick)));
                        }
                        if let Some(lsb) = bank_lsb {
                            acc.bank_lsb = Some((*lsb, Some(ev.tick)));
                        }
                        acc.program = Some((*program, Some(ev.tick)));
                    }
                    ControlEventKind::RpnValue {
                        param_msb,
                        param_lsb,
                        data_msb,
                        data_lsb,
                    } => {
                        acc.rpn.insert(
                            (*param_msb, *param_lsb),
                            (*data_msb, *data_lsb, Some(ev.tick)),
                        );
                    }
                    ControlEventKind::NrpnValue {
                        param_msb,
                        param_lsb,
                        data_msb,
                        data_lsb,
                    } => {
                        acc.nrpn.insert(
                            (*param_msb, *param_lsb),
                            (*data_msb, *data_lsb, Some(ev.tick)),
                        );
                    }
                }
            }

            if matches!(direction, SeekDirection::Backward | SeekDirection::LoopWrap)
                && policy.emit_sustain_off_on_backward_seek
            {
                for (&(tid, ch), prev) in &self.last_state {
                    if tid != track_id {
                        continue;
                    }
                    if let Some(StateValue::U8(prev_val)) =
                        prev.get(&StateKey::Cc(CC_SUSTAIN_PEDAL))
                        && *prev_val >= 64
                    {
                        let acc = per_channel.entry(ch).or_default();
                        acc.cc.entry(CC_SUSTAIN_PEDAL).or_insert((0, None, true));
                    }
                }
            }

            for (channel, acc) in per_channel {
                let prev = self.last_state.get(&(track_id, channel));

                if policy.chase_bank_select {
                    if let Some((msb, src_tick)) = acc.bank_msb {
                        let candidate = StateValue::U8(msb);
                        if should_emit(prev, &StateKey::BankMsb, candidate, policy) {
                            if let Ok(kind) = ControlEventKind::cc(CC_BANK_SELECT_MSB, msb) {
                                emissions.push(ChaseEmission {
                                    track_id,
                                    channel,
                                    target_tick,
                                    source_tick: src_tick,
                                    priority: EmissionPriority::BankSelect,
                                    kind,
                                    is_default_reset: false,
                                });
                                affected_tracks.insert(track_id);
                            }
                        } else {
                            dedup_suppressed_count += 1;
                        }
                    }
                    if let Some((lsb, src_tick)) = acc.bank_lsb {
                        let candidate = StateValue::U8(lsb);
                        if should_emit(prev, &StateKey::BankLsb, candidate, policy) {
                            if let Ok(kind) = ControlEventKind::cc(CC_BANK_SELECT_LSB, lsb) {
                                emissions.push(ChaseEmission {
                                    track_id,
                                    channel,
                                    target_tick,
                                    source_tick: src_tick,
                                    priority: EmissionPriority::BankSelect,
                                    kind,
                                    is_default_reset: false,
                                });
                                affected_tracks.insert(track_id);
                            }
                        } else {
                            dedup_suppressed_count += 1;
                        }
                    }
                }

                if policy.chase_program_change
                    && let Some((program, src_tick)) = acc.program
                {
                    let bank_msb = if policy.chase_bank_select {
                        acc.bank_msb.map(|(v, _)| v)
                    } else {
                        None
                    };
                    let bank_lsb = if policy.chase_bank_select {
                        acc.bank_lsb.map(|(v, _)| v)
                    } else {
                        None
                    };
                    let candidate = StateValue::Program {
                        program,
                        bank_msb,
                        bank_lsb,
                    };
                    if should_emit(prev, &StateKey::ProgramChange, candidate, policy) {
                        if let Ok(kind) =
                            ControlEventKind::program_change(program, bank_msb, bank_lsb)
                        {
                            emissions.push(ChaseEmission {
                                track_id,
                                channel,
                                target_tick,
                                source_tick: src_tick,
                                priority: EmissionPriority::ProgramChange,
                                kind,
                                is_default_reset: false,
                            });
                            affected_tracks.insert(track_id);
                        }
                    } else {
                        dedup_suppressed_count += 1;
                    }
                }

                if policy.chase_rpn_nrpn {
                    for ((p_msb, p_lsb), (d_msb, d_lsb, src_tick)) in acc.rpn {
                        let candidate = StateValue::Param {
                            data_msb: d_msb,
                            data_lsb: d_lsb,
                        };
                        if should_emit(prev, &StateKey::Rpn(p_msb, p_lsb), candidate, policy) {
                            if let Ok(kind) =
                                ControlEventKind::rpn_value(p_msb, p_lsb, d_msb, d_lsb)
                            {
                                emissions.push(ChaseEmission {
                                    track_id,
                                    channel,
                                    target_tick,
                                    source_tick: src_tick,
                                    priority: EmissionPriority::RpnNrpn,
                                    kind,
                                    is_default_reset: false,
                                });
                                affected_tracks.insert(track_id);
                            }
                        } else {
                            dedup_suppressed_count += 1;
                        }
                    }
                    for ((p_msb, p_lsb), (d_msb, d_lsb, src_tick)) in acc.nrpn {
                        let candidate = StateValue::Param {
                            data_msb: d_msb,
                            data_lsb: d_lsb,
                        };
                        if should_emit(prev, &StateKey::Nrpn(p_msb, p_lsb), candidate, policy) {
                            if let Ok(kind) =
                                ControlEventKind::nrpn_value(p_msb, p_lsb, d_msb, d_lsb)
                            {
                                emissions.push(ChaseEmission {
                                    track_id,
                                    channel,
                                    target_tick,
                                    source_tick: src_tick,
                                    priority: EmissionPriority::RpnNrpn,
                                    kind,
                                    is_default_reset: false,
                                });
                                affected_tracks.insert(track_id);
                            }
                        } else {
                            dedup_suppressed_count += 1;
                        }
                    }
                }

                for (cc_num, (val, src_tick, is_reset)) in acc.cc {
                    if matches!(cc_num, CC_BANK_SELECT_MSB | CC_BANK_SELECT_LSB) {
                        continue;
                    }
                    let mode = policy.effective_cc_mode(cc_num);
                    let (final_val, reset_flag) = match mode {
                        CcChaseMode::Skip => continue,
                        CcChaseMode::ResetToDefault => (policy.effective_default(cc_num), true),
                        CcChaseMode::ChaseIfNonDefault => {
                            if val == policy.effective_default(cc_num) && !is_reset {
                                continue;
                            }
                            (val, is_reset)
                        }
                        CcChaseMode::Chase => (val, is_reset),
                    };
                    let candidate = StateValue::U8(final_val);
                    if should_emit(prev, &StateKey::Cc(cc_num), candidate, policy) {
                        if let Ok(kind) = ControlEventKind::cc(cc_num, final_val) {
                            let priority = cc_emission_priority(cc_num);
                            if reset_flag {
                                default_resets_emitted += 1;
                            }
                            emissions.push(ChaseEmission {
                                track_id,
                                channel,
                                target_tick,
                                source_tick: src_tick,
                                priority,
                                kind,
                                is_default_reset: reset_flag,
                            });
                            affected_tracks.insert(track_id);
                        }
                    } else {
                        dedup_suppressed_count += 1;
                    }
                }

                if policy.chase_14bit_pairs {
                    for ((msb_cc, lsb_cc), (val, src_tick)) in acc.cc_pairs {
                        let candidate = StateValue::U16(val);
                        if should_emit(
                            prev,
                            &StateKey::CcPair14Bit(msb_cc, lsb_cc),
                            candidate,
                            policy,
                        ) {
                            if let Ok(kind) = ControlEventKind::cc_pair_14bit(msb_cc, lsb_cc, val) {
                                emissions.push(ChaseEmission {
                                    track_id,
                                    channel,
                                    target_tick,
                                    source_tick: src_tick,
                                    priority: cc_emission_priority(msb_cc),
                                    kind,
                                    is_default_reset: false,
                                });
                                affected_tracks.insert(track_id);
                            }
                        } else {
                            dedup_suppressed_count += 1;
                        }
                    }
                }

                if policy.chase_pitch_bend
                    && let Some((pb, src_tick, is_reset)) = acc.pitch_bend
                {
                    let candidate = StateValue::I16(pb);
                    if should_emit(prev, &StateKey::PitchBend, candidate, policy) {
                        if let Ok(kind) = ControlEventKind::pitch_bend(pb) {
                            if is_reset {
                                default_resets_emitted += 1;
                            }
                            emissions.push(ChaseEmission {
                                track_id,
                                channel,
                                target_tick,
                                source_tick: src_tick,
                                priority: EmissionPriority::PitchBend,
                                kind,
                                is_default_reset: is_reset,
                            });
                            affected_tracks.insert(track_id);
                        }
                    } else {
                        dedup_suppressed_count += 1;
                    }
                }

                if policy.chase_channel_pressure
                    && let Some((pressure, src_tick, is_reset)) = acc.channel_pressure
                {
                    let candidate = StateValue::U8(pressure);
                    if should_emit(prev, &StateKey::ChannelPressure, candidate, policy) {
                        if let Ok(kind) = ControlEventKind::channel_pressure(pressure) {
                            if is_reset {
                                default_resets_emitted += 1;
                            }
                            emissions.push(ChaseEmission {
                                track_id,
                                channel,
                                target_tick,
                                source_tick: src_tick,
                                priority: EmissionPriority::Aftertouch,
                                kind,
                                is_default_reset: is_reset,
                            });
                            affected_tracks.insert(track_id);
                        }
                    } else {
                        dedup_suppressed_count += 1;
                    }
                }

                if policy.chase_poly_aftertouch {
                    for (note, (pressure, src_tick, is_reset)) in acc.poly_aftertouch {
                        let candidate = StateValue::U8(pressure);
                        if should_emit(prev, &StateKey::PolyAftertouch(note), candidate, policy) {
                            if let Ok(kind) = ControlEventKind::poly_aftertouch(note, pressure) {
                                if is_reset {
                                    default_resets_emitted += 1;
                                }
                                emissions.push(ChaseEmission {
                                    track_id,
                                    channel,
                                    target_tick,
                                    source_tick: src_tick,
                                    priority: EmissionPriority::Aftertouch,
                                    kind,
                                    is_default_reset: is_reset,
                                });
                                affected_tracks.insert(track_id);
                            }
                        } else {
                            dedup_suppressed_count += 1;
                        }
                    }
                }
            }
        }

        emissions.sort_by_key(ChaseEmission::sort_key);
        let fingerprint = compute_plan_fingerprint(direction, from_tick, target_tick, &emissions);
        let emitted_count = emissions.len();
        let summary_zh = format!(
            "{}（{} → {}）：扫描 {} 条，忽略静音 {} 条，触发复位 {} 次，输出 {} 条，去重抑制 {} 条，默认复位输出 {} 条，涉及轨道 {} 条",
            direction.label_zh(),
            from_tick,
            target_tick,
            scanned_events,
            skipped_muted,
            reset_all_controllers_hits,
            emitted_count,
            dedup_suppressed_count,
            default_resets_emitted,
            affected_tracks.len()
        );

        let report = ChaseReport {
            direction,
            from_tick,
            target_tick,
            scanned_events,
            skipped_muted,
            reset_all_controllers_hits,
            emitted_count,
            dedup_suppressed_count,
            default_resets_emitted,
            affected_tracks,
            summary_zh,
        };

        Ok(ChasePlan {
            direction,
            from_tick,
            target_tick,
            emissions,
            fingerprint,
            report,
        })
    }

    pub fn apply_seek(
        &mut self,
        timeline: &CcTimeline,
        from_tick: u64,
        target_tick: u64,
        loop_wrapped: bool,
        policy: &ChasePolicy,
    ) -> Result<ChasePlan, ChaseError> {
        let plan = self.plan_seek(timeline, from_tick, target_tick, loop_wrapped, policy)?;
        for emission in &plan.emissions {
            let state = self
                .last_state
                .entry((emission.track_id, emission.channel))
                .or_default();
            match &emission.kind {
                ControlEventKind::Cc { cc, value } => {
                    let cc_num = cc.get();
                    let val = value.get();
                    if cc_num == CC_BANK_SELECT_MSB {
                        state.insert(StateKey::BankMsb, StateValue::U8(val));
                    } else if cc_num == CC_BANK_SELECT_LSB {
                        state.insert(StateKey::BankLsb, StateValue::U8(val));
                    } else {
                        state.insert(StateKey::Cc(cc_num), StateValue::U8(val));
                    }
                }
                ControlEventKind::CcPair14Bit {
                    msb_cc,
                    lsb_cc,
                    value,
                } => {
                    state.insert(
                        StateKey::CcPair14Bit(msb_cc.get(), lsb_cc.get()),
                        StateValue::U16(value.get()),
                    );
                }
                ControlEventKind::PitchBend { value } => {
                    state.insert(StateKey::PitchBend, StateValue::I16(*value));
                }
                ControlEventKind::ChannelPressure { pressure } => {
                    state.insert(StateKey::ChannelPressure, StateValue::U8(*pressure));
                }
                ControlEventKind::PolyAftertouch { note, pressure } => {
                    state.insert(StateKey::PolyAftertouch(*note), StateValue::U8(*pressure));
                }
                ControlEventKind::ProgramChange {
                    program,
                    bank_msb,
                    bank_lsb,
                } => {
                    state.insert(
                        StateKey::ProgramChange,
                        StateValue::Program {
                            program: *program,
                            bank_msb: *bank_msb,
                            bank_lsb: *bank_lsb,
                        },
                    );
                }
                ControlEventKind::RpnValue {
                    param_msb,
                    param_lsb,
                    data_msb,
                    data_lsb,
                } => {
                    state.insert(
                        StateKey::Rpn(*param_msb, *param_lsb),
                        StateValue::Param {
                            data_msb: *data_msb,
                            data_lsb: *data_lsb,
                        },
                    );
                }
                ControlEventKind::NrpnValue {
                    param_msb,
                    param_lsb,
                    data_msb,
                    data_lsb,
                } => {
                    state.insert(
                        StateKey::Nrpn(*param_msb, *param_lsb),
                        StateValue::Param {
                            data_msb: *data_msb,
                            data_lsb: *data_lsb,
                        },
                    );
                }
            }
        }
        Ok(plan)
    }
}

fn should_emit(
    prev: Option<&BTreeMap<StateKey, StateValue>>,
    key: &StateKey,
    candidate: StateValue,
    policy: &ChasePolicy,
) -> bool {
    if !policy.dedup_unchanged_outputs {
        return true;
    }
    match prev.and_then(|map| map.get(key)) {
        Some(existing) => *existing != candidate,
        None => true,
    }
}

fn cc_emission_priority(cc: u8) -> EmissionPriority {
    match cc {
        CC_BANK_SELECT_MSB | CC_BANK_SELECT_LSB => EmissionPriority::BankSelect,
        CC_CHANNEL_VOLUME_MSB | CC_BALANCE_MSB | CC_PAN_MSB | CC_EXPRESSION_MSB => {
            EmissionPriority::VolumePanExpression
        }
        CC_SUSTAIN_PEDAL | CC_SOSTENUTO_PEDAL | CC_SOFT_PEDAL | CC_LEGATO_FOOTSWITCH
        | CC_HOLD_2 => EmissionPriority::Pedals,
        _ => EmissionPriority::GeneralCc,
    }
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

fn compute_plan_fingerprint(
    direction: SeekDirection,
    from_tick: u64,
    target_tick: u64,
    emissions: &[ChaseEmission],
) -> u64 {
    let mut h = FNV_OFFSET_BASIS;
    fnv1a_update(&mut h, &[direction as u8]);
    fnv1a_update(&mut h, &from_tick.to_le_bytes());
    fnv1a_update(&mut h, &target_tick.to_le_bytes());
    for ev in emissions {
        fnv1a_update(&mut h, &ev.track_id.get().to_le_bytes());
        fnv1a_update(
            &mut h,
            &[
                ev.channel.get(),
                ev.priority as u8,
                ev.is_default_reset as u8,
            ],
        );
        fnv1a_update(&mut h, &ev.target_tick.to_le_bytes());
        match &ev.kind {
            ControlEventKind::Cc { cc, value } => {
                fnv1a_update(&mut h, &[1, cc.get(), value.get()]);
            }
            ControlEventKind::CcPair14Bit {
                msb_cc,
                lsb_cc,
                value,
            } => {
                fnv1a_update(&mut h, &[2, msb_cc.get(), lsb_cc.get()]);
                fnv1a_update(&mut h, &value.get().to_le_bytes());
            }
            ControlEventKind::PitchBend { value } => {
                fnv1a_update(&mut h, &[3]);
                fnv1a_update(&mut h, &value.to_le_bytes());
            }
            ControlEventKind::ChannelPressure { pressure } => {
                fnv1a_update(&mut h, &[4, *pressure]);
            }
            ControlEventKind::PolyAftertouch { note, pressure } => {
                fnv1a_update(&mut h, &[5, *note, *pressure]);
            }
            ControlEventKind::ProgramChange {
                program,
                bank_msb,
                bank_lsb,
            } => {
                fnv1a_update(
                    &mut h,
                    &[
                        6,
                        *program,
                        match bank_msb {
                            Some(v) => *v,
                            None => 0xff,
                        },
                        match bank_lsb {
                            Some(v) => *v,
                            None => 0xff,
                        },
                    ],
                );
            }
            ControlEventKind::RpnValue {
                param_msb,
                param_lsb,
                data_msb,
                data_lsb,
            } => {
                fnv1a_update(
                    &mut h,
                    &[
                        7,
                        *param_msb,
                        *param_lsb,
                        *data_msb,
                        match data_lsb {
                            Some(v) => *v,
                            None => 0xff,
                        },
                    ],
                );
            }
            ControlEventKind::NrpnValue {
                param_msb,
                param_lsb,
                data_msb,
                data_lsb,
            } => {
                fnv1a_update(
                    &mut h,
                    &[
                        8,
                        *param_msb,
                        *param_lsb,
                        *data_msb,
                        match data_lsb {
                            Some(v) => *v,
                            None => 0xff,
                        },
                    ],
                );
            }
        }
    }
    let _ = CC_CHORUS_SEND;
    h
}

#[cfg(test)]
mod tests;
