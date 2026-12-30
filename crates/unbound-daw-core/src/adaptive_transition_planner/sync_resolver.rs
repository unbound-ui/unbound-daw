use crate::adaptive_transition_planner::error::TransitionPlannerError;
use crate::timebase::PPQ;
use serde::{Deserialize, Serialize};

pub const SYNC_POLICY_IMMEDIATE: u8 = 0;
pub const SYNC_POLICY_NEXT_BEAT: u8 = 1;
pub const SYNC_POLICY_NEXT_BAR: u8 = 2;
pub const SYNC_POLICY_ENTRY_CUE: u8 = 3;
pub const SYNC_POLICY_EXIT_CUE: u8 = 4;
pub const SYNC_POLICY_GRID_TICKS: u8 = 5;
pub const SYNC_POLICY_CUSTOM_CUE: u8 = 6;

const WHOLE_NOTE_TICKS: u64 = PPQ * 4;
const MILLIS_PER_MINUTE: u128 = 60_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum PlannerSyncPolicy {
    Immediate,
    NextBeat,
    NextBar,
    EntryCue,
    ExitCue,
    GridTicks(u64),
    CustomCue(u32),
}

impl PlannerSyncPolicy {
    pub const fn to_code(self) -> u8 {
        match self {
            Self::Immediate => SYNC_POLICY_IMMEDIATE,
            Self::NextBeat => SYNC_POLICY_NEXT_BEAT,
            Self::NextBar => SYNC_POLICY_NEXT_BAR,
            Self::EntryCue => SYNC_POLICY_ENTRY_CUE,
            Self::ExitCue => SYNC_POLICY_EXIT_CUE,
            Self::GridTicks(_) => SYNC_POLICY_GRID_TICKS,
            Self::CustomCue(_) => SYNC_POLICY_CUSTOM_CUE,
        }
    }

    pub const fn from_code(
        code: u8,
        grid_ticks: u64,
        cue_tag_id: u32,
    ) -> Result<Self, TransitionPlannerError> {
        match code {
            SYNC_POLICY_IMMEDIATE => Ok(Self::Immediate),
            SYNC_POLICY_NEXT_BEAT => Ok(Self::NextBeat),
            SYNC_POLICY_NEXT_BAR => Ok(Self::NextBar),
            SYNC_POLICY_ENTRY_CUE => Ok(Self::EntryCue),
            SYNC_POLICY_EXIT_CUE => Ok(Self::ExitCue),
            SYNC_POLICY_GRID_TICKS => {
                if grid_ticks == 0 {
                    Err(TransitionPlannerError::InvalidGridTicks { grid_ticks })
                } else {
                    Ok(Self::GridTicks(grid_ticks))
                }
            }
            SYNC_POLICY_CUSTOM_CUE => Ok(Self::CustomCue(cue_tag_id)),
            _ => Err(TransitionPlannerError::InvalidSyncPolicyCode { code }),
        }
    }
}

pub fn beat_duration_ticks(
    beats_per_bar: u8,
    beat_unit_den: u8,
) -> Result<u64, TransitionPlannerError> {
    if beats_per_bar == 0 || !matches!(beat_unit_den, 1 | 2 | 4 | 8 | 16 | 32) {
        return Err(TransitionPlannerError::InvalidTimeSignature {
            numerator: beats_per_bar,
            denominator: beat_unit_den,
        });
    }
    Ok(WHOLE_NOTE_TICKS / u64::from(beat_unit_den))
}

pub fn bar_duration_ticks(
    beats_per_bar: u8,
    beat_unit_den: u8,
) -> Result<u64, TransitionPlannerError> {
    let beat = beat_duration_ticks(beats_per_bar, beat_unit_den)?;
    beat.checked_mul(u64::from(beats_per_bar))
        .ok_or(TransitionPlannerError::ArithmeticOverflow {
            context: "bar_duration_ticks",
        })
}

fn align_to_step(
    now_tick: u64,
    entry_cue_tick: u64,
    exit_cue_tick: u64,
    step_ticks: u64,
) -> Result<u64, TransitionPlannerError> {
    if step_ticks == 0 {
        return Err(TransitionPlannerError::InvalidGridTicks { grid_ticks: 0 });
    }
    if now_tick <= entry_cue_tick {
        return Ok(entry_cue_tick);
    }
    if now_tick >= exit_cue_tick {
        return Ok(exit_cue_tick);
    }
    let delta = u128::from(now_tick - entry_cue_tick);
    let step = u128::from(step_ticks);
    let k = delta.div_ceil(step);
    let offset = k
        .checked_mul(step)
        .ok_or(TransitionPlannerError::ArithmeticOverflow {
            context: "align_to_step_mul",
        })?;
    let candidate = u128::from(entry_cue_tick).checked_add(offset).ok_or(
        TransitionPlannerError::ArithmeticOverflow {
            context: "align_to_step_add",
        },
    )?;
    if candidate > u128::from(exit_cue_tick) {
        return Ok(exit_cue_tick);
    }
    u64::try_from(candidate).map_err(|_| TransitionPlannerError::ArithmeticOverflow {
        context: "align_to_step_cast",
    })
}

#[expect(clippy::too_many_arguments)]
pub fn resolve_next_sync_tick(
    now_tick: u64,
    entry_cue_tick: u64,
    exit_cue_tick: u64,
    beats_per_bar: u8,
    beat_unit_den: u8,
    sync_policy_code: u8,
    grid_ticks: u64,
    custom_cue_ticks: &[u64],
) -> Result<u64, TransitionPlannerError> {
    if entry_cue_tick >= exit_cue_tick {
        return Err(TransitionPlannerError::InvalidSegmentBounds {
            segment_id: 0,
            entry_cue_tick,
            exit_cue_tick,
            total_length_ticks: exit_cue_tick,
        });
    }
    let beat_ticks = beat_duration_ticks(beats_per_bar, beat_unit_den)?;
    let bar_ticks = bar_duration_ticks(beats_per_bar, beat_unit_den)?;

    match sync_policy_code {
        SYNC_POLICY_IMMEDIATE => Ok(now_tick),
        SYNC_POLICY_NEXT_BEAT => align_to_step(now_tick, entry_cue_tick, exit_cue_tick, beat_ticks),
        SYNC_POLICY_NEXT_BAR => align_to_step(now_tick, entry_cue_tick, exit_cue_tick, bar_ticks),
        SYNC_POLICY_ENTRY_CUE => {
            if now_tick <= entry_cue_tick {
                Ok(entry_cue_tick)
            } else {
                Ok(exit_cue_tick)
            }
        }
        SYNC_POLICY_EXIT_CUE => Ok(exit_cue_tick),
        SYNC_POLICY_GRID_TICKS => {
            align_to_step(now_tick, entry_cue_tick, exit_cue_tick, grid_ticks)
        }
        SYNC_POLICY_CUSTOM_CUE => {
            let next_cue = custom_cue_ticks
                .iter()
                .copied()
                .filter(|&cue| cue >= now_tick && cue <= exit_cue_tick)
                .min();
            Ok(next_cue.unwrap_or(exit_cue_tick))
        }
        code => Err(TransitionPlannerError::InvalidSyncPolicyCode { code }),
    }
}

pub fn ticks_to_samples(
    ticks: u64,
    bpm_milli: u32,
    sample_rate_hz: u32,
) -> Result<u64, TransitionPlannerError> {
    if bpm_milli == 0 {
        return Err(TransitionPlannerError::InvalidBpmMilli { bpm_milli });
    }
    if sample_rate_hz == 0 {
        return Err(TransitionPlannerError::InvalidSampleRate { sample_rate_hz });
    }
    let denom = u128::from(PPQ).checked_mul(u128::from(bpm_milli)).ok_or(
        TransitionPlannerError::ArithmeticOverflow {
            context: "ticks_to_samples_denom",
        },
    )?;
    let scaled = u128::from(ticks)
        .checked_mul(MILLIS_PER_MINUTE)
        .and_then(|v| v.checked_mul(u128::from(sample_rate_hz)))
        .ok_or(TransitionPlannerError::ArithmeticOverflow {
            context: "ticks_to_samples_numer",
        })?;
    let rounded =
        scaled
            .checked_add(denom / 2)
            .ok_or(TransitionPlannerError::ArithmeticOverflow {
                context: "ticks_to_samples_round",
            })?;
    u64::try_from(rounded / denom).map_err(|_| TransitionPlannerError::ArithmeticOverflow {
        context: "ticks_to_samples_cast",
    })
}

pub fn samples_to_ticks(
    samples: u64,
    bpm_milli: u32,
    sample_rate_hz: u32,
) -> Result<u64, TransitionPlannerError> {
    if bpm_milli == 0 {
        return Err(TransitionPlannerError::InvalidBpmMilli { bpm_milli });
    }
    if sample_rate_hz == 0 {
        return Err(TransitionPlannerError::InvalidSampleRate { sample_rate_hz });
    }
    let denom = MILLIS_PER_MINUTE
        .checked_mul(u128::from(sample_rate_hz))
        .ok_or(TransitionPlannerError::ArithmeticOverflow {
            context: "samples_to_ticks_denom",
        })?;
    let scaled = u128::from(samples)
        .checked_mul(u128::from(PPQ))
        .and_then(|v| v.checked_mul(u128::from(bpm_milli)))
        .ok_or(TransitionPlannerError::ArithmeticOverflow {
            context: "samples_to_ticks_numer",
        })?;
    let rounded =
        scaled
            .checked_add(denom / 2)
            .ok_or(TransitionPlannerError::ArithmeticOverflow {
                context: "samples_to_ticks_round",
            })?;
    u64::try_from(rounded / denom).map_err(|_| TransitionPlannerError::ArithmeticOverflow {
        context: "samples_to_ticks_cast",
    })
}

pub fn ms_to_samples(
    duration_ms: f64,
    sample_rate_hz: u32,
    field: &'static str,
) -> Result<u64, TransitionPlannerError> {
    if sample_rate_hz == 0 {
        return Err(TransitionPlannerError::InvalidSampleRate { sample_rate_hz });
    }
    if !duration_ms.is_finite() || duration_ms < 0.0 {
        return Err(TransitionPlannerError::InvalidFadeDurationMs {
            field,
            value_ms: format!("{duration_ms}"),
        });
    }
    let raw = (duration_ms * f64::from(sample_rate_hz) / 1000.0).round();
    if !raw.is_finite() || raw < 0.0 || raw > (u64::MAX as f64) {
        return Err(TransitionPlannerError::ArithmeticOverflow {
            context: "ms_to_samples",
        });
    }
    Ok(raw as u64)
}
