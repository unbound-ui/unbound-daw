use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum FadeDirection {
    FadeIn,
    FadeOut,
    CrossfadeIn,
    CrossfadeOut,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum FadePreset {
    Linear,
    EqualPower,
    Logarithmic,
    Exponential,
    SCurve,
    SlowStart,
    FastStart,
    Custom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum InterpolationMode {
    Nearest,
    Linear,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum EvictionPolicy {
    Lru,
    Lfu,
    DeterministicKey,
}

#[derive(Clone, Debug, PartialEq)]
pub enum FadeCacheError {
    InvalidControlPoint {
        field: &'static str,
        value: f64,
    },
    CustomPresetRequiresPoints,
    NonMonotonicY,
    InvalidTableSize {
        size: usize,
    },
    InvalidPrecisionScale {
        scale: u32,
    },
    InvalidNewtonConfig,
    InvalidNormalizedPosition {
        value: f64,
    },
    BufferLengthMismatch,
    InvalidCachePolicy,
    EntryExceedsMemoryBudget {
        entry_bytes: usize,
        max_bytes: usize,
    },
    KeyNotFound,
    AllEntriesPinned,
    SolverDidNotConverge,
    InvalidEndpointGain {
        expected: f32,
        actual: f32,
    },
    CrossfadePowerImbalance {
        max_deviation: f64,
        tolerance: f64,
    },
}

impl fmt::Display for FadeCacheError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidControlPoint { field, value } => {
                write!(
                    f,
                    "贝塞尔控制点 {field} 非法：{value}，必须为 [0.0, 1.0] 内的有限浮点数"
                )
            }
            Self::CustomPresetRequiresPoints => {
                write!(f, "自定义淡变预设必须显式提供贝塞尔控制点")
            }
            Self::NonMonotonicY => {
                write!(f, "贝塞尔淡变曲线 Y 值不满足单调非递减约束")
            }
            Self::InvalidTableSize { size } => {
                write!(f, "查找表采样点数非法：{size}，允许范围为 2..=65536")
            }
            Self::InvalidPrecisionScale { scale } => {
                write!(f, "量化精度因子非法：{scale}，允许范围为 100..=1000000")
            }
            Self::InvalidNewtonConfig => {
                write!(
                    f,
                    "牛顿迭代求解配置非法：迭代次数须在 1..=64 且容差须在 1e-12..=1e-3"
                )
            }
            Self::InvalidNormalizedPosition { value } => {
                write!(
                    f,
                    "归一化采样位置非法：{value}，必须为 [0.0, 1.0] 内的有限浮点数"
                )
            }
            Self::BufferLengthMismatch => {
                write!(f, "交叉淡变输入与输出缓冲区长度不一致")
            }
            Self::InvalidCachePolicy => {
                write!(f, "缓存策略参数非法：最大条目数与最大字节预算必须大于 0")
            }
            Self::EntryExceedsMemoryBudget {
                entry_bytes,
                max_bytes,
            } => {
                write!(
                    f,
                    "单个查找表条目占用 {entry_bytes} 字节，超出缓存预算 {max_bytes} 字节"
                )
            }
            Self::KeyNotFound => {
                write!(f, "未在缓存中找到指定的贝塞尔查找表键")
            }
            Self::AllEntriesPinned => {
                write!(f, "所有缓存条目均已固定，无法执行淘汰操作")
            }
            Self::SolverDidNotConverge => {
                write!(f, "贝塞尔曲线逆求解未能满足指定收敛精度")
            }
            Self::InvalidEndpointGain { expected, actual } => {
                write!(f, "查找表端点增益校验失败：期望 {expected}，实际 {actual}")
            }
            Self::CrossfadePowerImbalance {
                max_deviation,
                tolerance,
            } => {
                write!(
                    f,
                    "交叉淡变等功率偏差 {max_deviation} 超出允许容差 {tolerance}"
                )
            }
        }
    }
}

impl std::error::Error for FadeCacheError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BezierControlPoints {
    p1x: f64,
    p1y: f64,
    p2x: f64,
    p2y: f64,
}

impl BezierControlPoints {
    pub fn new(p1x: f64, p1y: f64, p2x: f64, p2y: f64) -> Result<Self, FadeCacheError> {
        let points = Self { p1x, p1y, p2x, p2y };
        points.validate()?;
        Ok(points)
    }

    pub fn from_preset(preset: FadePreset) -> Result<Self, FadeCacheError> {
        match preset {
            FadePreset::Linear => Self::new(0.25, 0.25, 0.75, 0.75),
            FadePreset::EqualPower => Self::new(0.36, 0.56, 0.64, 0.90),
            FadePreset::Logarithmic => Self::new(0.15, 0.60, 0.45, 0.92),
            FadePreset::Exponential => Self::new(0.55, 0.08, 0.85, 0.40),
            FadePreset::SCurve => Self::new(0.42, 0.0, 0.58, 1.0),
            FadePreset::SlowStart => Self::new(0.65, 0.05, 0.90, 0.65),
            FadePreset::FastStart => Self::new(0.10, 0.35, 0.35, 0.95),
            FadePreset::Custom => Err(FadeCacheError::CustomPresetRequiresPoints),
        }
    }

    pub fn p1x(&self) -> f64 {
        self.p1x
    }

    pub fn p1y(&self) -> f64 {
        self.p1y
    }

    pub fn p2x(&self) -> f64 {
        self.p2x
    }

    pub fn p2y(&self) -> f64 {
        self.p2y
    }

    pub fn validate(&self) -> Result<(), FadeCacheError> {
        validate_unit_scalar("p1x", self.p1x)?;
        validate_unit_scalar("p1y", self.p1y)?;
        validate_unit_scalar("p2x", self.p2x)?;
        validate_unit_scalar("p2y", self.p2y)?;
        Ok(())
    }

    pub fn sample_point(&self, t: f64) -> (f64, f64) {
        let clamped_t = t.clamp(0.0, 1.0);
        let u = 1.0 - clamped_t;
        let u2 = u * u;
        let t2 = clamped_t * clamped_t;
        let b1 = 3.0 * u2 * clamped_t;
        let b2 = 3.0 * u * t2;
        let b3 = t2 * clamped_t;
        let x = b1 * self.p1x + b2 * self.p2x + b3;
        let y = b1 * self.p1y + b2 * self.p2y + b3;
        (x.clamp(0.0, 1.0), y.clamp(0.0, 1.0))
    }

    pub fn sample_derivative_x(&self, t: f64) -> f64 {
        let clamped_t = t.clamp(0.0, 1.0);
        let u = 1.0 - clamped_t;
        3.0 * u * u * self.p1x
            + 6.0 * u * clamped_t * (self.p2x - self.p1x)
            + 3.0 * clamped_t * clamped_t * (1.0 - self.p2x)
    }

    pub fn solve_y_for_x(
        &self,
        target_x: f64,
        max_iters: usize,
        tolerance: f64,
    ) -> Result<f64, FadeCacheError> {
        if !target_x.is_finite() || !(0.0..=1.0).contains(&target_x) {
            return Err(FadeCacheError::InvalidNormalizedPosition { value: target_x });
        }
        if max_iters == 0
            || max_iters > 64
            || !tolerance.is_finite()
            || !(1e-12..=1e-3).contains(&tolerance)
        {
            return Err(FadeCacheError::InvalidNewtonConfig);
        }
        if target_x == 0.0 {
            return Ok(0.0);
        }
        if target_x == 1.0 {
            return Ok(1.0);
        }

        let mut low = 0.0_f64;
        let mut high = 1.0_f64;
        let mut t = target_x;
        let mut converged = false;

        for _ in 0..max_iters {
            let (x, y) = self.sample_point(t);
            let err = x - target_x;
            if err.abs() <= tolerance {
                return Ok(y.clamp(0.0, 1.0));
            }
            if err < 0.0 {
                low = t;
            } else {
                high = t;
            }
            let dx = self.sample_derivative_x(t);
            let next_t = if dx.abs() > 1e-9 {
                let candidate = t - err / dx;
                if candidate > low && candidate < high {
                    candidate
                } else {
                    0.5 * (low + high)
                }
            } else {
                0.5 * (low + high)
            };
            t = next_t;
            if (high - low) <= tolerance {
                converged = true;
                break;
            }
        }

        if !converged {
            let (final_x, final_y) = self.sample_point(t);
            if (final_x - target_x).abs() <= tolerance * 10.0 {
                return Ok(final_y.clamp(0.0, 1.0));
            }
            return Err(FadeCacheError::SolverDidNotConverge);
        }

        let (_, y) = self.sample_point(t);
        Ok(y.clamp(0.0, 1.0))
    }

    pub fn is_monotonic_y(&self, steps: usize) -> bool {
        let count = steps.max(2);
        let mut prev_y = 0.0_f64;
        for idx in 1..=count {
            let t = idx as f64 / count as f64;
            let (_, y) = self.sample_point(t);
            if y + 1e-9 < prev_y {
                return false;
            }
            prev_y = y;
        }
        true
    }

    pub fn quantization_key(
        &self,
        direction: FadeDirection,
        config: &LutBuildConfig,
    ) -> Result<BezierCacheKey, FadeCacheError> {
        self.validate()?;
        config.validate()?;
        let scale = f64::from(config.precision_scale);
        Ok(BezierCacheKey {
            p1x_q: (self.p1x * scale).round() as u32,
            p1y_q: (self.p1y * scale).round() as u32,
            p2x_q: (self.p2x * scale).round() as u32,
            p2y_q: (self.p2y * scale).round() as u32,
            direction,
            table_size: config.table_size,
            precision_scale: config.precision_scale,
            enforce_monotonic_y: config.enforce_monotonic_y,
            interpolation: config.interpolation,
        })
    }
}

fn validate_unit_scalar(field: &'static str, value: f64) -> Result<(), FadeCacheError> {
    if !value.is_finite() || !(0.0..=1.0).contains(&value) {
        return Err(FadeCacheError::InvalidControlPoint { field, value });
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct BezierCacheKey {
    pub p1x_q: u32,
    pub p1y_q: u32,
    pub p2x_q: u32,
    pub p2y_q: u32,
    pub direction: FadeDirection,
    pub table_size: usize,
    pub precision_scale: u32,
    pub enforce_monotonic_y: bool,
    pub interpolation: InterpolationMode,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LutBuildConfig {
    pub table_size: usize,
    pub precision_scale: u32,
    pub newton_max_iters: usize,
    pub newton_tolerance: f64,
    pub enforce_monotonic_y: bool,
    pub interpolation: InterpolationMode,
}

impl LutBuildConfig {
    pub fn default_config() -> Self {
        Self {
            table_size: 256,
            precision_scale: 10_000,
            newton_max_iters: 24,
            newton_tolerance: 1e-9,
            enforce_monotonic_y: true,
            interpolation: InterpolationMode::Linear,
        }
    }

    pub fn validate(&self) -> Result<(), FadeCacheError> {
        if !(2..=65_536).contains(&self.table_size) {
            return Err(FadeCacheError::InvalidTableSize {
                size: self.table_size,
            });
        }
        if !(100..=1_000_000).contains(&self.precision_scale) {
            return Err(FadeCacheError::InvalidPrecisionScale {
                scale: self.precision_scale,
            });
        }
        if self.newton_max_iters == 0
            || self.newton_max_iters > 64
            || !self.newton_tolerance.is_finite()
            || !(1e-12..=1e-3).contains(&self.newton_tolerance)
        {
            return Err(FadeCacheError::InvalidNewtonConfig);
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct FadeLutEntry {
    key: BezierCacheKey,
    samples: Vec<f32>,
    direction: FadeDirection,
    interpolation: InterpolationMode,
    hit_count: u64,
    last_access_tick: u64,
    memory_bytes: usize,
    max_abs_error: f64,
}

impl FadeLutEntry {
    pub fn build(
        controls: BezierControlPoints,
        direction: FadeDirection,
        config: &LutBuildConfig,
        created_tick: u64,
    ) -> Result<Self, FadeCacheError> {
        controls.validate()?;
        config.validate()?;
        if config.enforce_monotonic_y && !controls.is_monotonic_y(config.table_size.min(512)) {
            return Err(FadeCacheError::NonMonotonicY);
        }

        let key = controls.quantization_key(direction, config)?;
        let denom = (config.table_size - 1) as f64;
        let mut samples = Vec::with_capacity(config.table_size);
        let mut prev_y = 0.0_f64;

        for idx in 0..config.table_size {
            let x = idx as f64 / denom;
            let raw_y =
                controls.solve_y_for_x(x, config.newton_max_iters, config.newton_tolerance)?;
            let y = if config.enforce_monotonic_y {
                let clamped = raw_y.max(prev_y).clamp(0.0, 1.0);
                prev_y = clamped;
                clamped
            } else {
                raw_y.clamp(0.0, 1.0)
            };
            let shaped = match direction {
                FadeDirection::FadeIn | FadeDirection::CrossfadeIn => y,
                FadeDirection::FadeOut | FadeDirection::CrossfadeOut => 1.0 - y,
            };
            samples.push(shaped as f32);
        }

        let memory_bytes = std::mem::size_of::<Self>() + samples.len() * std::mem::size_of::<f32>();
        let mut max_abs_error = 0.0_f64;
        if config.table_size >= 3 {
            let mid_checks = (config.table_size - 1).min(64);
            for check_idx in 0..mid_checks {
                let x = (check_idx as f64 + 0.5) / mid_checks as f64;
                let exact_y =
                    controls.solve_y_for_x(x, config.newton_max_iters, config.newton_tolerance)?;
                let exact = match direction {
                    FadeDirection::FadeIn | FadeDirection::CrossfadeIn => exact_y,
                    FadeDirection::FadeOut | FadeDirection::CrossfadeOut => 1.0 - exact_y,
                };
                let lut_val = f64::from(sample_slice(&samples, x, config.interpolation));
                let diff = (lut_val - exact).abs();
                if diff > max_abs_error {
                    max_abs_error = diff;
                }
            }
        }

        let entry = Self {
            key,
            samples,
            direction,
            interpolation: config.interpolation,
            hit_count: 1,
            last_access_tick: created_tick,
            memory_bytes,
            max_abs_error,
        };
        entry.verify_endpoints()?;
        Ok(entry)
    }

    pub fn key(&self) -> BezierCacheKey {
        self.key
    }

    pub fn samples(&self) -> &[f32] {
        &self.samples
    }

    pub fn direction(&self) -> FadeDirection {
        self.direction
    }

    pub fn interpolation(&self) -> InterpolationMode {
        self.interpolation
    }

    pub fn hit_count(&self) -> u64 {
        self.hit_count
    }

    pub fn last_access_tick(&self) -> u64 {
        self.last_access_tick
    }

    pub fn memory_bytes(&self) -> usize {
        self.memory_bytes
    }

    pub fn max_abs_error(&self) -> f64 {
        self.max_abs_error
    }

    pub fn sample_gain(&self, normalized_pos: f64) -> Result<f32, FadeCacheError> {
        if !normalized_pos.is_finite() || !(0.0..=1.0).contains(&normalized_pos) {
            return Err(FadeCacheError::InvalidNormalizedPosition {
                value: normalized_pos,
            });
        }
        Ok(sample_slice(
            &self.samples,
            normalized_pos,
            self.interpolation,
        ))
    }

    pub fn apply_to_buffer(
        &self,
        buffer: &mut [f32],
        start_pos: f64,
        end_pos: f64,
    ) -> Result<(), FadeCacheError> {
        if !start_pos.is_finite() || !(0.0..=1.0).contains(&start_pos) {
            return Err(FadeCacheError::InvalidNormalizedPosition { value: start_pos });
        }
        if !end_pos.is_finite() || !(0.0..=1.0).contains(&end_pos) {
            return Err(FadeCacheError::InvalidNormalizedPosition { value: end_pos });
        }
        if buffer.is_empty() {
            return Ok(());
        }
        if buffer.len() == 1 {
            let gain = self.sample_gain(start_pos)?;
            buffer[0] *= gain;
            return Ok(());
        }
        let denom = (buffer.len() - 1) as f64;
        for (idx, sample) in buffer.iter_mut().enumerate() {
            let ratio = idx as f64 / denom;
            let pos = start_pos + (end_pos - start_pos) * ratio;
            let gain = sample_slice(&self.samples, pos.clamp(0.0, 1.0), self.interpolation);
            *sample *= gain;
        }
        Ok(())
    }

    pub fn apply_crossfade(
        &self,
        outgoing: &FadeLutEntry,
        buffer_in: &[f32],
        buffer_out: &[f32],
        output: &mut [f32],
    ) -> Result<(), FadeCacheError> {
        if buffer_in.len() != buffer_out.len() || buffer_in.len() != output.len() {
            return Err(FadeCacheError::BufferLengthMismatch);
        }
        if output.is_empty() {
            return Ok(());
        }
        let denom = (output.len().saturating_sub(1)).max(1) as f64;
        for idx in 0..output.len() {
            let pos = if output.len() == 1 {
                0.5
            } else {
                idx as f64 / denom
            };
            let gain_in = sample_slice(&self.samples, pos, self.interpolation);
            let gain_out = sample_slice(&outgoing.samples, pos, outgoing.interpolation);
            output[idx] = buffer_in[idx] * gain_in + buffer_out[idx] * gain_out;
        }
        Ok(())
    }

    pub fn verify_endpoints(&self) -> Result<(), FadeCacheError> {
        let (first, last) = match (self.samples.first(), self.samples.last()) {
            (Some(a), Some(b)) => (*a, *b),
            _ => return Err(FadeCacheError::InvalidTableSize { size: 0 }),
        };
        let (expected_first, expected_last) = match self.direction {
            FadeDirection::FadeIn | FadeDirection::CrossfadeIn => (0.0_f32, 1.0_f32),
            FadeDirection::FadeOut | FadeDirection::CrossfadeOut => (1.0_f32, 0.0_f32),
        };
        if (first - expected_first).abs() > 1e-4 {
            return Err(FadeCacheError::InvalidEndpointGain {
                expected: expected_first,
                actual: first,
            });
        }
        if (last - expected_last).abs() > 1e-4 {
            return Err(FadeCacheError::InvalidEndpointGain {
                expected: expected_last,
                actual: last,
            });
        }
        Ok(())
    }

    pub fn verify_equal_power_balance(
        &self,
        partner: &FadeLutEntry,
        tolerance: f64,
    ) -> Result<f64, FadeCacheError> {
        let steps = self
            .samples
            .len()
            .max(partner.samples.len())
            .min(128)
            .max(2);
        let denom = (steps - 1) as f64;
        let mut max_dev = 0.0_f64;
        for idx in 0..steps {
            let pos = idx as f64 / denom;
            let a = f64::from(sample_slice(&self.samples, pos, self.interpolation));
            let b = f64::from(sample_slice(&partner.samples, pos, partner.interpolation));
            let power = a * a + b * b;
            let dev = (power - 1.0).abs();
            if dev > max_dev {
                max_dev = dev;
            }
        }
        if max_dev > tolerance {
            return Err(FadeCacheError::CrossfadePowerImbalance {
                max_deviation: max_dev,
                tolerance,
            });
        }
        Ok(max_dev)
    }
}

fn sample_slice(samples: &[f32], normalized_pos: f64, mode: InterpolationMode) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    if samples.len() == 1 {
        return samples[0];
    }
    let last_idx = samples.len() - 1;
    let scaled = normalized_pos.clamp(0.0, 1.0) * last_idx as f64;
    match mode {
        InterpolationMode::Nearest => {
            let idx = (scaled.round() as usize).min(last_idx);
            samples[idx]
        }
        InterpolationMode::Linear => {
            let low = (scaled.floor() as usize).min(last_idx);
            let high = (low + 1).min(last_idx);
            let frac = (scaled - low as f64) as f32;
            samples[low] + (samples[high] - samples[low]) * frac
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CachePolicyConfig {
    pub max_entries: usize,
    pub max_memory_bytes: usize,
    pub eviction_policy: EvictionPolicy,
}

impl CachePolicyConfig {
    pub fn default_policy() -> Self {
        Self {
            max_entries: 64,
            max_memory_bytes: 2 * 1024 * 1024,
            eviction_policy: EvictionPolicy::Lru,
        }
    }

    pub fn validate(&self) -> Result<(), FadeCacheError> {
        if self.max_entries == 0 || self.max_memory_bytes == 0 {
            return Err(FadeCacheError::InvalidCachePolicy);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CacheStats {
    pub hits: u64,
    pub misses: u64,
    pub evictions: u64,
    pub entries_count: usize,
    pub memory_bytes: usize,
}

impl CacheStats {
    pub fn hit_rate(&self) -> f64 {
        let total = self.hits + self.misses;
        if total == 0 {
            return 0.0;
        }
        self.hits as f64 / total as f64
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CacheSnapshotEntry {
    pub key: BezierCacheKey,
    pub hit_count: u64,
    pub last_access_tick: u64,
    pub memory_bytes: usize,
    pub pinned: bool,
    pub max_abs_error: f64,
}

#[derive(Clone, Debug)]
pub struct FadeLutCache {
    entries: BTreeMap<BezierCacheKey, FadeLutEntry>,
    pinned_keys: BTreeSet<BezierCacheKey>,
    policy: CachePolicyConfig,
    current_tick: u64,
    hits: u64,
    misses: u64,
    evictions: u64,
    total_memory_bytes: usize,
}

impl FadeLutCache {
    pub fn new(policy: CachePolicyConfig) -> Result<Self, FadeCacheError> {
        policy.validate()?;
        Ok(Self {
            entries: BTreeMap::new(),
            pinned_keys: BTreeSet::new(),
            policy,
            current_tick: 0,
            hits: 0,
            misses: 0,
            evictions: 0,
            total_memory_bytes: 0,
        })
    }

    pub fn policy(&self) -> CachePolicyConfig {
        self.policy
    }

    pub fn get_or_build(
        &mut self,
        controls: BezierControlPoints,
        direction: FadeDirection,
        config: &LutBuildConfig,
    ) -> Result<&FadeLutEntry, FadeCacheError> {
        let key = controls.quantization_key(direction, config)?;
        self.current_tick = self.current_tick.saturating_add(1);
        let tick = self.current_tick;

        if self.entries.contains_key(&key) {
            self.hits = self.hits.saturating_add(1);
            if let Some(entry) = self.entries.get_mut(&key) {
                entry.hit_count = entry.hit_count.saturating_add(1);
                entry.last_access_tick = tick;
            }
            return self.entries.get(&key).ok_or(FadeCacheError::KeyNotFound);
        }

        self.misses = self.misses.saturating_add(1);
        let entry = FadeLutEntry::build(controls, direction, config, tick)?;
        let entry_bytes = entry.memory_bytes;
        if entry_bytes > self.policy.max_memory_bytes {
            return Err(FadeCacheError::EntryExceedsMemoryBudget {
                entry_bytes,
                max_bytes: self.policy.max_memory_bytes,
            });
        }

        while self.entries.len() >= self.policy.max_entries
            || self.total_memory_bytes.saturating_add(entry_bytes) > self.policy.max_memory_bytes
        {
            if self.evict_one()?.is_none() {
                return Err(FadeCacheError::AllEntriesPinned);
            }
        }

        self.total_memory_bytes = self.total_memory_bytes.saturating_add(entry_bytes);
        self.entries.insert(key, entry);
        self.entries.get(&key).ok_or(FadeCacheError::KeyNotFound)
    }

    pub fn get_cached(&mut self, key: &BezierCacheKey) -> Option<&FadeLutEntry> {
        if !self.entries.contains_key(key) {
            return None;
        }
        self.current_tick = self.current_tick.saturating_add(1);
        let tick = self.current_tick;
        self.hits = self.hits.saturating_add(1);
        if let Some(entry) = self.entries.get_mut(key) {
            entry.hit_count = entry.hit_count.saturating_add(1);
            entry.last_access_tick = tick;
        }
        self.entries.get(key)
    }

    pub fn pin_key(&mut self, key: &BezierCacheKey) -> Result<(), FadeCacheError> {
        if !self.entries.contains_key(key) {
            return Err(FadeCacheError::KeyNotFound);
        }
        self.pinned_keys.insert(*key);
        Ok(())
    }

    pub fn unpin_key(&mut self, key: &BezierCacheKey) -> Result<(), FadeCacheError> {
        if !self.entries.contains_key(key) {
            return Err(FadeCacheError::KeyNotFound);
        }
        self.pinned_keys.remove(key);
        Ok(())
    }

    pub fn evict_one(&mut self) -> Result<Option<BezierCacheKey>, FadeCacheError> {
        if self.entries.is_empty() {
            return Ok(None);
        }
        let victim = match self.policy.eviction_policy {
            EvictionPolicy::Lru => self
                .entries
                .iter()
                .filter(|(k, _)| !self.pinned_keys.contains(k))
                .min_by_key(|(k, e)| (e.last_access_tick, **k))
                .map(|(k, _)| *k),
            EvictionPolicy::Lfu => self
                .entries
                .iter()
                .filter(|(k, _)| !self.pinned_keys.contains(k))
                .min_by_key(|(k, e)| (e.hit_count, e.last_access_tick, **k))
                .map(|(k, _)| *k),
            EvictionPolicy::DeterministicKey => self
                .entries
                .keys()
                .find(|k| !self.pinned_keys.contains(k))
                .copied(),
        };

        let Some(victim_key) = victim else {
            return Err(FadeCacheError::AllEntriesPinned);
        };
        if let Some(removed) = self.entries.remove(&victim_key) {
            self.total_memory_bytes = self.total_memory_bytes.saturating_sub(removed.memory_bytes);
            self.evictions = self.evictions.saturating_add(1);
        }
        Ok(Some(victim_key))
    }

    pub fn invalidate_key(&mut self, key: &BezierCacheKey) -> bool {
        self.pinned_keys.remove(key);
        if let Some(removed) = self.entries.remove(key) {
            self.total_memory_bytes = self.total_memory_bytes.saturating_sub(removed.memory_bytes);
            return true;
        }
        false
    }

    pub fn clear_unpinned(&mut self) -> usize {
        let to_remove: Vec<BezierCacheKey> = self
            .entries
            .keys()
            .filter(|k| !self.pinned_keys.contains(k))
            .copied()
            .collect();
        let count = to_remove.len();
        for key in to_remove {
            if let Some(removed) = self.entries.remove(&key) {
                self.total_memory_bytes =
                    self.total_memory_bytes.saturating_sub(removed.memory_bytes);
            }
        }
        count
    }

    pub fn clear_all(&mut self) {
        self.entries.clear();
        self.pinned_keys.clear();
        self.total_memory_bytes = 0;
    }

    pub fn stats(&self) -> CacheStats {
        CacheStats {
            hits: self.hits,
            misses: self.misses,
            evictions: self.evictions,
            entries_count: self.entries.len(),
            memory_bytes: self.total_memory_bytes,
        }
    }

    pub fn snapshot(&self) -> Vec<CacheSnapshotEntry> {
        self.entries
            .iter()
            .map(|(key, entry)| CacheSnapshotEntry {
                key: *key,
                hit_count: entry.hit_count,
                last_access_tick: entry.last_access_tick,
                memory_bytes: entry.memory_bytes,
                pinned: self.pinned_keys.contains(key),
                max_abs_error: entry.max_abs_error,
            })
            .collect()
    }

    pub fn validate_invariants(&self) -> Result<(), FadeCacheError> {
        let summed_bytes: usize = self.entries.values().map(|e| e.memory_bytes).sum();
        if summed_bytes != self.total_memory_bytes {
            return Err(FadeCacheError::InvalidCachePolicy);
        }
        for pinned in &self.pinned_keys {
            if !self.entries.contains_key(pinned) {
                return Err(FadeCacheError::KeyNotFound);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
