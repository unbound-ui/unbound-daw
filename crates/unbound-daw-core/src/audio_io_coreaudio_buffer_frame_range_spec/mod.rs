use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BufferRangeKind {
    Continuous,
    Stepped { step_frames: u32 },
    PowerOfTwo,
    Discrete,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BufferClampPolicy {
    Nearest,
    FloorToSafe,
    CeilToStable,
    RejectOutOfRange,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BufferAdjustmentReason {
    WithinRange,
    ClampedToMinimum,
    ClampedToMaximum,
    AlignedToStep,
    AlignedToPowerOfTwo,
    SnappedToDiscrete,
    BoundedByLatencyBudget,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BufferRangeError {
    EmptyRange {
        min_frames: u32,
        max_frames: u32,
    },
    ZeroFrameBound,
    ZeroStepSize,
    EmptyDiscreteSet,
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidLatencyBudget,
    RequestedZeroFrames,
    OutOfRange {
        requested_frames: u32,
        min_frames: u32,
        max_frames: u32,
    },
    NoCompatibleFrames,
    NoDevicesProvided,
    EmptyDeviceId,
    DuplicateDeviceId {
        device_id: String,
    },
    EmptyCommonIntersection,
}

impl fmt::Display for BufferRangeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyRange {
                min_frames,
                max_frames,
            } => write!(
                f,
                "缓冲帧范围无效：最小值 {min_frames} 大于最大值 {max_frames}"
            ),
            Self::ZeroFrameBound => write!(f, "缓冲帧边界不能为零"),
            Self::ZeroStepSize => write!(f, "步进缓冲帧大小不能为零"),
            Self::EmptyDiscreteSet => write!(f, "离散缓冲帧集合不能为空"),
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率无效：{sample_rate_hz} Hz")
            }
            Self::InvalidLatencyBudget => write!(f, "延迟预算无效：必须为大于零的有限毫秒值"),
            Self::RequestedZeroFrames => write!(f, "请求的缓冲帧数不能为零"),
            Self::OutOfRange {
                requested_frames,
                min_frames,
                max_frames,
            } => write!(
                f,
                "请求缓冲帧数 {requested_frames} 超出安全范围 [{min_frames}, {max_frames}]"
            ),
            Self::NoCompatibleFrames => write!(f, "当前设备范围与约束条件下不存在兼容的缓冲帧数"),
            Self::NoDevicesProvided => write!(f, "至少需要提供一个音频设备规格"),
            Self::EmptyDeviceId => write!(f, "设备标识不能为空"),
            Self::DuplicateDeviceId { device_id } => write!(f, "检测到重复的设备标识：{device_id}"),
            Self::EmptyCommonIntersection => write!(f, "多设备之间不存在公共可用缓冲帧范围"),
        }
    }
}

impl std::error::Error for BufferRangeError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoreAudioBufferFrameRange {
    min_frames: u32,
    max_frames: u32,
    nominal_frames: u32,
    kind: BufferRangeKind,
    discrete_values: BTreeSet<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BufferNegotiationRequest {
    pub device_id: String,
    pub requested_frames: u32,
    pub sample_rate_hz: u32,
    pub max_latency_ms: Option<f64>,
    pub clamp_policy: BufferClampPolicy,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BufferNegotiationResult {
    pub device_id: String,
    pub requested_frames: u32,
    pub selected_frames: u32,
    pub estimated_latency_ms: f64,
    pub was_adjusted: bool,
    pub reasons: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceRangeAudit {
    pub device_min_frames: u32,
    pub device_max_frames: u32,
    pub common_min_frames: u32,
    pub common_max_frames: u32,
    pub clipped_low: bool,
    pub clipped_high: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MultiDeviceNegotiationReport {
    pub common_min_frames: u32,
    pub common_max_frames: u32,
    pub selected_frames: u32,
    pub estimated_latency_ms: f64,
    pub audits: BTreeMap<String, DeviceRangeAudit>,
}

fn validate_range_bounds(min_frames: u32, max_frames: u32) -> Result<(), BufferRangeError> {
    if min_frames == 0 || max_frames == 0 {
        return Err(BufferRangeError::ZeroFrameBound);
    }
    if min_frames > max_frames {
        return Err(BufferRangeError::EmptyRange {
            min_frames,
            max_frames,
        });
    }
    Ok(())
}

fn compute_latency_ms(frames: u32, sample_rate_hz: u32) -> Result<f64, BufferRangeError> {
    if sample_rate_hz == 0 {
        return Err(BufferRangeError::InvalidSampleRate { sample_rate_hz });
    }
    Ok((f64::from(frames) * 1000.0) / f64::from(sample_rate_hz))
}

fn max_frames_for_latency(
    sample_rate_hz: u32,
    max_latency_ms: f64,
) -> Result<u32, BufferRangeError> {
    if sample_rate_hz == 0 {
        return Err(BufferRangeError::InvalidSampleRate { sample_rate_hz });
    }
    if !max_latency_ms.is_finite() || max_latency_ms <= 0.0 {
        return Err(BufferRangeError::InvalidLatencyBudget);
    }
    let raw = (max_latency_ms * f64::from(sample_rate_hz) / 1000.0).floor();
    if raw < 1.0 {
        return Err(BufferRangeError::NoCompatibleFrames);
    }
    if raw >= f64::from(u32::MAX) {
        return Ok(u32::MAX);
    }
    Ok(raw as u32)
}

fn reason_label(reason: BufferAdjustmentReason) -> &'static str {
    match reason {
        BufferAdjustmentReason::WithinRange => "在安全范围内",
        BufferAdjustmentReason::ClampedToMinimum => "钳位至最小值",
        BufferAdjustmentReason::ClampedToMaximum => "钳位至最大值",
        BufferAdjustmentReason::AlignedToStep => "按步进值对齐",
        BufferAdjustmentReason::AlignedToPowerOfTwo => "按二的幂对齐",
        BufferAdjustmentReason::SnappedToDiscrete => "吸附至离散集合",
        BufferAdjustmentReason::BoundedByLatencyBudget => "受延迟预算上限约束",
    }
}

fn nearest_by_distance(target: u32, lower: Option<u32>, upper: Option<u32>) -> Option<u32> {
    match (lower, upper) {
        (Some(lo), Some(hi)) => {
            let d_lo = target.saturating_sub(lo);
            let d_hi = hi.saturating_sub(target);
            if d_lo <= d_hi { Some(lo) } else { Some(hi) }
        }
        (Some(lo), None) => Some(lo),
        (None, Some(hi)) => Some(hi),
        (None, None) => None,
    }
}

impl CoreAudioBufferFrameRange {
    pub fn continuous(
        min_frames: u32,
        max_frames: u32,
        nominal_frames: u32,
    ) -> Result<Self, BufferRangeError> {
        validate_range_bounds(min_frames, max_frames)?;
        let clamped_nominal = nominal_frames.clamp(min_frames, max_frames);
        Ok(Self {
            min_frames,
            max_frames,
            nominal_frames: clamped_nominal,
            kind: BufferRangeKind::Continuous,
            discrete_values: BTreeSet::new(),
        })
    }

    pub fn stepped(
        min_frames: u32,
        max_frames: u32,
        step_frames: u32,
        nominal_frames: u32,
    ) -> Result<Self, BufferRangeError> {
        validate_range_bounds(min_frames, max_frames)?;
        if step_frames == 0 {
            return Err(BufferRangeError::ZeroStepSize);
        }
        let clamped_nominal = nominal_frames.clamp(min_frames, max_frames);
        Ok(Self {
            min_frames,
            max_frames,
            nominal_frames: clamped_nominal,
            kind: BufferRangeKind::Stepped { step_frames },
            discrete_values: BTreeSet::new(),
        })
    }

    pub fn power_of_two(
        min_frames: u32,
        max_frames: u32,
        nominal_frames: u32,
    ) -> Result<Self, BufferRangeError> {
        validate_range_bounds(min_frames, max_frames)?;
        let clamped_nominal = nominal_frames.clamp(min_frames, max_frames);
        let spec = Self {
            min_frames,
            max_frames,
            nominal_frames: clamped_nominal,
            kind: BufferRangeKind::PowerOfTwo,
            discrete_values: BTreeSet::new(),
        };
        if spec.lower_valid_frame(max_frames).is_none() {
            return Err(BufferRangeError::NoCompatibleFrames);
        }
        Ok(spec)
    }

    pub fn discrete(values: BTreeSet<u32>, nominal_frames: u32) -> Result<Self, BufferRangeError> {
        if values.is_empty() {
            return Err(BufferRangeError::EmptyDiscreteSet);
        }
        if values.contains(&0) {
            return Err(BufferRangeError::ZeroFrameBound);
        }
        let min_frames = match values.iter().next().copied() {
            Some(v) => v,
            None => return Err(BufferRangeError::EmptyDiscreteSet),
        };
        let max_frames = match values.iter().next_back().copied() {
            Some(v) => v,
            None => return Err(BufferRangeError::EmptyDiscreteSet),
        };
        let clamped_nominal = nominal_frames.clamp(min_frames, max_frames);
        Ok(Self {
            min_frames,
            max_frames,
            nominal_frames: clamped_nominal,
            kind: BufferRangeKind::Discrete,
            discrete_values: values,
        })
    }

    pub fn min_frames(&self) -> u32 {
        self.min_frames
    }

    pub fn max_frames(&self) -> u32 {
        self.max_frames
    }

    pub fn nominal_frames(&self) -> u32 {
        self.nominal_frames
    }

    pub fn kind(&self) -> BufferRangeKind {
        self.kind
    }

    pub fn discrete_values(&self) -> &BTreeSet<u32> {
        &self.discrete_values
    }

    pub fn is_valid_frame(&self, frames: u32) -> bool {
        if frames < self.min_frames || frames > self.max_frames {
            return false;
        }
        match self.kind {
            BufferRangeKind::Continuous => true,
            BufferRangeKind::Stepped { step_frames } => {
                (frames - self.min_frames) % step_frames == 0
            }
            BufferRangeKind::PowerOfTwo => frames.is_power_of_two(),
            BufferRangeKind::Discrete => self.discrete_values.contains(&frames),
        }
    }

    fn lower_valid_frame(&self, target: u32) -> Option<u32> {
        if target < self.min_frames {
            return None;
        }
        let capped = target.min(self.max_frames);
        match self.kind {
            BufferRangeKind::Continuous => Some(capped),
            BufferRangeKind::Stepped { step_frames } => {
                let offset = capped - self.min_frames;
                let steps = offset / step_frames;
                Some(self.min_frames + steps * step_frames)
            }
            BufferRangeKind::PowerOfTwo => {
                let mut candidate = 1u32 << (31 - capped.leading_zeros());
                while candidate >= self.min_frames {
                    if candidate <= self.max_frames {
                        return Some(candidate);
                    }
                    candidate >>= 1;
                }
                None
            }
            BufferRangeKind::Discrete => self.discrete_values.range(..=capped).next_back().copied(),
        }
    }

    fn upper_valid_frame(&self, target: u32) -> Option<u32> {
        if target > self.max_frames {
            return None;
        }
        let floored = target.max(self.min_frames);
        match self.kind {
            BufferRangeKind::Continuous => Some(floored),
            BufferRangeKind::Stepped { step_frames } => {
                let offset = floored - self.min_frames;
                let rem = offset % step_frames;
                let aligned = if rem == 0 {
                    floored
                } else {
                    floored.saturating_add(step_frames - rem)
                };
                if aligned <= self.max_frames {
                    Some(aligned)
                } else {
                    None
                }
            }
            BufferRangeKind::PowerOfTwo => {
                let candidate = floored.checked_next_power_of_two()?;
                if candidate <= self.max_frames {
                    Some(candidate)
                } else {
                    None
                }
            }
            BufferRangeKind::Discrete => self.discrete_values.range(floored..).next().copied(),
        }
    }

    fn align_within_cap(
        &self,
        target: u32,
        effective_max: u32,
        policy: BufferClampPolicy,
    ) -> Result<u32, BufferRangeError> {
        let bounded = target.min(effective_max);
        let lower = self.lower_valid_frame(bounded);
        let upper = self
            .upper_valid_frame(bounded)
            .filter(|v| *v <= effective_max);
        let picked = match policy {
            BufferClampPolicy::FloorToSafe => lower.or(upper),
            BufferClampPolicy::CeilToStable => upper.or(lower),
            BufferClampPolicy::Nearest | BufferClampPolicy::RejectOutOfRange => {
                nearest_by_distance(bounded, lower, upper)
            }
        };
        picked.ok_or(BufferRangeError::NoCompatibleFrames)
    }

    pub fn negotiate(
        &self,
        request: &BufferNegotiationRequest,
    ) -> Result<BufferNegotiationResult, BufferRangeError> {
        if request.device_id.trim().is_empty() {
            return Err(BufferRangeError::EmptyDeviceId);
        }
        if request.requested_frames == 0 {
            return Err(BufferRangeError::RequestedZeroFrames);
        }
        if request.sample_rate_hz == 0 {
            return Err(BufferRangeError::InvalidSampleRate {
                sample_rate_hz: request.sample_rate_hz,
            });
        }

        let mut reasons = BTreeSet::new();
        let mut effective_max = self.max_frames;
        if let Some(budget_ms) = request.max_latency_ms {
            let budget_cap = max_frames_for_latency(request.sample_rate_hz, budget_ms)?;
            if budget_cap < effective_max {
                effective_max = budget_cap;
            }
        }
        if effective_max < self.min_frames {
            return Err(BufferRangeError::NoCompatibleFrames);
        }

        let out_of_range =
            request.requested_frames < self.min_frames || request.requested_frames > effective_max;
        if request.clamp_policy == BufferClampPolicy::RejectOutOfRange && out_of_range {
            return Err(BufferRangeError::OutOfRange {
                requested_frames: request.requested_frames,
                min_frames: self.min_frames,
                max_frames: effective_max,
            });
        }

        let mut clamped_target = request.requested_frames;
        if clamped_target < self.min_frames {
            clamped_target = self.min_frames;
            reasons.insert(reason_label(BufferAdjustmentReason::ClampedToMinimum).to_string());
        } else if clamped_target > effective_max {
            clamped_target = effective_max;
            if effective_max < self.max_frames {
                reasons.insert(
                    reason_label(BufferAdjustmentReason::BoundedByLatencyBudget).to_string(),
                );
            } else {
                reasons.insert(reason_label(BufferAdjustmentReason::ClampedToMaximum).to_string());
            }
        }

        let selected_frames =
            self.align_within_cap(clamped_target, effective_max, request.clamp_policy)?;
        if selected_frames != clamped_target {
            let align_reason = match self.kind {
                BufferRangeKind::Continuous => BufferAdjustmentReason::WithinRange,
                BufferRangeKind::Stepped { .. } => BufferAdjustmentReason::AlignedToStep,
                BufferRangeKind::PowerOfTwo => BufferAdjustmentReason::AlignedToPowerOfTwo,
                BufferRangeKind::Discrete => BufferAdjustmentReason::SnappedToDiscrete,
            };
            reasons.insert(reason_label(align_reason).to_string());
        }
        if reasons.is_empty() {
            reasons.insert(reason_label(BufferAdjustmentReason::WithinRange).to_string());
        }

        let estimated_latency_ms = compute_latency_ms(selected_frames, request.sample_rate_hz)?;
        Ok(BufferNegotiationResult {
            device_id: request.device_id.clone(),
            requested_frames: request.requested_frames,
            selected_frames,
            estimated_latency_ms,
            was_adjusted: selected_frames != request.requested_frames,
            reasons,
        })
    }
}

pub fn negotiate_multi_device(
    devices: &BTreeMap<String, CoreAudioBufferFrameRange>,
    requested_frames: u32,
    sample_rate_hz: u32,
    clamp_policy: BufferClampPolicy,
) -> Result<MultiDeviceNegotiationReport, BufferRangeError> {
    if devices.is_empty() {
        return Err(BufferRangeError::NoDevicesProvided);
    }
    if requested_frames == 0 {
        return Err(BufferRangeError::RequestedZeroFrames);
    }
    if sample_rate_hz == 0 {
        return Err(BufferRangeError::InvalidSampleRate { sample_rate_hz });
    }

    let mut common_min = 0u32;
    let mut common_max = u32::MAX;
    for (id, spec) in devices {
        if id.trim().is_empty() {
            return Err(BufferRangeError::EmptyDeviceId);
        }
        common_min = common_min.max(spec.min_frames());
        common_max = common_max.min(spec.max_frames());
    }
    if common_min > common_max {
        return Err(BufferRangeError::EmptyCommonIntersection);
    }

    let clamped = if requested_frames < common_min {
        if clamp_policy == BufferClampPolicy::RejectOutOfRange {
            return Err(BufferRangeError::OutOfRange {
                requested_frames,
                min_frames: common_min,
                max_frames: common_max,
            });
        }
        common_min
    } else if requested_frames > common_max {
        if clamp_policy == BufferClampPolicy::RejectOutOfRange {
            return Err(BufferRangeError::OutOfRange {
                requested_frames,
                min_frames: common_min,
                max_frames: common_max,
            });
        }
        common_max
    } else {
        requested_frames
    };

    let mut audits = BTreeMap::new();
    for (id, spec) in devices {
        audits.insert(
            id.clone(),
            DeviceRangeAudit {
                device_min_frames: spec.min_frames(),
                device_max_frames: spec.max_frames(),
                common_min_frames: common_min,
                common_max_frames: common_max,
                clipped_low: spec.min_frames() < common_min,
                clipped_high: spec.max_frames() > common_max,
            },
        );
    }

    let estimated_latency_ms = compute_latency_ms(clamped, sample_rate_hz)?;
    Ok(MultiDeviceNegotiationReport {
        common_min_frames: common_min,
        common_max_frames: common_max,
        selected_frames: clamped,
        estimated_latency_ms,
        audits,
    })
}

pub fn audit_unique_device_ids(ids: &[&str]) -> Result<BTreeSet<String>, BufferRangeError> {
    let mut seen = BTreeSet::new();
    for raw in ids {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(BufferRangeError::EmptyDeviceId);
        }
        if !seen.insert(trimmed.to_string()) {
            return Err(BufferRangeError::DuplicateDeviceId {
                device_id: trimmed.to_string(),
            });
        }
    }
    Ok(seen)
}

#[cfg(test)]
mod tests;
