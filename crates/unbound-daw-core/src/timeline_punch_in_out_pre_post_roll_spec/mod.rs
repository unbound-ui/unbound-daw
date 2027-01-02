use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MAX_TIME_SIG_NUMERATOR: u16 = 64;
const MAX_TIME_SIG_DENOMINATOR: u16 = 32;
const QUARTER_NOTE_DENOMINATOR: u128 = 4;
const BPM_MILLIES_PER_MINUTE: u128 = 60_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RollStackMode {
    Additive,
    MaxOfPreRollAndCountIn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GatePhase {
    Outside,
    PreRoll,
    CountIn,
    PunchRecord,
    PostRoll,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignature {
    pub numerator: u16,
    pub denominator: u16,
}

impl TimeSignature {
    pub fn validate(&self) -> Result<(), PunchRollError> {
        let valid_num = self.numerator >= 1 && self.numerator <= MAX_TIME_SIG_NUMERATOR;
        let valid_den = self.denominator >= 1
            && self.denominator <= MAX_TIME_SIG_DENOMINATOR
            && self.denominator.is_power_of_two();
        if !valid_num || !valid_den {
            return Err(PunchRollError::InvalidTimeSignature {
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PunchRollConfig {
    pub enabled: bool,
    pub punch_in_samples: u64,
    pub punch_out_samples: u64,
    pub pre_roll_samples: u64,
    pub post_roll_samples: u64,
    pub count_in_bars: u32,
    pub tempo_bpm_millies: u32,
    pub sample_rate_hz: u32,
    pub time_signature: TimeSignature,
    pub stack_mode: RollStackMode,
    pub timeline_end_samples: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RollWindowPlan {
    pub pre_roll_samples: u64,
    pub count_in_samples: u64,
    pub raw_lead_in_samples: u64,
    pub effective_lead_in_samples: u64,
    pub raw_transport_start_signed: i128,
    pub transport_start_samples: u64,
    pub pre_roll_clamped_samples: u64,
    pub pre_roll_start_samples: u64,
    pub count_in_start_samples: u64,
    pub punch_in_samples: u64,
    pub punch_out_samples: u64,
    pub post_roll_end_samples: u64,
    pub post_roll_clamped_samples: u64,
    pub total_transport_samples: u64,
    pub stack_mode: RollStackMode,
}

impl RollWindowPlan {
    pub fn is_recording_active(&self, position_samples: u64) -> bool {
        position_samples >= self.punch_in_samples && position_samples < self.punch_out_samples
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GateWindowRequest {
    pub track_id: String,
    pub armed: bool,
    pub gate_open_samples: u64,
    pub gate_close_samples: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackGateVerdict {
    pub track_id: String,
    pub aligned_open_samples: u64,
    pub aligned_close_samples: u64,
    pub phase_at_open: GatePhase,
    pub active_during_punch: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PunchRollError {
    Disabled,
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidTempo {
        tempo_bpm_millies: u32,
    },
    InvalidTimeSignature {
        numerator: u16,
        denominator: u16,
    },
    InvalidPunchOrder {
        punch_in: u64,
        punch_out: u64,
    },
    ZeroLengthPunch {
        position: u64,
    },
    TimelineBoundaryExceeded {
        value: u64,
        limit: u64,
    },
    ArithmeticOverflow,
    EmptyTrackId,
    DuplicateTrackId {
        track_id: String,
    },
    InvalidGateOrder {
        track_id: String,
        open: u64,
        close: u64,
    },
    UnarmedTrackWithGate {
        track_id: String,
    },
    GateOutsidePunchWindow {
        track_id: String,
        open: u64,
        close: u64,
        punch_in: u64,
        punch_out: u64,
    },
}

impl fmt::Display for PunchRollError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Disabled => write!(f, "自动穿插录音功能未启用"),
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率无效：{sample_rate_hz} Hz，必须大于 0")
            }
            Self::InvalidTempo { tempo_bpm_millies } => {
                write!(f, "速度值无效：{tempo_bpm_millies} 毫拍/分，必须大于 0")
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => write!(
                f,
                "拍号无效：{numerator}/{denominator}，分子须在 1..=64 且分母须为 1..=32 的 2 的幂"
            ),
            Self::InvalidPunchOrder {
                punch_in,
                punch_out,
            } => write!(
                f,
                "切入切出点顺序非法：切入点 {punch_in} 大于切出点 {punch_out}"
            ),
            Self::ZeroLengthPunch { position } => {
                write!(f, "穿插录音区间长度为零：切入点与切出点均为 {position}")
            }
            Self::TimelineBoundaryExceeded { value, limit } => {
                write!(f, "穿插录音位置 {value} 超出时间线终点限制 {limit}")
            }
            Self::ArithmeticOverflow => write!(f, "采样点计算发生整数溢出"),
            Self::EmptyTrackId => write!(f, "音轨标识不能为空"),
            Self::DuplicateTrackId { track_id } => {
                write!(f, "音轨标识重复：{track_id}")
            }
            Self::InvalidGateOrder {
                track_id,
                open,
                close,
            } => write!(
                f,
                "音轨 {track_id} 录音门控窗口非法：开启点 {open} 必须小于关闭点 {close}"
            ),
            Self::UnarmedTrackWithGate { track_id } => {
                write!(f, "音轨 {track_id} 未处于录音预备状态，禁止开启录音门控")
            }
            Self::GateOutsidePunchWindow {
                track_id,
                open,
                close,
                punch_in,
                punch_out,
            } => write!(
                f,
                "音轨 {track_id} 门控窗口 [{open}, {close}) 越出穿插录音区间 [{punch_in}, {punch_out})"
            ),
        }
    }
}

impl std::error::Error for PunchRollError {}

pub fn compute_count_in_samples(
    count_in_bars: u32,
    tempo_bpm_millies: u32,
    sample_rate_hz: u32,
    time_signature: TimeSignature,
) -> Result<u64, PunchRollError> {
    if sample_rate_hz == 0 {
        return Err(PunchRollError::InvalidSampleRate { sample_rate_hz });
    }
    if tempo_bpm_millies == 0 {
        return Err(PunchRollError::InvalidTempo { tempo_bpm_millies });
    }
    time_signature.validate()?;
    if count_in_bars == 0 {
        return Ok(0);
    }
    let numerator = (count_in_bars as u128)
        .checked_mul(time_signature.numerator as u128)
        .and_then(|v| v.checked_mul(QUARTER_NOTE_DENOMINATOR))
        .and_then(|v| v.checked_mul(BPM_MILLIES_PER_MINUTE))
        .and_then(|v| v.checked_mul(sample_rate_hz as u128))
        .ok_or(PunchRollError::ArithmeticOverflow)?;
    let denominator = (time_signature.denominator as u128)
        .checked_mul(tempo_bpm_millies as u128)
        .ok_or(PunchRollError::ArithmeticOverflow)?;
    if denominator == 0 {
        return Err(PunchRollError::InvalidTempo { tempo_bpm_millies });
    }
    let samples = numerator / denominator;
    u64::try_from(samples).map_err(|_| PunchRollError::ArithmeticOverflow)
}

pub fn validate_and_plan_punch_roll(
    config: &PunchRollConfig,
) -> Result<RollWindowPlan, PunchRollError> {
    if !config.enabled {
        return Err(PunchRollError::Disabled);
    }
    if config.punch_in_samples > config.punch_out_samples {
        return Err(PunchRollError::InvalidPunchOrder {
            punch_in: config.punch_in_samples,
            punch_out: config.punch_out_samples,
        });
    }
    if config.punch_in_samples == config.punch_out_samples {
        return Err(PunchRollError::ZeroLengthPunch {
            position: config.punch_in_samples,
        });
    }
    if let Some(limit) = config.timeline_end_samples {
        if config.punch_out_samples > limit {
            return Err(PunchRollError::TimelineBoundaryExceeded {
                value: config.punch_out_samples,
                limit,
            });
        }
    }

    let count_in_samples = compute_count_in_samples(
        config.count_in_bars,
        config.tempo_bpm_millies,
        config.sample_rate_hz,
        config.time_signature,
    )?;

    let raw_lead_in_samples = match config.stack_mode {
        RollStackMode::Additive => config
            .pre_roll_samples
            .checked_add(count_in_samples)
            .ok_or(PunchRollError::ArithmeticOverflow)?,
        RollStackMode::MaxOfPreRollAndCountIn => config.pre_roll_samples.max(count_in_samples),
    };

    let raw_transport_start_signed =
        (config.punch_in_samples as i128) - (raw_lead_in_samples as i128);
    let (transport_start_samples, pre_roll_clamped_samples) = if raw_transport_start_signed < 0 {
        let clamped = u64::try_from(-raw_transport_start_signed)
            .map_err(|_| PunchRollError::ArithmeticOverflow)?;
        (0u64, clamped)
    } else {
        (
            u64::try_from(raw_transport_start_signed)
                .map_err(|_| PunchRollError::ArithmeticOverflow)?,
            0u64,
        )
    };

    let effective_lead_in_samples = config
        .punch_in_samples
        .checked_sub(transport_start_samples)
        .ok_or(PunchRollError::ArithmeticOverflow)?;

    let (pre_roll_start_samples, count_in_start_samples) = match config.stack_mode {
        RollStackMode::Additive => {
            let count_in_start = config.punch_in_samples.saturating_sub(count_in_samples);
            let pre_roll_start = count_in_start.saturating_sub(config.pre_roll_samples);
            (pre_roll_start, count_in_start)
        }
        RollStackMode::MaxOfPreRollAndCountIn => {
            let count_in_start = config.punch_in_samples.saturating_sub(count_in_samples);
            let pre_roll_start = config
                .punch_in_samples
                .saturating_sub(config.pre_roll_samples);
            (pre_roll_start, count_in_start)
        }
    };

    let raw_post_roll_end = config
        .punch_out_samples
        .checked_add(config.post_roll_samples)
        .ok_or(PunchRollError::ArithmeticOverflow)?;

    let (post_roll_end_samples, post_roll_clamped_samples) = match config.timeline_end_samples {
        Some(limit) if raw_post_roll_end > limit => (limit, raw_post_roll_end - limit),
        _ => (raw_post_roll_end, 0),
    };

    let total_transport_samples = post_roll_end_samples
        .checked_sub(transport_start_samples)
        .ok_or(PunchRollError::ArithmeticOverflow)?;

    Ok(RollWindowPlan {
        pre_roll_samples: config.pre_roll_samples,
        count_in_samples,
        raw_lead_in_samples,
        effective_lead_in_samples,
        raw_transport_start_signed,
        transport_start_samples,
        pre_roll_clamped_samples,
        pre_roll_start_samples,
        count_in_start_samples,
        punch_in_samples: config.punch_in_samples,
        punch_out_samples: config.punch_out_samples,
        post_roll_end_samples,
        post_roll_clamped_samples,
        total_transport_samples,
        stack_mode: config.stack_mode,
    })
}

pub fn classify_playhead_phase(plan: &RollWindowPlan, position_samples: u64) -> GatePhase {
    if position_samples < plan.transport_start_samples
        || position_samples >= plan.post_roll_end_samples
    {
        return GatePhase::Outside;
    }
    if position_samples >= plan.punch_out_samples {
        return GatePhase::PostRoll;
    }
    if position_samples >= plan.punch_in_samples {
        return GatePhase::PunchRecord;
    }
    match plan.stack_mode {
        RollStackMode::Additive => {
            if plan.count_in_samples > 0 && position_samples >= plan.count_in_start_samples {
                GatePhase::CountIn
            } else {
                GatePhase::PreRoll
            }
        }
        RollStackMode::MaxOfPreRollAndCountIn => {
            if plan.count_in_samples > 0 && position_samples >= plan.count_in_start_samples {
                GatePhase::CountIn
            } else {
                GatePhase::PreRoll
            }
        }
    }
}

pub fn collect_armed_track_ids(
    requests: &[GateWindowRequest],
) -> Result<BTreeSet<String>, PunchRollError> {
    let mut seen = BTreeSet::new();
    let mut armed = BTreeSet::new();
    for req in requests {
        if req.track_id.trim().is_empty() {
            return Err(PunchRollError::EmptyTrackId);
        }
        if !seen.insert(req.track_id.clone()) {
            return Err(PunchRollError::DuplicateTrackId {
                track_id: req.track_id.clone(),
            });
        }
        if req.armed {
            armed.insert(req.track_id.clone());
        }
    }
    Ok(armed)
}

pub fn validate_track_gate_windows(
    plan: &RollWindowPlan,
    requests: &[GateWindowRequest],
) -> Result<BTreeMap<String, TrackGateVerdict>, PunchRollError> {
    let mut seen = BTreeSet::new();
    let mut verdicts = BTreeMap::new();

    for req in requests {
        if req.track_id.trim().is_empty() {
            return Err(PunchRollError::EmptyTrackId);
        }
        if !seen.insert(req.track_id.clone()) {
            return Err(PunchRollError::DuplicateTrackId {
                track_id: req.track_id.clone(),
            });
        }
        if !req.armed {
            return Err(PunchRollError::UnarmedTrackWithGate {
                track_id: req.track_id.clone(),
            });
        }
        if req.gate_open_samples >= req.gate_close_samples {
            return Err(PunchRollError::InvalidGateOrder {
                track_id: req.track_id.clone(),
                open: req.gate_open_samples,
                close: req.gate_close_samples,
            });
        }
        if req.gate_open_samples < plan.punch_in_samples
            || req.gate_close_samples > plan.punch_out_samples
        {
            return Err(PunchRollError::GateOutsidePunchWindow {
                track_id: req.track_id.clone(),
                open: req.gate_open_samples,
                close: req.gate_close_samples,
                punch_in: plan.punch_in_samples,
                punch_out: plan.punch_out_samples,
            });
        }

        let phase_at_open = classify_playhead_phase(plan, req.gate_open_samples);
        let active_during_punch = plan.is_recording_active(req.gate_open_samples);
        verdicts.insert(
            req.track_id.clone(),
            TrackGateVerdict {
                track_id: req.track_id.clone(),
                aligned_open_samples: req.gate_open_samples,
                aligned_close_samples: req.gate_close_samples,
                phase_at_open,
                active_during_punch,
            },
        );
    }

    Ok(verdicts)
}

#[cfg(test)]
mod tests;
