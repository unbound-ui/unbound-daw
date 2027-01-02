use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const DEFAULT_CANDIDATE_LIMIT: usize = 64;
const MICROS_PER_SECOND: u128 = 1_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AsioGranularityMode {
    Fixed,
    PowerOfTwo,
    LinearStep(u32),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AsioBufferError {
    ZeroBufferSize,
    InvalidRange {
        min_frames: u32,
        max_frames: u32,
    },
    PreferredOutOfRange {
        preferred_frames: u32,
        min_frames: u32,
        max_frames: u32,
    },
    InvalidGranularity {
        granularity: i32,
    },
    FixedRangeMismatch {
        min_frames: u32,
        max_frames: u32,
        preferred_frames: u32,
    },
    NonPowerOfTwoBoundary {
        size_frames: u32,
    },
    PreferredNotAligned {
        preferred_frames: u32,
        min_frames: u32,
        granularity: i32,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidCandidateLimit {
        limit: usize,
    },
    EmptyCandidateSet,
    ExactSizeUnsupported {
        requested_frames: u32,
    },
    LatencyBudgetExceeded {
        actual_micros: u64,
        budget_micros: u64,
    },
    DriverNotFound {
        driver_name: String,
    },
    NoCommonBufferSize,
}

impl fmt::Display for AsioBufferError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroBufferSize => write!(f, "缓冲区帧数不能为零"),
            Self::InvalidRange {
                min_frames,
                max_frames,
            } => write!(
                f,
                "缓冲区范围无效：最小帧数 {} 大于最大帧数 {}",
                min_frames, max_frames
            ),
            Self::PreferredOutOfRange {
                preferred_frames,
                min_frames,
                max_frames,
            } => write!(
                f,
                "首选缓冲区帧数 {} 超出有效范围 [{}..={}]",
                preferred_frames, min_frames, max_frames
            ),
            Self::InvalidGranularity { granularity } => {
                write!(
                    f,
                    "步进粒度参数无效：{}（允许值为 -1、0 或正整数）",
                    granularity
                )
            }
            Self::FixedRangeMismatch {
                min_frames,
                max_frames,
                preferred_frames,
            } => write!(
                f,
                "固定尺寸模式下最小 ({})、最大 ({}) 与首选 ({}) 帧数必须相等",
                min_frames, max_frames, preferred_frames
            ),
            Self::NonPowerOfTwoBoundary { size_frames } => {
                write!(f, "二次幂步进模式下尺寸 {} 不是 2 的整数次幂", size_frames)
            }
            Self::PreferredNotAligned {
                preferred_frames,
                min_frames,
                granularity,
            } => write!(
                f,
                "首选帧数 {} 未对齐至起点 {} 与步进粒度 {}",
                preferred_frames, min_frames, granularity
            ),
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率 {} 赫兹无效，必须大于零", sample_rate_hz)
            }
            Self::InvalidCandidateLimit { limit } => {
                write!(f, "候选尺寸数量上限 {} 无效，必须大于零", limit)
            }
            Self::EmptyCandidateSet => write!(f, "驱动未提供任何可用的缓冲区尺寸候选"),
            Self::ExactSizeUnsupported { requested_frames } => {
                write!(f, "驱动不支持精确要求的缓冲区帧数 {}", requested_frames)
            }
            Self::LatencyBudgetExceeded {
                actual_micros,
                budget_micros,
            } => write!(
                f,
                "可用最小单缓冲延迟 {} 微秒超出预算 {} 微秒",
                actual_micros, budget_micros
            ),
            Self::DriverNotFound { driver_name } => {
                write!(f, "未找到已注册的驱动记录：{}", driver_name)
            }
            Self::NoCommonBufferSize => write!(f, "多个驱动之间不存在共同兼容的缓冲区尺寸"),
        }
    }
}

impl std::error::Error for AsioBufferError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AsioBufferRange {
    pub min_frames: u32,
    pub max_frames: u32,
    pub preferred_frames: u32,
    pub granularity: i32,
}

impl AsioBufferRange {
    pub fn new(
        min_frames: u32,
        max_frames: u32,
        preferred_frames: u32,
        granularity: i32,
    ) -> Result<Self, AsioBufferError> {
        let range = Self {
            min_frames,
            max_frames,
            preferred_frames,
            granularity,
        };
        range.validate()?;
        Ok(range)
    }

    pub fn validate(&self) -> Result<AsioGranularityMode, AsioBufferError> {
        if self.min_frames == 0 || self.max_frames == 0 || self.preferred_frames == 0 {
            return Err(AsioBufferError::ZeroBufferSize);
        }
        if self.min_frames > self.max_frames {
            return Err(AsioBufferError::InvalidRange {
                min_frames: self.min_frames,
                max_frames: self.max_frames,
            });
        }
        if self.preferred_frames < self.min_frames || self.preferred_frames > self.max_frames {
            return Err(AsioBufferError::PreferredOutOfRange {
                preferred_frames: self.preferred_frames,
                min_frames: self.min_frames,
                max_frames: self.max_frames,
            });
        }
        match self.granularity {
            0 => {
                if self.min_frames != self.max_frames || self.min_frames != self.preferred_frames {
                    return Err(AsioBufferError::FixedRangeMismatch {
                        min_frames: self.min_frames,
                        max_frames: self.max_frames,
                        preferred_frames: self.preferred_frames,
                    });
                }
                Ok(AsioGranularityMode::Fixed)
            }
            -1 => {
                if !self.min_frames.is_power_of_two() {
                    return Err(AsioBufferError::NonPowerOfTwoBoundary {
                        size_frames: self.min_frames,
                    });
                }
                if !self.max_frames.is_power_of_two() {
                    return Err(AsioBufferError::NonPowerOfTwoBoundary {
                        size_frames: self.max_frames,
                    });
                }
                if !self.preferred_frames.is_power_of_two() {
                    return Err(AsioBufferError::NonPowerOfTwoBoundary {
                        size_frames: self.preferred_frames,
                    });
                }
                Ok(AsioGranularityMode::PowerOfTwo)
            }
            step if step > 0 => {
                let step_u32 = step as u32;
                let offset = self.preferred_frames - self.min_frames;
                if offset % step_u32 != 0 {
                    return Err(AsioBufferError::PreferredNotAligned {
                        preferred_frames: self.preferred_frames,
                        min_frames: self.min_frames,
                        granularity: self.granularity,
                    });
                }
                Ok(AsioGranularityMode::LinearStep(step_u32))
            }
            other => Err(AsioBufferError::InvalidGranularity { granularity: other }),
        }
    }

    pub fn is_supported_size(&self, frames: u32) -> bool {
        let Ok(mode) = self.validate() else {
            return false;
        };
        if frames < self.min_frames || frames > self.max_frames {
            return false;
        }
        match mode {
            AsioGranularityMode::Fixed => frames == self.min_frames,
            AsioGranularityMode::PowerOfTwo => frames.is_power_of_two(),
            AsioGranularityMode::LinearStep(step) => (frames - self.min_frames) % step == 0,
        }
    }

    pub fn snap_floor(&self, target_frames: u32) -> Result<u32, AsioBufferError> {
        let mode = self.validate()?;
        if target_frames <= self.min_frames {
            return Ok(self.min_frames);
        }
        if target_frames >= self.max_frames {
            return match mode {
                AsioGranularityMode::LinearStep(step) => {
                    let steps = (self.max_frames - self.min_frames) / step;
                    Ok(self.min_frames + steps * step)
                }
                _ => Ok(self.max_frames),
            };
        }
        match mode {
            AsioGranularityMode::Fixed => Ok(self.min_frames),
            AsioGranularityMode::PowerOfTwo => {
                let mut value = self.min_frames;
                while let Some(next) = value.checked_mul(2) {
                    if next > target_frames || next > self.max_frames {
                        break;
                    }
                    value = next;
                }
                Ok(value)
            }
            AsioGranularityMode::LinearStep(step) => {
                let steps = (target_frames - self.min_frames) / step;
                Ok(self.min_frames + steps * step)
            }
        }
    }

    pub fn snap_ceil(&self, target_frames: u32) -> Result<u32, AsioBufferError> {
        let mode = self.validate()?;
        if target_frames <= self.min_frames {
            return Ok(self.min_frames);
        }
        if target_frames >= self.max_frames {
            return match mode {
                AsioGranularityMode::LinearStep(step) => {
                    let steps = (self.max_frames - self.min_frames) / step;
                    Ok(self.min_frames + steps * step)
                }
                _ => Ok(self.max_frames),
            };
        }
        match mode {
            AsioGranularityMode::Fixed => Ok(self.min_frames),
            AsioGranularityMode::PowerOfTwo => {
                let mut value = self.min_frames;
                while value < target_frames {
                    match value.checked_mul(2) {
                        Some(next) if next <= self.max_frames => value = next,
                        _ => return Ok(self.max_frames),
                    }
                }
                Ok(value)
            }
            AsioGranularityMode::LinearStep(step) => {
                let offset = target_frames - self.min_frames;
                let rem = offset % step;
                let aligned = if rem == 0 {
                    target_frames
                } else {
                    match target_frames.checked_add(step - rem) {
                        Some(v) => v,
                        None => self.max_frames,
                    }
                };
                if aligned > self.max_frames {
                    let steps = (self.max_frames - self.min_frames) / step;
                    Ok(self.min_frames + steps * step)
                } else {
                    Ok(aligned)
                }
            }
        }
    }

    pub fn snap_nearest(&self, target_frames: u32) -> Result<u32, AsioBufferError> {
        let low = self.snap_floor(target_frames)?;
        let high = self.snap_ceil(target_frames)?;
        let dist_low = target_frames.abs_diff(low);
        let dist_high = target_frames.abs_diff(high);
        if dist_high < dist_low {
            Ok(high)
        } else {
            Ok(low)
        }
    }

    pub fn enumerate_sizes(&self, limit: usize) -> Result<Vec<u32>, AsioBufferError> {
        if limit == 0 {
            return Err(AsioBufferError::InvalidCandidateLimit { limit });
        }
        let mode = self.validate()?;
        let mut sizes = Vec::new();
        match mode {
            AsioGranularityMode::Fixed => {
                sizes.push(self.min_frames);
            }
            AsioGranularityMode::PowerOfTwo => {
                let mut current = self.min_frames;
                while current <= self.max_frames && sizes.len() < limit {
                    sizes.push(current);
                    match current.checked_mul(2) {
                        Some(next) => current = next,
                        None => break,
                    }
                }
            }
            AsioGranularityMode::LinearStep(step) => {
                let mut current = self.min_frames;
                while current <= self.max_frames && sizes.len() < limit {
                    sizes.push(current);
                    match current.checked_add(step) {
                        Some(next) => current = next,
                        None => break,
                    }
                }
            }
        }
        if sizes.is_empty() {
            return Err(AsioBufferError::EmptyCandidateSet);
        }
        Ok(sizes)
    }

    pub fn candidate_set(&self, limit: usize) -> Result<BTreeSet<u32>, AsioBufferError> {
        let sizes = self.enumerate_sizes(limit)?;
        Ok(sizes.into_iter().collect())
    }

    pub fn single_buffer_micros(
        &self,
        frames: u32,
        sample_rate_hz: u32,
    ) -> Result<u64, AsioBufferError> {
        if frames == 0 {
            return Err(AsioBufferError::ZeroBufferSize);
        }
        if sample_rate_hz == 0 {
            return Err(AsioBufferError::InvalidSampleRate { sample_rate_hz });
        }
        let numer = (frames as u128) * MICROS_PER_SECOND;
        let denom = sample_rate_hz as u128;
        let micros = (numer + (denom / 2)) / denom;
        match u64::try_from(micros) {
            Ok(value) => Ok(value),
            Err(_) => Ok(u64::MAX),
        }
    }

    pub fn round_trip_micros(
        &self,
        frames: u32,
        sample_rate_hz: u32,
        input_latency_frames: u32,
        output_latency_frames: u32,
    ) -> Result<u64, AsioBufferError> {
        if frames == 0 {
            return Err(AsioBufferError::ZeroBufferSize);
        }
        if sample_rate_hz == 0 {
            return Err(AsioBufferError::InvalidSampleRate { sample_rate_hz });
        }
        let total_frames =
            (input_latency_frames as u128) + (output_latency_frames as u128) + (frames as u128) * 2;
        let denom = sample_rate_hz as u128;
        let micros = (total_frames * MICROS_PER_SECOND + (denom / 2)) / denom;
        match u64::try_from(micros) {
            Ok(value) => Ok(value),
            Err(_) => Ok(u64::MAX),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NegotiationPolicy {
    PreferDriverDefault,
    ClosestToTarget { target_frames: u32 },
    LowestLatencyWithinBudget { max_buffer_micros: u64 },
    MaximumStability,
    StrictExact { exact_frames: u32 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NegotiationRequest {
    pub driver_name: String,
    pub sample_rate_hz: u32,
    pub range: AsioBufferRange,
    pub policy: NegotiationPolicy,
    pub max_candidates: usize,
}

impl NegotiationRequest {
    pub fn with_default_limit(
        driver_name: impl Into<String>,
        sample_rate_hz: u32,
        range: AsioBufferRange,
        policy: NegotiationPolicy,
    ) -> Self {
        Self {
            driver_name: driver_name.into(),
            sample_rate_hz,
            range,
            policy,
            max_candidates: DEFAULT_CANDIDATE_LIMIT,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NegotiationOutcome {
    pub driver_name: String,
    pub chosen_frames: u32,
    pub requested_frames: Option<u32>,
    pub fallback_applied: bool,
    pub single_buffer_micros: u64,
    pub mode: AsioGranularityMode,
    pub reason_zh: String,
}

pub fn negotiate_buffer_size(
    request: &NegotiationRequest,
) -> Result<NegotiationOutcome, AsioBufferError> {
    if request.sample_rate_hz == 0 {
        return Err(AsioBufferError::InvalidSampleRate {
            sample_rate_hz: request.sample_rate_hz,
        });
    }
    let mode = request.range.validate()?;
    let candidates = request.range.enumerate_sizes(request.max_candidates)?;

    let (chosen_frames, requested_frames, fallback_applied, reason_zh) = match request.policy {
        NegotiationPolicy::PreferDriverDefault => (
            request.range.preferred_frames,
            Some(request.range.preferred_frames),
            false,
            String::from("采用驱动上报的首选缓冲区尺寸"),
        ),
        NegotiationPolicy::ClosestToTarget { target_frames } => {
            if target_frames == 0 {
                return Err(AsioBufferError::ZeroBufferSize);
            }
            let snapped = request.range.snap_nearest(target_frames)?;
            let fallback = snapped != target_frames;
            let reason = if fallback {
                format!(
                    "目标帧数 {} 不满足驱动粒度规则，已吸附至最接近的 {}",
                    target_frames, snapped
                )
            } else {
                format!("目标帧数 {} 直接满足驱动粒度规则", target_frames)
            };
            (snapped, Some(target_frames), fallback, reason)
        }
        NegotiationPolicy::LowestLatencyWithinBudget { max_buffer_micros } => {
            let first = candidates[0];
            let first_micros = request
                .range
                .single_buffer_micros(first, request.sample_rate_hz)?;
            if first_micros > max_buffer_micros {
                return Err(AsioBufferError::LatencyBudgetExceeded {
                    actual_micros: first_micros,
                    budget_micros: max_buffer_micros,
                });
            }
            let fallback = first != request.range.preferred_frames;
            (
                first,
                Some(request.range.preferred_frames),
                fallback,
                format!(
                    "在延迟预算 {} 微秒内选择最小可用帧数 {}",
                    max_buffer_micros, first
                ),
            )
        }
        NegotiationPolicy::MaximumStability => {
            let last = match candidates.last().copied() {
                Some(value) => value,
                None => return Err(AsioBufferError::EmptyCandidateSet),
            };
            let fallback = last != request.range.preferred_frames;
            (
                last,
                Some(request.range.preferred_frames),
                fallback,
                format!("按最大稳定性策略选择最大可用帧数 {}", last),
            )
        }
        NegotiationPolicy::StrictExact { exact_frames } => {
            if exact_frames == 0 {
                return Err(AsioBufferError::ZeroBufferSize);
            }
            if !request.range.is_supported_size(exact_frames) {
                return Err(AsioBufferError::ExactSizeUnsupported {
                    requested_frames: exact_frames,
                });
            }
            (
                exact_frames,
                Some(exact_frames),
                false,
                format!("严格匹配并启用缓冲区帧数 {}", exact_frames),
            )
        }
    };

    let single_buffer_micros = request
        .range
        .single_buffer_micros(chosen_frames, request.sample_rate_hz)?;

    Ok(NegotiationOutcome {
        driver_name: request.driver_name.clone(),
        chosen_frames,
        requested_frames,
        fallback_applied,
        single_buffer_micros,
        mode,
        reason_zh,
    })
}

pub fn build_latency_table(
    range: &AsioBufferRange,
    sample_rate_hz: u32,
    limit: usize,
) -> Result<BTreeMap<u32, u64>, AsioBufferError> {
    if sample_rate_hz == 0 {
        return Err(AsioBufferError::InvalidSampleRate { sample_rate_hz });
    }
    let sizes = range.enumerate_sizes(limit)?;
    let mut table = BTreeMap::new();
    for frames in sizes {
        let micros = range.single_buffer_micros(frames, sample_rate_hz)?;
        table.insert(frames, micros);
    }
    Ok(table)
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AsioBufferRegistry {
    drivers: BTreeMap<String, AsioBufferRange>,
}

impl AsioBufferRegistry {
    pub fn new() -> Self {
        Self {
            drivers: BTreeMap::new(),
        }
    }

    pub fn register(
        &mut self,
        driver_name: impl Into<String>,
        range: AsioBufferRange,
    ) -> Result<(), AsioBufferError> {
        range.validate()?;
        self.drivers.insert(driver_name.into(), range);
        Ok(())
    }

    pub fn get(&self, driver_name: &str) -> Result<&AsioBufferRange, AsioBufferError> {
        self.drivers
            .get(driver_name)
            .ok_or_else(|| AsioBufferError::DriverNotFound {
                driver_name: String::from(driver_name),
            })
    }

    pub fn driver_count(&self) -> usize {
        self.drivers.len()
    }

    pub fn common_supported_sizes(
        &self,
        driver_names: &[&str],
        limit: usize,
    ) -> Result<BTreeSet<u32>, AsioBufferError> {
        if driver_names.is_empty() {
            return Err(AsioBufferError::EmptyCandidateSet);
        }
        let mut iter = driver_names.iter();
        let first_name = match iter.next() {
            Some(name) => *name,
            None => return Err(AsioBufferError::EmptyCandidateSet),
        };
        let mut common = self.get(first_name)?.candidate_set(limit)?;
        for name in iter {
            let other = self.get(name)?.candidate_set(limit)?;
            common.retain(|size| other.contains(size));
        }
        if common.is_empty() {
            return Err(AsioBufferError::NoCommonBufferSize);
        }
        Ok(common)
    }

    pub fn negotiate_common_size(
        &self,
        driver_names: &[&str],
        target_frames: u32,
        limit: usize,
    ) -> Result<u32, AsioBufferError> {
        if target_frames == 0 {
            return Err(AsioBufferError::ZeroBufferSize);
        }
        let common = self.common_supported_sizes(driver_names, limit)?;
        let mut best: Option<u32> = None;
        let mut best_diff = u32::MAX;
        for size in common {
            let diff = target_frames.abs_diff(size);
            if diff < best_diff {
                best_diff = diff;
                best = Some(size);
            }
        }
        best.ok_or(AsioBufferError::NoCommonBufferSize)
    }
}

#[cfg(test)]
mod tests;
