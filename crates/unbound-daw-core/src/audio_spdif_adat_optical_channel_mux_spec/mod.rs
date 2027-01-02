use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_ADAT_PHYSICAL_SLOTS: u8 = 8;
const SPDIF_CHANNEL_COUNT: u8 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OpticalPortMode {
    Spdif,
    AdatLightpipe,
}

impl OpticalPortMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Spdif => "S/PDIF 光纤立体声模式",
            Self::AdatLightpipe => "ADAT Lightpipe 光纤多通道模式",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OpticalSampleRate {
    Rate32000,
    Rate44100,
    Rate48000,
    Rate88200,
    Rate96000,
    Rate176400,
    Rate192000,
}

impl OpticalSampleRate {
    pub fn hz(self) -> u32 {
        match self {
            Self::Rate32000 => 32_000,
            Self::Rate44100 => 44_100,
            Self::Rate48000 => 48_000,
            Self::Rate88200 => 88_200,
            Self::Rate96000 => 96_000,
            Self::Rate176400 => 176_400,
            Self::Rate192000 => 192_000,
        }
    }

    pub fn multiplier(self) -> u8 {
        match self {
            Self::Rate32000 | Self::Rate44100 | Self::Rate48000 => 1,
            Self::Rate88200 | Self::Rate96000 => 2,
            Self::Rate176400 | Self::Rate192000 => 4,
        }
    }

    pub fn iec60958_code(self) -> u8 {
        match self {
            Self::Rate44100 => 0x0,
            Self::Rate48000 => 0x2,
            Self::Rate32000 => 0x3,
            Self::Rate88200 => 0x8,
            Self::Rate96000 => 0xA,
            Self::Rate176400 => 0xC,
            Self::Rate192000 => 0xE,
        }
    }

    pub fn from_iec60958_code(code: u8) -> Result<Option<Self>, OpticalMuxError> {
        match code & 0x0F {
            0x0 => Ok(Some(Self::Rate44100)),
            0x1 => Ok(None),
            0x2 => Ok(Some(Self::Rate48000)),
            0x3 => Ok(Some(Self::Rate32000)),
            0x8 => Ok(Some(Self::Rate88200)),
            0xA => Ok(Some(Self::Rate96000)),
            0xC => Ok(Some(Self::Rate176400)),
            0xE => Ok(Some(Self::Rate192000)),
            raw => Err(OpticalMuxError::InvalidChannelStatusField {
                field: "采样率编码".to_string(),
                detail: format!("未知的 IEC 60958-3 采样率位编码 0x{raw:X}"),
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AdatMuxMode {
    Standard1x,
    Smux2,
    Smux4,
}

impl AdatMuxMode {
    pub fn from_sample_rate(rate: OpticalSampleRate) -> Result<Self, OpticalMuxError> {
        match rate {
            OpticalSampleRate::Rate32000 => Err(OpticalMuxError::UnsupportedSampleRate {
                mode: OpticalPortMode::AdatLightpipe,
                sample_rate: rate,
            }),
            OpticalSampleRate::Rate44100 | OpticalSampleRate::Rate48000 => Ok(Self::Standard1x),
            OpticalSampleRate::Rate88200 | OpticalSampleRate::Rate96000 => Ok(Self::Smux2),
            OpticalSampleRate::Rate176400 | OpticalSampleRate::Rate192000 => Ok(Self::Smux4),
        }
    }

    pub fn active_channels(self) -> u8 {
        match self {
            Self::Standard1x => 8,
            Self::Smux2 => 4,
            Self::Smux4 => 2,
        }
    }

    pub fn slots_per_channel(self) -> u8 {
        MAX_ADAT_PHYSICAL_SLOTS / self.active_channels()
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Standard1x => "ADAT 1x 标准 8 通道",
            Self::Smux2 => "ADAT S/MUX2 双倍速 4 通道",
            Self::Smux4 => "ADAT S/MUX4 四倍速 2 通道",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpticalMuxError {
    UnsupportedSampleRate {
        mode: OpticalPortMode,
        sample_rate: OpticalSampleRate,
    },
    ChannelOutOfRange {
        logical_channel: u8,
        max_supported: u8,
    },
    ChannelCountConflict {
        mode: OpticalPortMode,
        sample_rate: OpticalSampleRate,
        requested_channels: u8,
        available_channels: u8,
    },
    EmptyRouteIdentifier {
        logical_channel: u8,
    },
    InvalidChannelStatusField {
        field: String,
        detail: String,
    },
}

impl fmt::Display for OpticalMuxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedSampleRate { mode, sample_rate } => {
                write!(f, "{}不支持采样率 {} Hz", mode.label_zh(), sample_rate.hz())
            }
            Self::ChannelOutOfRange {
                logical_channel,
                max_supported,
            } => write!(
                f,
                "逻辑通道号 {} 超出允许范围 1..={}",
                logical_channel, max_supported
            ),
            Self::ChannelCountConflict {
                mode,
                sample_rate,
                requested_channels,
                available_channels,
            } => write!(
                f,
                "通道数冲突：{}在 {} Hz 下最多支持 {} 通道，无法分配 {} 通道",
                mode.label_zh(),
                sample_rate.hz(),
                available_channels,
                requested_channels
            ),
            Self::EmptyRouteIdentifier { logical_channel } => {
                write!(f, "逻辑通道 {} 的路由标识不能为空", logical_channel)
            }
            Self::InvalidChannelStatusField { field, detail } => {
                write!(f, "IEC 60958-3 通道状态位字段「{}」非法：{}", field, detail)
            }
        }
    }
}

impl std::error::Error for OpticalMuxError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelRouteBinding {
    pub logical_channel: u8,
    pub route_id: String,
    pub active: bool,
    pub physical_slots: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelDegradationAlert {
    pub logical_channel: u8,
    pub route_id: String,
    pub previous_slots: Vec<u8>,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelRemapReport {
    pub port_mode: OpticalPortMode,
    pub sample_rate: OpticalSampleRate,
    pub adat_mux_mode: Option<AdatMuxMode>,
    pub available_channel_count: u8,
    pub active_mappings: BTreeMap<u8, Vec<u8>>,
    pub degraded_channels: BTreeSet<u8>,
    pub restored_channels: BTreeSet<u8>,
    pub alerts: Vec<ChannelDegradationAlert>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelStatusUsage {
    Consumer,
    Professional,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioPayloadKind {
    LinearPcm,
    NonLinearPcm,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreEmphasisMode {
    None,
    FiftyFifteenMicros,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScmsCopyProtection {
    Unrestricted,
    OriginalSingleCopy,
    CopyProhibited,
    UnrestrictedOriginal,
}

impl ScmsCopyProtection {
    fn to_bits(self) -> (bool, bool) {
        match self {
            Self::Unrestricted => (true, false),
            Self::OriginalSingleCopy => (false, true),
            Self::CopyProhibited => (false, false),
            Self::UnrestrictedOriginal => (true, true),
        }
    }

    fn from_bits(copy_permitted: bool, l_bit: bool) -> Self {
        match (copy_permitted, l_bit) {
            (true, false) => Self::Unrestricted,
            (false, true) => Self::OriginalSingleCopy,
            (false, false) => Self::CopyProhibited,
            (true, true) => Self::UnrestrictedOriginal,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockAccuracyLevel {
    Level2Normal,
    Level1High,
    Level3Variable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelWordLength {
    Unspecified,
    Bit16,
    Bit18,
    Bit19,
    Bit20,
    Bit20Max24,
    Bit22,
    Bit23,
    Bit24,
}

impl ChannelWordLength {
    fn to_byte4(self) -> u8 {
        match self {
            Self::Unspecified => 0x00,
            Self::Bit16 => 0b001 << 1,
            Self::Bit18 => 0b010 << 1,
            Self::Bit19 => 0b100 << 1,
            Self::Bit20 => 0b101 << 1,
            Self::Bit20Max24 => 0x01 | (0b001 << 1),
            Self::Bit22 => 0x01 | (0b010 << 1),
            Self::Bit23 => 0x01 | (0b100 << 1),
            Self::Bit24 => 0x01 | (0b101 << 1),
        }
    }

    fn from_byte4(byte4: u8) -> Result<Self, OpticalMuxError> {
        let max_24 = (byte4 & 0x01) != 0;
        let code = (byte4 >> 1) & 0x07;
        match (max_24, code) {
            (false, 0b000) | (true, 0b000) => Ok(Self::Unspecified),
            (false, 0b001) => Ok(Self::Bit16),
            (false, 0b010) => Ok(Self::Bit18),
            (false, 0b100) => Ok(Self::Bit19),
            (false, 0b101) => Ok(Self::Bit20),
            (true, 0b001) => Ok(Self::Bit20Max24),
            (true, 0b010) => Ok(Self::Bit22),
            (true, 0b100) => Ok(Self::Bit23),
            (true, 0b101) => Ok(Self::Bit24),
            _ => Err(OpticalMuxError::InvalidChannelStatusField {
                field: "采样字长编码".to_string(),
                detail: format!("非法的 IEC 60958-3 字长字节 0x{byte4:02X}"),
            }),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Iec60958ChannelStatus {
    pub usage: ChannelStatusUsage,
    pub payload_kind: AudioPayloadKind,
    pub pre_emphasis: PreEmphasisMode,
    pub scms: ScmsCopyProtection,
    pub category_code: u8,
    pub source_number: u8,
    pub channel_number: u8,
    pub sample_rate: Option<OpticalSampleRate>,
    pub clock_accuracy: ClockAccuracyLevel,
    pub word_length: ChannelWordLength,
}

impl Iec60958ChannelStatus {
    pub fn default_daw_pcm(sample_rate: OpticalSampleRate) -> Self {
        Self {
            usage: ChannelStatusUsage::Consumer,
            payload_kind: AudioPayloadKind::LinearPcm,
            pre_emphasis: PreEmphasisMode::None,
            scms: ScmsCopyProtection::OriginalSingleCopy,
            category_code: 0x12,
            source_number: 1,
            channel_number: 1,
            sample_rate: Some(sample_rate),
            clock_accuracy: ClockAccuracyLevel::Level1High,
            word_length: ChannelWordLength::Bit24,
        }
    }

    pub fn encode(&self) -> Result<[u8; 5], OpticalMuxError> {
        if self.category_code > 0x7F {
            return Err(OpticalMuxError::InvalidChannelStatusField {
                field: "设备类别码".to_string(),
                detail: format!(
                    "类别码 0x{:02X} 超出 7 位范围 0x00..=0x7F",
                    self.category_code
                ),
            });
        }
        if self.source_number > 0x0F {
            return Err(OpticalMuxError::InvalidChannelStatusField {
                field: "信号源编号".to_string(),
                detail: format!("信号源编号 {} 超出 4 位范围 0..=15", self.source_number),
            });
        }
        if self.channel_number > 0x0F {
            return Err(OpticalMuxError::InvalidChannelStatusField {
                field: "通道编号".to_string(),
                detail: format!("通道编号 {} 超出 4 位范围 0..=15", self.channel_number),
            });
        }

        let (copy_permitted, l_bit) = self.scms.to_bits();

        let mut byte0 = 0u8;
        if self.usage == ChannelStatusUsage::Professional {
            byte0 |= 0x01;
        }
        if self.payload_kind == AudioPayloadKind::NonLinearPcm {
            byte0 |= 0x02;
        }
        if copy_permitted {
            byte0 |= 0x04;
        }
        let emphasis_bits = match self.pre_emphasis {
            PreEmphasisMode::None => 0b000,
            PreEmphasisMode::FiftyFifteenMicros => 0b001,
        };
        byte0 |= emphasis_bits << 3;

        let mut byte1 = self.category_code & 0x7F;
        if l_bit {
            byte1 |= 0x80;
        }

        let byte2 = (self.source_number & 0x0F) | ((self.channel_number & 0x0F) << 4);

        let rate_nibble = match self.sample_rate {
            Some(rate) => rate.iec60958_code(),
            None => 0x1,
        };
        let accuracy_bits = match self.clock_accuracy {
            ClockAccuracyLevel::Level2Normal => 0b00,
            ClockAccuracyLevel::Level1High => 0b01,
            ClockAccuracyLevel::Level3Variable => 0b10,
        };
        let byte3 = (rate_nibble & 0x0F) | (accuracy_bits << 4);

        let byte4 = self.word_length.to_byte4();

        Ok([byte0, byte1, byte2, byte3, byte4])
    }

    pub fn decode(bytes: [u8; 5]) -> Result<Self, OpticalMuxError> {
        let [byte0, byte1, byte2, byte3, byte4] = bytes;

        let mode_bits = (byte0 >> 6) & 0x03;
        if mode_bits != 0 {
            return Err(OpticalMuxError::InvalidChannelStatusField {
                field: "状态位模式".to_string(),
                detail: format!("仅支持模式 0，收到保留模式编码 {}", mode_bits),
            });
        }

        let usage = if (byte0 & 0x01) != 0 {
            ChannelStatusUsage::Professional
        } else {
            ChannelStatusUsage::Consumer
        };
        let payload_kind = if (byte0 & 0x02) != 0 {
            AudioPayloadKind::NonLinearPcm
        } else {
            AudioPayloadKind::LinearPcm
        };
        let copy_permitted = (byte0 & 0x04) != 0;
        let emphasis_bits = (byte0 >> 3) & 0x07;
        let pre_emphasis = match emphasis_bits {
            0b000 => PreEmphasisMode::None,
            0b001 => PreEmphasisMode::FiftyFifteenMicros,
            raw => {
                return Err(OpticalMuxError::InvalidChannelStatusField {
                    field: "预加重模式".to_string(),
                    detail: format!("不支持的保留预加重编码 0b{raw:03b}"),
                });
            }
        };

        let category_code = byte1 & 0x7F;
        let l_bit = (byte1 & 0x80) != 0;
        let scms = ScmsCopyProtection::from_bits(copy_permitted, l_bit);

        let source_number = byte2 & 0x0F;
        let channel_number = (byte2 >> 4) & 0x0F;

        let sample_rate = OpticalSampleRate::from_iec60958_code(byte3 & 0x0F)?;
        let accuracy_bits = (byte3 >> 4) & 0x03;
        let clock_accuracy = match accuracy_bits {
            0b00 => ClockAccuracyLevel::Level2Normal,
            0b01 => ClockAccuracyLevel::Level1High,
            0b10 => ClockAccuracyLevel::Level3Variable,
            raw => {
                return Err(OpticalMuxError::InvalidChannelStatusField {
                    field: "时钟精度等级".to_string(),
                    detail: format!("不支持的保留时钟精度编码 0b{raw:02b}"),
                });
            }
        };

        let word_length = ChannelWordLength::from_byte4(byte4)?;

        Ok(Self {
            usage,
            payload_kind,
            pre_emphasis,
            scms,
            category_code,
            source_number,
            channel_number,
            sample_rate,
            clock_accuracy,
            word_length,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpticalClockSource {
    Internal,
    ExternalOpticalSpdif,
    ExternalOpticalAdat,
    ExternalWordClock,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpticalClockFault {
    SignalLoss,
    SampleRateMismatch {
        configured: OpticalSampleRate,
        detected: OpticalSampleRate,
    },
    ExcessiveJitter {
        jitter_ppm: u32,
        limit_ppm: u32,
    },
    CrcValidationFailed,
}

impl fmt::Display for OpticalClockFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SignalLoss => write!(f, "光纤载波信号持续丢失"),
            Self::SampleRateMismatch {
                configured,
                detected,
            } => write!(
                f,
                "外部光纤采样率失配：当前配置 {} Hz，检测到 {} Hz",
                configured.hz(),
                detected.hz()
            ),
            Self::ExcessiveJitter {
                jitter_ppm,
                limit_ppm,
            } => write!(
                f,
                "光纤时钟抖动超限：当前 {} ppm，上限 {} ppm",
                jitter_ppm, limit_ppm
            ),
            Self::CrcValidationFailed => write!(f, "光纤通道状态位校验持续失败"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpticalClockLockState {
    Unlocked,
    Acquiring {
        stable_frames: u32,
        required_frames: u32,
    },
    Locked {
        locked_rate: OpticalSampleRate,
        jitter_ppm: u32,
    },
    Holdover {
        last_locked_rate: OpticalSampleRate,
        missed_frames: u32,
        max_holdover_frames: u32,
    },
    Faulted {
        reason: OpticalClockFault,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OpticalClockSample {
    pub carrier_present: bool,
    pub detected_rate: Option<OpticalSampleRate>,
    pub jitter_ppm: u32,
    pub crc_valid: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpticalClockTransition {
    pub previous_state: OpticalClockLockState,
    pub current_state: OpticalClockLockState,
    pub output_muted: bool,
    pub diagnostics: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpticalClockLockMachine {
    source: OpticalClockSource,
    target_rate: OpticalSampleRate,
    required_lock_frames: u32,
    max_holdover_frames: u32,
    max_jitter_ppm: u32,
    state: OpticalClockLockState,
}

impl OpticalClockLockMachine {
    pub fn new(
        source: OpticalClockSource,
        target_rate: OpticalSampleRate,
        required_lock_frames: u32,
        max_holdover_frames: u32,
        max_jitter_ppm: u32,
    ) -> Self {
        let initial_state = match source {
            OpticalClockSource::Internal => OpticalClockLockState::Locked {
                locked_rate: target_rate,
                jitter_ppm: 0,
            },
            _ => OpticalClockLockState::Unlocked,
        };
        Self {
            source,
            target_rate,
            required_lock_frames: required_lock_frames.max(1),
            max_holdover_frames: max_holdover_frames.max(1),
            max_jitter_ppm,
            state: initial_state,
        }
    }

    pub fn state(&self) -> OpticalClockLockState {
        self.state
    }

    pub fn source(&self) -> OpticalClockSource {
        self.source
    }

    pub fn set_target_rate(&mut self, rate: OpticalSampleRate) {
        self.target_rate = rate;
        if self.source == OpticalClockSource::Internal {
            self.state = OpticalClockLockState::Locked {
                locked_rate: rate,
                jitter_ppm: 0,
            };
        } else {
            self.state = OpticalClockLockState::Unlocked;
        }
    }

    pub fn reset(&mut self) {
        self.state = match self.source {
            OpticalClockSource::Internal => OpticalClockLockState::Locked {
                locked_rate: self.target_rate,
                jitter_ppm: 0,
            },
            _ => OpticalClockLockState::Unlocked,
        };
    }

    pub fn tick(&mut self, sample: OpticalClockSample) -> OpticalClockTransition {
        let previous_state = self.state;
        let mut diagnostics = Vec::new();

        if self.source == OpticalClockSource::Internal {
            self.state = OpticalClockLockState::Locked {
                locked_rate: self.target_rate,
                jitter_ppm: 0,
            };
            return OpticalClockTransition {
                previous_state,
                current_state: self.state,
                output_muted: false,
                diagnostics,
            };
        }

        let fault_reason = self.classify_fault(sample);

        match (previous_state, fault_reason) {
            (OpticalClockLockState::Unlocked, None) => {
                if self.required_lock_frames <= 1 {
                    self.state = OpticalClockLockState::Locked {
                        locked_rate: self.target_rate,
                        jitter_ppm: sample.jitter_ppm,
                    };
                    diagnostics.push(format!(
                        "光纤时钟已在 {} Hz 稳定锁定",
                        self.target_rate.hz()
                    ));
                } else {
                    self.state = OpticalClockLockState::Acquiring {
                        stable_frames: 1,
                        required_frames: self.required_lock_frames,
                    };
                    diagnostics.push(format!(
                        "检测到光纤载波，正在捕获时钟（1/{} 帧）",
                        self.required_lock_frames
                    ));
                }
            }
            (OpticalClockLockState::Unlocked, Some(reason)) => {
                self.state = OpticalClockLockState::Unlocked;
                diagnostics.push(format!("光纤时钟尚未锁定：{}", reason));
            }
            (
                OpticalClockLockState::Acquiring {
                    stable_frames,
                    required_frames,
                },
                None,
            ) => {
                let next_frames = stable_frames.saturating_add(1);
                if next_frames >= required_frames {
                    self.state = OpticalClockLockState::Locked {
                        locked_rate: self.target_rate,
                        jitter_ppm: sample.jitter_ppm,
                    };
                    diagnostics.push(format!(
                        "光纤时钟已完成锁定（{} Hz，抖动 {} ppm）",
                        self.target_rate.hz(),
                        sample.jitter_ppm
                    ));
                } else {
                    self.state = OpticalClockLockState::Acquiring {
                        stable_frames: next_frames,
                        required_frames,
                    };
                    diagnostics.push(format!(
                        "光纤时钟同步推进（{}/{} 帧）",
                        next_frames, required_frames
                    ));
                }
            }
            (OpticalClockLockState::Acquiring { .. }, Some(reason)) => {
                self.state = OpticalClockLockState::Unlocked;
                diagnostics.push(format!("时钟捕获中断并退回未锁定：{}", reason));
            }
            (OpticalClockLockState::Locked { .. }, None) => {
                self.state = OpticalClockLockState::Locked {
                    locked_rate: self.target_rate,
                    jitter_ppm: sample.jitter_ppm,
                };
            }
            (
                OpticalClockLockState::Locked { locked_rate, .. },
                Some(OpticalClockFault::SampleRateMismatch {
                    configured,
                    detected,
                }),
            ) => {
                let reason = OpticalClockFault::SampleRateMismatch {
                    configured,
                    detected,
                };
                self.state = OpticalClockLockState::Faulted { reason };
                diagnostics.push(format!(
                    "已从 {} Hz 立即失锁并静音保护：{}",
                    locked_rate.hz(),
                    reason
                ));
            }
            (OpticalClockLockState::Locked { locked_rate, .. }, Some(reason)) => {
                self.state = OpticalClockLockState::Holdover {
                    last_locked_rate: locked_rate,
                    missed_frames: 1,
                    max_holdover_frames: self.max_holdover_frames,
                };
                diagnostics.push(format!(
                    "光纤时钟进入短暂保持状态（1/{} 帧）：{}",
                    self.max_holdover_frames, reason
                ));
            }
            (OpticalClockLockState::Holdover { .. }, None) => {
                self.state = OpticalClockLockState::Locked {
                    locked_rate: self.target_rate,
                    jitter_ppm: sample.jitter_ppm,
                };
                diagnostics.push(format!(
                    "光纤时钟已从保持状态恢复锁定（{} Hz）",
                    self.target_rate.hz()
                ));
            }
            (
                OpticalClockLockState::Holdover {
                    last_locked_rate,
                    missed_frames,
                    max_holdover_frames,
                },
                Some(reason),
            ) => {
                let next_missed = missed_frames.saturating_add(1);
                if next_missed >= max_holdover_frames {
                    self.state = OpticalClockLockState::Faulted { reason };
                    diagnostics.push(format!(
                        "光纤时钟保持超时（{}/{} 帧），触发失锁故障并静音：{}",
                        next_missed, max_holdover_frames, reason
                    ));
                } else {
                    self.state = OpticalClockLockState::Holdover {
                        last_locked_rate,
                        missed_frames: next_missed,
                        max_holdover_frames,
                    };
                    diagnostics.push(format!(
                        "光纤时钟持续保持（{}/{} 帧）：{}",
                        next_missed, max_holdover_frames, reason
                    ));
                }
            }
            (OpticalClockLockState::Faulted { reason }, _) => {
                self.state = OpticalClockLockState::Faulted { reason };
                diagnostics.push(format!(
                    "光纤时钟处于故障锁定保护，请先复位后重新捕获：{}",
                    reason
                ));
            }
        }

        let output_muted = matches!(
            self.state,
            OpticalClockLockState::Unlocked
                | OpticalClockLockState::Acquiring { .. }
                | OpticalClockLockState::Faulted { .. }
        );

        OpticalClockTransition {
            previous_state,
            current_state: self.state,
            output_muted,
            diagnostics,
        }
    }

    fn classify_fault(&self, sample: OpticalClockSample) -> Option<OpticalClockFault> {
        if !sample.carrier_present {
            return Some(OpticalClockFault::SignalLoss);
        }
        if !sample.crc_valid {
            return Some(OpticalClockFault::CrcValidationFailed);
        }
        if let Some(detected) = sample.detected_rate {
            if detected != self.target_rate {
                return Some(OpticalClockFault::SampleRateMismatch {
                    configured: self.target_rate,
                    detected,
                });
            }
        } else {
            return Some(OpticalClockFault::SignalLoss);
        }
        if sample.jitter_ppm > self.max_jitter_ppm {
            return Some(OpticalClockFault::ExcessiveJitter {
                jitter_ppm: sample.jitter_ppm,
                limit_ppm: self.max_jitter_ppm,
            });
        }
        None
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpticalMuxSnapshot {
    pub port_mode: OpticalPortMode,
    pub sample_rate: OpticalSampleRate,
    pub adat_mux_mode: Option<AdatMuxMode>,
    pub available_channel_count: u8,
    pub active_route_count: usize,
    pub degraded_route_count: usize,
    pub clock_state: OpticalClockLockState,
    pub encoded_channel_status: [u8; 5],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpticalChannelMuxController {
    port_mode: OpticalPortMode,
    sample_rate: OpticalSampleRate,
    routes: BTreeMap<u8, ChannelRouteBinding>,
    channel_status: Iec60958ChannelStatus,
    clock_machine: OpticalClockLockMachine,
}

impl OpticalChannelMuxController {
    pub fn new(
        port_mode: OpticalPortMode,
        sample_rate: OpticalSampleRate,
        clock_source: OpticalClockSource,
    ) -> Result<Self, OpticalMuxError> {
        let _ = compute_channel_capacity(port_mode, sample_rate)?;
        let channel_status = Iec60958ChannelStatus::default_daw_pcm(sample_rate);
        let clock_machine = OpticalClockLockMachine::new(clock_source, sample_rate, 3, 2, 50);
        Ok(Self {
            port_mode,
            sample_rate,
            routes: BTreeMap::new(),
            channel_status,
            clock_machine,
        })
    }

    pub fn port_mode(&self) -> OpticalPortMode {
        self.port_mode
    }

    pub fn sample_rate(&self) -> OpticalSampleRate {
        self.sample_rate
    }

    pub fn adat_mux_mode(&self) -> Option<AdatMuxMode> {
        match self.port_mode {
            OpticalPortMode::Spdif => None,
            OpticalPortMode::AdatLightpipe => AdatMuxMode::from_sample_rate(self.sample_rate).ok(),
        }
    }

    pub fn available_channel_count(&self) -> u8 {
        match compute_channel_capacity(self.port_mode, self.sample_rate) {
            Ok((count, _)) => count,
            Err(_) => 0,
        }
    }

    pub fn validate_requested_channels(
        &self,
        requested_channels: u8,
    ) -> Result<(), OpticalMuxError> {
        let available = self.available_channel_count();
        if requested_channels == 0 || requested_channels > available {
            return Err(OpticalMuxError::ChannelCountConflict {
                mode: self.port_mode,
                sample_rate: self.sample_rate,
                requested_channels,
                available_channels: available,
            });
        }
        Ok(())
    }

    pub fn bind_channel(
        &mut self,
        logical_channel: u8,
        route_id: &str,
    ) -> Result<Vec<u8>, OpticalMuxError> {
        if route_id.trim().is_empty() {
            return Err(OpticalMuxError::EmptyRouteIdentifier { logical_channel });
        }
        let max_supported = match self.port_mode {
            OpticalPortMode::Spdif => SPDIF_CHANNEL_COUNT,
            OpticalPortMode::AdatLightpipe => MAX_ADAT_PHYSICAL_SLOTS,
        };
        if logical_channel == 0 || logical_channel > max_supported {
            return Err(OpticalMuxError::ChannelOutOfRange {
                logical_channel,
                max_supported,
            });
        }
        let available = self.available_channel_count();
        if logical_channel > available {
            return Err(OpticalMuxError::ChannelCountConflict {
                mode: self.port_mode,
                sample_rate: self.sample_rate,
                requested_channels: logical_channel,
                available_channels: available,
            });
        }
        let slots = physical_slots_for_channel(self.port_mode, self.sample_rate, logical_channel)?;
        self.routes.insert(
            logical_channel,
            ChannelRouteBinding {
                logical_channel,
                route_id: route_id.to_string(),
                active: true,
                physical_slots: slots.clone(),
            },
        );
        Ok(slots)
    }

    pub fn switch_port_mode(
        &mut self,
        new_mode: OpticalPortMode,
    ) -> Result<ChannelRemapReport, OpticalMuxError> {
        let (available_count, adat_mux_mode) =
            compute_channel_capacity(new_mode, self.sample_rate)?;
        self.port_mode = new_mode;
        Ok(self.remap_routes(available_count, adat_mux_mode))
    }

    pub fn set_sample_rate(
        &mut self,
        new_rate: OpticalSampleRate,
    ) -> Result<ChannelRemapReport, OpticalMuxError> {
        let (available_count, adat_mux_mode) = compute_channel_capacity(self.port_mode, new_rate)?;
        self.sample_rate = new_rate;
        self.channel_status.sample_rate = Some(new_rate);
        self.clock_machine.set_target_rate(new_rate);
        Ok(self.remap_routes(available_count, adat_mux_mode))
    }

    pub fn update_channel_status(
        &mut self,
        status: Iec60958ChannelStatus,
    ) -> Result<[u8; 5], OpticalMuxError> {
        let encoded = status.encode()?;
        self.channel_status = status;
        Ok(encoded)
    }

    pub fn process_clock_sample(&mut self, sample: OpticalClockSample) -> OpticalClockTransition {
        self.clock_machine.tick(sample)
    }

    pub fn reset_clock_lock(&mut self) {
        self.clock_machine.reset();
    }

    pub fn route_bindings(&self) -> &BTreeMap<u8, ChannelRouteBinding> {
        &self.routes
    }

    pub fn snapshot(&self) -> Result<OpticalMuxSnapshot, OpticalMuxError> {
        let encoded_channel_status = self.channel_status.encode()?;
        let active_route_count = self.routes.values().filter(|item| item.active).count();
        let degraded_route_count = self.routes.values().filter(|item| !item.active).count();
        Ok(OpticalMuxSnapshot {
            port_mode: self.port_mode,
            sample_rate: self.sample_rate,
            adat_mux_mode: self.adat_mux_mode(),
            available_channel_count: self.available_channel_count(),
            active_route_count,
            degraded_route_count,
            clock_state: self.clock_machine.state(),
            encoded_channel_status,
        })
    }

    fn remap_routes(
        &mut self,
        available_count: u8,
        adat_mux_mode: Option<AdatMuxMode>,
    ) -> ChannelRemapReport {
        let mut active_mappings = BTreeMap::new();
        let mut degraded_channels = BTreeSet::new();
        let mut restored_channels = BTreeSet::new();
        let mut alerts = Vec::new();

        for (&logical_channel, binding) in &mut self.routes {
            let was_active = binding.active;
            let previous_slots = binding.physical_slots.clone();

            if logical_channel <= available_count {
                let new_slots = match physical_slots_for_channel(
                    self.port_mode,
                    self.sample_rate,
                    logical_channel,
                ) {
                    Ok(slots) => slots,
                    Err(_) => Vec::new(),
                };
                binding.active = true;
                binding.physical_slots = new_slots.clone();
                active_mappings.insert(logical_channel, new_slots);
                if !was_active {
                    restored_channels.insert(logical_channel);
                }
            } else {
                binding.active = false;
                binding.physical_slots.clear();
                degraded_channels.insert(logical_channel);
                if was_active {
                    let mode_desc = match adat_mux_mode {
                        Some(mux) => mux.label_zh(),
                        None => self.port_mode.label_zh(),
                    };
                    alerts.push(ChannelDegradationAlert {
                        logical_channel,
                        route_id: binding.route_id.clone(),
                        previous_slots,
                        reason: format!(
                            "切换至 {}（{} Hz）后可用通道上限为 {}，逻辑通道 {}（{}）已降级静默",
                            mode_desc,
                            self.sample_rate.hz(),
                            available_count,
                            logical_channel,
                            binding.route_id
                        ),
                    });
                }
            }
        }

        ChannelRemapReport {
            port_mode: self.port_mode,
            sample_rate: self.sample_rate,
            adat_mux_mode,
            available_channel_count: available_count,
            active_mappings,
            degraded_channels,
            restored_channels,
            alerts,
        }
    }
}

pub fn compute_channel_capacity(
    mode: OpticalPortMode,
    sample_rate: OpticalSampleRate,
) -> Result<(u8, Option<AdatMuxMode>), OpticalMuxError> {
    match mode {
        OpticalPortMode::Spdif => Ok((SPDIF_CHANNEL_COUNT, None)),
        OpticalPortMode::AdatLightpipe => {
            let mux = AdatMuxMode::from_sample_rate(sample_rate)?;
            Ok((mux.active_channels(), Some(mux)))
        }
    }
}

pub fn physical_slots_for_channel(
    mode: OpticalPortMode,
    sample_rate: OpticalSampleRate,
    logical_channel: u8,
) -> Result<Vec<u8>, OpticalMuxError> {
    let (available_count, adat_mux_mode) = compute_channel_capacity(mode, sample_rate)?;
    if logical_channel == 0 || logical_channel > available_count {
        return Err(OpticalMuxError::ChannelCountConflict {
            mode,
            sample_rate,
            requested_channels: logical_channel,
            available_channels: available_count,
        });
    }
    match adat_mux_mode {
        None => Ok(vec![logical_channel]),
        Some(mux) => {
            let width = mux.slots_per_channel();
            let start = (logical_channel - 1) * width + 1;
            let end = start + width - 1;
            Ok((start..=end).collect())
        }
    }
}

#[cfg(test)]
mod tests;
