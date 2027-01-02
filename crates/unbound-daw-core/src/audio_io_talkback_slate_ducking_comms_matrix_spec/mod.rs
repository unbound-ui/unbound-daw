use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_IDENTIFIER_LEN: usize = 64;
const MAX_DISPLAY_NAME_LEN: usize = 96;
const MAX_STATIONS: usize = 64;
const MAX_BUSES: usize = 64;
const MAX_MICS: usize = 64;
const MAX_RULES: usize = 128;
const MAX_SNAPSHOTS: usize = 64;
const MAX_AUDIT_ENTRIES: usize = 512;
const MAX_SLATE_EVENTS: usize = 512;
const MIN_DB: f64 = -120.0;
const MAX_DB: f64 = 18.0;
const MIN_GAIN_LINEAR: f64 = 0.000_001;
const EPSILON_DB: f64 = 1e-6;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

pub type Res<T> = Result<T, CommsError>;

#[derive(Debug, Clone, PartialEq)]
pub enum CommsError {
    EmptyIdentifier(String),
    IdentifierTooLong {
        value: String,
        max_len: usize,
    },
    InvalidIdentifierChar {
        value: String,
        ch: char,
    },
    EmptyDisplayName(String),
    DisplayNameTooLong {
        max_len: usize,
    },
    InvalidDbRange {
        field: String,
        value: f64,
        min: f64,
        max: f64,
    },
    NonFiniteValue {
        field: String,
    },
    InvalidDurationMs {
        field: String,
        value: u64,
        min: u64,
        max: u64,
    },
    InvalidFrequencyHz {
        value: f64,
        min: f64,
        max: f64,
    },
    InvalidPan {
        value: f64,
    },
    InvalidCount {
        field: String,
        value: u32,
        min: u32,
        max: u32,
    },
    InvalidSampleRate {
        value: u32,
    },
    InvalidPriority {
        value: u8,
        max: u8,
    },
    StationNotFound(String),
    StationAlreadyExists(String),
    MicNotFound(String),
    MicAlreadyExists(String),
    BusNotFound(String),
    BusAlreadyExists(String),
    RuleNotFound(String),
    RuleAlreadyExists(String),
    SnapshotNotFound(String),
    SnapshotAlreadyExists(String),
    CapacityExceeded {
        resource: String,
        max: usize,
    },
    FeedbackLoopDetected {
        mic_id: String,
        bus_id: String,
        zone: String,
    },
    RecordingSafetyLock {
        mic_id: String,
        reason: String,
    },
    BroadcastSlateBlocked {
        bus_id: String,
    },
    CrosspointLockedOut {
        mic_id: String,
        bus_id: String,
    },
    DuplicateStationMic {
        mic_id: String,
        existing_station: String,
    },
    InvalidStateTransition {
        from: String,
        to: String,
    },
    InvalidPresetName(String),
    EmptyCrosspointSelection,
    CrosspointNotFound {
        mic_id: String,
        bus_id: String,
    },
    SlateNotArmed,
    TakeCounterUnderflow,
    SnapshotChecksumMismatch {
        id: String,
        expected: u64,
        actual: u64,
    },
}

impl fmt::Display for CommsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier(kind) => write!(f, "{}标识符不能为空", kind),
            Self::IdentifierTooLong { value, max_len } => {
                write!(f, "标识符“{}”长度超过上限 {} 字节", value, max_len)
            }
            Self::InvalidIdentifierChar { value, ch } => {
                write!(
                    f,
                    "标识符“{}”包含非法字符“{}”，仅允许 ASCII 字母、数字、下划线和连字符",
                    value, ch
                )
            }
            Self::EmptyDisplayName(kind) => write!(f, "{}显示名称不能为空", kind),
            Self::DisplayNameTooLong { max_len } => {
                write!(f, "显示名称长度超过上限 {} 个字符", max_len)
            }
            Self::InvalidDbRange {
                field,
                value,
                min,
                max,
            } => {
                write!(
                    f,
                    "参数“{}”电平值 {:.2} dB 超出允许范围 [{:.2}, {:.2}]",
                    field, value, min, max
                )
            }
            Self::NonFiniteValue { field } => {
                write!(f, "参数“{}”必须是有限实数", field)
            }
            Self::InvalidDurationMs {
                field,
                value,
                min,
                max,
            } => {
                write!(
                    f,
                    "参数“{}”时长 {} ms 超出允许范围 [{}, {}]",
                    field, value, min, max
                )
            }
            Self::InvalidFrequencyHz { value, min, max } => {
                write!(
                    f,
                    "频率 {:.2} Hz 超出允许范围 [{:.2}, {:.2}]",
                    value, min, max
                )
            }
            Self::InvalidPan { value } => {
                write!(f, "声像位置 {:.3} 超出允许范围 [-1.0, 1.0]", value)
            }
            Self::InvalidCount {
                field,
                value,
                min,
                max,
            } => {
                write!(
                    f,
                    "参数“{}”计数 {} 超出允许范围 [{}, {}]",
                    field, value, min, max
                )
            }
            Self::InvalidSampleRate { value } => {
                write!(f, "采样率 {} Hz 不在受支持范围 [8000, 384000] 内", value)
            }
            Self::InvalidPriority { value, max } => {
                write!(f, "优先级 {} 超出上限 {}", value, max)
            }
            Self::StationNotFound(id) => write!(f, "未找到对讲工位“{}”", id),
            Self::StationAlreadyExists(id) => write!(f, "对讲工位“{}”已存在", id),
            Self::MicNotFound(id) => write!(f, "未找到对讲麦克风“{}”", id),
            Self::MicAlreadyExists(id) => write!(f, "对讲麦克风“{}”已存在", id),
            Self::BusNotFound(id) => write!(f, "未找到通信总线“{}”", id),
            Self::BusAlreadyExists(id) => write!(f, "通信总线“{}”已存在", id),
            Self::RuleNotFound(id) => write!(f, "未找到自动闪避规则“{}”", id),
            Self::RuleAlreadyExists(id) => write!(f, "自动闪避规则“{}”已存在", id),
            Self::SnapshotNotFound(id) => write!(f, "未找到矩阵快照“{}”", id),
            Self::SnapshotAlreadyExists(id) => write!(f, "矩阵快照“{}”已存在", id),
            Self::CapacityExceeded { resource, max } => {
                write!(f, "资源“{}”已达容量上限 {}", resource, max)
            }
            Self::FeedbackLoopDetected {
                mic_id,
                bus_id,
                zone,
            } => {
                write!(
                    f,
                    "检测到声学反馈啸叫风险：麦克风“{}”与未隔离总线“{}”同处于区域“{}”",
                    mic_id, bus_id, zone
                )
            }
            Self::RecordingSafetyLock { mic_id, reason } => {
                write!(f, "录音安全锁阻止开启麦克风“{}”：{}", mic_id, reason)
            }
            Self::BroadcastSlateBlocked { bus_id } => {
                write!(
                    f,
                    "总线“{}”未开启广播级场记直通保护，已阻止发送场记提示音",
                    bus_id
                )
            }
            Self::CrosspointLockedOut { mic_id, bus_id } => {
                write!(
                    f,
                    "交叉点（麦克风“{}” -> 总线“{}”）已处于锁定禁通状态",
                    mic_id, bus_id
                )
            }
            Self::DuplicateStationMic {
                mic_id,
                existing_station,
            } => {
                write!(
                    f,
                    "麦克风“{}”已被工位“{}”独占绑定",
                    mic_id, existing_station
                )
            }
            Self::InvalidStateTransition { from, to } => {
                write!(f, "非法的对讲状态转换：{} -> {}", from, to)
            }
            Self::InvalidPresetName(name) => write!(f, "未知的通信矩阵预设“{}”", name),
            Self::EmptyCrosspointSelection => write!(f, "至少需要指定一个目标通信总线"),
            Self::CrosspointNotFound { mic_id, bus_id } => {
                write!(f, "未找到交叉点（麦克风“{}” -> 总线“{}”）", mic_id, bus_id)
            }
            Self::SlateNotArmed => write!(f, "场记提示音发生器尚未就绪或未启用"),
            Self::TakeCounterUnderflow => write!(f, "场记条次计数器已为最小值，无法继续回退"),
            Self::SnapshotChecksumMismatch {
                id,
                expected,
                actual,
            } => {
                write!(
                    f,
                    "快照“{}”校验和不匹配：期望 {:016x}，实际 {:016x}",
                    id, expected, actual
                )
            }
        }
    }
}

impl std::error::Error for CommsError {}

fn validate_identifier(kind: &str, raw: &str) -> Res<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(CommsError::EmptyIdentifier(kind.to_string()));
    }
    if trimmed.len() > MAX_IDENTIFIER_LEN {
        return Err(CommsError::IdentifierTooLong {
            value: trimmed.to_string(),
            max_len: MAX_IDENTIFIER_LEN,
        });
    }
    for ch in trimmed.chars() {
        let valid = ch.is_ascii_alphanumeric() || ch == '_' || ch == '-';
        if !valid {
            return Err(CommsError::InvalidIdentifierChar {
                value: trimmed.to_string(),
                ch,
            });
        }
    }
    Ok(trimmed.to_string())
}

fn validate_display_name(kind: &str, raw: &str) -> Res<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(CommsError::EmptyDisplayName(kind.to_string()));
    }
    if trimmed.chars().count() > MAX_DISPLAY_NAME_LEN {
        return Err(CommsError::DisplayNameTooLong {
            max_len: MAX_DISPLAY_NAME_LEN,
        });
    }
    Ok(trimmed.to_string())
}

fn validate_finite(field: &str, value: f64) -> Res<f64> {
    if !value.is_finite() {
        return Err(CommsError::NonFiniteValue {
            field: field.to_string(),
        });
    }
    Ok(value)
}

fn validate_db(field: &str, value: f64, min: f64, max: f64) -> Res<f64> {
    validate_finite(field, value)?;
    if value < min || value > max {
        return Err(CommsError::InvalidDbRange {
            field: field.to_string(),
            value,
            min,
            max,
        });
    }
    Ok(value)
}

fn validate_duration_ms(field: &str, value: u64, min: u64, max: u64) -> Res<u64> {
    if value < min || value > max {
        return Err(CommsError::InvalidDurationMs {
            field: field.to_string(),
            value,
            min,
            max,
        });
    }
    Ok(value)
}

fn validate_frequency_hz(value: f64, min: f64, max: f64) -> Res<f64> {
    validate_finite("frequency_hz", value)?;
    if value < min || value > max {
        return Err(CommsError::InvalidFrequencyHz { value, min, max });
    }
    Ok(value)
}

fn validate_pan(value: f64) -> Res<f64> {
    validate_finite("pan", value)?;
    if value < -1.0 || value > 1.0 {
        return Err(CommsError::InvalidPan { value });
    }
    Ok(value)
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

fn fnv1a_update_str(hash: &mut u64, text: &str) {
    fnv1a_update(hash, &(text.len() as u32).to_le_bytes());
    fnv1a_update(hash, text.as_bytes());
}

fn fnv1a_update_f64(hash: &mut u64, value: f64) {
    let normalized = if value == 0.0 { 0.0 } else { value };
    fnv1a_update(hash, &normalized.to_le_bytes());
}

fn fnv1a_update_bool(hash: &mut u64, value: bool) {
    fnv1a_update(hash, &[u8::from(value)]);
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() || db <= MIN_DB {
        return 0.0;
    }
    let clamped = db.clamp(MIN_DB, MAX_DB);
    10.0_f64.powf(clamped / 20.0)
}

pub fn linear_to_db(linear: f64) -> f64 {
    if !linear.is_finite() || linear <= MIN_GAIN_LINEAR {
        return MIN_DB;
    }
    (20.0 * linear.log10()).clamp(MIN_DB, MAX_DB)
}

pub fn sum_levels_db(levels_db: &[f64]) -> f64 {
    let mut energy = 0.0_f64;
    for &db in levels_db {
        if db.is_finite() && db > MIN_DB {
            let lin = db_to_linear(db);
            energy += lin * lin;
        }
    }
    if energy <= MIN_GAIN_LINEAR * MIN_GAIN_LINEAR {
        return MIN_DB;
    }
    linear_to_db(energy.sqrt())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RoomZone {
    ControlRoom,
    LiveRoom,
    VocalBooth,
    DrumRoom,
    IsoBooth,
    MachineRoom,
    Lobby,
    DirectorSuite,
}

impl RoomZone {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ControlRoom => "控制室",
            Self::LiveRoom => "录音大厅",
            Self::VocalBooth => "人声隔音间",
            Self::DrumRoom => "鼓房",
            Self::IsoBooth => "乐器隔离间",
            Self::MachineRoom => "机房",
            Self::Lobby => "休息厅",
            Self::DirectorSuite => "导演间",
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::ControlRoom => 1,
            Self::LiveRoom => 2,
            Self::VocalBooth => 3,
            Self::DrumRoom => 4,
            Self::IsoBooth => 5,
            Self::MachineRoom => 6,
            Self::Lobby => 7,
            Self::DirectorSuite => 8,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StationRole {
    LeadEngineer,
    AssistantEngineer,
    Producer,
    Director,
    Artist,
    Conductor,
    TechRunner,
}

impl StationRole {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::LeadEngineer => "主录音师",
            Self::AssistantEngineer => "助理录音师",
            Self::Producer => "制作人",
            Self::Director => "导演",
            Self::Artist => "艺人",
            Self::Conductor => "指挥",
            Self::TechRunner => "技术支持",
        }
    }

    pub fn default_priority(self) -> u8 {
        match self {
            Self::Director => 90,
            Self::Producer => 80,
            Self::LeadEngineer => 70,
            Self::Conductor => 65,
            Self::AssistantEngineer => 50,
            Self::TechRunner => 40,
            Self::Artist => 30,
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::LeadEngineer => 1,
            Self::AssistantEngineer => 2,
            Self::Producer => 3,
            Self::Director => 4,
            Self::Artist => 5,
            Self::Conductor => 6,
            Self::TechRunner => 7,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BusKind {
    ControlRoomMonitors,
    StudioCue,
    SlateTrack,
    BroadcastIfb,
    TalentHeadphones,
}

impl BusKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ControlRoomMonitors => "控制室监听音箱",
            Self::StudioCue => "录音室返听总线",
            Self::SlateTrack => "场记轨道",
            Self::BroadcastIfb => "广播返听IFB",
            Self::TalentHeadphones => "艺人耳机监听",
        }
    }

    pub fn is_open_speaker(self) -> bool {
        matches!(self, Self::ControlRoomMonitors)
    }

    pub fn is_headphone_isolated(self) -> bool {
        matches!(self, Self::TalentHeadphones | Self::BroadcastIfb)
    }

    pub fn is_broadcast_sensitive(self) -> bool {
        matches!(self, Self::BroadcastIfb)
    }

    pub fn code(self) -> u8 {
        match self {
            Self::ControlRoomMonitors => 1,
            Self::StudioCue => 2,
            Self::SlateTrack => 3,
            Self::BroadcastIfb => 4,
            Self::TalentHeadphones => 5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RampCurve {
    Linear,
    EqualPower,
    Logarithmic,
    Exponential,
    SCurve,
}

impl RampCurve {
    pub fn evaluate(self, progress: f64) -> f64 {
        let t = progress.clamp(0.0, 1.0);
        match self {
            Self::Linear => t,
            Self::EqualPower => (t * core::f64::consts::FRAC_PI_2).sin(),
            Self::Logarithmic => {
                let k = 9.0_f64;
                (1.0 + k * t).ln() / (1.0 + k).ln()
            }
            Self::Exponential => t * t,
            Self::SCurve => t * t * (3.0 - 2.0 * t),
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::Linear => 1,
            Self::EqualPower => 2,
            Self::Logarithmic => 3,
            Self::Exponential => 4,
            Self::SCurve => 5,
        }
    }
}

pub fn interpolate_db(start_db: f64, target_db: f64, progress: f64, curve: RampCurve) -> f64 {
    let shaped = curve.evaluate(progress);
    (start_db + (target_db - start_db) * shaped).clamp(MIN_DB, MAX_DB)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TransportState {
    Stopped,
    Playing,
    Recording,
    Preroll,
    Postroll,
    Paused,
}

impl TransportState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Stopped => "已停止",
            Self::Playing => "播放中",
            Self::Recording => "录音中",
            Self::Preroll => "预滚中",
            Self::Postroll => "后滚中",
            Self::Paused => "已暂停",
        }
    }

    pub fn is_rolling(self) -> bool {
        matches!(
            self,
            Self::Playing | Self::Recording | Self::Preroll | Self::Postroll
        )
    }

    pub fn is_capturing_audio(self) -> bool {
        matches!(self, Self::Recording | Self::Preroll)
    }

    pub fn code(self) -> u8 {
        match self {
            Self::Stopped => 1,
            Self::Playing => 2,
            Self::Recording => 3,
            Self::Preroll => 4,
            Self::Postroll => 5,
            Self::Paused => 6,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TalkbackMode {
    Momentary,
    Latching,
    AutoOnStop,
    AutoOnStopDelayed,
    HybridMomentaryLatch,
}

impl TalkbackMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Momentary => "点动按住对讲",
            Self::Latching => "锁定自保持",
            Self::AutoOnStop => "停机自动对讲",
            Self::AutoOnStopDelayed => "停机延时自动对讲",
            Self::HybridMomentaryLatch => "短按锁定长按点动混合",
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::Momentary => 1,
            Self::Latching => 2,
            Self::AutoOnStop => 3,
            Self::AutoOnStopDelayed => 4,
            Self::HybridMomentaryLatch => 5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TriggerSource {
    FrontPanelButton,
    Footswitch,
    DawTransport,
    OscRemote,
    MidiCc,
    EmergencyOverride,
}

impl TriggerSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::FrontPanelButton => "面板按键",
            Self::Footswitch => "脚踏开关",
            Self::DawTransport => "宿主走带联动",
            Self::OscRemote => "OSC远程控制",
            Self::MidiCc => "MIDI控制器",
            Self::EmergencyOverride => "紧急强制广播",
        }
    }

    pub fn is_emergency(self) -> bool {
        matches!(self, Self::EmergencyOverride)
    }

    pub fn code(self) -> u8 {
        match self {
            Self::FrontPanelButton => 1,
            Self::Footswitch => 2,
            Self::DawTransport => 3,
            Self::OscRemote => 4,
            Self::MidiCc => 5,
            Self::EmergencyOverride => 6,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TalkbackState {
    Idle,
    Pressed,
    Latched,
    AutoStopPending,
    AutoStopOpen,
    RecordingLocked,
    EmergencyOpen,
}

impl TalkbackState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Idle => "空闲",
            Self::Pressed => "按住开启",
            Self::Latched => "锁定开启",
            Self::AutoStopPending => "停机等待延时开启",
            Self::AutoStopOpen => "停机自动开启",
            Self::RecordingLocked => "录音安全锁定",
            Self::EmergencyOpen => "紧急强开",
        }
    }

    pub fn is_open(self) -> bool {
        matches!(
            self,
            Self::Pressed | Self::Latched | Self::AutoStopOpen | Self::EmergencyOpen
        )
    }

    pub fn code(self) -> u8 {
        match self {
            Self::Idle => 1,
            Self::Pressed => 2,
            Self::Latched => 3,
            Self::AutoStopPending => 4,
            Self::AutoStopOpen => 5,
            Self::RecordingLocked => 6,
            Self::EmergencyOpen => 7,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LatchConfig {
    pub debounce_ms: u64,
    pub hybrid_tap_threshold_ms: u64,
    pub auto_stop_delay_ms: u64,
    pub max_latch_duration_ms: u64,
    pub release_hold_ms: u64,
    pub hard_lock_on_record: bool,
    pub auto_close_on_play: bool,
}

impl Default for LatchConfig {
    fn default() -> Self {
        Self {
            debounce_ms: 25,
            hybrid_tap_threshold_ms: 280,
            auto_stop_delay_ms: 400,
            max_latch_duration_ms: 120_000,
            release_hold_ms: 120,
            hard_lock_on_record: true,
            auto_close_on_play: true,
        }
    }
}

impl LatchConfig {
    pub fn validate(&self) -> Res<()> {
        validate_duration_ms("debounce_ms", self.debounce_ms, 0, 500)?;
        validate_duration_ms(
            "hybrid_tap_threshold_ms",
            self.hybrid_tap_threshold_ms,
            50,
            2000,
        )?;
        validate_duration_ms("auto_stop_delay_ms", self.auto_stop_delay_ms, 0, 10_000)?;
        validate_duration_ms(
            "max_latch_duration_ms",
            self.max_latch_duration_ms,
            1000,
            3_600_000,
        )?;
        validate_duration_ms("release_hold_ms", self.release_hold_ms, 0, 5000)?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TalkbackMicChannel {
    pub id: String,
    pub display_name: String,
    pub zone: RoomZone,
    pub trim_db: f64,
    pub high_pass_hz: f64,
    pub phantom_48v: bool,
    pub vad_enabled: bool,
    pub vad_threshold_dbfs: f64,
    pub vad_hysteresis_db: f64,
    pub vad_open: bool,
    pub muted: bool,
    pub current_input_dbfs: f64,
}

impl TalkbackMicChannel {
    pub fn new(id: &str, display_name: &str, zone: RoomZone) -> Res<Self> {
        let mic_id = validate_identifier("麦克风", id)?;
        let name = validate_display_name("麦克风", display_name)?;
        Ok(Self {
            id: mic_id,
            display_name: name,
            zone,
            trim_db: 0.0,
            high_pass_hz: 120.0,
            phantom_48v: false,
            vad_enabled: false,
            vad_threshold_dbfs: -42.0,
            vad_hysteresis_db: 4.0,
            vad_open: true,
            muted: false,
            current_input_dbfs: MIN_DB,
        })
    }

    pub fn validate(&self) -> Res<()> {
        validate_identifier("麦克风", &self.id)?;
        validate_display_name("麦克风", &self.display_name)?;
        validate_db("trim_db", self.trim_db, -24.0, 24.0)?;
        validate_frequency_hz(self.high_pass_hz, 20.0, 500.0)?;
        validate_db("vad_threshold_dbfs", self.vad_threshold_dbfs, -90.0, -6.0)?;
        validate_db("vad_hysteresis_db", self.vad_hysteresis_db, 0.5, 18.0)?;
        validate_db(
            "current_input_dbfs",
            self.current_input_dbfs,
            MIN_DB,
            MAX_DB,
        )?;
        Ok(())
    }

    pub fn update_input_level(&mut self, input_dbfs: f64) -> Res<bool> {
        let level = validate_db("current_input_dbfs", input_dbfs, MIN_DB, MAX_DB)?;
        self.current_input_dbfs = level;
        if !self.vad_enabled {
            self.vad_open = true;
            return Ok(true);
        }
        if self.vad_open {
            if level < self.vad_threshold_dbfs - self.vad_hysteresis_db {
                self.vad_open = false;
            }
        } else if level >= self.vad_threshold_dbfs {
            self.vad_open = true;
        }
        Ok(self.vad_open)
    }

    pub fn effective_output_dbfs(&self) -> f64 {
        if self.muted || (self.vad_enabled && !self.vad_open) || self.current_input_dbfs <= MIN_DB {
            return MIN_DB;
        }
        (self.current_input_dbfs + self.trim_db).clamp(MIN_DB, MAX_DB)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TalkbackStation {
    pub id: String,
    pub display_name: String,
    pub role: StationRole,
    pub zone: RoomZone,
    pub mic_id: String,
    pub mode: TalkbackMode,
    pub state: TalkbackState,
    pub latch_config: LatchConfig,
    pub priority: u8,
    pub active_trigger: Option<TriggerSource>,
    pub state_entered_ms: u64,
    pub last_edge_ms: Option<u64>,
    pub press_started_ms: Option<u64>,
    pub hold_until_ms: Option<u64>,
    pub target_buses: BTreeSet<String>,
}

impl TalkbackStation {
    pub fn new(
        id: &str,
        display_name: &str,
        role: StationRole,
        zone: RoomZone,
        mic_id: &str,
        mode: TalkbackMode,
    ) -> Res<Self> {
        let station_id = validate_identifier("工位", id)?;
        let name = validate_display_name("工位", display_name)?;
        let valid_mic = validate_identifier("麦克风", mic_id)?;
        Ok(Self {
            id: station_id,
            display_name: name,
            role,
            zone,
            mic_id: valid_mic,
            mode,
            state: TalkbackState::Idle,
            latch_config: LatchConfig::default(),
            priority: role.default_priority(),
            active_trigger: None,
            state_entered_ms: 0,
            last_edge_ms: None,
            press_started_ms: None,
            hold_until_ms: None,
            target_buses: BTreeSet::new(),
        })
    }

    pub fn is_open(&self, now_ms: u64) -> bool {
        if self.state.is_open() {
            return true;
        }
        matches!(self.hold_until_ms, Some(until) if now_ms < until)
    }

    pub fn handle_press(
        &mut self,
        source: TriggerSource,
        transport: TransportState,
        now_ms: u64,
    ) -> Res<bool> {
        if let Some(last) = self.last_edge_ms {
            if now_ms < last.saturating_add(self.latch_config.debounce_ms) && !source.is_emergency()
            {
                return Ok(false);
            }
        }
        self.last_edge_ms = Some(now_ms);

        if source.is_emergency() {
            self.state = TalkbackState::EmergencyOpen;
            self.active_trigger = Some(source);
            self.state_entered_ms = now_ms;
            self.hold_until_ms = None;
            return Ok(true);
        }

        if transport.is_capturing_audio() && self.latch_config.hard_lock_on_record {
            self.state = TalkbackState::RecordingLocked;
            self.state_entered_ms = now_ms;
            self.active_trigger = None;
            return Err(CommsError::RecordingSafetyLock {
                mic_id: self.mic_id.clone(),
                reason: "当前处于录音或预滚阶段，安全锁禁止非紧急对讲开启".to_string(),
            });
        }

        match self.mode {
            TalkbackMode::Momentary
            | TalkbackMode::AutoOnStop
            | TalkbackMode::AutoOnStopDelayed => {
                self.state = TalkbackState::Pressed;
                self.active_trigger = Some(source);
                self.press_started_ms = Some(now_ms);
                self.state_entered_ms = now_ms;
                self.hold_until_ms = None;
                Ok(true)
            }
            TalkbackMode::Latching => {
                if self.state == TalkbackState::Latched {
                    self.state = TalkbackState::Idle;
                    self.active_trigger = None;
                    self.state_entered_ms = now_ms;
                    self.hold_until_ms =
                        Some(now_ms.saturating_add(self.latch_config.release_hold_ms));
                } else {
                    self.state = TalkbackState::Latched;
                    self.active_trigger = Some(source);
                    self.state_entered_ms = now_ms;
                    self.hold_until_ms = None;
                }
                Ok(true)
            }
            TalkbackMode::HybridMomentaryLatch => {
                if self.state == TalkbackState::Latched {
                    self.state = TalkbackState::Idle;
                    self.active_trigger = None;
                    self.press_started_ms = None;
                    self.state_entered_ms = now_ms;
                    self.hold_until_ms =
                        Some(now_ms.saturating_add(self.latch_config.release_hold_ms));
                } else {
                    self.state = TalkbackState::Pressed;
                    self.active_trigger = Some(source);
                    self.press_started_ms = Some(now_ms);
                    self.state_entered_ms = now_ms;
                    self.hold_until_ms = None;
                }
                Ok(true)
            }
        }
    }

    pub fn handle_release(&mut self, source: TriggerSource, now_ms: u64) -> bool {
        self.last_edge_ms = Some(now_ms);
        if source.is_emergency() && self.state == TalkbackState::EmergencyOpen {
            self.state = TalkbackState::Idle;
            self.active_trigger = None;
            self.state_entered_ms = now_ms;
            self.hold_until_ms = Some(now_ms.saturating_add(self.latch_config.release_hold_ms));
            return true;
        }
        match self.mode {
            TalkbackMode::Momentary
            | TalkbackMode::AutoOnStop
            | TalkbackMode::AutoOnStopDelayed => {
                if self.state == TalkbackState::Pressed {
                    self.state = TalkbackState::Idle;
                    self.active_trigger = None;
                    self.press_started_ms = None;
                    self.state_entered_ms = now_ms;
                    self.hold_until_ms =
                        Some(now_ms.saturating_add(self.latch_config.release_hold_ms));
                    return true;
                }
                false
            }
            TalkbackMode::Latching => false,
            TalkbackMode::HybridMomentaryLatch => {
                if self.state == TalkbackState::Pressed {
                    let elapsed = self
                        .press_started_ms
                        .map(|start| now_ms.saturating_sub(start))
                        .unwrap_or(0);
                    self.press_started_ms = None;
                    if elapsed <= self.latch_config.hybrid_tap_threshold_ms {
                        self.state = TalkbackState::Latched;
                        self.state_entered_ms = now_ms;
                    } else {
                        self.state = TalkbackState::Idle;
                        self.active_trigger = None;
                        self.state_entered_ms = now_ms;
                        self.hold_until_ms =
                            Some(now_ms.saturating_add(self.latch_config.release_hold_ms));
                    }
                    return true;
                }
                false
            }
        }
    }

    pub fn apply_transport(&mut self, transport: TransportState, now_ms: u64) -> bool {
        if self.state == TalkbackState::EmergencyOpen {
            return false;
        }
        if transport.is_capturing_audio() && self.latch_config.hard_lock_on_record {
            let changed = self.state != TalkbackState::RecordingLocked;
            self.state = TalkbackState::RecordingLocked;
            self.active_trigger = None;
            self.press_started_ms = None;
            self.hold_until_ms = None;
            self.state_entered_ms = now_ms;
            return changed;
        }
        if self.state == TalkbackState::RecordingLocked && !transport.is_capturing_audio() {
            self.state = TalkbackState::Idle;
            self.state_entered_ms = now_ms;
        }
        if transport.is_rolling() && self.latch_config.auto_close_on_play {
            if matches!(
                self.state,
                TalkbackState::AutoStopOpen
                    | TalkbackState::AutoStopPending
                    | TalkbackState::Latched
            ) {
                self.state = TalkbackState::Idle;
                self.active_trigger = None;
                self.hold_until_ms = None;
                self.state_entered_ms = now_ms;
                return true;
            }
        }
        if transport == TransportState::Stopped {
            match self.mode {
                TalkbackMode::AutoOnStop => {
                    if self.state != TalkbackState::AutoStopOpen {
                        self.state = TalkbackState::AutoStopOpen;
                        self.active_trigger = Some(TriggerSource::DawTransport);
                        self.state_entered_ms = now_ms;
                        return true;
                    }
                }
                TalkbackMode::AutoOnStopDelayed => {
                    if self.state == TalkbackState::Idle {
                        self.state = TalkbackState::AutoStopPending;
                        self.active_trigger = Some(TriggerSource::DawTransport);
                        self.state_entered_ms = now_ms;
                        return true;
                    }
                }
                _ => {}
            }
        }
        false
    }

    pub fn tick(&mut self, now_ms: u64) -> bool {
        let mut changed = false;
        if let Some(until) = self.hold_until_ms {
            if now_ms >= until {
                self.hold_until_ms = None;
                changed = true;
            }
        }
        match self.state {
            TalkbackState::AutoStopPending => {
                if now_ms.saturating_sub(self.state_entered_ms)
                    >= self.latch_config.auto_stop_delay_ms
                {
                    self.state = TalkbackState::AutoStopOpen;
                    self.state_entered_ms = now_ms;
                    changed = true;
                }
            }
            TalkbackState::Latched => {
                if now_ms.saturating_sub(self.state_entered_ms)
                    >= self.latch_config.max_latch_duration_ms
                {
                    self.state = TalkbackState::Idle;
                    self.active_trigger = None;
                    self.state_entered_ms = now_ms;
                    changed = true;
                }
            }
            _ => {}
        }
        changed
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SlateConfig {
    pub armed: bool,
    pub tone_frequency_hz: f64,
    pub tone_level_dbfs: f64,
    pub beep_count: u32,
    pub beep_duration_ms: u64,
    pub beep_gap_ms: u64,
    pub fade_ms: u64,
    pub allow_broadcast_slate: bool,
    pub scene_code: String,
    pub next_take_number: u32,
    pub auto_increment_take: bool,
}

impl Default for SlateConfig {
    fn default() -> Self {
        Self {
            armed: true,
            tone_frequency_hz: 1000.0,
            tone_level_dbfs: -18.0,
            beep_count: 1,
            beep_duration_ms: 250,
            beep_gap_ms: 150,
            fade_ms: 10,
            allow_broadcast_slate: false,
            scene_code: "S01".to_string(),
            next_take_number: 1,
            auto_increment_take: true,
        }
    }
}

impl SlateConfig {
    pub fn validate(&self) -> Res<()> {
        validate_frequency_hz(self.tone_frequency_hz, 20.0, 20_000.0)?;
        validate_db("tone_level_dbfs", self.tone_level_dbfs, -60.0, -3.0)?;
        if self.beep_count == 0 || self.beep_count > 10 {
            return Err(CommsError::InvalidCount {
                field: "beep_count".to_string(),
                value: self.beep_count,
                min: 1,
                max: 10,
            });
        }
        validate_duration_ms("beep_duration_ms", self.beep_duration_ms, 20, 3000)?;
        validate_duration_ms("beep_gap_ms", self.beep_gap_ms, 0, 2000)?;
        validate_duration_ms("fade_ms", self.fade_ms, 0, self.beep_duration_ms / 2)?;
        validate_identifier("场次", &self.scene_code)?;
        if self.next_take_number == 0 || self.next_take_number > 9999 {
            return Err(CommsError::InvalidCount {
                field: "next_take_number".to_string(),
                value: self.next_take_number,
                min: 1,
                max: 9999,
            });
        }
        Ok(())
    }

    pub fn total_duration_ms(&self) -> u64 {
        let count = u64::from(self.beep_count);
        if count == 0 {
            return 0;
        }
        count
            .saturating_mul(self.beep_duration_ms)
            .saturating_add(count.saturating_sub(1).saturating_mul(self.beep_gap_ms))
    }

    pub fn format_take_label(&self, take_number: u32) -> String {
        format!("{}_T{:03}", self.scene_code, take_number)
    }

    pub fn rewind_take(&mut self) -> Res<u32> {
        if self.next_take_number <= 1 {
            return Err(CommsError::TakeCounterUnderflow);
        }
        self.next_take_number -= 1;
        Ok(self.next_take_number)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SlateEvent {
    pub sequence: u64,
    pub timestamp_ms: u64,
    pub take_label: String,
    pub source_station: String,
    pub target_buses: BTreeSet<String>,
    pub tone_frequency_hz: f64,
    pub peak_dbfs: f64,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CrosspointMode {
    Off,
    Active,
    Dimmed,
    SoloOverride,
    ListenOnly,
    LockedOut,
}

impl CrosspointMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "关闭",
            Self::Active => "直通开启",
            Self::Dimmed => "衰减开启",
            Self::SoloOverride => "独奏强制直通",
            Self::ListenOnly => "仅监听",
            Self::LockedOut => "锁定禁通",
        }
    }

    pub fn passes_audio(self) -> bool {
        matches!(self, Self::Active | Self::Dimmed | Self::SoloOverride)
    }

    pub fn code(self) -> u8 {
        match self {
            Self::Off => 1,
            Self::Active => 2,
            Self::Dimmed => 3,
            Self::SoloOverride => 4,
            Self::ListenOnly => 5,
            Self::LockedOut => 6,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatrixCrosspoint {
    pub mic_id: String,
    pub bus_id: String,
    pub mode: CrosspointMode,
    pub gain_db: f64,
    pub pan: f64,
    pub mono_folddown: bool,
    pub polarity_invert: bool,
    pub priority: u8,
    pub duck_rule_id: Option<String>,
}

impl MatrixCrosspoint {
    pub fn new(mic_id: &str, bus_id: &str, mode: CrosspointMode, gain_db: f64) -> Res<Self> {
        let m = validate_identifier("麦克风", mic_id)?;
        let b = validate_identifier("总线", bus_id)?;
        let g = validate_db("gain_db", gain_db, MIN_DB, MAX_DB)?;
        Ok(Self {
            mic_id: m,
            bus_id: b,
            mode,
            gain_db: g,
            pan: 0.0,
            mono_folddown: false,
            polarity_invert: false,
            priority: 50,
            duck_rule_id: None,
        })
    }

    pub fn validate(&self) -> Res<()> {
        validate_identifier("麦克风", &self.mic_id)?;
        validate_identifier("总线", &self.bus_id)?;
        validate_db("gain_db", self.gain_db, MIN_DB, MAX_DB)?;
        validate_pan(self.pan)?;
        if self.priority > 100 {
            return Err(CommsError::InvalidPriority {
                value: self.priority,
                max: 100,
            });
        }
        if let Some(ref rule_id) = self.duck_rule_id {
            validate_identifier("闪避规则", rule_id)?;
        }
        Ok(())
    }

    pub fn effective_gain_db(&self, dim_offset_db: f64) -> f64 {
        match self.mode {
            CrosspointMode::Off | CrosspointMode::ListenOnly | CrosspointMode::LockedOut => MIN_DB,
            CrosspointMode::Active | CrosspointMode::SoloOverride => self.gain_db,
            CrosspointMode::Dimmed => (self.gain_db + dim_offset_db).clamp(MIN_DB, MAX_DB),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HeadphoneBus {
    pub id: String,
    pub display_name: String,
    pub kind: BusKind,
    pub zone: RoomZone,
    pub program_level_dbfs: f64,
    pub output_trim_db: f64,
    pub max_safe_gain_db: f64,
    pub dim_floor_db: f64,
    pub is_stereo: bool,
    pub interruptible_ifb: bool,
    pub muted: bool,
}

impl HeadphoneBus {
    pub fn new(id: &str, display_name: &str, kind: BusKind, zone: RoomZone) -> Res<Self> {
        let bus_id = validate_identifier("总线", id)?;
        let name = validate_display_name("总线", display_name)?;
        Ok(Self {
            id: bus_id,
            display_name: name,
            kind,
            zone,
            program_level_dbfs: -18.0,
            output_trim_db: 0.0,
            max_safe_gain_db: -1.0,
            dim_floor_db: -48.0,
            is_stereo: !matches!(kind, BusKind::SlateTrack),
            interruptible_ifb: matches!(kind, BusKind::BroadcastIfb),
            muted: false,
        })
    }

    pub fn validate(&self) -> Res<()> {
        validate_identifier("总线", &self.id)?;
        validate_display_name("总线", &self.display_name)?;
        validate_db(
            "program_level_dbfs",
            self.program_level_dbfs,
            MIN_DB,
            MAX_DB,
        )?;
        validate_db("output_trim_db", self.output_trim_db, -24.0, 24.0)?;
        validate_db("max_safe_gain_db", self.max_safe_gain_db, -24.0, MAX_DB)?;
        validate_db("dim_floor_db", self.dim_floor_db, MIN_DB, -6.0)?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DuckingRule {
    pub id: String,
    pub target_bus_id: String,
    pub trigger_station_id: Option<String>,
    pub attenuation_db: f64,
    pub attack_ms: u64,
    pub hold_ms: u64,
    pub release_ms: u64,
    pub curve: RampCurve,
    pub priority: u8,
    pub respect_vad: bool,
    pub enabled: bool,
}

impl DuckingRule {
    pub fn new(
        id: &str,
        target_bus_id: &str,
        attenuation_db: f64,
        attack_ms: u64,
        hold_ms: u64,
        release_ms: u64,
        curve: RampCurve,
    ) -> Res<Self> {
        let rule_id = validate_identifier("闪避规则", id)?;
        let bus_id = validate_identifier("总线", target_bus_id)?;
        let att = validate_db("attenuation_db", attenuation_db, -96.0, 0.0)?;
        validate_duration_ms("attack_ms", attack_ms, 0, 5000)?;
        validate_duration_ms("hold_ms", hold_ms, 0, 10_000)?;
        validate_duration_ms("release_ms", release_ms, 0, 10_000)?;
        Ok(Self {
            id: rule_id,
            target_bus_id: bus_id,
            trigger_station_id: None,
            attenuation_db: att,
            attack_ms,
            hold_ms,
            release_ms,
            curve,
            priority: 50,
            respect_vad: false,
            enabled: true,
        })
    }

    pub fn validate(&self) -> Res<()> {
        validate_identifier("闪避规则", &self.id)?;
        validate_identifier("总线", &self.target_bus_id)?;
        if let Some(ref sid) = self.trigger_station_id {
            validate_identifier("工位", sid)?;
        }
        validate_db("attenuation_db", self.attenuation_db, -96.0, 0.0)?;
        validate_duration_ms("attack_ms", self.attack_ms, 0, 5000)?;
        validate_duration_ms("hold_ms", self.hold_ms, 0, 10_000)?;
        validate_duration_ms("release_ms", self.release_ms, 0, 10_000)?;
        if self.priority > 100 {
            return Err(CommsError::InvalidPriority {
                value: self.priority,
                max: 100,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnvelopePhase {
    Idle,
    Attack,
    Hold,
    Release,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DuckingEnvelopeState {
    pub bus_id: String,
    pub phase: EnvelopePhase,
    pub current_db: f64,
    pub start_db: f64,
    pub target_db: f64,
    pub phase_started_ms: u64,
    pub last_active_ms: Option<u64>,
    pub active_rule_id: Option<String>,
    pub active_priority: u8,
    pub attack_ms: u64,
    pub hold_ms: u64,
    pub release_ms: u64,
    pub curve: RampCurve,
}

impl DuckingEnvelopeState {
    pub fn new(bus_id: &str) -> Self {
        Self {
            bus_id: bus_id.to_string(),
            phase: EnvelopePhase::Idle,
            current_db: 0.0,
            start_db: 0.0,
            target_db: 0.0,
            phase_started_ms: 0,
            last_active_ms: None,
            active_rule_id: None,
            active_priority: 0,
            attack_ms: 20,
            hold_ms: 150,
            release_ms: 350,
            curve: RampCurve::EqualPower,
        }
    }

    pub fn update(&mut self, winning_rule: Option<&DuckingRule>, floor_db: f64, now_ms: u64) {
        if let Some(rule) = winning_rule {
            let target = rule.attenuation_db.max(floor_db);
            let need_retarget = self.active_rule_id.as_deref() != Some(rule.id.as_str())
                || (self.target_db - target).abs() > EPSILON_DB
                || !matches!(self.phase, EnvelopePhase::Attack | EnvelopePhase::Hold);
            self.last_active_ms = Some(now_ms);
            self.attack_ms = rule.attack_ms;
            self.hold_ms = rule.hold_ms;
            self.release_ms = rule.release_ms;
            self.curve = rule.curve;
            self.active_priority = rule.priority;
            self.active_rule_id = Some(rule.id.clone());
            if need_retarget {
                self.start_db = self.current_db;
                self.target_db = target;
                self.phase_started_ms = now_ms;
                if self.attack_ms == 0 || (self.current_db - target).abs() <= EPSILON_DB {
                    self.current_db = target;
                    self.phase = EnvelopePhase::Hold;
                } else {
                    self.phase = EnvelopePhase::Attack;
                }
            }
        }

        match self.phase {
            EnvelopePhase::Idle => {
                self.current_db = 0.0;
            }
            EnvelopePhase::Attack => {
                let elapsed = now_ms.saturating_sub(self.phase_started_ms);
                if self.attack_ms == 0 || elapsed >= self.attack_ms {
                    self.current_db = self.target_db;
                    self.phase = EnvelopePhase::Hold;
                    self.phase_started_ms = now_ms;
                } else {
                    let progress = elapsed as f64 / self.attack_ms as f64;
                    self.current_db =
                        interpolate_db(self.start_db, self.target_db, progress, self.curve);
                }
            }
            EnvelopePhase::Hold => {
                if winning_rule.is_none() {
                    let last = self.last_active_ms.unwrap_or(self.phase_started_ms);
                    if now_ms.saturating_sub(last) >= self.hold_ms {
                        self.start_db = self.current_db;
                        self.target_db = 0.0;
                        self.phase_started_ms = now_ms;
                        if self.release_ms == 0 {
                            self.current_db = 0.0;
                            self.phase = EnvelopePhase::Idle;
                            self.active_rule_id = None;
                            self.active_priority = 0;
                        } else {
                            self.phase = EnvelopePhase::Release;
                        }
                    }
                } else {
                    self.current_db = self.target_db;
                }
            }
            EnvelopePhase::Release => {
                if winning_rule.is_some() {
                    return;
                }
                let elapsed = now_ms.saturating_sub(self.phase_started_ms);
                if self.release_ms == 0 || elapsed >= self.release_ms {
                    self.current_db = 0.0;
                    self.phase = EnvelopePhase::Idle;
                    self.active_rule_id = None;
                    self.active_priority = 0;
                } else {
                    let progress = elapsed as f64 / self.release_ms as f64;
                    self.current_db = interpolate_db(self.start_db, 0.0, progress, self.curve);
                }
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BusMixEvaluation {
    pub bus_id: String,
    pub program_duck_db: f64,
    pub effective_program_dbfs: f64,
    pub talkback_sum_dbfs: f64,
    pub combined_output_dbfs: f64,
    pub peak_headroom_db: f64,
    pub safety_limit_exceeded: bool,
    pub active_mics: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatrixSnapshot {
    pub id: String,
    pub label: String,
    pub crosspoints: BTreeMap<(String, String), MatrixCrosspoint>,
    pub ducking_rules: BTreeMap<String, DuckingRule>,
    pub slate_config: SlateConfig,
    pub checksum: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SnapshotDiff {
    pub changed_crosspoints: BTreeSet<(String, String)>,
    pub added_crosspoints: BTreeSet<(String, String)>,
    pub removed_crosspoints: BTreeSet<(String, String)>,
    pub changed_rules: BTreeSet<String>,
    pub slate_changed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CommsAuditEvent {
    pub sequence: u64,
    pub timestamp_ms: u64,
    pub category: String,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CommsHealthReport {
    pub transport: TransportState,
    pub station_count: usize,
    pub bus_count: usize,
    pub mic_count: usize,
    pub active_talkback_stations: BTreeSet<String>,
    pub ducked_buses: BTreeSet<String>,
    pub recording_locked_stations: BTreeSet<String>,
    pub feedback_risks: Vec<String>,
    pub safety_limit_buses: BTreeSet<String>,
    pub matrix_checksum: u64,
    pub summary_lines: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StudioPreset {
    TrackingVocal,
    FullBandLiveRoom,
    FilmScoringSlate,
    BroadcastIfb,
    RemoteOverdub,
    EmergencyPageAll,
}

impl StudioPreset {
    pub fn from_name(name: &str) -> Res<Self> {
        match name.trim() {
            "tracking_vocal" => Ok(Self::TrackingVocal),
            "full_band_live_room" => Ok(Self::FullBandLiveRoom),
            "film_scoring_slate" => Ok(Self::FilmScoringSlate),
            "broadcast_ifb" => Ok(Self::BroadcastIfb),
            "remote_overdub" => Ok(Self::RemoteOverdub),
            "emergency_page_all" => Ok(Self::EmergencyPageAll),
            other => Err(CommsError::InvalidPresetName(other.to_string())),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::TrackingVocal => "人声录制对讲模板",
            Self::FullBandLiveRoom => "全乐队棚录对讲模板",
            Self::FilmScoringSlate => "电影配乐场记模板",
            Self::BroadcastIfb => "广播IFB插话返听模板",
            Self::RemoteOverdub => "远程配唱补录模板",
            Self::EmergencyPageAll => "紧急全员广播模板",
        }
    }
}

#[derive(Debug, Clone)]
pub struct CommsCoordinator {
    pub sample_rate_hz: u32,
    pub transport: TransportState,
    pub mics: BTreeMap<String, TalkbackMicChannel>,
    pub buses: BTreeMap<String, HeadphoneBus>,
    pub stations: BTreeMap<String, TalkbackStation>,
    pub crosspoints: BTreeMap<(String, String), MatrixCrosspoint>,
    pub ducking_rules: BTreeMap<String, DuckingRule>,
    pub envelopes: BTreeMap<String, DuckingEnvelopeState>,
    pub slate_config: SlateConfig,
    pub slate_events: Vec<SlateEvent>,
    pub snapshots: BTreeMap<String, MatrixSnapshot>,
    pub audit_log: Vec<CommsAuditEvent>,
    next_sequence: u64,
    next_slate_sequence: u64,
}

impl CommsCoordinator {
    pub fn new(sample_rate_hz: u32) -> Res<Self> {
        if !(8000..=384_000).contains(&sample_rate_hz) {
            return Err(CommsError::InvalidSampleRate {
                value: sample_rate_hz,
            });
        }
        Ok(Self {
            sample_rate_hz,
            transport: TransportState::Stopped,
            mics: BTreeMap::new(),
            buses: BTreeMap::new(),
            stations: BTreeMap::new(),
            crosspoints: BTreeMap::new(),
            ducking_rules: BTreeMap::new(),
            envelopes: BTreeMap::new(),
            slate_config: SlateConfig::default(),
            slate_events: Vec::new(),
            snapshots: BTreeMap::new(),
            audit_log: Vec::new(),
            next_sequence: 1,
            next_slate_sequence: 1,
        })
    }

    pub fn record_audit(&mut self, timestamp_ms: u64, category: &str, detail: String) {
        if self.audit_log.len() >= MAX_AUDIT_ENTRIES {
            let overflow = self.audit_log.len() + 1 - MAX_AUDIT_ENTRIES;
            self.audit_log.drain(0..overflow);
        }
        self.audit_log.push(CommsAuditEvent {
            sequence: self.next_sequence,
            timestamp_ms,
            category: category.to_string(),
            detail,
        });
        self.next_sequence += 1;
    }

    pub fn register_mic(&mut self, mic: TalkbackMicChannel) -> Res<()> {
        mic.validate()?;
        if self.mics.contains_key(&mic.id) {
            return Err(CommsError::MicAlreadyExists(mic.id));
        }
        if self.mics.len() >= MAX_MICS {
            return Err(CommsError::CapacityExceeded {
                resource: "麦克风".to_string(),
                max: MAX_MICS,
            });
        }
        self.mics.insert(mic.id.clone(), mic);
        Ok(())
    }

    pub fn register_bus(&mut self, bus: HeadphoneBus) -> Res<()> {
        bus.validate()?;
        if self.buses.contains_key(&bus.id) {
            return Err(CommsError::BusAlreadyExists(bus.id));
        }
        if self.buses.len() >= MAX_BUSES {
            return Err(CommsError::CapacityExceeded {
                resource: "通信总线".to_string(),
                max: MAX_BUSES,
            });
        }
        let id = bus.id.clone();
        self.buses.insert(id.clone(), bus);
        self.envelopes
            .insert(id.clone(), DuckingEnvelopeState::new(&id));
        Ok(())
    }

    pub fn register_station(&mut self, station: TalkbackStation) -> Res<()> {
        station.latch_config.validate()?;
        if self.stations.contains_key(&station.id) {
            return Err(CommsError::StationAlreadyExists(station.id));
        }
        if self.stations.len() >= MAX_STATIONS {
            return Err(CommsError::CapacityExceeded {
                resource: "对讲工位".to_string(),
                max: MAX_STATIONS,
            });
        }
        if !self.mics.contains_key(&station.mic_id) {
            return Err(CommsError::MicNotFound(station.mic_id));
        }
        for existing in self.stations.values() {
            if existing.mic_id == station.mic_id {
                return Err(CommsError::DuplicateStationMic {
                    mic_id: station.mic_id,
                    existing_station: existing.id.clone(),
                });
            }
        }
        for bus_id in &station.target_buses {
            if !self.buses.contains_key(bus_id) {
                return Err(CommsError::BusNotFound(bus_id.clone()));
            }
        }
        self.stations.insert(station.id.clone(), station);
        Ok(())
    }

    pub fn register_ducking_rule(&mut self, rule: DuckingRule) -> Res<()> {
        rule.validate()?;
        if self.ducking_rules.contains_key(&rule.id) {
            return Err(CommsError::RuleAlreadyExists(rule.id));
        }
        if self.ducking_rules.len() >= MAX_RULES {
            return Err(CommsError::CapacityExceeded {
                resource: "闪避规则".to_string(),
                max: MAX_RULES,
            });
        }
        if !self.buses.contains_key(&rule.target_bus_id) {
            return Err(CommsError::BusNotFound(rule.target_bus_id));
        }
        if let Some(ref sid) = rule.trigger_station_id {
            if !self.stations.contains_key(sid) {
                return Err(CommsError::StationNotFound(sid.clone()));
            }
        }
        self.ducking_rules.insert(rule.id.clone(), rule);
        Ok(())
    }

    pub fn set_crosspoint(&mut self, cp: MatrixCrosspoint) -> Res<()> {
        cp.validate()?;
        let mic = self
            .mics
            .get(&cp.mic_id)
            .ok_or_else(|| CommsError::MicNotFound(cp.mic_id.clone()))?;
        let bus = self
            .buses
            .get(&cp.bus_id)
            .ok_or_else(|| CommsError::BusNotFound(cp.bus_id.clone()))?;
        if let Some(ref rule_id) = cp.duck_rule_id {
            if !self.ducking_rules.contains_key(rule_id) {
                return Err(CommsError::RuleNotFound(rule_id.clone()));
            }
        }
        if cp.mode.passes_audio() && bus.kind.is_open_speaker() && mic.zone == bus.zone {
            return Err(CommsError::FeedbackLoopDetected {
                mic_id: cp.mic_id,
                bus_id: cp.bus_id,
                zone: mic.zone.as_str().to_string(),
            });
        }
        let key = (cp.mic_id.clone(), cp.bus_id.clone());
        if let Some(existing) = self.crosspoints.get(&key) {
            if existing.mode == CrosspointMode::LockedOut && cp.mode != CrosspointMode::LockedOut {
                return Err(CommsError::CrosspointLockedOut {
                    mic_id: cp.mic_id,
                    bus_id: cp.bus_id,
                });
            }
        }
        self.crosspoints.insert(key, cp);
        Ok(())
    }

    pub fn unlock_crosspoint(
        &mut self,
        mic_id: &str,
        bus_id: &str,
        new_mode: CrosspointMode,
    ) -> Res<()> {
        let key = (mic_id.to_string(), bus_id.to_string());
        let cp = self
            .crosspoints
            .get_mut(&key)
            .ok_or_else(|| CommsError::CrosspointNotFound {
                mic_id: mic_id.to_string(),
                bus_id: bus_id.to_string(),
            })?;
        cp.mode = new_mode;
        Ok(())
    }

    pub fn route_station_to_zone(
        &mut self,
        station_id: &str,
        zone: RoomZone,
        mode: CrosspointMode,
        gain_db: f64,
    ) -> Res<usize> {
        let mic_id = self
            .stations
            .get(station_id)
            .ok_or_else(|| CommsError::StationNotFound(station_id.to_string()))?
            .mic_id
            .clone();
        let target_ids: Vec<String> = self
            .buses
            .values()
            .filter(|bus| bus.zone == zone && !bus.kind.is_open_speaker())
            .map(|bus| bus.id.clone())
            .collect();
        if target_ids.is_empty() {
            return Err(CommsError::EmptyCrosspointSelection);
        }
        for bus_id in &target_ids {
            let cp = MatrixCrosspoint::new(&mic_id, bus_id, mode, gain_db)?;
            self.set_crosspoint(cp)?;
            if let Some(station) = self.stations.get_mut(station_id) {
                station.target_buses.insert(bus_id.clone());
            }
        }
        Ok(target_ids.len())
    }

    pub fn set_transport(&mut self, transport: TransportState, now_ms: u64) {
        self.transport = transport;
        let station_ids: Vec<String> = self.stations.keys().cloned().collect();
        let mut changed_count = 0usize;
        for sid in station_ids {
            if let Some(station) = self.stations.get_mut(&sid) {
                if station.apply_transport(transport, now_ms) {
                    changed_count += 1;
                }
            }
        }
        self.tick(now_ms);
        self.record_audit(
            now_ms,
            "走带状态",
            format!(
                "切换至{}，联动工位状态变更 {} 个",
                transport.as_str(),
                changed_count
            ),
        );
    }

    pub fn press_station(
        &mut self,
        station_id: &str,
        source: TriggerSource,
        now_ms: u64,
    ) -> Res<bool> {
        let transport = self.transport;
        let station = self
            .stations
            .get_mut(station_id)
            .ok_or_else(|| CommsError::StationNotFound(station_id.to_string()))?;
        let changed = station.handle_press(source, transport, now_ms)?;
        let state_label = station.state.as_str().to_string();
        if changed {
            self.record_audit(
                now_ms,
                "对讲触发",
                format!(
                    "工位 {} 由 {} 触发，进入{}",
                    station_id,
                    source.as_str(),
                    state_label
                ),
            );
        }
        self.tick(now_ms);
        Ok(changed)
    }

    pub fn release_station(
        &mut self,
        station_id: &str,
        source: TriggerSource,
        now_ms: u64,
    ) -> Res<bool> {
        let station = self
            .stations
            .get_mut(station_id)
            .ok_or_else(|| CommsError::StationNotFound(station_id.to_string()))?;
        let changed = station.handle_release(source, now_ms);
        if changed {
            self.record_audit(
                now_ms,
                "对讲释放",
                format!("工位 {} 由 {} 释放", station_id, source.as_str()),
            );
        }
        self.tick(now_ms);
        Ok(changed)
    }

    pub fn trigger_slate(
        &mut self,
        station_id: &str,
        target_buses: &[&str],
        now_ms: u64,
    ) -> Res<SlateEvent> {
        self.slate_config.validate()?;
        if !self.slate_config.armed {
            return Err(CommsError::SlateNotArmed);
        }
        if !self.stations.contains_key(station_id) {
            return Err(CommsError::StationNotFound(station_id.to_string()));
        }
        if target_buses.is_empty() {
            return Err(CommsError::EmptyCrosspointSelection);
        }
        let mut bus_set = BTreeSet::new();
        for &raw in target_buses {
            let bus = self
                .buses
                .get(raw)
                .ok_or_else(|| CommsError::BusNotFound(raw.to_string()))?;
            if bus.kind.is_broadcast_sensitive() && !self.slate_config.allow_broadcast_slate {
                return Err(CommsError::BroadcastSlateBlocked {
                    bus_id: bus.id.clone(),
                });
            }
            bus_set.insert(bus.id.clone());
        }
        let take_num = self.slate_config.next_take_number;
        let label = self.slate_config.format_take_label(take_num);
        if self.slate_config.auto_increment_take && self.slate_config.next_take_number < 9999 {
            self.slate_config.next_take_number += 1;
        }
        let event = SlateEvent {
            sequence: self.next_slate_sequence,
            timestamp_ms: now_ms,
            take_label: label.clone(),
            source_station: station_id.to_string(),
            target_buses: bus_set,
            tone_frequency_hz: self.slate_config.tone_frequency_hz,
            peak_dbfs: self.slate_config.tone_level_dbfs,
            duration_ms: self.slate_config.total_duration_ms(),
        };
        self.next_slate_sequence += 1;
        if self.slate_events.len() >= MAX_SLATE_EVENTS {
            let overflow = self.slate_events.len() + 1 - MAX_SLATE_EVENTS;
            self.slate_events.drain(0..overflow);
        }
        self.slate_events.push(event.clone());
        self.record_audit(
            now_ms,
            "场记提示",
            format!(
                "工位 {} 发送场记 {}，目标总线 {} 条",
                station_id,
                label,
                event.target_buses.len()
            ),
        );
        Ok(event)
    }

    pub fn tick(&mut self, now_ms: u64) {
        let station_ids: Vec<String> = self.stations.keys().cloned().collect();
        for sid in station_ids {
            if let Some(station) = self.stations.get_mut(&sid) {
                station.tick(now_ms);
            }
        }
        let bus_ids: Vec<String> = self.buses.keys().cloned().collect();
        for bus_id in bus_ids {
            let floor_db = self
                .buses
                .get(&bus_id)
                .map(|b| b.dim_floor_db)
                .unwrap_or(-48.0);
            let mut winner: Option<&DuckingRule> = None;
            for rule in self.ducking_rules.values() {
                if !rule.enabled || rule.target_bus_id != bus_id {
                    continue;
                }
                let triggered = match rule.trigger_station_id {
                    Some(ref sid) => {
                        if let Some(station) = self.stations.get(sid) {
                            let vad_ok = if rule.respect_vad {
                                self.mics
                                    .get(&station.mic_id)
                                    .map(|m| !m.vad_enabled || m.vad_open)
                                    .unwrap_or(false)
                            } else {
                                true
                            };
                            station.is_open(now_ms) && vad_ok
                        } else {
                            false
                        }
                    }
                    None => self.stations.values().any(|st| {
                        let vad_ok = if rule.respect_vad {
                            self.mics
                                .get(&st.mic_id)
                                .map(|m| !m.vad_enabled || m.vad_open)
                                .unwrap_or(false)
                        } else {
                            true
                        };
                        st.is_open(now_ms) && vad_ok && st.target_buses.contains(&bus_id)
                    }),
                };
                if triggered {
                    let take = match winner {
                        None => true,
                        Some(prev) => {
                            rule.priority > prev.priority
                                || (rule.priority == prev.priority
                                    && rule.attenuation_db < prev.attenuation_db)
                        }
                    };
                    if take {
                        winner = Some(rule);
                    }
                }
            }
            if let Some(env) = self.envelopes.get_mut(&bus_id) {
                env.update(winner, floor_db, now_ms);
            }
        }
    }

    pub fn evaluate_bus_mix(&self, bus_id: &str, now_ms: u64) -> Res<BusMixEvaluation> {
        let bus = self
            .buses
            .get(bus_id)
            .ok_or_else(|| CommsError::BusNotFound(bus_id.to_string()))?;
        let duck_db = self
            .envelopes
            .get(bus_id)
            .map(|e| e.current_db)
            .unwrap_or(0.0);
        if bus.muted {
            return Ok(BusMixEvaluation {
                bus_id: bus.id.clone(),
                program_duck_db: duck_db,
                effective_program_dbfs: MIN_DB,
                talkback_sum_dbfs: MIN_DB,
                combined_output_dbfs: MIN_DB,
                peak_headroom_db: bus.max_safe_gain_db - MIN_DB,
                safety_limit_exceeded: false,
                active_mics: BTreeSet::new(),
            });
        }
        let eff_prog =
            (bus.program_level_dbfs + duck_db + bus.output_trim_db).clamp(MIN_DB, MAX_DB);
        let mut mic_levels = Vec::new();
        let mut active_mics = BTreeSet::new();
        for ((mic_id, b_id), cp) in &self.crosspoints {
            if b_id != bus_id || !cp.mode.passes_audio() {
                continue;
            }
            let station_open = self
                .stations
                .values()
                .any(|s| s.mic_id == *mic_id && s.is_open(now_ms));
            if !station_open {
                continue;
            }
            if let Some(mic) = self.mics.get(mic_id) {
                let mic_out = mic.effective_output_dbfs();
                if mic_out > MIN_DB {
                    let cp_gain = cp.effective_gain_db(-12.0);
                    let level = (mic_out + cp_gain + bus.output_trim_db).clamp(MIN_DB, MAX_DB);
                    mic_levels.push(level);
                    active_mics.insert(mic_id.clone());
                }
            }
        }
        let talkback_sum = sum_levels_db(&mic_levels);
        let combined = sum_levels_db(&[eff_prog, talkback_sum]);
        let headroom = bus.max_safe_gain_db - combined;
        Ok(BusMixEvaluation {
            bus_id: bus.id.clone(),
            program_duck_db: duck_db,
            effective_program_dbfs: eff_prog,
            talkback_sum_dbfs: talkback_sum,
            combined_output_dbfs: combined,
            peak_headroom_db: headroom,
            safety_limit_exceeded: combined > bus.max_safe_gain_db,
            active_mics,
        })
    }

    pub fn compute_checksum(&self) -> u64 {
        let mut h = FNV_OFFSET_BASIS;
        fnv1a_update(&mut h, &self.sample_rate_hz.to_le_bytes());
        for ((mic_id, bus_id), cp) in &self.crosspoints {
            fnv1a_update_str(&mut h, mic_id);
            fnv1a_update_str(&mut h, bus_id);
            fnv1a_update(&mut h, &[cp.mode.code(), cp.priority]);
            fnv1a_update_f64(&mut h, cp.gain_db);
            fnv1a_update_f64(&mut h, cp.pan);
            fnv1a_update_bool(&mut h, cp.mono_folddown);
            fnv1a_update_bool(&mut h, cp.polarity_invert);
        }
        for (rule_id, rule) in &self.ducking_rules {
            fnv1a_update_str(&mut h, rule_id);
            fnv1a_update_str(&mut h, &rule.target_bus_id);
            fnv1a_update_f64(&mut h, rule.attenuation_db);
            fnv1a_update(&mut h, &rule.attack_ms.to_le_bytes());
            fnv1a_update(&mut h, &rule.hold_ms.to_le_bytes());
            fnv1a_update(&mut h, &rule.release_ms.to_le_bytes());
            fnv1a_update(&mut h, &[rule.curve.code(), rule.priority]);
            fnv1a_update_bool(&mut h, rule.enabled);
        }
        fnv1a_update_bool(&mut h, self.slate_config.armed);
        fnv1a_update_f64(&mut h, self.slate_config.tone_frequency_hz);
        fnv1a_update_f64(&mut h, self.slate_config.tone_level_dbfs);
        fnv1a_update_str(&mut h, &self.slate_config.scene_code);
        h
    }

    pub fn save_snapshot(&mut self, id: &str, label: &str) -> Res<MatrixSnapshot> {
        let snap_id = validate_identifier("快照", id)?;
        let snap_label = validate_display_name("快照", label)?;
        if self.snapshots.contains_key(&snap_id) {
            return Err(CommsError::SnapshotAlreadyExists(snap_id));
        }
        if self.snapshots.len() >= MAX_SNAPSHOTS {
            return Err(CommsError::CapacityExceeded {
                resource: "矩阵快照".to_string(),
                max: MAX_SNAPSHOTS,
            });
        }
        let snapshot = MatrixSnapshot {
            id: snap_id.clone(),
            label: snap_label,
            crosspoints: self.crosspoints.clone(),
            ducking_rules: self.ducking_rules.clone(),
            slate_config: self.slate_config.clone(),
            checksum: self.compute_checksum(),
        };
        self.snapshots.insert(snap_id, snapshot.clone());
        Ok(snapshot)
    }

    pub fn recall_snapshot(&mut self, id: &str, now_ms: u64) -> Res<()> {
        let snap = self
            .snapshots
            .get(id)
            .cloned()
            .ok_or_else(|| CommsError::SnapshotNotFound(id.to_string()))?;
        self.crosspoints = snap.crosspoints;
        self.ducking_rules = snap.ducking_rules;
        self.slate_config = snap.slate_config;
        let actual = self.compute_checksum();
        if actual != snap.checksum {
            return Err(CommsError::SnapshotChecksumMismatch {
                id: snap.id,
                expected: snap.checksum,
                actual,
            });
        }
        self.tick(now_ms);
        self.record_audit(now_ms, "快照召回", format!("已恢复快照 {}", snap.id));
        Ok(())
    }

    pub fn diff_with_snapshot(&self, id: &str) -> Res<SnapshotDiff> {
        let snap = self
            .snapshots
            .get(id)
            .ok_or_else(|| CommsError::SnapshotNotFound(id.to_string()))?;
        let mut changed_crosspoints = BTreeSet::new();
        let mut added_crosspoints = BTreeSet::new();
        let mut removed_crosspoints = BTreeSet::new();
        for (k, v) in &self.crosspoints {
            match snap.crosspoints.get(k) {
                None => {
                    added_crosspoints.insert(k.clone());
                }
                Some(old) if old != v => {
                    changed_crosspoints.insert(k.clone());
                }
                _ => {}
            }
        }
        for k in snap.crosspoints.keys() {
            if !self.crosspoints.contains_key(k) {
                removed_crosspoints.insert(k.clone());
            }
        }
        let mut changed_rules = BTreeSet::new();
        for (k, v) in &self.ducking_rules {
            if snap.ducking_rules.get(k) != Some(v) {
                changed_rules.insert(k.clone());
            }
        }
        for k in snap.ducking_rules.keys() {
            if !self.ducking_rules.contains_key(k) {
                changed_rules.insert(k.clone());
            }
        }
        Ok(SnapshotDiff {
            changed_crosspoints,
            added_crosspoints,
            removed_crosspoints,
            changed_rules,
            slate_changed: self.slate_config != snap.slate_config,
        })
    }

    pub fn apply_preset(&mut self, preset: StudioPreset, now_ms: u64) -> Res<()> {
        self.mics.clear();
        self.buses.clear();
        self.stations.clear();
        self.crosspoints.clear();
        self.ducking_rules.clear();
        self.envelopes.clear();

        let cr_bus = HeadphoneBus::new(
            "cr_main",
            "控制室主监听",
            BusKind::ControlRoomMonitors,
            RoomZone::ControlRoom,
        )?;
        let cue_vocal = HeadphoneBus::new(
            "cue_vocal",
            "人声间耳机返听",
            BusKind::TalentHeadphones,
            RoomZone::VocalBooth,
        )?;
        let cue_live = HeadphoneBus::new(
            "cue_live",
            "录音大厅耳机返听",
            BusKind::TalentHeadphones,
            RoomZone::LiveRoom,
        )?;
        let slate_bus = HeadphoneBus::new(
            "slate_track",
            "场记轨",
            BusKind::SlateTrack,
            RoomZone::ControlRoom,
        )?;
        let ifb_bus = HeadphoneBus::new(
            "ifb_host",
            "主持IFB返听",
            BusKind::BroadcastIfb,
            RoomZone::LiveRoom,
        )?;

        self.register_bus(cr_bus)?;
        self.register_bus(cue_vocal)?;
        self.register_bus(cue_live)?;
        self.register_bus(slate_bus)?;
        self.register_bus(ifb_bus)?;

        let mic_eng = TalkbackMicChannel::new("mic_eng", "主录音师对讲麦", RoomZone::ControlRoom)?;
        let mic_dir = TalkbackMicChannel::new("mic_dir", "导演间对讲麦", RoomZone::DirectorSuite)?;
        self.register_mic(mic_eng)?;
        self.register_mic(mic_dir)?;

        let eng_mode = match preset {
            StudioPreset::TrackingVocal => TalkbackMode::HybridMomentaryLatch,
            StudioPreset::FullBandLiveRoom => TalkbackMode::AutoOnStopDelayed,
            StudioPreset::FilmScoringSlate => TalkbackMode::Momentary,
            StudioPreset::BroadcastIfb => TalkbackMode::Momentary,
            StudioPreset::RemoteOverdub => TalkbackMode::Latching,
            StudioPreset::EmergencyPageAll => TalkbackMode::Latching,
        };
        let eng = TalkbackStation::new(
            "st_eng",
            "主录音师工位",
            StationRole::LeadEngineer,
            RoomZone::ControlRoom,
            "mic_eng",
            eng_mode,
        )?;
        let dir = TalkbackStation::new(
            "st_dir",
            "导演工位",
            StationRole::Director,
            RoomZone::DirectorSuite,
            "mic_dir",
            TalkbackMode::Momentary,
        )?;
        self.register_station(eng)?;
        self.register_station(dir)?;

        let dim_cr = DuckingRule::new(
            "duck_cr_tb",
            "cr_main",
            -24.0,
            15,
            180,
            400,
            RampCurve::EqualPower,
        )?;
        self.register_ducking_rule(dim_cr)?;

        match preset {
            StudioPreset::TrackingVocal => {
                self.route_station_to_zone(
                    "st_eng",
                    RoomZone::VocalBooth,
                    CrosspointMode::Active,
                    0.0,
                )?;
                let duck_vocal = DuckingRule::new(
                    "duck_vocal_cue",
                    "cue_vocal",
                    -10.0,
                    20,
                    120,
                    300,
                    RampCurve::Logarithmic,
                )?;
                self.register_ducking_rule(duck_vocal)?;
            }
            StudioPreset::FullBandLiveRoom => {
                self.route_station_to_zone(
                    "st_eng",
                    RoomZone::LiveRoom,
                    CrosspointMode::Active,
                    0.0,
                )?;
                self.route_station_to_zone(
                    "st_eng",
                    RoomZone::VocalBooth,
                    CrosspointMode::Active,
                    -2.0,
                )?;
                let duck_live = DuckingRule::new(
                    "duck_live_cue",
                    "cue_live",
                    -12.0,
                    25,
                    200,
                    350,
                    RampCurve::SCurve,
                )?;
                self.register_ducking_rule(duck_live)?;
            }
            StudioPreset::FilmScoringSlate => {
                self.route_station_to_zone(
                    "st_eng",
                    RoomZone::LiveRoom,
                    CrosspointMode::Active,
                    0.0,
                )?;
                let mut cp_slate =
                    MatrixCrosspoint::new("mic_eng", "slate_track", CrosspointMode::Active, 0.0)?;
                cp_slate.priority = 85;
                self.set_crosspoint(cp_slate)?;
                self.slate_config.beep_count = 3;
                self.slate_config.tone_frequency_hz = 1000.0;
            }
            StudioPreset::BroadcastIfb => {
                let mut cp_ifb = MatrixCrosspoint::new(
                    "mic_dir",
                    "ifb_host",
                    CrosspointMode::SoloOverride,
                    0.0,
                )?;
                cp_ifb.priority = 95;
                self.set_crosspoint(cp_ifb)?;
                let mut duck_ifb = DuckingRule::new(
                    "duck_ifb",
                    "ifb_host",
                    -18.0,
                    10,
                    100,
                    250,
                    RampCurve::EqualPower,
                )?;
                duck_ifb.priority = 95;
                duck_ifb.trigger_station_id = Some("st_dir".to_string());
                self.register_ducking_rule(duck_ifb)?;
                if let Some(st) = self.stations.get_mut("st_dir") {
                    st.target_buses.insert("ifb_host".to_string());
                }
            }
            StudioPreset::RemoteOverdub => {
                self.route_station_to_zone(
                    "st_eng",
                    RoomZone::VocalBooth,
                    CrosspointMode::Active,
                    0.0,
                )?;
                if let Some(mic) = self.mics.get_mut("mic_eng") {
                    mic.vad_enabled = true;
                    mic.vad_threshold_dbfs = -40.0;
                }
            }
            StudioPreset::EmergencyPageAll => {
                self.route_station_to_zone(
                    "st_dir",
                    RoomZone::VocalBooth,
                    CrosspointMode::SoloOverride,
                    3.0,
                )?;
                self.route_station_to_zone(
                    "st_dir",
                    RoomZone::LiveRoom,
                    CrosspointMode::SoloOverride,
                    3.0,
                )?;
            }
        }
        self.tick(now_ms);
        self.record_audit(
            now_ms,
            "预设加载",
            format!("已加载预设：{}", preset.as_str()),
        );
        Ok(())
    }

    pub fn health_report(&self, now_ms: u64) -> CommsHealthReport {
        let mut active_talkback_stations = BTreeSet::new();
        let mut recording_locked_stations = BTreeSet::new();
        for (id, st) in &self.stations {
            if st.is_open(now_ms) {
                active_talkback_stations.insert(id.clone());
            }
            if st.state == TalkbackState::RecordingLocked {
                recording_locked_stations.insert(id.clone());
            }
        }
        let mut ducked_buses = BTreeSet::new();
        for (id, env) in &self.envelopes {
            if env.current_db < -EPSILON_DB {
                ducked_buses.insert(id.clone());
            }
        }
        let mut feedback_risks = Vec::new();
        for ((mic_id, bus_id), cp) in &self.crosspoints {
            if !cp.mode.passes_audio() {
                continue;
            }
            if let (Some(mic), Some(bus)) = (self.mics.get(mic_id), self.buses.get(bus_id)) {
                if bus.kind.is_open_speaker() && mic.zone == bus.zone {
                    feedback_risks.push(format!(
                        "声学反馈风险：{} -> {}（同处{}）",
                        mic_id,
                        bus_id,
                        mic.zone.as_str()
                    ));
                }
            }
        }
        let mut safety_limit_buses = BTreeSet::new();
        for bus_id in self.buses.keys() {
            if let Ok(eval) = self.evaluate_bus_mix(bus_id, now_ms) {
                if eval.safety_limit_exceeded {
                    safety_limit_buses.insert(bus_id.clone());
                }
            }
        }
        let checksum = self.compute_checksum();
        let summary_lines = vec![
            format!("走带状态：{}", self.transport.as_str()),
            format!(
                "规模统计：工位 {} / 麦克风 {} / 通信总线 {}",
                self.stations.len(),
                self.mics.len(),
                self.buses.len()
            ),
            format!(
                "活跃对讲工位 {} 个，正在闪避总线 {} 条，录音锁定工位 {} 个",
                active_talkback_stations.len(),
                ducked_buses.len(),
                recording_locked_stations.len()
            ),
            format!("矩阵校验和：{:016x}", checksum),
        ];
        CommsHealthReport {
            transport: self.transport,
            station_count: self.stations.len(),
            bus_count: self.buses.len(),
            mic_count: self.mics.len(),
            active_talkback_stations,
            ducked_buses,
            recording_locked_stations,
            feedback_risks,
            safety_limit_buses,
            matrix_checksum: checksum,
            summary_lines,
        }
    }
}

#[cfg(test)]
mod tests;
