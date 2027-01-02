use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const DEFAULT_SPEED_OF_SOUND_MPS: f64 = 343.0;
const DEFAULT_MAX_MACH_RATIO: f64 = 0.9;
const DEFAULT_MIN_DELAY_SECONDS: f64 = 0.0005;
const DEFAULT_MAX_DELAY_SECONDS: f64 = 0.5;
const DEFAULT_MAX_DELAY_RATE_SPS: f64 = 0.9;
const DEFAULT_MAX_PITCH_SHIFT_SEMITONES: f64 = 24.0;
const DEFAULT_DOPPLER_SCALE: f64 = 1.0;
const DEFAULT_SMOOTHING_ALPHA: f64 = 0.25;
const DEFAULT_MAX_SOURCES: usize = 128;
const DENORMAL_EPSILON: f64 = 1e-12;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, PartialEq)]
pub enum DopplerSpecError {
    NonFiniteInput { field: &'static str },
    InvalidSpeedOfSound { value: f64 },
    InvalidSampleRate { value: u32 },
    InvalidMaxMachRatio { value: f64 },
    InvalidDelayBounds { min_seconds: f64, max_seconds: f64 },
    InvalidSlewRate { value: f64 },
    InvalidPitchShiftLimit { value: f64 },
    InvalidFrameCount { frames: usize },
    InvalidSourceId { id: u32 },
    DuplicateSourceId { id: u32 },
    SourceNotFound { id: u32 },
    SourceCapacityExceeded { current: usize, max_allowed: usize },
    InvalidDopplerScale { value: f64 },
    InvalidTimeStep { value: f64 },
    InvalidSmoothingAlpha { value: f64 },
    InvalidMaxSources { value: usize },
}

impl DopplerSpecError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::NonFiniteInput { .. } => "输入参数包含非有限数值（NaN 或无穷大）",
            Self::InvalidSpeedOfSound { .. } => "声速必须为严格大于 0 的有限数值（米/秒）",
            Self::InvalidSampleRate { .. } => "采样率必须大于 0 Hz",
            Self::InvalidMaxMachRatio { .. } => "最大马赫数钳制系数必须位于 (0, 1) 开区间内",
            Self::InvalidDelayBounds { .. } => "延迟线最小时间必须非负且严格小于最大时间",
            Self::InvalidSlewRate { .. } => "延迟线变化率上限必须大于 0",
            Self::InvalidPitchShiftLimit { .. } => "音高偏移上限（半音）必须为大于 0 的有限数值",
            Self::InvalidFrameCount { .. } => "音频块帧数必须大于 0",
            Self::InvalidSourceId { .. } => "声源编号无效（必须大于 0）",
            Self::DuplicateSourceId { .. } => "声源编号已存在，无法重复注册",
            Self::SourceNotFound { .. } => "未找到指定编号的运动声源",
            Self::SourceCapacityExceeded { .. } => "运动声源数量已超出规范允许上限",
            Self::InvalidDopplerScale { .. } => "多普勒缩放系数必须为有限非负数值",
            Self::InvalidTimeStep { .. } => "时间步长必须为严格大于 0 的有限数值",
            Self::InvalidSmoothingAlpha { .. } => "平滑系数必须位于 [0, 1] 闭区间内",
            Self::InvalidMaxSources { .. } => "最大声源容量必须大于 0",
        }
    }
}

impl fmt::Display for DopplerSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteInput { field } => {
                write!(f, "{}：{}", self.message_zh(), field)
            }
            Self::InvalidSpeedOfSound { value } => {
                write!(f, "{}：{}", self.message_zh(), value)
            }
            Self::InvalidSampleRate { value } => {
                write!(f, "{}：{}", self.message_zh(), value)
            }
            Self::InvalidMaxMachRatio { value } => {
                write!(f, "{}：{}", self.message_zh(), value)
            }
            Self::InvalidDelayBounds {
                min_seconds,
                max_seconds,
            } => {
                write!(
                    f,
                    "{}：min={}，max={}",
                    self.message_zh(),
                    min_seconds,
                    max_seconds
                )
            }
            Self::InvalidSlewRate { value } => {
                write!(f, "{}：{}", self.message_zh(), value)
            }
            Self::InvalidPitchShiftLimit { value } => {
                write!(f, "{}：{}", self.message_zh(), value)
            }
            Self::InvalidFrameCount { frames } => {
                write!(f, "{}：{}", self.message_zh(), frames)
            }
            Self::InvalidSourceId { id } => {
                write!(f, "{}：{}", self.message_zh(), id)
            }
            Self::DuplicateSourceId { id } => {
                write!(f, "{}：{}", self.message_zh(), id)
            }
            Self::SourceNotFound { id } => {
                write!(f, "{}：{}", self.message_zh(), id)
            }
            Self::SourceCapacityExceeded {
                current,
                max_allowed,
            } => {
                write!(
                    f,
                    "{}：current={}，max={}",
                    self.message_zh(),
                    current,
                    max_allowed
                )
            }
            Self::InvalidDopplerScale { value } => {
                write!(f, "{}：{}", self.message_zh(), value)
            }
            Self::InvalidTimeStep { value } => {
                write!(f, "{}：{}", self.message_zh(), value)
            }
            Self::InvalidSmoothingAlpha { value } => {
                write!(f, "{}：{}", self.message_zh(), value)
            }
            Self::InvalidMaxSources { value } => {
                write!(f, "{}：{}", self.message_zh(), value)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MachClampState {
    Stationary,
    SubsonicNominal,
    ClampedApproaching,
    ClampedReceding,
}

impl MachClampState {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Stationary => "静止",
            Self::SubsonicNominal => "亚音速正常",
            Self::ClampedApproaching => "逼近马赫钳制",
            Self::ClampedReceding => "远离马赫钳制",
        }
    }

    pub fn is_clamped(&self) -> bool {
        matches!(self, Self::ClampedApproaching | Self::ClampedReceding)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DelayInterpolationMode {
    Linear,
    CubicHermite,
    Lagrange4,
}

impl DelayInterpolationMode {
    pub fn required_guard_samples(&self) -> usize {
        match self {
            Self::Linear => 2,
            Self::CubicHermite => 4,
            Self::Lagrange4 => 6,
        }
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Linear => "线性插值",
            Self::CubicHermite => "三次埃尔米特插值",
            Self::Lagrange4 => "四阶拉格朗日插值",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PitchLimitState {
    WithinRange,
    ClampedUpper,
    ClampedLower,
}

impl PitchLimitState {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::WithinRange => "音高偏移正常",
            Self::ClampedUpper => "音高上移钳制",
            Self::ClampedLower => "音高下移钳制",
        }
    }

    pub fn is_clamped(&self) -> bool {
        matches!(self, Self::ClampedUpper | Self::ClampedLower)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DelayBoundState {
    WithinBounds,
    ClampedMin,
    ClampedMax,
}

impl DelayBoundState {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::WithinBounds => "延迟范围正常",
            Self::ClampedMin => "触及最小延迟下界",
            Self::ClampedMax => "触及最大延迟上界",
        }
    }

    pub fn is_clamped(&self) -> bool {
        matches!(self, Self::ClampedMin | Self::ClampedMax)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vec3f64 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3f64 {
    pub fn new(x: f64, y: f64, z: f64) -> Result<Self, DopplerSpecError> {
        let vec = Self {
            x: sanitize_zero(x),
            y: sanitize_zero(y),
            z: sanitize_zero(z),
        };
        vec.validate_finite("三维向量")?;
        Ok(vec)
    }

    pub fn zero() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        }
    }

    pub fn validate_finite(&self, field: &'static str) -> Result<(), DopplerSpecError> {
        if !self.x.is_finite() || !self.y.is_finite() || !self.z.is_finite() {
            return Err(DopplerSpecError::NonFiniteInput { field });
        }
        Ok(())
    }

    pub fn sub(self, other: Self) -> Self {
        Self {
            x: sanitize_zero(self.x - other.x),
            y: sanitize_zero(self.y - other.y),
            z: sanitize_zero(self.z - other.z),
        }
    }

    pub fn dot(self, other: Self) -> f64 {
        sanitize_zero(self.x * other.x + self.y * other.y + self.z * other.z)
    }

    pub fn length(self) -> f64 {
        let sq = self.dot(self);
        if sq <= DENORMAL_EPSILON * DENORMAL_EPSILON {
            0.0
        } else {
            sq.sqrt()
        }
    }

    pub fn unit_from_to(origin: Self, target: Self) -> Option<(Self, f64)> {
        let delta = target.sub(origin);
        let dist = delta.length();
        if dist <= DENORMAL_EPSILON {
            return None;
        }
        let inv = 1.0 / dist;
        Some((
            Self {
                x: sanitize_zero(delta.x * inv),
                y: sanitize_zero(delta.y * inv),
                z: sanitize_zero(delta.z * inv),
            },
            dist,
        ))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DopplerDelayLineConfig {
    pub sample_rate_hz: u32,
    pub speed_of_sound_mps: f64,
    pub max_mach_ratio: f64,
    pub min_delay_seconds: f64,
    pub max_delay_seconds: f64,
    pub max_delay_rate_seconds_per_sec: f64,
    pub max_pitch_shift_semitones: f64,
    pub doppler_scale: f64,
    pub smoothing_alpha: f64,
    pub interpolation: DelayInterpolationMode,
    pub max_sources: usize,
}

impl DopplerDelayLineConfig {
    pub fn default_for_sample_rate(sample_rate_hz: u32) -> Result<Self, DopplerSpecError> {
        let cfg = Self {
            sample_rate_hz,
            speed_of_sound_mps: DEFAULT_SPEED_OF_SOUND_MPS,
            max_mach_ratio: DEFAULT_MAX_MACH_RATIO,
            min_delay_seconds: DEFAULT_MIN_DELAY_SECONDS,
            max_delay_seconds: DEFAULT_MAX_DELAY_SECONDS,
            max_delay_rate_seconds_per_sec: DEFAULT_MAX_DELAY_RATE_SPS,
            max_pitch_shift_semitones: DEFAULT_MAX_PITCH_SHIFT_SEMITONES,
            doppler_scale: DEFAULT_DOPPLER_SCALE,
            smoothing_alpha: DEFAULT_SMOOTHING_ALPHA,
            interpolation: DelayInterpolationMode::Lagrange4,
            max_sources: DEFAULT_MAX_SOURCES,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), DopplerSpecError> {
        if self.sample_rate_hz == 0 {
            return Err(DopplerSpecError::InvalidSampleRate {
                value: self.sample_rate_hz,
            });
        }
        if !self.speed_of_sound_mps.is_finite() || self.speed_of_sound_mps <= 0.0 {
            return Err(DopplerSpecError::InvalidSpeedOfSound {
                value: self.speed_of_sound_mps,
            });
        }
        if !self.max_mach_ratio.is_finite()
            || self.max_mach_ratio <= 0.0
            || self.max_mach_ratio >= 1.0
        {
            return Err(DopplerSpecError::InvalidMaxMachRatio {
                value: self.max_mach_ratio,
            });
        }
        if !self.min_delay_seconds.is_finite() || !self.max_delay_seconds.is_finite() {
            return Err(DopplerSpecError::NonFiniteInput {
                field: "延迟线边界时间",
            });
        }
        if self.min_delay_seconds < 0.0 || self.min_delay_seconds >= self.max_delay_seconds {
            return Err(DopplerSpecError::InvalidDelayBounds {
                min_seconds: self.min_delay_seconds,
                max_seconds: self.max_delay_seconds,
            });
        }
        if !self.max_delay_rate_seconds_per_sec.is_finite()
            || self.max_delay_rate_seconds_per_sec <= 0.0
        {
            return Err(DopplerSpecError::InvalidSlewRate {
                value: self.max_delay_rate_seconds_per_sec,
            });
        }
        if !self.max_pitch_shift_semitones.is_finite() || self.max_pitch_shift_semitones <= 0.0 {
            return Err(DopplerSpecError::InvalidPitchShiftLimit {
                value: self.max_pitch_shift_semitones,
            });
        }
        if !self.doppler_scale.is_finite() || self.doppler_scale < 0.0 {
            return Err(DopplerSpecError::InvalidDopplerScale {
                value: self.doppler_scale,
            });
        }
        if !self.smoothing_alpha.is_finite()
            || self.smoothing_alpha < 0.0
            || self.smoothing_alpha > 1.0
        {
            return Err(DopplerSpecError::InvalidSmoothingAlpha {
                value: self.smoothing_alpha,
            });
        }
        if self.max_sources == 0 {
            return Err(DopplerSpecError::InvalidMaxSources {
                value: self.max_sources,
            });
        }
        Ok(())
    }

    pub fn max_safe_speed_mps(&self) -> f64 {
        sanitize_zero(self.speed_of_sound_mps * self.max_mach_ratio)
    }

    pub fn delay_line_capacity_samples(&self) -> usize {
        let base_samples = (self.max_delay_seconds * f64::from(self.sample_rate_hz)).ceil();
        let bounded = if base_samples.is_finite() && base_samples > 0.0 {
            base_samples as usize
        } else {
            1
        };
        bounded.saturating_add(self.interpolation.required_guard_samples())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ListenerMotion {
    pub position: Vec3f64,
    pub velocity: Vec3f64,
}

impl ListenerMotion {
    pub fn stationary_at_origin() -> Self {
        Self {
            position: Vec3f64::zero(),
            velocity: Vec3f64::zero(),
        }
    }

    pub fn validate(&self) -> Result<(), DopplerSpecError> {
        self.position.validate_finite("听音者位置")?;
        self.velocity.validate_finite("听音者速度")?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SourceMotion {
    pub source_id: u32,
    pub position: Vec3f64,
    pub velocity: Vec3f64,
    pub doppler_scale_override: Option<f64>,
}

impl SourceMotion {
    pub fn validate(&self) -> Result<(), DopplerSpecError> {
        if self.source_id == 0 {
            return Err(DopplerSpecError::InvalidSourceId { id: self.source_id });
        }
        self.position.validate_finite("声源位置")?;
        self.velocity.validate_finite("声源速度")?;
        if let Some(scale) = self.doppler_scale_override
            && (!scale.is_finite() || scale < 0.0)
        {
            return Err(DopplerSpecError::InvalidDopplerScale { value: scale });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DopplerDelayEvaluation {
    pub source_id: u32,
    pub distance_meters: f64,
    pub raw_radial_velocity_mps: f64,
    pub clamped_radial_velocity_mps: f64,
    pub raw_mach_number: f64,
    pub clamped_mach_number: f64,
    pub mach_clamp_state: MachClampState,
    pub raw_delay_seconds: f64,
    pub slew_limited_delay_seconds: f64,
    pub smoothed_delay_seconds: f64,
    pub delay_samples: f64,
    pub delay_bound_state: DelayBoundState,
    pub raw_pitch_ratio: f64,
    pub effective_pitch_ratio: f64,
    pub pitch_shift_semitones: f64,
    pub pitch_shift_cents: f64,
    pub pitch_limit_state: PitchLimitState,
    pub playback_rate_samples_per_sample: f64,
    pub is_subsonic_protected: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct SourceDelayState {
    smoothed_delay_seconds: f64,
    last_evaluation: Option<DopplerDelayEvaluation>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DopplerTrackerSummary {
    pub total_sources: usize,
    pub mach_clamped_count: usize,
    pub pitch_clamped_count: usize,
    pub delay_bound_clamped_count: usize,
    pub max_abs_mach_seen: f64,
    pub max_abs_semitones_seen: f64,
    pub fingerprint_fnv1a64: u64,
}

#[derive(Debug, Clone)]
pub struct DopplerDelayLineTracker {
    config: DopplerDelayLineConfig,
    sources: BTreeMap<u32, SourceDelayState>,
    clamped_source_ids: BTreeSet<u32>,
}

impl DopplerDelayLineTracker {
    pub fn new(config: DopplerDelayLineConfig) -> Result<Self, DopplerSpecError> {
        config.validate()?;
        Ok(Self {
            config,
            sources: BTreeMap::new(),
            clamped_source_ids: BTreeSet::new(),
        })
    }

    pub fn config(&self) -> &DopplerDelayLineConfig {
        &self.config
    }

    pub fn source_count(&self) -> usize {
        self.sources.len()
    }

    pub fn contains_source(&self, source_id: u32) -> bool {
        self.sources.contains_key(&source_id)
    }

    pub fn clamped_source_ids(&self) -> &BTreeSet<u32> {
        &self.clamped_source_ids
    }

    pub fn last_evaluation(&self, source_id: u32) -> Option<&DopplerDelayEvaluation> {
        self.sources
            .get(&source_id)
            .and_then(|s| s.last_evaluation.as_ref())
    }

    pub fn register_source(
        &mut self,
        source_id: u32,
        initial_position: Vec3f64,
        listener_position: Vec3f64,
    ) -> Result<(), DopplerSpecError> {
        if source_id == 0 {
            return Err(DopplerSpecError::InvalidSourceId { id: source_id });
        }
        initial_position.validate_finite("声源初始位置")?;
        listener_position.validate_finite("听音者初始位置")?;
        if self.sources.contains_key(&source_id) {
            return Err(DopplerSpecError::DuplicateSourceId { id: source_id });
        }
        if self.sources.len() >= self.config.max_sources {
            return Err(DopplerSpecError::SourceCapacityExceeded {
                current: self.sources.len(),
                max_allowed: self.config.max_sources,
            });
        }
        let distance = initial_position.sub(listener_position).length();
        let raw_delay = distance / self.config.speed_of_sound_mps;
        let (clamped_delay, _) = clamp_delay_seconds(
            raw_delay,
            self.config.min_delay_seconds,
            self.config.max_delay_seconds,
        );
        self.sources.insert(
            source_id,
            SourceDelayState {
                smoothed_delay_seconds: sanitize_zero(clamped_delay),
                last_evaluation: None,
            },
        );
        Ok(())
    }

    pub fn remove_source(&mut self, source_id: u32) -> Result<(), DopplerSpecError> {
        if self.sources.remove(&source_id).is_none() {
            return Err(DopplerSpecError::SourceNotFound { id: source_id });
        }
        self.clamped_source_ids.remove(&source_id);
        Ok(())
    }

    pub fn reset_source(
        &mut self,
        source_id: u32,
        current_position: Vec3f64,
        listener_position: Vec3f64,
    ) -> Result<(), DopplerSpecError> {
        current_position.validate_finite("声源复位位置")?;
        listener_position.validate_finite("听音者复位位置")?;
        let state = self
            .sources
            .get_mut(&source_id)
            .ok_or(DopplerSpecError::SourceNotFound { id: source_id })?;
        let distance = current_position.sub(listener_position).length();
        let (clamped_delay, _) = clamp_delay_seconds(
            distance / self.config.speed_of_sound_mps,
            self.config.min_delay_seconds,
            self.config.max_delay_seconds,
        );
        state.smoothed_delay_seconds = sanitize_zero(clamped_delay);
        state.last_evaluation = None;
        self.clamped_source_ids.remove(&source_id);
        Ok(())
    }

    pub fn evaluate_source(
        &mut self,
        listener: ListenerMotion,
        source: SourceMotion,
        dt_seconds: f64,
    ) -> Result<DopplerDelayEvaluation, DopplerSpecError> {
        listener.validate()?;
        source.validate()?;
        if !dt_seconds.is_finite() || dt_seconds <= 0.0 {
            return Err(DopplerSpecError::InvalidTimeStep { value: dt_seconds });
        }

        let prev_delay = self
            .sources
            .get(&source.source_id)
            .ok_or(DopplerSpecError::SourceNotFound {
                id: source.source_id,
            })?
            .smoothed_delay_seconds;

        let (distance_meters, raw_radial_velocity_mps) =
            match Vec3f64::unit_from_to(listener.position, source.position) {
                Some((unit_to_source, dist)) => {
                    let closing_vec = listener.velocity.sub(source.velocity);
                    let radial = closing_vec.dot(unit_to_source);
                    (dist, radial)
                }
                None => (0.0, 0.0),
            };

        let scale = source
            .doppler_scale_override
            .unwrap_or(self.config.doppler_scale);
        let raw_mach_number =
            sanitize_zero(raw_radial_velocity_mps / self.config.speed_of_sound_mps);
        let scaled_mach = sanitize_zero(raw_mach_number * scale);
        let (clamped_mach_number, mach_clamp_state) =
            clamp_mach_number(scaled_mach, self.config.max_mach_ratio);
        let clamped_radial_velocity_mps =
            sanitize_zero(clamped_mach_number * self.config.speed_of_sound_mps);

        let raw_delay_seconds = sanitize_zero(distance_meters / self.config.speed_of_sound_mps);
        let (bounded_target_delay, delay_bound_state) = clamp_delay_seconds(
            raw_delay_seconds,
            self.config.min_delay_seconds,
            self.config.max_delay_seconds,
        );

        let max_delta = self.config.max_delay_rate_seconds_per_sec * dt_seconds;
        let delta = bounded_target_delay - prev_delay;
        let limited_delta = delta.clamp(-max_delta, max_delta);
        let slew_limited_delay_seconds = sanitize_zero(prev_delay + limited_delta);

        let alpha = self.config.smoothing_alpha;
        let smoothed_unbounded = prev_delay + alpha * (slew_limited_delay_seconds - prev_delay);
        let (smoothed_delay_seconds, final_bound_state) = clamp_delay_seconds(
            smoothed_unbounded,
            self.config.min_delay_seconds,
            self.config.max_delay_seconds,
        );
        let effective_bound_state = if delay_bound_state.is_clamped() {
            delay_bound_state
        } else {
            final_bound_state
        };

        let delay_samples =
            sanitize_zero(smoothed_delay_seconds * f64::from(self.config.sample_rate_hz));

        let raw_pitch_ratio = sanitize_zero(1.0 / (1.0 - clamped_mach_number));
        let raw_semitones = sanitize_zero(12.0 * raw_pitch_ratio.log2());
        let (pitch_shift_semitones, pitch_limit_state) =
            clamp_semitones(raw_semitones, self.config.max_pitch_shift_semitones);
        let pitch_shift_cents = sanitize_zero(pitch_shift_semitones * 100.0);
        let effective_pitch_ratio = sanitize_zero(2.0_f64.powf(pitch_shift_semitones / 12.0));

        let actual_delay_rate = (smoothed_delay_seconds - prev_delay) / dt_seconds;
        let playback_rate_samples_per_sample = sanitize_zero((1.0 - actual_delay_rate).clamp(
            1.0 - self.config.max_mach_ratio,
            1.0 + self.config.max_mach_ratio,
        ));

        let is_subsonic_protected = mach_clamp_state.is_clamped()
            || clamped_mach_number.abs() <= self.config.max_mach_ratio;

        let eval = DopplerDelayEvaluation {
            source_id: source.source_id,
            distance_meters: sanitize_zero(distance_meters),
            raw_radial_velocity_mps,
            clamped_radial_velocity_mps,
            raw_mach_number,
            clamped_mach_number,
            mach_clamp_state,
            raw_delay_seconds,
            slew_limited_delay_seconds,
            smoothed_delay_seconds: sanitize_zero(smoothed_delay_seconds),
            delay_samples,
            delay_bound_state: effective_bound_state,
            raw_pitch_ratio,
            effective_pitch_ratio,
            pitch_shift_semitones,
            pitch_shift_cents,
            pitch_limit_state,
            playback_rate_samples_per_sample,
            is_subsonic_protected,
        };

        if let Some(state) = self.sources.get_mut(&source.source_id) {
            state.smoothed_delay_seconds = eval.smoothed_delay_seconds;
            state.last_evaluation = Some(eval);
        }

        if eval.mach_clamp_state.is_clamped()
            || eval.pitch_limit_state.is_clamped()
            || eval.delay_bound_state.is_clamped()
        {
            self.clamped_source_ids.insert(source.source_id);
        } else {
            self.clamped_source_ids.remove(&source.source_id);
        }

        Ok(eval)
    }

    pub fn evaluate_block(
        &mut self,
        listener: ListenerMotion,
        sources: &[SourceMotion],
        frames: usize,
    ) -> Result<BTreeMap<u32, DopplerDelayEvaluation>, DopplerSpecError> {
        if frames == 0 {
            return Err(DopplerSpecError::InvalidFrameCount { frames });
        }
        let dt_seconds = (frames as f64) / f64::from(self.config.sample_rate_hz);
        let mut results = BTreeMap::new();
        for source in sources {
            let eval = self.evaluate_source(listener, *source, dt_seconds)?;
            results.insert(source.source_id, eval);
        }
        Ok(results)
    }

    pub fn deterministic_fingerprint(&self) -> u64 {
        let mut hash = FNV1A_OFFSET_BASIS;
        for (source_id, state) in &self.sources {
            hash = fnv1a_update_u32(hash, *source_id);
            hash = fnv1a_update_f64(hash, state.smoothed_delay_seconds);
            if let Some(eval) = &state.last_evaluation {
                hash = fnv1a_update_f64(hash, eval.clamped_mach_number);
                hash = fnv1a_update_f64(hash, eval.pitch_shift_semitones);
                hash = fnv1a_update_f64(hash, eval.playback_rate_samples_per_sample);
                hash = fnv1a_update_u8(hash, eval.mach_clamp_state as u8);
                hash = fnv1a_update_u8(hash, eval.pitch_limit_state as u8);
                hash = fnv1a_update_u8(hash, eval.delay_bound_state as u8);
            } else {
                hash = fnv1a_update_u8(hash, 0xff);
            }
        }
        hash
    }

    pub fn summary_report(&self) -> DopplerTrackerSummary {
        let mut mach_clamped_count = 0usize;
        let mut pitch_clamped_count = 0usize;
        let mut delay_bound_clamped_count = 0usize;
        let mut max_abs_mach_seen = 0.0_f64;
        let mut max_abs_semitones_seen = 0.0_f64;

        for state in self.sources.values() {
            if let Some(eval) = &state.last_evaluation {
                if eval.mach_clamp_state.is_clamped() {
                    mach_clamped_count = mach_clamped_count.saturating_add(1);
                }
                if eval.pitch_limit_state.is_clamped() {
                    pitch_clamped_count = pitch_clamped_count.saturating_add(1);
                }
                if eval.delay_bound_state.is_clamped() {
                    delay_bound_clamped_count = delay_bound_clamped_count.saturating_add(1);
                }
                if eval.clamped_mach_number.abs() > max_abs_mach_seen {
                    max_abs_mach_seen = eval.clamped_mach_number.abs();
                }
                if eval.pitch_shift_semitones.abs() > max_abs_semitones_seen {
                    max_abs_semitones_seen = eval.pitch_shift_semitones.abs();
                }
            }
        }

        DopplerTrackerSummary {
            total_sources: self.sources.len(),
            mach_clamped_count,
            pitch_clamped_count,
            delay_bound_clamped_count,
            max_abs_mach_seen: sanitize_zero(max_abs_mach_seen),
            max_abs_semitones_seen: sanitize_zero(max_abs_semitones_seen),
            fingerprint_fnv1a64: self.deterministic_fingerprint(),
        }
    }
}

fn sanitize_zero(value: f64) -> f64 {
    if value == 0.0 || value.abs() < DENORMAL_EPSILON {
        0.0
    } else {
        value
    }
}

fn clamp_mach_number(mach: f64, max_mach_ratio: f64) -> (f64, MachClampState) {
    if mach.abs() <= DENORMAL_EPSILON {
        (0.0, MachClampState::Stationary)
    } else if mach > max_mach_ratio {
        (max_mach_ratio, MachClampState::ClampedApproaching)
    } else if mach < -max_mach_ratio {
        (-max_mach_ratio, MachClampState::ClampedReceding)
    } else {
        (mach, MachClampState::SubsonicNominal)
    }
}

fn clamp_delay_seconds(delay: f64, min_delay: f64, max_delay: f64) -> (f64, DelayBoundState) {
    if delay < min_delay {
        (min_delay, DelayBoundState::ClampedMin)
    } else if delay > max_delay {
        (max_delay, DelayBoundState::ClampedMax)
    } else {
        (delay, DelayBoundState::WithinBounds)
    }
}

fn clamp_semitones(semitones: f64, max_abs_semitones: f64) -> (f64, PitchLimitState) {
    if semitones > max_abs_semitones {
        (max_abs_semitones, PitchLimitState::ClampedUpper)
    } else if semitones < -max_abs_semitones {
        (-max_abs_semitones, PitchLimitState::ClampedLower)
    } else {
        (sanitize_zero(semitones), PitchLimitState::WithinRange)
    }
}

fn fnv1a_update_u8(hash: u64, byte: u8) -> u64 {
    (hash ^ u64::from(byte)).wrapping_mul(FNV1A_PRIME)
}

fn fnv1a_update_u32(mut hash: u64, value: u32) -> u64 {
    for byte in value.to_le_bytes() {
        hash = fnv1a_update_u8(hash, byte);
    }
    hash
}

fn fnv1a_update_f64(mut hash: u64, value: f64) -> u64 {
    let normalized = sanitize_zero(value);
    for byte in normalized.to_bits().to_le_bytes() {
        hash = fnv1a_update_u8(hash, byte);
    }
    hash
}

#[cfg(test)]
mod tests;
