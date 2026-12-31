use std::collections::BTreeSet;
use std::error::Error;
use std::f64::consts::FRAC_PI_2;
use std::fmt;

const SCHEMA_VERSION: u32 = 1;
const MIN_BPM: f64 = 20.0;
const MAX_BPM: f64 = 400.0;
const MIN_GAIN_DB: f64 = -60.0;
const MAX_GAIN_DB: f64 = 6.0;
const MAX_COUNT_IN_BARS: u8 = 8;
const MAX_NUMERATOR: u8 = 32;
const MAX_PRE_ROLL_MS: f64 = 5000.0;
const MAX_LATENCY_OFFSET_ABS_MS: f64 = 500.0;
const MAX_CHANNEL_INDEX: u16 = 64;
const MAX_ID_LEN: usize = 64;
const MAX_ROUTES: usize = 8;

#[derive(Clone, Debug, PartialEq)]
pub enum MetronomeClickError {
    EmptyConfigId,
    InvalidConfigId,
    EmptyOutputBus,
    InvalidOutputBus,
    InvalidTimeSignature {
        numerator: u8,
        denominator: u8,
    },
    InvalidSubdivision {
        value: u8,
    },
    InvalidTempoBpm,
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    EmptyAccentPattern,
    AccentPatternLengthMismatch {
        required: usize,
        actual: usize,
    },
    AccentPatternAllSilent,
    InvalidCountInBars {
        bars: u8,
    },
    InvalidGainDb {
        label: &'static str,
        value_db: f64,
    },
    InvalidPan {
        value: f64,
    },
    InvalidPreRollMs {
        value_ms: f64,
    },
    InvalidLatencyOffsetMs {
        value_ms: f64,
    },
    InvalidChannelPair {
        left_channel: u16,
        right_channel: u16,
    },
    InvalidCueRouteConfig,
    DuplicateOutputRoute {
        bus_id: String,
    },
    EmptyOutputRoutes,
    TooManyOutputRoutes {
        count: usize,
    },
    NoActiveOutputRoute,
    InvalidRouteMixGainDb {
        bus_id: String,
        value_db: f64,
    },
    UnsupportedSchemaVersion {
        version: u32,
    },
    InvalidSerializationFormat,
}

impl fmt::Display for MetronomeClickError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyConfigId => write!(f, "节拍器配置标识不能为空"),
            Self::InvalidConfigId => write!(
                f,
                "节拍器配置标识仅允许小写字母、数字、下划线或连字符，且须以字母或数字开头"
            ),
            Self::EmptyOutputBus => write!(f, "输出路由总线标识不能为空"),
            Self::InvalidOutputBus => write!(f, "输出路由总线标识包含非法字符或超出长度限制"),
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => write!(
                f,
                "拍号 {numerator}/{denominator} 无效：分子须在 1..={MAX_NUMERATOR} 之间，分母须为 1、2、4、8、16 或 32"
            ),
            Self::InvalidSubdivision { value } => {
                write!(f, "细分倍频值 {value} 无效：仅支持 1、2、3、4、6 或 8")
            }
            Self::InvalidTempoBpm => {
                write!(
                    f,
                    "速度 BPM 无效：须为有限数值且位于 {MIN_BPM:.1}..={MAX_BPM:.1} 之间"
                )
            }
            Self::InvalidSampleRate { sample_rate_hz } => write!(
                f,
                "采样率 {sample_rate_hz} Hz 无效：仅支持 44100、48000、88200、96000 或 192000 Hz"
            ),
            Self::EmptyAccentPattern => write!(f, "拍型重音序列不能为空"),
            Self::AccentPatternLengthMismatch { required, actual } => write!(
                f,
                "拍型重音长度不匹配：拍号要求 {required} 拍，实际提供 {actual} 拍"
            ),
            Self::AccentPatternAllSilent => write!(f, "拍型重音序列不能全部为静音"),
            Self::InvalidCountInBars { bars } => {
                write!(
                    f,
                    "预备拍小节数 {bars} 无效：须在 0..={MAX_COUNT_IN_BARS} 之间"
                )
            }
            Self::InvalidGainDb { label, value_db } => write!(
                f,
                "{label}增益 {value_db:.2} dB 超出范围：须为有限数值且位于 {MIN_GAIN_DB:.1}..={MAX_GAIN_DB:.1} dB 之间"
            ),
            Self::InvalidPan { value } => {
                write!(
                    f,
                    "声像位置 {value:.2} 超出范围：须为有限数值且位于 -1.0..=1.0 之间"
                )
            }
            Self::InvalidPreRollMs { value_ms } => write!(
                f,
                "预卷提前量 {value_ms:.2} ms 超出范围：须为有限数值且位于 0.0..={MAX_PRE_ROLL_MS:.1} ms 之间"
            ),
            Self::InvalidLatencyOffsetMs { value_ms } => write!(
                f,
                "输出延迟补偿 {value_ms:.2} ms 超出范围：须为有限数值且位于 -{MAX_LATENCY_OFFSET_ABS_MS:.1}..={MAX_LATENCY_OFFSET_ABS_MS:.1} ms 之间"
            ),
            Self::InvalidChannelPair {
                left_channel,
                right_channel,
            } => write!(
                f,
                "输出声道对 ({left_channel}, {right_channel}) 无效：声道号须在 1..={MAX_CHANNEL_INDEX} 之间且右声道须大于左声道"
            ),
            Self::InvalidCueRouteConfig => {
                write!(f, "启用独立提示音总线时，目标总线标识不能与主总线相同")
            }
            Self::DuplicateOutputRoute { bus_id } => {
                write!(f, "输出路由总线 {bus_id} 重复")
            }
            Self::EmptyOutputRoutes => write!(f, "至少需要一条有效的输出路由"),
            Self::TooManyOutputRoutes { count } => {
                write!(f, "输出路由数量 {count} 超出上限 {MAX_ROUTES}")
            }
            Self::NoActiveOutputRoute => {
                write!(f, "所有输出路由均已静音，至少需要保留一条激活路由")
            }
            Self::InvalidRouteMixGainDb { bus_id, value_db } => write!(
                f,
                "输出路由 {bus_id} 的电平 {value_db:.2} dB 超出范围：须为有限数值且位于 {MIN_GAIN_DB:.1}..={MAX_GAIN_DB:.1} dB 之间"
            ),
            Self::UnsupportedSchemaVersion { version } => {
                write!(f, "不支持的节拍器配置结构版本：{version}")
            }
            Self::InvalidSerializationFormat => {
                write!(f, "节拍器配置文本格式无效或字段缺失")
            }
        }
    }
}

impl Error for MetronomeClickError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClickAccentLevel {
    Mute,
    Ghost,
    Normal,
    Secondary,
    Downbeat,
}

impl ClickAccentLevel {
    pub fn code(self) -> &'static str {
        match self {
            Self::Mute => "mute",
            Self::Ghost => "ghost",
            Self::Normal => "normal",
            Self::Secondary => "secondary",
            Self::Downbeat => "downbeat",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "mute" => Some(Self::Mute),
            "ghost" => Some(Self::Ghost),
            "normal" => Some(Self::Normal),
            "secondary" => Some(Self::Secondary),
            "downbeat" => Some(Self::Downbeat),
            _ => None,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Mute => "静音",
            Self::Ghost => "幽灵音",
            Self::Normal => "常规拍",
            Self::Secondary => "次强拍",
            Self::Downbeat => "强拍",
        }
    }

    pub fn default_velocity(self) -> u8 {
        match self {
            Self::Mute => 0,
            Self::Ghost => 38,
            Self::Normal => 88,
            Self::Secondary => 108,
            Self::Downbeat => 127,
        }
    }

    pub fn default_gain_offset_db(self) -> f64 {
        match self {
            Self::Mute => MIN_GAIN_DB,
            Self::Ghost => -10.0,
            Self::Normal => 0.0,
            Self::Secondary => 2.5,
            Self::Downbeat => 4.5,
        }
    }

    pub fn is_audible(self) -> bool {
        !matches!(self, Self::Mute)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClickTimbrePreset {
    Woodblock,
    DigitalBeep,
    Cowbell,
    Rimshot,
    Marimba,
    CustomSample,
}

impl ClickTimbrePreset {
    pub fn code(self) -> &'static str {
        match self {
            Self::Woodblock => "woodblock",
            Self::DigitalBeep => "digital_beep",
            Self::Cowbell => "cowbell",
            Self::Rimshot => "rimshot",
            Self::Marimba => "marimba",
            Self::CustomSample => "custom_sample",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "woodblock" => Some(Self::Woodblock),
            "digital_beep" => Some(Self::DigitalBeep),
            "cowbell" => Some(Self::Cowbell),
            "rimshot" => Some(Self::Rimshot),
            "marimba" => Some(Self::Marimba),
            "custom_sample" => Some(Self::CustomSample),
            _ => None,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Woodblock => "木鱼",
            Self::DigitalBeep => "电子滴声",
            Self::Cowbell => "牛铃",
            Self::Rimshot => "边击",
            Self::Marimba => "马林巴",
            Self::CustomSample => "自定义采样",
        }
    }

    pub fn base_frequency_hz(self, accent: ClickAccentLevel) -> f64 {
        let base = match self {
            Self::Woodblock => 1000.0,
            Self::DigitalBeep => 1200.0,
            Self::Cowbell => 620.0,
            Self::Rimshot => 880.0,
            Self::Marimba => 523.25,
            Self::CustomSample => 440.0,
        };
        match accent {
            ClickAccentLevel::Mute => 0.0,
            ClickAccentLevel::Ghost => base * 0.8,
            ClickAccentLevel::Normal => base,
            ClickAccentLevel::Secondary => base * 1.25,
            ClickAccentLevel::Downbeat => base * 1.5,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CountInMode {
    Disabled,
    RecordOnly,
    AlwaysOnPlayAndRecord,
    SmartPickup,
}

impl CountInMode {
    pub fn code(self) -> &'static str {
        match self {
            Self::Disabled => "disabled",
            Self::RecordOnly => "record_only",
            Self::AlwaysOnPlayAndRecord => "always",
            Self::SmartPickup => "smart_pickup",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "disabled" => Some(Self::Disabled),
            "record_only" => Some(Self::RecordOnly),
            "always" => Some(Self::AlwaysOnPlayAndRecord),
            "smart_pickup" => Some(Self::SmartPickup),
            _ => None,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Disabled => "关闭",
            Self::RecordOnly => "仅录音",
            Self::AlwaysOnPlayAndRecord => "播放与录音",
            Self::SmartPickup => "智能拾取",
        }
    }

    pub fn applies_to_playback(self) -> bool {
        matches!(self, Self::AlwaysOnPlayAndRecord)
    }

    pub fn applies_to_record(self) -> bool {
        !matches!(self, Self::Disabled)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CountInTriggerPolicy {
    FromTransportStart,
    FromPunchInPoint,
    FromLoopStart,
}

impl CountInTriggerPolicy {
    pub fn code(self) -> &'static str {
        match self {
            Self::FromTransportStart => "transport_start",
            Self::FromPunchInPoint => "punch_in",
            Self::FromLoopStart => "loop_start",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "transport_start" => Some(Self::FromTransportStart),
            "punch_in" => Some(Self::FromPunchInPoint),
            "loop_start" => Some(Self::FromLoopStart),
            _ => None,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::FromTransportStart => "从走带起点",
            Self::FromPunchInPoint => "从切入录音点",
            Self::FromLoopStart => "从循环起点",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MetronomeOutputKind {
    MainMonitor,
    HeadphoneCue,
    ExternalClickBus,
    HardwareAudioOut,
    MidiClockOut,
}

impl MetronomeOutputKind {
    pub fn code(self) -> &'static str {
        match self {
            Self::MainMonitor => "main_monitor",
            Self::HeadphoneCue => "headphone_cue",
            Self::ExternalClickBus => "external_click_bus",
            Self::HardwareAudioOut => "hardware_audio_out",
            Self::MidiClockOut => "midi_clock_out",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "main_monitor" => Some(Self::MainMonitor),
            "headphone_cue" => Some(Self::HeadphoneCue),
            "external_click_bus" => Some(Self::ExternalClickBus),
            "hardware_audio_out" => Some(Self::HardwareAudioOut),
            "midi_clock_out" => Some(Self::MidiClockOut),
            _ => None,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::MainMonitor => "主监听",
            Self::HeadphoneCue => "耳机返听",
            Self::ExternalClickBus => "独立节拍总线",
            Self::HardwareAudioOut => "硬件音频输出",
            Self::MidiClockOut => "MIDI 时钟输出",
        }
    }

    pub fn requires_audio_channels(self) -> bool {
        !matches!(self, Self::MidiClockOut)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChannelMode {
    Mono,
    StereoPair,
    DualMono,
}

impl ChannelMode {
    pub fn code(self) -> &'static str {
        match self {
            Self::Mono => "mono",
            Self::StereoPair => "stereo_pair",
            Self::DualMono => "dual_mono",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "mono" => Some(Self::Mono),
            "stereo_pair" => Some(Self::StereoPair),
            "dual_mono" => Some(Self::DualMono),
            _ => None,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Mono => "单声道",
            Self::StereoPair => "立体声对",
            Self::DualMono => "双单声道",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaybackState {
    Stopped,
    CountIn,
    Playing,
    Recording,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl TimeSignature {
    pub fn new(numerator: u8, denominator: u8) -> Result<Self, MetronomeClickError> {
        let valid_denom = matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if numerator == 0 || numerator > MAX_NUMERATOR || !valid_denom {
            return Err(MetronomeClickError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn beats_per_bar(self) -> u8 {
        self.numerator
    }

    pub fn beat_unit_multiplier(self) -> f64 {
        4.0 / f64::from(self.denominator)
    }

    pub fn default_accent_pattern(self) -> Vec<ClickAccentLevel> {
        let count = usize::from(self.numerator);
        if count == 0 {
            return Vec::new();
        }
        let mut pattern = vec![ClickAccentLevel::Normal; count];
        pattern[0] = ClickAccentLevel::Downbeat;
        match (self.numerator, self.denominator) {
            (4, _) => {
                pattern[2] = ClickAccentLevel::Secondary;
            }
            (5, _) => {
                pattern[3] = ClickAccentLevel::Secondary;
            }
            (6, 8) | (9, 8) | (12, 8) => {
                for (idx, level) in pattern.iter_mut().enumerate().skip(1) {
                    if idx % 3 == 0 {
                        *level = ClickAccentLevel::Secondary;
                    } else {
                        *level = ClickAccentLevel::Ghost;
                    }
                }
            }
            (7, 8) => {
                pattern[2] = ClickAccentLevel::Ghost;
                pattern[4] = ClickAccentLevel::Secondary;
                pattern[5] = ClickAccentLevel::Ghost;
                pattern[6] = ClickAccentLevel::Ghost;
            }
            _ => {}
        }
        pattern
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ClickAccentProfile {
    pub pattern: Vec<ClickAccentLevel>,
    pub subdivision: u8,
    pub accent_gain_db: f64,
    pub normal_gain_db: f64,
    pub subdivision_gain_db: f64,
    pub timbre: ClickTimbrePreset,
}

impl ClickAccentProfile {
    pub fn default_for_time_signature(ts: TimeSignature) -> Self {
        Self {
            pattern: ts.default_accent_pattern(),
            subdivision: 1,
            accent_gain_db: 0.0,
            normal_gain_db: -4.5,
            subdivision_gain_db: -12.0,
            timbre: ClickTimbrePreset::Woodblock,
        }
    }

    pub fn validate(&self, ts: TimeSignature) -> Result<(), MetronomeClickError> {
        if self.pattern.is_empty() {
            return Err(MetronomeClickError::EmptyAccentPattern);
        }
        let required = usize::from(ts.beats_per_bar());
        if self.pattern.len() != required {
            return Err(MetronomeClickError::AccentPatternLengthMismatch {
                required,
                actual: self.pattern.len(),
            });
        }
        if !self.pattern.iter().any(|level| level.is_audible()) {
            return Err(MetronomeClickError::AccentPatternAllSilent);
        }
        if !matches!(self.subdivision, 1 | 2 | 3 | 4 | 6 | 8) {
            return Err(MetronomeClickError::InvalidSubdivision {
                value: self.subdivision,
            });
        }
        validate_gain_db("重拍", self.accent_gain_db)?;
        validate_gain_db("常规拍", self.normal_gain_db)?;
        validate_gain_db("细分拍", self.subdivision_gain_db)?;
        Ok(())
    }

    pub fn accent_for_beat(&self, beat_index: usize) -> Option<ClickAccentLevel> {
        self.pattern.get(beat_index).copied()
    }

    pub fn total_events_per_bar(&self) -> usize {
        self.pattern
            .len()
            .saturating_mul(usize::from(self.subdivision))
    }

    pub fn effective_event_gain_db(&self, beat_index: usize, sub_index: u8) -> Option<f64> {
        if sub_index >= self.subdivision {
            return None;
        }
        let accent = self.accent_for_beat(beat_index)?;
        if !accent.is_audible() {
            return Some(MIN_GAIN_DB);
        }
        if sub_index > 0 {
            return Some(self.subdivision_gain_db);
        }
        let value = match accent {
            ClickAccentLevel::Downbeat | ClickAccentLevel::Secondary => self.accent_gain_db,
            ClickAccentLevel::Normal => self.normal_gain_db,
            ClickAccentLevel::Ghost => (self.normal_gain_db - 6.0).max(MIN_GAIN_DB),
            ClickAccentLevel::Mute => MIN_GAIN_DB,
        };
        Some(value)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct CountInSpec {
    pub mode: CountInMode,
    pub bars: u8,
    pub trigger: CountInTriggerPolicy,
    pub pre_roll_ms: f64,
    pub include_subdivision: bool,
    pub lead_in_downbeat_only: bool,
}

impl Default for CountInSpec {
    fn default() -> Self {
        Self {
            mode: CountInMode::RecordOnly,
            bars: 1,
            trigger: CountInTriggerPolicy::FromTransportStart,
            pre_roll_ms: 0.0,
            include_subdivision: false,
            lead_in_downbeat_only: false,
        }
    }
}

impl CountInSpec {
    pub fn validate(&self) -> Result<(), MetronomeClickError> {
        if self.bars > MAX_COUNT_IN_BARS {
            return Err(MetronomeClickError::InvalidCountInBars { bars: self.bars });
        }
        if !self.pre_roll_ms.is_finite()
            || self.pre_roll_ms < 0.0
            || self.pre_roll_ms > MAX_PRE_ROLL_MS
        {
            return Err(MetronomeClickError::InvalidPreRollMs {
                value_ms: self.pre_roll_ms,
            });
        }
        Ok(())
    }

    pub fn total_count_in_beats(&self, ts: TimeSignature) -> u32 {
        if matches!(self.mode, CountInMode::Disabled) || self.bars == 0 {
            return 0;
        }
        u32::from(self.bars) * u32::from(ts.beats_per_bar())
    }

    pub fn total_count_in_duration_ms(
        &self,
        ts: TimeSignature,
        bpm: f64,
    ) -> Result<f64, MetronomeClickError> {
        validate_bpm(bpm)?;
        let beats = f64::from(self.total_count_in_beats(ts));
        let beat_ms = (60_000.0 / bpm) * ts.beat_unit_multiplier();
        Ok(beats * beat_ms)
    }

    pub fn is_active_for(&self, state: PlaybackState) -> bool {
        if self.bars == 0 {
            return false;
        }
        match state {
            PlaybackState::Stopped => false,
            PlaybackState::CountIn => !matches!(self.mode, CountInMode::Disabled),
            PlaybackState::Playing => self.mode.applies_to_playback(),
            PlaybackState::Recording => self.mode.applies_to_record(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ClickOutputRoute {
    pub bus_id: String,
    pub kind: MetronomeOutputKind,
    pub channel_mode: ChannelMode,
    pub left_channel: u16,
    pub right_channel: u16,
    pub gain_db: f64,
    pub pan: f64,
    pub muted: bool,
    pub latency_offset_ms: f64,
    pub separate_from_main: bool,
}

impl ClickOutputRoute {
    pub fn validate(&self, main_bus_id: &str) -> Result<(), MetronomeClickError> {
        validate_bus_id(&self.bus_id)?;
        if !self.gain_db.is_finite() || self.gain_db < MIN_GAIN_DB || self.gain_db > MAX_GAIN_DB {
            return Err(MetronomeClickError::InvalidRouteMixGainDb {
                bus_id: self.bus_id.clone(),
                value_db: self.gain_db,
            });
        }
        if !self.pan.is_finite() || self.pan < -1.0 || self.pan > 1.0 {
            return Err(MetronomeClickError::InvalidPan { value: self.pan });
        }
        if !self.latency_offset_ms.is_finite()
            || self.latency_offset_ms < -MAX_LATENCY_OFFSET_ABS_MS
            || self.latency_offset_ms > MAX_LATENCY_OFFSET_ABS_MS
        {
            return Err(MetronomeClickError::InvalidLatencyOffsetMs {
                value_ms: self.latency_offset_ms,
            });
        }
        if self.kind.requires_audio_channels() {
            match self.channel_mode {
                ChannelMode::Mono => {
                    if self.left_channel == 0 || self.left_channel > MAX_CHANNEL_INDEX {
                        return Err(MetronomeClickError::InvalidChannelPair {
                            left_channel: self.left_channel,
                            right_channel: self.right_channel,
                        });
                    }
                }
                ChannelMode::StereoPair | ChannelMode::DualMono => {
                    if self.left_channel == 0
                        || self.right_channel > MAX_CHANNEL_INDEX
                        || self.right_channel <= self.left_channel
                    {
                        return Err(MetronomeClickError::InvalidChannelPair {
                            left_channel: self.left_channel,
                            right_channel: self.right_channel,
                        });
                    }
                }
            }
        }
        if self.separate_from_main && self.bus_id == main_bus_id {
            return Err(MetronomeClickError::InvalidCueRouteConfig);
        }
        Ok(())
    }

    pub fn stereo_linear_gains(&self) -> (f64, f64) {
        if self.muted {
            return (0.0, 0.0);
        }
        let lin = db_to_linear(self.gain_db);
        match self.channel_mode {
            ChannelMode::Mono | ChannelMode::DualMono => (lin, lin),
            ChannelMode::StereoPair => {
                let norm = (self.pan.clamp(-1.0, 1.0) + 1.0) * 0.5;
                let angle = norm * FRAC_PI_2;
                (lin * angle.cos(), lin * angle.sin())
            }
        }
    }

    pub fn latency_offset_samples(&self, sample_rate_hz: u32) -> Result<i64, MetronomeClickError> {
        validate_sample_rate(sample_rate_hz)?;
        if !self.latency_offset_ms.is_finite()
            || self.latency_offset_ms < -MAX_LATENCY_OFFSET_ABS_MS
            || self.latency_offset_ms > MAX_LATENCY_OFFSET_ABS_MS
        {
            return Err(MetronomeClickError::InvalidLatencyOffsetMs {
                value_ms: self.latency_offset_ms,
            });
        }
        Ok((self.latency_offset_ms * 0.001 * f64::from(sample_rate_hz)).round() as i64)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ScheduledClickEvent {
    pub bar_index: u32,
    pub beat_index: u8,
    pub subdivision_index: u8,
    pub accent: ClickAccentLevel,
    pub is_count_in: bool,
    pub sample_offset: u64,
    pub gain_db: f64,
    pub velocity: u8,
    pub frequency_hz: f64,
}

impl ScheduledClickEvent {
    pub fn linear_gain(&self) -> f64 {
        if !self.accent.is_audible() {
            return 0.0;
        }
        db_to_linear(self.gain_db)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct MetronomeClickSpec {
    pub schema_version: u32,
    pub config_id: String,
    pub enabled: bool,
    pub tempo_bpm: f64,
    pub sample_rate_hz: u32,
    pub time_signature: TimeSignature,
    pub accent_profile: ClickAccentProfile,
    pub count_in: CountInSpec,
    pub main_bus_id: String,
    pub routes: Vec<ClickOutputRoute>,
}

impl MetronomeClickSpec {
    pub fn default_studio() -> Self {
        let ts = TimeSignature {
            numerator: 4,
            denominator: 4,
        };
        Self {
            schema_version: SCHEMA_VERSION,
            config_id: "default_studio_click".to_string(),
            enabled: true,
            tempo_bpm: 120.0,
            sample_rate_hz: 48_000,
            time_signature: ts,
            accent_profile: ClickAccentProfile::default_for_time_signature(ts),
            count_in: CountInSpec::default(),
            main_bus_id: "main_out".to_string(),
            routes: vec![ClickOutputRoute {
                bus_id: "main_out".to_string(),
                kind: MetronomeOutputKind::MainMonitor,
                channel_mode: ChannelMode::StereoPair,
                left_channel: 1,
                right_channel: 2,
                gain_db: 0.0,
                pan: 0.0,
                muted: false,
                latency_offset_ms: 0.0,
                separate_from_main: false,
            }],
        }
    }

    pub fn validate(&self) -> Result<(), MetronomeClickError> {
        if self.schema_version != SCHEMA_VERSION {
            return Err(MetronomeClickError::UnsupportedSchemaVersion {
                version: self.schema_version,
            });
        }
        validate_config_id(&self.config_id)?;
        validate_bpm(self.tempo_bpm)?;
        validate_sample_rate(self.sample_rate_hz)?;
        let ts = TimeSignature::new(
            self.time_signature.numerator,
            self.time_signature.denominator,
        )?;
        self.accent_profile.validate(ts)?;
        self.count_in.validate()?;
        validate_bus_id(&self.main_bus_id)?;
        if self.routes.is_empty() {
            return Err(MetronomeClickError::EmptyOutputRoutes);
        }
        if self.routes.len() > MAX_ROUTES {
            return Err(MetronomeClickError::TooManyOutputRoutes {
                count: self.routes.len(),
            });
        }
        let mut seen = BTreeSet::new();
        let mut active_count = 0usize;
        for route in &self.routes {
            route.validate(&self.main_bus_id)?;
            if !seen.insert(route.bus_id.as_str()) {
                return Err(MetronomeClickError::DuplicateOutputRoute {
                    bus_id: route.bus_id.clone(),
                });
            }
            if !route.muted {
                active_count += 1;
            }
        }
        if active_count == 0 {
            return Err(MetronomeClickError::NoActiveOutputRoute);
        }
        Ok(())
    }

    pub fn beat_duration_samples(&self) -> Result<f64, MetronomeClickError> {
        validate_bpm(self.tempo_bpm)?;
        validate_sample_rate(self.sample_rate_hz)?;
        let ts = TimeSignature::new(
            self.time_signature.numerator,
            self.time_signature.denominator,
        )?;
        let beat_seconds = (60.0 / self.tempo_bpm) * ts.beat_unit_multiplier();
        Ok(beat_seconds * f64::from(self.sample_rate_hz))
    }

    pub fn bar_duration_samples(&self) -> Result<f64, MetronomeClickError> {
        let beat_samples = self.beat_duration_samples()?;
        Ok(beat_samples * f64::from(self.time_signature.beats_per_bar()))
    }

    pub fn active_routes(&self) -> Vec<&ClickOutputRoute> {
        self.routes.iter().filter(|route| !route.muted).collect()
    }

    pub fn build_bar_schedule(
        &self,
        bar_index: u32,
    ) -> Result<Vec<ScheduledClickEvent>, MetronomeClickError> {
        self.validate()?;
        self.build_bar_events(bar_index, false, 0, self.accent_profile.subdivision, false)
    }

    pub fn build_count_in_schedule(&self) -> Result<Vec<ScheduledClickEvent>, MetronomeClickError> {
        self.validate()?;
        if matches!(self.count_in.mode, CountInMode::Disabled) || self.count_in.bars == 0 {
            return Ok(Vec::new());
        }
        let bar_samples = self.bar_duration_samples()?;
        let sub = if self.count_in.include_subdivision {
            self.accent_profile.subdivision
        } else {
            1
        };
        let mut events = Vec::new();
        for bar in 0..u32::from(self.count_in.bars) {
            let base_offset = (f64::from(bar) * bar_samples).round() as u64;
            let mut bar_events = self.build_bar_events(
                bar,
                true,
                base_offset,
                sub,
                self.count_in.lead_in_downbeat_only,
            )?;
            events.append(&mut bar_events);
        }
        Ok(events)
    }

    fn build_bar_events(
        &self,
        bar_index: u32,
        is_count_in: bool,
        base_offset: u64,
        subdivision: u8,
        downbeat_only: bool,
    ) -> Result<Vec<ScheduledClickEvent>, MetronomeClickError> {
        let beat_samples = self.beat_duration_samples()?;
        let sub_samples = beat_samples / f64::from(subdivision);
        let mut events = Vec::new();
        for (beat_idx, accent) in self.accent_profile.pattern.iter().copied().enumerate() {
            if !accent.is_audible() {
                continue;
            }
            if downbeat_only && beat_idx > 0 {
                continue;
            }
            for sub_idx in 0..subdivision {
                if downbeat_only && sub_idx > 0 {
                    continue;
                }
                let offset_in_bar = (beat_idx as f64 * beat_samples
                    + f64::from(sub_idx) * sub_samples)
                    .round() as u64;
                let gain_db = match self
                    .accent_profile
                    .effective_event_gain_db(beat_idx, sub_idx)
                {
                    Some(val) => val,
                    None => self.accent_profile.subdivision_gain_db,
                };
                let event_accent = if sub_idx == 0 {
                    accent
                } else {
                    ClickAccentLevel::Ghost
                };
                events.push(ScheduledClickEvent {
                    bar_index,
                    beat_index: beat_idx as u8,
                    subdivision_index: sub_idx,
                    accent: event_accent,
                    is_count_in,
                    sample_offset: base_offset.saturating_add(offset_in_bar),
                    gain_db,
                    velocity: event_accent.default_velocity(),
                    frequency_hz: self.accent_profile.timbre.base_frequency_hz(event_accent),
                });
            }
        }
        Ok(events)
    }

    pub fn to_kv_string(&self) -> String {
        let pattern_csv = self
            .accent_profile
            .pattern
            .iter()
            .map(|level| level.code())
            .collect::<Vec<_>>()
            .join(",");
        let routes_csv = self
            .routes
            .iter()
            .map(|route| {
                format!(
                    "{}|{}|{}|{}|{}|{:.2}|{:.2}|{}|{:.2}|{}",
                    route.bus_id,
                    route.kind.code(),
                    route.channel_mode.code(),
                    route.left_channel,
                    route.right_channel,
                    route.gain_db,
                    route.pan,
                    u8::from(route.muted),
                    route.latency_offset_ms,
                    u8::from(route.separate_from_main)
                )
            })
            .collect::<Vec<_>>()
            .join(";");
        format!(
            concat!(
                "schema_version={}\n",
                "config_id={}\n",
                "enabled={}\n",
                "tempo_bpm={:.3}\n",
                "sample_rate_hz={}\n",
                "time_signature={}/{}\n",
                "accent_pattern={}\n",
                "subdivision={}\n",
                "accent_gain_db={:.2}\n",
                "normal_gain_db={:.2}\n",
                "subdivision_gain_db={:.2}\n",
                "timbre={}\n",
                "count_in_mode={}\n",
                "count_in_bars={}\n",
                "count_in_trigger={}\n",
                "count_in_pre_roll_ms={:.2}\n",
                "count_in_include_sub={}\n",
                "count_in_downbeat_only={}\n",
                "main_bus_id={}\n",
                "routes={}\n"
            ),
            self.schema_version,
            self.config_id,
            u8::from(self.enabled),
            self.tempo_bpm,
            self.sample_rate_hz,
            self.time_signature.numerator,
            self.time_signature.denominator,
            pattern_csv,
            self.accent_profile.subdivision,
            self.accent_profile.accent_gain_db,
            self.accent_profile.normal_gain_db,
            self.accent_profile.subdivision_gain_db,
            self.accent_profile.timbre.code(),
            self.count_in.mode.code(),
            self.count_in.bars,
            self.count_in.trigger.code(),
            self.count_in.pre_roll_ms,
            u8::from(self.count_in.include_subdivision),
            u8::from(self.count_in.lead_in_downbeat_only),
            self.main_bus_id,
            routes_csv
        )
    }

    pub fn from_kv_string(input: &str) -> Result<Self, MetronomeClickError> {
        let mut spec = Self::default_studio();
        let mut saw_schema = false;
        let mut saw_routes = false;
        for raw_line in input.lines() {
            let line = raw_line.trim();
            if line.is_empty() {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                return Err(MetronomeClickError::InvalidSerializationFormat);
            };
            match key {
                "schema_version" => {
                    let version = value
                        .parse::<u32>()
                        .map_err(|_| MetronomeClickError::InvalidSerializationFormat)?;
                    if version != SCHEMA_VERSION {
                        return Err(MetronomeClickError::UnsupportedSchemaVersion { version });
                    }
                    spec.schema_version = version;
                    saw_schema = true;
                }
                "config_id" => spec.config_id = value.to_string(),
                "enabled" => spec.enabled = parse_bool_flag(value)?,
                "tempo_bpm" => {
                    spec.tempo_bpm = value
                        .parse::<f64>()
                        .map_err(|_| MetronomeClickError::InvalidSerializationFormat)?;
                }
                "sample_rate_hz" => {
                    spec.sample_rate_hz = value
                        .parse::<u32>()
                        .map_err(|_| MetronomeClickError::InvalidSerializationFormat)?;
                }
                "time_signature" => {
                    let Some((n, d)) = value.split_once('/') else {
                        return Err(MetronomeClickError::InvalidSerializationFormat);
                    };
                    let num = n
                        .parse::<u8>()
                        .map_err(|_| MetronomeClickError::InvalidSerializationFormat)?;
                    let den = d
                        .parse::<u8>()
                        .map_err(|_| MetronomeClickError::InvalidSerializationFormat)?;
                    spec.time_signature = TimeSignature::new(num, den)?;
                }
                "accent_pattern" => {
                    let mut pattern = Vec::new();
                    for item in value.split(',') {
                        let level = ClickAccentLevel::from_code(item.trim())
                            .ok_or(MetronomeClickError::InvalidSerializationFormat)?;
                        pattern.push(level);
                    }
                    spec.accent_profile.pattern = pattern;
                }
                "subdivision" => {
                    spec.accent_profile.subdivision = value
                        .parse::<u8>()
                        .map_err(|_| MetronomeClickError::InvalidSerializationFormat)?;
                }
                "accent_gain_db" => {
                    spec.accent_profile.accent_gain_db = value
                        .parse::<f64>()
                        .map_err(|_| MetronomeClickError::InvalidSerializationFormat)?;
                }
                "normal_gain_db" => {
                    spec.accent_profile.normal_gain_db = value
                        .parse::<f64>()
                        .map_err(|_| MetronomeClickError::InvalidSerializationFormat)?;
                }
                "subdivision_gain_db" => {
                    spec.accent_profile.subdivision_gain_db = value
                        .parse::<f64>()
                        .map_err(|_| MetronomeClickError::InvalidSerializationFormat)?;
                }
                "timbre" => {
                    spec.accent_profile.timbre = ClickTimbrePreset::from_code(value)
                        .ok_or(MetronomeClickError::InvalidSerializationFormat)?;
                }
                "count_in_mode" => {
                    spec.count_in.mode = CountInMode::from_code(value)
                        .ok_or(MetronomeClickError::InvalidSerializationFormat)?;
                }
                "count_in_bars" => {
                    spec.count_in.bars = value
                        .parse::<u8>()
                        .map_err(|_| MetronomeClickError::InvalidSerializationFormat)?;
                }
                "count_in_trigger" => {
                    spec.count_in.trigger = CountInTriggerPolicy::from_code(value)
                        .ok_or(MetronomeClickError::InvalidSerializationFormat)?;
                }
                "count_in_pre_roll_ms" => {
                    spec.count_in.pre_roll_ms = value
                        .parse::<f64>()
                        .map_err(|_| MetronomeClickError::InvalidSerializationFormat)?;
                }
                "count_in_include_sub" => {
                    spec.count_in.include_subdivision = parse_bool_flag(value)?;
                }
                "count_in_downbeat_only" => {
                    spec.count_in.lead_in_downbeat_only = parse_bool_flag(value)?;
                }
                "main_bus_id" => spec.main_bus_id = value.to_string(),
                "routes" => {
                    let mut routes = Vec::new();
                    if !value.is_empty() {
                        for entry in value.split(';') {
                            let parts = entry.split('|').collect::<Vec<_>>();
                            if parts.len() != 10 {
                                return Err(MetronomeClickError::InvalidSerializationFormat);
                            }
                            let kind = MetronomeOutputKind::from_code(parts[1])
                                .ok_or(MetronomeClickError::InvalidSerializationFormat)?;
                            let channel_mode = ChannelMode::from_code(parts[2])
                                .ok_or(MetronomeClickError::InvalidSerializationFormat)?;
                            routes.push(ClickOutputRoute {
                                bus_id: parts[0].to_string(),
                                kind,
                                channel_mode,
                                left_channel: parts[3]
                                    .parse::<u16>()
                                    .map_err(|_| MetronomeClickError::InvalidSerializationFormat)?,
                                right_channel: parts[4]
                                    .parse::<u16>()
                                    .map_err(|_| MetronomeClickError::InvalidSerializationFormat)?,
                                gain_db: parts[5]
                                    .parse::<f64>()
                                    .map_err(|_| MetronomeClickError::InvalidSerializationFormat)?,
                                pan: parts[6]
                                    .parse::<f64>()
                                    .map_err(|_| MetronomeClickError::InvalidSerializationFormat)?,
                                muted: parse_bool_flag(parts[7])?,
                                latency_offset_ms: parts[8]
                                    .parse::<f64>()
                                    .map_err(|_| MetronomeClickError::InvalidSerializationFormat)?,
                                separate_from_main: parse_bool_flag(parts[9])?,
                            });
                        }
                    }
                    spec.routes = routes;
                    saw_routes = true;
                }
                _ => return Err(MetronomeClickError::InvalidSerializationFormat),
            }
        }
        if !saw_schema || !saw_routes {
            return Err(MetronomeClickError::InvalidSerializationFormat);
        }
        spec.validate()?;
        Ok(spec)
    }
}

fn validate_config_id(id: &str) -> Result<(), MetronomeClickError> {
    if id.is_empty() {
        return Err(MetronomeClickError::EmptyConfigId);
    }
    if id.len() > MAX_ID_LEN {
        return Err(MetronomeClickError::InvalidConfigId);
    }
    let mut chars = id.chars();
    let Some(first) = chars.next() else {
        return Err(MetronomeClickError::EmptyConfigId);
    };
    if !(first.is_ascii_lowercase() || first.is_ascii_digit()) {
        return Err(MetronomeClickError::InvalidConfigId);
    }
    if !chars.all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '_' || ch == '-') {
        return Err(MetronomeClickError::InvalidConfigId);
    }
    Ok(())
}

fn validate_bus_id(id: &str) -> Result<(), MetronomeClickError> {
    if id.is_empty() {
        return Err(MetronomeClickError::EmptyOutputBus);
    }
    if id.len() > MAX_ID_LEN {
        return Err(MetronomeClickError::InvalidOutputBus);
    }
    if !id
        .chars()
        .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '_' || ch == '-')
    {
        return Err(MetronomeClickError::InvalidOutputBus);
    }
    Ok(())
}

fn validate_bpm(bpm: f64) -> Result<(), MetronomeClickError> {
    if !bpm.is_finite() || bpm < MIN_BPM || bpm > MAX_BPM {
        return Err(MetronomeClickError::InvalidTempoBpm);
    }
    Ok(())
}

fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), MetronomeClickError> {
    if !matches!(sample_rate_hz, 44_100 | 48_000 | 88_200 | 96_000 | 192_000) {
        return Err(MetronomeClickError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(())
}

fn validate_gain_db(label: &'static str, value_db: f64) -> Result<(), MetronomeClickError> {
    if !value_db.is_finite() || value_db < MIN_GAIN_DB || value_db > MAX_GAIN_DB {
        return Err(MetronomeClickError::InvalidGainDb { label, value_db });
    }
    Ok(())
}

fn parse_bool_flag(value: &str) -> Result<bool, MetronomeClickError> {
    match value {
        "0" | "false" => Ok(false),
        "1" | "true" => Ok(true),
        _ => Err(MetronomeClickError::InvalidSerializationFormat),
    }
}

fn db_to_linear(db: f64) -> f64 {
    if db <= MIN_GAIN_DB {
        0.0
    } else {
        10.0_f64.powf(db / 20.0)
    }
}

#[cfg(test)]
mod tests;
