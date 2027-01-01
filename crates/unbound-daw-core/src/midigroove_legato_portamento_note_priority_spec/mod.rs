use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_PPQ: u16 = 24;
const MAX_PPQ: u16 = 15_360;
const MIN_BPM_HUNDREDTHS: u32 = 2_000;
const MAX_BPM_HUNDREDTHS: u32 = 99_900;
const MAX_PORTAMENTO_TIME_MS: f64 = 10_000.0;
const MIN_CONSTANT_RATE_MS_PER_OCTAVE: f64 = 1.0;
const MAX_CONSTANT_RATE_MS_PER_OCTAVE: f64 = 20_000.0;
const MIN_EXPONENTIAL_CURVATURE: f64 = 0.1;
const MAX_EXPONENTIAL_CURVATURE: f64 = 12.0;
const MAX_SNAP_CENTS: f64 = 100.0;
const MAX_STACK_DEPTH: usize = 128;
const MAX_PITCH_BEND_SEMITONES: f64 = 48.0;
const MIDI_MAX_VALUE: u8 = 127;
const MIDI_MAX_CHANNEL: u8 = 15;
const FNV_OFFSET_BASIS_64: u64 = 0xcbf29ce484222325;
const FNV_PRIME_64: u64 = 0x00000100000001b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NotePriorityMode {
    LowNote,
    HighNote,
    LastNote,
}

impl NotePriorityMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::LowNote => "最低音优先",
            Self::HighNote => "最高音优先",
            Self::LastNote => "最后触发音优先",
        }
    }

    fn tag(self) -> u8 {
        match self {
            Self::LowNote => 1,
            Self::HighNote => 2,
            Self::LastNote => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TriggerMode {
    Retrigger,
    LegatoOnly,
    FingeredPortamento,
}

impl TriggerMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Retrigger => "每次重触发",
            Self::LegatoOnly => "仅连奏不重触发",
            Self::FingeredPortamento => "指法滑音连奏",
        }
    }

    fn tag(self) -> u8 {
        match self {
            Self::Retrigger => 1,
            Self::LegatoOnly => 2,
            Self::FingeredPortamento => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PortamentoCurve {
    Linear,
    Exponential,
    ConstantRate,
    ConstantTime,
}

impl PortamentoCurve {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Linear => "线性滑音",
            Self::Exponential => "指数滑音",
            Self::ConstantRate => "恒定速率滑音",
            Self::ConstantTime => "恒定时间滑音",
        }
    }

    fn tag(self) -> u8 {
        match self {
            Self::Linear => 1,
            Self::Exponential => 2,
            Self::ConstantRate => 3,
            Self::ConstantTime => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeBase {
    SampleClock { sample_rate_hz: u32 },
    TickClock { ppq: u16, bpm_hundredths: u32 },
}

impl TimeBase {
    pub fn units_per_second(self) -> f64 {
        match self {
            Self::SampleClock { sample_rate_hz } => f64::from(sample_rate_hz),
            Self::TickClock {
                ppq,
                bpm_hundredths,
            } => {
                let bpm = f64::from(bpm_hundredths) / 100.0;
                f64::from(ppq) * bpm / 60.0
            }
        }
    }

    pub fn ms_to_units(self, duration_ms: f64) -> u64 {
        if !duration_ms.is_finite() || duration_ms <= 0.0 {
            return 0;
        }
        let raw = self.units_per_second() * (duration_ms / 1000.0);
        if raw <= 0.0 { 0 } else { raw.round() as u64 }
    }

    pub fn units_to_ms(self, units: u64) -> f64 {
        let rate = self.units_per_second();
        if rate <= 0.0 {
            0.0
        } else {
            (units as f64) * 1000.0 / rate
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::SampleClock { .. } => "采样时钟",
            Self::TickClock { .. } => "节拍刻度时钟",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ReleaseReturnPolicy {
    ReturnToStackTop,
    ReturnWithoutRetrigger,
    ReturnWithGlideOnly,
    SilenceOnActiveRelease,
}

impl ReleaseReturnPolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ReturnToStackTop => "回退至栈顶并遵循触发策略",
            Self::ReturnWithoutRetrigger => "回退至栈顶且不重触发",
            Self::ReturnWithGlideOnly => "回退至栈顶并强制滑音",
            Self::SilenceOnActiveRelease => "主音释放即进入静音释放",
        }
    }

    fn tag(self) -> u8 {
        match self {
            Self::ReturnToStackTop => 1,
            Self::ReturnWithoutRetrigger => 2,
            Self::ReturnWithGlideOnly => 3,
            Self::SilenceOnActiveRelease => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SustainPedalMode {
    StandardHold,
    LegatoLatch,
    IgnorePedal,
}

impl SustainPedalMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::StandardHold => "标准延音保持",
            Self::LegatoLatch => "连奏锁存保持",
            Self::IgnorePedal => "忽略延音踏板",
        }
    }

    fn tag(self) -> u8 {
        match self {
            Self::StandardHold => 1,
            Self::LegatoLatch => 2,
            Self::IgnorePedal => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SemitoneTruncationPolicy {
    Continuous,
    RoundNearestSemitone,
    FloorTowardTarget,
    SnapWithinCents(f64),
}

impl SemitoneTruncationPolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Continuous => "连续无截断",
            Self::RoundNearestSemitone => "四舍五入半音截断",
            Self::FloorTowardTarget => "朝目标步进半音截断",
            Self::SnapWithinCents(_) => "音分阈值提前吸附",
        }
    }

    fn tag(self) -> u8 {
        match self {
            Self::Continuous => 1,
            Self::RoundNearestSemitone => 2,
            Self::FloorTowardTarget => 3,
            Self::SnapWithinCents(_) => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GlideRedirectPolicy {
    FromCurrentPitch,
    FromPreviousTarget,
    SnapAndRestart,
}

impl GlideRedirectPolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::FromCurrentPitch => "从当前实时音高重定向",
            Self::FromPreviousTarget => "从上一目标音高重定向",
            Self::SnapAndRestart => "瞬时吸附后重设滑音",
        }
    }

    fn tag(self) -> u8 {
        match self {
            Self::FromCurrentPitch => 1,
            Self::FromPreviousTarget => 2,
            Self::SnapAndRestart => 3,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonoLegatoSpecConfig {
    pub priority: NotePriorityMode,
    pub trigger_mode: TriggerMode,
    pub portamento_curve: PortamentoCurve,
    pub portamento_enabled: bool,
    pub portamento_time_ms: f64,
    pub constant_rate_ms_per_octave: f64,
    pub exponential_curvature: f64,
    pub time_base: TimeBase,
    pub release_return: ReleaseReturnPolicy,
    pub sustain_mode: SustainPedalMode,
    pub sustain_threshold: u8,
    pub semitone_truncation: SemitoneTruncationPolicy,
    pub glide_redirect: GlideRedirectPolicy,
    pub max_stack_depth: usize,
    pub min_midi_note: u8,
    pub max_midi_note: u8,
    pub allow_duplicate_note_repush: bool,
    pub pitch_bend_range_semitones: f64,
}

impl Default for MonoLegatoSpecConfig {
    fn default() -> Self {
        Self {
            priority: NotePriorityMode::LastNote,
            trigger_mode: TriggerMode::FingeredPortamento,
            portamento_curve: PortamentoCurve::Exponential,
            portamento_enabled: true,
            portamento_time_ms: 80.0,
            constant_rate_ms_per_octave: 120.0,
            exponential_curvature: 3.0,
            time_base: TimeBase::SampleClock {
                sample_rate_hz: 48_000,
            },
            release_return: ReleaseReturnPolicy::ReturnWithoutRetrigger,
            sustain_mode: SustainPedalMode::StandardHold,
            sustain_threshold: 64,
            semitone_truncation: SemitoneTruncationPolicy::Continuous,
            glide_redirect: GlideRedirectPolicy::FromCurrentPitch,
            max_stack_depth: 32,
            min_midi_note: 0,
            max_midi_note: 127,
            allow_duplicate_note_repush: true,
            pitch_bend_range_semitones: 2.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum LegatoSpecError {
    InvalidSampleRate(u32),
    InvalidPpq(u16),
    InvalidBpmHundredths(u32),
    InvalidPortamentoTimeMs(f64),
    InvalidConstantRateMsPerOctave(f64),
    InvalidExponentialCurvature(f64),
    InvalidSustainThreshold(u8),
    InvalidSnapCents(f64),
    InvalidStackDepth(usize),
    InvalidNoteRange { min: u8, max: u8 },
    InvalidPitchBendRange(f64),
    NoteOutOfMidiRange(u8),
    NoteOutsideConfiguredRange { note: u8, min: u8, max: u8 },
    VelocityOutOfRange(u8),
    ChannelOutOfRange(u8),
    SustainValueOutOfRange(u8),
    StackOverflow { capacity: usize },
    EventTimestampRegressed { previous: u64, current: u64 },
}

impl fmt::Display for LegatoSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(rate) => write!(
                f,
                "采样率 {} 赫兹超出合法范围（允许 {} 至 {} 赫兹）",
                rate, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ
            ),
            Self::InvalidPpq(ppq) => write!(
                f,
                "每四分音符刻度数 {} 超出合法范围（允许 {} 至 {}）",
                ppq, MIN_PPQ, MAX_PPQ
            ),
            Self::InvalidBpmHundredths(bpm) => write!(
                f,
                "速度值 {}（百分之一拍每分）超出合法范围（允许 {} 至 {}）",
                bpm, MIN_BPM_HUNDREDTHS, MAX_BPM_HUNDREDTHS
            ),
            Self::InvalidPortamentoTimeMs(ms) => write!(
                f,
                "滑音时长 {} 毫秒非法（必须为有限数值且位于 0.0 至 {} 毫秒之间）",
                ms, MAX_PORTAMENTO_TIME_MS
            ),
            Self::InvalidConstantRateMsPerOctave(ms) => write!(
                f,
                "恒定速率每八度时长 {} 毫秒非法（必须为有限数值且位于 {} 至 {} 毫秒之间）",
                ms, MIN_CONSTANT_RATE_MS_PER_OCTAVE, MAX_CONSTANT_RATE_MS_PER_OCTAVE
            ),
            Self::InvalidExponentialCurvature(k) => write!(
                f,
                "指数滑音曲率 {} 非法（必须为有限数值且位于 {} 至 {} 之间）",
                k, MIN_EXPONENTIAL_CURVATURE, MAX_EXPONENTIAL_CURVATURE
            ),
            Self::InvalidSustainThreshold(th) => write!(
                f,
                "延音踏板判定阈值 {} 超出合法范围（允许 1 至 {}）",
                th, MIDI_MAX_VALUE
            ),
            Self::InvalidSnapCents(cents) => write!(
                f,
                "半音吸附音分阈值 {} 非法（必须为有限数值且位于 0.0 至 {} 音分之间）",
                cents, MAX_SNAP_CENTS
            ),
            Self::InvalidStackDepth(depth) => write!(
                f,
                "优先级栈最大容量 {} 超出合法范围（允许 1 至 {}）",
                depth, MAX_STACK_DEPTH
            ),
            Self::InvalidNoteRange { min, max } => write!(
                f,
                "音域范围设置非法：最低音 {} 至最高音 {}（需满足 0 至 {} 且最低音不大于最高音）",
                min, max, MIDI_MAX_VALUE
            ),
            Self::InvalidPitchBendRange(semi) => write!(
                f,
                "弯音范围 {} 半音非法（必须为有限数值且位于 0.0 至 {} 半音之间）",
                semi, MAX_PITCH_BEND_SEMITONES
            ),
            Self::NoteOutOfMidiRange(note) => {
                write!(f, "音符编号 {} 超出合法音符范围（允许 0 至 127）", note)
            }
            Self::NoteOutsideConfiguredRange { note, min, max } => write!(
                f,
                "音符编号 {} 超出当前配置音域（允许 {} 至 {}）",
                note, min, max
            ),
            Self::VelocityOutOfRange(vel) => {
                write!(f, "力度值 {} 超出合法范围（允许 0 至 127）", vel)
            }
            Self::ChannelOutOfRange(ch) => {
                write!(f, "通道编号 {} 超出合法范围（允许 0 至 15）", ch)
            }
            Self::SustainValueOutOfRange(val) => {
                write!(f, "延音踏板控制值 {} 超出合法范围（允许 0 至 127）", val)
            }
            Self::StackOverflow { capacity } => {
                write!(
                    f,
                    "音符优先级栈已达到容量上限 {}，无法继续压入新音符",
                    capacity
                )
            }
            Self::EventTimestampRegressed { previous, current } => write!(
                f,
                "事件时间戳发生倒退：当前位置 {} 早于上一次处理位置 {}",
                current, previous
            ),
        }
    }
}

impl Error for LegatoSpecError {}

pub fn validate_config(config: &MonoLegatoSpecConfig) -> Result<(), Vec<LegatoSpecError>> {
    let mut errors = Vec::new();
    match config.time_base {
        TimeBase::SampleClock { sample_rate_hz } => {
            if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
                errors.push(LegatoSpecError::InvalidSampleRate(sample_rate_hz));
            }
        }
        TimeBase::TickClock {
            ppq,
            bpm_hundredths,
        } => {
            if !(MIN_PPQ..=MAX_PPQ).contains(&ppq) {
                errors.push(LegatoSpecError::InvalidPpq(ppq));
            }
            if !(MIN_BPM_HUNDREDTHS..=MAX_BPM_HUNDREDTHS).contains(&bpm_hundredths) {
                errors.push(LegatoSpecError::InvalidBpmHundredths(bpm_hundredths));
            }
        }
    }
    if !config.portamento_time_ms.is_finite()
        || config.portamento_time_ms < 0.0
        || config.portamento_time_ms > MAX_PORTAMENTO_TIME_MS
    {
        errors.push(LegatoSpecError::InvalidPortamentoTimeMs(
            config.portamento_time_ms,
        ));
    }
    if !config.constant_rate_ms_per_octave.is_finite()
        || config.constant_rate_ms_per_octave < MIN_CONSTANT_RATE_MS_PER_OCTAVE
        || config.constant_rate_ms_per_octave > MAX_CONSTANT_RATE_MS_PER_OCTAVE
    {
        errors.push(LegatoSpecError::InvalidConstantRateMsPerOctave(
            config.constant_rate_ms_per_octave,
        ));
    }
    if !config.exponential_curvature.is_finite()
        || config.exponential_curvature < MIN_EXPONENTIAL_CURVATURE
        || config.exponential_curvature > MAX_EXPONENTIAL_CURVATURE
    {
        errors.push(LegatoSpecError::InvalidExponentialCurvature(
            config.exponential_curvature,
        ));
    }
    if config.sustain_threshold == 0 || config.sustain_threshold > MIDI_MAX_VALUE {
        errors.push(LegatoSpecError::InvalidSustainThreshold(
            config.sustain_threshold,
        ));
    }
    if let SemitoneTruncationPolicy::SnapWithinCents(cents) = config.semitone_truncation {
        if !cents.is_finite() || !(0.0..=MAX_SNAP_CENTS).contains(&cents) {
            errors.push(LegatoSpecError::InvalidSnapCents(cents));
        }
    }
    if config.max_stack_depth == 0 || config.max_stack_depth > MAX_STACK_DEPTH {
        errors.push(LegatoSpecError::InvalidStackDepth(config.max_stack_depth));
    }
    if config.min_midi_note > MIDI_MAX_VALUE
        || config.max_midi_note > MIDI_MAX_VALUE
        || config.min_midi_note > config.max_midi_note
    {
        errors.push(LegatoSpecError::InvalidNoteRange {
            min: config.min_midi_note,
            max: config.max_midi_note,
        });
    }
    if !config.pitch_bend_range_semitones.is_finite()
        || config.pitch_bend_range_semitones < 0.0
        || config.pitch_bend_range_semitones > MAX_PITCH_BEND_SEMITONES
    {
        errors.push(LegatoSpecError::InvalidPitchBendRange(
            config.pitch_bend_range_semitones,
        ));
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceGateState {
    Idle,
    Attacking,
    SustainingLegato,
    Releasing,
}

impl VoiceGateState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Idle => "空闲静音",
            Self::Attacking => "起音触发",
            Self::SustainingLegato => "连奏持续",
            Self::Releasing => "释放衰减",
        }
    }

    pub fn is_sounding(self) -> bool {
        matches!(self, Self::Attacking | Self::SustainingLegato)
    }

    fn tag(self) -> u8 {
        match self {
            Self::Idle => 0,
            Self::Attacking => 1,
            Self::SustainingLegato => 2,
            Self::Releasing => 3,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldNoteEntry {
    pub note: u8,
    pub channel: u8,
    pub velocity: u8,
    pub order_seq: u64,
    pub press_position: u64,
    pub physically_held: bool,
    pub sustained: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GlidePhaseState {
    pub active: bool,
    pub start_semitone: f64,
    pub target_semitone: f64,
    pub current_semitone: f64,
    pub quantized_semitone: f64,
    pub elapsed_units: u64,
    pub duration_units: u64,
    pub progress: f64,
    pub redirect_count: u64,
    pub completed_glides: u64,
}

impl Default for GlidePhaseState {
    fn default() -> Self {
        Self {
            active: false,
            start_semitone: 0.0,
            target_semitone: 0.0,
            current_semitone: 0.0,
            quantized_semitone: 0.0,
            elapsed_units: 0,
            duration_units: 0,
            progress: 1.0,
            redirect_count: 0,
            completed_glides: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GlideStepOutput {
    pub position: u64,
    pub glide_active: bool,
    pub completed_now: bool,
    pub current_semitone: f64,
    pub quantized_semitone: f64,
    pub target_semitone: f64,
    pub progress: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum MidiControlEvent {
    NoteOn {
        position: u64,
        channel: u8,
        note: u8,
        velocity: u8,
    },
    NoteOff {
        position: u64,
        channel: u8,
        note: u8,
        release_velocity: u8,
    },
    SustainPedal {
        position: u64,
        channel: u8,
        value: u8,
    },
    PortamentoSwitch {
        position: u64,
        enabled: bool,
    },
    PortamentoTimeMs {
        position: u64,
        time_ms: f64,
    },
    AllNotesOff {
        position: u64,
    },
    AllSoundOff {
        position: u64,
    },
}

impl MidiControlEvent {
    pub fn position(&self) -> u64 {
        match self {
            Self::NoteOn { position, .. }
            | Self::NoteOff { position, .. }
            | Self::SustainPedal { position, .. }
            | Self::PortamentoSwitch { position, .. }
            | Self::PortamentoTimeMs { position, .. }
            | Self::AllNotesOff { position }
            | Self::AllSoundOff { position } => *position,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VoiceTransitionAction {
    pub position: u64,
    pub previous_note: Option<u8>,
    pub active_note: Option<u8>,
    pub active_velocity: u8,
    pub gate_state: VoiceGateState,
    pub envelope_retriggered: bool,
    pub legato_transition: bool,
    pub glide_started: bool,
    pub glide_redirected: bool,
    pub glide_from_semitone: f64,
    pub glide_to_semitone: f64,
    pub glide_duration_units: u64,
    pub release_returned: bool,
    pub description_zh: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Error,
}

impl DiagnosticSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Warning => "警告",
            Self::Error => "错误",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagnosticFinding {
    pub code: String,
    pub severity: DiagnosticSeverity,
    pub position: u64,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DeterministicStateSnapshot {
    pub position: u64,
    pub voice_gate: VoiceGateState,
    pub active_note: Option<u8>,
    pub active_velocity: u8,
    pub sustain_engaged: bool,
    pub portamento_enabled: bool,
    pub physical_held_count: usize,
    pub sustained_only_count: usize,
    pub stack_entries: Vec<HeldNoteEntry>,
    pub glide: GlidePhaseState,
    pub event_counters: BTreeMap<String, u64>,
    pub fingerprint_fnv1a64: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DiagnosticReport {
    pub is_healthy: bool,
    pub total_events_processed: u64,
    pub rejected_events: u64,
    pub retrigger_count: u64,
    pub legato_transition_count: u64,
    pub release_return_count: u64,
    pub glide_start_count: u64,
    pub glide_redirect_count: u64,
    pub glide_completed_count: u64,
    pub sustain_hold_peak: usize,
    pub stack_depth_peak: usize,
    pub active_notes_set: BTreeSet<u8>,
    pub findings: Vec<DiagnosticFinding>,
    pub summary_zh: String,
    pub snapshot_fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SequenceRunReport {
    pub actions: Vec<VoiceTransitionAction>,
    pub final_snapshot: DeterministicStateSnapshot,
    pub diagnostic: DiagnosticReport,
}

pub fn sample_glide_curve(curve: PortamentoCurve, progress: f64, curvature: f64) -> f64 {
    let clamped = if !progress.is_finite() {
        0.0
    } else {
        progress.clamp(0.0, 1.0)
    };
    if clamped <= 0.0 {
        return 0.0;
    }
    if clamped >= 1.0 {
        return 1.0;
    }
    match curve {
        PortamentoCurve::Linear | PortamentoCurve::ConstantRate | PortamentoCurve::ConstantTime => {
            clamped
        }
        PortamentoCurve::Exponential => {
            let k = if curvature.is_finite() {
                curvature.clamp(MIN_EXPONENTIAL_CURVATURE, MAX_EXPONENTIAL_CURVATURE)
            } else {
                3.0
            };
            let denom = 1.0 - (-k).exp();
            if denom.abs() < 1.0e-12 {
                clamped
            } else {
                ((1.0 - (-k * clamped).exp()) / denom).clamp(0.0, 1.0)
            }
        }
    }
}

pub fn apply_semitone_truncation(
    policy: SemitoneTruncationPolicy,
    raw_semitone: f64,
    start_semitone: f64,
    target_semitone: f64,
) -> f64 {
    if !raw_semitone.is_finite() {
        return target_semitone;
    }
    match policy {
        SemitoneTruncationPolicy::Continuous => raw_semitone,
        SemitoneTruncationPolicy::RoundNearestSemitone => raw_semitone.round(),
        SemitoneTruncationPolicy::FloorTowardTarget => {
            if target_semitone >= start_semitone {
                raw_semitone.floor()
            } else {
                raw_semitone.ceil()
            }
        }
        SemitoneTruncationPolicy::SnapWithinCents(cents) => {
            let diff_cents = (target_semitone - raw_semitone).abs() * 100.0;
            if diff_cents <= cents {
                target_semitone
            } else {
                raw_semitone
            }
        }
    }
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV_PRIME_64);
    }
    hash
}

fn fnv1a_update_f64(hash: u64, value: f64) -> u64 {
    let normalized = if value == 0.0 { 0.0 } else { value };
    fnv1a_update(hash, &normalized.to_le_bytes())
}

#[derive(Debug, Clone)]
pub struct MonoLegatoStateMachine {
    config: MonoLegatoSpecConfig,
    position: u64,
    next_order_seq: u64,
    voice_gate: VoiceGateState,
    active_note: Option<u8>,
    active_velocity: u8,
    last_known_pitch: Option<f64>,
    sustain_engaged: bool,
    portamento_enabled: bool,
    portamento_time_ms: f64,
    stack: BTreeMap<u8, HeldNoteEntry>,
    glide: GlidePhaseState,
    event_counters: BTreeMap<String, u64>,
    total_events_processed: u64,
    rejected_events: u64,
    retrigger_count: u64,
    legato_transition_count: u64,
    release_return_count: u64,
    glide_start_count: u64,
    sustain_hold_peak: usize,
    stack_depth_peak: usize,
    findings: Vec<DiagnosticFinding>,
}

impl MonoLegatoStateMachine {
    pub fn new(config: MonoLegatoSpecConfig) -> Result<Self, Vec<LegatoSpecError>> {
        validate_config(&config)?;
        let portamento_enabled = config.portamento_enabled;
        let portamento_time_ms = config.portamento_time_ms;
        Ok(Self {
            config,
            position: 0,
            next_order_seq: 1,
            voice_gate: VoiceGateState::Idle,
            active_note: None,
            active_velocity: 0,
            last_known_pitch: None,
            sustain_engaged: false,
            portamento_enabled,
            portamento_time_ms,
            stack: BTreeMap::new(),
            glide: GlidePhaseState::default(),
            event_counters: BTreeMap::new(),
            total_events_processed: 0,
            rejected_events: 0,
            retrigger_count: 0,
            legato_transition_count: 0,
            release_return_count: 0,
            glide_start_count: 0,
            sustain_hold_peak: 0,
            stack_depth_peak: 0,
            findings: Vec::new(),
        })
    }

    pub fn config(&self) -> &MonoLegatoSpecConfig {
        &self.config
    }

    pub fn position(&self) -> u64 {
        self.position
    }

    pub fn voice_gate(&self) -> VoiceGateState {
        self.voice_gate
    }

    pub fn active_note(&self) -> Option<u8> {
        self.active_note
    }

    pub fn active_velocity(&self) -> u8 {
        self.active_velocity
    }

    pub fn sustain_engaged(&self) -> bool {
        self.sustain_engaged
    }

    pub fn portamento_enabled(&self) -> bool {
        self.portamento_enabled
    }

    pub fn current_pitch_semitone(&self) -> Option<f64> {
        if self.active_note.is_some() || self.last_known_pitch.is_some() {
            if self.glide.active || self.active_note.is_some() {
                Some(self.glide.current_semitone)
            } else {
                self.last_known_pitch
            }
        } else {
            None
        }
    }

    pub fn quantized_pitch_semitone(&self) -> Option<f64> {
        if self.active_note.is_some() {
            Some(self.glide.quantized_semitone)
        } else {
            None
        }
    }

    pub fn glide_state(&self) -> &GlidePhaseState {
        &self.glide
    }

    pub fn reset(&mut self) {
        self.position = 0;
        self.next_order_seq = 1;
        self.voice_gate = VoiceGateState::Idle;
        self.active_note = None;
        self.active_velocity = 0;
        self.last_known_pitch = None;
        self.sustain_engaged = false;
        self.portamento_enabled = self.config.portamento_enabled;
        self.portamento_time_ms = self.config.portamento_time_ms;
        self.stack.clear();
        self.glide = GlidePhaseState::default();
        self.event_counters.clear();
        self.total_events_processed = 0;
        self.rejected_events = 0;
        self.retrigger_count = 0;
        self.legato_transition_count = 0;
        self.release_return_count = 0;
        self.glide_start_count = 0;
        self.sustain_hold_peak = 0;
        self.stack_depth_peak = 0;
        self.findings.clear();
    }

    pub fn held_notes_ordered(&self) -> Vec<HeldNoteEntry> {
        let mut items: Vec<HeldNoteEntry> = self.stack.values().cloned().collect();
        match self.config.priority {
            NotePriorityMode::LowNote => {
                items.sort_by_key(|entry| (entry.note, entry.order_seq));
            }
            NotePriorityMode::HighNote => {
                items.sort_by(|a, b| {
                    b.note
                        .cmp(&a.note)
                        .then_with(|| b.order_seq.cmp(&a.order_seq))
                });
            }
            NotePriorityMode::LastNote => {
                items.sort_by(|a, b| {
                    b.order_seq
                        .cmp(&a.order_seq)
                        .then_with(|| b.note.cmp(&a.note))
                });
            }
        }
        items
    }

    pub fn compute_glide_duration_units(&self, from_semitone: f64, to_semitone: f64) -> u64 {
        let delta = (to_semitone - from_semitone).abs();
        if delta <= 1.0e-9 {
            return 0;
        }
        let duration_ms = match self.config.portamento_curve {
            PortamentoCurve::ConstantRate => {
                (delta / 12.0) * self.config.constant_rate_ms_per_octave
            }
            PortamentoCurve::Linear
            | PortamentoCurve::Exponential
            | PortamentoCurve::ConstantTime => self.portamento_time_ms,
        };
        self.config.time_base.ms_to_units(duration_ms)
    }

    pub fn advance_by(&mut self, delta_units: u64) -> Result<GlideStepOutput, LegatoSpecError> {
        self.position = self.position.saturating_add(delta_units);
        let mut completed_now = false;
        if self.glide.active && delta_units > 0 {
            self.glide.elapsed_units = self.glide.elapsed_units.saturating_add(delta_units);
            if self.glide.duration_units == 0
                || self.glide.elapsed_units >= self.glide.duration_units
            {
                self.glide.elapsed_units = self.glide.duration_units;
                self.glide.progress = 1.0;
                self.glide.current_semitone = self.glide.target_semitone;
                self.glide.quantized_semitone = apply_semitone_truncation(
                    self.config.semitone_truncation,
                    self.glide.current_semitone,
                    self.glide.start_semitone,
                    self.glide.target_semitone,
                );
                self.glide.active = false;
                self.glide.completed_glides = self.glide.completed_glides.saturating_add(1);
                completed_now = true;
            } else {
                let linear_progress =
                    (self.glide.elapsed_units as f64) / (self.glide.duration_units as f64);
                let shaped = sample_glide_curve(
                    self.config.portamento_curve,
                    linear_progress,
                    self.config.exponential_curvature,
                );
                self.glide.progress = linear_progress.clamp(0.0, 1.0);
                self.glide.current_semitone = self.glide.start_semitone
                    + (self.glide.target_semitone - self.glide.start_semitone) * shaped;
                self.glide.quantized_semitone = apply_semitone_truncation(
                    self.config.semitone_truncation,
                    self.glide.current_semitone,
                    self.glide.start_semitone,
                    self.glide.target_semitone,
                );
            }
            self.last_known_pitch = Some(self.glide.current_semitone);
        }
        Ok(GlideStepOutput {
            position: self.position,
            glide_active: self.glide.active,
            completed_now,
            current_semitone: self.glide.current_semitone,
            quantized_semitone: self.glide.quantized_semitone,
            target_semitone: self.glide.target_semitone,
            progress: self.glide.progress,
        })
    }

    pub fn advance_to(&mut self, target_position: u64) -> Result<GlideStepOutput, LegatoSpecError> {
        if target_position < self.position {
            self.rejected_events = self.rejected_events.saturating_add(1);
            let err = LegatoSpecError::EventTimestampRegressed {
                previous: self.position,
                current: target_position,
            };
            self.record_finding(
                "E_TIME_REGRESS",
                DiagnosticSeverity::Error,
                target_position,
                err.to_string(),
            );
            return Err(err);
        }
        let delta = target_position - self.position;
        self.advance_by(delta)
    }

    pub fn process_event(
        &mut self,
        event: MidiControlEvent,
    ) -> Result<VoiceTransitionAction, LegatoSpecError> {
        let ev_pos = event.position();
        if ev_pos < self.position {
            self.rejected_events = self.rejected_events.saturating_add(1);
            let err = LegatoSpecError::EventTimestampRegressed {
                previous: self.position,
                current: ev_pos,
            };
            self.record_finding(
                "E_TIME_REGRESS",
                DiagnosticSeverity::Error,
                ev_pos,
                err.to_string(),
            );
            return Err(err);
        }
        if ev_pos > self.position {
            let delta = ev_pos - self.position;
            let _ = self.advance_by(delta)?;
        }

        match event {
            MidiControlEvent::NoteOn {
                position,
                channel,
                note,
                velocity,
            } => {
                self.validate_channel_note_velocity(channel, note, velocity, position)?;
                if velocity == 0 {
                    self.increment_counter("note_on_vel0_as_off");
                    return self.handle_note_off(position, channel, note);
                }
                self.increment_counter("note_on");
                self.handle_note_on(position, channel, note, velocity)
            }
            MidiControlEvent::NoteOff {
                position,
                channel,
                note,
                release_velocity,
            } => {
                self.validate_channel_note_velocity(channel, note, release_velocity, position)?;
                self.increment_counter("note_off");
                self.handle_note_off(position, channel, note)
            }
            MidiControlEvent::SustainPedal {
                position,
                channel,
                value,
            } => {
                if channel > MIDI_MAX_CHANNEL {
                    return self.reject_error(
                        position,
                        "E_CHANNEL",
                        LegatoSpecError::ChannelOutOfRange(channel),
                    );
                }
                if value > MIDI_MAX_VALUE {
                    return self.reject_error(
                        position,
                        "E_SUSTAIN_VALUE",
                        LegatoSpecError::SustainValueOutOfRange(value),
                    );
                }
                self.increment_counter("sustain_pedal");
                self.handle_sustain_pedal(position, value)
            }
            MidiControlEvent::PortamentoSwitch { position, enabled } => {
                self.increment_counter("portamento_switch");
                self.total_events_processed = self.total_events_processed.saturating_add(1);
                self.portamento_enabled = enabled;
                let desc = if enabled {
                    String::from("滑音开关已开启")
                } else {
                    String::from("滑音开关已关闭")
                };
                Ok(self.build_noop_action(position, desc))
            }
            MidiControlEvent::PortamentoTimeMs { position, time_ms } => {
                if !time_ms.is_finite() || !(0.0..=MAX_PORTAMENTO_TIME_MS).contains(&time_ms) {
                    return self.reject_error(
                        position,
                        "E_PORTAMENTO_TIME",
                        LegatoSpecError::InvalidPortamentoTimeMs(time_ms),
                    );
                }
                self.increment_counter("portamento_time");
                self.total_events_processed = self.total_events_processed.saturating_add(1);
                self.portamento_time_ms = time_ms;
                Ok(self
                    .build_noop_action(position, format!("滑音时长已更新为 {:.2} 毫秒", time_ms)))
            }
            MidiControlEvent::AllNotesOff { position } => {
                self.increment_counter("all_notes_off");
                self.total_events_processed = self.total_events_processed.saturating_add(1);
                let prev = self.active_note;
                self.stack.clear();
                self.sustain_engaged = false;
                self.active_note = None;
                self.active_velocity = 0;
                self.voice_gate = VoiceGateState::Releasing;
                self.glide.active = false;
                self.record_finding(
                    "I_ALL_NOTES_OFF",
                    DiagnosticSeverity::Info,
                    position,
                    String::from("收到全部音符关闭指令，已清空音符优先级栈并进入释放状态"),
                );
                Ok(VoiceTransitionAction {
                    position,
                    previous_note: prev,
                    active_note: None,
                    active_velocity: 0,
                    gate_state: self.voice_gate,
                    envelope_retriggered: false,
                    legato_transition: false,
                    glide_started: false,
                    glide_redirected: false,
                    glide_from_semitone: self.glide.current_semitone,
                    glide_to_semitone: self.glide.current_semitone,
                    glide_duration_units: 0,
                    release_returned: false,
                    description_zh: String::from("全部音符关闭，单音声部进入释放状态"),
                })
            }
            MidiControlEvent::AllSoundOff { position } => {
                self.increment_counter("all_sound_off");
                self.total_events_processed = self.total_events_processed.saturating_add(1);
                let prev = self.active_note;
                self.stack.clear();
                self.sustain_engaged = false;
                self.active_note = None;
                self.active_velocity = 0;
                self.voice_gate = VoiceGateState::Idle;
                self.glide.active = false;
                self.record_finding(
                    "I_ALL_SOUND_OFF",
                    DiagnosticSeverity::Info,
                    position,
                    String::from("收到全部声音静音指令，单音声部立即复位为空闲静音"),
                );
                Ok(VoiceTransitionAction {
                    position,
                    previous_note: prev,
                    active_note: None,
                    active_velocity: 0,
                    gate_state: self.voice_gate,
                    envelope_retriggered: false,
                    legato_transition: false,
                    glide_started: false,
                    glide_redirected: false,
                    glide_from_semitone: self.glide.current_semitone,
                    glide_to_semitone: self.glide.current_semitone,
                    glide_duration_units: 0,
                    release_returned: false,
                    description_zh: String::from("全部声音立即静音，单音声部回到空闲状态"),
                })
            }
        }
    }

    pub fn run_sequence(
        &mut self,
        events: &[MidiControlEvent],
    ) -> Result<SequenceRunReport, LegatoSpecError> {
        let mut actions = Vec::with_capacity(events.len());
        for ev in events {
            let act = self.process_event(ev.clone())?;
            actions.push(act);
        }
        let final_snapshot = self.snapshot();
        let diagnostic = self.diagnostic_report();
        Ok(SequenceRunReport {
            actions,
            final_snapshot,
            diagnostic,
        })
    }

    pub fn snapshot(&self) -> DeterministicStateSnapshot {
        let stack_entries = self.held_notes_ordered();
        let mut physical_held_count = 0usize;
        let mut sustained_only_count = 0usize;
        for item in &stack_entries {
            if item.physically_held {
                physical_held_count += 1;
            } else if item.sustained {
                sustained_only_count += 1;
            }
        }
        let fingerprint = self.compute_fingerprint(&stack_entries);
        DeterministicStateSnapshot {
            position: self.position,
            voice_gate: self.voice_gate,
            active_note: self.active_note,
            active_velocity: self.active_velocity,
            sustain_engaged: self.sustain_engaged,
            portamento_enabled: self.portamento_enabled,
            physical_held_count,
            sustained_only_count,
            stack_entries,
            glide: self.glide.clone(),
            event_counters: self.event_counters.clone(),
            fingerprint_fnv1a64: fingerprint,
        }
    }

    pub fn diagnostic_report(&self) -> DiagnosticReport {
        let snapshot = self.snapshot();
        let active_notes_set: BTreeSet<u8> = self.stack.keys().copied().collect();
        let has_errors = self.rejected_events > 0
            || self
                .findings
                .iter()
                .any(|f| f.severity == DiagnosticSeverity::Error);
        let summary_zh = format!(
            "单音连奏状态机诊断：优先级={}，触发策略={}，滑音曲线={}，已处理事件={}，拒绝事件={}，重触发={}，连奏切换={}，回退释放={}，滑音启动={}，中途重定向={}，完成滑音={}，峰值栈深={}，当前状态={}。",
            self.config.priority.label_zh(),
            self.config.trigger_mode.label_zh(),
            self.config.portamento_curve.label_zh(),
            self.total_events_processed,
            self.rejected_events,
            self.retrigger_count,
            self.legato_transition_count,
            self.release_return_count,
            self.glide_start_count,
            self.glide.redirect_count,
            self.glide.completed_glides,
            self.stack_depth_peak,
            self.voice_gate.label_zh(),
        );
        DiagnosticReport {
            is_healthy: !has_errors,
            total_events_processed: self.total_events_processed,
            rejected_events: self.rejected_events,
            retrigger_count: self.retrigger_count,
            legato_transition_count: self.legato_transition_count,
            release_return_count: self.release_return_count,
            glide_start_count: self.glide_start_count,
            glide_redirect_count: self.glide.redirect_count,
            glide_completed_count: self.glide.completed_glides,
            sustain_hold_peak: self.sustain_hold_peak,
            stack_depth_peak: self.stack_depth_peak,
            active_notes_set,
            findings: self.findings.clone(),
            summary_zh,
            snapshot_fingerprint: snapshot.fingerprint_fnv1a64,
        }
    }

    fn validate_channel_note_velocity(
        &mut self,
        channel: u8,
        note: u8,
        velocity: u8,
        position: u64,
    ) -> Result<(), LegatoSpecError> {
        if channel > MIDI_MAX_CHANNEL {
            return Err(self.record_and_return_error(
                position,
                "E_CHANNEL",
                LegatoSpecError::ChannelOutOfRange(channel),
            ));
        }
        if note > MIDI_MAX_VALUE {
            return Err(self.record_and_return_error(
                position,
                "E_NOTE_RANGE",
                LegatoSpecError::NoteOutOfMidiRange(note),
            ));
        }
        if note < self.config.min_midi_note || note > self.config.max_midi_note {
            return Err(self.record_and_return_error(
                position,
                "E_NOTE_CONFIG_RANGE",
                LegatoSpecError::NoteOutsideConfiguredRange {
                    note,
                    min: self.config.min_midi_note,
                    max: self.config.max_midi_note,
                },
            ));
        }
        if velocity > MIDI_MAX_VALUE {
            return Err(self.record_and_return_error(
                position,
                "E_VELOCITY",
                LegatoSpecError::VelocityOutOfRange(velocity),
            ));
        }
        Ok(())
    }

    fn reject_error(
        &mut self,
        position: u64,
        code: &str,
        err: LegatoSpecError,
    ) -> Result<VoiceTransitionAction, LegatoSpecError> {
        Err(self.record_and_return_error(position, code, err))
    }

    fn record_and_return_error(
        &mut self,
        position: u64,
        code: &str,
        err: LegatoSpecError,
    ) -> LegatoSpecError {
        self.rejected_events = self.rejected_events.saturating_add(1);
        self.record_finding(code, DiagnosticSeverity::Error, position, err.to_string());
        err
    }

    fn record_finding(
        &mut self,
        code: &str,
        severity: DiagnosticSeverity,
        position: u64,
        message_zh: String,
    ) {
        self.findings.push(DiagnosticFinding {
            code: String::from(code),
            severity,
            position,
            message_zh,
        });
    }

    fn increment_counter(&mut self, key: &str) {
        let entry = self.event_counters.entry(String::from(key)).or_insert(0);
        *entry = entry.saturating_add(1);
    }

    fn build_noop_action(&self, position: u64, description_zh: String) -> VoiceTransitionAction {
        VoiceTransitionAction {
            position,
            previous_note: self.active_note,
            active_note: self.active_note,
            active_velocity: self.active_velocity,
            gate_state: self.voice_gate,
            envelope_retriggered: false,
            legato_transition: false,
            glide_started: false,
            glide_redirected: false,
            glide_from_semitone: self.glide.current_semitone,
            glide_to_semitone: self.glide.target_semitone,
            glide_duration_units: 0,
            release_returned: false,
            description_zh,
        }
    }

    fn select_priority_winner(&self) -> Option<HeldNoteEntry> {
        let ordered = self.held_notes_ordered();
        ordered.into_iter().next()
    }

    fn update_peaks(&mut self) {
        if self.stack.len() > self.stack_depth_peak {
            self.stack_depth_peak = self.stack.len();
        }
        let sustained_only = self
            .stack
            .values()
            .filter(|e| !e.physically_held && e.sustained)
            .count();
        if sustained_only > self.sustain_hold_peak {
            self.sustain_hold_peak = sustained_only;
        }
    }

    fn handle_note_on(
        &mut self,
        position: u64,
        channel: u8,
        note: u8,
        velocity: u8,
    ) -> Result<VoiceTransitionAction, LegatoSpecError> {
        let exists = self.stack.contains_key(&note);
        if !exists && self.stack.len() >= self.config.max_stack_depth {
            return self.reject_error(
                position,
                "E_STACK_OVERFLOW",
                LegatoSpecError::StackOverflow {
                    capacity: self.config.max_stack_depth,
                },
            );
        }

        let was_sounding = self.voice_gate.is_sounding() && self.active_note.is_some();
        let prev_note = self.active_note;
        self.total_events_processed = self.total_events_processed.saturating_add(1);

        if exists && !self.config.allow_duplicate_note_repush {
            if let Some(existing) = self.stack.get_mut(&note) {
                existing.physically_held = true;
                existing.sustained = false;
                existing.velocity = velocity;
            }
            self.record_finding(
                "W_DUP_NOTE_IGNORED",
                DiagnosticSeverity::Warning,
                position,
                format!("音符 {} 已在栈中，按配置忽略重复压栈", note),
            );
            return Ok(self.build_noop_action(
                position,
                format!("重复音符 {} 已刷新按键状态，保持当前发声", note),
            ));
        }

        let seq = self.next_order_seq;
        self.next_order_seq = self.next_order_seq.saturating_add(1);
        self.stack.insert(
            note,
            HeldNoteEntry {
                note,
                channel,
                velocity,
                order_seq: seq,
                press_position: position,
                physically_held: true,
                sustained: false,
            },
        );
        self.update_peaks();

        let Some(winner) = self.select_priority_winner() else {
            return Ok(self.build_noop_action(position, String::from("优先级栈为空，无发声变化")));
        };

        if prev_note == Some(winner.note) && was_sounding && winner.note != note {
            return Ok(self.build_noop_action(
                position,
                format!(
                    "新按下音符 {} 优先级低于当前主音 {}，已入栈等待",
                    note, winner.note
                ),
            ));
        }

        let same_note_repress =
            prev_note == Some(winner.note) && was_sounding && winner.note == note;
        let is_overlap_legato = was_sounding && !same_note_repress;

        let envelope_retriggered = match self.config.trigger_mode {
            TriggerMode::Retrigger => true,
            TriggerMode::LegatoOnly | TriggerMode::FingeredPortamento => !is_overlap_legato,
        };

        let legato_transition = is_overlap_legato && !envelope_retriggered;
        let should_glide = match self.config.trigger_mode {
            TriggerMode::FingeredPortamento => {
                let latched = self.sustain_engaged
                    && self.config.sustain_mode == SustainPedalMode::LegatoLatch
                    && self.last_known_pitch.is_some();
                self.portamento_enabled && (is_overlap_legato || latched)
            }
            TriggerMode::Retrigger | TriggerMode::LegatoOnly => {
                self.portamento_enabled && self.last_known_pitch.is_some() && !same_note_repress
            }
        };

        let target_semitone = f64::from(winner.note);
        let (glide_started, glide_redirected, glide_from, glide_duration) =
            self.configure_pitch_transition(target_semitone, should_glide);

        self.active_note = Some(winner.note);
        self.active_velocity = winner.velocity;
        self.voice_gate = if envelope_retriggered {
            self.retrigger_count = self.retrigger_count.saturating_add(1);
            VoiceGateState::Attacking
        } else {
            self.legato_transition_count = self.legato_transition_count.saturating_add(1);
            VoiceGateState::SustainingLegato
        };

        let description_zh = if glide_redirected {
            format!(
                "中途重定向滑音至音符 {}（由 {:.2} 滑向 {:.2}，时长 {} 单位）",
                winner.note, glide_from, target_semitone, glide_duration
            )
        } else if glide_started {
            format!(
                "启动滑音切换至音符 {}（由 {:.2} 滑向 {:.2}，时长 {} 单位）",
                winner.note, glide_from, target_semitone, glide_duration
            )
        } else if legato_transition {
            format!("连奏切换至音符 {}（未重触发包络）", winner.note)
        } else {
            format!("起音触发音符 {}（力度 {}）", winner.note, winner.velocity)
        };

        Ok(VoiceTransitionAction {
            position,
            previous_note: prev_note,
            active_note: self.active_note,
            active_velocity: self.active_velocity,
            gate_state: self.voice_gate,
            envelope_retriggered,
            legato_transition,
            glide_started,
            glide_redirected,
            glide_from_semitone: glide_from,
            glide_to_semitone: target_semitone,
            glide_duration_units: glide_duration,
            release_returned: false,
            description_zh,
        })
    }

    fn handle_note_off(
        &mut self,
        position: u64,
        _channel: u8,
        note: u8,
    ) -> Result<VoiceTransitionAction, LegatoSpecError> {
        self.total_events_processed = self.total_events_processed.saturating_add(1);
        let prev_note = self.active_note;

        let Some(existing) = self.stack.get_mut(&note) else {
            self.record_finding(
                "W_ORPHAN_NOTE_OFF",
                DiagnosticSeverity::Warning,
                position,
                format!("收到未在活跃栈中的音符 {} 释放事件，已安全忽略", note),
            );
            return Ok(self.build_noop_action(
                position,
                format!("音符 {} 不在活跃栈中，释放事件已忽略", note),
            ));
        };

        if self.sustain_engaged && self.config.sustain_mode != SustainPedalMode::IgnorePedal {
            existing.physically_held = false;
            existing.sustained = true;
            self.update_peaks();
            return Ok(self.build_noop_action(
                position,
                format!("延音踏板保持生效，音符 {} 转入延音保持状态", note),
            ));
        }

        self.stack.remove(&note);
        if prev_note != Some(note) {
            return Ok(self.build_noop_action(
                position,
                format!("非主发声音符 {} 已从优先级栈移除，当前主音保持不变", note),
            ));
        }

        self.apply_active_release(position, prev_note)
    }

    fn handle_sustain_pedal(
        &mut self,
        position: u64,
        value: u8,
    ) -> Result<VoiceTransitionAction, LegatoSpecError> {
        self.total_events_processed = self.total_events_processed.saturating_add(1);
        if self.config.sustain_mode == SustainPedalMode::IgnorePedal {
            return Ok(self.build_noop_action(
                position,
                format!("当前配置忽略延音踏板，控制值 {} 未改变保持状态", value),
            ));
        }

        let next_engaged = value >= self.config.sustain_threshold;
        if next_engaged == self.sustain_engaged {
            return Ok(self.build_noop_action(
                position,
                if next_engaged {
                    String::from("延音踏板维持踩下状态")
                } else {
                    String::from("延音踏板维持抬起状态")
                },
            ));
        }

        self.sustain_engaged = next_engaged;
        if next_engaged {
            return Ok(self.build_noop_action(
                position,
                format!("延音踏板踩下（控制值 {}），后续释放音符将进入保持", value),
            ));
        }

        let prev_note = self.active_note;
        let to_release: Vec<u8> = self
            .stack
            .iter()
            .filter_map(|(&n, e)| {
                if !e.physically_held && e.sustained {
                    Some(n)
                } else {
                    None
                }
            })
            .collect();
        for n in &to_release {
            self.stack.remove(n);
        }

        let active_was_released = match prev_note {
            Some(n) => !self.stack.contains_key(&n),
            None => false,
        };

        if !active_was_released {
            return Ok(self.build_noop_action(
                position,
                format!(
                    "延音踏板抬起，释放 {} 个保持音符，当前主音不受影响",
                    to_release.len()
                ),
            ));
        }

        self.apply_active_release(position, prev_note)
    }

    fn apply_active_release(
        &mut self,
        position: u64,
        prev_note: Option<u8>,
    ) -> Result<VoiceTransitionAction, LegatoSpecError> {
        let Some(next_winner) = self.select_priority_winner() else {
            self.active_note = None;
            self.active_velocity = 0;
            self.voice_gate = VoiceGateState::Releasing;
            self.glide.active = false;
            return Ok(VoiceTransitionAction {
                position,
                previous_note: prev_note,
                active_note: None,
                active_velocity: 0,
                gate_state: self.voice_gate,
                envelope_retriggered: false,
                legato_transition: false,
                glide_started: false,
                glide_redirected: false,
                glide_from_semitone: self.glide.current_semitone,
                glide_to_semitone: self.glide.current_semitone,
                glide_duration_units: 0,
                release_returned: false,
                description_zh: String::from("所有音符均已释放，单音声部进入释放衰减状态"),
            });
        };

        if self.config.release_return == ReleaseReturnPolicy::SilenceOnActiveRelease {
            self.active_note = None;
            self.active_velocity = 0;
            self.voice_gate = VoiceGateState::Releasing;
            self.glide.active = false;
            self.record_finding(
                "I_RELEASE_SILENCE_WITH_STACK",
                DiagnosticSeverity::Info,
                position,
                format!(
                    "主音释放后按策略进入静音释放，栈内仍保留 {} 个音符未回退",
                    self.stack.len()
                ),
            );
            return Ok(VoiceTransitionAction {
                position,
                previous_note: prev_note,
                active_note: None,
                active_velocity: 0,
                gate_state: self.voice_gate,
                envelope_retriggered: false,
                legato_transition: false,
                glide_started: false,
                glide_redirected: false,
                glide_from_semitone: self.glide.current_semitone,
                glide_to_semitone: self.glide.current_semitone,
                glide_duration_units: 0,
                release_returned: false,
                description_zh: String::from("主音释放后按策略进入释放衰减，不执行回退"),
            });
        }

        let envelope_retriggered = match self.config.release_return {
            ReleaseReturnPolicy::ReturnToStackTop => {
                self.config.trigger_mode == TriggerMode::Retrigger
            }
            ReleaseReturnPolicy::ReturnWithoutRetrigger
            | ReleaseReturnPolicy::ReturnWithGlideOnly => false,
            ReleaseReturnPolicy::SilenceOnActiveRelease => false,
        };
        let legato_transition = !envelope_retriggered;
        let should_glide = match self.config.release_return {
            ReleaseReturnPolicy::ReturnWithGlideOnly => true,
            ReleaseReturnPolicy::ReturnToStackTop | ReleaseReturnPolicy::ReturnWithoutRetrigger => {
                self.portamento_enabled
            }
            ReleaseReturnPolicy::SilenceOnActiveRelease => false,
        };

        let target_semitone = f64::from(next_winner.note);
        let (glide_started, glide_redirected, glide_from, glide_duration) =
            self.configure_pitch_transition(target_semitone, should_glide);

        self.active_note = Some(next_winner.note);
        self.active_velocity = next_winner.velocity;
        self.release_return_count = self.release_return_count.saturating_add(1);
        self.voice_gate = if envelope_retriggered {
            self.retrigger_count = self.retrigger_count.saturating_add(1);
            VoiceGateState::Attacking
        } else {
            self.legato_transition_count = self.legato_transition_count.saturating_add(1);
            VoiceGateState::SustainingLegato
        };

        let description_zh = if glide_started {
            format!(
                "释放回退至栈顶音符 {} 并启动滑音（由 {:.2} 滑向 {:.2}，时长 {} 单位）",
                next_winner.note, glide_from, target_semitone, glide_duration
            )
        } else if envelope_retriggered {
            format!("释放回退至栈顶音符 {} 并重触发包络", next_winner.note)
        } else {
            format!(
                "释放回退至栈顶音符 {}（连奏保持不重触发）",
                next_winner.note
            )
        };

        Ok(VoiceTransitionAction {
            position,
            previous_note: prev_note,
            active_note: self.active_note,
            active_velocity: self.active_velocity,
            gate_state: self.voice_gate,
            envelope_retriggered,
            legato_transition,
            glide_started,
            glide_redirected,
            glide_from_semitone: glide_from,
            glide_to_semitone: target_semitone,
            glide_duration_units: glide_duration,
            release_returned: true,
            description_zh,
        })
    }

    fn configure_pitch_transition(
        &mut self,
        target_semitone: f64,
        should_glide: bool,
    ) -> (bool, bool, f64, u64) {
        let was_gliding = self.glide.active;
        let base_from = if was_gliding {
            match self.config.glide_redirect {
                GlideRedirectPolicy::FromCurrentPitch => self.glide.current_semitone,
                GlideRedirectPolicy::FromPreviousTarget => self.glide.target_semitone,
                GlideRedirectPolicy::SnapAndRestart => target_semitone,
            }
        } else {
            match self.last_known_pitch {
                Some(p) => p,
                None => target_semitone,
            }
        };

        if !should_glide
            || (was_gliding && self.config.glide_redirect == GlideRedirectPolicy::SnapAndRestart)
        {
            self.glide.active = false;
            self.glide.start_semitone = target_semitone;
            self.glide.target_semitone = target_semitone;
            self.glide.current_semitone = target_semitone;
            self.glide.quantized_semitone = apply_semitone_truncation(
                self.config.semitone_truncation,
                target_semitone,
                target_semitone,
                target_semitone,
            );
            self.glide.elapsed_units = 0;
            self.glide.duration_units = 0;
            self.glide.progress = 1.0;
            if was_gliding {
                self.glide.redirect_count = self.glide.redirect_count.saturating_add(1);
            }
            self.last_known_pitch = Some(target_semitone);
            return (false, was_gliding, base_from, 0);
        }

        let duration_units = self.compute_glide_duration_units(base_from, target_semitone);
        if duration_units == 0 {
            self.glide.active = false;
            self.glide.start_semitone = base_from;
            self.glide.target_semitone = target_semitone;
            self.glide.current_semitone = target_semitone;
            self.glide.quantized_semitone = apply_semitone_truncation(
                self.config.semitone_truncation,
                target_semitone,
                base_from,
                target_semitone,
            );
            self.glide.elapsed_units = 0;
            self.glide.duration_units = 0;
            self.glide.progress = 1.0;
            self.last_known_pitch = Some(target_semitone);
            return (false, false, base_from, 0);
        }

        self.glide.active = true;
        self.glide.start_semitone = base_from;
        self.glide.target_semitone = target_semitone;
        self.glide.current_semitone = base_from;
        self.glide.quantized_semitone = apply_semitone_truncation(
            self.config.semitone_truncation,
            base_from,
            base_from,
            target_semitone,
        );
        self.glide.elapsed_units = 0;
        self.glide.duration_units = duration_units;
        self.glide.progress = 0.0;
        self.glide_start_count = self.glide_start_count.saturating_add(1);
        if was_gliding {
            self.glide.redirect_count = self.glide.redirect_count.saturating_add(1);
        }
        self.last_known_pitch = Some(base_from);
        (true, was_gliding, base_from, duration_units)
    }

    fn compute_fingerprint(&self, ordered_stack: &[HeldNoteEntry]) -> u64 {
        let mut h = FNV_OFFSET_BASIS_64;
        h = fnv1a_update(h, &[self.config.priority.tag()]);
        h = fnv1a_update(h, &[self.config.trigger_mode.tag()]);
        h = fnv1a_update(h, &[self.config.portamento_curve.tag()]);
        h = fnv1a_update(h, &[self.config.release_return.tag()]);
        h = fnv1a_update(h, &[self.config.sustain_mode.tag()]);
        h = fnv1a_update(h, &[self.config.semitone_truncation.tag()]);
        h = fnv1a_update(h, &[self.config.glide_redirect.tag()]);
        h = fnv1a_update(h, &self.position.to_le_bytes());
        h = fnv1a_update(h, &[self.voice_gate.tag()]);
        h = fnv1a_update(
            h,
            &[match self.active_note {
                Some(n) => n,
                None => 255,
            }],
        );
        h = fnv1a_update(h, &[self.active_velocity]);
        h = fnv1a_update(h, &[u8::from(self.sustain_engaged)]);
        h = fnv1a_update(h, &[u8::from(self.portamento_enabled)]);
        h = fnv1a_update(h, &[u8::from(self.glide.active)]);
        h = fnv1a_update_f64(h, self.glide.start_semitone);
        h = fnv1a_update_f64(h, self.glide.target_semitone);
        h = fnv1a_update_f64(h, self.glide.current_semitone);
        h = fnv1a_update_f64(h, self.glide.quantized_semitone);
        h = fnv1a_update(h, &self.glide.elapsed_units.to_le_bytes());
        h = fnv1a_update(h, &self.glide.duration_units.to_le_bytes());
        for entry in ordered_stack {
            h = fnv1a_update(h, &[entry.note, entry.channel, entry.velocity]);
            h = fnv1a_update(h, &entry.order_seq.to_le_bytes());
            h = fnv1a_update(
                h,
                &[u8::from(entry.physically_held), u8::from(entry.sustained)],
            );
        }
        h
    }
}

#[cfg(test)]
mod tests;
