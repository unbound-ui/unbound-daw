use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const EPSILON: f64 = 1.0e-9;
const MAX_DEAD_ZONE: f64 = 0.49;
const MAX_ALLOWED_SPEED: f64 = 64.0;
const MAX_CURVE_EXPONENT: f64 = 8.0;
const MAX_DAMPING_RATIO: f64 = 4.0;
const MIN_INERTIA_SEC: f64 = 0.005;
const MAX_INERTIA_SEC: f64 = 5.0;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MAX_ZERO_CROSS_WINDOW: usize = 4_096;
const MIN_DT_SEC: f64 = 1.0e-5;
const MAX_DT_SEC: f64 = 1.0;

#[derive(Debug, Clone, PartialEq)]
pub enum ScrubShuttleError {
    InvalidSampleRate { value: u32 },
    InvalidFrameRange { start: u64, end: u64 },
    InvalidNormalizedInput { value: f64 },
    InvalidDeadZone { dead_zone: f64 },
    InvalidSpeedBound { max_speed: f64 },
    InvalidCurveExponent { exponent: f64 },
    InvalidDampingRatio { ratio: f64 },
    InvalidInertia { inertia_sec: f64 },
    InvalidReverseGainScale { scale: f64 },
    InvalidMuteThreshold { threshold: f64 },
    InvalidZeroCrossWindow { frames: usize },
    InvalidTimeStep { dt_sec: f64 },
    InvalidCurveSteps { steps: usize },
    InvalidPlayheadFrame { frame: f64 },
    InvalidAudioBuffer { expected: usize, actual: usize },
    DuplicateDetentId { id: u32 },
    InvalidDetent { id: u32, reason: String },
    DetentOutOfRange { id: u32, speed: f64, max_speed: f64 },
    DuplicatePresetName { name: String },
    PresetNotFound { name: String },
    EmptyPresetName,
    TimelineEmpty,
}

impl fmt::Display for ScrubShuttleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { value } => {
                write!(
                    f,
                    "采样率无效：{value} Hz，必须在 {MIN_SAMPLE_RATE_HZ} 至 {MAX_SAMPLE_RATE_HZ} Hz 范围内"
                )
            }
            Self::InvalidFrameRange { start, end } => {
                write!(f, "时间线帧范围无效：起始帧 {start} 必须小于结束帧 {end}")
            }
            Self::InvalidNormalizedInput { value } => {
                write!(
                    f,
                    "归一化输入超出范围：{value}，必须位于 [-1.0, 1.0] 且为有限值"
                )
            }
            Self::InvalidDeadZone { dead_zone } => {
                write!(
                    f,
                    "死区阈值无效：{dead_zone}，必须位于 [0.0, {MAX_DEAD_ZONE}] 且为有限值"
                )
            }
            Self::InvalidSpeedBound { max_speed } => {
                write!(
                    f,
                    "最大变速倍率无效：{max_speed}，必须大于 0.0 且不超过 {MAX_ALLOWED_SPEED}"
                )
            }
            Self::InvalidCurveExponent { exponent } => {
                write!(
                    f,
                    "曲线指数无效：{exponent}，必须大于 0.0 且不超过 {MAX_CURVE_EXPONENT}"
                )
            }
            Self::InvalidDampingRatio { ratio } => {
                write!(
                    f,
                    "阻尼比无效：{ratio}，必须大于 0.0 且不超过 {MAX_DAMPING_RATIO}"
                )
            }
            Self::InvalidInertia { inertia_sec } => {
                write!(
                    f,
                    "惯性时间常数无效：{inertia_sec} 秒，必须位于 [{MIN_INERTIA_SEC}, {MAX_INERTIA_SEC}]"
                )
            }
            Self::InvalidReverseGainScale { scale } => {
                write!(f, "倒放增益系数无效：{scale}，必须大于 0.0 且不超过 2.0")
            }
            Self::InvalidMuteThreshold { threshold } => {
                write!(
                    f,
                    "静音速度阈值无效：{threshold}，必须为非负有限值且不超过最大速度"
                )
            }
            Self::InvalidZeroCrossWindow { frames } => {
                write!(
                    f,
                    "过零点吸附窗口无效：{frames} 帧，必须位于 [1, {MAX_ZERO_CROSS_WINDOW}]"
                )
            }
            Self::InvalidTimeStep { dt_sec } => {
                write!(
                    f,
                    "步进时长无效：{dt_sec} 秒，必须位于 [{MIN_DT_SEC}, {MAX_DT_SEC}]"
                )
            }
            Self::InvalidCurveSteps { steps } => {
                write!(f, "曲线采样点数无效：{steps}，必须至少为 2 个采样点")
            }
            Self::InvalidPlayheadFrame { frame } => {
                write!(f, "播放头位置无效：{frame}，必须为非负有限值")
            }
            Self::InvalidAudioBuffer { expected, actual } => {
                write!(
                    f,
                    "音频缓冲长度不足：期望至少 {expected} 采样，实际 {actual} 采样"
                )
            }
            Self::DuplicateDetentId { id } => {
                write!(f, "磁吸挡位编号重复：{id}")
            }
            Self::InvalidDetent { id, reason } => {
                write!(f, "磁吸挡位 {id} 参数无效：{reason}")
            }
            Self::DetentOutOfRange {
                id,
                speed,
                max_speed,
            } => {
                write!(
                    f,
                    "磁吸挡位 {id} 目标速度 {speed} 超出最大倍率范围 [-{max_speed}, {max_speed}]"
                )
            }
            Self::DuplicatePresetName { name } => {
                write!(f, "阻尼预设名称重复：{name}")
            }
            Self::PresetNotFound { name } => {
                write!(f, "未找到阻尼预设：{name}")
            }
            Self::EmptyPresetName => write!(f, "阻尼预设名称不能为空"),
            Self::TimelineEmpty => write!(f, "时间线缓冲为空，无法执行搓盘变速试听"),
        }
    }
}

impl Error for ScrubShuttleError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TransportScrubMode {
    Idle,
    Scrub,
    Shuttle,
    TapeVarispeed,
}

impl TransportScrubMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Scrub => "scrub",
            Self::Shuttle => "shuttle",
            Self::TapeVarispeed => "tape_varispeed",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DampingCurveKind {
    Linear,
    Quadratic,
    Cubic,
    Exponential,
    SCurveSmoothstep,
    HyperbolicTangent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DirectionPolarity {
    Stopped,
    Forward,
    Reverse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PitchBehavior {
    NaturalVarispeed,
    PitchPreserved,
    MuteBelowThreshold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EnvelopeFadeShape {
    LinearRamp,
    EqualPower,
    HannHalf,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ShuttleDetent {
    pub id: u32,
    pub label: String,
    pub target_speed: f64,
    pub snap_half_width: f64,
    pub magnetic_strength: f64,
}

impl ShuttleDetent {
    pub fn new(
        id: u32,
        label: impl Into<String>,
        target_speed: f64,
        snap_half_width: f64,
        magnetic_strength: f64,
    ) -> Result<Self, ScrubShuttleError> {
        let label = label.into();
        if label.trim().is_empty() {
            return Err(ScrubShuttleError::InvalidDetent {
                id,
                reason: String::from("挡位标签不能为空"),
            });
        }
        if !target_speed.is_finite() {
            return Err(ScrubShuttleError::InvalidDetent {
                id,
                reason: String::from("目标速度必须为有限值"),
            });
        }
        if !snap_half_width.is_finite() || snap_half_width < 0.0 || snap_half_width > 2.0 {
            return Err(ScrubShuttleError::InvalidDetent {
                id,
                reason: String::from("吸附半宽必须位于 [0.0, 2.0]"),
            });
        }
        if !magnetic_strength.is_finite() || magnetic_strength < 0.0 || magnetic_strength > 1.0 {
            return Err(ScrubShuttleError::InvalidDetent {
                id,
                reason: String::from("磁吸强度必须位于 [0.0, 1.0]"),
            });
        }
        Ok(Self {
            id,
            label,
            target_speed,
            snap_half_width,
            magnetic_strength,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DampingCurveConfig {
    pub mode: TransportScrubMode,
    pub curve: DampingCurveKind,
    pub pitch_behavior: PitchBehavior,
    pub sample_rate_hz: u32,
    pub dead_zone: f64,
    pub max_speed: f64,
    pub curve_exponent: f64,
    pub damping_ratio: f64,
    pub inertia_sec: f64,
    pub reverse_gain_scale: f64,
    pub mute_speed_threshold: f64,
    pub zero_cross_window_frames: usize,
    pub fade_shape: EnvelopeFadeShape,
    pub detents: Vec<ShuttleDetent>,
}

impl DampingCurveConfig {
    pub fn canonical_default() -> Self {
        Self {
            mode: TransportScrubMode::Shuttle,
            curve: DampingCurveKind::SCurveSmoothstep,
            pitch_behavior: PitchBehavior::NaturalVarispeed,
            sample_rate_hz: 48_000,
            dead_zone: 0.06,
            max_speed: 8.0,
            curve_exponent: 2.0,
            damping_ratio: 1.0,
            inertia_sec: 0.08,
            reverse_gain_scale: 0.92,
            mute_speed_threshold: 0.04,
            zero_cross_window_frames: 64,
            fade_shape: EnvelopeFadeShape::EqualPower,
            detents: vec![
                ShuttleDetent {
                    id: 1,
                    label: String::from("倒放 2x"),
                    target_speed: -2.0,
                    snap_half_width: 0.14,
                    magnetic_strength: 0.85,
                },
                ShuttleDetent {
                    id: 2,
                    label: String::from("倒放 1x"),
                    target_speed: -1.0,
                    snap_half_width: 0.12,
                    magnetic_strength: 0.9,
                },
                ShuttleDetent {
                    id: 3,
                    label: String::from("静止"),
                    target_speed: 0.0,
                    snap_half_width: 0.08,
                    magnetic_strength: 1.0,
                },
                ShuttleDetent {
                    id: 4,
                    label: String::from("正放 1x"),
                    target_speed: 1.0,
                    snap_half_width: 0.12,
                    magnetic_strength: 0.9,
                },
                ShuttleDetent {
                    id: 5,
                    label: String::from("正放 2x"),
                    target_speed: 2.0,
                    snap_half_width: 0.14,
                    magnetic_strength: 0.85,
                },
            ],
        }
    }

    pub fn jog_wheel_default() -> Self {
        Self {
            mode: TransportScrubMode::Scrub,
            curve: DampingCurveKind::Cubic,
            pitch_behavior: PitchBehavior::MuteBelowThreshold,
            sample_rate_hz: 48_000,
            dead_zone: 0.02,
            max_speed: 4.0,
            curve_exponent: 2.6,
            damping_ratio: 1.25,
            inertia_sec: 0.035,
            reverse_gain_scale: 1.0,
            mute_speed_threshold: 0.05,
            zero_cross_window_frames: 48,
            fade_shape: EnvelopeFadeShape::HannHalf,
            detents: vec![ShuttleDetent {
                id: 1,
                label: String::from("静止"),
                target_speed: 0.0,
                snap_half_width: 0.05,
                magnetic_strength: 1.0,
            }],
        }
    }

    pub fn tape_spool_default() -> Self {
        Self {
            mode: TransportScrubMode::TapeVarispeed,
            curve: DampingCurveKind::HyperbolicTangent,
            pitch_behavior: PitchBehavior::NaturalVarispeed,
            sample_rate_hz: 96_000,
            dead_zone: 0.04,
            max_speed: 16.0,
            curve_exponent: 2.2,
            damping_ratio: 0.82,
            inertia_sec: 0.22,
            reverse_gain_scale: 0.88,
            mute_speed_threshold: 0.03,
            zero_cross_window_frames: 96,
            fade_shape: EnvelopeFadeShape::LinearRamp,
            detents: vec![
                ShuttleDetent {
                    id: 10,
                    label: String::from("倒带 1x"),
                    target_speed: -1.0,
                    snap_half_width: 0.1,
                    magnetic_strength: 0.75,
                },
                ShuttleDetent {
                    id: 11,
                    label: String::from("停带"),
                    target_speed: 0.0,
                    snap_half_width: 0.06,
                    magnetic_strength: 0.95,
                },
                ShuttleDetent {
                    id: 12,
                    label: String::from("磁带 1x"),
                    target_speed: 1.0,
                    snap_half_width: 0.1,
                    magnetic_strength: 0.75,
                },
            ],
        }
    }

    pub fn validate(&self) -> Result<(), ScrubShuttleError> {
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(ScrubShuttleError::InvalidSampleRate {
                value: self.sample_rate_hz,
            });
        }
        if !self.dead_zone.is_finite() || self.dead_zone < 0.0 || self.dead_zone > MAX_DEAD_ZONE {
            return Err(ScrubShuttleError::InvalidDeadZone {
                dead_zone: self.dead_zone,
            });
        }
        if !self.max_speed.is_finite()
            || self.max_speed <= 0.0
            || self.max_speed > MAX_ALLOWED_SPEED
        {
            return Err(ScrubShuttleError::InvalidSpeedBound {
                max_speed: self.max_speed,
            });
        }
        if !self.curve_exponent.is_finite()
            || self.curve_exponent <= 0.0
            || self.curve_exponent > MAX_CURVE_EXPONENT
        {
            return Err(ScrubShuttleError::InvalidCurveExponent {
                exponent: self.curve_exponent,
            });
        }
        if !self.damping_ratio.is_finite()
            || self.damping_ratio <= 0.0
            || self.damping_ratio > MAX_DAMPING_RATIO
        {
            return Err(ScrubShuttleError::InvalidDampingRatio {
                ratio: self.damping_ratio,
            });
        }
        if !self.inertia_sec.is_finite()
            || self.inertia_sec < MIN_INERTIA_SEC
            || self.inertia_sec > MAX_INERTIA_SEC
        {
            return Err(ScrubShuttleError::InvalidInertia {
                inertia_sec: self.inertia_sec,
            });
        }
        if !self.reverse_gain_scale.is_finite()
            || self.reverse_gain_scale <= 0.0
            || self.reverse_gain_scale > 2.0
        {
            return Err(ScrubShuttleError::InvalidReverseGainScale {
                scale: self.reverse_gain_scale,
            });
        }
        if !self.mute_speed_threshold.is_finite()
            || self.mute_speed_threshold < 0.0
            || self.mute_speed_threshold > self.max_speed
        {
            return Err(ScrubShuttleError::InvalidMuteThreshold {
                threshold: self.mute_speed_threshold,
            });
        }
        if self.zero_cross_window_frames == 0
            || self.zero_cross_window_frames > MAX_ZERO_CROSS_WINDOW
        {
            return Err(ScrubShuttleError::InvalidZeroCrossWindow {
                frames: self.zero_cross_window_frames,
            });
        }

        let mut seen_ids = BTreeSet::new();
        for detent in &self.detents {
            if !seen_ids.insert(detent.id) {
                return Err(ScrubShuttleError::DuplicateDetentId { id: detent.id });
            }
            if detent.label.trim().is_empty() {
                return Err(ScrubShuttleError::InvalidDetent {
                    id: detent.id,
                    reason: String::from("挡位标签不能为空"),
                });
            }
            if !detent.target_speed.is_finite() {
                return Err(ScrubShuttleError::InvalidDetent {
                    id: detent.id,
                    reason: String::from("目标速度必须为有限值"),
                });
            }
            if detent.target_speed.abs() > self.max_speed + EPSILON {
                return Err(ScrubShuttleError::DetentOutOfRange {
                    id: detent.id,
                    speed: detent.target_speed,
                    max_speed: self.max_speed,
                });
            }
            if !detent.snap_half_width.is_finite()
                || detent.snap_half_width < 0.0
                || detent.snap_half_width > 2.0
            {
                return Err(ScrubShuttleError::InvalidDetent {
                    id: detent.id,
                    reason: String::from("吸附半宽必须位于 [0.0, 2.0]"),
                });
            }
            if !detent.magnetic_strength.is_finite()
                || detent.magnetic_strength < 0.0
                || detent.magnetic_strength > 1.0
            {
                return Err(ScrubShuttleError::InvalidDetent {
                    id: detent.id,
                    reason: String::from("磁吸强度必须位于 [0.0, 1.0]"),
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DampingSamplePoint {
    pub raw_input: f64,
    pub mapped_speed: f64,
    pub damping_factor: f64,
    pub direction: DirectionPolarity,
    pub snapped_detent_id: Option<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScrubShuttleState {
    pub mode: TransportScrubMode,
    pub playhead_frame: f64,
    pub current_speed: f64,
    pub target_speed: f64,
    pub velocity_accel: f64,
    pub active_detent_id: Option<u32>,
    pub direction: DirectionPolarity,
    pub audible_gain: f64,
    pub elapsed_sec: f64,
}

impl ScrubShuttleState {
    pub fn new(initial_frame: f64) -> Result<Self, ScrubShuttleError> {
        if !initial_frame.is_finite() || initial_frame < 0.0 {
            return Err(ScrubShuttleError::InvalidPlayheadFrame {
                frame: initial_frame,
            });
        }
        Ok(Self {
            mode: TransportScrubMode::Idle,
            playhead_frame: initial_frame,
            current_speed: 0.0,
            target_speed: 0.0,
            velocity_accel: 0.0,
            active_detent_id: None,
            direction: DirectionPolarity::Stopped,
            audible_gain: 0.0,
            elapsed_sec: 0.0,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VarispeedFramePlan {
    pub start_frame: f64,
    pub end_frame: f64,
    pub effective_speed: f64,
    pub pitch_ratio: f64,
    pub direction: DirectionPolarity,
    pub audible_gain: f64,
    pub zero_cross_snapped_frame: u64,
    pub snapped_detent_id: Option<u32>,
    pub fade_in_frames: usize,
    pub fade_out_frames: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VarispeedAuditSnapshot {
    pub steps_processed: usize,
    pub mode_counts: BTreeMap<String, usize>,
    pub visited_detent_ids: BTreeSet<u32>,
    pub peak_abs_speed: f64,
    pub direction_reversals: usize,
    pub zero_cross_snaps: usize,
    pub total_frames_traversed: f64,
}

impl Default for VarispeedAuditSnapshot {
    fn default() -> Self {
        Self::new()
    }
}

impl VarispeedAuditSnapshot {
    pub fn new() -> Self {
        Self {
            steps_processed: 0,
            mode_counts: BTreeMap::new(),
            visited_detent_ids: BTreeSet::new(),
            peak_abs_speed: 0.0,
            direction_reversals: 0,
            zero_cross_snaps: 0,
            total_frames_traversed: 0.0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct CurvePresetRegistry {
    presets: BTreeMap<String, DampingCurveConfig>,
    tags: BTreeMap<String, BTreeSet<String>>,
}

impl Default for CurvePresetRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl CurvePresetRegistry {
    pub fn new() -> Self {
        Self {
            presets: BTreeMap::new(),
            tags: BTreeMap::new(),
        }
    }

    pub fn with_builtins() -> Result<Self, ScrubShuttleError> {
        let mut reg = Self::new();
        reg.register(
            "shuttle_standard",
            DampingCurveConfig::canonical_default(),
            &["shuttle", "default", "s_curve"],
        )?;
        reg.register(
            "jog_precision",
            DampingCurveConfig::jog_wheel_default(),
            &["scrub", "jog", "precision"],
        )?;
        reg.register(
            "tape_spool",
            DampingCurveConfig::tape_spool_default(),
            &["tape", "varispeed", "analog"],
        )?;
        Ok(reg)
    }

    pub fn register(
        &mut self,
        name: impl Into<String>,
        config: DampingCurveConfig,
        labels: &[&str],
    ) -> Result<(), ScrubShuttleError> {
        let name = name.into();
        if name.trim().is_empty() {
            return Err(ScrubShuttleError::EmptyPresetName);
        }
        config.validate()?;
        if self.presets.contains_key(&name) {
            return Err(ScrubShuttleError::DuplicatePresetName { name });
        }
        let mut tag_set = BTreeSet::new();
        for label in labels {
            if !label.trim().is_empty() {
                tag_set.insert(String::from(*label));
            }
        }
        self.presets.insert(name.clone(), config);
        self.tags.insert(name, tag_set);
        Ok(())
    }

    pub fn get(&self, name: &str) -> Result<&DampingCurveConfig, ScrubShuttleError> {
        self.presets
            .get(name)
            .ok_or_else(|| ScrubShuttleError::PresetNotFound {
                name: String::from(name),
            })
    }

    pub fn tags_for(&self, name: &str) -> Result<&BTreeSet<String>, ScrubShuttleError> {
        self.tags
            .get(name)
            .ok_or_else(|| ScrubShuttleError::PresetNotFound {
                name: String::from(name),
            })
    }

    pub fn names(&self) -> Vec<String> {
        self.presets.keys().cloned().collect()
    }

    pub fn by_mode(&self, mode: TransportScrubMode) -> Vec<String> {
        self.presets
            .iter()
            .filter(|(_, cfg)| cfg.mode == mode)
            .map(|(name, _)| name.clone())
            .collect()
    }
}

pub fn apply_dead_zone(raw: f64, dead_zone: f64) -> f64 {
    let clamped = raw.clamp(-1.0, 1.0);
    let abs_val = clamped.abs();
    if abs_val <= dead_zone {
        return 0.0;
    }
    let denom = (1.0 - dead_zone).max(EPSILON);
    let scaled = (abs_val - dead_zone) / denom;
    scaled.clamp(0.0, 1.0).copysign(clamped)
}

pub fn evaluate_normalized_curve(kind: DampingCurveKind, x: f64, exponent: f64) -> f64 {
    let u = x.clamp(0.0, 1.0);
    match kind {
        DampingCurveKind::Linear => u,
        DampingCurveKind::Quadratic => u * u,
        DampingCurveKind::Cubic => u * u * u,
        DampingCurveKind::Exponential => {
            let k = exponent.max(EPSILON);
            let num = (k * u).exp() - 1.0;
            let den = k.exp() - 1.0;
            if den.abs() <= EPSILON {
                u
            } else {
                (num / den).clamp(0.0, 1.0)
            }
        }
        DampingCurveKind::SCurveSmoothstep => u * u * (3.0 - 2.0 * u),
        DampingCurveKind::HyperbolicTangent => {
            let k = exponent.max(EPSILON);
            let den = k.tanh();
            if den.abs() <= EPSILON {
                u
            } else {
                ((k * u).tanh() / den).clamp(0.0, 1.0)
            }
        }
    }
}

pub fn classify_direction(speed: f64, threshold: f64) -> DirectionPolarity {
    if speed.abs() <= threshold.max(EPSILON) {
        DirectionPolarity::Stopped
    } else if speed > 0.0 {
        DirectionPolarity::Forward
    } else {
        DirectionPolarity::Reverse
    }
}

pub fn compute_damping_envelope(shape: EnvelopeFadeShape, t: f64) -> f64 {
    let u = t.clamp(0.0, 1.0);
    match shape {
        EnvelopeFadeShape::LinearRamp => u,
        EnvelopeFadeShape::EqualPower => (u * std::f64::consts::FRAC_PI_2).sin(),
        EnvelopeFadeShape::HannHalf => 0.5 * (1.0 - (u * std::f64::consts::PI).cos()),
    }
}

pub fn compute_audible_gain(
    speed: f64,
    threshold: f64,
    reverse_gain_scale: f64,
    pitch_behavior: PitchBehavior,
) -> f64 {
    let abs_speed = speed.abs();
    let base_gain = match pitch_behavior {
        PitchBehavior::NaturalVarispeed => {
            if abs_speed <= EPSILON {
                0.0
            } else if abs_speed < threshold.max(EPSILON) {
                (abs_speed / threshold.max(EPSILON)).clamp(0.0, 1.0)
            } else {
                1.0
            }
        }
        PitchBehavior::PitchPreserved => {
            if abs_speed <= threshold.max(EPSILON) {
                0.0
            } else {
                let speed_attenuation = 1.0 / (1.0 + 0.06 * (abs_speed - 1.0).max(0.0));
                speed_attenuation.clamp(0.25, 1.0)
            }
        }
        PitchBehavior::MuteBelowThreshold => {
            if abs_speed <= threshold.max(EPSILON) {
                0.0
            } else {
                1.0
            }
        }
    };
    if speed < -EPSILON {
        (base_gain * reverse_gain_scale).clamp(0.0, 1.0)
    } else {
        base_gain.clamp(0.0, 1.0)
    }
}

pub fn cubic_hermite_interpolate(y0: f32, y1: f32, y2: f32, y3: f32, frac: f64) -> f32 {
    let t = frac.clamp(0.0, 1.0) as f32;
    let c0 = y1;
    let c1 = 0.5 * (y2 - y0);
    let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
    let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
    (((c3 * t + c2) * t + c1) * t + c0).clamp(-1.0, 1.0)
}

#[derive(Debug, Clone)]
pub struct ScrubShuttleEngine {
    config: DampingCurveConfig,
    state: ScrubShuttleState,
    timeline_start_frame: u64,
    timeline_end_frame: u64,
    audit: VarispeedAuditSnapshot,
}

impl ScrubShuttleEngine {
    pub fn new(
        config: DampingCurveConfig,
        timeline_start_frame: u64,
        timeline_end_frame: u64,
    ) -> Result<Self, ScrubShuttleError> {
        config.validate()?;
        if timeline_start_frame >= timeline_end_frame {
            return Err(ScrubShuttleError::InvalidFrameRange {
                start: timeline_start_frame,
                end: timeline_end_frame,
            });
        }
        let state = ScrubShuttleState::new(timeline_start_frame as f64)?;
        Ok(Self {
            config,
            state,
            timeline_start_frame,
            timeline_end_frame,
            audit: VarispeedAuditSnapshot::new(),
        })
    }

    pub fn config(&self) -> &DampingCurveConfig {
        &self.config
    }

    pub fn state(&self) -> &ScrubShuttleState {
        &self.state
    }

    pub fn audit(&self) -> &VarispeedAuditSnapshot {
        &self.audit
    }

    pub fn set_mode(&mut self, mode: TransportScrubMode) {
        self.config.mode = mode;
        self.state.mode = mode;
    }

    pub fn reset_audit(&mut self) {
        self.audit = VarispeedAuditSnapshot::new();
    }

    pub fn map_input_speed(
        &self,
        normalized_input: f64,
    ) -> Result<DampingSamplePoint, ScrubShuttleError> {
        if !normalized_input.is_finite() || normalized_input < -1.0 || normalized_input > 1.0 {
            return Err(ScrubShuttleError::InvalidNormalizedInput {
                value: normalized_input,
            });
        }
        let after_dz = apply_dead_zone(normalized_input, self.config.dead_zone);
        let mag = evaluate_normalized_curve(
            self.config.curve,
            after_dz.abs(),
            self.config.curve_exponent,
        );
        let raw_speed = (mag * self.config.max_speed).copysign(after_dz);
        let (mapped_speed, snapped_detent_id) = self.apply_detent_magnetism(raw_speed);
        let direction = classify_direction(mapped_speed, self.config.mute_speed_threshold);
        let damping_factor = if normalized_input.abs() <= EPSILON {
            1.0
        } else {
            (mapped_speed.abs() / (normalized_input.abs() * self.config.max_speed)).clamp(0.0, 1.0)
        };
        Ok(DampingSamplePoint {
            raw_input: normalized_input,
            mapped_speed,
            damping_factor,
            direction,
            snapped_detent_id,
        })
    }

    fn apply_detent_magnetism(&self, raw_speed: f64) -> (f64, Option<u32>) {
        let mut best: Option<(&ShuttleDetent, f64)> = None;
        for detent in &self.config.detents {
            let dist = (raw_speed - detent.target_speed).abs();
            if dist <= detent.snap_half_width {
                match best {
                    None => best = Some((detent, dist)),
                    Some((_, best_dist)) if dist < best_dist => best = Some((detent, dist)),
                    _ => {}
                }
            }
        }
        if let Some((detent, dist)) = best {
            let norm = if detent.snap_half_width <= EPSILON {
                0.0
            } else {
                (dist / detent.snap_half_width).clamp(0.0, 1.0)
            };
            let pull = detent.magnetic_strength * (1.0 - norm * norm);
            let snapped = raw_speed + (detent.target_speed - raw_speed) * pull;
            (snapped, Some(detent.id))
        } else {
            (raw_speed, None)
        }
    }

    pub fn evaluate_curve_table(
        &self,
        steps: usize,
    ) -> Result<Vec<DampingSamplePoint>, ScrubShuttleError> {
        if steps < 2 {
            return Err(ScrubShuttleError::InvalidCurveSteps { steps });
        }
        let mut table = Vec::with_capacity(steps);
        let denom = (steps - 1) as f64;
        for idx in 0..steps {
            let input = -1.0 + 2.0 * (idx as f64 / denom);
            table.push(self.map_input_speed(input.clamp(-1.0, 1.0))?);
        }
        Ok(table)
    }

    pub fn snap_to_zero_crossing(
        &self,
        pcm_mono: &[f32],
        target_frame: u64,
    ) -> Result<u64, ScrubShuttleError> {
        if pcm_mono.is_empty() {
            return Err(ScrubShuttleError::TimelineEmpty);
        }
        let max_idx = pcm_mono.len() - 1;
        let center = (target_frame as usize).min(max_idx);
        let start = center.saturating_sub(self.config.zero_cross_window_frames);
        let end = (center + self.config.zero_cross_window_frames).min(max_idx);

        let mut best_idx = center;
        let mut best_dist = usize::MAX;
        for idx in start..end {
            let a = pcm_mono[idx];
            let b = pcm_mono[idx + 1];
            let crosses = (a <= 0.0 && b >= 0.0) || (a >= 0.0 && b <= 0.0);
            if crosses {
                let candidate = if a.abs() <= b.abs() { idx } else { idx + 1 };
                let dist = candidate.abs_diff(center);
                if dist < best_dist {
                    best_dist = dist;
                    best_idx = candidate;
                }
            }
        }
        Ok(best_idx as u64)
    }

    pub fn step(
        &mut self,
        normalized_input: f64,
        dt_sec: f64,
        pcm_mono: &[f32],
    ) -> Result<VarispeedFramePlan, ScrubShuttleError> {
        if !dt_sec.is_finite() || dt_sec < MIN_DT_SEC || dt_sec > MAX_DT_SEC {
            return Err(ScrubShuttleError::InvalidTimeStep { dt_sec });
        }
        if pcm_mono.is_empty() {
            return Err(ScrubShuttleError::TimelineEmpty);
        }

        let sample_point = self.map_input_speed(normalized_input)?;
        let prev_dir = self.state.direction;
        let start_frame = self.state.playhead_frame;

        let omega = 1.0 / self.config.inertia_sec;
        let zeta = self.config.damping_ratio;
        let error = sample_point.mapped_speed - self.state.current_speed;
        let accel = omega * omega * error - 2.0 * zeta * omega * self.state.velocity_accel;
        self.state.velocity_accel += accel * dt_sec;
        let mut next_speed = self.state.current_speed + self.state.velocity_accel * dt_sec;
        next_speed = next_speed.clamp(-self.config.max_speed, self.config.max_speed);

        if sample_point.mapped_speed.abs() <= EPSILON && next_speed.abs() < 0.002 {
            next_speed = 0.0;
            self.state.velocity_accel = 0.0;
        }

        let delta_frames = ((self.state.current_speed + next_speed) * 0.5)
            * dt_sec
            * (self.config.sample_rate_hz as f64);
        let min_f = self.timeline_start_frame as f64;
        let max_f = self.timeline_end_frame as f64;
        let end_frame = (start_frame + delta_frames).clamp(min_f, max_f);

        let effective_speed = next_speed;
        let direction = classify_direction(effective_speed, self.config.mute_speed_threshold);
        let audible_gain = compute_audible_gain(
            effective_speed,
            self.config.mute_speed_threshold,
            self.config.reverse_gain_scale,
            self.config.pitch_behavior,
        );
        let pitch_ratio = match self.config.pitch_behavior {
            PitchBehavior::NaturalVarispeed => effective_speed.abs().max(EPSILON),
            PitchBehavior::PitchPreserved => 1.0,
            PitchBehavior::MuteBelowThreshold => {
                if direction == DirectionPolarity::Stopped {
                    0.0
                } else {
                    effective_speed.abs()
                }
            }
        };

        let target_u64 = end_frame.round() as u64;
        let zero_cross_snapped_frame = self.snap_to_zero_crossing(pcm_mono, target_u64)?;
        let snapped_flag = zero_cross_snapped_frame != target_u64;

        let active_mode = if direction == DirectionPolarity::Stopped
            && normalized_input.abs() <= self.config.dead_zone
        {
            TransportScrubMode::Idle
        } else {
            self.config.mode
        };

        self.state.mode = active_mode;
        self.state.playhead_frame = end_frame;
        self.state.current_speed = effective_speed;
        self.state.target_speed = sample_point.mapped_speed;
        self.state.active_detent_id = sample_point.snapped_detent_id;
        self.state.direction = direction;
        self.state.audible_gain = audible_gain;
        self.state.elapsed_sec += dt_sec;

        self.audit.steps_processed += 1;
        *self
            .audit
            .mode_counts
            .entry(String::from(active_mode.as_str()))
            .or_insert(0) += 1;
        if let Some(detent_id) = sample_point.snapped_detent_id {
            self.audit.visited_detent_ids.insert(detent_id);
        }
        if effective_speed.abs() > self.audit.peak_abs_speed {
            self.audit.peak_abs_speed = effective_speed.abs();
        }
        if (prev_dir == DirectionPolarity::Forward && direction == DirectionPolarity::Reverse)
            || (prev_dir == DirectionPolarity::Reverse && direction == DirectionPolarity::Forward)
        {
            self.audit.direction_reversals += 1;
        }
        if snapped_flag {
            self.audit.zero_cross_snaps += 1;
        }
        self.audit.total_frames_traversed += (end_frame - start_frame).abs();

        let fade_frames = (self.config.sample_rate_hz / 400).max(4) as usize;
        Ok(VarispeedFramePlan {
            start_frame,
            end_frame,
            effective_speed,
            pitch_ratio,
            direction,
            audible_gain,
            zero_cross_snapped_frame,
            snapped_detent_id: sample_point.snapped_detent_id,
            fade_in_frames: fade_frames,
            fade_out_frames: fade_frames,
        })
    }

    pub fn release_to_stop(
        &mut self,
        dt_sec: f64,
        pcm_mono: &[f32],
    ) -> Result<VarispeedFramePlan, ScrubShuttleError> {
        self.step(0.0, dt_sec, pcm_mono)
    }

    pub fn render_varispeed_block(
        &self,
        source_mono: &[f32],
        plan: &VarispeedFramePlan,
        out_len: usize,
    ) -> Result<Vec<f32>, ScrubShuttleError> {
        if out_len == 0 {
            return Ok(Vec::new());
        }
        if source_mono.len() < 4 {
            return Err(ScrubShuttleError::InvalidAudioBuffer {
                expected: 4,
                actual: source_mono.len(),
            });
        }
        let max_idx = (source_mono.len() - 1) as f64;
        let mut out = Vec::with_capacity(out_len);
        let speed = plan.effective_speed;
        let gain = plan.audible_gain as f32;

        for i in 0..out_len {
            let pos = (plan.start_frame + speed * (i as f64)).clamp(0.0, max_idx);
            let base = pos.floor() as usize;
            let frac = pos - (base as f64);

            let i0 = base.saturating_sub(1);
            let i1 = base.min(source_mono.len() - 1);
            let i2 = (base + 1).min(source_mono.len() - 1);
            let i3 = (base + 2).min(source_mono.len() - 1);

            let val = cubic_hermite_interpolate(
                source_mono[i0],
                source_mono[i1],
                source_mono[i2],
                source_mono[i3],
                frac,
            );
            out.push((val * gain).clamp(-1.0, 1.0));
        }

        self.apply_boundary_fade(&mut out, plan.fade_in_frames, plan.fade_out_frames);
        Ok(out)
    }

    pub fn apply_boundary_fade(
        &self,
        samples: &mut [f32],
        fade_in_frames: usize,
        fade_out_frames: usize,
    ) {
        let len = samples.len();
        if len == 0 {
            return;
        }
        let fi = fade_in_frames.min(len);
        if fi > 0 {
            for (idx, sample) in samples.iter_mut().take(fi).enumerate() {
                let t = (idx + 1) as f64 / (fi as f64);
                let env = compute_damping_envelope(self.config.fade_shape, t) as f32;
                *sample *= env;
            }
        }
        let fo = fade_out_frames.min(len);
        if fo > 0 {
            for idx in 0..fo {
                let t = (fo - idx) as f64 / (fo as f64);
                let env = compute_damping_envelope(self.config.fade_shape, t) as f32;
                let pos = len - fo + idx;
                samples[pos] *= env;
            }
        }
    }
}

#[cfg(test)]
mod tests;
