use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CueCountInError {
    InvalidSampleRate { value: u32 },
    InvalidTempoBpmMilli { value: u32 },
    InvalidTimeSignature { numerator: u8, denominator: u8 },
    InvalidAccentPatternLength { required: usize, actual: usize },
    InvalidCountInBars { bars: u8 },
    InvalidRampConfig { reason: String },
    InvalidGainCentiDb { value: i16 },
    InvalidDecayMs { value: u16 },
    InvalidMidiNote { value: u8 },
    InvalidMidiChannel { value: u8 },
    InvalidPolyphony { value: u16 },
    InvalidDuckingEnvelope { reason: String },
    EmptyIdentifier { field: String },
    DuplicateClipId { clip_id: String },
    MissingClipId { clip_id: String },
    FohSafetyViolation { bus_id: String, reason: String },
    InvalidBarCount { value: u32 },
    InvalidStateTransition { from: String, action: String },
    NonMonotonicTime { previous: u64, current: u64 },
    ChecksumMismatch { target: u64, actual: u64 },
    ScheduleTooLarge { count: usize, limit: usize },
    InvalidSectionCue { bar_index: u32, reason: String },
    RouteNotAllowed { route: String },
}

impl CueCountInError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidSampleRate { value } => {
                format!("采样率无效：{value} Hz，允许范围为 22050 至 192000 Hz")
            }
            Self::InvalidTempoBpmMilli { value } => {
                format!("速度值无效：{value} milli-BPM，允许范围为 20000 至 400000")
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                format!(
                    "拍号无效：{numerator}/{denominator}，分子须为 1..=32 且分母须为 1/2/4/8/16/32"
                )
            }
            Self::InvalidAccentPatternLength { required, actual } => {
                format!("重音模式长度不匹配：拍号分子要求 {required} 拍，实际提供 {actual} 拍")
            }
            Self::InvalidCountInBars { bars } => {
                format!("预备拍小节数无效：{bars}，允许范围为 1 至 16")
            }
            Self::InvalidRampConfig { reason } => {
                format!("预备拍渐速配置无效：{reason}")
            }
            Self::InvalidGainCentiDb { value } => {
                format!("增益值无效：{value} centi-dB，允许范围为 -9600 至 1200")
            }
            Self::InvalidDecayMs { value } => {
                format!("提示音衰减时长无效：{value} ms，允许范围为 5 至 2000 ms")
            }
            Self::InvalidMidiNote { value } => {
                format!("MIDI 音符号无效：{value}，允许范围为 0 至 127")
            }
            Self::InvalidMidiChannel { value } => {
                format!("MIDI 通道号无效：{value}，允许范围为 1 至 16")
            }
            Self::InvalidPolyphony { value } => {
                format!("最大复音数无效：{value}，允许范围为 1 至 64")
            }
            Self::InvalidDuckingEnvelope { reason } => {
                format!("闪避包络参数无效：{reason}")
            }
            Self::EmptyIdentifier { field } => {
                format!("必填标识字段不能为空：{field}")
            }
            Self::DuplicateClipId { clip_id } => {
                format!("重复的提示音素材标识：{clip_id}")
            }
            Self::MissingClipId { clip_id } => {
                format!("未找到指定的提示音素材标识：{clip_id}")
            }
            Self::FohSafetyViolation { bus_id, reason } => {
                format!("主扩声安全隔离拦截（总线 {bus_id}）：{reason}")
            }
            Self::InvalidBarCount { value } => {
                format!("规划小节数无效：{value}，允许范围为 1 至 4096")
            }
            Self::InvalidStateTransition { from, action } => {
                format!("非法状态迁移：当前状态为 {from}，无法执行操作 {action}")
            }
            Self::NonMonotonicTime { previous, current } => {
                format!("采样时间戳必须单调不减：上一时刻 {previous}，当前时刻 {current}")
            }
            Self::ChecksumMismatch { target, actual } => {
                format!("调度计划指纹校验失败：期望 {target:#018x}，实际 {actual:#018x}")
            }
            Self::ScheduleTooLarge { count, limit } => {
                format!("调度事件数量超出安全上限：{count} > {limit}")
            }
            Self::InvalidSectionCue { bar_index, reason } => {
                format!("第 {bar_index} 小节段落提示无效：{reason}")
            }
            Self::RouteNotAllowed { route } => {
                format!("当前现场安全策略不允许路由至：{route}")
            }
        }
    }
}

impl fmt::Display for CueCountInError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for CueCountInError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BeatAccent {
    Downbeat,
    SecondaryStrong,
    Normal,
    Subdivision,
    Silent,
}

impl BeatAccent {
    pub fn code(self) -> u8 {
        match self {
            Self::Downbeat => 0,
            Self::SecondaryStrong => 1,
            Self::Normal => 2,
            Self::Subdivision => 3,
            Self::Silent => 4,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Downbeat => "强拍",
            Self::SecondaryStrong => "次强拍",
            Self::Normal => "弱拍",
            Self::Subdivision => "细分拍",
            Self::Silent => "静音拍",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SubdivisionKind {
    Quarter,
    Eighth,
    Triplet,
    Sixteenth,
}

impl SubdivisionKind {
    pub fn pulses_per_beat(self) -> u32 {
        match self {
            Self::Quarter => 1,
            Self::Eighth => 2,
            Self::Triplet => 3,
            Self::Sixteenth => 4,
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::Quarter => 1,
            Self::Eighth => 2,
            Self::Triplet => 3,
            Self::Sixteenth => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClickTimbre {
    Woodblock,
    DigitalSine,
    Cowbell,
    Rimshot,
    Marimba,
    CustomMidi,
}

impl ClickTimbre {
    pub fn code(self) -> u8 {
        match self {
            Self::Woodblock => 0,
            Self::DigitalSine => 1,
            Self::Cowbell => 2,
            Self::Rimshot => 3,
            Self::Marimba => 4,
            Self::CustomMidi => 5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CueLanguage {
    ZhCn,
    EnUs,
    BilingualZhEn,
}

impl CueLanguage {
    pub fn code(self) -> u8 {
        match self {
            Self::ZhCn => 0,
            Self::EnUs => 1,
            Self::BilingualZhEn => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CueVoiceKind {
    BarCountDown,
    BeatCount,
    SectionAnnouncement,
    TransitionWarning,
    CustomPrompt,
}

impl CueVoiceKind {
    pub fn code(self) -> u8 {
        match self {
            Self::BarCountDown => 0,
            Self::BeatCount => 1,
            Self::SectionAnnouncement => 2,
            Self::TransitionWarning => 3,
            Self::CustomPrompt => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CueOutputRoute {
    IemOnly,
    ClickBusOnly,
    StageMonitorProtected,
    HeadphoneCueAndTalkback,
}

impl CueOutputRoute {
    pub fn code(self) -> u8 {
        match self {
            Self::IemOnly => 0,
            Self::ClickBusOnly => 1,
            Self::StageMonitorProtected => 2,
            Self::HeadphoneCueAndTalkback => 3,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::IemOnly => "仅耳返总线",
            Self::ClickBusOnly => "仅节拍器总线",
            Self::StageMonitorProtected => "受保护舞台返听",
            Self::HeadphoneCueAndTalkback => "耳机提示与对讲",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RampCurve {
    Linear,
    EaseIn,
    EaseOut,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TempoRampSpec {
    pub start_bpm_milli: u32,
    pub target_bpm_milli: u32,
    pub bars: u8,
    pub curve: RampCurve,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CountInMode {
    Disabled,
    FixedBars { bars: u8 },
    BeatAlignedPickup { pickup_beats: u8 },
    AdaptiveTempoRamp(TempoRampSpec),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
    pub accent_pattern: Vec<BeatAccent>,
}

impl TimeSignature {
    pub fn new(
        numerator: u8,
        denominator: u8,
        accent_pattern: Vec<BeatAccent>,
    ) -> Result<Self, CueCountInError> {
        let valid_denominator = matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if numerator == 0 || numerator > 32 || !valid_denominator {
            return Err(CueCountInError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        if accent_pattern.len() != usize::from(numerator) {
            return Err(CueCountInError::InvalidAccentPatternLength {
                required: usize::from(numerator),
                actual: accent_pattern.len(),
            });
        }
        Ok(Self {
            numerator,
            denominator,
            accent_pattern,
        })
    }

    pub fn simple_default(numerator: u8, denominator: u8) -> Result<Self, CueCountInError> {
        let valid_denominator = matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if numerator == 0 || numerator > 32 || !valid_denominator {
            return Err(CueCountInError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        let mut pattern = Vec::with_capacity(usize::from(numerator));
        for idx in 0..numerator {
            let accent = if idx == 0 {
                BeatAccent::Downbeat
            } else if numerator == 4 && idx == 2 {
                BeatAccent::SecondaryStrong
            } else if denominator == 8 && numerator % 3 == 0 && idx % 3 == 0 {
                BeatAccent::SecondaryStrong
            } else {
                BeatAccent::Normal
            };
            pattern.push(accent);
        }
        Ok(Self {
            numerator,
            denominator,
            accent_pattern: pattern,
        })
    }

    pub fn validate(&self) -> Result<(), CueCountInError> {
        let valid_denominator = matches!(self.denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if self.numerator == 0 || self.numerator > 32 || !valid_denominator {
            return Err(CueCountInError::InvalidTimeSignature {
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        if self.accent_pattern.len() != usize::from(self.numerator) {
            return Err(CueCountInError::InvalidAccentPatternLength {
                required: usize::from(self.numerator),
                actual: self.accent_pattern.len(),
            });
        }
        Ok(())
    }

    pub fn accent_for_beat(&self, beat_index: u8) -> BeatAccent {
        match self.accent_pattern.get(usize::from(beat_index)) {
            Some(accent) => *accent,
            None => BeatAccent::Normal,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClickToneSpec {
    pub timbre: ClickTimbre,
    pub midi_note: u8,
    pub midi_channel: u8,
    pub frequency_hz: u32,
    pub decay_ms: u16,
    pub gain_centi_db: i16,
    pub velocity: u8,
}

impl ClickToneSpec {
    pub fn validate(&self) -> Result<(), CueCountInError> {
        if self.midi_note > 127 {
            return Err(CueCountInError::InvalidMidiNote {
                value: self.midi_note,
            });
        }
        if self.midi_channel == 0 || self.midi_channel > 16 {
            return Err(CueCountInError::InvalidMidiChannel {
                value: self.midi_channel,
            });
        }
        if self.decay_ms < 5 || self.decay_ms > 2000 {
            return Err(CueCountInError::InvalidDecayMs {
                value: self.decay_ms,
            });
        }
        if self.gain_centi_db < -9600 || self.gain_centi_db > 1200 {
            return Err(CueCountInError::InvalidGainCentiDb {
                value: self.gain_centi_db,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueVoiceClip {
    pub clip_id: String,
    pub language: CueLanguage,
    pub kind: CueVoiceKind,
    pub label_zh: String,
    pub spoken_token: String,
    pub duration_ms: u16,
    pub gain_centi_db: i16,
    pub priority: u8,
    pub route: CueOutputRoute,
}

impl CueVoiceClip {
    pub fn validate(&self) -> Result<(), CueCountInError> {
        if self.clip_id.trim().is_empty() {
            return Err(CueCountInError::EmptyIdentifier {
                field: String::from("clip_id"),
            });
        }
        if self.spoken_token.trim().is_empty() {
            return Err(CueCountInError::EmptyIdentifier {
                field: String::from("spoken_token"),
            });
        }
        if self.gain_centi_db < -9600 || self.gain_centi_db > 1200 {
            return Err(CueCountInError::InvalidGainCentiDb {
                value: self.gain_centi_db,
            });
        }
        if self.duration_ms == 0 || self.duration_ms > 15000 {
            return Err(CueCountInError::InvalidDecayMs {
                value: self.duration_ms.min(2000),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DuckingEnvelope {
    pub enabled: bool,
    pub attack_ms: u16,
    pub hold_ms: u16,
    pub release_ms: u16,
    pub attenuation_centi_db: i16,
}

impl DuckingEnvelope {
    pub fn validate(&self) -> Result<(), CueCountInError> {
        if self.attenuation_centi_db < -9600 || self.attenuation_centi_db > 0 {
            return Err(CueCountInError::InvalidDuckingEnvelope {
                reason: String::from("闪避衰减量必须在 -9600 至 0 centi-dB 之间"),
            });
        }
        if self.attack_ms > 2000 || self.hold_ms > 5000 || self.release_ms > 5000 {
            return Err(CueCountInError::InvalidDuckingEnvelope {
                reason: String::from("闪避起音/保持/释放时间超出安全上限"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CountInPolicy {
    pub mode: CountInMode,
    pub include_subdivision_clicks: bool,
    pub announce_bar_number: bool,
    pub spoken_last_bar_only: bool,
    pub duck_backing_during_count_in: bool,
}

impl CountInPolicy {
    pub fn validate(&self) -> Result<(), CueCountInError> {
        match &self.mode {
            CountInMode::Disabled => Ok(()),
            CountInMode::FixedBars { bars } => {
                if *bars == 0 || *bars > 16 {
                    return Err(CueCountInError::InvalidCountInBars { bars: *bars });
                }
                Ok(())
            }
            CountInMode::BeatAlignedPickup { pickup_beats } => {
                if *pickup_beats == 0 || *pickup_beats > 32 {
                    return Err(CueCountInError::InvalidRampConfig {
                        reason: format!("弱起预备拍数无效：{pickup_beats}，须在 1..=32 范围内"),
                    });
                }
                Ok(())
            }
            CountInMode::AdaptiveTempoRamp(spec) => {
                if spec.bars == 0 || spec.bars > 16 {
                    return Err(CueCountInError::InvalidCountInBars { bars: spec.bars });
                }
                if spec.start_bpm_milli < 20000 || spec.start_bpm_milli > 400000 {
                    return Err(CueCountInError::InvalidTempoBpmMilli {
                        value: spec.start_bpm_milli,
                    });
                }
                if spec.target_bpm_milli < 20000 || spec.target_bpm_milli > 400000 {
                    return Err(CueCountInError::InvalidTempoBpmMilli {
                        value: spec.target_bpm_milli,
                    });
                }
                Ok(())
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SectionCueRequest {
    pub bar_index: u32,
    pub beat_index: u8,
    pub clip_id: String,
    pub target_bus_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveClickCountInConfig {
    pub sample_rate_hz: u32,
    pub time_signature: TimeSignature,
    pub tempo_bpm_milli: u32,
    pub subdivision: SubdivisionKind,
    pub tone_palette: BTreeMap<BeatAccent, ClickToneSpec>,
    pub count_in_policy: CountInPolicy,
    pub cue_language: CueLanguage,
    pub output_route: CueOutputRoute,
    pub max_polyphony: u16,
    pub safety_foh_guard: bool,
    pub foh_bus_id: String,
    pub iem_bus_id: String,
    pub ducking: DuckingEnvelope,
    pub allow_mid_bar_retrigger: bool,
}

impl LiveClickCountInConfig {
    pub fn validate(&self) -> Result<(), CueCountInError> {
        if self.sample_rate_hz < 22050 || self.sample_rate_hz > 192000 {
            return Err(CueCountInError::InvalidSampleRate {
                value: self.sample_rate_hz,
            });
        }
        if self.tempo_bpm_milli < 20000 || self.tempo_bpm_milli > 400000 {
            return Err(CueCountInError::InvalidTempoBpmMilli {
                value: self.tempo_bpm_milli,
            });
        }
        if self.max_polyphony == 0 || self.max_polyphony > 64 {
            return Err(CueCountInError::InvalidPolyphony {
                value: self.max_polyphony,
            });
        }
        if self.foh_bus_id.trim().is_empty() {
            return Err(CueCountInError::EmptyIdentifier {
                field: String::from("foh_bus_id"),
            });
        }
        if self.iem_bus_id.trim().is_empty() {
            return Err(CueCountInError::EmptyIdentifier {
                field: String::from("iem_bus_id"),
            });
        }
        if self.safety_foh_guard && self.foh_bus_id == self.iem_bus_id {
            return Err(CueCountInError::FohSafetyViolation {
                bus_id: self.foh_bus_id.clone(),
                reason: String::from("耳返提示总线不得与主扩声总线指向同一标识"),
            });
        }
        self.time_signature.validate()?;
        self.count_in_policy.validate()?;
        self.ducking.validate()?;
        for tone in self.tone_palette.values() {
            tone.validate()?;
        }
        Ok(())
    }
}

pub fn default_tone_palette() -> BTreeMap<BeatAccent, ClickToneSpec> {
    let mut palette = BTreeMap::new();
    palette.insert(
        BeatAccent::Downbeat,
        ClickToneSpec {
            timbre: ClickTimbre::Woodblock,
            midi_note: 76,
            midi_channel: 10,
            frequency_hz: 1600,
            decay_ms: 45,
            gain_centi_db: -300,
            velocity: 118,
        },
    );
    palette.insert(
        BeatAccent::SecondaryStrong,
        ClickToneSpec {
            timbre: ClickTimbre::Woodblock,
            midi_note: 77,
            midi_channel: 10,
            frequency_hz: 1200,
            decay_ms: 40,
            gain_centi_db: -600,
            velocity: 96,
        },
    );
    palette.insert(
        BeatAccent::Normal,
        ClickToneSpec {
            timbre: ClickTimbre::Woodblock,
            midi_note: 78,
            midi_channel: 10,
            frequency_hz: 900,
            decay_ms: 35,
            gain_centi_db: -900,
            velocity: 78,
        },
    );
    palette.insert(
        BeatAccent::Subdivision,
        ClickToneSpec {
            timbre: ClickTimbre::DigitalSine,
            midi_note: 80,
            midi_channel: 10,
            frequency_hz: 700,
            decay_ms: 20,
            gain_centi_db: -1500,
            velocity: 48,
        },
    );
    palette
}

pub fn default_cue_clips(language: CueLanguage) -> BTreeMap<String, CueVoiceClip> {
    let mut map = BTreeMap::new();
    let beat_entries: [(u8, &str, &str, &str); 4] = [
        (1, "一", "One", "一 / One"),
        (2, "二", "Two", "二 / Two"),
        (3, "三", "Three", "三 / Three"),
        (4, "四", "Four", "四 / Four"),
    ];
    for (num, zh, en, bi) in beat_entries {
        let token = match language {
            CueLanguage::ZhCn => zh,
            CueLanguage::EnUs => en,
            CueLanguage::BilingualZhEn => bi,
        };
        let clip_id = format!("beat_{num}");
        map.insert(
            clip_id.clone(),
            CueVoiceClip {
                clip_id,
                language,
                kind: CueVoiceKind::BeatCount,
                label_zh: format!("第 {num} 拍倒数"),
                spoken_token: String::from(token),
                duration_ms: 260,
                gain_centi_db: -200,
                priority: 90,
                route: CueOutputRoute::IemOnly,
            },
        );
    }
    let section_entries: [(&str, &str, &str, &str, &str); 3] = [
        ("sec_intro", "前奏提示", "前奏", "Intro", "前奏 / Intro"),
        ("sec_chorus", "副歌提示", "副歌", "Chorus", "副歌 / Chorus"),
        ("sec_bridge", "桥段提示", "桥段", "Bridge", "桥段 / Bridge"),
    ];
    for (id, label, zh, en, bi) in section_entries {
        let token = match language {
            CueLanguage::ZhCn => zh,
            CueLanguage::EnUs => en,
            CueLanguage::BilingualZhEn => bi,
        };
        map.insert(
            String::from(id),
            CueVoiceClip {
                clip_id: String::from(id),
                language,
                kind: CueVoiceKind::SectionAnnouncement,
                label_zh: String::from(label),
                spoken_token: String::from(token),
                duration_ms: 600,
                gain_centi_db: -150,
                priority: 100,
                route: CueOutputRoute::IemOnly,
            },
        );
    }
    map.insert(
        String::from("warn_last_bar"),
        CueVoiceClip {
            clip_id: String::from("warn_last_bar"),
            language,
            kind: CueVoiceKind::TransitionWarning,
            label_zh: String::from("进入前最后一小节"),
            spoken_token: match language {
                CueLanguage::ZhCn => String::from("准备进入"),
                CueLanguage::EnUs => String::from("Get Ready"),
                CueLanguage::BilingualZhEn => String::from("准备进入 / Get Ready"),
            },
            duration_ms: 520,
            gain_centi_db: -100,
            priority: 120,
            route: CueOutputRoute::IemOnly,
        },
    );
    map
}

pub fn stage_iem_standard_config() -> LiveClickCountInConfig {
    LiveClickCountInConfig {
        sample_rate_hz: 48000,
        time_signature: TimeSignature {
            numerator: 4,
            denominator: 4,
            accent_pattern: vec![
                BeatAccent::Downbeat,
                BeatAccent::Normal,
                BeatAccent::SecondaryStrong,
                BeatAccent::Normal,
            ],
        },
        tempo_bpm_milli: 120000,
        subdivision: SubdivisionKind::Quarter,
        tone_palette: default_tone_palette(),
        count_in_policy: CountInPolicy {
            mode: CountInMode::FixedBars { bars: 2 },
            include_subdivision_clicks: false,
            announce_bar_number: true,
            spoken_last_bar_only: true,
            duck_backing_during_count_in: true,
        },
        cue_language: CueLanguage::ZhCn,
        output_route: CueOutputRoute::IemOnly,
        max_polyphony: 8,
        safety_foh_guard: true,
        foh_bus_id: String::from("bus_foh_main"),
        iem_bus_id: String::from("bus_iem_click"),
        ducking: DuckingEnvelope {
            enabled: true,
            attack_ms: 15,
            hold_ms: 220,
            release_ms: 180,
            attenuation_centi_db: -600,
        },
        allow_mid_bar_retrigger: true,
    }
}

pub fn acoustic_jazz_pickup_config() -> LiveClickCountInConfig {
    let mut cfg = stage_iem_standard_config();
    cfg.time_signature = TimeSignature {
        numerator: 3,
        denominator: 4,
        accent_pattern: vec![BeatAccent::Downbeat, BeatAccent::Normal, BeatAccent::Normal],
    };
    cfg.tempo_bpm_milli = 132000;
    cfg.count_in_policy = CountInPolicy {
        mode: CountInMode::BeatAlignedPickup { pickup_beats: 3 },
        include_subdivision_clicks: false,
        announce_bar_number: false,
        spoken_last_bar_only: true,
        duck_backing_during_count_in: false,
    };
    cfg.cue_language = CueLanguage::EnUs;
    cfg.ducking.enabled = false;
    cfg
}

pub fn odd_meter_rehearsal_config() -> LiveClickCountInConfig {
    let mut cfg = stage_iem_standard_config();
    cfg.time_signature = TimeSignature {
        numerator: 7,
        denominator: 8,
        accent_pattern: vec![
            BeatAccent::Downbeat,
            BeatAccent::Normal,
            BeatAccent::SecondaryStrong,
            BeatAccent::Normal,
            BeatAccent::SecondaryStrong,
            BeatAccent::Normal,
            BeatAccent::Normal,
        ],
    };
    cfg.tempo_bpm_milli = 108000;
    cfg.subdivision = SubdivisionKind::Eighth;
    cfg.count_in_policy = CountInPolicy {
        mode: CountInMode::FixedBars { bars: 2 },
        include_subdivision_clicks: true,
        announce_bar_number: true,
        spoken_last_bar_only: false,
        duck_backing_during_count_in: true,
    };
    cfg.cue_language = CueLanguage::BilingualZhEn;
    cfg
}

pub fn frames_per_beat(
    sample_rate_hz: u32,
    tempo_bpm_milli: u32,
    denominator: u8,
) -> Result<u64, CueCountInError> {
    if sample_rate_hz < 22050 || sample_rate_hz > 192000 {
        return Err(CueCountInError::InvalidSampleRate {
            value: sample_rate_hz,
        });
    }
    if tempo_bpm_milli < 20000 || tempo_bpm_milli > 400000 {
        return Err(CueCountInError::InvalidTempoBpmMilli {
            value: tempo_bpm_milli,
        });
    }
    if !matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32) {
        return Err(CueCountInError::InvalidTimeSignature {
            numerator: 4,
            denominator,
        });
    }
    let sr = u128::from(sample_rate_hz);
    let bpm_milli = u128::from(tempo_bpm_milli);
    let denom = u128::from(denominator);
    let numerator = sr * 60000 * 4;
    let divisor = bpm_milli * denom;
    let rounded = (numerator + (divisor / 2)) / divisor;
    Ok(rounded as u64)
}

pub fn interpolate_ramp_bpm_milli(spec: &TempoRampSpec, bar_offset: u8) -> u32 {
    if spec.bars <= 1 {
        return spec.target_bpm_milli;
    }
    let step = u64::from(bar_offset.min(spec.bars - 1));
    let total = u64::from(spec.bars - 1);
    let t_q16 = (step * 65536) / total;
    let eased_q16 = match spec.curve {
        RampCurve::Linear => t_q16,
        RampCurve::EaseIn => (t_q16 * t_q16) / 65536,
        RampCurve::EaseOut => {
            let inv = 65536 - t_q16;
            65536 - ((inv * inv) / 65536)
        }
    };
    let start = i64::from(spec.start_bpm_milli);
    let target = i64::from(spec.target_bpm_milli);
    let delta = target - start;
    let result = start + ((delta * eased_q16 as i64) / 65536);
    result.clamp(20000, 400000) as u32
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ScheduledEventKind {
    CountInStart,
    BackingDuckStart,
    ClickPulse,
    CueVoiceTrigger,
    BackingDuckRelease,
    CountInComplete,
}

impl ScheduledEventKind {
    pub fn code(self) -> u8 {
        match self {
            Self::CountInStart => 0,
            Self::BackingDuckStart => 1,
            Self::ClickPulse => 2,
            Self::CueVoiceTrigger => 3,
            Self::BackingDuckRelease => 4,
            Self::CountInComplete => 5,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduledCueEvent {
    pub event_index: u32,
    pub sample_frame: u64,
    pub relative_ms: u64,
    pub bar_index: i32,
    pub beat_in_bar: u8,
    pub subdivision_index: u8,
    pub is_count_in: bool,
    pub accent: BeatAccent,
    pub kind: ScheduledEventKind,
    pub tone: Option<ClickToneSpec>,
    pub cue_clip_id: Option<String>,
    pub spoken_token: Option<String>,
    pub route: CueOutputRoute,
    pub gain_centi_db: i16,
    pub priority: u8,
    pub foh_muted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveCueSchedulePlan {
    pub sample_rate_hz: u32,
    pub count_in_start_sample: u64,
    pub song_downbeat_sample: u64,
    pub count_in_total_frames: u64,
    pub count_in_total_ms: u64,
    pub events: Vec<ScheduledCueEvent>,
    pub active_routes: BTreeSet<CueOutputRoute>,
    pub preempted_cue_count: u32,
    pub foh_leak_prevented: bool,
    pub warnings_zh: Vec<String>,
    pub fingerprint: u64,
}

fn frames_to_ms(frames: u64, sample_rate_hz: u32) -> u64 {
    let f = u128::from(frames);
    let sr = u128::from(sample_rate_hz);
    ((f * 1000) / sr) as u64
}

fn ms_to_frames(ms: u64, sample_rate_hz: u32) -> u64 {
    let m = u128::from(ms);
    let sr = u128::from(sample_rate_hz);
    ((m * sr) / 1000) as u64
}

fn validate_clip_catalog(catalog: &BTreeMap<String, CueVoiceClip>) -> Result<(), CueCountInError> {
    for (key, clip) in catalog {
        clip.validate()?;
        if key != &clip.clip_id {
            return Err(CueCountInError::DuplicateClipId {
                clip_id: clip.clip_id.clone(),
            });
        }
    }
    Ok(())
}

fn arbitrate_voice_polyphony(
    events: &mut Vec<ScheduledCueEvent>,
    sample_rate_hz: u32,
    max_polyphony: u16,
    warnings_zh: &mut Vec<String>,
) -> u32 {
    let cap = usize::from(max_polyphony);
    let mut active_end_frames: Vec<(u64, u8)> = Vec::new();
    let mut kept = Vec::with_capacity(events.len());
    let mut preempted = 0u32;

    for ev in events.drain(..) {
        if matches!(
            ev.kind,
            ScheduledEventKind::CountInStart
                | ScheduledEventKind::CountInComplete
                | ScheduledEventKind::BackingDuckStart
                | ScheduledEventKind::BackingDuckRelease
        ) {
            kept.push(ev);
            continue;
        }
        let now = ev.sample_frame;
        active_end_frames.retain(|(end, _)| *end > now);
        let duration_ms = match &ev.tone {
            Some(t) => u64::from(t.decay_ms),
            None => 260,
        };
        let end_frame = now.saturating_add(ms_to_frames(duration_ms, sample_rate_hz));
        if active_end_frames.len() < cap {
            active_end_frames.push((end_frame, ev.priority));
            kept.push(ev);
            continue;
        }
        let mut lowest_idx = 0usize;
        let mut lowest_prio = u8::MAX;
        for (idx, (_, prio)) in active_end_frames.iter().enumerate() {
            if *prio < lowest_prio {
                lowest_prio = *prio;
                lowest_idx = idx;
            }
        }
        if ev.priority >= lowest_prio {
            active_end_frames.remove(lowest_idx);
            active_end_frames.push((end_frame, ev.priority));
            kept.push(ev);
        } else {
            preempted = preempted.saturating_add(1);
            warnings_zh.push(format!(
                "时刻 {} ms 超出最大复音数 {max_polyphony}，低优先级提示已抢占跳过",
                ev.relative_ms
            ));
        }
    }

    *events = kept;
    for (idx, ev) in events.iter_mut().enumerate() {
        ev.event_index = idx as u32;
    }
    preempted
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    let prime: u64 = 0x0000_0100_0000_01b3;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(prime);
    }
    hash
}

pub fn compute_plan_fingerprint(plan: &LiveCueSchedulePlan) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    hash = fnv1a_update(hash, &plan.sample_rate_hz.to_le_bytes());
    hash = fnv1a_update(hash, &plan.count_in_start_sample.to_le_bytes());
    hash = fnv1a_update(hash, &plan.song_downbeat_sample.to_le_bytes());
    hash = fnv1a_update(hash, &plan.count_in_total_frames.to_le_bytes());
    hash = fnv1a_update(hash, &[u8::from(plan.foh_leak_prevented)]);
    for ev in &plan.events {
        hash = fnv1a_update(hash, &ev.event_index.to_le_bytes());
        hash = fnv1a_update(hash, &ev.sample_frame.to_le_bytes());
        hash = fnv1a_update(hash, &ev.bar_index.to_le_bytes());
        hash = fnv1a_update(hash, &[ev.beat_in_bar, ev.subdivision_index]);
        hash = fnv1a_update(
            hash,
            &[u8::from(ev.is_count_in), ev.accent.code(), ev.kind.code()],
        );
        hash = fnv1a_update(
            hash,
            &[ev.route.code(), u8::from(ev.foh_muted), ev.priority],
        );
        hash = fnv1a_update(hash, &ev.gain_centi_db.to_le_bytes());
        if let Some(clip_id) = &ev.cue_clip_id {
            hash = fnv1a_update(hash, clip_id.as_bytes());
        }
    }
    hash
}

pub fn verify_plan_fingerprint(
    plan: &LiveCueSchedulePlan,
    target: u64,
) -> Result<(), CueCountInError> {
    let actual = compute_plan_fingerprint(plan);
    if actual != target {
        return Err(CueCountInError::ChecksumMismatch { target, actual });
    }
    Ok(())
}

pub fn build_count_in_and_click_plan(
    config: &LiveClickCountInConfig,
    song_downbeat_sample: u64,
    bar_count_after_count_in: u32,
    section_cues: &[SectionCueRequest],
    clip_catalog: &BTreeMap<String, CueVoiceClip>,
) -> Result<LiveCueSchedulePlan, CueCountInError> {
    config.validate()?;
    validate_clip_catalog(clip_catalog)?;
    if bar_count_after_count_in == 0 || bar_count_after_count_in > 4096 {
        return Err(CueCountInError::InvalidBarCount {
            value: bar_count_after_count_in,
        });
    }

    let max_events_limit: usize = 32768;
    let sr = config.sample_rate_hz;
    let denom = config.time_signature.denominator;
    let beats_per_bar = config.time_signature.numerator;
    let pulses_per_beat = config.subdivision.pulses_per_beat();

    let mut count_in_bar_frames: Vec<(i32, u8, u32)> = Vec::new();
    match &config.count_in_policy.mode {
        CountInMode::Disabled => {}
        CountInMode::FixedBars { bars } => {
            for b in 0..*bars {
                let bar_idx = -(i32::from(*bars) - i32::from(b));
                count_in_bar_frames.push((bar_idx, beats_per_bar, config.tempo_bpm_milli));
            }
        }
        CountInMode::BeatAlignedPickup { pickup_beats } => {
            count_in_bar_frames.push((-1, *pickup_beats, config.tempo_bpm_milli));
        }
        CountInMode::AdaptiveTempoRamp(spec) => {
            for b in 0..spec.bars {
                let bar_idx = -(i32::from(spec.bars) - i32::from(b));
                let bpm = interpolate_ramp_bpm_milli(spec, b);
                count_in_bar_frames.push((bar_idx, beats_per_bar, bpm));
            }
        }
    }

    let mut count_in_total_frames: u64 = 0;
    let mut bar_beat_frames: Vec<u64> = Vec::with_capacity(count_in_bar_frames.len());
    for (_, beat_count, bpm) in &count_in_bar_frames {
        let bf = frames_per_beat(sr, *bpm, denom)?;
        bar_beat_frames.push(bf);
        count_in_total_frames =
            count_in_total_frames.saturating_add(bf.saturating_mul(u64::from(*beat_count)));
    }

    let count_in_start_sample = song_downbeat_sample.saturating_sub(count_in_total_frames);
    let mut events: Vec<ScheduledCueEvent> = Vec::new();
    let mut active_routes: BTreeSet<CueOutputRoute> = BTreeSet::new();
    let mut warnings_zh: Vec<String> = Vec::new();

    if count_in_total_frames > 0 {
        events.push(ScheduledCueEvent {
            event_index: 0,
            sample_frame: count_in_start_sample,
            relative_ms: 0,
            bar_index: match count_in_bar_frames.first() {
                Some((idx, _, _)) => *idx,
                None => -1,
            },
            beat_in_bar: 0,
            subdivision_index: 0,
            is_count_in: true,
            accent: BeatAccent::Silent,
            kind: ScheduledEventKind::CountInStart,
            tone: None,
            cue_clip_id: None,
            spoken_token: None,
            route: config.output_route,
            gain_centi_db: 0,
            priority: 255,
            foh_muted: config.safety_foh_guard,
        });
        if config.count_in_policy.duck_backing_during_count_in && config.ducking.enabled {
            events.push(ScheduledCueEvent {
                event_index: 0,
                sample_frame: count_in_start_sample,
                relative_ms: 0,
                bar_index: -1,
                beat_in_bar: 0,
                subdivision_index: 0,
                is_count_in: true,
                accent: BeatAccent::Silent,
                kind: ScheduledEventKind::BackingDuckStart,
                tone: None,
                cue_clip_id: None,
                spoken_token: None,
                route: config.output_route,
                gain_centi_db: config.ducking.attenuation_centi_db,
                priority: 250,
                foh_muted: config.safety_foh_guard,
            });
        }
    }

    let mut cursor = count_in_start_sample;
    let total_count_in_bars = count_in_bar_frames.len();
    for (pos, (bar_idx, beat_count, _)) in count_in_bar_frames.iter().enumerate() {
        let bf = bar_beat_frames[pos];
        let is_last_count_in_bar = pos + 1 == total_count_in_bars;
        let should_speak = !config.count_in_policy.spoken_last_bar_only || is_last_count_in_bar;

        if config.count_in_policy.announce_bar_number && is_last_count_in_bar {
            if let Some(clip) = clip_catalog.get("warn_last_bar") {
                events.push(ScheduledCueEvent {
                    event_index: 0,
                    sample_frame: cursor,
                    relative_ms: frames_to_ms(cursor.saturating_sub(count_in_start_sample), sr),
                    bar_index: *bar_idx,
                    beat_in_bar: 0,
                    subdivision_index: 0,
                    is_count_in: true,
                    accent: BeatAccent::Downbeat,
                    kind: ScheduledEventKind::CueVoiceTrigger,
                    tone: None,
                    cue_clip_id: Some(clip.clip_id.clone()),
                    spoken_token: Some(clip.spoken_token.clone()),
                    route: config.output_route,
                    gain_centi_db: clip.gain_centi_db,
                    priority: clip.priority,
                    foh_muted: config.safety_foh_guard,
                });
                active_routes.insert(config.output_route);
            }
        }

        for beat in 0..*beat_count {
            let beat_sample = cursor.saturating_add(bf.saturating_mul(u64::from(beat)));
            let accent = config.time_signature.accent_for_beat(beat);
            if accent != BeatAccent::Silent {
                if let Some(tone) = config.tone_palette.get(&accent) {
                    events.push(ScheduledCueEvent {
                        event_index: 0,
                        sample_frame: beat_sample,
                        relative_ms: frames_to_ms(
                            beat_sample.saturating_sub(count_in_start_sample),
                            sr,
                        ),
                        bar_index: *bar_idx,
                        beat_in_bar: beat,
                        subdivision_index: 0,
                        is_count_in: true,
                        accent,
                        kind: ScheduledEventKind::ClickPulse,
                        tone: Some(tone.clone()),
                        cue_clip_id: None,
                        spoken_token: None,
                        route: config.output_route,
                        gain_centi_db: tone.gain_centi_db,
                        priority: match accent {
                            BeatAccent::Downbeat => 150,
                            BeatAccent::SecondaryStrong => 130,
                            _ => 110,
                        },
                        foh_muted: config.safety_foh_guard,
                    });
                    active_routes.insert(config.output_route);
                }
            }

            if should_speak {
                let clip_key = format!("beat_{}", u16::from(beat) + 1);
                if let Some(clip) = clip_catalog.get(&clip_key) {
                    events.push(ScheduledCueEvent {
                        event_index: 0,
                        sample_frame: beat_sample,
                        relative_ms: frames_to_ms(
                            beat_sample.saturating_sub(count_in_start_sample),
                            sr,
                        ),
                        bar_index: *bar_idx,
                        beat_in_bar: beat,
                        subdivision_index: 0,
                        is_count_in: true,
                        accent,
                        kind: ScheduledEventKind::CueVoiceTrigger,
                        tone: None,
                        cue_clip_id: Some(clip.clip_id.clone()),
                        spoken_token: Some(clip.spoken_token.clone()),
                        route: config.output_route,
                        gain_centi_db: clip.gain_centi_db,
                        priority: clip.priority,
                        foh_muted: config.safety_foh_guard,
                    });
                    active_routes.insert(config.output_route);
                }
            }

            if config.count_in_policy.include_subdivision_clicks && pulses_per_beat > 1 {
                if let Some(sub_tone) = config.tone_palette.get(&BeatAccent::Subdivision) {
                    let sub_step = bf / u64::from(pulses_per_beat);
                    for sub in 1..pulses_per_beat {
                        let sub_sample =
                            beat_sample.saturating_add(sub_step.saturating_mul(u64::from(sub)));
                        events.push(ScheduledCueEvent {
                            event_index: 0,
                            sample_frame: sub_sample,
                            relative_ms: frames_to_ms(
                                sub_sample.saturating_sub(count_in_start_sample),
                                sr,
                            ),
                            bar_index: *bar_idx,
                            beat_in_bar: beat,
                            subdivision_index: sub as u8,
                            is_count_in: true,
                            accent: BeatAccent::Subdivision,
                            kind: ScheduledEventKind::ClickPulse,
                            tone: Some(sub_tone.clone()),
                            cue_clip_id: None,
                            spoken_token: None,
                            route: config.output_route,
                            gain_centi_db: sub_tone.gain_centi_db,
                            priority: 60,
                            foh_muted: config.safety_foh_guard,
                        });
                        active_routes.insert(config.output_route);
                    }
                }
            }

            if events.len() > max_events_limit {
                return Err(CueCountInError::ScheduleTooLarge {
                    count: events.len(),
                    limit: max_events_limit,
                });
            }
        }
        cursor = cursor.saturating_add(bf.saturating_mul(u64::from(*beat_count)));
    }

    let downbeat_anchor = count_in_start_sample.saturating_add(count_in_total_frames);
    if count_in_total_frames > 0 {
        if config.count_in_policy.duck_backing_during_count_in && config.ducking.enabled {
            events.push(ScheduledCueEvent {
                event_index: 0,
                sample_frame: downbeat_anchor,
                relative_ms: frames_to_ms(count_in_total_frames, sr),
                bar_index: 0,
                beat_in_bar: 0,
                subdivision_index: 0,
                is_count_in: false,
                accent: BeatAccent::Silent,
                kind: ScheduledEventKind::BackingDuckRelease,
                tone: None,
                cue_clip_id: None,
                spoken_token: None,
                route: config.output_route,
                gain_centi_db: 0,
                priority: 250,
                foh_muted: config.safety_foh_guard,
            });
        }
        events.push(ScheduledCueEvent {
            event_index: 0,
            sample_frame: downbeat_anchor,
            relative_ms: frames_to_ms(count_in_total_frames, sr),
            bar_index: 0,
            beat_in_bar: 0,
            subdivision_index: 0,
            is_count_in: false,
            accent: BeatAccent::Silent,
            kind: ScheduledEventKind::CountInComplete,
            tone: None,
            cue_clip_id: None,
            spoken_token: None,
            route: config.output_route,
            gain_centi_db: 0,
            priority: 255,
            foh_muted: config.safety_foh_guard,
        });
    }

    let main_beat_frames = frames_per_beat(sr, config.tempo_bpm_milli, denom)?;
    for bar in 0..bar_count_after_count_in {
        let bar_start = downbeat_anchor.saturating_add(
            main_beat_frames
                .saturating_mul(u64::from(beats_per_bar))
                .saturating_mul(u64::from(bar)),
        );
        for beat in 0..beats_per_bar {
            let beat_sample =
                bar_start.saturating_add(main_beat_frames.saturating_mul(u64::from(beat)));
            let accent = config.time_signature.accent_for_beat(beat);
            if accent != BeatAccent::Silent {
                if let Some(tone) = config.tone_palette.get(&accent) {
                    events.push(ScheduledCueEvent {
                        event_index: 0,
                        sample_frame: beat_sample,
                        relative_ms: frames_to_ms(
                            beat_sample.saturating_sub(count_in_start_sample),
                            sr,
                        ),
                        bar_index: bar as i32,
                        beat_in_bar: beat,
                        subdivision_index: 0,
                        is_count_in: false,
                        accent,
                        kind: ScheduledEventKind::ClickPulse,
                        tone: Some(tone.clone()),
                        cue_clip_id: None,
                        spoken_token: None,
                        route: config.output_route,
                        gain_centi_db: tone.gain_centi_db,
                        priority: match accent {
                            BeatAccent::Downbeat => 150,
                            BeatAccent::SecondaryStrong => 130,
                            _ => 110,
                        },
                        foh_muted: config.safety_foh_guard,
                    });
                    active_routes.insert(config.output_route);
                }
            }
            if pulses_per_beat > 1 {
                if let Some(sub_tone) = config.tone_palette.get(&BeatAccent::Subdivision) {
                    let sub_step = main_beat_frames / u64::from(pulses_per_beat);
                    for sub in 1..pulses_per_beat {
                        let sub_sample =
                            beat_sample.saturating_add(sub_step.saturating_mul(u64::from(sub)));
                        events.push(ScheduledCueEvent {
                            event_index: 0,
                            sample_frame: sub_sample,
                            relative_ms: frames_to_ms(
                                sub_sample.saturating_sub(count_in_start_sample),
                                sr,
                            ),
                            bar_index: bar as i32,
                            beat_in_bar: beat,
                            subdivision_index: sub as u8,
                            is_count_in: false,
                            accent: BeatAccent::Subdivision,
                            kind: ScheduledEventKind::ClickPulse,
                            tone: Some(sub_tone.clone()),
                            cue_clip_id: None,
                            spoken_token: None,
                            route: config.output_route,
                            gain_centi_db: sub_tone.gain_centi_db,
                            priority: 60,
                            foh_muted: config.safety_foh_guard,
                        });
                        active_routes.insert(config.output_route);
                    }
                }
            }
            if events.len() > max_events_limit {
                return Err(CueCountInError::ScheduleTooLarge {
                    count: events.len(),
                    limit: max_events_limit,
                });
            }
        }
    }

    for req in section_cues {
        if req.bar_index >= bar_count_after_count_in {
            return Err(CueCountInError::InvalidSectionCue {
                bar_index: req.bar_index,
                reason: format!("超出规划小节范围（上限 {}）", bar_count_after_count_in),
            });
        }
        if req.beat_index >= beats_per_bar {
            return Err(CueCountInError::InvalidSectionCue {
                bar_index: req.bar_index,
                reason: format!(
                    "拍号索引 {} 越界（每小节 {} 拍）",
                    req.beat_index, beats_per_bar
                ),
            });
        }
        if config.safety_foh_guard && req.target_bus_id == config.foh_bus_id {
            return Err(CueCountInError::FohSafetyViolation {
                bus_id: req.target_bus_id.clone(),
                reason: String::from("段落提示音禁止直接发送至主扩声总线"),
            });
        }
        let clip = match clip_catalog.get(&req.clip_id) {
            Some(c) => c,
            None => {
                return Err(CueCountInError::MissingClipId {
                    clip_id: req.clip_id.clone(),
                });
            }
        };
        let sample_frame = downbeat_anchor
            .saturating_add(
                main_beat_frames
                    .saturating_mul(u64::from(beats_per_bar))
                    .saturating_mul(u64::from(req.bar_index)),
            )
            .saturating_add(main_beat_frames.saturating_mul(u64::from(req.beat_index)));
        events.push(ScheduledCueEvent {
            event_index: 0,
            sample_frame,
            relative_ms: frames_to_ms(sample_frame.saturating_sub(count_in_start_sample), sr),
            bar_index: req.bar_index as i32,
            beat_in_bar: req.beat_index,
            subdivision_index: 0,
            is_count_in: false,
            accent: BeatAccent::Downbeat,
            kind: ScheduledEventKind::CueVoiceTrigger,
            tone: None,
            cue_clip_id: Some(clip.clip_id.clone()),
            spoken_token: Some(clip.spoken_token.clone()),
            route: clip.route,
            gain_centi_db: clip.gain_centi_db,
            priority: clip.priority,
            foh_muted: config.safety_foh_guard,
        });
        active_routes.insert(clip.route);
    }

    events.sort_by_key(|ev| {
        (
            ev.sample_frame,
            ev.kind.code(),
            std::cmp::Reverse(ev.priority),
        )
    });

    let preempted_cue_count =
        arbitrate_voice_polyphony(&mut events, sr, config.max_polyphony, &mut warnings_zh);

    let mut plan = LiveCueSchedulePlan {
        sample_rate_hz: sr,
        count_in_start_sample,
        song_downbeat_sample: downbeat_anchor,
        count_in_total_frames,
        count_in_total_ms: frames_to_ms(count_in_total_frames, sr),
        events,
        active_routes,
        preempted_cue_count,
        foh_leak_prevented: config.safety_foh_guard,
        warnings_zh,
        fingerprint: 0,
    };
    plan.fingerprint = compute_plan_fingerprint(&plan);
    Ok(plan)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditSeverity {
    Info,
    Warning,
    Critical,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouteAuditFinding {
    pub severity: AuditSeverity,
    pub code: &'static str,
    pub message_zh: String,
}

pub fn audit_schedule_plan(
    config: &LiveClickCountInConfig,
    plan: &LiveCueSchedulePlan,
) -> Vec<RouteAuditFinding> {
    let mut findings = Vec::new();
    let mut prev_sample: Option<u64> = None;
    let mut unmuted_events = 0usize;

    for ev in &plan.events {
        if let Some(prev) = prev_sample {
            if ev.sample_frame < prev {
                findings.push(RouteAuditFinding {
                    severity: AuditSeverity::Critical,
                    code: "NON_MONOTONIC",
                    message_zh: format!(
                        "事件 #{} 时间戳倒退：{} < {}",
                        ev.event_index, ev.sample_frame, prev
                    ),
                });
            }
        }
        prev_sample = Some(ev.sample_frame);
        if config.safety_foh_guard && !ev.foh_muted {
            unmuted_events += 1;
        }
    }

    if unmuted_events > 0 {
        findings.push(RouteAuditFinding {
            severity: AuditSeverity::Critical,
            code: "FOH_LEAK_RISK",
            message_zh: format!("检测到 {unmuted_events} 个事件未启用主扩声硬静音防护"),
        });
    }

    if plan.preempted_cue_count > 0 {
        findings.push(RouteAuditFinding {
            severity: AuditSeverity::Warning,
            code: "POLYPHONY_PREEMPTED",
            message_zh: format!(
                "共有 {} 个低优先级提示事件因超过复音上限被抢占",
                plan.preempted_cue_count
            ),
        });
    }

    let computed_fp = compute_plan_fingerprint(plan);
    if computed_fp != plan.fingerprint {
        findings.push(RouteAuditFinding {
            severity: AuditSeverity::Critical,
            code: "FINGERPRINT_DRIFT",
            message_zh: String::from("调度计划校验指纹与当前事件序列不一致"),
        });
    }

    if findings.is_empty() {
        findings.push(RouteAuditFinding {
            severity: AuditSeverity::Info,
            code: "AUDIT_CLEAN",
            message_zh: String::from("现场节拍器与预备拍调度审计通过，未发现安全或时序风险"),
        });
    }
    findings
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControllerPhase {
    Idle,
    Armed,
    CountingIn,
    PlayingWithClick,
    ClickMuted,
    EmergencyStopped,
}

impl ControllerPhase {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Idle => "空闲",
            Self::Armed => "已预备",
            Self::CountingIn => "预备拍倒数中",
            Self::PlayingWithClick => "节拍器播放中",
            Self::ClickMuted => "节拍器已静音",
            Self::EmergencyStopped => "紧急停止",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveClickCueController {
    phase: ControllerPhase,
    cursor_sample: u64,
    next_event_offset: usize,
    triggered_count: u64,
    muted: bool,
    plan: Option<LiveCueSchedulePlan>,
    last_bar_index: i32,
    last_beat_in_bar: u8,
}

impl LiveClickCueController {
    pub fn new() -> Self {
        Self {
            phase: ControllerPhase::Idle,
            cursor_sample: 0,
            next_event_offset: 0,
            triggered_count: 0,
            muted: false,
            plan: None,
            last_bar_index: 0,
            last_beat_in_bar: 0,
        }
    }

    pub fn phase(&self) -> ControllerPhase {
        self.phase
    }

    pub fn triggered_count(&self) -> u64 {
        self.triggered_count
    }

    pub fn status_summary_zh(&self) -> String {
        format!(
            "状态：{} | 小节：{} | 拍：{} | 已触发事件：{}",
            self.phase.label_zh(),
            self.last_bar_index,
            u16::from(self.last_beat_in_bar) + 1,
            self.triggered_count
        )
    }

    pub fn arm(&mut self, plan: LiveCueSchedulePlan) -> Result<(), CueCountInError> {
        if self.phase == ControllerPhase::CountingIn
            || self.phase == ControllerPhase::PlayingWithClick
        {
            return Err(CueCountInError::InvalidStateTransition {
                from: String::from(self.phase.label_zh()),
                action: String::from("预备装载计划"),
            });
        }
        verify_plan_fingerprint(&plan, plan.fingerprint)?;
        self.cursor_sample = plan.count_in_start_sample;
        self.next_event_offset = 0;
        self.triggered_count = 0;
        self.last_bar_index = 0;
        self.last_beat_in_bar = 0;
        self.plan = Some(plan);
        self.phase = ControllerPhase::Armed;
        Ok(())
    }

    pub fn start_count_in(&mut self, now_sample: u64) -> Result<(), CueCountInError> {
        if self.phase != ControllerPhase::Armed {
            return Err(CueCountInError::InvalidStateTransition {
                from: String::from(self.phase.label_zh()),
                action: String::from("启动预备拍倒数"),
            });
        }
        self.cursor_sample = now_sample;
        let has_count_in = match &self.plan {
            Some(p) => p.count_in_total_frames > 0,
            None => false,
        };
        self.phase = if has_count_in {
            ControllerPhase::CountingIn
        } else if self.muted {
            ControllerPhase::ClickMuted
        } else {
            ControllerPhase::PlayingWithClick
        };
        Ok(())
    }

    pub fn advance_to(
        &mut self,
        now_sample: u64,
    ) -> Result<Vec<ScheduledCueEvent>, CueCountInError> {
        if self.phase != ControllerPhase::CountingIn
            && self.phase != ControllerPhase::PlayingWithClick
            && self.phase != ControllerPhase::ClickMuted
        {
            return Ok(Vec::new());
        }
        if now_sample < self.cursor_sample {
            return Err(CueCountInError::NonMonotonicTime {
                previous: self.cursor_sample,
                current: now_sample,
            });
        }
        self.cursor_sample = now_sample;
        let mut emitted = Vec::new();
        let plan = match &self.plan {
            Some(p) => p,
            None => return Ok(emitted),
        };
        while self.next_event_offset < plan.events.len() {
            let ev = &plan.events[self.next_event_offset];
            if ev.sample_frame > now_sample {
                break;
            }
            self.last_bar_index = ev.bar_index;
            self.last_beat_in_bar = ev.beat_in_bar;
            if ev.kind == ScheduledEventKind::CountInComplete {
                self.phase = if self.muted {
                    ControllerPhase::ClickMuted
                } else {
                    ControllerPhase::PlayingWithClick
                };
            }
            if !self.muted
                || ev.kind == ScheduledEventKind::CountInComplete
                || ev.kind == ScheduledEventKind::BackingDuckRelease
            {
                emitted.push(ev.clone());
                self.triggered_count = self.triggered_count.saturating_add(1);
            }
            self.next_event_offset += 1;
        }
        Ok(emitted)
    }

    pub fn set_click_muted(&mut self, muted: bool) {
        self.muted = muted;
        if self.phase == ControllerPhase::PlayingWithClick && muted {
            self.phase = ControllerPhase::ClickMuted;
        } else if self.phase == ControllerPhase::ClickMuted && !muted {
            self.phase = ControllerPhase::PlayingWithClick;
        }
    }

    pub fn emergency_stop(&mut self) {
        self.phase = ControllerPhase::EmergencyStopped;
    }

    pub fn reset(&mut self) {
        self.phase = ControllerPhase::Idle;
        self.cursor_sample = 0;
        self.next_event_offset = 0;
        self.triggered_count = 0;
        self.muted = false;
        self.plan = None;
        self.last_bar_index = 0;
        self.last_beat_in_bar = 0;
    }
}

impl Default for LiveClickCueController {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests;
