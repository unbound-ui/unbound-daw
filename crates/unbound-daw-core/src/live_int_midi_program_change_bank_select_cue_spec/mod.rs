use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_MIDI_BAUD_RATE: u32 = 31_250;
const MIDI_BITS_PER_BYTE_WITH_FRAMING: u64 = 10;
const DEFAULT_JITTER_GUARD_US: u64 = 1_500;
const DEFAULT_MAX_CUES_PER_PLAN: usize = 16_384;
const DEFAULT_MAX_THROTTLE_WINDOW_US: u64 = 10_000_000;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01b3;
const MANIFEST_MAGIC: &str = "LIVE_INT_MIDI_BANK_PC_CUE_V1";
const MANIFEST_VERSION: u32 = 1;
const CC_BANK_SELECT_MSB: u8 = 0;
const CC_BANK_SELECT_LSB: u8 = 32;
const STATUS_CC_BASE: u8 = 0xB0;
const STATUS_PC_BASE: u8 = 0xC0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CueSpecError {
    InvalidChannel {
        channel: u8,
    },
    InvalidDataByte {
        field: String,
        value: u8,
    },
    InvalidBank14Bit {
        value: u16,
    },
    EmptyIdentifier {
        field: String,
    },
    InvalidIdentifierChar {
        field: String,
        value: String,
    },
    InvalidTempo {
        bpm_millibpm: u64,
    },
    InvalidPpqn {
        ppqn: u16,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidBeatsPerBar {
        beats_per_bar: u8,
    },
    InvalidBaudRate {
        baud_rate: u32,
    },
    InvalidThrottleConfig {
        max_messages: usize,
        window_us: u64,
    },
    EmptyAllowedChannels {
        device_id: String,
    },
    DuplicateDevice {
        device_id: String,
    },
    UnknownDevice {
        device_id: String,
    },
    ChannelNotAllowed {
        device_id: String,
        channel: u8,
    },
    IncompatibleBankMode {
        device_id: String,
        expected: String,
        actual: String,
    },
    DuplicateCue {
        cue_id: String,
    },
    UnknownCue {
        cue_id: String,
    },
    CueQueueFull {
        limit: usize,
    },
    InsufficientLeadTime {
        cue_id: String,
        target_time_us: u64,
        required_lead_us: u64,
    },
    ConflictingCueTargetTime {
        device_id: String,
        channel: u8,
        target_time_us: u64,
        existing_cue_id: String,
        new_cue_id: String,
    },
    InvalidWindowRange {
        from_us: u64,
        to_us: u64,
    },
    ManifestFormatError {
        reason: String,
    },
    ManifestChecksumMismatch {
        expected: u64,
        actual: u64,
    },
    ManifestVersionMismatch {
        expected: u32,
        actual: u32,
    },
    NoteGuardOverflow {
        cue_id: String,
        guard_until_us: u64,
        target_time_us: u64,
    },
    InvalidBeatPosition {
        bar: u32,
        beat: u8,
        beats_per_bar: u8,
    },
}

impl fmt::Display for CueSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel { channel } => {
                write!(f, "非法的 MIDI 通道号：{channel}，允许范围为 1 到 16")
            }
            Self::InvalidDataByte { field, value } => {
                write!(
                    f,
                    "字段 {field} 的 7 位数据值越界：{value}，允许范围为 0 到 127"
                )
            }
            Self::InvalidBank14Bit { value } => {
                write!(f, "14 位音色库编号越界：{value}，允许范围为 0 到 16383")
            }
            Self::EmptyIdentifier { field } => {
                write!(f, "标识字段 {field} 不能为空")
            }
            Self::InvalidIdentifierChar { field, value } => {
                write!(f, "标识字段 {field} 包含非法字符：{value}")
            }
            Self::InvalidTempo { bpm_millibpm } => {
                write!(
                    f,
                    "非法的速度值（毫 BPM）：{bpm_millibpm}，允许范围为 1000 到 999000"
                )
            }
            Self::InvalidPpqn { ppqn } => {
                write!(f, "非法的 PPQN 分辨率：{ppqn}，必须大于 0")
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "非法的采样率：{sample_rate_hz} Hz，允许范围为 8000 到 384000 Hz"
                )
            }
            Self::InvalidBeatsPerBar { beats_per_bar } => {
                write!(f, "非法的每小节拍数：{beats_per_bar}，允许范围为 1 到 32")
            }
            Self::InvalidBaudRate { baud_rate } => {
                write!(f, "非法的 MIDI 波特率：{baud_rate}，必须大于 0")
            }
            Self::InvalidThrottleConfig {
                max_messages,
                window_us,
            } => {
                write!(
                    f,
                    "非法的限流配置：窗口内最大消息数为 {max_messages}，窗口时长为 {window_us} 微秒"
                )
            }
            Self::EmptyAllowedChannels { device_id } => {
                write!(f, "设备 {device_id} 至少需要允许一个 MIDI 通道")
            }
            Self::DuplicateDevice { device_id } => {
                write!(f, "设备标识重复注册：{device_id}")
            }
            Self::UnknownDevice { device_id } => {
                write!(f, "未找到已注册的硬件设备：{device_id}")
            }
            Self::ChannelNotAllowed { device_id, channel } => {
                write!(f, "设备 {device_id} 不允许在通道 {channel} 上发送指令")
            }
            Self::IncompatibleBankMode {
                device_id,
                expected,
                actual,
            } => {
                write!(
                    f,
                    "设备 {device_id} 的音色库模式不兼容：设备要求 {expected}，指令提供 {actual}"
                )
            }
            Self::DuplicateCue { cue_id } => {
                write!(f, "指令标识已存在：{cue_id}")
            }
            Self::UnknownCue { cue_id } => {
                write!(f, "未找到指定的音色切换指令：{cue_id}")
            }
            Self::CueQueueFull { limit } => {
                write!(f, "调度队列已达到上限：{limit} 条指令")
            }
            Self::InsufficientLeadTime {
                cue_id,
                target_time_us,
                required_lead_us,
            } => {
                write!(
                    f,
                    "指令 {cue_id} 提前量不足：目标时间 {target_time_us} 微秒，至少需要 {required_lead_us} 微秒"
                )
            }
            Self::ConflictingCueTargetTime {
                device_id,
                channel,
                target_time_us,
                existing_cue_id,
                new_cue_id,
            } => {
                write!(
                    f,
                    "设备 {device_id} 通道 {channel} 在 {target_time_us} 微秒处存在冲突指令：{existing_cue_id} 与 {new_cue_id}"
                )
            }
            Self::InvalidWindowRange { from_us, to_us } => {
                write!(
                    f,
                    "非法的时间窗口范围：起始 {from_us} 微秒大于结束 {to_us} 微秒"
                )
            }
            Self::ManifestFormatError { reason } => {
                write!(f, "调度清单格式错误：{reason}")
            }
            Self::ManifestChecksumMismatch { expected, actual } => {
                write!(
                    f,
                    "调度清单校验和不匹配：期望 {expected:#018x}，实际 {actual:#018x}"
                )
            }
            Self::ManifestVersionMismatch { expected, actual } => {
                write!(f, "调度清单版本不匹配：期望 {expected}，实际 {actual}")
            }
            Self::NoteGuardOverflow {
                cue_id,
                guard_until_us,
                target_time_us,
            } => {
                write!(
                    f,
                    "指令 {cue_id} 的延音保护截止时间 {guard_until_us} 微秒超过目标时间 {target_time_us} 微秒"
                )
            }
            Self::InvalidBeatPosition {
                bar,
                beat,
                beats_per_bar,
            } => {
                write!(
                    f,
                    "非法的音乐小节拍位：第 {bar} 小节第 {beat} 拍，每小节最大拍数为 {beats_per_bar}"
                )
            }
        }
    }
}

impl Error for CueSpecError {}

fn validate_identifier(field: &str, raw: &str) -> Result<String, CueSpecError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(CueSpecError::EmptyIdentifier {
            field: field.to_owned(),
        });
    }
    for ch in trimmed.chars() {
        let valid = ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' || ch == '.' || ch == ':';
        if !valid {
            return Err(CueSpecError::InvalidIdentifierChar {
                field: field.to_owned(),
                value: trimmed.to_owned(),
            });
        }
    }
    Ok(trimmed.to_owned())
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

fn fnv1a_str(hash: u64, text: &str) -> u64 {
    let len_bytes = (text.len() as u64).to_le_bytes();
    let h = fnv1a_update(hash, &len_bytes);
    fnv1a_update(h, text.as_bytes())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MidiChannel(u8);

impl MidiChannel {
    pub fn new(channel: u8) -> Result<Self, CueSpecError> {
        if !(1..=16).contains(&channel) {
            return Err(CueSpecError::InvalidChannel { channel });
        }
        Ok(Self(channel))
    }

    pub fn get(self) -> u8 {
        self.0
    }

    pub fn zero_based(self) -> u8 {
        self.0 - 1
    }

    pub fn cc_status(self) -> u8 {
        STATUS_CC_BASE | self.zero_based()
    }

    pub fn pc_status(self) -> u8 {
        STATUS_PC_BASE | self.zero_based()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MidiData7(u8);

impl MidiData7 {
    pub fn new(field: &str, value: u8) -> Result<Self, CueSpecError> {
        if value > 127 {
            return Err(CueSpecError::InvalidDataByte {
                field: field.to_owned(),
                value,
            });
        }
        Ok(Self(value))
    }

    pub fn from_u8_checked(value: u8) -> Result<Self, CueSpecError> {
        Self::new("midi_data7", value)
    }

    pub fn get(self) -> u8 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BankSelectMode {
    MsbAndLsb,
    MsbOnly,
    LsbOnly,
    ProgramOnly,
}

impl BankSelectMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MsbAndLsb => "CC0+CC32双字节",
            Self::MsbOnly => "仅CC0(MSB)",
            Self::LsbOnly => "仅CC32(LSB)",
            Self::ProgramOnly => "仅ProgramChange",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::MsbAndLsb => "msb_lsb",
            Self::MsbOnly => "msb_only",
            Self::LsbOnly => "lsb_only",
            Self::ProgramOnly => "pc_only",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BankAddress {
    msb: Option<MidiData7>,
    lsb: Option<MidiData7>,
    mode: BankSelectMode,
}

impl BankAddress {
    pub fn msb_lsb(msb: u8, lsb: u8) -> Result<Self, CueSpecError> {
        Ok(Self {
            msb: Some(MidiData7::new("bank_msb", msb)?),
            lsb: Some(MidiData7::new("bank_lsb", lsb)?),
            mode: BankSelectMode::MsbAndLsb,
        })
    }

    pub fn msb_only(msb: u8) -> Result<Self, CueSpecError> {
        Ok(Self {
            msb: Some(MidiData7::new("bank_msb", msb)?),
            lsb: None,
            mode: BankSelectMode::MsbOnly,
        })
    }

    pub fn lsb_only(lsb: u8) -> Result<Self, CueSpecError> {
        Ok(Self {
            msb: None,
            lsb: Some(MidiData7::new("bank_lsb", lsb)?),
            mode: BankSelectMode::LsbOnly,
        })
    }

    pub fn none() -> Self {
        Self {
            msb: None,
            lsb: None,
            mode: BankSelectMode::ProgramOnly,
        }
    }

    pub fn from_14bit(value: u16) -> Result<Self, CueSpecError> {
        if value > 16_383 {
            return Err(CueSpecError::InvalidBank14Bit { value });
        }
        let msb = ((value >> 7) & 0x7F) as u8;
        let lsb = (value & 0x7F) as u8;
        Self::msb_lsb(msb, lsb)
    }

    pub fn to_14bit(self) -> Option<u16> {
        match (self.msb, self.lsb) {
            (Some(m), Some(l)) => Some((u16::from(m.get()) << 7) | u16::from(l.get())),
            _ => None,
        }
    }

    pub fn msb(self) -> Option<MidiData7> {
        self.msb
    }

    pub fn lsb(self) -> Option<MidiData7> {
        self.lsb
    }

    pub fn mode(self) -> BankSelectMode {
        self.mode
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProgramNumber(MidiData7);

impl ProgramNumber {
    pub fn new(wire_value: u8) -> Result<Self, CueSpecError> {
        Ok(Self(MidiData7::new("program", wire_value)?))
    }

    pub fn from_one_based(display_value: u8) -> Result<Self, CueSpecError> {
        if !(1..=128).contains(&display_value) {
            return Err(CueSpecError::InvalidDataByte {
                field: "program_one_based".to_owned(),
                value: display_value,
            });
        }
        Self::new(display_value - 1)
    }

    pub fn wire_value(self) -> u8 {
        self.0.get()
    }

    pub fn display_value(self) -> u8 {
        self.0.get() + 1
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PatchAddress {
    pub channel: MidiChannel,
    pub bank: BankAddress,
    pub program: ProgramNumber,
}

impl PatchAddress {
    pub fn new(channel: MidiChannel, bank: BankAddress, program: ProgramNumber) -> Self {
        Self {
            channel,
            bank,
            program,
        }
    }

    pub fn format_for_display(self, one_based: bool) -> String {
        let pc_num = if one_based {
            self.program.display_value()
        } else {
            self.program.wire_value()
        };
        match (self.bank.msb(), self.bank.lsb()) {
            (Some(m), Some(l)) => {
                format!(
                    "CH{} MSB:{} LSB:{} PC:{}",
                    self.channel.get(),
                    m.get(),
                    l.get(),
                    pc_num
                )
            }
            (Some(m), None) => format!("CH{} MSB:{} PC:{}", self.channel.get(), m.get(), pc_num),
            (None, Some(l)) => format!("CH{} LSB:{} PC:{}", self.channel.get(), l.get(), pc_num),
            (None, None) => format!("CH{} PC:{}", self.channel.get(), pc_num),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MidiMessageKind {
    BankSelectMsb,
    BankSelectLsb,
    ProgramChange,
}

impl MidiMessageKind {
    pub fn order_rank(self) -> u8 {
        match self {
            Self::BankSelectMsb => 0,
            Self::BankSelectLsb => 1,
            Self::ProgramChange => 2,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::BankSelectMsb => "音色库高位(CC0)",
            Self::BankSelectLsb => "音色库低位(CC32)",
            Self::ProgramChange => "音色切换(PC)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MidiWireMessage {
    ControlChange {
        channel: MidiChannel,
        controller: MidiData7,
        value: MidiData7,
    },
    ProgramChange {
        channel: MidiChannel,
        program: ProgramNumber,
    },
}

impl MidiWireMessage {
    pub fn bank_msb(channel: MidiChannel, value: MidiData7) -> Self {
        Self::ControlChange {
            channel,
            controller: MidiData7(CC_BANK_SELECT_MSB),
            value,
        }
    }

    pub fn bank_lsb(channel: MidiChannel, value: MidiData7) -> Self {
        Self::ControlChange {
            channel,
            controller: MidiData7(CC_BANK_SELECT_LSB),
            value,
        }
    }

    pub fn program_change(channel: MidiChannel, program: ProgramNumber) -> Self {
        Self::ProgramChange { channel, program }
    }

    pub fn kind(self) -> MidiMessageKind {
        match self {
            Self::ControlChange { controller, .. } if controller.get() == CC_BANK_SELECT_MSB => {
                MidiMessageKind::BankSelectMsb
            }
            Self::ControlChange { .. } => MidiMessageKind::BankSelectLsb,
            Self::ProgramChange { .. } => MidiMessageKind::ProgramChange,
        }
    }

    pub fn status_byte(self) -> u8 {
        match self {
            Self::ControlChange { channel, .. } => channel.cc_status(),
            Self::ProgramChange { channel, .. } => channel.pc_status(),
        }
    }

    pub fn to_bytes(self) -> Vec<u8> {
        match self {
            Self::ControlChange {
                channel,
                controller,
                value,
            } => vec![channel.cc_status(), controller.get(), value.get()],
            Self::ProgramChange { channel, program } => {
                vec![channel.pc_status(), program.wire_value()]
            }
        }
    }

    pub fn full_byte_len(self) -> usize {
        match self {
            Self::ControlChange { .. } => 3,
            Self::ProgramChange { .. } => 2,
        }
    }

    pub fn wire_byte_len_with_running_status(self, previous_status: Option<u8>) -> usize {
        let full = self.full_byte_len();
        if previous_status == Some(self.status_byte()) {
            full - 1
        } else {
            full
        }
    }

    pub fn estimate_tx_us(byte_count: usize, baud_rate: u32) -> u64 {
        if baud_rate == 0 || byte_count == 0 {
            return 0;
        }
        let bits = (byte_count as u128) * u128::from(MIDI_BITS_PER_BYTE_WITH_FRAMING);
        let us = bits
            .saturating_mul(1_000_000)
            .div_ceil(u128::from(baud_rate));
        us.min(u128::from(u64::MAX)) as u64
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HardwareVendorPreset {
    GenericGm,
    RolandStyle,
    YamahaStyle,
    KorgStyle,
    NordStyle,
    GuitarMultiFx,
    Custom,
}

impl HardwareVendorPreset {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::GenericGm => "通用GM/GS兼容",
            Self::RolandStyle => "罗兰风格合成器",
            Self::YamahaStyle => "雅马哈风格工作站",
            Self::KorgStyle => "科音风格合成器",
            Self::NordStyle => "Nord舞台键盘",
            Self::GuitarMultiFx => "吉他综合效果器",
            Self::Custom => "自定义硬件",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HardwareDeviceProfile {
    pub device_id: String,
    pub display_name: String,
    pub port_id: String,
    pub vendor_preset: HardwareVendorPreset,
    pub allowed_channels: BTreeSet<MidiChannel>,
    pub bank_mode: BankSelectMode,
    pub cc0_to_cc32_gap_us: u64,
    pub bank_to_pc_gap_us: u64,
    pub patch_load_latency_us: u64,
    pub pc_one_based_display: bool,
    pub dedup_bank_if_unchanged: bool,
    pub dedup_program_if_unchanged: bool,
    pub requires_bank_before_pc_even_when_cached: bool,
    pub max_messages_per_window: usize,
    pub throttle_window_us: u64,
    pub supports_running_status: bool,
    pub baud_rate: u32,
    pub safe_window_tail_guard_us: u64,
}

impl HardwareDeviceProfile {
    fn all_channels() -> BTreeSet<MidiChannel> {
        let mut set = BTreeSet::new();
        for ch in 1..=16u8 {
            if let Ok(c) = MidiChannel::new(ch) {
                set.insert(c);
            }
        }
        set
    }

    pub fn generic_gm(device_id: &str, port_id: &str) -> Result<Self, CueSpecError> {
        let profile = Self {
            device_id: validate_identifier("device_id", device_id)?,
            display_name: "通用 MIDI 音源".to_owned(),
            port_id: validate_identifier("port_id", port_id)?,
            vendor_preset: HardwareVendorPreset::GenericGm,
            allowed_channels: Self::all_channels(),
            bank_mode: BankSelectMode::MsbAndLsb,
            cc0_to_cc32_gap_us: 1_000,
            bank_to_pc_gap_us: 2_000,
            patch_load_latency_us: 15_000,
            pc_one_based_display: true,
            dedup_bank_if_unchanged: true,
            dedup_program_if_unchanged: true,
            requires_bank_before_pc_even_when_cached: false,
            max_messages_per_window: 32,
            throttle_window_us: 100_000,
            supports_running_status: true,
            baud_rate: DEFAULT_MIDI_BAUD_RATE,
            safe_window_tail_guard_us: 5_000,
        };
        profile.validate()?;
        Ok(profile)
    }

    pub fn roland_style(device_id: &str, port_id: &str) -> Result<Self, CueSpecError> {
        let mut profile = Self::generic_gm(device_id, port_id)?;
        profile.display_name = "罗兰风格外置合成器".to_owned();
        profile.vendor_preset = HardwareVendorPreset::RolandStyle;
        profile.cc0_to_cc32_gap_us = 2_000;
        profile.bank_to_pc_gap_us = 4_000;
        profile.patch_load_latency_us = 35_000;
        profile.requires_bank_before_pc_even_when_cached = true;
        profile.max_messages_per_window = 24;
        profile.safe_window_tail_guard_us = 8_000;
        profile.validate()?;
        Ok(profile)
    }

    pub fn yamaha_style(device_id: &str, port_id: &str) -> Result<Self, CueSpecError> {
        let mut profile = Self::generic_gm(device_id, port_id)?;
        profile.display_name = "雅马哈风格舞台工作站".to_owned();
        profile.vendor_preset = HardwareVendorPreset::YamahaStyle;
        profile.cc0_to_cc32_gap_us = 1_500;
        profile.bank_to_pc_gap_us = 3_000;
        profile.patch_load_latency_us = 45_000;
        profile.dedup_bank_if_unchanged = true;
        profile.requires_bank_before_pc_even_when_cached = false;
        profile.validate()?;
        Ok(profile)
    }

    pub fn nord_style(device_id: &str, port_id: &str) -> Result<Self, CueSpecError> {
        let mut profile = Self::generic_gm(device_id, port_id)?;
        profile.display_name = "Nord 风格舞台键盘".to_owned();
        profile.vendor_preset = HardwareVendorPreset::NordStyle;
        profile.bank_mode = BankSelectMode::LsbOnly;
        profile.cc0_to_cc32_gap_us = 0;
        profile.bank_to_pc_gap_us = 2_500;
        profile.patch_load_latency_us = 20_000;
        profile.validate()?;
        Ok(profile)
    }

    pub fn guitar_multi_fx(device_id: &str, port_id: &str) -> Result<Self, CueSpecError> {
        let mut profile = Self::generic_gm(device_id, port_id)?;
        profile.display_name = "吉他综合效果器踏板".to_owned();
        profile.vendor_preset = HardwareVendorPreset::GuitarMultiFx;
        profile.bank_mode = BankSelectMode::MsbOnly;
        profile.cc0_to_cc32_gap_us = 0;
        profile.bank_to_pc_gap_us = 5_000;
        profile.patch_load_latency_us = 60_000;
        profile.max_messages_per_window = 12;
        profile.throttle_window_us = 200_000;
        profile.supports_running_status = false;
        profile.safe_window_tail_guard_us = 10_000;
        profile.validate()?;
        Ok(profile)
    }

    pub fn validate(&self) -> Result<(), CueSpecError> {
        validate_identifier("device_id", &self.device_id)?;
        validate_identifier("port_id", &self.port_id)?;
        if self.allowed_channels.is_empty() {
            return Err(CueSpecError::EmptyAllowedChannels {
                device_id: self.device_id.clone(),
            });
        }
        if self.baud_rate == 0 {
            return Err(CueSpecError::InvalidBaudRate {
                baud_rate: self.baud_rate,
            });
        }
        if self.max_messages_per_window == 0
            || self.throttle_window_us == 0
            || self.throttle_window_us > DEFAULT_MAX_THROTTLE_WINDOW_US
        {
            return Err(CueSpecError::InvalidThrottleConfig {
                max_messages: self.max_messages_per_window,
                window_us: self.throttle_window_us,
            });
        }
        Ok(())
    }

    pub fn check_patch_compatibility(&self, patch: PatchAddress) -> Result<(), CueSpecError> {
        if !self.allowed_channels.contains(&patch.channel) {
            return Err(CueSpecError::ChannelNotAllowed {
                device_id: self.device_id.clone(),
                channel: patch.channel.get(),
            });
        }
        let compatible = match (self.bank_mode, patch.bank.mode()) {
            (BankSelectMode::MsbAndLsb, BankSelectMode::MsbAndLsb) => true,
            (BankSelectMode::MsbAndLsb, BankSelectMode::ProgramOnly) => true,
            (BankSelectMode::MsbOnly, BankSelectMode::MsbOnly) => true,
            (BankSelectMode::MsbOnly, BankSelectMode::ProgramOnly) => true,
            (BankSelectMode::LsbOnly, BankSelectMode::LsbOnly) => true,
            (BankSelectMode::LsbOnly, BankSelectMode::ProgramOnly) => true,
            (BankSelectMode::ProgramOnly, BankSelectMode::ProgramOnly) => true,
            _ => false,
        };
        if !compatible {
            return Err(CueSpecError::IncompatibleBankMode {
                device_id: self.device_id.clone(),
                expected: self.bank_mode.label_zh().to_owned(),
                actual: patch.bank.mode().label_zh().to_owned(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TempoContext {
    pub bpm_millibpm: u64,
    pub ppqn: u16,
    pub sample_rate_hz: u32,
    pub beats_per_bar: u8,
}

impl TempoContext {
    pub fn new(
        bpm_millibpm: u64,
        ppqn: u16,
        sample_rate_hz: u32,
        beats_per_bar: u8,
    ) -> Result<Self, CueSpecError> {
        if !(1_000..=999_000).contains(&bpm_millibpm) {
            return Err(CueSpecError::InvalidTempo { bpm_millibpm });
        }
        if ppqn == 0 {
            return Err(CueSpecError::InvalidPpqn { ppqn });
        }
        if !(8_000..=384_000).contains(&sample_rate_hz) {
            return Err(CueSpecError::InvalidSampleRate { sample_rate_hz });
        }
        if !(1..=32).contains(&beats_per_bar) {
            return Err(CueSpecError::InvalidBeatsPerBar { beats_per_bar });
        }
        Ok(Self {
            bpm_millibpm,
            ppqn,
            sample_rate_hz,
            beats_per_bar,
        })
    }

    pub fn ticks_to_us(self, ticks: u64) -> u64 {
        let num = u128::from(ticks) * 60_000_000_000u128;
        let den = u128::from(self.bpm_millibpm) * u128::from(self.ppqn);
        let us = (num + den / 2) / den;
        us.min(u128::from(u64::MAX)) as u64
    }

    pub fn us_to_ticks(self, us: u64) -> u64 {
        let num = u128::from(us) * u128::from(self.bpm_millibpm) * u128::from(self.ppqn);
        let den = 60_000_000_000u128;
        let ticks = (num + den / 2) / den;
        ticks.min(u128::from(u64::MAX)) as u64
    }

    pub fn us_to_samples(self, us: u64) -> u64 {
        let num = u128::from(us) * u128::from(self.sample_rate_hz);
        let den = 1_000_000u128;
        let samples = (num + den / 2) / den;
        samples.min(u128::from(u64::MAX)) as u64
    }

    pub fn samples_to_us(self, samples: u64) -> u64 {
        let num = u128::from(samples) * 1_000_000u128;
        let den = u128::from(self.sample_rate_hz);
        let us = (num + den / 2) / den;
        us.min(u128::from(u64::MAX)) as u64
    }

    pub fn bar_beat_tick_to_us(self, bar: u32, beat: u8, tick: u16) -> Result<u64, CueSpecError> {
        if bar == 0 || beat == 0 || beat > self.beats_per_bar {
            return Err(CueSpecError::InvalidBeatPosition {
                bar,
                beat,
                beats_per_bar: self.beats_per_bar,
            });
        }
        let bar_beats = u64::from(bar - 1) * u64::from(self.beats_per_bar);
        let total_beats = bar_beats + u64::from(beat - 1);
        let total_ticks = total_beats.saturating_mul(u64::from(self.ppqn)) + u64::from(tick);
        Ok(self.ticks_to_us(total_ticks))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CueTarget {
    pub device_id: String,
    pub channel: MidiChannel,
}

impl CueTarget {
    pub fn new(device_id: &str, channel: MidiChannel) -> Result<Self, CueSpecError> {
        Ok(Self {
            device_id: validate_identifier("device_id", device_id)?,
            channel,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CuePriority {
    Critical,
    High,
    Normal,
    Background,
}

impl CuePriority {
    pub fn rank(self) -> u8 {
        match self {
            Self::Critical => 0,
            Self::High => 1,
            Self::Normal => 2,
            Self::Background => 3,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Critical => "关键",
            Self::High => "高",
            Self::Normal => "普通",
            Self::Background => "后台",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CueDeduplicationPolicy {
    StrictBankAndProgram,
    SkipUnchangedBankOnly,
    ForceResendAll,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeadTimeOverride {
    UseDeviceDefault,
    FixedUs(u64),
    AdditionalMarginUs(u64),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgramCue {
    pub cue_id: String,
    pub label: String,
    pub target: CueTarget,
    pub patch: PatchAddress,
    pub target_time_us: u64,
    pub priority: CuePriority,
    pub dedup_policy: CueDeduplicationPolicy,
    pub lead_override: LeadTimeOverride,
    pub allow_early_clamp_to_zero: bool,
    pub note_guard_until_us: Option<u64>,
    pub tags: BTreeSet<String>,
}

impl ProgramCue {
    pub fn new(
        cue_id: &str,
        label: &str,
        target: CueTarget,
        bank: BankAddress,
        program: ProgramNumber,
        target_time_us: u64,
    ) -> Result<Self, CueSpecError> {
        let id = validate_identifier("cue_id", cue_id)?;
        let patch = PatchAddress::new(target.channel, bank, program);
        Ok(Self {
            cue_id: id,
            label: label.trim().to_owned(),
            target,
            patch,
            target_time_us,
            priority: CuePriority::Normal,
            dedup_policy: CueDeduplicationPolicy::StrictBankAndProgram,
            lead_override: LeadTimeOverride::UseDeviceDefault,
            allow_early_clamp_to_zero: true,
            note_guard_until_us: None,
            tags: BTreeSet::new(),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TargetHardwareState {
    pub last_msb: Option<MidiData7>,
    pub last_lsb: Option<MidiData7>,
    pub last_program: Option<ProgramNumber>,
    pub last_emitted_us: Option<u64>,
    pub confirmed: bool,
}

impl TargetHardwareState {
    pub fn clear(&mut self) {
        self.last_msb = None;
        self.last_lsb = None;
        self.last_program = None;
        self.last_emitted_us = None;
        self.confirmed = false;
    }

    pub fn apply_message(&mut self, message: MidiWireMessage, emit_us: u64) {
        match message {
            MidiWireMessage::ControlChange {
                controller, value, ..
            } => {
                if controller.get() == CC_BANK_SELECT_MSB {
                    self.last_msb = Some(value);
                } else if controller.get() == CC_BANK_SELECT_LSB {
                    self.last_lsb = Some(value);
                }
            }
            MidiWireMessage::ProgramChange { program, .. } => {
                self.last_program = Some(program);
            }
        }
        self.last_emitted_us = Some(emit_us);
        self.confirmed = true;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeduplicationDecision {
    Emitted,
    SkippedUnchangedMsb,
    SkippedUnchangedLsb,
    SkippedUnchangedProgram,
    SkippedEntireCue,
    ForcedResend,
}

impl DeduplicationDecision {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Emitted => "已发射",
            Self::SkippedUnchangedMsb => "去重跳过CC0",
            Self::SkippedUnchangedLsb => "去重跳过CC32",
            Self::SkippedUnchangedProgram => "去重跳过PC",
            Self::SkippedEntireCue => "整条指令去重跳过",
            Self::ForcedResend => "强制重发",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScheduleWarningKind {
    LeadTimeClampedToZero,
    NoteGuardTightenedLead,
    PortCollisionShifted,
    ThrottleWindowExceeded,
    LateArrivalRisk,
}

impl ScheduleWarningKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::LeadTimeClampedToZero => "提前量已钳制至零点",
            Self::NoteGuardTightenedLead => "延音保护压缩了加载余量",
            Self::PortCollisionShifted => "同端口串行冲突已后移",
            Self::ThrottleWindowExceeded => "超出设备窗口限流阈值",
            Self::LateArrivalRisk => "存在目标时间滞后风险",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduleWarning {
    pub kind: ScheduleWarningKind,
    pub cue_id: String,
    pub device_id: String,
    pub detail_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduledFrame {
    pub emit_us: u64,
    pub target_time_us: u64,
    pub cue_id: String,
    pub device_id: String,
    pub port_id: String,
    pub channel: MidiChannel,
    pub priority: CuePriority,
    pub message: MidiWireMessage,
    pub wire_bytes: Vec<u8>,
    pub effective_wire_len: usize,
    pub estimated_tx_us: u64,
    pub used_running_status: bool,
    pub decision: DeduplicationDecision,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueResolutionRecord {
    pub cue_id: String,
    pub target: CueTarget,
    pub target_time_us: u64,
    pub required_lead_us: u64,
    pub emit_start_us: u64,
    pub final_arrival_us: u64,
    pub decisions: Vec<DeduplicationDecision>,
    pub emitted_frame_count: usize,
    pub suppressed_message_count: usize,
    pub saved_bytes: usize,
    pub saved_airtime_us: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SchedulerConfig {
    pub jitter_guard_us: u64,
    pub max_cues_per_plan: usize,
    pub strict_lead_time: bool,
    pub strict_note_guard: bool,
    pub enable_port_serialization: bool,
}

impl Default for SchedulerConfig {
    fn default() -> Self {
        Self {
            jitter_guard_us: DEFAULT_JITTER_GUARD_US,
            max_cues_per_plan: DEFAULT_MAX_CUES_PER_PLAN,
            strict_lead_time: false,
            strict_note_guard: true,
            enable_port_serialization: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SchedulerAuditReport {
    pub total_cues: usize,
    pub emitted_cues: usize,
    pub skipped_cues: usize,
    pub total_frames: usize,
    pub suppressed_messages: usize,
    pub total_wire_bytes: usize,
    pub saved_bytes: usize,
    pub running_status_saved_bytes: usize,
    pub saved_airtime_us: u64,
    pub collision_shifts: usize,
    pub warning_count: usize,
    pub late_risk_count: usize,
    pub throttle_violation_count: usize,
    pub health_score_bps: u16,
    pub plan_fingerprint: u64,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SchedulePlan {
    pub frames: Vec<ScheduledFrame>,
    pub resolutions: Vec<CueResolutionRecord>,
    pub warnings: Vec<ScheduleWarning>,
    pub audit: SchedulerAuditReport,
}

impl SchedulePlan {
    pub fn slice_window(
        &self,
        from_us: u64,
        to_us: u64,
    ) -> Result<Vec<&ScheduledFrame>, CueSpecError> {
        if from_us > to_us {
            return Err(CueSpecError::InvalidWindowRange { from_us, to_us });
        }
        Ok(self
            .frames
            .iter()
            .filter(|frame| frame.emit_us >= from_us && frame.emit_us <= to_us)
            .collect())
    }

    pub fn export_manifest(&self) -> String {
        let mut lines = Vec::new();
        lines.push(format!("MAGIC={MANIFEST_MAGIC}"));
        lines.push(format!("VERSION={MANIFEST_VERSION}"));
        lines.push(format!("TOTAL_CUES={}", self.audit.total_cues));
        lines.push(format!("TOTAL_FRAMES={}", self.audit.total_frames));
        lines.push(format!("SAVED_BYTES={}", self.audit.saved_bytes));
        lines.push(format!("HEALTH_BPS={}", self.audit.health_score_bps));
        lines.push(format!("FINGERPRINT={:#018x}", self.audit.plan_fingerprint));
        for frame in &self.frames {
            let mut hex_bytes = String::new();
            for (idx, b) in frame.wire_bytes.iter().enumerate() {
                if idx > 0 {
                    hex_bytes.push(',');
                }
                hex_bytes.push_str(&format!("{b:02X}"));
            }
            lines.push(format!(
                "FRAME|{}|{}|{}|{}|{}|{}|{}|{}",
                frame.emit_us,
                frame.target_time_us,
                frame.cue_id,
                frame.device_id,
                frame.port_id,
                frame.channel.get(),
                frame.priority.rank(),
                hex_bytes
            ));
        }
        let body = lines.join("\n");
        let checksum = fnv1a_update(FNV1A_OFFSET_BASIS, body.as_bytes());
        format!("{body}\nCHECKSUM={checksum:#018x}")
    }

    pub fn verify_manifest_integrity(manifest: &str) -> Result<u64, CueSpecError> {
        let mut body_lines = Vec::new();
        let mut found_checksum: Option<u64> = None;
        let mut found_magic = false;
        let mut found_version: Option<u32> = None;

        for line in manifest.lines() {
            if let Some(rest) = line.strip_prefix("CHECKSUM=") {
                let cleaned = rest.strip_prefix("0x").unwrap_or(rest);
                let parsed = u64::from_str_radix(cleaned, 16).map_err(|_| {
                    CueSpecError::ManifestFormatError {
                        reason: "校验和字段不是有效的十六进制整数".to_owned(),
                    }
                })?;
                found_checksum = Some(parsed);
                continue;
            }
            if line == format!("MAGIC={MANIFEST_MAGIC}") {
                found_magic = true;
            }
            if let Some(ver_str) = line.strip_prefix("VERSION=") {
                let ver =
                    ver_str
                        .parse::<u32>()
                        .map_err(|_| CueSpecError::ManifestFormatError {
                            reason: "版本号字段不是有效的整数".to_owned(),
                        })?;
                found_version = Some(ver);
            }
            body_lines.push(line);
        }

        if !found_magic {
            return Err(CueSpecError::ManifestFormatError {
                reason: "缺少合法的清单魔数头".to_owned(),
            });
        }
        let version = found_version.ok_or_else(|| CueSpecError::ManifestFormatError {
            reason: "缺少清单版本号字段".to_owned(),
        })?;
        if version != MANIFEST_VERSION {
            return Err(CueSpecError::ManifestVersionMismatch {
                expected: MANIFEST_VERSION,
                actual: version,
            });
        }
        let expected_checksum =
            found_checksum.ok_or_else(|| CueSpecError::ManifestFormatError {
                reason: "缺少清单校验和字段".to_owned(),
            })?;
        let body = body_lines.join("\n");
        let actual_checksum = fnv1a_update(FNV1A_OFFSET_BASIS, body.as_bytes());
        if expected_checksum != actual_checksum {
            return Err(CueSpecError::ManifestChecksumMismatch {
                expected: expected_checksum,
                actual: actual_checksum,
            });
        }
        Ok(actual_checksum)
    }
}

#[derive(Debug, Clone)]
pub struct CueScheduler {
    config: SchedulerConfig,
    devices: BTreeMap<String, HardwareDeviceProfile>,
    cues: BTreeMap<String, ProgramCue>,
    target_states: BTreeMap<CueTarget, TargetHardwareState>,
    target_time_index: BTreeMap<(String, u8, u64), String>,
}

impl CueScheduler {
    pub fn new(config: SchedulerConfig) -> Self {
        Self {
            config,
            devices: BTreeMap::new(),
            cues: BTreeMap::new(),
            target_states: BTreeMap::new(),
            target_time_index: BTreeMap::new(),
        }
    }

    pub fn with_defaults() -> Self {
        Self::new(SchedulerConfig::default())
    }

    pub fn config(&self) -> SchedulerConfig {
        self.config
    }

    pub fn register_device(&mut self, profile: HardwareDeviceProfile) -> Result<(), CueSpecError> {
        profile.validate()?;
        if self.devices.contains_key(&profile.device_id) {
            return Err(CueSpecError::DuplicateDevice {
                device_id: profile.device_id,
            });
        }
        self.devices.insert(profile.device_id.clone(), profile);
        Ok(())
    }

    pub fn device(&self, device_id: &str) -> Option<&HardwareDeviceProfile> {
        self.devices.get(device_id)
    }

    pub fn add_cue(&mut self, cue: ProgramCue) -> Result<(), CueSpecError> {
        if self.cues.len() >= self.config.max_cues_per_plan {
            return Err(CueSpecError::CueQueueFull {
                limit: self.config.max_cues_per_plan,
            });
        }
        if self.cues.contains_key(&cue.cue_id) {
            return Err(CueSpecError::DuplicateCue { cue_id: cue.cue_id });
        }
        let device =
            self.devices
                .get(&cue.target.device_id)
                .ok_or_else(|| CueSpecError::UnknownDevice {
                    device_id: cue.target.device_id.clone(),
                })?;
        device.check_patch_compatibility(cue.patch)?;
        if let Some(guard_until) = cue.note_guard_until_us
            && guard_until > cue.target_time_us
            && self.config.strict_note_guard
        {
            return Err(CueSpecError::NoteGuardOverflow {
                cue_id: cue.cue_id,
                guard_until_us: guard_until,
                target_time_us: cue.target_time_us,
            });
        }
        let index_key = (
            cue.target.device_id.clone(),
            cue.target.channel.get(),
            cue.target_time_us,
        );
        if let Some(existing_id) = self.target_time_index.get(&index_key) {
            return Err(CueSpecError::ConflictingCueTargetTime {
                device_id: cue.target.device_id,
                channel: cue.target.channel.get(),
                target_time_us: cue.target_time_us,
                existing_cue_id: existing_id.clone(),
                new_cue_id: cue.cue_id,
            });
        }
        self.target_time_index.insert(index_key, cue.cue_id.clone());
        self.cues.insert(cue.cue_id.clone(), cue);
        Ok(())
    }

    pub fn remove_cue(&mut self, cue_id: &str) -> Result<ProgramCue, CueSpecError> {
        let removed = self
            .cues
            .remove(cue_id)
            .ok_or_else(|| CueSpecError::UnknownCue {
                cue_id: cue_id.to_owned(),
            })?;
        let index_key = (
            removed.target.device_id.clone(),
            removed.target.channel.get(),
            removed.target_time_us,
        );
        self.target_time_index.remove(&index_key);
        Ok(removed)
    }

    pub fn mark_target_dirty(&mut self, target: &CueTarget) {
        if let Some(state) = self.target_states.get_mut(target) {
            state.clear();
        }
    }

    pub fn invalidate_all_targets(&mut self) {
        self.target_states.clear();
    }

    pub fn seed_target_state(&mut self, target: CueTarget, state: TargetHardwareState) {
        self.target_states.insert(target, state);
    }

    pub fn target_state(&self, target: &CueTarget) -> Option<&TargetHardwareState> {
        self.target_states.get(target)
    }

    pub fn build_resync_frames(
        &self,
        device_id: &str,
        emit_us: u64,
    ) -> Result<Vec<ScheduledFrame>, CueSpecError> {
        let device = self
            .devices
            .get(device_id)
            .ok_or_else(|| CueSpecError::UnknownDevice {
                device_id: device_id.to_owned(),
            })?;
        let mut frames = Vec::new();
        let mut cursor_us = emit_us;
        let mut prev_status: Option<u8> = None;

        for (target, state) in &self.target_states {
            if target.device_id != device_id {
                continue;
            }
            let mut msgs = Vec::new();
            if let Some(msb) = state.last_msb {
                msgs.push(MidiWireMessage::bank_msb(target.channel, msb));
            }
            if let Some(lsb) = state.last_lsb {
                msgs.push(MidiWireMessage::bank_lsb(target.channel, lsb));
            }
            if let Some(pc) = state.last_program {
                msgs.push(MidiWireMessage::program_change(target.channel, pc));
            }
            for msg in msgs {
                let eff_len = if device.supports_running_status {
                    msg.wire_byte_len_with_running_status(prev_status)
                } else {
                    msg.full_byte_len()
                };
                let used_rs = eff_len < msg.full_byte_len();
                let tx_us = MidiWireMessage::estimate_tx_us(eff_len, device.baud_rate);
                let frame = ScheduledFrame {
                    emit_us: cursor_us,
                    target_time_us: cursor_us,
                    cue_id: format!("resync-{}-ch{}", device_id, target.channel.get()),
                    device_id: device.device_id.clone(),
                    port_id: device.port_id.clone(),
                    channel: target.channel,
                    priority: CuePriority::Critical,
                    message: msg,
                    wire_bytes: msg.to_bytes(),
                    effective_wire_len: eff_len,
                    estimated_tx_us: tx_us,
                    used_running_status: used_rs,
                    decision: DeduplicationDecision::ForcedResend,
                };
                prev_status = Some(msg.status_byte());
                cursor_us = cursor_us.saturating_add(tx_us);
                frames.push(frame);
            }
        }
        Ok(frames)
    }

    pub fn build_plan(&self) -> Result<SchedulePlan, CueSpecError> {
        let mut working_states = self.target_states.clone();
        let mut sorted_cues: Vec<&ProgramCue> = self.cues.values().collect();
        sorted_cues.sort_by(|a, b| {
            a.target_time_us
                .cmp(&b.target_time_us)
                .then_with(|| a.priority.rank().cmp(&b.priority.rank()))
                .then_with(|| a.target.device_id.cmp(&b.target.device_id))
                .then_with(|| a.target.channel.cmp(&b.target.channel))
                .then_with(|| a.cue_id.cmp(&b.cue_id))
        });

        let mut all_frames: Vec<ScheduledFrame> = Vec::new();
        let mut resolutions: Vec<CueResolutionRecord> = Vec::new();
        let mut warnings: Vec<ScheduleWarning> = Vec::new();
        let mut total_suppressed: usize = 0;
        let mut total_saved_bytes: usize = 0;
        let mut total_saved_airtime_us: u64 = 0;
        let mut skipped_cues: usize = 0;
        let mut emitted_cues: usize = 0;

        for cue in &sorted_cues {
            let device = self.devices.get(&cue.target.device_id).ok_or_else(|| {
                CueSpecError::UnknownDevice {
                    device_id: cue.target.device_id.clone(),
                }
            })?;
            let state = working_states.entry(cue.target.clone()).or_default();

            let mut candidate_msgs: Vec<(MidiWireMessage, u64)> = Vec::new();
            let mut decisions: Vec<DeduplicationDecision> = Vec::new();
            let mut suppressed_count: usize = 0;
            let mut saved_bytes: usize = 0;
            let mut saved_airtime_us: u64 = 0;

            let force_all = cue.dedup_policy == CueDeduplicationPolicy::ForceResendAll;
            let bank_unchanged = match (cue.patch.bank.msb(), cue.patch.bank.lsb()) {
                (Some(m), Some(l)) => state.last_msb == Some(m) && state.last_lsb == Some(l),
                (Some(m), None) => state.last_msb == Some(m),
                (None, Some(l)) => state.last_lsb == Some(l),
                (None, None) => true,
            };
            let program_unchanged = state.last_program == Some(cue.patch.program);

            let can_skip_program = !force_all
                && cue.dedup_policy == CueDeduplicationPolicy::StrictBankAndProgram
                && device.dedup_program_if_unchanged
                && state.confirmed
                && bank_unchanged
                && program_unchanged;

            let can_skip_bank = !force_all
                && device.dedup_bank_if_unchanged
                && !device.requires_bank_before_pc_even_when_cached
                && state.confirmed;

            if can_skip_program {
                let mut potential_bytes = 0usize;
                if cue.patch.bank.msb().is_some() {
                    potential_bytes += 3;
                    suppressed_count += 1;
                }
                if cue.patch.bank.lsb().is_some() {
                    potential_bytes += 3;
                    suppressed_count += 1;
                }
                potential_bytes += 2;
                suppressed_count += 1;
                saved_bytes += potential_bytes;
                saved_airtime_us +=
                    MidiWireMessage::estimate_tx_us(potential_bytes, device.baud_rate);
                decisions.push(DeduplicationDecision::SkippedEntireCue);
                skipped_cues += 1;
                total_suppressed += suppressed_count;
                total_saved_bytes += saved_bytes;
                total_saved_airtime_us += saved_airtime_us;
                resolutions.push(CueResolutionRecord {
                    cue_id: cue.cue_id.clone(),
                    target: cue.target.clone(),
                    target_time_us: cue.target_time_us,
                    required_lead_us: 0,
                    emit_start_us: cue.target_time_us,
                    final_arrival_us: cue.target_time_us,
                    decisions,
                    emitted_frame_count: 0,
                    suppressed_message_count: suppressed_count,
                    saved_bytes,
                    saved_airtime_us,
                });
                continue;
            }

            if let Some(msb) = cue.patch.bank.msb() {
                if can_skip_bank && state.last_msb == Some(msb) {
                    decisions.push(DeduplicationDecision::SkippedUnchangedMsb);
                    suppressed_count += 1;
                    saved_bytes += 3;
                    saved_airtime_us += MidiWireMessage::estimate_tx_us(3, device.baud_rate);
                } else {
                    let msg = MidiWireMessage::bank_msb(cue.target.channel, msb);
                    let gap = if cue.patch.bank.lsb().is_some() {
                        device.cc0_to_cc32_gap_us
                    } else {
                        device.bank_to_pc_gap_us
                    };
                    candidate_msgs.push((msg, gap));
                    decisions.push(if force_all {
                        DeduplicationDecision::ForcedResend
                    } else {
                        DeduplicationDecision::Emitted
                    });
                }
            }

            if let Some(lsb) = cue.patch.bank.lsb() {
                if can_skip_bank && state.last_lsb == Some(lsb) {
                    decisions.push(DeduplicationDecision::SkippedUnchangedLsb);
                    suppressed_count += 1;
                    saved_bytes += 3;
                    saved_airtime_us += MidiWireMessage::estimate_tx_us(3, device.baud_rate);
                } else {
                    let msg = MidiWireMessage::bank_lsb(cue.target.channel, lsb);
                    candidate_msgs.push((msg, device.bank_to_pc_gap_us));
                    decisions.push(if force_all {
                        DeduplicationDecision::ForcedResend
                    } else {
                        DeduplicationDecision::Emitted
                    });
                }
            }

            let pc_msg = MidiWireMessage::program_change(cue.target.channel, cue.patch.program);
            if !force_all
                && cue.dedup_policy == CueDeduplicationPolicy::StrictBankAndProgram
                && device.dedup_program_if_unchanged
                && state.confirmed
                && bank_unchanged
                && program_unchanged
            {
                decisions.push(DeduplicationDecision::SkippedUnchangedProgram);
                suppressed_count += 1;
                saved_bytes += 2;
                saved_airtime_us += MidiWireMessage::estimate_tx_us(2, device.baud_rate);
            } else {
                candidate_msgs.push((pc_msg, 0));
                decisions.push(if force_all {
                    DeduplicationDecision::ForcedResend
                } else {
                    DeduplicationDecision::Emitted
                });
            }

            let mut sequence_span_us = 0u64;
            for (msg, gap_after) in &candidate_msgs {
                let tx = MidiWireMessage::estimate_tx_us(msg.full_byte_len(), device.baud_rate);
                sequence_span_us = sequence_span_us
                    .saturating_add(tx)
                    .saturating_add(*gap_after);
            }
            let default_lead_us = sequence_span_us
                .saturating_add(device.patch_load_latency_us)
                .saturating_add(self.config.jitter_guard_us);
            let required_lead_us = match cue.lead_override {
                LeadTimeOverride::UseDeviceDefault => default_lead_us,
                LeadTimeOverride::FixedUs(v) => v,
                LeadTimeOverride::AdditionalMarginUs(extra) => {
                    default_lead_us.saturating_add(extra)
                }
            };

            let mut emit_start_us = if cue.target_time_us < required_lead_us {
                if self.config.strict_lead_time && !cue.allow_early_clamp_to_zero {
                    return Err(CueSpecError::InsufficientLeadTime {
                        cue_id: cue.cue_id.clone(),
                        target_time_us: cue.target_time_us,
                        required_lead_us,
                    });
                }
                warnings.push(ScheduleWarning {
                    kind: ScheduleWarningKind::LeadTimeClampedToZero,
                    cue_id: cue.cue_id.clone(),
                    device_id: device.device_id.clone(),
                    detail_zh: format!(
                        "目标时间 {} 微秒小于所需提前量 {} 微秒，已钳制到 0 微秒发射",
                        cue.target_time_us, required_lead_us
                    ),
                });
                0
            } else {
                cue.target_time_us - required_lead_us
            };

            if let Some(guard_until) = cue.note_guard_until_us
                && emit_start_us < guard_until
            {
                emit_start_us = guard_until;
                warnings.push(ScheduleWarning {
                    kind: ScheduleWarningKind::NoteGuardTightenedLead,
                    cue_id: cue.cue_id.clone(),
                    device_id: device.device_id.clone(),
                    detail_zh: format!("受延音保护窗口约束，发射起点后移至 {} 微秒", guard_until),
                });
            }

            let mut cursor_us = emit_start_us;
            let mut emitted_count = 0usize;
            for (msg, gap_after) in candidate_msgs {
                let tx_us = MidiWireMessage::estimate_tx_us(msg.full_byte_len(), device.baud_rate);
                let frame = ScheduledFrame {
                    emit_us: cursor_us,
                    target_time_us: cue.target_time_us,
                    cue_id: cue.cue_id.clone(),
                    device_id: device.device_id.clone(),
                    port_id: device.port_id.clone(),
                    channel: cue.target.channel,
                    priority: cue.priority,
                    message: msg,
                    wire_bytes: msg.to_bytes(),
                    effective_wire_len: msg.full_byte_len(),
                    estimated_tx_us: tx_us,
                    used_running_status: false,
                    decision: if force_all {
                        DeduplicationDecision::ForcedResend
                    } else {
                        DeduplicationDecision::Emitted
                    },
                };
                state.apply_message(msg, cursor_us);
                all_frames.push(frame);
                cursor_us = cursor_us.saturating_add(tx_us).saturating_add(gap_after);
                emitted_count += 1;
            }

            if emitted_count > 0 {
                emitted_cues += 1;
            } else {
                skipped_cues += 1;
            }
            total_suppressed += suppressed_count;
            total_saved_bytes += saved_bytes;
            total_saved_airtime_us += saved_airtime_us;

            let final_arrival_us = cursor_us.saturating_add(device.patch_load_latency_us);
            resolutions.push(CueResolutionRecord {
                cue_id: cue.cue_id.clone(),
                target: cue.target.clone(),
                target_time_us: cue.target_time_us,
                required_lead_us,
                emit_start_us,
                final_arrival_us,
                decisions,
                emitted_frame_count: emitted_count,
                suppressed_message_count: suppressed_count,
                saved_bytes,
                saved_airtime_us,
            });
        }

        all_frames.sort_by(|a, b| {
            a.emit_us
                .cmp(&b.emit_us)
                .then_with(|| a.priority.rank().cmp(&b.priority.rank()))
                .then_with(|| a.port_id.cmp(&b.port_id))
                .then_with(|| a.channel.cmp(&b.channel))
                .then_with(|| {
                    a.message
                        .kind()
                        .order_rank()
                        .cmp(&b.message.kind().order_rank())
                })
                .then_with(|| a.cue_id.cmp(&b.cue_id))
        });

        let mut collision_shifts: usize = 0;
        let mut running_status_saved_bytes: usize = 0;
        let mut port_end_us: BTreeMap<String, u64> = BTreeMap::new();
        let mut port_last_status: BTreeMap<String, u8> = BTreeMap::new();
        let mut device_window_history: BTreeMap<String, Vec<u64>> = BTreeMap::new();
        let mut late_risk_count: usize = 0;
        let mut throttle_violation_count: usize = 0;

        for frame in &mut all_frames {
            if let Some(device) = self.devices.get(&frame.device_id) {
                let prev_status = port_last_status.get(&frame.port_id).copied();
                let eff_len = if device.supports_running_status {
                    frame.message.wire_byte_len_with_running_status(prev_status)
                } else {
                    frame.message.full_byte_len()
                };
                if eff_len < frame.message.full_byte_len() {
                    frame.used_running_status = true;
                    running_status_saved_bytes += frame.message.full_byte_len() - eff_len;
                }
                frame.effective_wire_len = eff_len;
                frame.estimated_tx_us = MidiWireMessage::estimate_tx_us(eff_len, device.baud_rate);
                port_last_status.insert(frame.port_id.clone(), frame.message.status_byte());

                if self.config.enable_port_serialization
                    && let Some(&prev_end) = port_end_us.get(&frame.port_id)
                    && frame.emit_us < prev_end
                {
                    let shifted_to = prev_end;
                    warnings.push(ScheduleWarning {
                        kind: ScheduleWarningKind::PortCollisionShifted,
                        cue_id: frame.cue_id.clone(),
                        device_id: frame.device_id.clone(),
                        detail_zh: format!(
                            "端口 {} 串行发送重叠，已从 {} 微秒后移至 {} 微秒",
                            frame.port_id, frame.emit_us, shifted_to
                        ),
                    });
                    frame.emit_us = shifted_to;
                    collision_shifts += 1;
                }
                port_end_us.insert(
                    frame.port_id.clone(),
                    frame.emit_us.saturating_add(frame.estimated_tx_us),
                );

                let history = device_window_history
                    .entry(frame.device_id.clone())
                    .or_default();
                let window_start = frame.emit_us.saturating_sub(device.throttle_window_us);
                history.retain(|&ts| ts >= window_start);
                if history.len() >= device.max_messages_per_window {
                    throttle_violation_count += 1;
                    warnings.push(ScheduleWarning {
                        kind: ScheduleWarningKind::ThrottleWindowExceeded,
                        cue_id: frame.cue_id.clone(),
                        device_id: frame.device_id.clone(),
                        detail_zh: format!(
                            "设备 {} 在 {} 微秒窗口内消息数超出上限 {}",
                            frame.device_id,
                            device.throttle_window_us,
                            device.max_messages_per_window
                        ),
                    });
                }
                history.push(frame.emit_us);

                let finish_us = frame.emit_us.saturating_add(frame.estimated_tx_us);
                if finish_us > frame.target_time_us {
                    late_risk_count += 1;
                    warnings.push(ScheduleWarning {
                        kind: ScheduleWarningKind::LateArrivalRisk,
                        cue_id: frame.cue_id.clone(),
                        device_id: frame.device_id.clone(),
                        detail_zh: format!(
                            "预计发送完成时间 {} 微秒晚于目标时间 {} 微秒",
                            finish_us, frame.target_time_us
                        ),
                    });
                }
            }
        }

        let total_wire_bytes: usize = all_frames.iter().map(|f| f.effective_wire_len).sum();
        let mut fingerprint = FNV1A_OFFSET_BASIS;
        fingerprint = fnv1a_str(fingerprint, MANIFEST_MAGIC);
        for frame in &all_frames {
            fingerprint = fnv1a_update(fingerprint, &frame.emit_us.to_le_bytes());
            fingerprint = fnv1a_update(fingerprint, &frame.target_time_us.to_le_bytes());
            fingerprint = fnv1a_str(fingerprint, &frame.cue_id);
            fingerprint = fnv1a_str(fingerprint, &frame.device_id);
            fingerprint = fnv1a_update(fingerprint, &frame.wire_bytes);
        }

        let penalty = (late_risk_count as u32)
            .saturating_mul(1_500)
            .saturating_add((throttle_violation_count as u32).saturating_mul(1_000))
            .saturating_add((collision_shifts as u32).saturating_mul(200));
        let health_score_bps = 10_000u32.saturating_sub(penalty) as u16;

        let summary_zh = format!(
            "共调度 {} 条指令（发射 {} 条，去重跳过 {} 条），输出 {} 帧，省去 {} 条冗余消息与 {} 字节（运行状态额外节省 {} 字节），健康度 {} bps",
            sorted_cues.len(),
            emitted_cues,
            skipped_cues,
            all_frames.len(),
            total_suppressed,
            total_saved_bytes,
            running_status_saved_bytes,
            health_score_bps
        );

        let audit = SchedulerAuditReport {
            total_cues: sorted_cues.len(),
            emitted_cues,
            skipped_cues,
            total_frames: all_frames.len(),
            suppressed_messages: total_suppressed,
            total_wire_bytes,
            saved_bytes: total_saved_bytes,
            running_status_saved_bytes,
            saved_airtime_us: total_saved_airtime_us,
            collision_shifts,
            warning_count: warnings.len(),
            late_risk_count,
            throttle_violation_count,
            health_score_bps,
            plan_fingerprint: fingerprint,
            summary_zh,
        };

        Ok(SchedulePlan {
            frames: all_frames,
            resolutions,
            warnings,
            audit,
        })
    }

    pub fn commit_window(
        &mut self,
        plan: &SchedulePlan,
        from_us: u64,
        to_us: u64,
    ) -> Result<usize, CueSpecError> {
        let frames = plan.slice_window(from_us, to_us)?;
        let mut applied = 0usize;
        for frame in frames {
            let target = CueTarget {
                device_id: frame.device_id.clone(),
                channel: frame.channel,
            };
            let state = self.target_states.entry(target).or_default();
            state.apply_message(frame.message, frame.emit_us);
            applied += 1;
        }
        Ok(applied)
    }
}

#[cfg(test)]
mod tests;
