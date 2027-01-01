use std::collections::BTreeSet;
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BypassLatencyError {
    InvalidSampleRate(u32),
    InvalidMaxLatency,
    InvalidFadeLimit,
    InvalidFadeDurationMs,
    InvalidPhaseTolerance,
    EmptySlotId,
    DuplicateSlotId(String),
    SlotLatencyExceeded(String, u64, u64),
    ChainLatencyExceeded(u64, u64),
    InvalidPhaseShift,
    InvalidGainValue,
    FadeOutOfRange(u32, u32),
    FadeProgressOutOfRange,
    TailDrainDisabled(String),
    PhaseMismatchExceeded(String),
    SampleOffsetOverflow,
}

impl fmt::Display for BypassLatencyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(rate) => write!(f, "采样率无效：{rate}"),
            Self::InvalidMaxLatency => f.write_str("最大延迟预算必须大于零"),
            Self::InvalidFadeLimit => f.write_str("最大淡入淡出采样数必须大于零"),
            Self::InvalidFadeDurationMs => f.write_str("默认淡入淡出毫秒数必须为有限且非负"),
            Self::InvalidPhaseTolerance => f.write_str("相位容差角度必须位于零至一百八十度之间"),
            Self::EmptySlotId => f.write_str("插件槽位标识不能为空"),
            Self::DuplicateSlotId(id) => write!(f, "插件槽位标识重复：{id}"),
            Self::SlotLatencyExceeded(id, actual, limit) => {
                write!(f, "插件槽位 {id} 延迟 {actual} 超过上限 {limit}")
            }
            Self::ChainLatencyExceeded(actual, limit) => {
                write!(f, "插件链总延迟 {actual} 超过上限 {limit}")
            }
            Self::InvalidPhaseShift => f.write_str("相位偏移角度必须为有限数值"),
            Self::InvalidGainValue => f.write_str("干湿增益必须为有限且非负"),
            Self::FadeOutOfRange(actual, limit) => {
                write!(f, "淡入淡出采样数 {actual} 超过上限 {limit}")
            }
            Self::FadeProgressOutOfRange => f.write_str("淡入淡出进度必须位于零至一之间"),
            Self::TailDrainDisabled(id) => write!(f, "插件槽位 {id} 未启用尾音排空策略"),
            Self::PhaseMismatchExceeded(id) => {
                write!(f, "插件槽位 {id} 相位差超出无缝旁通容差")
            }
            Self::SampleOffsetOverflow => f.write_str("采样时间轴偏移发生溢出"),
        }
    }
}

impl Error for BypassLatencyError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BypassMode {
    HardCut,
    Crossfade,
    TailDrain,
    PhaseLockedCrossfade,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhasePolarity {
    Normal,
    Inverted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FadeCurve {
    Linear,
    EqualPower,
    SCurve,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BypassPolicyConfig {
    pub sample_rate_hz: u32,
    pub max_chain_latency_samples: u64,
    pub max_fade_samples: u32,
    pub default_fade_ms: f64,
    pub default_fade_curve: FadeCurve,
    pub phase_tolerance_deg: f64,
    pub allow_tail_drain: bool,
}

impl Default for BypassPolicyConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000,
            max_chain_latency_samples: 192_000,
            max_fade_samples: 8_192,
            default_fade_ms: 5.0,
            default_fade_curve: FadeCurve::EqualPower,
            phase_tolerance_deg: 15.0,
            allow_tail_drain: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PluginSlotSpec {
    pub slot_id: String,
    pub latency_samples: u64,
    pub polarity: PhasePolarity,
    pub phase_shift_deg: f64,
    pub bypass_mode: BypassMode,
    pub active: bool,
    pub tail_samples: u64,
    pub dry_gain: f64,
    pub wet_gain: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SlotAlignmentPlan {
    pub slot_id: String,
    pub active: bool,
    pub effective_latency_samples: u64,
    pub bypass_delay_samples: u64,
    pub crossfade_samples: u32,
    pub fade_curve: FadeCurve,
    pub polarity: PhasePolarity,
    pub residual_phase_deg: f64,
    pub tail_drain_samples: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChainAlignmentPlan {
    pub total_latency_samples: u64,
    pub parallel_dry_delay_samples: u64,
    pub max_phase_mismatch_deg: f64,
    pub requires_pdc_recalc: bool,
    pub slots: Vec<SlotAlignmentPlan>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossfadeFrame {
    pub dry_gain: f64,
    pub wet_gain: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChainBypassTransition {
    pub slot_id: String,
    pub from_active: bool,
    pub to_active: bool,
    pub mode: BypassMode,
    pub fade_samples: u32,
    pub curve: FadeCurve,
    pub start_sample: u64,
    pub end_sample: u64,
    pub tail_drain_samples: u64,
}

pub fn validate_policy(policy: &BypassPolicyConfig) -> Result<(), BypassLatencyError> {
    if policy.sample_rate_hz < 8_000 || policy.sample_rate_hz > 768_000 {
        return Err(BypassLatencyError::InvalidSampleRate(policy.sample_rate_hz));
    }
    if policy.max_chain_latency_samples == 0 {
        return Err(BypassLatencyError::InvalidMaxLatency);
    }
    if policy.max_fade_samples == 0 {
        return Err(BypassLatencyError::InvalidFadeLimit);
    }
    if !policy.default_fade_ms.is_finite() || policy.default_fade_ms < 0.0 {
        return Err(BypassLatencyError::InvalidFadeDurationMs);
    }
    if !policy.phase_tolerance_deg.is_finite()
        || policy.phase_tolerance_deg < 0.0
        || policy.phase_tolerance_deg > 180.0
    {
        return Err(BypassLatencyError::InvalidPhaseTolerance);
    }
    Ok(())
}

pub fn validate_slot(
    policy: &BypassPolicyConfig,
    slot: &PluginSlotSpec,
) -> Result<(), BypassLatencyError> {
    if slot.slot_id.trim().is_empty() {
        return Err(BypassLatencyError::EmptySlotId);
    }
    if slot.latency_samples > policy.max_chain_latency_samples {
        return Err(BypassLatencyError::SlotLatencyExceeded(
            slot.slot_id.clone(),
            slot.latency_samples,
            policy.max_chain_latency_samples,
        ));
    }
    if !slot.phase_shift_deg.is_finite() {
        return Err(BypassLatencyError::InvalidPhaseShift);
    }
    if !slot.dry_gain.is_finite()
        || slot.dry_gain < 0.0
        || !slot.wet_gain.is_finite()
        || slot.wet_gain < 0.0
    {
        return Err(BypassLatencyError::InvalidGainValue);
    }
    if slot.bypass_mode == BypassMode::TailDrain && !policy.allow_tail_drain {
        return Err(BypassLatencyError::TailDrainDisabled(slot.slot_id.clone()));
    }
    Ok(())
}

pub fn ms_to_samples(sample_rate_hz: u32, duration_ms: f64) -> Result<u32, BypassLatencyError> {
    if sample_rate_hz < 8_000 || sample_rate_hz > 768_000 {
        return Err(BypassLatencyError::InvalidSampleRate(sample_rate_hz));
    }
    if !duration_ms.is_finite() || duration_ms < 0.0 {
        return Err(BypassLatencyError::InvalidFadeDurationMs);
    }
    let raw = (f64::from(sample_rate_hz) * duration_ms / 1000.0).round();
    if raw > f64::from(u32::MAX) {
        return Err(BypassLatencyError::SampleOffsetOverflow);
    }
    Ok(raw as u32)
}

pub fn normalize_phase_deg(deg: f64) -> Result<f64, BypassLatencyError> {
    if !deg.is_finite() {
        return Err(BypassLatencyError::InvalidPhaseShift);
    }
    let mut wrapped = deg % 360.0;
    if wrapped > 180.0 {
        wrapped -= 360.0;
    } else if wrapped < -180.0 {
        wrapped += 360.0;
    }
    Ok(wrapped)
}

pub fn compute_fade_gains(
    curve: FadeCurve,
    progress: f64,
) -> Result<CrossfadeFrame, BypassLatencyError> {
    if !progress.is_finite() || !(0.0..=1.0).contains(&progress) {
        return Err(BypassLatencyError::FadeProgressOutOfRange);
    }
    let frame = match curve {
        FadeCurve::Linear => CrossfadeFrame {
            dry_gain: 1.0 - progress,
            wet_gain: progress,
        },
        FadeCurve::EqualPower => {
            let angle = progress * std::f64::consts::FRAC_PI_2;
            CrossfadeFrame {
                dry_gain: angle.cos(),
                wet_gain: angle.sin(),
            }
        }
        FadeCurve::SCurve => {
            let smooth = progress * progress * (3.0 - 2.0 * progress);
            CrossfadeFrame {
                dry_gain: 1.0 - smooth,
                wet_gain: smooth,
            }
        }
    };
    Ok(frame)
}

pub fn build_chain_alignment_plan(
    policy: &BypassPolicyConfig,
    slots: &[PluginSlotSpec],
) -> Result<ChainAlignmentPlan, BypassLatencyError> {
    validate_policy(policy)?;
    let default_fade = ms_to_samples(policy.sample_rate_hz, policy.default_fade_ms)?;
    if default_fade > policy.max_fade_samples {
        return Err(BypassLatencyError::FadeOutOfRange(
            default_fade,
            policy.max_fade_samples,
        ));
    }

    let mut seen_ids = BTreeSet::new();
    let mut total_latency_samples: u64 = 0;
    let mut max_phase_mismatch_deg: f64 = 0.0;
    let mut requires_pdc_recalc = false;
    let mut slot_plans = Vec::with_capacity(slots.len());

    for slot in slots {
        validate_slot(policy, slot)?;
        if !seen_ids.insert(slot.slot_id.as_str()) {
            return Err(BypassLatencyError::DuplicateSlotId(slot.slot_id.clone()));
        }

        let polarity_offset = match slot.polarity {
            PhasePolarity::Normal => 0.0,
            PhasePolarity::Inverted => 180.0,
        };
        let residual_phase_deg = normalize_phase_deg(slot.phase_shift_deg + polarity_offset)?;
        let abs_phase = residual_phase_deg.abs();

        if slot.bypass_mode == BypassMode::PhaseLockedCrossfade
            && abs_phase > policy.phase_tolerance_deg
        {
            return Err(BypassLatencyError::PhaseMismatchExceeded(
                slot.slot_id.clone(),
            ));
        }
        if abs_phase > max_phase_mismatch_deg {
            max_phase_mismatch_deg = abs_phase;
        }

        let effective_latency_samples = slot.latency_samples;
        if effective_latency_samples > 0 {
            requires_pdc_recalc = true;
        }
        total_latency_samples = total_latency_samples
            .checked_add(effective_latency_samples)
            .ok_or(BypassLatencyError::SampleOffsetOverflow)?;
        if total_latency_samples > policy.max_chain_latency_samples {
            return Err(BypassLatencyError::ChainLatencyExceeded(
                total_latency_samples,
                policy.max_chain_latency_samples,
            ));
        }

        let crossfade_samples = match slot.bypass_mode {
            BypassMode::HardCut => 0,
            BypassMode::Crossfade | BypassMode::TailDrain | BypassMode::PhaseLockedCrossfade => {
                default_fade
            }
        };
        let tail_drain_samples = if slot.bypass_mode == BypassMode::TailDrain && !slot.active {
            slot.tail_samples
        } else {
            0
        };

        slot_plans.push(SlotAlignmentPlan {
            slot_id: slot.slot_id.clone(),
            active: slot.active,
            effective_latency_samples,
            bypass_delay_samples: slot.latency_samples,
            crossfade_samples,
            fade_curve: policy.default_fade_curve,
            polarity: slot.polarity,
            residual_phase_deg,
            tail_drain_samples,
        });
    }

    Ok(ChainAlignmentPlan {
        total_latency_samples,
        parallel_dry_delay_samples: total_latency_samples,
        max_phase_mismatch_deg,
        requires_pdc_recalc,
        slots: slot_plans,
    })
}

pub fn plan_bypass_transition(
    policy: &BypassPolicyConfig,
    slot: &PluginSlotSpec,
    target_active: bool,
    current_sample: u64,
    override_fade_samples: Option<u32>,
) -> Result<ChainBypassTransition, BypassLatencyError> {
    validate_policy(policy)?;
    validate_slot(policy, slot)?;

    let fade_samples = match slot.bypass_mode {
        BypassMode::HardCut => 0,
        BypassMode::Crossfade | BypassMode::TailDrain | BypassMode::PhaseLockedCrossfade => {
            match override_fade_samples {
                Some(v) => v,
                None => ms_to_samples(policy.sample_rate_hz, policy.default_fade_ms)?,
            }
        }
    };
    if fade_samples > policy.max_fade_samples {
        return Err(BypassLatencyError::FadeOutOfRange(
            fade_samples,
            policy.max_fade_samples,
        ));
    }

    let polarity_offset = match slot.polarity {
        PhasePolarity::Normal => 0.0,
        PhasePolarity::Inverted => 180.0,
    };
    let residual_phase = normalize_phase_deg(slot.phase_shift_deg + polarity_offset)?;
    if slot.bypass_mode == BypassMode::PhaseLockedCrossfade
        && residual_phase.abs() > policy.phase_tolerance_deg
    {
        return Err(BypassLatencyError::PhaseMismatchExceeded(
            slot.slot_id.clone(),
        ));
    }

    let tail_drain_samples =
        if slot.bypass_mode == BypassMode::TailDrain && slot.active && !target_active {
            slot.tail_samples
        } else {
            0
        };

    let end_sample = current_sample
        .checked_add(u64::from(fade_samples))
        .and_then(|v| v.checked_add(tail_drain_samples))
        .ok_or(BypassLatencyError::SampleOffsetOverflow)?;

    Ok(ChainBypassTransition {
        slot_id: slot.slot_id.clone(),
        from_active: slot.active,
        to_active: target_active,
        mode: slot.bypass_mode,
        fade_samples,
        curve: policy.default_fade_curve,
        start_sample: current_sample,
        end_sample,
        tail_drain_samples,
    })
}

pub fn plan_parallel_dry_delay(
    policy: &BypassPolicyConfig,
    slots: &[PluginSlotSpec],
) -> Result<u64, BypassLatencyError> {
    let plan = build_chain_alignment_plan(policy, slots)?;
    Ok(plan.parallel_dry_delay_samples)
}

#[cfg(test)]
mod tests;
