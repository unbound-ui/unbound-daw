use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const BASE_PPQ_TICKS: u32 = 960;
const MIN_BPM_MILLI: u32 = 20_000;
const MAX_BPM_MILLI: u32 = 400_000;
const MAX_SOURCE_PPQ: u32 = 15_360;
const MAX_BASIS_POINTS: u32 = 10_000;
const MAX_VELOCITY_SCALE_BP: u32 = 40_000;
const MAX_MIDI_PITCH: u8 = 127;
const MAX_MIDI_CHANNEL: u8 = 15;
const MIN_MIDI_VELOCITY: u8 = 1;
const MAX_MIDI_VELOCITY: u8 = 127;
const MAX_STRINGS: usize = 12;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StrumSpecError {
    InvalidSourcePpq {
        actual: u32,
    },
    TickOverflow {
        raw_tick: i64,
    },
    InvalidBpmMilli {
        actual: u32,
    },
    InvalidTuning {
        detail: String,
    },
    InvalidPitch {
        note_id: u64,
        pitch: u8,
    },
    InvalidChannel {
        note_id: u64,
        channel: u8,
    },
    InvalidVelocity {
        note_id: u64,
        velocity: u8,
    },
    ZeroDuration {
        note_id: u64,
    },
    DuplicateNoteId {
        note_id: u64,
    },
    DuplicateChordId {
        chord_id: u64,
    },
    EmptyPatternSequence,
    InvalidVelocityRange {
        min_velocity: u8,
        max_velocity: u8,
    },
    InvalidBasisPoints {
        field: String,
        actual: u32,
        limit: u32,
    },
    InvalidSpreadLimit {
        max_spread_ticks: u64,
    },
    InvalidClipWindow {
        start_tick: u64,
        end_tick: u64,
    },
    InvalidTimingExponent {
        exponent_bp: u32,
    },
    InvalidStringIndex {
        note_id: u64,
        string_index: u8,
        string_count: usize,
    },
    ClipBoundaryViolation {
        note_id: u64,
        start_tick: u64,
        clip_start_tick: u64,
        clip_end_tick: u64,
    },
    InvalidMinDuration {
        min_duration_ticks: u64,
    },
    EmptyAccentNoteId,
}

impl fmt::Display for StrumSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSourcePpq { actual } => {
                write!(
                    f,
                    "不支持的源时间基准 PPQ：{actual}（允许范围 1..={MAX_SOURCE_PPQ}）"
                )
            }
            Self::TickOverflow { raw_tick } => {
                write!(f, "时间刻换算至 PPQ 960 时发生溢出：{raw_tick}")
            }
            Self::InvalidBpmMilli { actual } => {
                write!(
                    f,
                    "速度参数超出允许范围：{actual}（允许范围 {MIN_BPM_MILLI}..={MAX_BPM_MILLI}）"
                )
            }
            Self::InvalidTuning { detail } => {
                write!(f, "吉他定弦配置无效：{detail}")
            }
            Self::InvalidPitch { note_id, pitch } => {
                write!(
                    f,
                    "音符 {note_id} 音高越界：{pitch}（允许范围 0..={MAX_MIDI_PITCH}）"
                )
            }
            Self::InvalidChannel { note_id, channel } => {
                write!(
                    f,
                    "音符 {note_id} 通道越界：{channel}（允许范围 0..={MAX_MIDI_CHANNEL}）"
                )
            }
            Self::InvalidVelocity { note_id, velocity } => {
                write!(
                    f,
                    "音符 {note_id} 力度越界：{velocity}（允许范围 {MIN_MIDI_VELOCITY}..={MAX_MIDI_VELOCITY}）"
                )
            }
            Self::ZeroDuration { note_id } => {
                write!(f, "音符 {note_id} 时值不能为零")
            }
            Self::DuplicateNoteId { note_id } => {
                write!(f, "检测到重复音符标识：{note_id}")
            }
            Self::DuplicateChordId { chord_id } => {
                write!(f, "检测到重复和弦事件标识：{chord_id}")
            }
            Self::EmptyPatternSequence => {
                write!(f, "自定义扫弦方向序列不能为空")
            }
            Self::InvalidVelocityRange {
                min_velocity,
                max_velocity,
            } => {
                write!(
                    f,
                    "力度上下限无效：最小 {min_velocity}，最大 {max_velocity}"
                )
            }
            Self::InvalidBasisPoints {
                field,
                actual,
                limit,
            } => {
                write!(f, "参数 {field} 万分比越界：{actual}（允许上限 {limit}）")
            }
            Self::InvalidSpreadLimit { max_spread_ticks } => {
                write!(f, "扫弦微时差跨度参数无效：{max_spread_ticks}")
            }
            Self::InvalidClipWindow {
                start_tick,
                end_tick,
            } => {
                write!(f, "片段边界无效：起点 {start_tick} 必须小于终点 {end_tick}")
            }
            Self::InvalidTimingExponent { exponent_bp } => {
                write!(
                    f,
                    "扫弦微时差指数参数越界：{exponent_bp}（允许范围 2000..=40000）"
                )
            }
            Self::InvalidStringIndex {
                note_id,
                string_index,
                string_count,
            } => {
                write!(
                    f,
                    "音符 {note_id} 弦序越界：{string_index}（当前弦数 {string_count}）"
                )
            }
            Self::ClipBoundaryViolation {
                note_id,
                start_tick,
                clip_start_tick,
                clip_end_tick,
            } => {
                write!(
                    f,
                    "音符 {note_id} 起音刻 {start_tick} 超出片段范围 [{clip_start_tick}, {clip_end_tick})"
                )
            }
            Self::InvalidMinDuration { min_duration_ticks } => {
                write!(f, "最小时值不能为零：{min_duration_ticks}")
            }
            Self::EmptyAccentNoteId => {
                write!(f, "重音弦序配置异常")
            }
        }
    }
}

impl std::error::Error for StrumSpecError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum StrumDirection {
    Down,
    Up,
    MutedDown,
    MutedUp,
    RakeDown,
    RakeUp,
}

impl StrumDirection {
    pub fn is_upstroke(self) -> bool {
        matches!(self, Self::Up | Self::MutedUp | Self::RakeUp)
    }

    pub fn is_muted(self) -> bool {
        matches!(self, Self::MutedDown | Self::MutedUp)
    }

    pub fn is_rake(self) -> bool {
        matches!(self, Self::RakeDown | Self::RakeUp)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Down => "下扫",
            Self::Up => "上扫",
            Self::MutedDown => "闷音下扫",
            Self::MutedUp => "闷音上扫",
            Self::RakeDown => "刮奏下扫",
            Self::RakeUp => "刮奏上扫",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AlternationMode {
    DownOnly,
    UpOnly,
    AlternateDownFirst,
    AlternateUpFirst,
    PatternSequence(Vec<StrumDirection>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StrumSpreadAnchor {
    FirstNote,
    Center,
    LastNote,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimingCurve {
    Linear,
    Accelerando,
    Ritardando,
    SCurve,
    ExponentialBp(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VelocityRampCurve {
    Flat,
    Linear,
    EaseIn,
    EaseOut,
    SCurve,
    ArchAccent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpreadUnit {
    Ticks(u64),
    Milliseconds(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DurationPolicy {
    PreserveOriginal,
    AlignCommonEnd,
    TrimToNextChord { gap_ticks: u64 },
    MinimumSustain { min_ticks: u64 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipBoundaryPolicy {
    AllowOverflow,
    ClampStartAndDuration,
    RejectOverflow,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuitarTuningSpec {
    pub name: String,
    pub open_pitches: Vec<u8>,
}

impl GuitarTuningSpec {
    pub fn standard_six_string() -> Self {
        Self {
            name: String::from("标准六弦"),
            open_pitches: vec![40, 45, 50, 55, 59, 64],
        }
    }

    pub fn drop_d_six_string() -> Self {
        Self {
            name: String::from("降 D 六弦"),
            open_pitches: vec![38, 45, 50, 55, 59, 64],
        }
    }

    pub fn seven_string_standard() -> Self {
        Self {
            name: String::from("标准七弦"),
            open_pitches: vec![35, 40, 45, 50, 55, 59, 64],
        }
    }

    pub fn open_g_six_string() -> Self {
        Self {
            name: String::from("开放 G 六弦"),
            open_pitches: vec![38, 43, 50, 55, 59, 62],
        }
    }

    pub fn ukulele_four_string() -> Self {
        Self {
            name: String::from("尤克里里四弦"),
            open_pitches: vec![67, 60, 64, 69],
        }
    }

    pub fn twelve_string_standard() -> Self {
        Self {
            name: String::from("标准十二弦"),
            open_pitches: vec![40, 52, 45, 57, 50, 62, 55, 67, 59, 59, 64, 64],
        }
    }

    pub fn validate(&self) -> Result<(), StrumSpecError> {
        if self.open_pitches.is_empty() {
            return Err(StrumSpecError::InvalidTuning {
                detail: String::from("空弦音高列表不能为空"),
            });
        }
        if self.open_pitches.len() > MAX_STRINGS {
            return Err(StrumSpecError::InvalidTuning {
                detail: format!("弦数 {} 超过上限 {MAX_STRINGS}", self.open_pitches.len()),
            });
        }
        for pitch in &self.open_pitches {
            if *pitch > MAX_MIDI_PITCH {
                return Err(StrumSpecError::InvalidTuning {
                    detail: format!("空弦音高 {pitch} 超出 MIDI 范围 0..={MAX_MIDI_PITCH}"),
                });
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VelocityRampSpec {
    pub start_factor_bp: u32,
    pub end_factor_bp: u32,
    pub upstroke_scale_bp: u32,
    pub muted_scale_bp: u32,
    pub rake_scale_bp: u32,
    pub curve: VelocityRampCurve,
    pub accent_string_indices: BTreeSet<u8>,
    pub accent_boost: i16,
    pub min_velocity: u8,
    pub max_velocity: u8,
}

impl VelocityRampSpec {
    pub fn validate(&self) -> Result<(), StrumSpecError> {
        if self.min_velocity < MIN_MIDI_VELOCITY
            || self.max_velocity > MAX_MIDI_VELOCITY
            || self.min_velocity > self.max_velocity
        {
            return Err(StrumSpecError::InvalidVelocityRange {
                min_velocity: self.min_velocity,
                max_velocity: self.max_velocity,
            });
        }
        check_bp(
            "start_factor_bp",
            self.start_factor_bp,
            MAX_VELOCITY_SCALE_BP,
        )?;
        check_bp("end_factor_bp", self.end_factor_bp, MAX_VELOCITY_SCALE_BP)?;
        check_bp(
            "upstroke_scale_bp",
            self.upstroke_scale_bp,
            MAX_VELOCITY_SCALE_BP,
        )?;
        check_bp("muted_scale_bp", self.muted_scale_bp, MAX_VELOCITY_SCALE_BP)?;
        check_bp("rake_scale_bp", self.rake_scale_bp, MAX_VELOCITY_SCALE_BP)?;
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HumanizeSpec {
    pub seed: u64,
    pub timing_jitter_ticks: u64,
    pub velocity_jitter: u8,
}

impl HumanizeSpec {
    pub fn none() -> Self {
        Self {
            seed: 0,
            timing_jitter_ticks: 0,
            velocity_jitter: 0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClipWindow {
    pub start_tick: u64,
    pub end_tick: u64,
}

impl ClipWindow {
    pub fn validate(&self) -> Result<(), StrumSpecError> {
        if self.start_tick >= self.end_tick {
            return Err(StrumSpecError::InvalidClipWindow {
                start_tick: self.start_tick,
                end_tick: self.end_tick,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StrumProfileSpec {
    pub name: String,
    pub tuning: GuitarTuningSpec,
    pub alternation: AlternationMode,
    pub anchor: StrumSpreadAnchor,
    pub spread: SpreadUnit,
    pub timing_curve: TimingCurve,
    pub upstroke_spread_ratio_bp: u32,
    pub muted_spread_ratio_bp: u32,
    pub rake_spread_ratio_bp: u32,
    pub upstroke_max_strings: Option<u8>,
    pub velocity_ramp: VelocityRampSpec,
    pub duration_policy: DurationPolicy,
    pub min_duration_ticks: u64,
    pub humanize: HumanizeSpec,
    pub clip_window: Option<ClipWindow>,
    pub clip_boundary_policy: ClipBoundaryPolicy,
    pub preserve_string_order_tie_by_pitch: bool,
    pub max_allowed_spread_ticks: u64,
}

impl StrumProfileSpec {
    pub fn validate(&self) -> Result<(), StrumSpecError> {
        self.tuning.validate()?;
        if let AlternationMode::PatternSequence(seq) = &self.alternation {
            if seq.is_empty() {
                return Err(StrumSpecError::EmptyPatternSequence);
            }
        }
        if let TimingCurve::ExponentialBp(exp_bp) = self.timing_curve {
            if !(2_000..=40_000).contains(&exp_bp) {
                return Err(StrumSpecError::InvalidTimingExponent {
                    exponent_bp: exp_bp,
                });
            }
        }
        check_bp(
            "upstroke_spread_ratio_bp",
            self.upstroke_spread_ratio_bp,
            30_000,
        )?;
        check_bp("muted_spread_ratio_bp", self.muted_spread_ratio_bp, 30_000)?;
        check_bp("rake_spread_ratio_bp", self.rake_spread_ratio_bp, 40_000)?;
        self.velocity_ramp.validate()?;
        if self.min_duration_ticks == 0 {
            return Err(StrumSpecError::InvalidMinDuration {
                min_duration_ticks: self.min_duration_ticks,
            });
        }
        if let Some(window) = &self.clip_window {
            window.validate()?;
        }
        if self.max_allowed_spread_ticks == 0 {
            return Err(StrumSpecError::InvalidSpreadLimit {
                max_spread_ticks: self.max_allowed_spread_ticks,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StrumChordNote {
    pub note_id: u64,
    pub pitch: u8,
    pub channel: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub velocity: u8,
    pub string_index: Option<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StrumChordEvent {
    pub chord_id: u64,
    pub anchor_tick: u64,
    pub direction_override: Option<StrumDirection>,
    pub notes: Vec<StrumChordNote>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlannedStrumNote {
    pub note_id: u64,
    pub chord_id: u64,
    pub pitch: u8,
    pub channel: u8,
    pub string_index: u8,
    pub strike_order: u8,
    pub original_start_tick: u64,
    pub start_tick: u64,
    pub offset_ticks: i64,
    pub original_duration_ticks: u64,
    pub duration_ticks: u64,
    pub original_velocity: u8,
    pub velocity: u8,
    pub direction: StrumDirection,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChordStrumSummary {
    pub chord_id: u64,
    pub direction: StrumDirection,
    pub input_note_count: usize,
    pub output_note_count: usize,
    pub skipped_note_count: usize,
    pub first_start_tick: u64,
    pub last_start_tick: u64,
    pub actual_spread_ticks: u64,
    pub min_velocity: u8,
    pub max_velocity: u8,
    pub mean_velocity: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiagnosticLevel {
    Info,
    Warning,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StrumDiagnostic {
    pub level: DiagnosticLevel,
    pub chord_id: u64,
    pub note_id: Option<u64>,
    pub message_zh: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StrumPlanReport {
    pub ppq: u32,
    pub bpm_milli: u32,
    pub planned_notes: Vec<PlannedStrumNote>,
    pub skipped_note_ids: BTreeSet<u64>,
    pub chord_summaries: BTreeMap<u64, ChordStrumSummary>,
    pub diagnostics: Vec<StrumDiagnostic>,
    pub max_spread_ticks: u64,
    pub min_velocity_used: u8,
    pub max_velocity_used: u8,
    pub fingerprint: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StrumAuditResult {
    pub passed: bool,
    pub monotonic_timing_violations: usize,
    pub velocity_bound_violations: usize,
    pub zero_duration_violations: usize,
    pub clip_boundary_violations: usize,
    pub spread_limit_violations: usize,
    pub duplicate_note_id_violations: usize,
    pub issues_zh: Vec<String>,
}

pub fn base_ppq() -> u32 {
    BASE_PPQ_TICKS
}

pub fn scale_tick_to_ppq960(raw_tick: i64, source_ppq: u32) -> Result<i64, StrumSpecError> {
    if source_ppq == 0 || source_ppq > MAX_SOURCE_PPQ {
        return Err(StrumSpecError::InvalidSourcePpq { actual: source_ppq });
    }
    if source_ppq == BASE_PPQ_TICKS {
        return Ok(raw_tick);
    }
    let numerator = i128::from(raw_tick) * i128::from(BASE_PPQ_TICKS);
    let denom = i128::from(source_ppq);
    let rounded = if numerator >= 0 {
        (numerator + denom / 2) / denom
    } else {
        (numerator - denom / 2) / denom
    };
    i64::try_from(rounded).map_err(|_| StrumSpecError::TickOverflow { raw_tick })
}

pub fn ms_to_ticks_ppq960(ms: u32, bpm_milli: u32) -> Result<u64, StrumSpecError> {
    validate_bpm_milli(bpm_milli)?;
    let numerator = u128::from(ms) * u128::from(bpm_milli) * u128::from(BASE_PPQ_TICKS);
    let denom = 60_000_u128 * 1_000_u128;
    let rounded = (numerator + denom / 2) / denom;
    u64::try_from(rounded).map_err(|_| StrumSpecError::TickOverflow { raw_tick: i64::MAX })
}

pub fn ticks_to_ms_ppq960(ticks: u64, bpm_milli: u32) -> Result<u64, StrumSpecError> {
    validate_bpm_milli(bpm_milli)?;
    let numerator = u128::from(ticks) * 60_000_u128 * 1_000_u128;
    let denom = u128::from(bpm_milli) * u128::from(BASE_PPQ_TICKS);
    let rounded = (numerator + denom / 2) / denom;
    u64::try_from(rounded).map_err(|_| StrumSpecError::TickOverflow { raw_tick: i64::MAX })
}

pub fn acoustic_pop_strum_spec() -> StrumProfileSpec {
    let mut accent = BTreeSet::new();
    accent.insert(0);
    StrumProfileSpec {
        name: String::from("民谣流行扫弦"),
        tuning: GuitarTuningSpec::standard_six_string(),
        alternation: AlternationMode::AlternateDownFirst,
        anchor: StrumSpreadAnchor::FirstNote,
        spread: SpreadUnit::Milliseconds(28),
        timing_curve: TimingCurve::Accelerando,
        upstroke_spread_ratio_bp: 7_800,
        muted_spread_ratio_bp: 5_200,
        rake_spread_ratio_bp: 18_500,
        upstroke_max_strings: Some(5),
        velocity_ramp: VelocityRampSpec {
            start_factor_bp: 10_600,
            end_factor_bp: 8_800,
            upstroke_scale_bp: 8_600,
            muted_scale_bp: 6_500,
            rake_scale_bp: 7_200,
            curve: VelocityRampCurve::EaseOut,
            accent_string_indices: accent,
            accent_boost: 6,
            min_velocity: 28,
            max_velocity: 122,
        },
        duration_policy: DurationPolicy::AlignCommonEnd,
        min_duration_ticks: 24,
        humanize: HumanizeSpec {
            seed: 1510,
            timing_jitter_ticks: 3,
            velocity_jitter: 4,
        },
        clip_window: None,
        clip_boundary_policy: ClipBoundaryPolicy::AllowOverflow,
        preserve_string_order_tie_by_pitch: true,
        max_allowed_spread_ticks: 480,
    }
}

pub fn electric_funk_tight_spec() -> StrumProfileSpec {
    let mut accent = BTreeSet::new();
    accent.insert(3);
    accent.insert(4);
    StrumProfileSpec {
        name: String::from("电吉他放克紧致扫弦"),
        tuning: GuitarTuningSpec::standard_six_string(),
        alternation: AlternationMode::AlternateDownFirst,
        anchor: StrumSpreadAnchor::Center,
        spread: SpreadUnit::Milliseconds(14),
        timing_curve: TimingCurve::Linear,
        upstroke_spread_ratio_bp: 8_500,
        muted_spread_ratio_bp: 4_500,
        rake_spread_ratio_bp: 16_000,
        upstroke_max_strings: Some(4),
        velocity_ramp: VelocityRampSpec {
            start_factor_bp: 9_200,
            end_factor_bp: 10_800,
            upstroke_scale_bp: 10_400,
            muted_scale_bp: 5_800,
            rake_scale_bp: 6_800,
            curve: VelocityRampCurve::Linear,
            accent_string_indices: accent,
            accent_boost: 8,
            min_velocity: 32,
            max_velocity: 126,
        },
        duration_policy: DurationPolicy::TrimToNextChord { gap_ticks: 18 },
        min_duration_ticks: 20,
        humanize: HumanizeSpec::none(),
        clip_window: None,
        clip_boundary_policy: ClipBoundaryPolicy::AllowOverflow,
        preserve_string_order_tie_by_pitch: true,
        max_allowed_spread_ticks: 240,
    }
}

pub fn ballad_wide_arpeggio_strum_spec() -> StrumProfileSpec {
    StrumProfileSpec {
        name: String::from("抒情宽展扫弦"),
        tuning: GuitarTuningSpec::standard_six_string(),
        alternation: AlternationMode::DownOnly,
        anchor: StrumSpreadAnchor::LastNote,
        spread: SpreadUnit::Milliseconds(62),
        timing_curve: TimingCurve::SCurve,
        upstroke_spread_ratio_bp: 8_000,
        muted_spread_ratio_bp: 5_500,
        rake_spread_ratio_bp: 20_000,
        upstroke_max_strings: None,
        velocity_ramp: VelocityRampSpec {
            start_factor_bp: 8_400,
            end_factor_bp: 10_600,
            upstroke_scale_bp: 8_200,
            muted_scale_bp: 6_000,
            rake_scale_bp: 6_500,
            curve: VelocityRampCurve::ArchAccent,
            accent_string_indices: BTreeSet::new(),
            accent_boost: 0,
            min_velocity: 24,
            max_velocity: 112,
        },
        duration_policy: DurationPolicy::AlignCommonEnd,
        min_duration_ticks: 48,
        humanize: HumanizeSpec {
            seed: 4201,
            timing_jitter_ticks: 2,
            velocity_jitter: 3,
        },
        clip_window: None,
        clip_boundary_policy: ClipBoundaryPolicy::AllowOverflow,
        preserve_string_order_tie_by_pitch: true,
        max_allowed_spread_ticks: 720,
    }
}

pub fn palm_mute_rock_spec() -> StrumProfileSpec {
    let mut accent = BTreeSet::new();
    accent.insert(0);
    accent.insert(1);
    StrumProfileSpec {
        name: String::from("闷音摇滚强力扫弦"),
        tuning: GuitarTuningSpec::drop_d_six_string(),
        alternation: AlternationMode::PatternSequence(vec![
            StrumDirection::MutedDown,
            StrumDirection::MutedDown,
            StrumDirection::Down,
            StrumDirection::MutedUp,
        ]),
        anchor: StrumSpreadAnchor::FirstNote,
        spread: SpreadUnit::Milliseconds(16),
        timing_curve: TimingCurve::Ritardando,
        upstroke_spread_ratio_bp: 7_500,
        muted_spread_ratio_bp: 4_000,
        rake_spread_ratio_bp: 14_000,
        upstroke_max_strings: Some(3),
        velocity_ramp: VelocityRampSpec {
            start_factor_bp: 11_000,
            end_factor_bp: 8_200,
            upstroke_scale_bp: 8_400,
            muted_scale_bp: 7_000,
            rake_scale_bp: 7_500,
            curve: VelocityRampCurve::EaseIn,
            accent_string_indices: accent,
            accent_boost: 10,
            min_velocity: 40,
            max_velocity: 127,
        },
        duration_policy: DurationPolicy::MinimumSustain { min_ticks: 60 },
        min_duration_ticks: 24,
        humanize: HumanizeSpec::none(),
        clip_window: None,
        clip_boundary_policy: ClipBoundaryPolicy::AllowOverflow,
        preserve_string_order_tie_by_pitch: true,
        max_allowed_spread_ticks: 240,
    }
}

pub fn twelve_string_shimmer_spec() -> StrumProfileSpec {
    StrumProfileSpec {
        name: String::from("十二弦闪耀宽扫弦"),
        tuning: GuitarTuningSpec::twelve_string_standard(),
        alternation: AlternationMode::AlternateDownFirst,
        anchor: StrumSpreadAnchor::FirstNote,
        spread: SpreadUnit::Milliseconds(36),
        timing_curve: TimingCurve::ExponentialBp(12_500),
        upstroke_spread_ratio_bp: 8_200,
        muted_spread_ratio_bp: 5_000,
        rake_spread_ratio_bp: 19_000,
        upstroke_max_strings: Some(10),
        velocity_ramp: VelocityRampSpec {
            start_factor_bp: 9_800,
            end_factor_bp: 10_400,
            upstroke_scale_bp: 8_800,
            muted_scale_bp: 6_200,
            rake_scale_bp: 7_000,
            curve: VelocityRampCurve::SCurve,
            accent_string_indices: BTreeSet::new(),
            accent_boost: 0,
            min_velocity: 26,
            max_velocity: 118,
        },
        duration_policy: DurationPolicy::AlignCommonEnd,
        min_duration_ticks: 36,
        humanize: HumanizeSpec::none(),
        clip_window: None,
        clip_boundary_policy: ClipBoundaryPolicy::AllowOverflow,
        preserve_string_order_tie_by_pitch: true,
        max_allowed_spread_ticks: 600,
    }
}

pub fn resolve_direction_for_step(
    alternation: &AlternationMode,
    step_index: usize,
) -> StrumDirection {
    match alternation {
        AlternationMode::DownOnly => StrumDirection::Down,
        AlternationMode::UpOnly => StrumDirection::Up,
        AlternationMode::AlternateDownFirst => {
            if step_index % 2 == 0 {
                StrumDirection::Down
            } else {
                StrumDirection::Up
            }
        }
        AlternationMode::AlternateUpFirst => {
            if step_index % 2 == 0 {
                StrumDirection::Up
            } else {
                StrumDirection::Down
            }
        }
        AlternationMode::PatternSequence(seq) => {
            if let Some(dir) = seq.get(step_index % seq.len()) {
                *dir
            } else {
                StrumDirection::Down
            }
        }
    }
}

pub fn plan_strum_sequence(
    events: &[StrumChordEvent],
    spec: &StrumProfileSpec,
    bpm_milli: u32,
) -> Result<StrumPlanReport, StrumSpecError> {
    spec.validate()?;
    validate_bpm_milli(bpm_milli)?;

    let mut seen_chord_ids = BTreeSet::new();
    let mut seen_note_ids = BTreeSet::new();
    for event in events {
        if !seen_chord_ids.insert(event.chord_id) {
            return Err(StrumSpecError::DuplicateChordId {
                chord_id: event.chord_id,
            });
        }
        for note in &event.notes {
            if !seen_note_ids.insert(note.note_id) {
                return Err(StrumSpecError::DuplicateNoteId {
                    note_id: note.note_id,
                });
            }
            if note.pitch > MAX_MIDI_PITCH {
                return Err(StrumSpecError::InvalidPitch {
                    note_id: note.note_id,
                    pitch: note.pitch,
                });
            }
            if note.channel > MAX_MIDI_CHANNEL {
                return Err(StrumSpecError::InvalidChannel {
                    note_id: note.note_id,
                    channel: note.channel,
                });
            }
            if note.velocity < MIN_MIDI_VELOCITY || note.velocity > MAX_MIDI_VELOCITY {
                return Err(StrumSpecError::InvalidVelocity {
                    note_id: note.note_id,
                    velocity: note.velocity,
                });
            }
            if note.duration_ticks == 0 {
                return Err(StrumSpecError::ZeroDuration {
                    note_id: note.note_id,
                });
            }
            if let Some(idx) = note.string_index {
                if usize::from(idx) >= spec.tuning.open_pitches.len() {
                    return Err(StrumSpecError::InvalidStringIndex {
                        note_id: note.note_id,
                        string_index: idx,
                        string_count: spec.tuning.open_pitches.len(),
                    });
                }
            }
        }
    }

    let mut ordered_events: Vec<&StrumChordEvent> = events.iter().collect();
    ordered_events.sort_by_key(|ev| (ev.anchor_tick, ev.chord_id));

    let base_spread_ticks = match spec.spread {
        SpreadUnit::Ticks(ticks) => ticks,
        SpreadUnit::Milliseconds(ms) => ms_to_ticks_ppq960(ms, bpm_milli)?,
    };

    let mut planned_notes = Vec::new();
    let mut skipped_note_ids = BTreeSet::new();
    let mut chord_summaries = BTreeMap::new();
    let mut diagnostics = Vec::new();
    let mut global_max_spread: u64 = 0;
    let mut global_min_vel: u8 = MAX_MIDI_VELOCITY;
    let mut global_max_vel: u8 = MIN_MIDI_VELOCITY;
    let mut has_output_notes = false;

    for (chord_idx, event) in ordered_events.iter().enumerate() {
        let direction = match event.direction_override {
            Some(dir) => dir,
            None => resolve_direction_for_step(&spec.alternation, chord_idx),
        };
        let next_chord_tick = ordered_events.get(chord_idx + 1).map(|ev| ev.anchor_tick);

        if event.notes.is_empty() {
            diagnostics.push(StrumDiagnostic {
                level: DiagnosticLevel::Info,
                chord_id: event.chord_id,
                note_id: None,
                message_zh: format!("和弦事件 {} 不含任何音符，已跳过", event.chord_id),
            });
            continue;
        }

        let mut indexed = assign_and_order_notes(
            &event.notes,
            &spec.tuning,
            direction,
            spec.preserve_string_order_tie_by_pitch,
        );

        let mut skipped_here: usize = 0;
        if direction.is_upstroke() {
            if let Some(limit) = spec.upstroke_max_strings {
                let keep_count = usize::from(limit);
                if indexed.len() > keep_count {
                    for (_, note) in indexed.drain(keep_count..) {
                        skipped_note_ids.insert(note.note_id);
                        skipped_here += 1;
                    }
                    diagnostics.push(StrumDiagnostic {
                        level: DiagnosticLevel::Info,
                        chord_id: event.chord_id,
                        note_id: None,
                        message_zh: format!(
                            "上扫弦数限制生效，和弦 {} 省略了 {} 根低音弦",
                            event.chord_id, skipped_here
                        ),
                    });
                }
            }
        }

        let effective_spread = compute_effective_spread(base_spread_ticks, direction, spec);
        if effective_spread > spec.max_allowed_spread_ticks {
            diagnostics.push(StrumDiagnostic {
                level: DiagnosticLevel::Warning,
                chord_id: event.chord_id,
                note_id: None,
                message_zh: format!(
                    "和弦 {} 的目标扫弦跨度 {effective_spread} tick 超过上限 {} tick，已按上限收敛",
                    event.chord_id, spec.max_allowed_spread_ticks
                ),
            });
        }
        let clamped_spread = effective_spread.min(spec.max_allowed_spread_ticks);

        let count = indexed.len();
        let common_end_tick = match event
            .notes
            .iter()
            .map(|n| n.start_tick.saturating_add(n.duration_ticks))
            .max()
        {
            Some(end_tick) => end_tick,
            None => event.anchor_tick,
        };

        let mut chord_first = u64::MAX;
        let mut chord_last = 0_u64;
        let mut chord_min_vel = MAX_MIDI_VELOCITY;
        let mut chord_max_vel = MIN_MIDI_VELOCITY;
        let mut chord_vel_sum: u64 = 0;
        let mut chord_output_count: usize = 0;

        for (order_idx, (string_idx, note)) in indexed.into_iter().enumerate() {
            let norm_bp = if count <= 1 {
                0_u32
            } else {
                ((order_idx as u64) * u64::from(MAX_BASIS_POINTS) / ((count - 1) as u64)) as u32
            };

            let timed_bp = apply_timing_curve_bp(norm_bp, spec.timing_curve);
            let raw_rel_offset =
                ((u128::from(clamped_spread) * u128::from(timed_bp)) + 5_000) / 10_000;
            let rel_offset = raw_rel_offset as i64;

            let anchor_shift = match spec.anchor {
                StrumSpreadAnchor::FirstNote => 0_i64,
                StrumSpreadAnchor::Center => (clamped_spread / 2) as i64,
                StrumSpreadAnchor::LastNote => clamped_spread as i64,
            };

            let base_offset = rel_offset - anchor_shift;
            let timing_jitter = compute_signed_jitter(
                spec.humanize.seed,
                note.note_id,
                chord_idx as u64,
                u64::from(string_idx),
                spec.humanize.timing_jitter_ticks,
                0x11a5_u64,
            );
            let total_offset = base_offset.saturating_add(timing_jitter);

            let candidate_start = if total_offset >= 0 {
                note.start_tick.saturating_add(total_offset as u64)
            } else {
                note.start_tick.saturating_sub(total_offset.unsigned_abs())
            };

            let mut final_start = candidate_start;
            let mut final_duration = resolve_duration(
                note.duration_ticks,
                final_start,
                common_end_tick,
                next_chord_tick,
                spec.duration_policy,
                spec.min_duration_ticks,
            );

            if let Some(window) = &spec.clip_window {
                match spec.clip_boundary_policy {
                    ClipBoundaryPolicy::AllowOverflow => {}
                    ClipBoundaryPolicy::ClampStartAndDuration => {
                        if final_start < window.start_tick {
                            final_start = window.start_tick;
                            diagnostics.push(StrumDiagnostic {
                                level: DiagnosticLevel::Warning,
                                chord_id: event.chord_id,
                                note_id: Some(note.note_id),
                                message_zh: format!(
                                    "音符 {} 起音早于片段起点，已钳制至 {}",
                                    note.note_id, window.start_tick
                                ),
                            });
                        }
                        if final_start >= window.end_tick {
                            final_start = window.end_tick.saturating_sub(1);
                            diagnostics.push(StrumDiagnostic {
                                level: DiagnosticLevel::Warning,
                                chord_id: event.chord_id,
                                note_id: Some(note.note_id),
                                message_zh: format!(
                                    "音符 {} 起音晚于片段终点，已钳制至 {}",
                                    note.note_id, final_start
                                ),
                            });
                        }
                        let max_len = window.end_tick.saturating_sub(final_start).max(1);
                        if final_duration > max_len {
                            final_duration = max_len;
                        }
                    }
                    ClipBoundaryPolicy::RejectOverflow => {
                        if final_start < window.start_tick || final_start >= window.end_tick {
                            return Err(StrumSpecError::ClipBoundaryViolation {
                                note_id: note.note_id,
                                start_tick: final_start,
                                clip_start_tick: window.start_tick,
                                clip_end_tick: window.end_tick,
                            });
                        }
                    }
                }
            }

            let ramp_bp = apply_velocity_curve_bp(norm_bp, spec.velocity_ramp.curve);
            let start_f = i64::from(spec.velocity_ramp.start_factor_bp);
            let end_f = i64::from(spec.velocity_ramp.end_factor_bp);
            let interp_bp = start_f + ((end_f - start_f) * i64::from(ramp_bp) + 5_000) / 10_000;
            let interp_bp_u = interp_bp.max(0) as u32;

            let dir_scale = compute_direction_velocity_scale(direction, &spec.velocity_ramp);
            let combined_bp = (u128::from(interp_bp_u) * u128::from(dir_scale) + 5_000) / 10_000;
            let scaled_vel = ((u128::from(note.velocity) * combined_bp) + 5_000) / 10_000;

            let accent_bonus = if spec
                .velocity_ramp
                .accent_string_indices
                .contains(&string_idx)
            {
                i64::from(spec.velocity_ramp.accent_boost)
            } else {
                0_i64
            };
            let vel_jitter = compute_signed_jitter(
                spec.humanize.seed,
                note.note_id,
                chord_idx as u64,
                u64::from(string_idx),
                u64::from(spec.humanize.velocity_jitter),
                0x9e37_u64,
            );
            let final_vel_raw = (scaled_vel as i64)
                .saturating_add(accent_bonus)
                .saturating_add(vel_jitter);
            let final_vel = final_vel_raw.clamp(
                i64::from(spec.velocity_ramp.min_velocity),
                i64::from(spec.velocity_ramp.max_velocity),
            ) as u8;

            let final_offset = final_start as i64 - note.start_tick as i64;
            chord_first = chord_first.min(final_start);
            chord_last = chord_last.max(final_start);
            chord_min_vel = chord_min_vel.min(final_vel);
            chord_max_vel = chord_max_vel.max(final_vel);
            chord_vel_sum += u64::from(final_vel);
            chord_output_count += 1;

            global_min_vel = global_min_vel.min(final_vel);
            global_max_vel = global_max_vel.max(final_vel);
            has_output_notes = true;

            planned_notes.push(PlannedStrumNote {
                note_id: note.note_id,
                chord_id: event.chord_id,
                pitch: note.pitch,
                channel: note.channel,
                string_index: string_idx,
                strike_order: order_idx as u8,
                original_start_tick: note.start_tick,
                start_tick: final_start,
                offset_ticks: final_offset,
                original_duration_ticks: note.duration_ticks,
                duration_ticks: final_duration,
                original_velocity: note.velocity,
                velocity: final_vel,
                direction,
            });
        }

        if chord_output_count > 0 {
            let spread_actual = chord_last.saturating_sub(chord_first);
            global_max_spread = global_max_spread.max(spread_actual);
            let mean_vel = ((chord_vel_sum + (chord_output_count as u64) / 2)
                / (chord_output_count as u64)) as u8;
            chord_summaries.insert(
                event.chord_id,
                ChordStrumSummary {
                    chord_id: event.chord_id,
                    direction,
                    input_note_count: event.notes.len(),
                    output_note_count: chord_output_count,
                    skipped_note_count: skipped_here,
                    first_start_tick: chord_first,
                    last_start_tick: chord_last,
                    actual_spread_ticks: spread_actual,
                    min_velocity: chord_min_vel,
                    max_velocity: chord_max_vel,
                    mean_velocity: mean_vel,
                },
            );
        }
    }

    if !has_output_notes {
        global_min_vel = 0;
        global_max_vel = 0;
    }

    let fingerprint = compute_report_fingerprint(&planned_notes, &skipped_note_ids);

    Ok(StrumPlanReport {
        ppq: BASE_PPQ_TICKS,
        bpm_milli,
        planned_notes,
        skipped_note_ids,
        chord_summaries,
        diagnostics,
        max_spread_ticks: global_max_spread,
        min_velocity_used: global_min_vel,
        max_velocity_used: global_max_vel,
        fingerprint,
    })
}

pub fn audit_strum_plan(report: &StrumPlanReport, spec: &StrumProfileSpec) -> StrumAuditResult {
    let mut monotonic_timing_violations = 0_usize;
    let mut velocity_bound_violations = 0_usize;
    let mut zero_duration_violations = 0_usize;
    let mut clip_boundary_violations = 0_usize;
    let mut spread_limit_violations = 0_usize;
    let mut duplicate_note_id_violations = 0_usize;
    let mut issues_zh = Vec::new();

    let mut seen_ids = BTreeSet::new();
    let mut by_chord: BTreeMap<u64, Vec<&PlannedStrumNote>> = BTreeMap::new();

    for note in &report.planned_notes {
        if !seen_ids.insert(note.note_id) {
            duplicate_note_id_violations += 1;
            issues_zh.push(format!("发现重复输出音符标识：{}", note.note_id));
        }
        if note.velocity < spec.velocity_ramp.min_velocity
            || note.velocity > spec.velocity_ramp.max_velocity
        {
            velocity_bound_violations += 1;
            issues_zh.push(format!(
                "音符 {} 力度 {} 超出允许范围 [{}, {}]",
                note.note_id,
                note.velocity,
                spec.velocity_ramp.min_velocity,
                spec.velocity_ramp.max_velocity
            ));
        }
        if note.duration_ticks == 0 {
            zero_duration_violations += 1;
            issues_zh.push(format!("音符 {} 输出时值为零", note.note_id));
        }
        if let Some(window) = &spec.clip_window {
            if !matches!(spec.clip_boundary_policy, ClipBoundaryPolicy::AllowOverflow)
                && (note.start_tick < window.start_tick || note.start_tick >= window.end_tick)
            {
                clip_boundary_violations += 1;
                issues_zh.push(format!(
                    "音符 {} 起音刻 {} 超出片段范围 [{}, {})",
                    note.note_id, note.start_tick, window.start_tick, window.end_tick
                ));
            }
        }
        by_chord.entry(note.chord_id).or_default().push(note);
    }

    for (chord_id, mut notes) in by_chord {
        notes.sort_by_key(|n| n.strike_order);
        if spec.humanize.timing_jitter_ticks == 0 {
            for pair in notes.windows(2) {
                if pair[1].start_tick < pair[0].start_tick {
                    monotonic_timing_violations += 1;
                    issues_zh.push(format!(
                        "和弦 {chord_id} 音符触弦时序非单调：{} -> {}",
                        pair[0].start_tick, pair[1].start_tick
                    ));
                }
            }
        }
        if let (Some(first), Some(last)) = (notes.first(), notes.last()) {
            let spread = last.start_tick.saturating_sub(first.start_tick);
            let limit = spec
                .max_allowed_spread_ticks
                .saturating_add(spec.humanize.timing_jitter_ticks.saturating_mul(2));
            if spread > limit {
                spread_limit_violations += 1;
                issues_zh.push(format!(
                    "和弦 {chord_id} 实际扫弦跨度 {spread} tick 超过容许上限 {limit} tick"
                ));
            }
        }
    }

    let passed = monotonic_timing_violations == 0
        && velocity_bound_violations == 0
        && zero_duration_violations == 0
        && clip_boundary_violations == 0
        && spread_limit_violations == 0
        && duplicate_note_id_violations == 0;

    StrumAuditResult {
        passed,
        monotonic_timing_violations,
        velocity_bound_violations,
        zero_duration_violations,
        clip_boundary_violations,
        spread_limit_violations,
        duplicate_note_id_violations,
        issues_zh,
    }
}

fn validate_bpm_milli(bpm_milli: u32) -> Result<(), StrumSpecError> {
    if !(MIN_BPM_MILLI..=MAX_BPM_MILLI).contains(&bpm_milli) {
        return Err(StrumSpecError::InvalidBpmMilli { actual: bpm_milli });
    }
    Ok(())
}

fn check_bp(field: &str, actual: u32, limit: u32) -> Result<(), StrumSpecError> {
    if actual > limit {
        return Err(StrumSpecError::InvalidBasisPoints {
            field: String::from(field),
            actual,
            limit,
        });
    }
    Ok(())
}

fn assign_and_order_notes<'a>(
    notes: &'a [StrumChordNote],
    tuning: &GuitarTuningSpec,
    direction: StrumDirection,
    tie_by_pitch: bool,
) -> Vec<(u8, &'a StrumChordNote)> {
    let mut with_string: Vec<(u8, &'a StrumChordNote)> = notes
        .iter()
        .map(|n| {
            let inferred = match n.string_index {
                Some(idx) => idx,
                None => infer_string_index(n.pitch, tuning),
            };
            (inferred, n)
        })
        .collect();

    with_string.sort_by(|a, b| {
        let key_a = if tie_by_pitch {
            (a.0, a.1.pitch, a.1.note_id)
        } else {
            (a.0, 0_u8, a.1.note_id)
        };
        let key_b = if tie_by_pitch {
            (b.0, b.1.pitch, b.1.note_id)
        } else {
            (b.0, 0_u8, b.1.note_id)
        };
        if direction.is_upstroke() {
            key_b.cmp(&key_a)
        } else {
            key_a.cmp(&key_b)
        }
    });

    with_string
}

fn infer_string_index(pitch: u8, tuning: &GuitarTuningSpec) -> u8 {
    let mut best_idx: usize = 0;
    let mut best_score: u16 = u16::MAX;
    for (idx, open) in tuning.open_pitches.iter().enumerate() {
        let score = if pitch >= *open {
            u16::from(pitch - *open)
        } else {
            1000_u16 + u16::from(*open - pitch)
        };
        if score < best_score {
            best_score = score;
            best_idx = idx;
        }
    }
    best_idx as u8
}

fn compute_effective_spread(
    base_spread_ticks: u64,
    direction: StrumDirection,
    spec: &StrumProfileSpec,
) -> u64 {
    let mut ratio_bp: u128 = u128::from(MAX_BASIS_POINTS);
    if direction.is_upstroke() {
        ratio_bp = (ratio_bp * u128::from(spec.upstroke_spread_ratio_bp) + 5_000) / 10_000;
    }
    if direction.is_muted() {
        ratio_bp = (ratio_bp * u128::from(spec.muted_spread_ratio_bp) + 5_000) / 10_000;
    }
    if direction.is_rake() {
        ratio_bp = (ratio_bp * u128::from(spec.rake_spread_ratio_bp) + 5_000) / 10_000;
    }
    ((((u128::from(base_spread_ticks) * ratio_bp) + 5_000) / 10_000).min(u128::from(u64::MAX)))
        as u64
}

fn compute_direction_velocity_scale(direction: StrumDirection, ramp: &VelocityRampSpec) -> u32 {
    let mut scale_bp: u128 = u128::from(MAX_BASIS_POINTS);
    if direction.is_upstroke() {
        scale_bp = (scale_bp * u128::from(ramp.upstroke_scale_bp) + 5_000) / 10_000;
    }
    if direction.is_muted() {
        scale_bp = (scale_bp * u128::from(ramp.muted_scale_bp) + 5_000) / 10_000;
    }
    if direction.is_rake() {
        scale_bp = (scale_bp * u128::from(ramp.rake_scale_bp) + 5_000) / 10_000;
    }
    scale_bp as u32
}

fn apply_timing_curve_bp(t_bp: u32, curve: TimingCurve) -> u32 {
    let t = (t_bp.min(MAX_BASIS_POINTS)) as u128;
    let max_bp = u128::from(MAX_BASIS_POINTS);
    match curve {
        TimingCurve::Linear => t as u32,
        TimingCurve::Accelerando => ((t * t + max_bp / 2) / max_bp) as u32,
        TimingCurve::Ritardando => {
            let inv = max_bp - t;
            (max_bp - (inv * inv + max_bp / 2) / max_bp) as u32
        }
        TimingCurve::SCurve => {
            let t2 = (t * t) / max_bp;
            let num = t2 * (3 * max_bp - 2 * t);
            ((num + (max_bp * max_bp) / 2) / (max_bp * max_bp)) as u32
        }
        TimingCurve::ExponentialBp(exp_bp) => {
            let t_norm = (t as f64) / 10_000.0;
            let exp_val = (exp_bp as f64) / 10_000.0;
            let y = t_norm.powf(exp_val).clamp(0.0, 1.0);
            (y * 10_000.0).round() as u32
        }
    }
}

fn apply_velocity_curve_bp(t_bp: u32, curve: VelocityRampCurve) -> u32 {
    let t = (t_bp.min(MAX_BASIS_POINTS)) as u128;
    let max_bp = u128::from(MAX_BASIS_POINTS);
    match curve {
        VelocityRampCurve::Flat => 0,
        VelocityRampCurve::Linear => t as u32,
        VelocityRampCurve::EaseIn => ((t * t + max_bp / 2) / max_bp) as u32,
        VelocityRampCurve::EaseOut => {
            let inv = max_bp - t;
            (max_bp - (inv * inv + max_bp / 2) / max_bp) as u32
        }
        VelocityRampCurve::SCurve => {
            let t2 = (t * t) / max_bp;
            let num = t2 * (3 * max_bp - 2 * t);
            ((num + (max_bp * max_bp) / 2) / (max_bp * max_bp)) as u32
        }
        VelocityRampCurve::ArchAccent => {
            let mid = max_bp / 2;
            let dist = if t >= mid { t - mid } else { mid - t };
            let scaled = (dist * max_bp) / mid;
            (max_bp - (scaled * scaled + max_bp / 2) / max_bp) as u32
        }
    }
}

fn resolve_duration(
    original_duration: u64,
    start_tick: u64,
    common_end_tick: u64,
    next_chord_tick: Option<u64>,
    policy: DurationPolicy,
    min_duration_ticks: u64,
) -> u64 {
    let candidate = match policy {
        DurationPolicy::PreserveOriginal => original_duration,
        DurationPolicy::AlignCommonEnd => common_end_tick.saturating_sub(start_tick),
        DurationPolicy::TrimToNextChord { gap_ticks } => {
            let base_end = common_end_tick;
            let limited_end = match next_chord_tick {
                Some(next_tick) => base_end.min(next_tick.saturating_sub(gap_ticks)),
                None => base_end,
            };
            limited_end.saturating_sub(start_tick)
        }
        DurationPolicy::MinimumSustain { min_ticks } => original_duration.max(min_ticks),
    };
    candidate.max(min_duration_ticks)
}

fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = x;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

fn compute_signed_jitter(
    seed: u64,
    note_id: u64,
    chord_index: u64,
    string_index: u64,
    max_abs: u64,
    tag: u64,
) -> i64 {
    if max_abs == 0 {
        return 0;
    }
    let mixed = seed
        ^ note_id.wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ chord_index.wrapping_mul(0xbf58_476d_1ce4_e5b9)
        ^ string_index.wrapping_mul(0x94d0_49bb_1331_11eb)
        ^ tag;
    let h = splitmix64(mixed);
    let span = max_abs.saturating_mul(2).saturating_add(1);
    let bucket = h % span;
    bucket as i64 - max_abs as i64
}

fn fnv1a_update_u64(hash: &mut u64, value: u64) {
    for b in value.to_le_bytes() {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(FNV1A_PRIME);
    }
}

fn compute_report_fingerprint(notes: &[PlannedStrumNote], skipped: &BTreeSet<u64>) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    for note in notes {
        fnv1a_update_u64(&mut hash, note.note_id);
        fnv1a_update_u64(&mut hash, note.chord_id);
        fnv1a_update_u64(&mut hash, u64::from(note.pitch));
        fnv1a_update_u64(&mut hash, u64::from(note.string_index));
        fnv1a_update_u64(&mut hash, note.start_tick);
        fnv1a_update_u64(&mut hash, note.duration_ticks);
        fnv1a_update_u64(&mut hash, u64::from(note.velocity));
    }
    for id in skipped {
        fnv1a_update_u64(&mut hash, *id ^ 0xffff_0000_0000_0000);
    }
    hash
}

#[cfg(test)]
mod tests;
