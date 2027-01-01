use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_MIDI_DATA_BYTE: u8 = 127;
const MAX_CC14_PAIR_INDEX: u8 = 31;
const CC14_LSB_OFFSET: u8 = 32;
const MAX_RAW_14BIT: u16 = 16383;
const CENTER_RAW_14BIT: u16 = 8192;
const NULL_PARAM_NUMBER: u16 = 16383;
const NULL_PARAM_BYTE: u8 = 127;

const CC_DATA_ENTRY_MSB: u8 = 6;
const CC_DATA_ENTRY_LSB: u8 = 38;
const CC_DATA_INCREMENT: u8 = 96;
const CC_DATA_DECREMENT: u8 = 97;
const CC_NRPN_LSB: u8 = 98;
const CC_NRPN_MSB: u8 = 99;
const CC_RPN_LSB: u8 = 100;
const CC_RPN_MSB: u8 = 101;

const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x100000001b3;

pub fn max_midi_channel() -> u8 {
    MAX_MIDI_CHANNEL
}

pub fn max_midi_data_byte() -> u8 {
    MAX_MIDI_DATA_BYTE
}

pub fn max_cc14_pair_index() -> u8 {
    MAX_CC14_PAIR_INDEX
}

pub fn max_raw_14bit() -> u16 {
    MAX_RAW_14BIT
}

pub fn center_raw_14bit() -> u16 {
    CENTER_RAW_14BIT
}

pub fn null_parameter_number() -> u16 {
    NULL_PARAM_NUMBER
}

pub fn cc_data_entry_msb() -> u8 {
    CC_DATA_ENTRY_MSB
}

pub fn cc_data_entry_lsb() -> u8 {
    CC_DATA_ENTRY_LSB
}

pub fn cc_data_increment() -> u8 {
    CC_DATA_INCREMENT
}

pub fn cc_data_decrement() -> u8 {
    CC_DATA_DECREMENT
}

pub fn cc_nrpn_lsb() -> u8 {
    CC_NRPN_LSB
}

pub fn cc_nrpn_msb() -> u8 {
    CC_NRPN_MSB
}

pub fn cc_rpn_lsb() -> u8 {
    CC_RPN_LSB
}

pub fn cc_rpn_msb() -> u8 {
    CC_RPN_MSB
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MidiCc14ErrorKind {
    InvalidChannel,
    InvalidControllerNumber,
    InvalidDataByte,
    InvalidPairIndex,
    InvalidRaw14Bit,
    InvalidParameterNumber,
    NonFiniteFloat,
    NormalizedOutOfRange,
    InvalidPhysicalRange,
    InvalidStepSize,
    TimestampRegressed,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MidiCc14Error {
    pub kind: MidiCc14ErrorKind,
    pub detail: String,
}

impl MidiCc14Error {
    pub fn new(kind: MidiCc14ErrorKind, detail: String) -> Self {
        Self { kind, detail }
    }

    pub fn message_zh(&self) -> &str {
        &self.detail
    }
}

impl fmt::Display for MidiCc14Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.detail)
    }
}

impl Error for MidiCc14Error {}

pub fn validate_channel(channel: u8) -> Result<u8, MidiCc14Error> {
    if channel > MAX_MIDI_CHANNEL {
        return Err(MidiCc14Error::new(
            MidiCc14ErrorKind::InvalidChannel,
            format!("通道编号超出有效范围（0..=15）：{}", channel),
        ));
    }
    Ok(channel)
}

pub fn validate_controller(controller: u8) -> Result<u8, MidiCc14Error> {
    if controller > MAX_MIDI_DATA_BYTE {
        return Err(MidiCc14Error::new(
            MidiCc14ErrorKind::InvalidControllerNumber,
            format!("控制器编号超出有效范围（0..=127）：{}", controller),
        ));
    }
    Ok(controller)
}

pub fn validate_data_byte(value: u8) -> Result<u8, MidiCc14Error> {
    if value > MAX_MIDI_DATA_BYTE {
        return Err(MidiCc14Error::new(
            MidiCc14ErrorKind::InvalidDataByte,
            format!("七位数据字节超出有效范围（0..=127）：{}", value),
        ));
    }
    Ok(value)
}

pub fn validate_pair_index(pair_index: u8) -> Result<u8, MidiCc14Error> {
    if pair_index > MAX_CC14_PAIR_INDEX {
        return Err(MidiCc14Error::new(
            MidiCc14ErrorKind::InvalidPairIndex,
            format!("十四位控制器配对编号超出有效范围（0..=31）：{}", pair_index),
        ));
    }
    Ok(pair_index)
}

pub fn validate_raw14(raw14: u16) -> Result<u16, MidiCc14Error> {
    if raw14 > MAX_RAW_14BIT {
        return Err(MidiCc14Error::new(
            MidiCc14ErrorKind::InvalidRaw14Bit,
            format!("十四位原始数值超出有效范围（0..=16383）：{}", raw14),
        ));
    }
    Ok(raw14)
}

pub fn validate_parameter_number(param_number: u16) -> Result<u16, MidiCc14Error> {
    if param_number > MAX_RAW_14BIT {
        return Err(MidiCc14Error::new(
            MidiCc14ErrorKind::InvalidParameterNumber,
            format!("参数编号超出有效范围（0..=16383）：{}", param_number),
        ));
    }
    Ok(param_number)
}

pub fn combine_msb_lsb(msb: u8, lsb: u8) -> Result<u16, MidiCc14Error> {
    let valid_msb = validate_data_byte(msb)?;
    let valid_lsb = validate_data_byte(lsb)?;
    Ok(((valid_msb as u16) << 7) | (valid_lsb as u16))
}

pub fn split_raw14_to_msb_lsb(raw14: u16) -> Result<(u8, u8), MidiCc14Error> {
    let valid = validate_raw14(raw14)?;
    let msb = ((valid >> 7) & 0x7F) as u8;
    let lsb = (valid & 0x7F) as u8;
    Ok((msb, lsb))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MsbOnlyFallbackPolicy {
    ZeroLsb,
    FullRangeRepeatMsb,
    HoldLastLsb,
}

impl MsbOnlyFallbackPolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ZeroLsb => "低字节补零",
            Self::FullRangeRepeatMsb => "七位全量程扩展",
            Self::HoldLastLsb => "保持上次低字节",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OrphanLsbPolicy {
    Ignore,
    AssumeZeroMsb,
}

impl OrphanLsbPolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Ignore => "忽略孤立低字节",
            Self::AssumeZeroMsb => "按高字节为零组合",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum IncrementValueMode {
    FixedStep(u16),
    UseDataByteOrOne,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum QuantizeRounding {
    Nearest,
    Floor,
    Ceil,
}

impl QuantizeRounding {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Nearest => "四舍五入",
            Self::Floor => "向下取整",
            Self::Ceil => "向上取整",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BipolarCenterMode {
    SymmetricCenter8192,
    LinearMidpoint,
}

impl BipolarCenterMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::SymmetricCenter8192 => "中心点八一九二精确归零",
            Self::LinearMidpoint => "线性中点对称映射",
        }
    }
}

pub fn expand_7bit_to_14bit(
    msb: u8,
    policy: MsbOnlyFallbackPolicy,
    last_lsb: Option<u8>,
) -> Result<u16, MidiCc14Error> {
    let valid_msb = validate_data_byte(msb)?;
    let lsb = match policy {
        MsbOnlyFallbackPolicy::ZeroLsb => 0,
        MsbOnlyFallbackPolicy::FullRangeRepeatMsb => valid_msb,
        MsbOnlyFallbackPolicy::HoldLastLsb => match last_lsb {
            Some(prev) => validate_data_byte(prev)?,
            None => 0,
        },
    };
    Ok(((valid_msb as u16) << 7) | (lsb as u16))
}

fn apply_rounding(scaled: f64, rounding: QuantizeRounding) -> u16 {
    let rounded = match rounding {
        QuantizeRounding::Nearest => scaled.round(),
        QuantizeRounding::Floor => scaled.floor(),
        QuantizeRounding::Ceil => scaled.ceil(),
    };
    if rounded <= 0.0 {
        0
    } else if rounded >= MAX_RAW_14BIT as f64 {
        MAX_RAW_14BIT
    } else {
        rounded as u16
    }
}

pub fn raw14_to_unipolar(raw14: u16) -> Result<f64, MidiCc14Error> {
    let valid = validate_raw14(raw14)?;
    Ok(valid as f64 / MAX_RAW_14BIT as f64)
}

pub fn unipolar_to_raw14(value: f64, rounding: QuantizeRounding) -> Result<u16, MidiCc14Error> {
    if !value.is_finite() {
        return Err(MidiCc14Error::new(
            MidiCc14ErrorKind::NonFiniteFloat,
            String::from("单极性归一化浮点数必须为有限值"),
        ));
    }
    if !(0.0..=1.0).contains(&value) {
        return Err(MidiCc14Error::new(
            MidiCc14ErrorKind::NormalizedOutOfRange,
            format!("单极性归一化数值超出范围（0.0..=1.0）：{}", value),
        ));
    }
    Ok(apply_rounding(value * MAX_RAW_14BIT as f64, rounding))
}

pub fn raw14_to_bipolar(raw14: u16, mode: BipolarCenterMode) -> Result<f64, MidiCc14Error> {
    let valid = validate_raw14(raw14)?;
    let out = match mode {
        BipolarCenterMode::SymmetricCenter8192 => {
            if valid == CENTER_RAW_14BIT {
                0.0
            } else if valid < CENTER_RAW_14BIT {
                (valid as f64 - CENTER_RAW_14BIT as f64) / CENTER_RAW_14BIT as f64
            } else {
                (valid as f64 - CENTER_RAW_14BIT as f64) / (MAX_RAW_14BIT - CENTER_RAW_14BIT) as f64
            }
        }
        BipolarCenterMode::LinearMidpoint => (valid as f64 / MAX_RAW_14BIT as f64) * 2.0 - 1.0,
    };
    Ok(out)
}

pub fn bipolar_to_raw14(
    value: f64,
    mode: BipolarCenterMode,
    rounding: QuantizeRounding,
) -> Result<u16, MidiCc14Error> {
    if !value.is_finite() {
        return Err(MidiCc14Error::new(
            MidiCc14ErrorKind::NonFiniteFloat,
            String::from("双极性归一化浮点数必须为有限值"),
        ));
    }
    if !(-1.0..=1.0).contains(&value) {
        return Err(MidiCc14Error::new(
            MidiCc14ErrorKind::NormalizedOutOfRange,
            format!("双极性归一化数值超出范围（-1.0..=1.0）：{}", value),
        ));
    }
    let scaled = match mode {
        BipolarCenterMode::SymmetricCenter8192 => {
            if value == 0.0 {
                CENTER_RAW_14BIT as f64
            } else if value < 0.0 {
                CENTER_RAW_14BIT as f64 + value * CENTER_RAW_14BIT as f64
            } else {
                CENTER_RAW_14BIT as f64 + value * (MAX_RAW_14BIT - CENTER_RAW_14BIT) as f64
            }
        }
        BipolarCenterMode::LinearMidpoint => ((value + 1.0) * 0.5) * MAX_RAW_14BIT as f64,
    };
    Ok(apply_rounding(scaled, rounding))
}

pub fn raw14_to_physical_range(raw14: u16, min: f64, max: f64) -> Result<f64, MidiCc14Error> {
    if !min.is_finite() || !max.is_finite() || max <= min {
        return Err(MidiCc14Error::new(
            MidiCc14ErrorKind::InvalidPhysicalRange,
            format!(
                "物理参数范围无效（要求有限值且上限大于下限）：[{}, {}]",
                min, max
            ),
        ));
    }
    let norm = raw14_to_unipolar(raw14)?;
    Ok(min + norm * (max - min))
}

pub fn physical_range_to_raw14(
    value: f64,
    min: f64,
    max: f64,
    rounding: QuantizeRounding,
) -> Result<u16, MidiCc14Error> {
    if !value.is_finite() {
        return Err(MidiCc14Error::new(
            MidiCc14ErrorKind::NonFiniteFloat,
            String::from("物理参数输入必须为有限浮点数"),
        ));
    }
    if !min.is_finite() || !max.is_finite() || max <= min {
        return Err(MidiCc14Error::new(
            MidiCc14ErrorKind::InvalidPhysicalRange,
            format!(
                "物理参数范围无效（要求有限值且上限大于下限）：[{}, {}]",
                min, max
            ),
        ));
    }
    if value < min || value > max {
        return Err(MidiCc14Error::new(
            MidiCc14ErrorKind::NormalizedOutOfRange,
            format!("物理参数值超出指定区间 [{}, {}]：{}", min, max, value),
        ));
    }
    let norm = (value - min) / (max - min);
    unipolar_to_raw14(norm, rounding)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ParameterKind {
    Rpn,
    Nrpn,
}

impl ParameterKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Rpn => "已注册参数（RPN）",
            Self::Nrpn => "非注册参数（NRPN）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StandardRpn {
    PitchBendSensitivity,
    ChannelFineTuning,
    ChannelCoarseTuning,
    TuningProgramChange,
    TuningBankSelect,
    ModulationDepthRange,
    NullReset,
    Other(u16),
}

impl StandardRpn {
    pub fn from_number(param_number: u16) -> Result<Self, MidiCc14Error> {
        let valid = validate_parameter_number(param_number)?;
        let kind = match valid {
            0 => Self::PitchBendSensitivity,
            1 => Self::ChannelFineTuning,
            2 => Self::ChannelCoarseTuning,
            3 => Self::TuningProgramChange,
            4 => Self::TuningBankSelect,
            5 => Self::ModulationDepthRange,
            NULL_PARAM_NUMBER => Self::NullReset,
            other => Self::Other(other),
        };
        Ok(kind)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::PitchBendSensitivity => "弯音灵敏度",
            Self::ChannelFineTuning => "通道微调",
            Self::ChannelCoarseTuning => "通道粗调",
            Self::TuningProgramChange => "调音程序切换",
            Self::TuningBankSelect => "调音库选择",
            Self::ModulationDepthRange => "调制深度范围",
            Self::NullReset => "空参数复位",
            Self::Other(_) => "其他已注册参数",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiCcMessage {
    pub channel: u8,
    pub controller: u8,
    pub value: u8,
    pub timestamp_us: u64,
}

impl MidiCcMessage {
    pub fn new(
        channel: u8,
        controller: u8,
        value: u8,
        timestamp_us: u64,
    ) -> Result<Self, MidiCc14Error> {
        let valid_channel = validate_channel(channel)?;
        let valid_controller = validate_controller(controller)?;
        let valid_value = validate_data_byte(value)?;
        Ok(Self {
            channel: valid_channel,
            controller: valid_controller,
            value: valid_value,
            timestamp_us,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParserConfig {
    pub cc14_pair_window_us: u64,
    pub cc14_msb_only_policy: MsbOnlyFallbackPolicy,
    pub cc14_orphan_lsb_policy: OrphanLsbPolicy,
    pub cc14_min_delta_raw14: u16,
    pub cc14_value_debounce_us: u64,
    pub data_entry_pair_window_us: u64,
    pub data_entry_msb_only_policy: MsbOnlyFallbackPolicy,
    pub increment_mode: IncrementValueMode,
    pub enforce_monotonic_timestamps: bool,
}

impl Default for ParserConfig {
    fn default() -> Self {
        Self {
            cc14_pair_window_us: 2_000,
            cc14_msb_only_policy: MsbOnlyFallbackPolicy::FullRangeRepeatMsb,
            cc14_orphan_lsb_policy: OrphanLsbPolicy::Ignore,
            cc14_min_delta_raw14: 0,
            cc14_value_debounce_us: 0,
            data_entry_pair_window_us: 2_000,
            data_entry_msb_only_policy: MsbOnlyFallbackPolicy::ZeroLsb,
            increment_mode: IncrementValueMode::FixedStep(1),
            enforce_monotonic_timestamps: true,
        }
    }
}

impl ParserConfig {
    pub fn validate(&self) -> Result<(), MidiCc14Error> {
        if self.cc14_min_delta_raw14 > MAX_RAW_14BIT {
            return Err(MidiCc14Error::new(
                MidiCc14ErrorKind::InvalidRaw14Bit,
                format!(
                    "防抖最小变化阈值超出十四位有效范围（0..=16383）：{}",
                    self.cc14_min_delta_raw14
                ),
            ));
        }
        if let IncrementValueMode::FixedStep(step) = self.increment_mode
            && (step == 0 || step > MAX_RAW_14BIT)
        {
            return Err(MidiCc14Error::new(
                MidiCc14ErrorKind::InvalidStepSize,
                format!("参数增减固定步长必须位于 1..=16383：{}", step),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum UpdateSource {
    PairedMsbLsb,
    MsbOnlyTimeout,
    MsbOnlyImmediate,
    LsbFineAdjust,
    DataIncrement,
    DataDecrement,
}

impl UpdateSource {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::PairedMsbLsb => "高低字节配对",
            Self::MsbOnlyTimeout => "仅高字节超时回退",
            Self::MsbOnlyImmediate => "仅高字节即时提交",
            Self::LsbFineAdjust => "低字节微调更新",
            Self::DataIncrement => "数据递增",
            Self::DataDecrement => "数据递减",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ParsedMidiEvent {
    ControlChange14 {
        channel: u8,
        pair_index: u8,
        raw14: u16,
        normalized: f64,
        source: UpdateSource,
        timestamp_us: u64,
    },
    ParameterValue {
        channel: u8,
        kind: ParameterKind,
        param_number: u16,
        raw14: u16,
        normalized: f64,
        source: UpdateSource,
        timestamp_us: u64,
    },
    ParameterSelected {
        channel: u8,
        kind: ParameterKind,
        param_number: u16,
        timestamp_us: u64,
    },
    ParameterNullReset {
        channel: u8,
        kind: ParameterKind,
        timestamp_us: u64,
    },
    PassThroughCc {
        channel: u8,
        controller: u8,
        value: u8,
        timestamp_us: u64,
    },
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ParserTelemetry {
    pub total_messages: u64,
    pub cc14_paired_commits: u64,
    pub cc14_msb_only_commits: u64,
    pub cc14_lsb_fine_commits: u64,
    pub cc14_orphan_lsb_ignored: u64,
    pub cc14_debounce_suppressed: u64,
    pub rpn_value_commits: u64,
    pub nrpn_value_commits: u64,
    pub data_increment_commits: u64,
    pub data_decrement_commits: u64,
    pub null_resets: u64,
    pub unselected_data_ignored: u64,
    pub passthrough_cc_count: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PendingMsb {
    msb: u8,
    timestamp_us: u64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Cc14PairState {
    last_msb: Option<u8>,
    last_lsb: Option<u8>,
    last_committed_raw14: Option<u16>,
    last_committed_us: Option<u64>,
    pending_msb: Option<PendingMsb>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct ChannelParamSelection {
    kind: Option<ParameterKind>,
    msb: Option<u8>,
    lsb: Option<u8>,
    active_param: Option<(ParameterKind, u16)>,
    pending_data_msb: Option<PendingMsb>,
}

#[derive(Debug, Clone)]
pub struct MidiCc14NrpnParser {
    config: ParserConfig,
    last_timestamp_us: Option<u64>,
    cc14_pairs: BTreeMap<(u8, u8), Cc14PairState>,
    selections: BTreeMap<u8, ChannelParamSelection>,
    param_values: BTreeMap<(u8, ParameterKind, u16), u16>,
    telemetry: ParserTelemetry,
}

impl MidiCc14NrpnParser {
    pub fn new(config: ParserConfig) -> Result<Self, MidiCc14Error> {
        config.validate()?;
        Ok(Self {
            config,
            last_timestamp_us: None,
            cc14_pairs: BTreeMap::new(),
            selections: BTreeMap::new(),
            param_values: BTreeMap::new(),
            telemetry: ParserTelemetry::default(),
        })
    }

    pub fn config(&self) -> ParserConfig {
        self.config
    }

    pub fn telemetry(&self) -> ParserTelemetry {
        self.telemetry
    }

    pub fn reset(&mut self) {
        self.last_timestamp_us = None;
        self.cc14_pairs.clear();
        self.selections.clear();
        self.param_values.clear();
        self.telemetry = ParserTelemetry::default();
    }

    pub fn active_parameter(
        &self,
        channel: u8,
    ) -> Result<Option<(ParameterKind, u16)>, MidiCc14Error> {
        let valid_channel = validate_channel(channel)?;
        Ok(self
            .selections
            .get(&valid_channel)
            .and_then(|sel| sel.active_param))
    }

    pub fn last_cc14_value(
        &self,
        channel: u8,
        pair_index: u8,
    ) -> Result<Option<u16>, MidiCc14Error> {
        let valid_channel = validate_channel(channel)?;
        let valid_pair = validate_pair_index(pair_index)?;
        Ok(self
            .cc14_pairs
            .get(&(valid_channel, valid_pair))
            .and_then(|st| st.last_committed_raw14))
    }

    pub fn last_parameter_value(
        &self,
        channel: u8,
        kind: ParameterKind,
        param_number: u16,
    ) -> Result<Option<u16>, MidiCc14Error> {
        let valid_channel = validate_channel(channel)?;
        let valid_param = validate_parameter_number(param_number)?;
        Ok(self
            .param_values
            .get(&(valid_channel, kind, valid_param))
            .copied())
    }

    pub fn process_cc(
        &mut self,
        msg: MidiCcMessage,
    ) -> Result<Vec<ParsedMidiEvent>, MidiCc14Error> {
        let valid_channel = validate_channel(msg.channel)?;
        let valid_controller = validate_controller(msg.controller)?;
        let valid_value = validate_data_byte(msg.value)?;

        if self.config.enforce_monotonic_timestamps
            && let Some(prev_ts) = self.last_timestamp_us
            && msg.timestamp_us < prev_ts
        {
            return Err(MidiCc14Error::new(
                MidiCc14ErrorKind::TimestampRegressed,
                format!(
                    "消息时间戳出现倒退（上次 {} 微秒，当前 {} 微秒）",
                    prev_ts, msg.timestamp_us
                ),
            ));
        }
        self.last_timestamp_us = Some(msg.timestamp_us);
        self.telemetry.total_messages += 1;

        let mut events = self.flush_expired_internal(msg.timestamp_us);

        match valid_controller {
            CC_RPN_MSB => {
                self.handle_param_select_msb(
                    valid_channel,
                    ParameterKind::Rpn,
                    valid_value,
                    msg.timestamp_us,
                    &mut events,
                );
            }
            CC_RPN_LSB => {
                self.handle_param_select_lsb(
                    valid_channel,
                    ParameterKind::Rpn,
                    valid_value,
                    msg.timestamp_us,
                    &mut events,
                );
            }
            CC_NRPN_MSB => {
                self.handle_param_select_msb(
                    valid_channel,
                    ParameterKind::Nrpn,
                    valid_value,
                    msg.timestamp_us,
                    &mut events,
                );
            }
            CC_NRPN_LSB => {
                self.handle_param_select_lsb(
                    valid_channel,
                    ParameterKind::Nrpn,
                    valid_value,
                    msg.timestamp_us,
                    &mut events,
                );
            }
            CC_DATA_ENTRY_MSB => {
                self.handle_data_entry_msb(
                    valid_channel,
                    valid_value,
                    msg.timestamp_us,
                    &mut events,
                );
            }
            CC_DATA_ENTRY_LSB => {
                self.handle_data_entry_lsb(
                    valid_channel,
                    valid_value,
                    msg.timestamp_us,
                    &mut events,
                );
            }
            CC_DATA_INCREMENT => {
                self.handle_data_step(
                    valid_channel,
                    true,
                    valid_value,
                    msg.timestamp_us,
                    &mut events,
                );
            }
            CC_DATA_DECREMENT => {
                self.handle_data_step(
                    valid_channel,
                    false,
                    valid_value,
                    msg.timestamp_us,
                    &mut events,
                );
            }
            cc if cc <= MAX_CC14_PAIR_INDEX => {
                self.handle_cc14_msb(
                    valid_channel,
                    cc,
                    valid_value,
                    msg.timestamp_us,
                    &mut events,
                );
            }
            cc if (CC14_LSB_OFFSET..=(CC14_LSB_OFFSET + MAX_CC14_PAIR_INDEX)).contains(&cc) => {
                let pair_index = cc - CC14_LSB_OFFSET;
                self.handle_cc14_lsb(
                    valid_channel,
                    pair_index,
                    valid_value,
                    msg.timestamp_us,
                    &mut events,
                );
            }
            _ => {
                self.telemetry.passthrough_cc_count += 1;
                events.push(ParsedMidiEvent::PassThroughCc {
                    channel: valid_channel,
                    controller: valid_controller,
                    value: valid_value,
                    timestamp_us: msg.timestamp_us,
                });
            }
        }

        Ok(events)
    }

    pub fn flush_expired(&mut self, now_us: u64) -> Result<Vec<ParsedMidiEvent>, MidiCc14Error> {
        if self.config.enforce_monotonic_timestamps
            && let Some(prev_ts) = self.last_timestamp_us
            && now_us < prev_ts
        {
            return Err(MidiCc14Error::new(
                MidiCc14ErrorKind::TimestampRegressed,
                format!(
                    "刷新时间戳出现倒退（上次 {} 微秒，当前 {} 微秒）",
                    prev_ts, now_us
                ),
            ));
        }
        self.last_timestamp_us = Some(now_us);
        Ok(self.flush_expired_internal(now_us))
    }

    pub fn flush_all_pending(&mut self, now_us: u64) -> Vec<ParsedMidiEvent> {
        let mut events = Vec::new();
        let cc_keys: Vec<(u8, u8)> = self.cc14_pairs.keys().copied().collect();
        for (channel, pair_index) in cc_keys {
            if let Some(state) = self.cc14_pairs.get_mut(&(channel, pair_index))
                && let Some(pending) = state.pending_msb.take()
            {
                let raw14 = expand_msb_internal(
                    pending.msb,
                    self.config.cc14_msb_only_policy,
                    state.last_lsb,
                );
                if let Some(evt) = self.try_commit_cc14(
                    channel,
                    pair_index,
                    raw14,
                    UpdateSource::MsbOnlyTimeout,
                    now_us,
                ) {
                    events.push(evt);
                }
            }
        }

        let sel_channels: Vec<u8> = self.selections.keys().copied().collect();
        for channel in sel_channels {
            if let Some(sel) = self.selections.get_mut(&channel)
                && let Some(pending) = sel.pending_data_msb.take()
                && let Some((kind, param_number)) = sel.active_param
            {
                let prev_lsb = self
                    .param_values
                    .get(&(channel, kind, param_number))
                    .map(|v| (*v & 0x7F) as u8);
                let raw14 = expand_msb_internal(
                    pending.msb,
                    self.config.data_entry_msb_only_policy,
                    prev_lsb,
                );
                let evt = self.commit_parameter_value(
                    channel,
                    kind,
                    param_number,
                    raw14,
                    UpdateSource::MsbOnlyTimeout,
                    now_us,
                );
                events.push(evt);
            }
        }

        events
    }

    pub fn state_digest_fnv1a64(&self) -> u64 {
        let mut hash = FNV1A_OFFSET_BASIS;
        for (&(channel, pair_index), state) in &self.cc14_pairs {
            hash = fnv1a_byte(hash, 0x01);
            hash = fnv1a_byte(hash, channel);
            hash = fnv1a_byte(hash, pair_index);
            hash = fnv1a_opt_u16(hash, state.last_committed_raw14);
        }
        for (&channel, sel) in &self.selections {
            hash = fnv1a_byte(hash, 0x02);
            hash = fnv1a_byte(hash, channel);
            match sel.active_param {
                Some((kind, param_number)) => {
                    hash = fnv1a_byte(hash, kind_tag(kind));
                    hash = fnv1a_u16(hash, param_number);
                }
                None => {
                    hash = fnv1a_byte(hash, 0x00);
                }
            }
        }
        for (&(channel, kind, param_number), &raw14) in &self.param_values {
            hash = fnv1a_byte(hash, 0x03);
            hash = fnv1a_byte(hash, channel);
            hash = fnv1a_byte(hash, kind_tag(kind));
            hash = fnv1a_u16(hash, param_number);
            hash = fnv1a_u16(hash, raw14);
        }
        hash = fnv1a_u64(hash, self.telemetry.total_messages);
        hash = fnv1a_u64(hash, self.telemetry.cc14_paired_commits);
        hash = fnv1a_u64(hash, self.telemetry.cc14_msb_only_commits);
        hash = fnv1a_u64(hash, self.telemetry.rpn_value_commits);
        hash = fnv1a_u64(hash, self.telemetry.nrpn_value_commits);
        hash = fnv1a_u64(hash, self.telemetry.null_resets);
        hash
    }

    fn flush_expired_internal(&mut self, now_us: u64) -> Vec<ParsedMidiEvent> {
        let mut events = Vec::new();
        let cc_window = self.config.cc14_pair_window_us;
        let cc_keys: Vec<(u8, u8)> = self.cc14_pairs.keys().copied().collect();
        for (channel, pair_index) in cc_keys {
            let expired = self
                .cc14_pairs
                .get(&(channel, pair_index))
                .and_then(|st| st.pending_msb)
                .filter(|p| now_us.saturating_sub(p.timestamp_us) >= cc_window);
            if let Some(pending) = expired {
                let last_lsb = if let Some(st) = self.cc14_pairs.get_mut(&(channel, pair_index)) {
                    st.pending_msb = None;
                    st.last_lsb
                } else {
                    None
                };
                let raw14 =
                    expand_msb_internal(pending.msb, self.config.cc14_msb_only_policy, last_lsb);
                let commit_ts = pending.timestamp_us.saturating_add(cc_window);
                if let Some(evt) = self.try_commit_cc14(
                    channel,
                    pair_index,
                    raw14,
                    UpdateSource::MsbOnlyTimeout,
                    commit_ts,
                ) {
                    events.push(evt);
                }
            }
        }

        let de_window = self.config.data_entry_pair_window_us;
        let sel_channels: Vec<u8> = self.selections.keys().copied().collect();
        for channel in sel_channels {
            let expired = self
                .selections
                .get(&channel)
                .and_then(|sel| sel.pending_data_msb.map(|p| (p, sel.active_param)))
                .filter(|(p, _)| now_us.saturating_sub(p.timestamp_us) >= de_window);
            if let Some((pending, active)) = expired {
                if let Some(sel) = self.selections.get_mut(&channel) {
                    sel.pending_data_msb = None;
                }
                if let Some((kind, param_number)) = active {
                    let prev_lsb = self
                        .param_values
                        .get(&(channel, kind, param_number))
                        .map(|v| (*v & 0x7F) as u8);
                    let raw14 = expand_msb_internal(
                        pending.msb,
                        self.config.data_entry_msb_only_policy,
                        prev_lsb,
                    );
                    let commit_ts = pending.timestamp_us.saturating_add(de_window);
                    let evt = self.commit_parameter_value(
                        channel,
                        kind,
                        param_number,
                        raw14,
                        UpdateSource::MsbOnlyTimeout,
                        commit_ts,
                    );
                    events.push(evt);
                }
            }
        }

        events
    }

    fn handle_cc14_msb(
        &mut self,
        channel: u8,
        pair_index: u8,
        msb: u8,
        timestamp_us: u64,
        events: &mut Vec<ParsedMidiEvent>,
    ) {
        let prev_pending = self
            .cc14_pairs
            .get_mut(&(channel, pair_index))
            .and_then(|st| st.pending_msb.take().map(|p| (p, st.last_lsb)));

        if let Some((pending, last_lsb)) = prev_pending {
            let raw14 =
                expand_msb_internal(pending.msb, self.config.cc14_msb_only_policy, last_lsb);
            if let Some(evt) = self.try_commit_cc14(
                channel,
                pair_index,
                raw14,
                UpdateSource::MsbOnlyTimeout,
                timestamp_us,
            ) {
                events.push(evt);
            }
        }

        let state = self.cc14_pairs.entry((channel, pair_index)).or_default();
        state.last_msb = Some(msb);

        if self.config.cc14_pair_window_us == 0 {
            let raw14 = expand_msb_internal(msb, self.config.cc14_msb_only_policy, state.last_lsb);
            if let Some(evt) = self.try_commit_cc14(
                channel,
                pair_index,
                raw14,
                UpdateSource::MsbOnlyImmediate,
                timestamp_us,
            ) {
                events.push(evt);
            }
        } else {
            state.pending_msb = Some(PendingMsb { msb, timestamp_us });
        }
    }

    fn handle_cc14_lsb(
        &mut self,
        channel: u8,
        pair_index: u8,
        lsb: u8,
        timestamp_us: u64,
        events: &mut Vec<ParsedMidiEvent>,
    ) {
        let state = self.cc14_pairs.entry((channel, pair_index)).or_default();
        state.last_lsb = Some(lsb);

        if let Some(pending) = state.pending_msb.take() {
            let raw14 = ((pending.msb as u16) << 7) | (lsb as u16);
            if let Some(evt) = self.try_commit_cc14(
                channel,
                pair_index,
                raw14,
                UpdateSource::PairedMsbLsb,
                timestamp_us,
            ) {
                events.push(evt);
            }
            return;
        }

        if let Some(last_msb) = state.last_msb {
            let raw14 = ((last_msb as u16) << 7) | (lsb as u16);
            if let Some(evt) = self.try_commit_cc14(
                channel,
                pair_index,
                raw14,
                UpdateSource::LsbFineAdjust,
                timestamp_us,
            ) {
                events.push(evt);
            }
            return;
        }

        match self.config.cc14_orphan_lsb_policy {
            OrphanLsbPolicy::Ignore => {
                self.telemetry.cc14_orphan_lsb_ignored += 1;
            }
            OrphanLsbPolicy::AssumeZeroMsb => {
                let raw14 = lsb as u16;
                if let Some(evt) = self.try_commit_cc14(
                    channel,
                    pair_index,
                    raw14,
                    UpdateSource::LsbFineAdjust,
                    timestamp_us,
                ) {
                    events.push(evt);
                }
            }
        }
    }

    fn try_commit_cc14(
        &mut self,
        channel: u8,
        pair_index: u8,
        raw14: u16,
        source: UpdateSource,
        timestamp_us: u64,
    ) -> Option<ParsedMidiEvent> {
        let state = self.cc14_pairs.entry((channel, pair_index)).or_default();
        let is_endpoint = raw14 == 0 || raw14 == MAX_RAW_14BIT;

        if !is_endpoint
            && let (Some(prev_val), Some(prev_ts)) =
                (state.last_committed_raw14, state.last_committed_us)
        {
            let delta = raw14.abs_diff(prev_val);
            let within_time = self.config.cc14_value_debounce_us == 0
                || timestamp_us.saturating_sub(prev_ts) < self.config.cc14_value_debounce_us;
            if self.config.cc14_min_delta_raw14 > 0
                && delta < self.config.cc14_min_delta_raw14
                && within_time
            {
                self.telemetry.cc14_debounce_suppressed += 1;
                return None;
            }
        }

        state.last_committed_raw14 = Some(raw14);
        state.last_committed_us = Some(timestamp_us);

        match source {
            UpdateSource::PairedMsbLsb => self.telemetry.cc14_paired_commits += 1,
            UpdateSource::MsbOnlyTimeout | UpdateSource::MsbOnlyImmediate => {
                self.telemetry.cc14_msb_only_commits += 1;
            }
            UpdateSource::LsbFineAdjust => self.telemetry.cc14_lsb_fine_commits += 1,
            UpdateSource::DataIncrement | UpdateSource::DataDecrement => {}
        }

        Some(ParsedMidiEvent::ControlChange14 {
            channel,
            pair_index,
            raw14,
            normalized: raw14 as f64 / MAX_RAW_14BIT as f64,
            source,
            timestamp_us,
        })
    }

    fn handle_param_select_msb(
        &mut self,
        channel: u8,
        kind: ParameterKind,
        msb: u8,
        timestamp_us: u64,
        events: &mut Vec<ParsedMidiEvent>,
    ) {
        self.flush_channel_pending_data_entry(channel, timestamp_us, events);
        let sel = self.selections.entry(channel).or_default();
        if sel.kind != Some(kind) {
            sel.kind = Some(kind);
            sel.msb = Some(msb);
            sel.lsb = None;
            sel.active_param = None;
        } else {
            sel.msb = Some(msb);
        }
        self.finalize_selection_if_complete(channel, kind, timestamp_us, events);
    }

    fn handle_param_select_lsb(
        &mut self,
        channel: u8,
        kind: ParameterKind,
        lsb: u8,
        timestamp_us: u64,
        events: &mut Vec<ParsedMidiEvent>,
    ) {
        self.flush_channel_pending_data_entry(channel, timestamp_us, events);
        let sel = self.selections.entry(channel).or_default();
        if sel.kind != Some(kind) {
            sel.kind = Some(kind);
            sel.msb = None;
            sel.lsb = Some(lsb);
            sel.active_param = None;
        } else {
            sel.lsb = Some(lsb);
        }
        self.finalize_selection_if_complete(channel, kind, timestamp_us, events);
    }

    fn finalize_selection_if_complete(
        &mut self,
        channel: u8,
        kind: ParameterKind,
        timestamp_us: u64,
        events: &mut Vec<ParsedMidiEvent>,
    ) {
        let pair = self
            .selections
            .get(&channel)
            .and_then(|sel| sel.msb.zip(sel.lsb));
        let Some((msb, lsb)) = pair else {
            return;
        };

        if msb == NULL_PARAM_BYTE && lsb == NULL_PARAM_BYTE {
            if let Some(sel) = self.selections.get_mut(&channel) {
                sel.kind = None;
                sel.msb = None;
                sel.lsb = None;
                sel.active_param = None;
                sel.pending_data_msb = None;
            }
            self.telemetry.null_resets += 1;
            events.push(ParsedMidiEvent::ParameterNullReset {
                channel,
                kind,
                timestamp_us,
            });
            return;
        }

        let param_number = ((msb as u16) << 7) | (lsb as u16);
        if let Some(sel) = self.selections.get_mut(&channel) {
            sel.active_param = Some((kind, param_number));
        }
        events.push(ParsedMidiEvent::ParameterSelected {
            channel,
            kind,
            param_number,
            timestamp_us,
        });
    }

    fn flush_channel_pending_data_entry(
        &mut self,
        channel: u8,
        timestamp_us: u64,
        events: &mut Vec<ParsedMidiEvent>,
    ) {
        let pending_info = self
            .selections
            .get_mut(&channel)
            .and_then(|sel| sel.pending_data_msb.take().map(|p| (p, sel.active_param)));

        if let Some((pending, Some((kind, param_number)))) = pending_info {
            let prev_lsb = self
                .param_values
                .get(&(channel, kind, param_number))
                .map(|v| (*v & 0x7F) as u8);
            let raw14 = expand_msb_internal(
                pending.msb,
                self.config.data_entry_msb_only_policy,
                prev_lsb,
            );
            let evt = self.commit_parameter_value(
                channel,
                kind,
                param_number,
                raw14,
                UpdateSource::MsbOnlyTimeout,
                timestamp_us,
            );
            events.push(evt);
        }
    }

    fn handle_data_entry_msb(
        &mut self,
        channel: u8,
        msb: u8,
        timestamp_us: u64,
        events: &mut Vec<ParsedMidiEvent>,
    ) {
        let active = self
            .selections
            .get(&channel)
            .and_then(|sel| sel.active_param);
        let Some((kind, param_number)) = active else {
            self.telemetry.unselected_data_ignored += 1;
            return;
        };

        self.flush_channel_pending_data_entry(channel, timestamp_us, events);

        if self.config.data_entry_pair_window_us == 0 {
            let prev_lsb = self
                .param_values
                .get(&(channel, kind, param_number))
                .map(|v| (*v & 0x7F) as u8);
            let raw14 = expand_msb_internal(msb, self.config.data_entry_msb_only_policy, prev_lsb);
            let evt = self.commit_parameter_value(
                channel,
                kind,
                param_number,
                raw14,
                UpdateSource::MsbOnlyImmediate,
                timestamp_us,
            );
            events.push(evt);
        } else if let Some(sel) = self.selections.get_mut(&channel) {
            sel.pending_data_msb = Some(PendingMsb { msb, timestamp_us });
        }
    }

    fn handle_data_entry_lsb(
        &mut self,
        channel: u8,
        lsb: u8,
        timestamp_us: u64,
        events: &mut Vec<ParsedMidiEvent>,
    ) {
        let active = self
            .selections
            .get(&channel)
            .and_then(|sel| sel.active_param);
        let Some((kind, param_number)) = active else {
            self.telemetry.unselected_data_ignored += 1;
            return;
        };

        let pending_msb = self
            .selections
            .get_mut(&channel)
            .and_then(|sel| sel.pending_data_msb.take());

        let (raw14, source) = match pending_msb {
            Some(pending) => (
                ((pending.msb as u16) << 7) | (lsb as u16),
                UpdateSource::PairedMsbLsb,
            ),
            None => {
                let prev_msb = self
                    .param_values
                    .get(&(channel, kind, param_number))
                    .map(|v| ((*v >> 7) & 0x7F) as u8)
                    .unwrap_or(0);
                (
                    ((prev_msb as u16) << 7) | (lsb as u16),
                    UpdateSource::LsbFineAdjust,
                )
            }
        };

        let evt =
            self.commit_parameter_value(channel, kind, param_number, raw14, source, timestamp_us);
        events.push(evt);
    }

    fn handle_data_step(
        &mut self,
        channel: u8,
        is_increment: bool,
        data_byte: u8,
        timestamp_us: u64,
        events: &mut Vec<ParsedMidiEvent>,
    ) {
        let active = self
            .selections
            .get(&channel)
            .and_then(|sel| sel.active_param);
        let Some((kind, param_number)) = active else {
            self.telemetry.unselected_data_ignored += 1;
            return;
        };

        self.flush_channel_pending_data_entry(channel, timestamp_us, events);

        let step = match self.config.increment_mode {
            IncrementValueMode::FixedStep(s) => s,
            IncrementValueMode::UseDataByteOrOne => {
                if data_byte == 0 {
                    1
                } else {
                    data_byte as u16
                }
            }
        };

        let current = self
            .param_values
            .get(&(channel, kind, param_number))
            .copied()
            .unwrap_or(0);

        let (next_val, source) = if is_increment {
            self.telemetry.data_increment_commits += 1;
            (
                current.saturating_add(step).min(MAX_RAW_14BIT),
                UpdateSource::DataIncrement,
            )
        } else {
            self.telemetry.data_decrement_commits += 1;
            (current.saturating_sub(step), UpdateSource::DataDecrement)
        };

        let evt = self.commit_parameter_value(
            channel,
            kind,
            param_number,
            next_val,
            source,
            timestamp_us,
        );
        events.push(evt);
    }

    fn commit_parameter_value(
        &mut self,
        channel: u8,
        kind: ParameterKind,
        param_number: u16,
        raw14: u16,
        source: UpdateSource,
        timestamp_us: u64,
    ) -> ParsedMidiEvent {
        self.param_values
            .insert((channel, kind, param_number), raw14);
        match kind {
            ParameterKind::Rpn => self.telemetry.rpn_value_commits += 1,
            ParameterKind::Nrpn => self.telemetry.nrpn_value_commits += 1,
        }
        ParsedMidiEvent::ParameterValue {
            channel,
            kind,
            param_number,
            raw14,
            normalized: raw14 as f64 / MAX_RAW_14BIT as f64,
            source,
            timestamp_us,
        }
    }
}

pub fn encode_cc14_pair(
    channel: u8,
    pair_index: u8,
    raw14: u16,
    timestamp_us: u64,
) -> Result<[MidiCcMessage; 2], MidiCc14Error> {
    let valid_channel = validate_channel(channel)?;
    let valid_pair = validate_pair_index(pair_index)?;
    let (msb, lsb) = split_raw14_to_msb_lsb(raw14)?;
    Ok([
        MidiCcMessage {
            channel: valid_channel,
            controller: valid_pair,
            value: msb,
            timestamp_us,
        },
        MidiCcMessage {
            channel: valid_channel,
            controller: valid_pair + CC14_LSB_OFFSET,
            value: lsb,
            timestamp_us,
        },
    ])
}

pub fn encode_parameter_write(
    channel: u8,
    kind: ParameterKind,
    param_number: u16,
    raw14: u16,
    append_null_reset: bool,
    timestamp_us: u64,
) -> Result<Vec<MidiCcMessage>, MidiCc14Error> {
    let valid_channel = validate_channel(channel)?;
    let valid_param = validate_parameter_number(param_number)?;
    if valid_param == NULL_PARAM_NUMBER {
        return Err(MidiCc14Error::new(
            MidiCc14ErrorKind::InvalidParameterNumber,
            String::from("参数编号 16383（127/127）保留用于空参数复位，不能作为常规写入目标"),
        ));
    }
    let (p_msb, p_lsb) = split_raw14_to_msb_lsb(valid_param)?;
    let (v_msb, v_lsb) = split_raw14_to_msb_lsb(raw14)?;
    let (cc_msb, cc_lsb) = match kind {
        ParameterKind::Rpn => (CC_RPN_MSB, CC_RPN_LSB),
        ParameterKind::Nrpn => (CC_NRPN_MSB, CC_NRPN_LSB),
    };

    let mut out = Vec::with_capacity(if append_null_reset { 6 } else { 4 });
    out.push(MidiCcMessage {
        channel: valid_channel,
        controller: cc_msb,
        value: p_msb,
        timestamp_us,
    });
    out.push(MidiCcMessage {
        channel: valid_channel,
        controller: cc_lsb,
        value: p_lsb,
        timestamp_us,
    });
    out.push(MidiCcMessage {
        channel: valid_channel,
        controller: CC_DATA_ENTRY_MSB,
        value: v_msb,
        timestamp_us,
    });
    out.push(MidiCcMessage {
        channel: valid_channel,
        controller: CC_DATA_ENTRY_LSB,
        value: v_lsb,
        timestamp_us,
    });
    if append_null_reset {
        out.push(MidiCcMessage {
            channel: valid_channel,
            controller: cc_msb,
            value: NULL_PARAM_BYTE,
            timestamp_us,
        });
        out.push(MidiCcMessage {
            channel: valid_channel,
            controller: cc_lsb,
            value: NULL_PARAM_BYTE,
            timestamp_us,
        });
    }
    Ok(out)
}

pub fn encode_parameter_null_reset(
    channel: u8,
    kind: ParameterKind,
    timestamp_us: u64,
) -> Result<[MidiCcMessage; 2], MidiCc14Error> {
    let valid_channel = validate_channel(channel)?;
    let (cc_msb, cc_lsb) = match kind {
        ParameterKind::Rpn => (CC_RPN_MSB, CC_RPN_LSB),
        ParameterKind::Nrpn => (CC_NRPN_MSB, CC_NRPN_LSB),
    };
    Ok([
        MidiCcMessage {
            channel: valid_channel,
            controller: cc_msb,
            value: NULL_PARAM_BYTE,
            timestamp_us,
        },
        MidiCcMessage {
            channel: valid_channel,
            controller: cc_lsb,
            value: NULL_PARAM_BYTE,
            timestamp_us,
        },
    ])
}

fn expand_msb_internal(msb: u8, policy: MsbOnlyFallbackPolicy, last_lsb: Option<u8>) -> u16 {
    let lsb = match policy {
        MsbOnlyFallbackPolicy::ZeroLsb => 0,
        MsbOnlyFallbackPolicy::FullRangeRepeatMsb => msb,
        MsbOnlyFallbackPolicy::HoldLastLsb => last_lsb.unwrap_or(0),
    };
    ((msb as u16) << 7) | (lsb as u16)
}

fn kind_tag(kind: ParameterKind) -> u8 {
    match kind {
        ParameterKind::Rpn => 0x11,
        ParameterKind::Nrpn => 0x22,
    }
}

fn fnv1a_byte(hash: u64, byte: u8) -> u64 {
    (hash ^ (byte as u64)).wrapping_mul(FNV1A_PRIME)
}

fn fnv1a_u16(hash: u64, val: u16) -> u64 {
    let bytes = val.to_le_bytes();
    fnv1a_byte(fnv1a_byte(hash, bytes[0]), bytes[1])
}

fn fnv1a_u64(mut hash: u64, val: u64) -> u64 {
    for byte in val.to_le_bytes() {
        hash = fnv1a_byte(hash, byte);
    }
    hash
}

fn fnv1a_opt_u16(hash: u64, opt: Option<u16>) -> u64 {
    match opt {
        Some(v) => fnv1a_u16(fnv1a_byte(hash, 1), v),
        None => fnv1a_byte(hash, 0),
    }
}

#[cfg(test)]
mod tests;
