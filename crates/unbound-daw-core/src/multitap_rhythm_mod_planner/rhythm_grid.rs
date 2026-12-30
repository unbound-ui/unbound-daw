use serde::{Deserialize, Serialize};

use super::error::ModFxPlannerError;
use super::patch_dto::{
    MODFX_PLANNER_MAX_TAPS, PlannerDelayTapSpec, PlannerSyncNoteDivision, PlannerTapTimeMode,
};

pub const MIN_TAP_DELAY_MS: f64 = 0.5;
pub const MAX_TAP_DELAY_MS: f64 = 4_000.0;
pub const MIN_TAP_GAIN_DB: f32 = -60.0;
pub const MAX_TAP_GAIN_DB: f32 = 6.0;
const SQRT_FIVE_APPROX: f64 = 2.236_067_977_499_79;
pub const GOLDEN_RATIO: f64 = (1.0 + SQRT_FIVE_APPROX) * 0.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TapRhythmPattern {
    StraightGrid,
    DottedSyncopation,
    TripletCascade,
    CrescendoBuild,
    DecrescendoTail,
    GoldenRatioAccelerando,
    GoldenRatioRitardando,
    PingPongPolyrhythm,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RhythmGridRequest {
    pub pattern: TapRhythmPattern,
    pub active_tap_count: u8,
    pub bpm: f64,
    pub base_division: PlannerSyncNoteDivision,
    pub swing_pct: f32,
    pub stereo_spread: f32,
    pub gain_slope_db: f32,
}

pub fn generate_rhythm_taps(
    req: &RhythmGridRequest,
) -> Result<[PlannerDelayTapSpec; MODFX_PLANNER_MAX_TAPS], ModFxPlannerError> {
    if !req.bpm.is_finite() || req.bpm <= 0.0 || req.bpm > 999.0 {
        return Err(ModFxPlannerError::InvalidBpm(req.bpm));
    }
    let count = usize::from(req.active_tap_count);
    if count == 0 || count > MODFX_PLANNER_MAX_TAPS {
        return Err(ModFxPlannerError::InvalidActiveTapCount(
            req.active_tap_count,
        ));
    }
    if !req.swing_pct.is_finite() {
        return Err(ModFxPlannerError::NonFiniteParameter("swing_pct"));
    }
    if !req.stereo_spread.is_finite() {
        return Err(ModFxPlannerError::NonFiniteParameter("stereo_spread"));
    }
    if !req.gain_slope_db.is_finite() {
        return Err(ModFxPlannerError::NonFiniteParameter("gain_slope_db"));
    }

    let base_ms = (60_000.0 / req.bpm) * req.base_division.beats();
    let swing_ratio = f64::from(req.swing_pct.clamp(-50.0, 50.0)) / 100.0;
    let spread = req.stereo_spread.clamp(0.0, 1.0);

    let delays = compute_pattern_delays(req.pattern, count, base_ms, swing_ratio);
    let gains = compute_pattern_gains(req.pattern, count, req.gain_slope_db);
    let pans = compute_pattern_pans(req.pattern, count, spread);

    let mut taps = [PlannerDelayTapSpec::disabled(0); MODFX_PLANNER_MAX_TAPS];
    for (idx, tap) in taps.iter_mut().enumerate() {
        let tap_index = idx as u8;
        if idx < count {
            *tap = PlannerDelayTapSpec {
                tap_index,
                enabled: true,
                time_mode: PlannerTapTimeMode::Milliseconds,
                delay_ms: delays[idx] as f32,
                sync_division: req.base_division,
                groove_offset_pct: if idx % 2 == 1 {
                    req.swing_pct.clamp(-50.0, 50.0)
                } else {
                    0.0
                },
                gain_db: gains[idx],
                pan: pans[idx],
                invert_polarity: false,
                feedback_send: if idx + 1 == count { 0.45 } else { 0.2 },
                high_cut_hz: 14_000.0,
                low_cut_hz: 80.0,
            };
        } else {
            *tap = PlannerDelayTapSpec::disabled(tap_index);
        }
    }

    Ok(taps)
}

fn compute_pattern_delays(
    pattern: TapRhythmPattern,
    count: usize,
    base_ms: f64,
    swing_ratio: f64,
) -> [f64; MODFX_PLANNER_MAX_TAPS] {
    let mut delays = [MIN_TAP_DELAY_MS; MODFX_PLANNER_MAX_TAPS];
    match pattern {
        TapRhythmPattern::StraightGrid
        | TapRhythmPattern::CrescendoBuild
        | TapRhythmPattern::DecrescendoTail => {
            fill_linear_grid(&mut delays, count, base_ms, swing_ratio);
        }
        TapRhythmPattern::DottedSyncopation => {
            fill_linear_grid(&mut delays, count, base_ms * 1.5, swing_ratio);
        }
        TapRhythmPattern::TripletCascade => {
            fill_linear_grid(&mut delays, count, base_ms * (2.0 / 3.0), swing_ratio);
        }
        TapRhythmPattern::GoldenRatioAccelerando => {
            fill_golden_series(&mut delays, count, base_ms, true);
        }
        TapRhythmPattern::GoldenRatioRitardando => {
            fill_golden_series(&mut delays, count, base_ms, false);
        }
        TapRhythmPattern::PingPongPolyrhythm => {
            for (idx, slot) in delays.iter_mut().enumerate().take(count) {
                let step = (idx + 1) as f64;
                let poly_offset = if idx % 2 == 1 {
                    base_ms * (0.25 + swing_ratio * 0.25)
                } else {
                    0.0
                };
                *slot = (step * base_ms + poly_offset).clamp(MIN_TAP_DELAY_MS, MAX_TAP_DELAY_MS);
            }
        }
    }
    delays
}

fn fill_linear_grid(
    delays: &mut [f64; MODFX_PLANNER_MAX_TAPS],
    count: usize,
    step_ms: f64,
    swing_ratio: f64,
) {
    for (idx, slot) in delays.iter_mut().enumerate().take(count) {
        let step = (idx + 1) as f64;
        let swing_ms = if idx % 2 == 1 {
            step_ms * swing_ratio * 0.5
        } else {
            0.0
        };
        *slot = (step * step_ms + swing_ms).clamp(MIN_TAP_DELAY_MS, MAX_TAP_DELAY_MS);
    }
}

fn fill_golden_series(
    delays: &mut [f64; MODFX_PLANNER_MAX_TAPS],
    count: usize,
    base_ms: f64,
    accelerando: bool,
) {
    let mut cumulative = 0.0;
    let mut gap = base_ms;
    for slot in delays.iter_mut().take(count) {
        cumulative += gap;
        *slot = cumulative;
        gap = if accelerando {
            gap / GOLDEN_RATIO
        } else {
            gap * GOLDEN_RATIO
        };
    }

    if count > 0 {
        let last = delays[count - 1];
        if last > MAX_TAP_DELAY_MS {
            let scale = MAX_TAP_DELAY_MS / last;
            for slot in delays.iter_mut().take(count) {
                *slot = (*slot * scale).clamp(MIN_TAP_DELAY_MS, MAX_TAP_DELAY_MS);
            }
        } else {
            for slot in delays.iter_mut().take(count) {
                *slot = slot.clamp(MIN_TAP_DELAY_MS, MAX_TAP_DELAY_MS);
            }
        }
    }
}

fn compute_pattern_gains(
    pattern: TapRhythmPattern,
    count: usize,
    gain_slope_db: f32,
) -> [f32; MODFX_PLANNER_MAX_TAPS] {
    let mut gains = [MIN_TAP_GAIN_DB; MODFX_PLANNER_MAX_TAPS];
    let max_strict_step = if count > 1 {
        (0.0 - MIN_TAP_GAIN_DB) / ((count - 1) as f32)
    } else {
        0.0
    };
    let effective_step = gain_slope_db.abs().clamp(0.5, max_strict_step.max(0.5));

    for (idx, slot) in gains.iter_mut().enumerate().take(count) {
        let db = match pattern {
            TapRhythmPattern::CrescendoBuild => {
                let remaining = (count - 1 - idx) as f32;
                -remaining * effective_step
            }
            TapRhythmPattern::DecrescendoTail => -(idx as f32) * effective_step,
            _ => (idx as f32) * gain_slope_db,
        };
        *slot = db.clamp(MIN_TAP_GAIN_DB, MAX_TAP_GAIN_DB);
    }
    gains
}

fn compute_pattern_pans(
    pattern: TapRhythmPattern,
    count: usize,
    spread: f32,
) -> [f32; MODFX_PLANNER_MAX_TAPS] {
    let mut pans = [0.0_f32; MODFX_PLANNER_MAX_TAPS];
    for (idx, slot) in pans.iter_mut().enumerate().take(count) {
        let pan = match pattern {
            TapRhythmPattern::PingPongPolyrhythm => {
                if idx % 2 == 0 {
                    -spread
                } else {
                    spread
                }
            }
            _ => {
                if count <= 1 {
                    0.0
                } else {
                    let norm = (idx as f32) / ((count - 1) as f32);
                    let linear = (norm * 2.0 - 1.0) * spread;
                    if idx % 2 == 0 {
                        -linear.abs()
                    } else {
                        linear.abs()
                    }
                }
            }
        };
        *slot = pan.clamp(-1.0, 1.0);
    }
    pans
}
