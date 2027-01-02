use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AsioGranularityKind {
    Fixed,
    LinearStep(u32),
    PowerOfTwo,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AsioBufferCapabilities {
    pub driver_name: String,
    pub min_samples: u32,
    pub max_samples: u32,
    pub preferred_samples: u32,
    pub granularity: AsioGranularityKind,
    pub supported_sample_rates_hz: BTreeSet<u32>,
    pub output_ready_supported: bool,
    pub input_latency_samples: u32,
    pub output_latency_samples: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AsioNegotiationMode {
    Exact,
    Nearest,
    RoundDown,
    RoundUp,
    UsePreferred,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AsioBufferRequest {
    pub requested_samples: u32,
    pub sample_rate_hz: u32,
    pub mode: AsioNegotiationMode,
    pub max_round_trip_latency_ms: Option<f64>,
    pub panel_opened_by_user: bool,
    pub allow_sample_rate_fallback: bool,
    pub fallback_sample_rate_hz: Option<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AsioNegotiationResult {
    pub driver_name: String,
    pub negotiated_samples: u32,
    pub negotiated_sample_rate_hz: u32,
    pub used_rate_fallback: bool,
    pub adjusted_from_request: bool,
    pub input_latency_samples: u32,
    pub output_latency_samples: u32,
    pub round_trip_latency_samples: u64,
    pub round_trip_latency_ms: f64,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AsioPanelChangeEvent {
    pub event_id: u64,
    pub previous_samples: u32,
    pub new_samples: u32,
    pub previous_sample_rate_hz: u32,
    pub new_sample_rate_hz: u32,
    pub reset_requested: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AsioPanelChangePlan {
    pub requires_stream_restart: bool,
    pub requires_buffer_reallocation: bool,
    pub delta_samples: i64,
    pub new_buffer_duration_ms: f64,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AsioBufferAuditReport {
    pub driver_name: String,
    pub legal_candidate_count: usize,
    pub legal_candidates: Vec<u32>,
    pub latency_table_ms: BTreeMap<u32, f64>,
    pub negotiated_result: AsioNegotiationResult,
}

#[derive(Debug, Clone, PartialEq)]
pub enum AsioBufferSpecError {
    EmptyDriverName,
    ZeroBufferBound,
    MinExceedsMax {
        min_samples: u32,
        max_samples: u32,
    },
    PreferredOutOfRange {
        preferred: u32,
        min_samples: u32,
        max_samples: u32,
    },
    ZeroLinearStep,
    FixedBoundsNotEqual {
        min_samples: u32,
        max_samples: u32,
        preferred: u32,
    },
    PreferredNotAligned {
        preferred: u32,
        min_samples: u32,
        granularity: AsioGranularityKind,
    },
    EmptySampleRateSet,
    ZeroSampleRate,
    UnsupportedSampleRate {
        sample_rate_hz: u32,
    },
    InvalidFallbackSampleRate {
        fallback_hz: u32,
    },
    InvalidLatencyBudget {
        value_ms: f64,
    },
    RequestedZeroSamples,
    RequestedOutOfRange {
        requested: u32,
        min_samples: u32,
        max_samples: u32,
    },
    RequestedNotAligned {
        requested: u32,
        granularity: AsioGranularityKind,
    },
    LatencyBudgetExceeded {
        actual_ms: f64,
        budget_ms: f64,
    },
    NoLegalCandidateInRange,
    InvalidPanelChangeSize {
        samples: u32,
    },
    ZeroCandidateLimit,
}

impl fmt::Display for AsioBufferSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyDriverName => write!(f, "ASIO 驱动名称不能为空"),
            Self::ZeroBufferBound => write!(f, "ASIO 缓冲区最小或最大采样数不能为零"),
            Self::MinExceedsMax {
                min_samples,
                max_samples,
            } => {
                write!(f, "最小缓冲区大小 {min_samples} 大于最大值 {max_samples}")
            }
            Self::PreferredOutOfRange {
                preferred,
                min_samples,
                max_samples,
            } => {
                write!(
                    f,
                    "首选缓冲区大小 {preferred} 超出合法区间 [{min_samples}, {max_samples}]"
                )
            }
            Self::ZeroLinearStep => write!(f, "线性步进粒度不能为零"),
            Self::FixedBoundsNotEqual {
                min_samples,
                max_samples,
                preferred,
            } => {
                write!(
                    f,
                    "固定粒度模式下最小 {min_samples}、最大 {max_samples} 与首选 {preferred} 必须相等"
                )
            }
            Self::PreferredNotAligned {
                preferred,
                min_samples,
                granularity,
            } => {
                write!(
                    f,
                    "首选缓冲区大小 {preferred} 未按起点 {min_samples} 与粒度 {granularity:?} 对齐"
                )
            }
            Self::EmptySampleRateSet => write!(f, "驱动支持的采样率集合不能为空"),
            Self::ZeroSampleRate => write!(f, "采样率不能为零"),
            Self::UnsupportedSampleRate { sample_rate_hz } => {
                write!(f, "驱动不支持采样率 {sample_rate_hz} 赫兹")
            }
            Self::InvalidFallbackSampleRate { fallback_hz } => {
                write!(f, "回退采样率 {fallback_hz} 赫兹不被驱动支持")
            }
            Self::InvalidLatencyBudget { value_ms } => {
                write!(f, "最大往返延迟预算 {value_ms} 毫秒非法")
            }
            Self::RequestedZeroSamples => write!(f, "请求的缓冲区采样数不能为零"),
            Self::RequestedOutOfRange {
                requested,
                min_samples,
                max_samples,
            } => {
                write!(
                    f,
                    "请求的缓冲区大小 {requested} 超出范围 [{min_samples}, {max_samples}]"
                )
            }
            Self::RequestedNotAligned {
                requested,
                granularity,
            } => {
                write!(
                    f,
                    "请求的缓冲区大小 {requested} 未符合粒度 {granularity:?} 约束"
                )
            }
            Self::LatencyBudgetExceeded {
                actual_ms,
                budget_ms,
            } => {
                write!(
                    f,
                    "协商后的往返延迟 {actual_ms:.3} 毫秒超过上限 {budget_ms:.3} 毫秒"
                )
            }
            Self::NoLegalCandidateInRange => write!(f, "驱动范围内不存在合法的缓冲区候选值"),
            Self::InvalidPanelChangeSize { samples } => {
                write!(f, "控制面板变更事件中的缓冲区大小 {samples} 不合法")
            }
            Self::ZeroCandidateLimit => write!(f, "枚举合法候选值的上限数量不能为零"),
        }
    }
}

impl std::error::Error for AsioBufferSpecError {}

pub fn validate_capabilities(caps: &AsioBufferCapabilities) -> Result<(), AsioBufferSpecError> {
    if caps.driver_name.trim().is_empty() {
        return Err(AsioBufferSpecError::EmptyDriverName);
    }
    if caps.min_samples == 0 || caps.max_samples == 0 {
        return Err(AsioBufferSpecError::ZeroBufferBound);
    }
    if caps.min_samples > caps.max_samples {
        return Err(AsioBufferSpecError::MinExceedsMax {
            min_samples: caps.min_samples,
            max_samples: caps.max_samples,
        });
    }
    if caps.preferred_samples < caps.min_samples || caps.preferred_samples > caps.max_samples {
        return Err(AsioBufferSpecError::PreferredOutOfRange {
            preferred: caps.preferred_samples,
            min_samples: caps.min_samples,
            max_samples: caps.max_samples,
        });
    }
    match caps.granularity {
        AsioGranularityKind::Fixed => {
            if caps.min_samples != caps.max_samples || caps.preferred_samples != caps.min_samples {
                return Err(AsioBufferSpecError::FixedBoundsNotEqual {
                    min_samples: caps.min_samples,
                    max_samples: caps.max_samples,
                    preferred: caps.preferred_samples,
                });
            }
        }
        AsioGranularityKind::LinearStep(step) => {
            if step == 0 {
                return Err(AsioBufferSpecError::ZeroLinearStep);
            }
            if !caps
                .preferred_samples
                .wrapping_sub(caps.min_samples)
                .is_multiple_of(step)
            {
                return Err(AsioBufferSpecError::PreferredNotAligned {
                    preferred: caps.preferred_samples,
                    min_samples: caps.min_samples,
                    granularity: caps.granularity,
                });
            }
        }
        AsioGranularityKind::PowerOfTwo => {
            if !caps.preferred_samples.is_power_of_two() {
                return Err(AsioBufferSpecError::PreferredNotAligned {
                    preferred: caps.preferred_samples,
                    min_samples: caps.min_samples,
                    granularity: caps.granularity,
                });
            }
        }
    }
    if caps.supported_sample_rates_hz.is_empty() {
        return Err(AsioBufferSpecError::EmptySampleRateSet);
    }
    if caps.supported_sample_rates_hz.contains(&0) {
        return Err(AsioBufferSpecError::ZeroSampleRate);
    }
    Ok(())
}

pub fn is_legal_buffer_size(caps: &AsioBufferCapabilities, samples: u32) -> bool {
    if samples < caps.min_samples || samples > caps.max_samples || samples == 0 {
        return false;
    }
    match caps.granularity {
        AsioGranularityKind::Fixed => samples == caps.preferred_samples,
        AsioGranularityKind::LinearStep(step) => {
            step > 0 && (samples - caps.min_samples).is_multiple_of(step)
        }
        AsioGranularityKind::PowerOfTwo => samples.is_power_of_two(),
    }
}

pub fn enumerate_legal_sizes(
    caps: &AsioBufferCapabilities,
    limit: usize,
) -> Result<Vec<u32>, AsioBufferSpecError> {
    validate_capabilities(caps)?;
    if limit == 0 {
        return Err(AsioBufferSpecError::ZeroCandidateLimit);
    }
    let mut out = Vec::new();
    match caps.granularity {
        AsioGranularityKind::Fixed => {
            out.push(caps.preferred_samples);
        }
        AsioGranularityKind::LinearStep(step) => {
            let mut cur = caps.min_samples;
            while cur <= caps.max_samples && out.len() < limit {
                out.push(cur);
                match cur.checked_add(step) {
                    Some(next) if next > cur => cur = next,
                    _ => break,
                }
            }
        }
        AsioGranularityKind::PowerOfTwo => {
            let mut cur = caps.min_samples.checked_next_power_of_two().unwrap_or(0);
            while cur != 0 && cur <= caps.max_samples && out.len() < limit {
                out.push(cur);
                match cur.checked_mul(2) {
                    Some(next) if next > cur => cur = next,
                    _ => break,
                }
            }
        }
    }
    if out.is_empty() {
        return Err(AsioBufferSpecError::NoLegalCandidateInRange);
    }
    Ok(out)
}

pub fn compute_buffer_duration_ms(
    samples: u32,
    sample_rate_hz: u32,
) -> Result<f64, AsioBufferSpecError> {
    if sample_rate_hz == 0 {
        return Err(AsioBufferSpecError::ZeroSampleRate);
    }
    Ok((f64::from(samples) * 1000.0) / f64::from(sample_rate_hz))
}

pub fn compute_round_trip_latency_samples(
    caps: &AsioBufferCapabilities,
    buffer_samples: u32,
) -> u64 {
    let base = u64::from(caps.input_latency_samples)
        .saturating_add(u64::from(caps.output_latency_samples));
    let io_buf = u64::from(buffer_samples).saturating_mul(2);
    if caps.output_ready_supported {
        base.saturating_add(u64::from(buffer_samples))
    } else {
        base.saturating_add(io_buf)
    }
}

fn negotiate_sample_rate(
    caps: &AsioBufferCapabilities,
    req: &AsioBufferRequest,
) -> Result<(u32, bool), AsioBufferSpecError> {
    if req.sample_rate_hz == 0 {
        return Err(AsioBufferSpecError::ZeroSampleRate);
    }
    if caps.supported_sample_rates_hz.contains(&req.sample_rate_hz) {
        return Ok((req.sample_rate_hz, false));
    }
    if !req.allow_sample_rate_fallback {
        return Err(AsioBufferSpecError::UnsupportedSampleRate {
            sample_rate_hz: req.sample_rate_hz,
        });
    }
    if let Some(fb) = req.fallback_sample_rate_hz {
        if fb == 0 || !caps.supported_sample_rates_hz.contains(&fb) {
            return Err(AsioBufferSpecError::InvalidFallbackSampleRate { fallback_hz: fb });
        }
        return Ok((fb, true));
    }
    if let Some(&first_rate) = caps.supported_sample_rates_hz.iter().next() {
        return Ok((first_rate, true));
    }
    Err(AsioBufferSpecError::EmptySampleRateSet)
}

fn pick_neighbor_size(
    caps: &AsioBufferCapabilities,
    requested: u32,
    mode: AsioNegotiationMode,
) -> Result<u32, AsioBufferSpecError> {
    if is_legal_buffer_size(caps, requested) {
        return Ok(requested);
    }
    let clamped = requested.clamp(caps.min_samples, caps.max_samples);
    let (lower, upper) = match caps.granularity {
        AsioGranularityKind::Fixed => (caps.preferred_samples, caps.preferred_samples),
        AsioGranularityKind::LinearStep(step) => {
            let offset = clamped - caps.min_samples;
            let rem = offset % step;
            let lo = clamped - rem;
            let hi = if rem == 0 {
                lo
            } else {
                lo.saturating_add(step)
            };
            let hi_opt = if hi <= caps.max_samples { hi } else { lo };
            (lo, hi_opt)
        }
        AsioGranularityKind::PowerOfTwo => {
            let lo_pow = if clamped.is_power_of_two() {
                clamped
            } else {
                1u32 << (31 - clamped.leading_zeros())
            };
            let lo = if lo_pow >= caps.min_samples {
                lo_pow
            } else {
                caps.min_samples.checked_next_power_of_two().unwrap_or(0)
            };
            let hi_pow = clamped.checked_next_power_of_two().unwrap_or(0);
            let hi = if hi_pow != 0 && hi_pow <= caps.max_samples {
                hi_pow
            } else {
                lo
            };
            if lo == 0 || lo > caps.max_samples {
                return Err(AsioBufferSpecError::NoLegalCandidateInRange);
            }
            (lo, hi)
        }
    };

    if requested < caps.min_samples {
        return match mode {
            AsioNegotiationMode::RoundDown => Err(AsioBufferSpecError::RequestedOutOfRange {
                requested,
                min_samples: caps.min_samples,
                max_samples: caps.max_samples,
            }),
            AsioNegotiationMode::Nearest | AsioNegotiationMode::RoundUp => Ok(lower),
            AsioNegotiationMode::Exact | AsioNegotiationMode::UsePreferred => {
                Ok(caps.preferred_samples)
            }
        };
    }

    if requested > caps.max_samples {
        return match mode {
            AsioNegotiationMode::RoundUp => Err(AsioBufferSpecError::RequestedOutOfRange {
                requested,
                min_samples: caps.min_samples,
                max_samples: caps.max_samples,
            }),
            AsioNegotiationMode::Nearest | AsioNegotiationMode::RoundDown => Ok(upper),
            AsioNegotiationMode::Exact | AsioNegotiationMode::UsePreferred => {
                Ok(caps.preferred_samples)
            }
        };
    }

    match mode {
        AsioNegotiationMode::RoundDown => Ok(lower),
        AsioNegotiationMode::RoundUp => Ok(upper),
        AsioNegotiationMode::Nearest => {
            let dist_lo = clamped.saturating_sub(lower);
            let dist_hi = upper.saturating_sub(clamped);
            if dist_lo <= dist_hi {
                Ok(lower)
            } else {
                Ok(upper)
            }
        }
        AsioNegotiationMode::Exact | AsioNegotiationMode::UsePreferred => {
            Ok(caps.preferred_samples)
        }
    }
}

pub fn negotiate_buffer_size(
    caps: &AsioBufferCapabilities,
    req: &AsioBufferRequest,
) -> Result<AsioNegotiationResult, AsioBufferSpecError> {
    validate_capabilities(caps)?;
    if req.requested_samples == 0 && req.mode != AsioNegotiationMode::UsePreferred {
        return Err(AsioBufferSpecError::RequestedZeroSamples);
    }
    if let Some(budget) = req.max_round_trip_latency_ms
        && (!budget.is_finite() || budget <= 0.0)
    {
        return Err(AsioBufferSpecError::InvalidLatencyBudget { value_ms: budget });
    }
    let (negotiated_sample_rate_hz, used_rate_fallback) = negotiate_sample_rate(caps, req)?;
    let negotiated_samples = match req.mode {
        AsioNegotiationMode::UsePreferred => caps.preferred_samples,
        AsioNegotiationMode::Exact => {
            if req.requested_samples < caps.min_samples || req.requested_samples > caps.max_samples
            {
                return Err(AsioBufferSpecError::RequestedOutOfRange {
                    requested: req.requested_samples,
                    min_samples: caps.min_samples,
                    max_samples: caps.max_samples,
                });
            }
            if !is_legal_buffer_size(caps, req.requested_samples) {
                return Err(AsioBufferSpecError::RequestedNotAligned {
                    requested: req.requested_samples,
                    granularity: caps.granularity,
                });
            }
            req.requested_samples
        }
        AsioNegotiationMode::Nearest
        | AsioNegotiationMode::RoundDown
        | AsioNegotiationMode::RoundUp => {
            pick_neighbor_size(caps, req.requested_samples, req.mode)?
        }
    };

    let round_trip_latency_samples = compute_round_trip_latency_samples(caps, negotiated_samples);
    let round_trip_latency_ms =
        (round_trip_latency_samples as f64 * 1000.0) / f64::from(negotiated_sample_rate_hz);

    if let Some(budget_ms) = req.max_round_trip_latency_ms
        && round_trip_latency_ms > budget_ms
    {
        return Err(AsioBufferSpecError::LatencyBudgetExceeded {
            actual_ms: round_trip_latency_ms,
            budget_ms,
        });
    }

    let mut warnings = Vec::new();
    let adjusted_from_request = negotiated_samples != req.requested_samples;
    if adjusted_from_request {
        warnings.push(format!(
            "缓冲区采样数已由 {} 调整为 {}",
            req.requested_samples, negotiated_samples
        ));
    }
    if used_rate_fallback {
        warnings.push(format!(
            "采样率已由 {} 赫兹回退为 {} 赫兹",
            req.sample_rate_hz, negotiated_sample_rate_hz
        ));
    }
    if req.panel_opened_by_user {
        warnings.push(String::from("控制面板已打开，确认后可能需要重新启动音频流"));
    }

    Ok(AsioNegotiationResult {
        driver_name: caps.driver_name.clone(),
        negotiated_samples,
        negotiated_sample_rate_hz,
        used_rate_fallback,
        adjusted_from_request,
        input_latency_samples: caps.input_latency_samples,
        output_latency_samples: caps.output_latency_samples,
        round_trip_latency_samples,
        round_trip_latency_ms,
        warnings,
    })
}

pub fn plan_panel_change(
    caps: &AsioBufferCapabilities,
    event: &AsioPanelChangeEvent,
) -> Result<AsioPanelChangePlan, AsioBufferSpecError> {
    validate_capabilities(caps)?;
    if !is_legal_buffer_size(caps, event.new_samples) {
        return Err(AsioBufferSpecError::InvalidPanelChangeSize {
            samples: event.new_samples,
        });
    }
    if event.new_sample_rate_hz == 0 {
        return Err(AsioBufferSpecError::ZeroSampleRate);
    }
    if !caps
        .supported_sample_rates_hz
        .contains(&event.new_sample_rate_hz)
    {
        return Err(AsioBufferSpecError::UnsupportedSampleRate {
            sample_rate_hz: event.new_sample_rate_hz,
        });
    }
    let size_changed = event.previous_samples != event.new_samples;
    let rate_changed = event.previous_sample_rate_hz != event.new_sample_rate_hz;
    let requires_buffer_reallocation = size_changed || event.reset_requested;
    let requires_stream_restart = size_changed || rate_changed || event.reset_requested;
    let delta_samples = i64::from(event.new_samples) - i64::from(event.previous_samples);
    let new_buffer_duration_ms =
        compute_buffer_duration_ms(event.new_samples, event.new_sample_rate_hz)?;

    let mut warnings = Vec::new();
    if rate_changed {
        warnings.push(format!(
            "驱动采样率已由 {} 赫兹变更为 {} 赫兹，需重建重采样器与时钟",
            event.previous_sample_rate_hz, event.new_sample_rate_hz
        ));
    }
    if size_changed {
        warnings.push(format!(
            "驱动缓冲区大小已由 {} 变更为 {}，需重新分配实时回调缓冲",
            event.previous_samples, event.new_samples
        ));
    }
    if event.reset_requested {
        warnings.push(String::from("驱动已发出复位请求，需执行完整流重启"));
    }

    Ok(AsioPanelChangePlan {
        requires_stream_restart,
        requires_buffer_reallocation,
        delta_samples,
        new_buffer_duration_ms,
        warnings,
    })
}

pub fn audit_driver_buffer_spec(
    caps: &AsioBufferCapabilities,
    req: &AsioBufferRequest,
    max_candidates: usize,
) -> Result<AsioBufferAuditReport, AsioBufferSpecError> {
    let legal_candidates = enumerate_legal_sizes(caps, max_candidates)?;
    let negotiated_result = negotiate_buffer_size(caps, req)?;
    let mut latency_table_ms = BTreeMap::new();
    for &size in &legal_candidates {
        let rt_samples = compute_round_trip_latency_samples(caps, size);
        let rt_ms =
            (rt_samples as f64 * 1000.0) / f64::from(negotiated_result.negotiated_sample_rate_hz);
        latency_table_ms.insert(size, rt_ms);
    }
    Ok(AsioBufferAuditReport {
        driver_name: caps.driver_name.clone(),
        legal_candidate_count: legal_candidates.len(),
        legal_candidates,
        latency_table_ms,
        negotiated_result,
    })
}

#[cfg(test)]
mod tests;
