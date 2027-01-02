use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const DEFAULT_SPEED_OF_SOUND_MPS: f64 = 343.0;
const DEFAULT_DOPPLER_FACTOR: f64 = 1.0;
const DEFAULT_MIN_PITCH_RATIO: f64 = 0.5;
const DEFAULT_MAX_PITCH_RATIO: f64 = 2.0;
const DEFAULT_MAX_RELATIVE_SPEED_MPS: f64 = 300.0;
const DEFAULT_ATTACK_SMOOTH_MS: f64 = 12.0;
const DEFAULT_RELEASE_SMOOTH_MS: f64 = 28.0;
const DEFAULT_MAX_RATIO_SLEW_PER_SEC: f64 = 8.0;
const DEFAULT_MIN_DISTANCE_M: f64 = 0.05;
const DEFAULT_DENOMINATOR_FLOOR_MPS: f64 = 1e-3;
const DEFAULT_MAX_SOURCES: usize = 128;
const MOTION_EPSILON_MPS: f64 = 1e-4;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01b3;

fn normalize_signed_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn require_finite(value: f64, field: &'static str) -> Result<f64, DopplerSpecError> {
    if value.is_finite() {
        Ok(normalize_signed_zero(value))
    } else {
        Err(DopplerSpecError::NonFiniteValue { field })
    }
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

fn fnv1a_update_f64(hash: u64, value: f64) -> u64 {
    fnv1a_update(hash, &normalize_signed_zero(value).to_bits().to_le_bytes())
}

#[derive(Debug, Clone, PartialEq)]
pub enum DopplerSpecError {
    NonFiniteValue { field: &'static str },
    InvalidSpeedOfSound { speed_mps: f64 },
    InvalidDopplerFactor { factor: f64 },
    InvalidPitchRatioBounds { min_ratio: f64, max_ratio: f64 },
    InvalidMaxSpeed { max_speed_mps: f64 },
    InvalidSmoothingTime { field: &'static str, time_ms: f64 },
    InvalidSlewRate { max_ratio_per_sec: f64 },
    InvalidMinDistance { min_distance_m: f64 },
    InvalidDenominatorFloor { floor_mps: f64 },
    InvalidMaxSources { max_sources: usize },
    InvalidDtSeconds { dt_sec: f64 },
    InvalidSampleRate { sample_rate_hz: f64 },
    InvalidSourceId,
    DuplicateSourceId,
    SourceNotFound,
    CapacityExceeded { max_sources: usize },
}

impl DopplerSpecError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::NonFiniteValue { .. } => "参数包含非法数值（NaN 或无穷大）",
            Self::InvalidSpeedOfSound { .. } => "声速必须为有限正数",
            Self::InvalidDopplerFactor { .. } => "多普勒缩放系数必须为有限非负数",
            Self::InvalidPitchRatioBounds { .. } => {
                "音高偏移比钳位区间非法：最小值必须大于零且不大于最大值"
            }
            Self::InvalidMaxSpeed { .. } => "最大相对速度限制必须为有限正数",
            Self::InvalidSmoothingTime { .. } => "平滑阻尼时间常数必须为有限非负数",
            Self::InvalidSlewRate { .. } => "音高偏移比变化率上限必须为有限正数",
            Self::InvalidMinDistance { .. } => "最小有效距离必须为有限非负数",
            Self::InvalidDenominatorFloor { .. } => "分母保护下限必须为有限正数",
            Self::InvalidMaxSources { .. } => "最大声源数量上限必须大于零",
            Self::InvalidDtSeconds { .. } => "时间步长必须为有限非负数",
            Self::InvalidSampleRate { .. } => "采样率必须为有限正数",
            Self::InvalidSourceId => "声源标识不能为空且不能仅包含空白字符",
            Self::DuplicateSourceId => "声源标识已存在，禁止重复注册",
            Self::SourceNotFound => "未找到指定的空间声源",
            Self::CapacityExceeded { .. } => "空间声源数量已超出配置上限",
        }
    }
}

impl fmt::Display for DopplerSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message_zh())
    }
}

impl std::error::Error for DopplerSpecError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3 {
    pub fn new(x: f64, y: f64, z: f64) -> Self {
        Self {
            x: normalize_signed_zero(x),
            y: normalize_signed_zero(y),
            z: normalize_signed_zero(z),
        }
    }

    pub fn zero() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        }
    }

    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }

    pub fn add(self, other: Self) -> Self {
        Self::new(self.x + other.x, self.y + other.y, self.z + other.z)
    }

    pub fn sub(self, other: Self) -> Self {
        Self::new(self.x - other.x, self.y - other.y, self.z - other.z)
    }

    pub fn scale(self, factor: f64) -> Self {
        Self::new(self.x * factor, self.y * factor, self.z * factor)
    }

    pub fn dot(self, other: Self) -> f64 {
        normalize_signed_zero(self.x * other.x + self.y * other.y + self.z * other.z)
    }

    pub fn length_sq(self) -> f64 {
        self.dot(self)
    }

    pub fn length(self) -> f64 {
        self.length_sq().sqrt()
    }

    pub fn normalized_or_zero(self) -> Self {
        let len = self.length();
        if len > 0.0 && len.is_finite() {
            self.scale(1.0 / len)
        } else {
            Self::zero()
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DopplerFormulaMode {
    ClassicalExact,
    RelativeLinearized,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SmoothingCurve {
    FirstOrderExp,
    CriticallyDamped,
    LinearSlewLimited,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DopplerMotionState {
    Approaching,
    Receding,
    Stationary,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DopplerConfig {
    pub speed_of_sound_mps: f64,
    pub doppler_factor: f64,
    pub min_pitch_ratio: f64,
    pub max_pitch_ratio: f64,
    pub max_relative_speed_mps: f64,
    pub attack_smooth_ms: f64,
    pub release_smooth_ms: f64,
    pub max_ratio_slew_per_sec: f64,
    pub min_distance_m: f64,
    pub denominator_floor_mps: f64,
    pub max_sources: usize,
}

impl Default for DopplerConfig {
    fn default() -> Self {
        Self {
            speed_of_sound_mps: DEFAULT_SPEED_OF_SOUND_MPS,
            doppler_factor: DEFAULT_DOPPLER_FACTOR,
            min_pitch_ratio: DEFAULT_MIN_PITCH_RATIO,
            max_pitch_ratio: DEFAULT_MAX_PITCH_RATIO,
            max_relative_speed_mps: DEFAULT_MAX_RELATIVE_SPEED_MPS,
            attack_smooth_ms: DEFAULT_ATTACK_SMOOTH_MS,
            release_smooth_ms: DEFAULT_RELEASE_SMOOTH_MS,
            max_ratio_slew_per_sec: DEFAULT_MAX_RATIO_SLEW_PER_SEC,
            min_distance_m: DEFAULT_MIN_DISTANCE_M,
            denominator_floor_mps: DEFAULT_DENOMINATOR_FLOOR_MPS,
            max_sources: DEFAULT_MAX_SOURCES,
        }
    }
}

impl DopplerConfig {
    pub fn validate(&self) -> Result<(), DopplerSpecError> {
        let speed = require_finite(self.speed_of_sound_mps, "speed_of_sound_mps")?;
        if speed <= 0.0 {
            return Err(DopplerSpecError::InvalidSpeedOfSound { speed_mps: speed });
        }

        let factor = require_finite(self.doppler_factor, "doppler_factor")?;
        if factor < 0.0 {
            return Err(DopplerSpecError::InvalidDopplerFactor { factor });
        }

        let min_ratio = require_finite(self.min_pitch_ratio, "min_pitch_ratio")?;
        let max_ratio = require_finite(self.max_pitch_ratio, "max_pitch_ratio")?;
        if min_ratio <= 0.0 || min_ratio > max_ratio {
            return Err(DopplerSpecError::InvalidPitchRatioBounds {
                min_ratio,
                max_ratio,
            });
        }

        let max_speed = require_finite(self.max_relative_speed_mps, "max_relative_speed_mps")?;
        if max_speed <= 0.0 {
            return Err(DopplerSpecError::InvalidMaxSpeed {
                max_speed_mps: max_speed,
            });
        }

        let attack_ms = require_finite(self.attack_smooth_ms, "attack_smooth_ms")?;
        if attack_ms < 0.0 {
            return Err(DopplerSpecError::InvalidSmoothingTime {
                field: "attack_smooth_ms",
                time_ms: attack_ms,
            });
        }

        let release_ms = require_finite(self.release_smooth_ms, "release_smooth_ms")?;
        if release_ms < 0.0 {
            return Err(DopplerSpecError::InvalidSmoothingTime {
                field: "release_smooth_ms",
                time_ms: release_ms,
            });
        }

        let slew = require_finite(self.max_ratio_slew_per_sec, "max_ratio_slew_per_sec")?;
        if slew <= 0.0 {
            return Err(DopplerSpecError::InvalidSlewRate {
                max_ratio_per_sec: slew,
            });
        }

        let min_dist = require_finite(self.min_distance_m, "min_distance_m")?;
        if min_dist < 0.0 {
            return Err(DopplerSpecError::InvalidMinDistance {
                min_distance_m: min_dist,
            });
        }

        let floor_mps = require_finite(self.denominator_floor_mps, "denominator_floor_mps")?;
        if floor_mps <= 0.0 {
            return Err(DopplerSpecError::InvalidDenominatorFloor { floor_mps });
        }

        if self.max_sources == 0 {
            return Err(DopplerSpecError::InvalidMaxSources {
                max_sources: self.max_sources,
            });
        }

        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VelocityInput {
    pub source_position_m: Vec3,
    pub listener_position_m: Vec3,
    pub source_velocity_mps: Vec3,
    pub listener_velocity_mps: Vec3,
}

impl VelocityInput {
    pub fn validate(&self) -> Result<(), DopplerSpecError> {
        if !self.source_position_m.is_finite() {
            return Err(DopplerSpecError::NonFiniteValue {
                field: "source_position_m",
            });
        }
        if !self.listener_position_m.is_finite() {
            return Err(DopplerSpecError::NonFiniteValue {
                field: "listener_position_m",
            });
        }
        if !self.source_velocity_mps.is_finite() {
            return Err(DopplerSpecError::NonFiniteValue {
                field: "source_velocity_mps",
            });
        }
        if !self.listener_velocity_mps.is_finite() {
            return Err(DopplerSpecError::NonFiniteValue {
                field: "listener_velocity_mps",
            });
        }
        Ok(())
    }
}

pub fn derive_velocity_mps(
    previous_position_m: Vec3,
    current_position_m: Vec3,
    dt_sec: f64,
) -> Result<Vec3, DopplerSpecError> {
    if !previous_position_m.is_finite() {
        return Err(DopplerSpecError::NonFiniteValue {
            field: "previous_position_m",
        });
    }
    if !current_position_m.is_finite() {
        return Err(DopplerSpecError::NonFiniteValue {
            field: "current_position_m",
        });
    }
    let dt = require_finite(dt_sec, "dt_sec")?;
    if dt < 0.0 {
        return Err(DopplerSpecError::InvalidDtSeconds { dt_sec: dt });
    }
    if dt == 0.0 {
        return Ok(Vec3::zero());
    }
    Ok(current_position_m.sub(previous_position_m).scale(1.0 / dt))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DopplerInstantResult {
    pub distance_m: f64,
    pub line_of_sight_unit: Vec3,
    pub source_radial_mps: f64,
    pub listener_radial_mps: f64,
    pub relative_closing_mps: f64,
    pub raw_pitch_ratio: f64,
    pub clamped_pitch_ratio: f64,
    pub semitone_shift: f64,
    pub cents_shift: f64,
    pub delay_rate_samples_per_sample: f64,
    pub clamped_by_ratio_bounds: bool,
    pub clamped_by_mach_guard: bool,
    pub motion_state: DopplerMotionState,
}

fn clamp_radial_speed(speed_mps: f64, limit_mps: f64, clamped_flag: &mut bool) -> f64 {
    if speed_mps > limit_mps {
        *clamped_flag = true;
        limit_mps
    } else if speed_mps < -limit_mps {
        *clamped_flag = true;
        -limit_mps
    } else {
        speed_mps
    }
}

pub fn compute_instant_doppler(
    input: &VelocityInput,
    config: &DopplerConfig,
    mode: DopplerFormulaMode,
) -> Result<DopplerInstantResult, DopplerSpecError> {
    config.validate()?;
    input.validate()?;

    let to_listener = input.listener_position_m.sub(input.source_position_m);
    let distance_m = to_listener.length();
    if distance_m <= config.min_distance_m {
        return Ok(DopplerInstantResult {
            distance_m: normalize_signed_zero(distance_m),
            line_of_sight_unit: Vec3::zero(),
            source_radial_mps: 0.0,
            listener_radial_mps: 0.0,
            relative_closing_mps: 0.0,
            raw_pitch_ratio: 1.0,
            clamped_pitch_ratio: 1.0,
            semitone_shift: 0.0,
            cents_shift: 0.0,
            delay_rate_samples_per_sample: 0.0,
            clamped_by_ratio_bounds: false,
            clamped_by_mach_guard: false,
            motion_state: DopplerMotionState::Stationary,
        });
    }

    let line_of_sight_unit = to_listener.scale(1.0 / distance_m);
    let source_radial_raw = input.source_velocity_mps.dot(line_of_sight_unit);
    let listener_radial_raw = -input.listener_velocity_mps.dot(line_of_sight_unit);

    let mut clamped_by_mach_guard = false;
    let mach_limit = config
        .max_relative_speed_mps
        .min((config.speed_of_sound_mps - config.denominator_floor_mps).max(0.0));

    let source_radial_scaled = source_radial_raw * config.doppler_factor;
    let listener_radial_scaled = listener_radial_raw * config.doppler_factor;

    let source_radial_mps =
        clamp_radial_speed(source_radial_scaled, mach_limit, &mut clamped_by_mach_guard);
    let listener_radial_mps = clamp_radial_speed(
        listener_radial_scaled,
        mach_limit,
        &mut clamped_by_mach_guard,
    );

    let relative_closing_mps = normalize_signed_zero(source_radial_mps + listener_radial_mps);
    let c = config.speed_of_sound_mps;

    let raw_pitch_ratio = match mode {
        DopplerFormulaMode::ClassicalExact => {
            let numerator = (c + listener_radial_mps).max(config.denominator_floor_mps);
            let denominator = (c - source_radial_mps).max(config.denominator_floor_mps);
            if c - source_radial_mps < config.denominator_floor_mps {
                clamped_by_mach_guard = true;
            }
            numerator / denominator
        }
        DopplerFormulaMode::RelativeLinearized => {
            let closing_clamped =
                clamp_radial_speed(relative_closing_mps, mach_limit, &mut clamped_by_mach_guard);
            1.0 + closing_clamped / c
        }
    };

    let raw_pitch_ratio = if raw_pitch_ratio.is_finite() && raw_pitch_ratio > 0.0 {
        raw_pitch_ratio
    } else {
        clamped_by_mach_guard = true;
        config.min_pitch_ratio
    };

    let clamped_pitch_ratio = raw_pitch_ratio.clamp(config.min_pitch_ratio, config.max_pitch_ratio);
    let clamped_by_ratio_bounds = (clamped_pitch_ratio - raw_pitch_ratio).abs() > 1e-12;
    let semitone_shift = normalize_signed_zero(12.0 * clamped_pitch_ratio.log2());
    let cents_shift = normalize_signed_zero(1200.0 * clamped_pitch_ratio.log2());
    let delay_rate_samples_per_sample = normalize_signed_zero(1.0 - clamped_pitch_ratio);

    let motion_state = if relative_closing_mps > MOTION_EPSILON_MPS {
        DopplerMotionState::Approaching
    } else if relative_closing_mps < -MOTION_EPSILON_MPS {
        DopplerMotionState::Receding
    } else {
        DopplerMotionState::Stationary
    };

    Ok(DopplerInstantResult {
        distance_m: normalize_signed_zero(distance_m),
        line_of_sight_unit,
        source_radial_mps: normalize_signed_zero(source_radial_mps),
        listener_radial_mps: normalize_signed_zero(listener_radial_mps),
        relative_closing_mps,
        raw_pitch_ratio: normalize_signed_zero(raw_pitch_ratio),
        clamped_pitch_ratio: normalize_signed_zero(clamped_pitch_ratio),
        semitone_shift,
        cents_shift,
        delay_rate_samples_per_sample,
        clamped_by_ratio_bounds,
        clamped_by_mach_guard,
        motion_state,
    })
}

pub fn dt_from_block_frames(
    block_frames: usize,
    sample_rate_hz: f64,
) -> Result<f64, DopplerSpecError> {
    let sr = require_finite(sample_rate_hz, "sample_rate_hz")?;
    if sr <= 0.0 {
        return Err(DopplerSpecError::InvalidSampleRate { sample_rate_hz: sr });
    }
    Ok(normalize_signed_zero((block_frames as f64) / sr))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DopplerSmoother {
    current_ratio: f64,
    velocity_per_sec: f64,
    last_target_ratio: f64,
    step_count: u64,
}

impl Default for DopplerSmoother {
    fn default() -> Self {
        Self::new(1.0)
    }
}

impl DopplerSmoother {
    pub fn new(initial_ratio: f64) -> Self {
        let ratio = if initial_ratio.is_finite() && initial_ratio > 0.0 {
            normalize_signed_zero(initial_ratio)
        } else {
            1.0
        };
        Self {
            current_ratio: ratio,
            velocity_per_sec: 0.0,
            last_target_ratio: ratio,
            step_count: 0,
        }
    }

    pub fn current_ratio(&self) -> f64 {
        self.current_ratio
    }

    pub fn velocity_per_sec(&self) -> f64 {
        self.velocity_per_sec
    }

    pub fn last_target_ratio(&self) -> f64 {
        self.last_target_ratio
    }

    pub fn step_count(&self) -> u64 {
        self.step_count
    }

    pub fn reset(&mut self, initial_ratio: f64) {
        let ratio = if initial_ratio.is_finite() && initial_ratio > 0.0 {
            normalize_signed_zero(initial_ratio)
        } else {
            1.0
        };
        self.current_ratio = ratio;
        self.velocity_per_sec = 0.0;
        self.last_target_ratio = ratio;
        self.step_count = 0;
    }

    pub fn step(
        &mut self,
        target_ratio: f64,
        dt_sec: f64,
        config: &DopplerConfig,
        curve: SmoothingCurve,
    ) -> Result<f64, DopplerSpecError> {
        config.validate()?;
        let target_raw = require_finite(target_ratio, "target_ratio")?;
        let dt = require_finite(dt_sec, "dt_sec")?;
        if dt < 0.0 {
            return Err(DopplerSpecError::InvalidDtSeconds { dt_sec: dt });
        }

        let target = target_raw.clamp(config.min_pitch_ratio, config.max_pitch_ratio);
        self.last_target_ratio = target;

        if dt == 0.0 {
            return Ok(self.current_ratio);
        }

        let time_ms = if target >= self.current_ratio {
            config.attack_smooth_ms
        } else {
            config.release_smooth_ms
        };

        let proposed = if time_ms <= 0.0 {
            self.velocity_per_sec = 0.0;
            target
        } else {
            let tau_sec = time_ms * 0.001;
            match curve {
                SmoothingCurve::FirstOrderExp => {
                    let alpha = 1.0 - (-dt / tau_sec).exp();
                    let next = self.current_ratio + (target - self.current_ratio) * alpha;
                    self.velocity_per_sec = (next - self.current_ratio) / dt;
                    next
                }
                SmoothingCurve::CriticallyDamped => {
                    let omega = 2.0 / tau_sec;
                    let x = omega * dt;
                    let exp_term = 1.0 / (1.0 + x + 0.48 * x * x + 0.235 * x * x * x);
                    let delta = self.current_ratio - target;
                    let temp = (self.velocity_per_sec + omega * delta) * dt;
                    self.velocity_per_sec = (self.velocity_per_sec - omega * temp) * exp_term;
                    target + (delta + temp) * exp_term
                }
                SmoothingCurve::LinearSlewLimited => {
                    let next = target;
                    self.velocity_per_sec = (next - self.current_ratio) / dt;
                    next
                }
            }
        };

        let max_delta = config.max_ratio_slew_per_sec * dt;
        let raw_delta = proposed - self.current_ratio;
        let bounded_delta = raw_delta.clamp(-max_delta, max_delta);
        let next_ratio = (self.current_ratio + bounded_delta)
            .clamp(config.min_pitch_ratio, config.max_pitch_ratio);

        if (next_ratio - proposed).abs() > 1e-12 {
            self.velocity_per_sec = (next_ratio - self.current_ratio) / dt;
        }

        self.current_ratio = normalize_signed_zero(next_ratio);
        self.velocity_per_sec = normalize_signed_zero(self.velocity_per_sec);
        self.step_count = self.step_count.saturating_add(1);
        Ok(self.current_ratio)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DopplerSourceSnapshot {
    pub source_id: String,
    pub smoothed_pitch_ratio: f64,
    pub smoothed_semitone_shift: f64,
    pub last_instant: DopplerInstantResult,
    pub step_count: u64,
}

#[derive(Debug, Clone, PartialEq)]
struct DopplerSourceEntry {
    kinematics: VelocityInput,
    smoother: DopplerSmoother,
    last_instant: DopplerInstantResult,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DopplerAuditSummary {
    pub total_sources: usize,
    pub approaching_count: usize,
    pub receding_count: usize,
    pub stationary_count: usize,
    pub ratio_clamped_count: usize,
    pub mach_guarded_count: usize,
}

impl DopplerAuditSummary {
    pub fn summary_zh(&self) -> String {
        format!(
            "声源总数：{}（接近：{}，远离：{}，静止：{}，音高钳位：{}，马赫保护：{}）",
            self.total_sources,
            self.approaching_count,
            self.receding_count,
            self.stationary_count,
            self.ratio_clamped_count,
            self.mach_guarded_count
        )
    }
}

#[derive(Debug, Clone)]
pub struct DopplerSourceRegistry {
    config: DopplerConfig,
    formula_mode: DopplerFormulaMode,
    smoothing_curve: SmoothingCurve,
    sources: BTreeMap<String, DopplerSourceEntry>,
    clamped_ids: BTreeSet<String>,
}

impl DopplerSourceRegistry {
    pub fn new(
        config: DopplerConfig,
        formula_mode: DopplerFormulaMode,
        smoothing_curve: SmoothingCurve,
    ) -> Result<Self, DopplerSpecError> {
        config.validate()?;
        Ok(Self {
            config,
            formula_mode,
            smoothing_curve,
            sources: BTreeMap::new(),
            clamped_ids: BTreeSet::new(),
        })
    }

    pub fn config(&self) -> &DopplerConfig {
        &self.config
    }

    pub fn source_count(&self) -> usize {
        self.sources.len()
    }

    pub fn clamped_source_ids(&self) -> &BTreeSet<String> {
        &self.clamped_ids
    }

    pub fn register_source(
        &mut self,
        source_id: &str,
        kinematics: VelocityInput,
    ) -> Result<DopplerSourceSnapshot, DopplerSpecError> {
        if source_id.trim().is_empty() {
            return Err(DopplerSpecError::InvalidSourceId);
        }
        if self.sources.contains_key(source_id) {
            return Err(DopplerSpecError::DuplicateSourceId);
        }
        if self.sources.len() >= self.config.max_sources {
            return Err(DopplerSpecError::CapacityExceeded {
                max_sources: self.config.max_sources,
            });
        }

        let instant = compute_instant_doppler(&kinematics, &self.config, self.formula_mode)?;
        if instant.clamped_by_ratio_bounds || instant.clamped_by_mach_guard {
            self.clamped_ids.insert(source_id.to_owned());
        }

        let entry = DopplerSourceEntry {
            kinematics,
            smoother: DopplerSmoother::new(instant.clamped_pitch_ratio),
            last_instant: instant,
        };
        let snapshot = build_snapshot(source_id, &entry);
        self.sources.insert(source_id.to_owned(), entry);
        Ok(snapshot)
    }

    pub fn remove_source(&mut self, source_id: &str) -> Result<(), DopplerSpecError> {
        if self.sources.remove(source_id).is_none() {
            return Err(DopplerSpecError::SourceNotFound);
        }
        self.clamped_ids.remove(source_id);
        Ok(())
    }

    pub fn update_source_kinematics(
        &mut self,
        source_id: &str,
        kinematics: VelocityInput,
    ) -> Result<DopplerInstantResult, DopplerSpecError> {
        let entry = self
            .sources
            .get_mut(source_id)
            .ok_or(DopplerSpecError::SourceNotFound)?;
        let instant = compute_instant_doppler(&kinematics, &self.config, self.formula_mode)?;
        entry.kinematics = kinematics;
        entry.last_instant = instant;
        if instant.clamped_by_ratio_bounds || instant.clamped_by_mach_guard {
            self.clamped_ids.insert(source_id.to_owned());
        } else {
            self.clamped_ids.remove(source_id);
        }
        Ok(instant)
    }

    pub fn step_all(
        &mut self,
        dt_sec: f64,
    ) -> Result<Vec<DopplerSourceSnapshot>, DopplerSpecError> {
        let dt = require_finite(dt_sec, "dt_sec")?;
        if dt < 0.0 {
            return Err(DopplerSpecError::InvalidDtSeconds { dt_sec: dt });
        }

        let mut snapshots = Vec::with_capacity(self.sources.len());
        self.clamped_ids.clear();

        for (id, entry) in &mut self.sources {
            let instant =
                compute_instant_doppler(&entry.kinematics, &self.config, self.formula_mode)?;
            entry.last_instant = instant;
            entry.smoother.step(
                instant.clamped_pitch_ratio,
                dt,
                &self.config,
                self.smoothing_curve,
            )?;
            if instant.clamped_by_ratio_bounds || instant.clamped_by_mach_guard {
                self.clamped_ids.insert(id.clone());
            }
            snapshots.push(build_snapshot(id, entry));
        }

        Ok(snapshots)
    }

    pub fn snapshot_report(&self) -> Vec<DopplerSourceSnapshot> {
        self.sources
            .iter()
            .map(|(id, entry)| build_snapshot(id, entry))
            .collect()
    }

    pub fn audit_summary(&self) -> DopplerAuditSummary {
        let mut approaching_count = 0usize;
        let mut receding_count = 0usize;
        let mut stationary_count = 0usize;
        let mut ratio_clamped_count = 0usize;
        let mut mach_guarded_count = 0usize;

        for entry in self.sources.values() {
            match entry.last_instant.motion_state {
                DopplerMotionState::Approaching => approaching_count += 1,
                DopplerMotionState::Receding => receding_count += 1,
                DopplerMotionState::Stationary => stationary_count += 1,
            }
            if entry.last_instant.clamped_by_ratio_bounds {
                ratio_clamped_count += 1;
            }
            if entry.last_instant.clamped_by_mach_guard {
                mach_guarded_count += 1;
            }
        }

        DopplerAuditSummary {
            total_sources: self.sources.len(),
            approaching_count,
            receding_count,
            stationary_count,
            ratio_clamped_count,
            mach_guarded_count,
        }
    }

    pub fn compute_state_fingerprint(&self) -> u64 {
        let mut hash = FNV1A_OFFSET_BASIS;
        hash = fnv1a_update_f64(hash, self.config.speed_of_sound_mps);
        hash = fnv1a_update_f64(hash, self.config.doppler_factor);
        hash = fnv1a_update_f64(hash, self.config.min_pitch_ratio);
        hash = fnv1a_update_f64(hash, self.config.max_pitch_ratio);
        for (id, entry) in &self.sources {
            hash = fnv1a_update(hash, id.as_bytes());
            hash = fnv1a_update_f64(hash, entry.smoother.current_ratio());
            hash = fnv1a_update_f64(hash, entry.last_instant.clamped_pitch_ratio);
            hash = fnv1a_update_f64(hash, entry.last_instant.distance_m);
            hash = fnv1a_update(hash, &entry.smoother.step_count().to_le_bytes());
        }
        hash
    }
}

fn build_snapshot(source_id: &str, entry: &DopplerSourceEntry) -> DopplerSourceSnapshot {
    let smoothed_pitch_ratio = entry.smoother.current_ratio();
    let smoothed_semitone_shift = normalize_signed_zero(12.0 * smoothed_pitch_ratio.log2());
    DopplerSourceSnapshot {
        source_id: source_id.to_owned(),
        smoothed_pitch_ratio,
        smoothed_semitone_shift,
        last_instant: entry.last_instant,
        step_count: entry.smoother.step_count(),
    }
}

#[cfg(test)]
mod tests;
