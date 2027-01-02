use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const DEFAULT_SAMPLE_RATE_HZ: u32 = 48_000;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_BPM: f64 = 20.0;
const MAX_BPM: f64 = 400.0;
const MIN_GAIN_DB: f64 = -96.0;
const MAX_GAIN_DB: f64 = 24.0;
const MIN_DUCK_DB: f64 = -60.0;
const MAX_SWING_PERCENT: u8 = 75;
const MIN_SWING_PERCENT: u8 = 50;
const MAX_ROUTES: usize = 512;
const MAX_BUSES: usize = 64;
const MAX_CUES: usize = 256;
const MAX_COUNT_OFF_BARS: u8 = 16;
const MAX_COUNT_OFF_BEATS: u8 = 64;
const MAX_ID_LEN: usize = 64;
const MAX_TEXT_LEN: usize = 160;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

pub type RouterResult<T> = Result<T, RouterError>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RouterError {
    InvalidIdentifier {
        field: &'static str,
        detail: String,
    },
    InvalidText {
        field: &'static str,
        detail: String,
    },
    InvalidSampleRate(u32),
    InvalidTempo(String),
    InvalidTimeSignature {
        numerator: u8,
        denominator: u8,
    },
    InvalidGainDb(String),
    InvalidSwingPercent(u8),
    InvalidCountOff(String),
    InvalidDucking(String),
    BusNotFound(String),
    DuplicateBus(String),
    BusLimitExceeded(usize),
    RouteLimitExceeded(usize),
    CueNotFound(String),
    DuplicateCue(String),
    CueLimitExceeded(usize),
    FohLeakBlocked {
        source: String,
        bus: String,
        kind: String,
    },
    InvalidStateTransition(String),
    SnapshotMismatch(String),
}

impl fmt::Display for RouterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidIdentifier { field, detail } => {
                write!(f, "标识符字段 {field} 非法：{detail}")
            }
            Self::InvalidText { field, detail } => {
                write!(f, "文本字段 {field} 非法：{detail}")
            }
            Self::InvalidSampleRate(rate) => {
                write!(
                    f,
                    "采样率 {rate} Hz 超出有效范围 [{MIN_SAMPLE_RATE_HZ}, {MAX_SAMPLE_RATE_HZ}]"
                )
            }
            Self::InvalidTempo(detail) => write!(f, "速度参数非法：{detail}"),
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => write!(f, "拍号 {numerator}/{denominator} 不受支持"),
            Self::InvalidGainDb(detail) => write!(f, "增益值非法：{detail}"),
            Self::InvalidSwingPercent(value) => {
                write!(
                    f,
                    "摇摆比例 {value}% 超出有效范围 [{MIN_SWING_PERCENT}, {MAX_SWING_PERCENT}]"
                )
            }
            Self::InvalidCountOff(detail) => write!(f, "预备拍配置或状态非法：{detail}"),
            Self::InvalidDucking(detail) => write!(f, "闪避规则参数非法：{detail}"),
            Self::BusNotFound(id) => write!(f, "未找到目标输出总线：{id}"),
            Self::DuplicateBus(id) => write!(f, "输出总线已存在：{id}"),
            Self::BusLimitExceeded(limit) => write!(f, "输出总线数量超过上限 {limit}"),
            Self::RouteLimitExceeded(limit) => write!(f, "路由条目数量超过上限 {limit}"),
            Self::CueNotFound(id) => write!(f, "未找到指定提示音条目：{id}"),
            Self::DuplicateCue(id) => write!(f, "提示音条目已存在：{id}"),
            Self::CueLimitExceeded(limit) => write!(f, "提示音词库条目数超过上限 {limit}"),
            Self::FohLeakBlocked { source, bus, kind } => {
                write!(
                    f,
                    "安全隔离拦截：信号源 {source} 禁止路由至 {kind} 总线 {bus}"
                )
            }
            Self::InvalidStateTransition(detail) => write!(f, "非法状态转换：{detail}"),
            Self::SnapshotMismatch(detail) => write!(f, "快照校验失败：{detail}"),
        }
    }
}

impl std::error::Error for RouterError {}

fn validate_identifier(field: &'static str, raw: &str) -> RouterResult<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(RouterError::InvalidIdentifier {
            field,
            detail: "不能为空".to_string(),
        });
    }
    if trimmed.len() > MAX_ID_LEN {
        return Err(RouterError::InvalidIdentifier {
            field,
            detail: format!("长度不能超过 {MAX_ID_LEN} 字节"),
        });
    }
    for ch in trimmed.chars() {
        if !(ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' || ch == '.') {
            return Err(RouterError::InvalidIdentifier {
                field,
                detail: format!("包含非法字符 '{ch}'"),
            });
        }
    }
    Ok(trimmed.to_string())
}

fn validate_text(field: &'static str, raw: &str) -> RouterResult<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(RouterError::InvalidText {
            field,
            detail: "不能为空".to_string(),
        });
    }
    if trimmed.chars().count() > MAX_TEXT_LEN {
        return Err(RouterError::InvalidText {
            field,
            detail: format!("字符数不能超过 {MAX_TEXT_LEN}"),
        });
    }
    Ok(trimmed.to_string())
}

fn validate_sample_rate(sample_rate_hz: u32) -> RouterResult<u32> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(RouterError::InvalidSampleRate(sample_rate_hz));
    }
    Ok(sample_rate_hz)
}

fn validate_bpm(bpm: f64) -> RouterResult<f64> {
    if !bpm.is_finite() || !(MIN_BPM..=MAX_BPM).contains(&bpm) {
        return Err(RouterError::InvalidTempo(format!(
            "BPM 必须在 [{MIN_BPM}, {MAX_BPM}] 之间，当前为 {bpm}"
        )));
    }
    Ok(bpm)
}

fn validate_gain_db(gain_db: f64) -> RouterResult<f64> {
    if !gain_db.is_finite() || !(MIN_GAIN_DB..=MAX_GAIN_DB).contains(&gain_db) {
        return Err(RouterError::InvalidGainDb(format!(
            "增益必须在 [{MIN_GAIN_DB}, {MAX_GAIN_DB}] dB 之间，当前为 {gain_db}"
        )));
    }
    Ok(gain_db)
}

fn db_to_linear(gain_db: f64) -> f64 {
    if !gain_db.is_finite() || gain_db <= MIN_GAIN_DB {
        return 0.0;
    }
    let clamped = gain_db.clamp(MIN_GAIN_DB, MAX_GAIN_DB);
    10.0_f64.powf(clamped / 20.0)
}

fn hash_bytes(state: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *state ^= u64::from(byte);
        *state = state.wrapping_mul(FNV_PRIME);
    }
}

fn hash_str(state: &mut u64, value: &str) {
    hash_bytes(state, &(value.len() as u64).to_le_bytes());
    hash_bytes(state, value.as_bytes());
}

fn hash_f64(state: &mut u64, value: f64) {
    let normalized = if value == 0.0 { 0.0 } else { value };
    hash_bytes(state, &normalized.to_bits().to_le_bytes());
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BusId(String);

impl BusId {
    pub fn new(raw: &str) -> RouterResult<Self> {
        Ok(Self(validate_identifier("bus_id", raw)?))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for BusId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CuePhraseId(String);

impl CuePhraseId {
    pub fn new(raw: &str) -> RouterResult<Self> {
        Ok(Self(validate_identifier("cue_phrase_id", raw)?))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for CuePhraseId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SongId(String);

impl SongId {
    pub fn new(raw: &str) -> RouterResult<Self> {
        Ok(Self(validate_identifier("song_id", raw)?))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SignalSourceKind {
    ClickAccent,
    ClickNormal,
    ClickSubdivision,
    CueVoice,
    CountOffClick,
    CountOffVoice,
    Talkback,
    BackingTrack,
    ProgramMain,
}

impl SignalSourceKind {
    pub fn is_guide_only(self) -> bool {
        matches!(
            self,
            Self::ClickAccent
                | Self::ClickNormal
                | Self::ClickSubdivision
                | Self::CueVoice
                | Self::CountOffClick
                | Self::CountOffVoice
                | Self::Talkback
        )
    }

    pub fn is_click_family(self) -> bool {
        matches!(
            self,
            Self::ClickAccent | Self::ClickNormal | Self::ClickSubdivision | Self::CountOffClick
        )
    }

    pub fn is_voice_family(self) -> bool {
        matches!(self, Self::CueVoice | Self::CountOffVoice | Self::Talkback)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ClickAccent => "节拍器强拍",
            Self::ClickNormal => "节拍器常规拍",
            Self::ClickSubdivision => "节拍器细分拍",
            Self::CueVoice => "人声提示",
            Self::CountOffClick => "预备拍节拍声",
            Self::CountOffVoice => "预备拍人声",
            Self::Talkback => "内部对讲",
            Self::BackingTrack => "伴奏分轨",
            Self::ProgramMain => "主节目音频",
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::ClickAccent => 1,
            Self::ClickNormal => 2,
            Self::ClickSubdivision => 3,
            Self::CueVoice => 4,
            Self::CountOffClick => 5,
            Self::CountOffVoice => 6,
            Self::Talkback => 7,
            Self::BackingTrack => 8,
            Self::ProgramMain => 9,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OutputBusKind {
    FohMain,
    BroadcastFeed,
    SubBass,
    DrummerIem,
    VocalistIem,
    BandIem,
    StageWedge,
    RecordingStem,
    CueBus,
    UtilityAux,
}

impl OutputBusKind {
    pub fn is_audience_facing(self) -> bool {
        matches!(self, Self::FohMain | Self::BroadcastFeed | Self::SubBass)
    }

    pub fn requires_click_default(self) -> bool {
        matches!(self, Self::DrummerIem)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::FohMain => "主扩声 FOH",
            Self::BroadcastFeed => "广播直播输出",
            Self::SubBass => "超低频总线",
            Self::DrummerIem => "鼓手耳返 IEM",
            Self::VocalistIem => "主唱耳返 IEM",
            Self::BandIem => "乐队共享耳返",
            Self::StageWedge => "舞台返听音箱",
            Self::RecordingStem => "干声录音分轨",
            Self::CueBus => "独立提示总线",
            Self::UtilityAux => "辅助监听总线",
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::FohMain => 1,
            Self::BroadcastFeed => 2,
            Self::SubBass => 3,
            Self::DrummerIem => 4,
            Self::VocalistIem => 5,
            Self::BandIem => 6,
            Self::StageWedge => 7,
            Self::RecordingStem => 8,
            Self::CueBus => 9,
            Self::UtilityAux => 10,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IsolationPolicy {
    StrictNoGuideLeak,
    AllowTalkbackOnly,
    AllowRecordingStemOnly,
    PermissiveRehearsal,
}

impl IsolationPolicy {
    pub fn allows_route(self, source: SignalSourceKind, bus_kind: OutputBusKind) -> bool {
        if !source.is_guide_only() {
            return true;
        }
        if !bus_kind.is_audience_facing() {
            return true;
        }
        match self {
            Self::StrictNoGuideLeak => false,
            Self::AllowTalkbackOnly => source == SignalSourceKind::Talkback,
            Self::AllowRecordingStemOnly => false,
            Self::PermissiveRehearsal => true,
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::StrictNoGuideLeak => 1,
            Self::AllowTalkbackOnly => 2,
            Self::AllowRecordingStemOnly => 3,
            Self::PermissiveRehearsal => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignature {
    numerator: u8,
    denominator: u8,
}

impl TimeSignature {
    pub fn new(numerator: u8, denominator: u8) -> RouterResult<Self> {
        let valid_denom = matches!(denominator, 1 | 2 | 4 | 8 | 16);
        if numerator == 0 || numerator > 32 || !valid_denom {
            return Err(RouterError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn common_4_4() -> Self {
        Self {
            numerator: 4,
            denominator: 4,
        }
    }

    pub fn numerator(self) -> u8 {
        self.numerator
    }

    pub fn denominator(self) -> u8 {
        self.denominator
    }

    pub fn is_compound(self) -> bool {
        self.denominator == 8 && self.numerator >= 6 && self.numerator % 3 == 0
    }

    pub fn beats_per_bar(self) -> u8 {
        if self.is_compound() {
            self.numerator / 3
        } else {
            self.numerator
        }
    }

    pub fn default_beat_kind(self, beat_index: u8) -> ClickBeatKind {
        if beat_index == 0 {
            return ClickBeatKind::Downbeat;
        }
        if self.is_compound() {
            if beat_index % 3 == 0 {
                ClickBeatKind::SecondaryAccent
            } else {
                ClickBeatKind::Normal
            }
        } else if self.numerator == 4 && beat_index == 2 {
            ClickBeatKind::SecondaryAccent
        } else if self.numerator == 7 && (beat_index == 3 || beat_index == 5) {
            ClickBeatKind::SecondaryAccent
        } else {
            ClickBeatKind::Normal
        }
    }

    pub fn quarter_factor(self) -> f64 {
        4.0 / f64::from(self.denominator)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClickBeatKind {
    Downbeat,
    SecondaryAccent,
    Normal,
    Subdivision,
}

impl ClickBeatKind {
    pub fn to_source_kind(self) -> SignalSourceKind {
        match self {
            Self::Downbeat | Self::SecondaryAccent => SignalSourceKind::ClickAccent,
            Self::Normal => SignalSourceKind::ClickNormal,
            Self::Subdivision => SignalSourceKind::ClickSubdivision,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClickSoundStyle {
    Woodblock,
    BeepSine,
    Cowbell,
    Rimshot,
    DigitalTick,
    CustomSample,
}

impl ClickSoundStyle {
    pub fn code(self) -> u8 {
        match self {
            Self::Woodblock => 1,
            Self::BeepSine => 2,
            Self::Cowbell => 3,
            Self::Rimshot => 4,
            Self::DigitalTick => 5,
            Self::CustomSample => 6,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubdivisionMode {
    Off,
    Eighth,
    TripletEighth,
    Sixteenth,
}

impl SubdivisionMode {
    pub fn divisions_per_pulse(self) -> u8 {
        match self {
            Self::Off => 1,
            Self::Eighth => 2,
            Self::TripletEighth => 3,
            Self::Sixteenth => 4,
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::Off => 0,
            Self::Eighth => 2,
            Self::TripletEighth => 3,
            Self::Sixteenth => 4,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClickPatternConfig {
    pub style: ClickSoundStyle,
    pub subdivision: SubdivisionMode,
    pub swing_percent: u8,
    pub accent_gain_db: f64,
    pub normal_gain_db: f64,
    pub subdivision_gain_db: f64,
    pub accent_pitch_hz: f64,
    pub normal_pitch_hz: f64,
    pub muted: bool,
    pub beat_overrides: BTreeMap<u8, ClickBeatKind>,
}

impl ClickPatternConfig {
    pub fn default_live() -> Self {
        Self {
            style: ClickSoundStyle::Woodblock,
            subdivision: SubdivisionMode::Eighth,
            swing_percent: 50,
            accent_gain_db: 0.0,
            normal_gain_db: -4.0,
            subdivision_gain_db: -10.0,
            accent_pitch_hz: 1_500.0,
            normal_pitch_hz: 1_000.0,
            muted: false,
            beat_overrides: BTreeMap::new(),
        }
    }

    pub fn validate(&self) -> RouterResult<()> {
        if !(MIN_SWING_PERCENT..=MAX_SWING_PERCENT).contains(&self.swing_percent) {
            return Err(RouterError::InvalidSwingPercent(self.swing_percent));
        }
        validate_gain_db(self.accent_gain_db)?;
        validate_gain_db(self.normal_gain_db)?;
        validate_gain_db(self.subdivision_gain_db)?;
        if !self.accent_pitch_hz.is_finite() || !(100.0..=12_000.0).contains(&self.accent_pitch_hz)
        {
            return Err(RouterError::InvalidTempo(
                "强拍参考频率超出范围".to_string(),
            ));
        }
        if !self.normal_pitch_hz.is_finite() || !(100.0..=12_000.0).contains(&self.normal_pitch_hz)
        {
            return Err(RouterError::InvalidTempo(
                "常规拍参考频率超出范围".to_string(),
            ));
        }
        Ok(())
    }

    pub fn beat_kind_for(&self, time_sig: TimeSignature, beat_index: u8) -> ClickBeatKind {
        self.beat_overrides
            .get(&beat_index)
            .copied()
            .unwrap_or_else(|| time_sig.default_beat_kind(beat_index))
    }

    pub fn gain_db_for(&self, kind: ClickBeatKind) -> f64 {
        match kind {
            ClickBeatKind::Downbeat => self.accent_gain_db,
            ClickBeatKind::SecondaryAccent => (self.accent_gain_db - 2.0).max(MIN_GAIN_DB),
            ClickBeatKind::Normal => self.normal_gain_db,
            ClickBeatKind::Subdivision => self.subdivision_gain_db,
        }
    }

    pub fn pitch_hz_for(&self, kind: ClickBeatKind) -> f64 {
        match kind {
            ClickBeatKind::Downbeat => self.accent_pitch_hz,
            ClickBeatKind::SecondaryAccent => self.accent_pitch_hz * 0.85,
            ClickBeatKind::Normal => self.normal_pitch_hz,
            ClickBeatKind::Subdivision => self.normal_pitch_hz * 0.75,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClickEvent {
    pub bar_index: u32,
    pub beat_index: u8,
    pub subdivision_index: u8,
    pub frame_offset: u64,
    pub beat_kind: ClickBeatKind,
    pub source_kind: SignalSourceKind,
    pub gain_db: f64,
    pub pitch_hz: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CueLanguage {
    ZhCn,
    EnUs,
    Bilingual,
    Custom,
}

impl CueLanguage {
    pub fn code(self) -> u8 {
        match self {
            Self::ZhCn => 1,
            Self::EnUs => 2,
            Self::Bilingual => 3,
            Self::Custom => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CuePriority {
    Low,
    Normal,
    High,
    Critical,
}

impl CuePriority {
    pub fn rank(self) -> u8 {
        match self {
            Self::Low => 1,
            Self::Normal => 2,
            Self::High => 3,
            Self::Critical => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CueDeliveryMode {
    OneShot,
    PreRollLead,
    InterruptCurrent,
}

impl CueDeliveryMode {
    pub fn code(self) -> u8 {
        match self {
            Self::OneShot => 1,
            Self::PreRollLead => 2,
            Self::InterruptCurrent => 3,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CuePhrase {
    pub id: CuePhraseId,
    pub label: String,
    pub spoken_text: String,
    pub language: CueLanguage,
    pub priority: CuePriority,
    pub delivery_mode: CueDeliveryMode,
    pub lead_in_beats: u8,
    pub duration_ms: u32,
    pub gain_db: f64,
    pub is_count_off: bool,
}

impl CuePhrase {
    pub fn new(
        id: CuePhraseId,
        label: &str,
        spoken_text: &str,
        language: CueLanguage,
        priority: CuePriority,
        delivery_mode: CueDeliveryMode,
        lead_in_beats: u8,
        duration_ms: u32,
        gain_db: f64,
        is_count_off: bool,
    ) -> RouterResult<Self> {
        let label = validate_text("cue_label", label)?;
        let spoken_text = validate_text("cue_spoken_text", spoken_text)?;
        if duration_ms == 0 || duration_ms > 15_000 {
            return Err(RouterError::InvalidText {
                field: "cue_duration_ms",
                detail: "提示音时长必须在 1..=15000 ms 之间".to_string(),
            });
        }
        if lead_in_beats > 16 {
            return Err(RouterError::InvalidCountOff(
                "提示音提前拍数不能超过 16 拍".to_string(),
            ));
        }
        validate_gain_db(gain_db)?;
        Ok(Self {
            id,
            label,
            spoken_text,
            language,
            priority,
            delivery_mode,
            lead_in_beats,
            duration_ms,
            gain_db,
            is_count_off,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ActiveCueState {
    pub phrase_id: CuePhraseId,
    pub source_kind: SignalSourceKind,
    pub priority: CuePriority,
    pub start_frame: u64,
    pub end_frame: u64,
    pub spoken_text: String,
    pub gain_db: f64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct CueVoiceBank {
    phrases: BTreeMap<CuePhraseId, CuePhrase>,
}

impl CueVoiceBank {
    pub fn new() -> Self {
        Self {
            phrases: BTreeMap::new(),
        }
    }

    pub fn with_default_live_phrases() -> RouterResult<Self> {
        let mut bank = Self::new();
        let presets = [
            ("intro", "前奏", "前奏准备", 4, 650, false),
            ("verse", "主歌", "进主歌", 2, 550, false),
            ("pre_chorus", "导歌", "进导歌", 2, 550, false),
            ("chorus", "副歌", "副歌进", 2, 550, false),
            ("bridge", "桥段", "桥段", 2, 500, false),
            ("solo", "独奏", "独奏开始", 2, 600, false),
            ("breakdown", "低谷", "收弱", 2, 500, false),
            ("outro", "尾奏", "进尾奏", 2, 600, false),
            ("ending", "结束", "最后一遍，收尾", 4, 900, false),
            ("count_1", "数拍一", "一", 0, 220, true),
            ("count_2", "数拍二", "二", 0, 220, true),
            ("count_3", "数拍三", "三", 0, 220, true),
            ("count_4", "数拍四", "四", 0, 220, true),
        ];
        for (raw_id, label, text, lead, dur, is_count_off) in presets {
            let priority = if is_count_off {
                CuePriority::Critical
            } else {
                CuePriority::High
            };
            let phrase = CuePhrase::new(
                CuePhraseId::new(raw_id)?,
                label,
                text,
                CueLanguage::ZhCn,
                priority,
                CueDeliveryMode::PreRollLead,
                lead,
                dur,
                0.0,
                is_count_off,
            )?;
            bank.register(phrase)?;
        }
        Ok(bank)
    }

    pub fn register(&mut self, phrase: CuePhrase) -> RouterResult<()> {
        if self.phrases.len() >= MAX_CUES && !self.phrases.contains_key(&phrase.id) {
            return Err(RouterError::CueLimitExceeded(MAX_CUES));
        }
        if self.phrases.contains_key(&phrase.id) {
            return Err(RouterError::DuplicateCue(phrase.id.as_str().to_string()));
        }
        self.phrases.insert(phrase.id.clone(), phrase);
        Ok(())
    }

    pub fn get(&self, id: &CuePhraseId) -> Option<&CuePhrase> {
        self.phrases.get(id)
    }

    pub fn remove(&mut self, id: &CuePhraseId) -> Option<CuePhrase> {
        self.phrases.remove(id)
    }

    pub fn len(&self) -> usize {
        self.phrases.len()
    }

    pub fn is_empty(&self) -> bool {
        self.phrases.is_empty()
    }

    pub fn ids(&self) -> Vec<CuePhraseId> {
        self.phrases.keys().cloned().collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CountOffMode {
    Disabled,
    FixedBars(u8),
    FixedBeats(u8),
}

impl CountOffMode {
    pub fn total_beats(self, time_sig: TimeSignature) -> RouterResult<u16> {
        match self {
            Self::Disabled => Ok(0),
            Self::FixedBars(bars) => {
                if bars == 0 || bars > MAX_COUNT_OFF_BARS {
                    return Err(RouterError::InvalidCountOff(format!(
                        "预备拍小节数 {bars} 超出范围 [1, {MAX_COUNT_OFF_BARS}]"
                    )));
                }
                Ok(u16::from(bars) * u16::from(time_sig.numerator()))
            }
            Self::FixedBeats(beats) => {
                if beats == 0 || beats > MAX_COUNT_OFF_BEATS {
                    return Err(RouterError::InvalidCountOff(format!(
                        "预备拍总数 {beats} 超出范围 [1, {MAX_COUNT_OFF_BEATS}]"
                    )));
                }
                Ok(u16::from(beats))
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CountOffState {
    Idle,
    Armed,
    Counting,
    Completed,
    Cancelled,
}

impl CountOffState {
    pub fn code(self) -> u8 {
        match self {
            Self::Idle => 0,
            Self::Armed => 1,
            Self::Counting => 2,
            Self::Completed => 3,
            Self::Cancelled => 4,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CountOffConfig {
    pub mode: CountOffMode,
    pub play_click: bool,
    pub play_voice: bool,
    pub accent_first_beat_only: bool,
    pub auto_disarm_on_complete: bool,
    pub voice_gain_db: f64,
    pub click_gain_db: f64,
}

impl CountOffConfig {
    pub fn default_two_bar() -> Self {
        Self {
            mode: CountOffMode::FixedBars(2),
            play_click: true,
            play_voice: true,
            accent_first_beat_only: false,
            auto_disarm_on_complete: true,
            voice_gain_db: 1.5,
            click_gain_db: 0.0,
        }
    }

    pub fn validate(&self, time_sig: TimeSignature) -> RouterResult<()> {
        let _ = self.mode.total_beats(time_sig)?;
        validate_gain_db(self.voice_gain_db)?;
        validate_gain_db(self.click_gain_db)?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CountOffProgress {
    pub state: CountOffState,
    pub total_beats: u16,
    pub elapsed_beats: u16,
    pub start_frame: u64,
    pub target_start_frame: u64,
}

impl CountOffProgress {
    pub fn idle() -> Self {
        Self {
            state: CountOffState::Idle,
            total_beats: 0,
            elapsed_beats: 0,
            start_frame: 0,
            target_start_frame: 0,
        }
    }

    pub fn remaining_beats(&self) -> u16 {
        self.total_beats.saturating_sub(self.elapsed_beats)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OutputBus {
    pub id: BusId,
    pub name: String,
    pub kind: OutputBusKind,
    pub trim_gain_db: f64,
    pub muted: bool,
    pub is_stereo: bool,
    pub channel_offset: u16,
}

impl OutputBus {
    pub fn new(
        id: BusId,
        name: &str,
        kind: OutputBusKind,
        trim_gain_db: f64,
        is_stereo: bool,
        channel_offset: u16,
    ) -> RouterResult<Self> {
        let name = validate_text("bus_name", name)?;
        validate_gain_db(trim_gain_db)?;
        Ok(Self {
            id,
            name,
            kind,
            trim_gain_db,
            muted: false,
            is_stereo,
            channel_offset,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RouteEntry {
    pub source: SignalSourceKind,
    pub bus_id: BusId,
    pub gain_db: f64,
    pub pan: f64,
    pub enabled: bool,
    pub bypass_ducking: bool,
}

impl RouteEntry {
    pub fn new(
        source: SignalSourceKind,
        bus_id: BusId,
        gain_db: f64,
        pan: f64,
    ) -> RouterResult<Self> {
        validate_gain_db(gain_db)?;
        if !pan.is_finite() || !(-1.0..=1.0).contains(&pan) {
            return Err(RouterError::InvalidGainDb(format!(
                "声像 pan 必须在 [-1.0, 1.0] 之间，当前为 {pan}"
            )));
        }
        Ok(Self {
            source,
            bus_id,
            gain_db,
            pan,
            enabled: true,
            bypass_ducking: false,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DuckingRule {
    pub trigger_source: SignalSourceKind,
    pub target_source: SignalSourceKind,
    pub duck_depth_db: f64,
    pub attack_ms: u16,
    pub hold_ms: u16,
    pub release_ms: u16,
    pub enabled: bool,
}

impl DuckingRule {
    pub fn new(
        trigger_source: SignalSourceKind,
        target_source: SignalSourceKind,
        duck_depth_db: f64,
        attack_ms: u16,
        hold_ms: u16,
        release_ms: u16,
    ) -> RouterResult<Self> {
        if !duck_depth_db.is_finite() || !(MIN_DUCK_DB..=0.0).contains(&duck_depth_db) {
            return Err(RouterError::InvalidDucking(format!(
                "闪避衰减深度必须在 [{MIN_DUCK_DB}, 0.0] dB 之间，当前为 {duck_depth_db}"
            )));
        }
        if attack_ms > 2_000 || hold_ms > 5_000 || release_ms > 10_000 {
            return Err(RouterError::InvalidDucking(
                "闪避包络时间超出安全上限".to_string(),
            ));
        }
        if trigger_source == target_source {
            return Err(RouterError::InvalidDucking(
                "触发源与被闪避目标源不能相同".to_string(),
            ));
        }
        Ok(Self {
            trigger_source,
            target_source,
            duck_depth_db,
            attack_ms,
            hold_ms,
            release_ms,
            enabled: true,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeakViolation {
    pub source: SignalSourceKind,
    pub bus_id: BusId,
    pub bus_kind: OutputBusKind,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IsolationAuditReport {
    pub policy: IsolationPolicy,
    pub total_buses: usize,
    pub total_routes: usize,
    pub active_guide_routes: usize,
    pub violations: Vec<LeakViolation>,
    pub warnings: Vec<String>,
    pub is_clean: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BusSignalGain {
    pub bus_id: BusId,
    pub source: SignalSourceKind,
    pub effective_gain_db: f64,
    pub effective_linear: f64,
    pub ducking_applied_db: f64,
    pub muted_or_blocked: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LiveCueRouterSnapshot {
    pub version: u32,
    pub fingerprint: u64,
    pub sample_rate_hz: u32,
    pub bpm: f64,
    pub time_signature: TimeSignature,
    pub isolation_policy: IsolationPolicy,
    pub click_config: ClickPatternConfig,
    pub count_off_config: CountOffConfig,
    pub count_off_progress: CountOffProgress,
    pub cue_muted: bool,
    pub emergency_silence: bool,
    pub buses: BTreeMap<BusId, OutputBus>,
    pub routes: BTreeMap<(SignalSourceKind, BusId), RouteEntry>,
    pub ducking_rules: BTreeMap<(SignalSourceKind, SignalSourceKind), DuckingRule>,
    pub active_cues: Vec<ActiveCueState>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LiveCueRouter {
    sample_rate_hz: u32,
    bpm: f64,
    time_signature: TimeSignature,
    isolation_policy: IsolationPolicy,
    active_song_id: Option<SongId>,
    click_config: ClickPatternConfig,
    cue_bank: CueVoiceBank,
    cue_muted: bool,
    emergency_silence: bool,
    count_off_config: CountOffConfig,
    count_off_progress: CountOffProgress,
    buses: BTreeMap<BusId, OutputBus>,
    routes: BTreeMap<(SignalSourceKind, BusId), RouteEntry>,
    ducking_rules: BTreeMap<(SignalSourceKind, SignalSourceKind), DuckingRule>,
    active_cues: Vec<ActiveCueState>,
    current_frame: u64,
}

impl LiveCueRouter {
    pub fn new(
        sample_rate_hz: u32,
        bpm: f64,
        time_signature: TimeSignature,
        isolation_policy: IsolationPolicy,
    ) -> RouterResult<Self> {
        let sample_rate_hz = validate_sample_rate(sample_rate_hz)?;
        let bpm = validate_bpm(bpm)?;
        let click_config = ClickPatternConfig::default_live();
        click_config.validate()?;
        let count_off_config = CountOffConfig::default_two_bar();
        count_off_config.validate(time_signature)?;
        Ok(Self {
            sample_rate_hz,
            bpm,
            time_signature,
            isolation_policy,
            active_song_id: None,
            click_config,
            cue_bank: CueVoiceBank::with_default_live_phrases()?,
            cue_muted: false,
            emergency_silence: false,
            count_off_config,
            count_off_progress: CountOffProgress::idle(),
            buses: BTreeMap::new(),
            routes: BTreeMap::new(),
            ducking_rules: BTreeMap::new(),
            active_cues: Vec::new(),
            current_frame: 0,
        })
    }

    pub fn default_stage_live_router() -> RouterResult<Self> {
        let mut router = Self::new(
            DEFAULT_SAMPLE_RATE_HZ,
            120.0,
            TimeSignature::common_4_4(),
            IsolationPolicy::StrictNoGuideLeak,
        )?;
        let foh = BusId::new("foh_main")?;
        let broadcast = BusId::new("broadcast_feed")?;
        let drummer = BusId::new("iem_drummer")?;
        let vocalist = BusId::new("iem_vocalist")?;
        let stem_click = BusId::new("stem_click_cue")?;

        router.register_bus(OutputBus::new(
            foh.clone(),
            "主扩声总线",
            OutputBusKind::FohMain,
            0.0,
            true,
            0,
        )?)?;
        router.register_bus(OutputBus::new(
            broadcast.clone(),
            "直播母线",
            OutputBusKind::BroadcastFeed,
            -1.0,
            true,
            2,
        )?)?;
        router.register_bus(OutputBus::new(
            drummer.clone(),
            "鼓手耳返",
            OutputBusKind::DrummerIem,
            0.0,
            true,
            4,
        )?)?;
        router.register_bus(OutputBus::new(
            vocalist.clone(),
            "主唱耳返",
            OutputBusKind::VocalistIem,
            -2.0,
            true,
            6,
        )?)?;
        router.register_bus(OutputBus::new(
            stem_click.clone(),
            "节拍提示干声轨",
            OutputBusKind::RecordingStem,
            0.0,
            true,
            8,
        )?)?;

        router.set_route(RouteEntry::new(
            SignalSourceKind::ProgramMain,
            foh.clone(),
            0.0,
            0.0,
        )?)?;
        router.set_route(RouteEntry::new(
            SignalSourceKind::BackingTrack,
            foh,
            -1.5,
            0.0,
        )?)?;
        router.set_route(RouteEntry::new(
            SignalSourceKind::ProgramMain,
            broadcast,
            0.0,
            0.0,
        )?)?;

        for src in [
            SignalSourceKind::ClickAccent,
            SignalSourceKind::ClickNormal,
            SignalSourceKind::ClickSubdivision,
            SignalSourceKind::CueVoice,
            SignalSourceKind::CountOffClick,
            SignalSourceKind::CountOffVoice,
            SignalSourceKind::Talkback,
        ] {
            router.set_route(RouteEntry::new(src, drummer.clone(), 0.0, 0.0)?)?;
            router.set_route(RouteEntry::new(src, stem_click.clone(), 0.0, 0.0)?)?;
        }
        router.set_route(RouteEntry::new(
            SignalSourceKind::BackingTrack,
            drummer,
            -3.0,
            0.0,
        )?)?;

        router.set_route(RouteEntry::new(
            SignalSourceKind::CueVoice,
            vocalist.clone(),
            -1.0,
            0.0,
        )?)?;
        router.set_route(RouteEntry::new(
            SignalSourceKind::CountOffVoice,
            vocalist.clone(),
            0.0,
            0.0,
        )?)?;
        router.set_route(RouteEntry::new(
            SignalSourceKind::BackingTrack,
            vocalist,
            -2.0,
            0.0,
        )?)?;

        router.set_ducking_rule(DuckingRule::new(
            SignalSourceKind::CueVoice,
            SignalSourceKind::ClickNormal,
            -6.0,
            10,
            150,
            250,
        )?)?;
        router.set_ducking_rule(DuckingRule::new(
            SignalSourceKind::CueVoice,
            SignalSourceKind::BackingTrack,
            -4.0,
            15,
            180,
            300,
        )?)?;
        router.set_ducking_rule(DuckingRule::new(
            SignalSourceKind::CountOffVoice,
            SignalSourceKind::ClickNormal,
            -5.0,
            5,
            120,
            200,
        )?)?;
        Ok(router)
    }

    pub fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    pub fn bpm(&self) -> f64 {
        self.bpm
    }

    pub fn time_signature(&self) -> TimeSignature {
        self.time_signature
    }

    pub fn isolation_policy(&self) -> IsolationPolicy {
        self.isolation_policy
    }

    pub fn set_isolation_policy(&mut self, policy: IsolationPolicy) {
        self.isolation_policy = policy;
    }

    pub fn active_song_id(&self) -> Option<&SongId> {
        self.active_song_id.as_ref()
    }

    pub fn switch_song_tempo(
        &mut self,
        song_id: SongId,
        bpm: f64,
        time_signature: TimeSignature,
    ) -> RouterResult<()> {
        let bpm = validate_bpm(bpm)?;
        self.count_off_config.validate(time_signature)?;
        self.active_song_id = Some(song_id);
        self.bpm = bpm;
        self.time_signature = time_signature;
        self.count_off_progress = CountOffProgress::idle();
        Ok(())
    }

    pub fn set_click_config(&mut self, config: ClickPatternConfig) -> RouterResult<()> {
        config.validate()?;
        self.click_config = config;
        Ok(())
    }

    pub fn click_config(&self) -> &ClickPatternConfig {
        &self.click_config
    }

    pub fn set_click_muted(&mut self, muted: bool) {
        self.click_config.muted = muted;
    }

    pub fn set_cue_muted(&mut self, muted: bool) {
        self.cue_muted = muted;
    }

    pub fn cue_muted(&self) -> bool {
        self.cue_muted
    }

    pub fn set_emergency_silence(&mut self, silent: bool) {
        self.emergency_silence = silent;
        if silent {
            self.active_cues.clear();
            if matches!(
                self.count_off_progress.state,
                CountOffState::Armed | CountOffState::Counting
            ) {
                self.count_off_progress.state = CountOffState::Cancelled;
            }
        }
    }

    pub fn emergency_silence(&self) -> bool {
        self.emergency_silence
    }

    pub fn cue_bank(&self) -> &CueVoiceBank {
        &self.cue_bank
    }

    pub fn cue_bank_mut(&mut self) -> &mut CueVoiceBank {
        &mut self.cue_bank
    }

    pub fn set_count_off_config(&mut self, config: CountOffConfig) -> RouterResult<()> {
        config.validate(self.time_signature)?;
        self.count_off_config = config;
        Ok(())
    }

    pub fn count_off_config(&self) -> &CountOffConfig {
        &self.count_off_config
    }

    pub fn count_off_progress(&self) -> &CountOffProgress {
        &self.count_off_progress
    }

    pub fn register_bus(&mut self, bus: OutputBus) -> RouterResult<()> {
        if self.buses.contains_key(&bus.id) {
            return Err(RouterError::DuplicateBus(bus.id.as_str().to_string()));
        }
        if self.buses.len() >= MAX_BUSES {
            return Err(RouterError::BusLimitExceeded(MAX_BUSES));
        }
        self.buses.insert(bus.id.clone(), bus);
        Ok(())
    }

    pub fn bus(&self, id: &BusId) -> Option<&OutputBus> {
        self.buses.get(id)
    }

    pub fn set_bus_mute(&mut self, id: &BusId, muted: bool) -> RouterResult<()> {
        let bus = self
            .buses
            .get_mut(id)
            .ok_or_else(|| RouterError::BusNotFound(id.as_str().to_string()))?;
        bus.muted = muted;
        Ok(())
    }

    pub fn set_bus_trim_db(&mut self, id: &BusId, gain_db: f64) -> RouterResult<()> {
        validate_gain_db(gain_db)?;
        let bus = self
            .buses
            .get_mut(id)
            .ok_or_else(|| RouterError::BusNotFound(id.as_str().to_string()))?;
        bus.trim_gain_db = gain_db;
        Ok(())
    }

    pub fn remove_bus(&mut self, id: &BusId) -> RouterResult<OutputBus> {
        let removed = self
            .buses
            .remove(id)
            .ok_or_else(|| RouterError::BusNotFound(id.as_str().to_string()))?;
        self.routes.retain(|(_, bus_id), _| bus_id != id);
        Ok(removed)
    }

    pub fn set_route(&mut self, entry: RouteEntry) -> RouterResult<()> {
        let bus = self
            .buses
            .get(&entry.bus_id)
            .ok_or_else(|| RouterError::BusNotFound(entry.bus_id.as_str().to_string()))?;
        if entry.enabled && !self.isolation_policy.allows_route(entry.source, bus.kind) {
            return Err(RouterError::FohLeakBlocked {
                source: entry.source.label_zh().to_string(),
                bus: bus.id.as_str().to_string(),
                kind: bus.kind.label_zh().to_string(),
            });
        }
        let key = (entry.source, entry.bus_id.clone());
        if self.routes.len() >= MAX_ROUTES && !self.routes.contains_key(&key) {
            return Err(RouterError::RouteLimitExceeded(MAX_ROUTES));
        }
        self.routes.insert(key, entry);
        Ok(())
    }

    pub fn remove_route(&mut self, source: SignalSourceKind, bus_id: &BusId) -> Option<RouteEntry> {
        self.routes.remove(&(source, bus_id.clone()))
    }

    pub fn route(&self, source: SignalSourceKind, bus_id: &BusId) -> Option<&RouteEntry> {
        self.routes.get(&(source, bus_id.clone()))
    }

    pub fn route_count(&self) -> usize {
        self.routes.len()
    }

    pub fn set_ducking_rule(&mut self, rule: DuckingRule) -> RouterResult<()> {
        let key = (rule.trigger_source, rule.target_source);
        self.ducking_rules.insert(key, rule);
        Ok(())
    }

    pub fn remove_ducking_rule(
        &mut self,
        trigger_source: SignalSourceKind,
        target_source: SignalSourceKind,
    ) -> Option<DuckingRule> {
        self.ducking_rules.remove(&(trigger_source, target_source))
    }

    pub fn frames_per_beat(&self) -> u64 {
        let quarter_sec = 60.0 / self.bpm;
        let beat_sec = quarter_sec * self.time_signature.quarter_factor();
        let frames = beat_sec * f64::from(self.sample_rate_hz);
        frames.round().max(1.0) as u64
    }

    pub fn generate_bar_events(&self, bar_index: u32, bar_start_frame: u64) -> Vec<ClickEvent> {
        if self.click_config.muted || self.emergency_silence {
            return Vec::new();
        }
        let mut events = Vec::new();
        let beat_frames = self.frames_per_beat();
        let divs = self.click_config.subdivision.divisions_per_pulse();
        let swing_ratio = f64::from(self.click_config.swing_percent) / 100.0;

        for beat in 0..self.time_signature.numerator() {
            let beat_start = bar_start_frame.saturating_add(u64::from(beat) * beat_frames);
            let beat_kind = self.click_config.beat_kind_for(self.time_signature, beat);
            events.push(ClickEvent {
                bar_index,
                beat_index: beat,
                subdivision_index: 0,
                frame_offset: beat_start,
                beat_kind,
                source_kind: beat_kind.to_source_kind(),
                gain_db: self.click_config.gain_db_for(beat_kind),
                pitch_hz: self.click_config.pitch_hz_for(beat_kind),
            });

            if divs > 1 {
                for sub in 1..divs {
                    let frac = if divs == 2 && sub == 1 {
                        swing_ratio
                    } else {
                        f64::from(sub) / f64::from(divs)
                    };
                    let offset = (beat_frames as f64 * frac).round() as u64;
                    events.push(ClickEvent {
                        bar_index,
                        beat_index: beat,
                        subdivision_index: sub,
                        frame_offset: beat_start.saturating_add(offset),
                        beat_kind: ClickBeatKind::Subdivision,
                        source_kind: SignalSourceKind::ClickSubdivision,
                        gain_db: self.click_config.gain_db_for(ClickBeatKind::Subdivision),
                        pitch_hz: self.click_config.pitch_hz_for(ClickBeatKind::Subdivision),
                    });
                }
            }
        }
        events
    }

    pub fn arm_count_off(&mut self, start_frame: u64) -> RouterResult<CountOffProgress> {
        if self.emergency_silence {
            return Err(RouterError::InvalidStateTransition(
                "紧急静音期间无法启用预备拍".to_string(),
            ));
        }
        let total_beats = self
            .count_off_config
            .mode
            .total_beats(self.time_signature)?;
        if total_beats == 0 {
            return Err(RouterError::InvalidCountOff(
                "当前预备拍模式为关闭，无法进入预备状态".to_string(),
            ));
        }
        let beat_frames = self.frames_per_beat();
        let target_start_frame = start_frame.saturating_add(u64::from(total_beats) * beat_frames);
        let progress = CountOffProgress {
            state: CountOffState::Armed,
            total_beats,
            elapsed_beats: 0,
            start_frame,
            target_start_frame,
        };
        self.current_frame = start_frame;
        self.count_off_progress = progress.clone();
        Ok(progress)
    }

    pub fn step_count_off(&mut self) -> RouterResult<CountOffProgress> {
        match self.count_off_progress.state {
            CountOffState::Armed | CountOffState::Counting => {
                self.count_off_progress.elapsed_beats =
                    self.count_off_progress.elapsed_beats.saturating_add(1);
                let beat_frames = self.frames_per_beat();
                self.current_frame = self.current_frame.saturating_add(beat_frames);
                if self.count_off_progress.elapsed_beats >= self.count_off_progress.total_beats {
                    self.count_off_progress.state = if self.count_off_config.auto_disarm_on_complete
                    {
                        CountOffState::Completed
                    } else {
                        CountOffState::Armed
                    };
                } else {
                    self.count_off_progress.state = CountOffState::Counting;
                }
                Ok(self.count_off_progress.clone())
            }
            other => Err(RouterError::InvalidStateTransition(format!(
                "当前预备拍状态 {:?} 无法步进",
                other
            ))),
        }
    }

    pub fn cancel_count_off(&mut self) {
        if matches!(
            self.count_off_progress.state,
            CountOffState::Armed | CountOffState::Counting
        ) {
            self.count_off_progress.state = CountOffState::Cancelled;
        }
    }

    pub fn trigger_cue(
        &mut self,
        id: &CuePhraseId,
        now_frame: u64,
    ) -> RouterResult<ActiveCueState> {
        if self.emergency_silence || self.cue_muted {
            return Err(RouterError::InvalidStateTransition(
                "提示音已静音或处于紧急静音状态".to_string(),
            ));
        }
        let phrase = self
            .cue_bank
            .get(id)
            .ok_or_else(|| RouterError::CueNotFound(id.as_str().to_string()))?
            .clone();
        self.prune_expired_cues(now_frame);
        self.current_frame = now_frame;

        if phrase.delivery_mode == CueDeliveryMode::InterruptCurrent {
            self.active_cues
                .retain(|cue| cue.priority.rank() > phrase.priority.rank());
        }

        let dur_frames =
            ((u64::from(phrase.duration_ms) * u64::from(self.sample_rate_hz)) / 1_000).max(1);
        let source_kind = if phrase.is_count_off {
            SignalSourceKind::CountOffVoice
        } else {
            SignalSourceKind::CueVoice
        };
        let active = ActiveCueState {
            phrase_id: phrase.id,
            source_kind,
            priority: phrase.priority,
            start_frame: now_frame,
            end_frame: now_frame.saturating_add(dur_frames),
            spoken_text: phrase.spoken_text,
            gain_db: phrase.gain_db,
        };
        self.active_cues.push(active.clone());
        self.active_cues
            .sort_by(|a, b| b.priority.rank().cmp(&a.priority.rank()));
        Ok(active)
    }

    pub fn prune_expired_cues(&mut self, now_frame: u64) {
        self.active_cues.retain(|cue| cue.end_frame > now_frame);
    }

    pub fn active_cue_count(&self) -> usize {
        self.active_cues.len()
    }

    pub fn active_trigger_sources(&self, now_frame: u64) -> BTreeSet<SignalSourceKind> {
        let mut triggers = BTreeSet::new();
        if self.emergency_silence {
            return triggers;
        }
        for cue in &self.active_cues {
            if cue.start_frame <= now_frame && now_frame < cue.end_frame {
                triggers.insert(cue.source_kind);
            }
        }
        if matches!(
            self.count_off_progress.state,
            CountOffState::Counting | CountOffState::Armed
        ) && self.count_off_config.play_voice
        {
            triggers.insert(SignalSourceKind::CountOffVoice);
        }
        triggers
    }

    pub fn evaluate_bus_gains(&self, now_frame: u64) -> Vec<BusSignalGain> {
        let active_triggers = self.active_trigger_sources(now_frame);
        let mut results = Vec::new();
        for ((source, bus_id), entry) in &self.routes {
            let Some(bus) = self.buses.get(bus_id) else {
                continue;
            };
            let source_muted = (source.is_click_family() && self.click_config.muted)
                || (source.is_voice_family() && self.cue_muted);
            let policy_blocked = !self.isolation_policy.allows_route(*source, bus.kind);
            let muted_or_blocked = self.emergency_silence
                || !entry.enabled
                || bus.muted
                || source_muted
                || policy_blocked;

            let mut ducking_db = 0.0;
            if !muted_or_blocked && !entry.bypass_ducking {
                for trigger in &active_triggers {
                    if let Some(rule) = self.ducking_rules.get(&(*trigger, *source))
                        && rule.enabled
                        && rule.duck_depth_db < ducking_db
                    {
                        ducking_db = rule.duck_depth_db;
                    }
                }
            }

            let effective_gain_db = if muted_or_blocked {
                MIN_GAIN_DB
            } else {
                (entry.gain_db + bus.trim_gain_db + ducking_db).clamp(MIN_GAIN_DB, MAX_GAIN_DB)
            };
            let effective_linear = if muted_or_blocked {
                0.0
            } else {
                db_to_linear(effective_gain_db)
            };
            results.push(BusSignalGain {
                bus_id: bus_id.clone(),
                source: *source,
                effective_gain_db,
                effective_linear,
                ducking_applied_db: ducking_db,
                muted_or_blocked,
            });
        }
        results
    }

    pub fn audit_isolation(&self) -> IsolationAuditReport {
        let mut violations = Vec::new();
        let mut warnings = Vec::new();
        let mut active_guide_routes = 0usize;
        let mut drummer_has_click = false;

        for ((source, bus_id), entry) in &self.routes {
            if !entry.enabled {
                continue;
            }
            let Some(bus) = self.buses.get(bus_id) else {
                continue;
            };
            if source.is_guide_only() {
                active_guide_routes += 1;
                if bus.kind.is_audience_facing() {
                    violations.push(LeakViolation {
                        source: *source,
                        bus_id: bus_id.clone(),
                        bus_kind: bus.kind,
                        message: format!(
                            "引导信号 {} 已路由至观众侧总线 {} ({})",
                            source.label_zh(),
                            bus_id,
                            bus.kind.label_zh()
                        ),
                    });
                }
                if bus.kind == OutputBusKind::DrummerIem && source.is_click_family() {
                    drummer_has_click = true;
                }
            }
        }

        let has_drummer_bus = self
            .buses
            .values()
            .any(|bus| bus.kind == OutputBusKind::DrummerIem);
        if has_drummer_bus && !drummer_has_click {
            warnings.push("检测到鼓手耳返总线，但未启用任何节拍器路由".to_string());
        }
        if self.click_config.muted {
            warnings.push("节拍器当前处于全局静音状态".to_string());
        }
        if self.cue_muted {
            warnings.push("人声提示当前处于全局静音状态".to_string());
        }
        if self.emergency_silence {
            warnings.push("系统当前处于紧急静音保护状态".to_string());
        }

        let is_clean = violations.is_empty();
        IsolationAuditReport {
            policy: self.isolation_policy,
            total_buses: self.buses.len(),
            total_routes: self.routes.len(),
            active_guide_routes,
            violations,
            warnings,
            is_clean,
        }
    }

    pub fn state_fingerprint(&self) -> u64 {
        let mut h = FNV_OFFSET_BASIS;
        hash_bytes(&mut h, &self.sample_rate_hz.to_le_bytes());
        hash_f64(&mut h, self.bpm);
        hash_bytes(&mut h, &[self.time_signature.numerator()]);
        hash_bytes(&mut h, &[self.time_signature.denominator()]);
        hash_bytes(&mut h, &[self.isolation_policy.code()]);
        hash_bytes(&mut h, &[self.click_config.style.code()]);
        hash_bytes(&mut h, &[self.click_config.subdivision.code()]);
        hash_bytes(&mut h, &[self.click_config.swing_percent]);
        hash_bytes(&mut h, &[u8::from(self.click_config.muted)]);
        hash_bytes(&mut h, &[u8::from(self.cue_muted)]);
        hash_bytes(&mut h, &[u8::from(self.emergency_silence)]);
        hash_bytes(&mut h, &[self.count_off_progress.state.code()]);
        hash_bytes(&mut h, &self.count_off_progress.elapsed_beats.to_le_bytes());
        for (id, bus) in &self.buses {
            hash_str(&mut h, id.as_str());
            hash_bytes(&mut h, &[bus.kind.code(), u8::from(bus.muted)]);
            hash_f64(&mut h, bus.trim_gain_db);
        }
        for ((src, bus_id), route) in &self.routes {
            hash_bytes(&mut h, &[src.code(), u8::from(route.enabled)]);
            hash_str(&mut h, bus_id.as_str());
            hash_f64(&mut h, route.gain_db);
            hash_f64(&mut h, route.pan);
        }
        for ((trig, target), rule) in &self.ducking_rules {
            hash_bytes(
                &mut h,
                &[trig.code(), target.code(), u8::from(rule.enabled)],
            );
            hash_f64(&mut h, rule.duck_depth_db);
        }
        h
    }

    pub fn capture_snapshot(&self) -> LiveCueRouterSnapshot {
        LiveCueRouterSnapshot {
            version: 1,
            fingerprint: self.state_fingerprint(),
            sample_rate_hz: self.sample_rate_hz,
            bpm: self.bpm,
            time_signature: self.time_signature,
            isolation_policy: self.isolation_policy,
            click_config: self.click_config.clone(),
            count_off_config: self.count_off_config.clone(),
            count_off_progress: self.count_off_progress.clone(),
            cue_muted: self.cue_muted,
            emergency_silence: self.emergency_silence,
            buses: self.buses.clone(),
            routes: self.routes.clone(),
            ducking_rules: self.ducking_rules.clone(),
            active_cues: self.active_cues.clone(),
        }
    }

    pub fn restore_snapshot(&mut self, snapshot: &LiveCueRouterSnapshot) -> RouterResult<()> {
        if snapshot.version != 1 {
            return Err(RouterError::SnapshotMismatch(format!(
                "不支持的快照版本：{}",
                snapshot.version
            )));
        }
        validate_sample_rate(snapshot.sample_rate_hz)?;
        validate_bpm(snapshot.bpm)?;
        snapshot.click_config.validate()?;
        snapshot
            .count_off_config
            .validate(snapshot.time_signature)?;
        self.sample_rate_hz = snapshot.sample_rate_hz;
        self.bpm = snapshot.bpm;
        self.time_signature = snapshot.time_signature;
        self.isolation_policy = snapshot.isolation_policy;
        self.click_config = snapshot.click_config.clone();
        self.count_off_config = snapshot.count_off_config.clone();
        self.count_off_progress = snapshot.count_off_progress.clone();
        self.cue_muted = snapshot.cue_muted;
        self.emergency_silence = snapshot.emergency_silence;
        self.buses = snapshot.buses.clone();
        self.routes = snapshot.routes.clone();
        self.ducking_rules = snapshot.ducking_rules.clone();
        self.active_cues = snapshot.active_cues.clone();
        let actual = self.state_fingerprint();
        if actual != snapshot.fingerprint {
            return Err(RouterError::SnapshotMismatch(format!(
                "指纹不一致：预期 {:#x}，实际 {:#x}",
                snapshot.fingerprint, actual
            )));
        }
        Ok(())
    }

    pub fn format_diagnostic_summary(&self) -> String {
        let audit = self.audit_isolation();
        let status = if audit.is_clean {
            "隔离正常"
        } else {
            "存在串音风险"
        };
        format!(
            "现场返听路由诊断 [{}] | 采样率={}Hz | 速度={:.1} BPM | 拍号={}/{} | 总线={} | 路由={} | 引导路由={} | 告警={}",
            status,
            self.sample_rate_hz,
            self.bpm,
            self.time_signature.numerator(),
            self.time_signature.denominator(),
            audit.total_buses,
            audit.total_routes,
            audit.active_guide_routes,
            audit.warnings.len()
        )
    }
}

#[cfg(test)]
mod tests;
