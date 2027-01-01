use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StrumDirection {
    Down,
    Up,
    AlternateDownFirst,
    AlternateUpFirst,
    PatternCustom,
}

impl StrumDirection {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Down => "下扫",
            Self::Up => "上扫",
            Self::AlternateDownFirst => "交替（下扫起）",
            Self::AlternateUpFirst => "交替（上扫起）",
            Self::PatternCustom => "自定义交替序列",
        }
    }
}

impl fmt::Display for StrumDirection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StrokeKind {
    DownStroke,
    UpStroke,
}

impl StrokeKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::DownStroke => "下扫拨弦",
            Self::UpStroke => "上扫拨弦",
        }
    }

    pub fn flipped(self) -> Self {
        match self {
            Self::DownStroke => Self::UpStroke,
            Self::UpStroke => Self::DownStroke,
        }
    }
}

impl fmt::Display for StrokeKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TensionCurve {
    Linear,
    Accelerate,
    Decelerate,
    SCurve,
    ExponentialWhip,
}

impl TensionCurve {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Linear => "线性匀速",
            Self::Accelerate => "渐快加速",
            Self::Decelerate => "渐慢减速",
            Self::SCurve => "S 型张力曲线",
            Self::ExponentialWhip => "指数鞭甩偏移",
        }
    }
}

impl fmt::Display for TensionCurve {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum VelocityDecayCurve {
    Linear,
    Logarithmic,
    Exponential,
    ConcaveHighlight,
    Flat,
}

impl VelocityDecayCurve {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Linear => "线性衰减",
            Self::Logarithmic => "对数衰减",
            Self::Exponential => "指数衰减",
            Self::ConcaveHighlight => "两头突出",
            Self::Flat => "均衡无倾斜",
        }
    }
}

impl fmt::Display for VelocityDecayCurve {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NoteOffAlignment {
    PreserveDuration,
    AlignToLatestEnd,
    AlignToEarliestEnd,
    AlignToAnchorEnd,
    FixedTailPad,
}

impl NoteOffAlignment {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::PreserveDuration => "保持原始时值",
            Self::AlignToLatestEnd => "对齐最晚结束刻度",
            Self::AlignToEarliestEnd => "对齐最早结束刻度",
            Self::AlignToAnchorEnd => "对齐首弦结束刻度",
            Self::FixedTailPad => "固定尾音截齐",
        }
    }
}

impl fmt::Display for NoteOffAlignment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TimingUnit {
    Ticks,
    Milliseconds,
}

impl TimingUnit {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Ticks => "MIDI 刻度",
            Self::Milliseconds => "毫秒换算",
        }
    }
}

impl fmt::Display for TimingUnit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BoundaryPolicy {
    StrictError,
    ClampSafe,
}

impl BoundaryPolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::StrictError => "严格校验报错",
            Self::ClampSafe => "安全边界钳位",
        }
    }
}

impl fmt::Display for BoundaryPolicy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GuitarTuningPreset {
    StandardSix,
    DropD,
    OpenG,
    UkuleleFour,
    SevenStringStandard,
    TwelveStringPaired,
}

impl GuitarTuningPreset {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::StandardSix => "六弦标准调弦",
            Self::DropD => "六弦降 D 调弦",
            Self::OpenG => "六弦开放 G 调弦",
            Self::UkuleleFour => "四弦尤克里里",
            Self::SevenStringStandard => "七弦标准调弦",
            Self::TwelveStringPaired => "十二弦双弦配对",
        }
    }

    pub fn string_count(self) -> usize {
        match self {
            Self::StandardSix | Self::DropD | Self::OpenG => 6,
            Self::UkuleleFour => 4,
            Self::SevenStringStandard => 7,
            Self::TwelveStringPaired => 12,
        }
    }

    pub fn open_midi_pitches(self) -> Vec<u8> {
        match self {
            Self::StandardSix => vec![40, 45, 50, 55, 59, 64],
            Self::DropD => vec![38, 45, 50, 55, 59, 64],
            Self::OpenG => vec![38, 43, 50, 55, 59, 62],
            Self::UkuleleFour => vec![67, 60, 64, 69],
            Self::SevenStringStandard => vec![35, 40, 45, 50, 55, 59, 64],
            Self::TwelveStringPaired => vec![40, 52, 45, 57, 50, 62, 55, 67, 59, 59, 64, 64],
        }
    }
}

impl fmt::Display for GuitarTuningPreset {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PickDelayPreset {
    AcousticFolkDown,
    FunkTightAlternate,
    PopUpBright,
    BalladSlowArpStrum,
    RockPowerMute,
}

impl PickDelayPreset {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AcousticFolkDown => "民谣下扫",
            Self::FunkTightAlternate => "放克紧凑交替",
            Self::PopUpBright => "流行明亮上扫",
            Self::BalladSlowArpStrum => "抒情慢速张力扫弦",
            Self::RockPowerMute => "摇滚强力和弦止音",
        }
    }

    pub fn build_config(self) -> PickDelayConfig {
        match self {
            Self::AcousticFolkDown => PickDelayConfig {
                direction: StrumDirection::Down,
                custom_pattern: Vec::new(),
                timing_unit: TimingUnit::Milliseconds,
                spread_ticks: 0,
                spread_ms: 28.0,
                tempo_bpm: 112.0,
                ppqn: 960,
                tension_curve: TensionCurve::Accelerate,
                tension_amount: 0.42,
                acceleration_bias: 0.12,
                pick_position: 0.55,
                velocity_curve: VelocityDecayCurve::Logarithmic,
                velocity_tilt: -0.22,
                velocity_min: 24,
                velocity_max: 120,
                note_off_alignment: NoteOffAlignment::AlignToLatestEnd,
                fixed_tail_ticks: 480,
                min_note_duration_ticks: 60,
                max_clip_end_tick: None,
                boundary_policy: BoundaryPolicy::ClampSafe,
                micro_humanize_ticks: 4,
                preserve_bass_string_accent: true,
            },
            Self::FunkTightAlternate => PickDelayConfig {
                direction: StrumDirection::AlternateDownFirst,
                custom_pattern: Vec::new(),
                timing_unit: TimingUnit::Milliseconds,
                spread_ticks: 0,
                spread_ms: 14.0,
                tempo_bpm: 116.0,
                ppqn: 960,
                tension_curve: TensionCurve::ExponentialWhip,
                tension_amount: 0.65,
                acceleration_bias: 0.20,
                pick_position: 0.25,
                velocity_curve: VelocityDecayCurve::ConcaveHighlight,
                velocity_tilt: 0.16,
                velocity_min: 32,
                velocity_max: 124,
                note_off_alignment: NoteOffAlignment::FixedTailPad,
                fixed_tail_ticks: 180,
                min_note_duration_ticks: 40,
                max_clip_end_tick: None,
                boundary_policy: BoundaryPolicy::ClampSafe,
                micro_humanize_ticks: 2,
                preserve_bass_string_accent: false,
            },
            Self::PopUpBright => PickDelayConfig {
                direction: StrumDirection::Up,
                custom_pattern: Vec::new(),
                timing_unit: TimingUnit::Milliseconds,
                spread_ticks: 0,
                spread_ms: 20.0,
                tempo_bpm: 124.0,
                ppqn: 960,
                tension_curve: TensionCurve::SCurve,
                tension_amount: 0.35,
                acceleration_bias: -0.08,
                pick_position: 0.42,
                velocity_curve: VelocityDecayCurve::Linear,
                velocity_tilt: -0.18,
                velocity_min: 28,
                velocity_max: 122,
                note_off_alignment: NoteOffAlignment::AlignToLatestEnd,
                fixed_tail_ticks: 360,
                min_note_duration_ticks: 50,
                max_clip_end_tick: None,
                boundary_policy: BoundaryPolicy::ClampSafe,
                micro_humanize_ticks: 3,
                preserve_bass_string_accent: false,
            },
            Self::BalladSlowArpStrum => PickDelayConfig {
                direction: StrumDirection::Down,
                custom_pattern: Vec::new(),
                timing_unit: TimingUnit::Milliseconds,
                spread_ticks: 0,
                spread_ms: 72.0,
                tempo_bpm: 76.0,
                ppqn: 960,
                tension_curve: TensionCurve::Decelerate,
                tension_amount: 0.55,
                acceleration_bias: -0.15,
                pick_position: 0.72,
                velocity_curve: VelocityDecayCurve::Exponential,
                velocity_tilt: -0.28,
                velocity_min: 20,
                velocity_max: 112,
                note_off_alignment: NoteOffAlignment::AlignToAnchorEnd,
                fixed_tail_ticks: 960,
                min_note_duration_ticks: 120,
                max_clip_end_tick: None,
                boundary_policy: BoundaryPolicy::ClampSafe,
                micro_humanize_ticks: 6,
                preserve_bass_string_accent: true,
            },
            Self::RockPowerMute => PickDelayConfig {
                direction: StrumDirection::Down,
                custom_pattern: Vec::new(),
                timing_unit: TimingUnit::Ticks,
                spread_ticks: 24,
                spread_ms: 0.0,
                tempo_bpm: 138.0,
                ppqn: 960,
                tension_curve: TensionCurve::Linear,
                tension_amount: 0.0,
                acceleration_bias: 0.0,
                pick_position: 0.18,
                velocity_curve: VelocityDecayCurve::Linear,
                velocity_tilt: -0.10,
                velocity_min: 64,
                velocity_max: 127,
                note_off_alignment: NoteOffAlignment::AlignToEarliestEnd,
                fixed_tail_ticks: 240,
                min_note_duration_ticks: 60,
                max_clip_end_tick: None,
                boundary_policy: BoundaryPolicy::StrictError,
                micro_humanize_ticks: 0,
                preserve_bass_string_accent: true,
            },
        }
    }
}

impl fmt::Display for PickDelayPreset {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum PickDelayError {
    EmptyChordNotes,
    InvalidSpreadTicks { spread_ticks: u64 },
    InvalidSpreadMs { spread_ms: f64 },
    InvalidTempoBpm { bpm: f64 },
    InvalidPpqn { ppqn: u32 },
    InvalidTensionAmount { amount: f64 },
    InvalidAccelerationBias { bias: f64 },
    InvalidPickPosition { position: f64 },
    InvalidVelocityTilt { tilt: f64 },
    InvalidVelocityBounds { min: u8, max: u8 },
    InvalidNotePitch { id: u64, pitch: u8 },
    InvalidNoteChannel { id: u64, channel: u8 },
    InvalidNoteVelocity { id: u64, velocity: u8 },
    InvalidNoteDuration { id: u64, duration_ticks: u64 },
    InvalidMinDuration { duration_ticks: u64 },
    InvalidStringIndex { id: u64, string_index: u8 },
    DuplicateStringIndex { string_index: u8 },
    DuplicateNoteId { id: u64 },
    EmptyCustomPattern,
    ClipBoundaryExceeded { id: u64, end_tick: u64, limit: u64 },
    ArithmeticOverflow,
}

impl PickDelayError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::EmptyChordNotes => "和弦音符列表不能为空".to_string(),
            Self::InvalidSpreadTicks { spread_ticks } => {
                format!("扫弦跨度刻度超出有效范围：{spread_ticks}")
            }
            Self::InvalidSpreadMs { spread_ms } => {
                format!("扫弦跨度毫秒值无效或超出范围：{spread_ms}")
            }
            Self::InvalidTempoBpm { bpm } => format!("速度值无效或超出范围：{bpm} BPM"),
            Self::InvalidPpqn { ppqn } => format!("每四分音符刻度数无效：{ppqn}"),
            Self::InvalidTensionAmount { amount } => {
                format!("张力曲线强度必须在 0.0 到 1.0 之间：{amount}")
            }
            Self::InvalidAccelerationBias { bias } => {
                format!("非线性加速度偏置必须在 -1.0 到 1.0 之间：{bias}")
            }
            Self::InvalidPickPosition { position } => {
                format!("拨片击弦位置必须在 0.0 到 1.0 之间：{position}")
            }
            Self::InvalidVelocityTilt { tilt } => {
                format!("弦间力度倾斜量必须在 -1.0 到 1.0 之间：{tilt}")
            }
            Self::InvalidVelocityBounds { min, max } => {
                format!("力度上下限无效：最小值 {min}，最大值 {max}")
            }
            Self::InvalidNotePitch { id, pitch } => {
                format!("音符 {id} 的 MIDI 音高越界：{pitch}")
            }
            Self::InvalidNoteChannel { id, channel } => {
                format!("音符 {id} 的 MIDI 通道越界：{channel}")
            }
            Self::InvalidNoteVelocity { id, velocity } => {
                format!("音符 {id} 的 MIDI 力度无效：{velocity}")
            }
            Self::InvalidNoteDuration { id, duration_ticks } => {
                format!("音符 {id} 的时值无效：{duration_ticks}")
            }
            Self::InvalidMinDuration { duration_ticks } => {
                format!("最小音符时值必须大于 0：{duration_ticks}")
            }
            Self::InvalidStringIndex { id, string_index } => {
                format!("音符 {id} 的琴弦编号越界：{string_index}")
            }
            Self::DuplicateStringIndex { string_index } => {
                format!("存在重复的琴弦编号：{string_index}")
            }
            Self::DuplicateNoteId { id } => format!("存在重复的音符编号：{id}"),
            Self::EmptyCustomPattern => "自定义交替拨弦序列不能为空".to_string(),
            Self::ClipBoundaryExceeded {
                id,
                end_tick,
                limit,
            } => {
                format!("音符 {id} 结束刻度 {end_tick} 超出片段上限 {limit}")
            }
            Self::ArithmeticOverflow => "时间刻度计算发生溢出".to_string(),
        }
    }
}

impl fmt::Display for PickDelayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for PickDelayError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GuitarNoteInput {
    pub id: u64,
    pub string_index: Option<u8>,
    pub pitch: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub velocity: u8,
    pub channel: u8,
}

impl GuitarNoteInput {
    pub fn new(id: u64, pitch: u8, start_tick: u64, duration_ticks: u64, velocity: u8) -> Self {
        Self {
            id,
            string_index: None,
            pitch,
            start_tick,
            duration_ticks,
            velocity,
            channel: 0,
        }
    }

    pub fn with_string(mut self, string_index: u8) -> Self {
        self.string_index = Some(string_index);
        self
    }

    pub fn with_channel(mut self, channel: u8) -> Self {
        self.channel = channel;
        self
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PickDelayConfig {
    pub direction: StrumDirection,
    pub custom_pattern: Vec<StrokeKind>,
    pub timing_unit: TimingUnit,
    pub spread_ticks: u64,
    pub spread_ms: f64,
    pub tempo_bpm: f64,
    pub ppqn: u32,
    pub tension_curve: TensionCurve,
    pub tension_amount: f64,
    pub acceleration_bias: f64,
    pub pick_position: f64,
    pub velocity_curve: VelocityDecayCurve,
    pub velocity_tilt: f64,
    pub velocity_min: u8,
    pub velocity_max: u8,
    pub note_off_alignment: NoteOffAlignment,
    pub fixed_tail_ticks: u64,
    pub min_note_duration_ticks: u64,
    pub max_clip_end_tick: Option<u64>,
    pub boundary_policy: BoundaryPolicy,
    pub micro_humanize_ticks: u64,
    pub preserve_bass_string_accent: bool,
}

impl Default for PickDelayConfig {
    fn default() -> Self {
        PickDelayPreset::AcousticFolkDown.build_config()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StrummedNote {
    pub id: u64,
    pub order_index: usize,
    pub assigned_string: u8,
    pub stroke: StrokeKind,
    pub pitch: u8,
    pub channel: u8,
    pub original_start_tick: u64,
    pub delayed_start_tick: u64,
    pub delay_offset_ticks: u64,
    pub original_end_tick: u64,
    pub aligned_end_tick: u64,
    pub duration_ticks: u64,
    pub original_velocity: u8,
    pub tilted_velocity: u8,
    pub velocity_scale: f64,
    pub clamped: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StrumAuditSummary {
    pub stroke: StrokeKind,
    pub note_count: usize,
    pub total_spread_ticks: u64,
    pub min_velocity: u8,
    pub max_velocity: u8,
    pub avg_velocity: f64,
    pub min_duration_ticks: u64,
    pub max_duration_ticks: u64,
    pub clamped_count: usize,
    pub string_counts: BTreeMap<u8, usize>,
    pub digest_fnv1a64: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StrumBatchResult {
    pub notes: Vec<StrummedNote>,
    pub summary: StrumAuditSummary,
}

const MAX_SPREAD_TICKS: u64 = 19200;
const MAX_SPREAD_MS: f64 = 2000.0;
const MIN_TEMPO_BPM: f64 = 20.0;
const MAX_TEMPO_BPM: f64 = 400.0;
const MIN_PPQN: u32 = 24;
const MAX_PPQN: u32 = 15360;
const MAX_GUITAR_STRINGS: u8 = 12;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn sanitize_unit(value: f64, min_val: f64, max_val: f64) -> f64 {
    if !value.is_finite() {
        min_val
    } else {
        value.clamp(min_val, max_val)
    }
}

pub fn validate_config(config: &PickDelayConfig) -> Result<(), PickDelayError> {
    if config.direction == StrumDirection::PatternCustom && config.custom_pattern.is_empty() {
        return Err(PickDelayError::EmptyCustomPattern);
    }
    match config.timing_unit {
        TimingUnit::Ticks => {
            if config.spread_ticks > MAX_SPREAD_TICKS {
                return Err(PickDelayError::InvalidSpreadTicks {
                    spread_ticks: config.spread_ticks,
                });
            }
        }
        TimingUnit::Milliseconds => {
            if !config.spread_ms.is_finite()
                || config.spread_ms < 0.0
                || config.spread_ms > MAX_SPREAD_MS
            {
                return Err(PickDelayError::InvalidSpreadMs {
                    spread_ms: config.spread_ms,
                });
            }
            if !config.tempo_bpm.is_finite()
                || config.tempo_bpm < MIN_TEMPO_BPM
                || config.tempo_bpm > MAX_TEMPO_BPM
            {
                return Err(PickDelayError::InvalidTempoBpm {
                    bpm: config.tempo_bpm,
                });
            }
            if config.ppqn < MIN_PPQN || config.ppqn > MAX_PPQN {
                return Err(PickDelayError::InvalidPpqn { ppqn: config.ppqn });
            }
        }
    }
    if !config.tension_amount.is_finite()
        || config.tension_amount < 0.0
        || config.tension_amount > 1.0
    {
        return Err(PickDelayError::InvalidTensionAmount {
            amount: config.tension_amount,
        });
    }
    if !config.acceleration_bias.is_finite()
        || config.acceleration_bias < -1.0
        || config.acceleration_bias > 1.0
    {
        return Err(PickDelayError::InvalidAccelerationBias {
            bias: config.acceleration_bias,
        });
    }
    if !config.pick_position.is_finite() || config.pick_position < 0.0 || config.pick_position > 1.0
    {
        return Err(PickDelayError::InvalidPickPosition {
            position: config.pick_position,
        });
    }
    if !config.velocity_tilt.is_finite()
        || config.velocity_tilt < -1.0
        || config.velocity_tilt > 1.0
    {
        return Err(PickDelayError::InvalidVelocityTilt {
            tilt: config.velocity_tilt,
        });
    }
    if config.velocity_min == 0
        || config.velocity_max == 0
        || config.velocity_max > 127
        || config.velocity_min > config.velocity_max
    {
        return Err(PickDelayError::InvalidVelocityBounds {
            min: config.velocity_min,
            max: config.velocity_max,
        });
    }
    if config.min_note_duration_ticks == 0 {
        return Err(PickDelayError::InvalidMinDuration {
            duration_ticks: config.min_note_duration_ticks,
        });
    }
    Ok(())
}

pub fn validate_notes(notes: &[GuitarNoteInput]) -> Result<(), PickDelayError> {
    if notes.is_empty() {
        return Err(PickDelayError::EmptyChordNotes);
    }
    let mut seen_ids = BTreeSet::new();
    let mut seen_strings = BTreeSet::new();
    for note in notes {
        if !seen_ids.insert(note.id) {
            return Err(PickDelayError::DuplicateNoteId { id: note.id });
        }
        if note.pitch > 127 {
            return Err(PickDelayError::InvalidNotePitch {
                id: note.id,
                pitch: note.pitch,
            });
        }
        if note.channel > 15 {
            return Err(PickDelayError::InvalidNoteChannel {
                id: note.id,
                channel: note.channel,
            });
        }
        if note.velocity == 0 || note.velocity > 127 {
            return Err(PickDelayError::InvalidNoteVelocity {
                id: note.id,
                velocity: note.velocity,
            });
        }
        if note.duration_ticks == 0 {
            return Err(PickDelayError::InvalidNoteDuration {
                id: note.id,
                duration_ticks: note.duration_ticks,
            });
        }
        if note.start_tick.checked_add(note.duration_ticks).is_none() {
            return Err(PickDelayError::ArithmeticOverflow);
        }
        if let Some(string_index) = note.string_index {
            if string_index == 0 || string_index > MAX_GUITAR_STRINGS {
                return Err(PickDelayError::InvalidStringIndex {
                    id: note.id,
                    string_index,
                });
            }
            if !seen_strings.insert(string_index) {
                return Err(PickDelayError::DuplicateStringIndex { string_index });
            }
        }
    }
    Ok(())
}

pub fn resolve_spread_ticks(config: &PickDelayConfig) -> Result<u64, PickDelayError> {
    validate_config(config)?;
    let raw_ticks = match config.timing_unit {
        TimingUnit::Ticks => config.spread_ticks,
        TimingUnit::Milliseconds => {
            let ticks_per_ms = (config.tempo_bpm / 60_000.0) * f64::from(config.ppqn);
            let value = (config.spread_ms * ticks_per_ms).round();
            if !value.is_finite() || value < 0.0 {
                return Err(PickDelayError::InvalidSpreadMs {
                    spread_ms: config.spread_ms,
                });
            }
            value as u64
        }
    };
    let pos_factor = 0.85 + 0.30 * sanitize_unit(config.pick_position, 0.0, 1.0);
    let adjusted = ((raw_ticks as f64) * pos_factor).round();
    if !adjusted.is_finite() || adjusted < 0.0 {
        return Err(PickDelayError::ArithmeticOverflow);
    }
    Ok((adjusted as u64).min(MAX_SPREAD_TICKS))
}

pub fn evaluate_tension_progress(
    normalized: f64,
    curve: TensionCurve,
    tension_amount: f64,
    acceleration_bias: f64,
) -> f64 {
    let u = sanitize_unit(normalized, 0.0, 1.0);
    let t = sanitize_unit(tension_amount, 0.0, 1.0);
    let bias = sanitize_unit(acceleration_bias, -1.0, 1.0);
    let base = match curve {
        TensionCurve::Linear => u,
        TensionCurve::Accelerate => {
            let exp_val = 1.0 + t * 2.5;
            1.0 - (1.0 - u).powf(exp_val)
        }
        TensionCurve::Decelerate => {
            let exp_val = 1.0 + t * 2.5;
            u.powf(exp_val)
        }
        TensionCurve::SCurve => {
            let smooth = u * u * (3.0 - 2.0 * u);
            u + (smooth - u) * t
        }
        TensionCurve::ExponentialWhip => {
            let k = 0.1 + t * 4.5;
            let whip = ((k * u).exp() - 1.0) / (k.exp() - 1.0);
            u + (whip - u) * t
        }
    };
    let skewed = if bias.abs() < 1e-9 {
        base
    } else if bias > 0.0 {
        let p = 1.0 + bias * 1.2;
        1.0 - (1.0 - base).powf(p)
    } else {
        let p = 1.0 + (-bias) * 1.2;
        base.powf(p)
    };
    sanitize_unit(skewed, 0.0, 1.0)
}

pub fn evaluate_velocity_scale(
    normalized: f64,
    curve: VelocityDecayCurve,
    velocity_tilt: f64,
    pick_position: f64,
) -> f64 {
    let u = sanitize_unit(normalized, 0.0, 1.0);
    let tilt = sanitize_unit(velocity_tilt, -1.0, 1.0);
    let pos = sanitize_unit(pick_position, 0.0, 1.0);
    let curve_t = match curve {
        VelocityDecayCurve::Flat => 0.0,
        VelocityDecayCurve::Linear => u,
        VelocityDecayCurve::Logarithmic => (1.0 + 9.0 * u).ln() / 10.0_f64.ln(),
        VelocityDecayCurve::Exponential => {
            let k = 2.6;
            ((k * u).exp() - 1.0) / (k.exp() - 1.0)
        }
        VelocityDecayCurve::ConcaveHighlight => (2.0 * u - 1.0).abs(),
    };
    let position_energy = 1.06 - 0.12 * pos;
    let scale = (1.0 + tilt * curve_t) * position_energy;
    sanitize_unit(scale, 0.05, 2.5)
}

fn deterministic_micro_offset(id: u64, order_index: usize, limit: u64) -> i64 {
    if limit == 0 {
        return 0;
    }
    let mut hash = fnv1a_update(FNV_OFFSET_BASIS, &id.to_le_bytes());
    hash = fnv1a_update(hash, &(order_index as u64).to_le_bytes());
    let span = limit.saturating_mul(2).saturating_add(1);
    let bucket = hash % span;
    (bucket as i64) - (limit as i64)
}

pub fn resolve_stroke_for_step(
    config: &PickDelayConfig,
    strum_step_index: usize,
) -> Result<StrokeKind, PickDelayError> {
    match config.direction {
        StrumDirection::Down => Ok(StrokeKind::DownStroke),
        StrumDirection::Up => Ok(StrokeKind::UpStroke),
        StrumDirection::AlternateDownFirst => {
            if strum_step_index % 2 == 0 {
                Ok(StrokeKind::DownStroke)
            } else {
                Ok(StrokeKind::UpStroke)
            }
        }
        StrumDirection::AlternateUpFirst => {
            if strum_step_index % 2 == 0 {
                Ok(StrokeKind::UpStroke)
            } else {
                Ok(StrokeKind::DownStroke)
            }
        }
        StrumDirection::PatternCustom => {
            if config.custom_pattern.is_empty() {
                return Err(PickDelayError::EmptyCustomPattern);
            }
            let idx = strum_step_index % config.custom_pattern.len();
            Ok(config.custom_pattern[idx])
        }
    }
}

pub fn apply_pick_delay_strum(
    notes: &[GuitarNoteInput],
    config: &PickDelayConfig,
    strum_step_index: usize,
) -> Result<StrumBatchResult, PickDelayError> {
    validate_config(config)?;
    validate_notes(notes)?;
    let stroke = resolve_stroke_for_step(config, strum_step_index)?;
    let total_spread = resolve_spread_ticks(config)?;

    let mut ordered: Vec<(GuitarNoteInput, u8)> = notes
        .iter()
        .copied()
        .enumerate()
        .map(|(idx, note)| {
            let fallback_string = ((idx % (MAX_GUITAR_STRINGS as usize)) + 1) as u8;
            let assigned = note.string_index.unwrap_or(fallback_string);
            (note, assigned)
        })
        .collect();

    ordered.sort_by(|(a, a_str), (b, b_str)| {
        let cmp_pitch = a.pitch.cmp(&b.pitch);
        let cmp_str = a_str.cmp(b_str);
        match stroke {
            StrokeKind::DownStroke => cmp_pitch.then(cmp_str).then(a.id.cmp(&b.id)),
            StrokeKind::UpStroke => cmp_pitch
                .reverse()
                .then(cmp_str.reverse())
                .then(a.id.cmp(&b.id)),
        }
    });

    let count = ordered.len();
    let max_original_end = ordered
        .iter()
        .filter_map(|(n, _)| n.start_tick.checked_add(n.duration_ticks))
        .max()
        .unwrap_or(0);
    let min_original_end = ordered
        .iter()
        .filter_map(|(n, _)| n.start_tick.checked_add(n.duration_ticks))
        .min()
        .unwrap_or(0);
    let anchor_original_end = ordered[0]
        .0
        .start_tick
        .checked_add(ordered[0].0.duration_ticks)
        .ok_or(PickDelayError::ArithmeticOverflow)?;

    let mut prev_delay: u64 = 0;
    let mut delayed_starts = Vec::with_capacity(count);
    let mut delay_offsets = Vec::with_capacity(count);
    let mut clamped_flags = Vec::with_capacity(count);

    for (order_idx, (note, _)) in ordered.iter().enumerate() {
        let u = if count <= 1 {
            0.0
        } else {
            (order_idx as f64) / ((count - 1) as f64)
        };
        let progress = evaluate_tension_progress(
            u,
            config.tension_curve,
            config.tension_amount,
            config.acceleration_bias,
        );
        let base_delay = ((total_spread as f64) * progress).round();
        let mut delay_i64 = if base_delay.is_finite() && base_delay >= 0.0 {
            base_delay as i64
        } else {
            return Err(PickDelayError::ArithmeticOverflow);
        };
        if order_idx > 0 {
            delay_i64 +=
                deterministic_micro_offset(note.id, order_idx, config.micro_humanize_ticks);
        }
        let mut delay_u64 = delay_i64.max(0) as u64;
        let mut was_clamped = false;
        if delay_u64 < prev_delay {
            delay_u64 = prev_delay;
            was_clamped = true;
        }
        if delay_u64 > MAX_SPREAD_TICKS {
            delay_u64 = MAX_SPREAD_TICKS;
            was_clamped = true;
        }
        let delayed_start = note
            .start_tick
            .checked_add(delay_u64)
            .ok_or(PickDelayError::ArithmeticOverflow)?;
        prev_delay = delay_u64;
        delayed_starts.push(delayed_start);
        delay_offsets.push(delay_u64);
        clamped_flags.push(was_clamped);
    }

    let last_delayed_start = delayed_starts.last().copied().unwrap_or(0);
    let mut output_notes = Vec::with_capacity(count);
    let mut string_counts: BTreeMap<u8, usize> = BTreeMap::new();
    let mut vel_sum: u64 = 0;
    let mut min_vel: u8 = 127;
    let mut max_vel: u8 = 0;
    let mut min_dur: u64 = u64::MAX;
    let mut max_dur: u64 = 0;
    let mut clamped_count: usize = 0;
    let mut digest = FNV_OFFSET_BASIS;

    let lowest_pitch = ordered.iter().map(|(n, _)| n.pitch).min().unwrap_or(0);

    for (order_idx, (note, assigned_string)) in ordered.into_iter().enumerate() {
        let u = if count <= 1 {
            0.0
        } else {
            (order_idx as f64) / ((count - 1) as f64)
        };
        let original_end = note
            .start_tick
            .checked_add(note.duration_ticks)
            .ok_or(PickDelayError::ArithmeticOverflow)?;
        let delayed_start = delayed_starts[order_idx];
        let delay_offset = delay_offsets[order_idx];
        let mut was_clamped = clamped_flags[order_idx];

        let mut aligned_end =
            match config.note_off_alignment {
                NoteOffAlignment::PreserveDuration => delayed_start
                    .checked_add(note.duration_ticks)
                    .ok_or(PickDelayError::ArithmeticOverflow)?,
                NoteOffAlignment::AlignToLatestEnd => max_original_end
                    .max(delayed_start.saturating_add(config.min_note_duration_ticks)),
                NoteOffAlignment::AlignToEarliestEnd => min_original_end
                    .max(delayed_start.saturating_add(config.min_note_duration_ticks)),
                NoteOffAlignment::AlignToAnchorEnd => anchor_original_end
                    .max(delayed_start.saturating_add(config.min_note_duration_ticks)),
                NoteOffAlignment::FixedTailPad => last_delayed_start
                    .checked_add(config.fixed_tail_ticks)
                    .ok_or(PickDelayError::ArithmeticOverflow)?
                    .max(delayed_start.saturating_add(config.min_note_duration_ticks)),
            };

        if let Some(limit) = config.max_clip_end_tick
            && aligned_end > limit
        {
            match config.boundary_policy {
                BoundaryPolicy::StrictError => {
                    return Err(PickDelayError::ClipBoundaryExceeded {
                        id: note.id,
                        end_tick: aligned_end,
                        limit,
                    });
                }
                BoundaryPolicy::ClampSafe => {
                    aligned_end = limit;
                    was_clamped = true;
                }
            }
        }

        let effective_start = if aligned_end < delayed_start {
            was_clamped = true;
            aligned_end.saturating_sub(config.min_note_duration_ticks)
        } else {
            delayed_start
        };
        let duration_ticks = aligned_end.saturating_sub(effective_start);

        let mut vel_scale = evaluate_velocity_scale(
            u,
            config.velocity_curve,
            config.velocity_tilt,
            config.pick_position,
        );
        if config.preserve_bass_string_accent && note.pitch == lowest_pitch {
            vel_scale = (vel_scale * 1.08).min(2.5);
        }
        let scaled_vel = (f64::from(note.velocity) * vel_scale).round();
        let raw_vel_i64 = if scaled_vel.is_finite() {
            scaled_vel as i64
        } else {
            i64::from(note.velocity)
        };
        let min_i64 = i64::from(config.velocity_min);
        let max_i64 = i64::from(config.velocity_max);
        let tilted_velocity = if raw_vel_i64 < min_i64 {
            was_clamped = true;
            config.velocity_min
        } else if raw_vel_i64 > max_i64 {
            was_clamped = true;
            config.velocity_max
        } else {
            raw_vel_i64 as u8
        };

        if was_clamped {
            clamped_count += 1;
        }
        vel_sum += u64::from(tilted_velocity);
        min_vel = min_vel.min(tilted_velocity);
        max_vel = max_vel.max(tilted_velocity);
        min_dur = min_dur.min(duration_ticks);
        max_dur = max_dur.max(duration_ticks);
        *string_counts.entry(assigned_string).or_insert(0) += 1;

        digest = fnv1a_update(digest, &note.id.to_le_bytes());
        digest = fnv1a_update(digest, &[assigned_string, note.pitch, tilted_velocity]);
        digest = fnv1a_update(digest, &effective_start.to_le_bytes());
        digest = fnv1a_update(digest, &aligned_end.to_le_bytes());

        output_notes.push(StrummedNote {
            id: note.id,
            order_index: order_idx,
            assigned_string,
            stroke,
            pitch: note.pitch,
            channel: note.channel,
            original_start_tick: note.start_tick,
            delayed_start_tick: effective_start,
            delay_offset_ticks: delay_offset,
            original_end_tick: original_end,
            aligned_end_tick: aligned_end,
            duration_ticks,
            original_velocity: note.velocity,
            tilted_velocity,
            velocity_scale: vel_scale,
            clamped: was_clamped,
        });
    }

    let first_start = output_notes
        .first()
        .map(|n| n.delayed_start_tick)
        .unwrap_or(0);
    let last_start = output_notes
        .last()
        .map(|n| n.delayed_start_tick)
        .unwrap_or(0);
    let realized_spread = last_start.saturating_sub(first_start);
    let avg_velocity = (vel_sum as f64) / (count as f64);

    let summary = StrumAuditSummary {
        stroke,
        note_count: count,
        total_spread_ticks: realized_spread,
        min_velocity: min_vel,
        max_velocity: max_vel,
        avg_velocity,
        min_duration_ticks: if min_dur == u64::MAX { 0 } else { min_dur },
        max_duration_ticks: max_dur,
        clamped_count,
        string_counts,
        digest_fnv1a64: digest,
    };

    Ok(StrumBatchResult {
        notes: output_notes,
        summary,
    })
}

pub struct MultiStrumSequencer {
    config: PickDelayConfig,
    step_counter: usize,
    history: BTreeMap<usize, StrumBatchResult>,
}

impl MultiStrumSequencer {
    pub fn new(config: PickDelayConfig) -> Result<Self, PickDelayError> {
        validate_config(&config)?;
        Ok(Self {
            config,
            step_counter: 0,
            history: BTreeMap::new(),
        })
    }

    pub fn config(&self) -> &PickDelayConfig {
        &self.config
    }

    pub fn step_counter(&self) -> usize {
        self.step_counter
    }

    pub fn history(&self) -> &BTreeMap<usize, StrumBatchResult> {
        &self.history
    }

    pub fn reset(&mut self) {
        self.step_counter = 0;
        self.history.clear();
    }

    pub fn process_chord(
        &mut self,
        notes: &[GuitarNoteInput],
    ) -> Result<StrumBatchResult, PickDelayError> {
        let step = self.step_counter;
        let result = apply_pick_delay_strum(notes, &self.config, step)?;
        self.history.insert(step, result.clone());
        self.step_counter += 1;
        Ok(result)
    }

    pub fn sequence_digest(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        for (step, batch) in &self.history {
            hash = fnv1a_update(hash, &(*step as u64).to_le_bytes());
            hash = fnv1a_update(hash, &batch.summary.digest_fnv1a64.to_le_bytes());
        }
        hash
    }
}

#[cfg(test)]
mod tests;
