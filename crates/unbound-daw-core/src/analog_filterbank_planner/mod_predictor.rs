use std::f64::consts::TAU;

use super::{PLANNER_MOD_PREVIEW_POINTS, PLANNER_STEP_COUNT, PlannerLfoWaveform};

fn sanitize_bipolar(x: f64) -> f64 {
    if x.is_finite() {
        x.clamp(-1.0, 1.0)
    } else {
        0.0
    }
}

fn sanitize_unit(x: f64) -> f64 {
    if x.is_finite() {
        x.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

fn sanitize_step(x: f32) -> f64 {
    let v = f64::from(x);
    if v.is_finite() {
        v.clamp(-1.0, 1.0)
    } else {
        0.0
    }
}

fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

fn hash_to_bipolar(seed: u64) -> f64 {
    let h = splitmix64(seed);
    let unit = (h >> 11) as f64 * (1.0 / (1_u64 << 53) as f64);
    unit * 2.0 - 1.0
}

fn evaluate_lfo(waveform: PlannerLfoWaveform, phase: f64) -> f64 {
    let p = phase.rem_euclid(1.0);
    match waveform {
        PlannerLfoWaveform::Sine => (TAU * p).sin(),
        PlannerLfoWaveform::Triangle => 1.0 - 4.0 * ((p + 0.25).fract() - 0.5).abs(),
        PlannerLfoWaveform::Sawtooth => 2.0 * p - 1.0,
        PlannerLfoWaveform::Square => {
            if p < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
        PlannerLfoWaveform::SampleHold => {
            let segment = (p * 8.0).floor() as u64;
            hash_to_bipolar(segment)
        }
    }
}

fn evaluate_step(
    phase: f64,
    active_steps: usize,
    glide: f64,
    steps: &[f32; PLANNER_STEP_COUNT],
) -> f64 {
    let count = active_steps.clamp(2, PLANNER_STEP_COUNT);
    let step_pos = phase.rem_euclid(1.0) * count as f64;
    let step_idx = (step_pos.floor() as usize) % count;
    let frac = step_pos - step_pos.floor();
    let curr = sanitize_step(steps[step_idx]);
    if glide <= 0.0 {
        return curr;
    }
    let start = 1.0 - glide;
    if frac <= start {
        curr
    } else {
        let next = sanitize_step(steps[(step_idx + 1) % count]);
        let t = ((frac - start) / glide).clamp(0.0, 1.0);
        let smooth = t * t * (3.0 - 2.0 * t);
        curr + (next - curr) * smooth
    }
}

pub fn predict_modulation_preview_64(
    waveform: PlannerLfoWaveform,
    lfo_depth: f64,
    step_enabled: bool,
    step_depth: f64,
    active_steps: usize,
    glide_ratio: f64,
    steps: &[f32; PLANNER_STEP_COUNT],
) -> [f32; PLANNER_MOD_PREVIEW_POINTS] {
    let safe_lfo_depth = sanitize_bipolar(lfo_depth);
    let safe_step_depth = sanitize_bipolar(step_depth);
    let safe_glide = sanitize_unit(glide_ratio);

    let mut out = [0.0_f32; PLANNER_MOD_PREVIEW_POINTS];
    for (i, slot) in out.iter_mut().enumerate() {
        let phase = i as f64 / PLANNER_MOD_PREVIEW_POINTS as f64;
        let lfo_val = evaluate_lfo(waveform, phase);
        let step_val = if step_enabled {
            evaluate_step(phase, active_steps, safe_glide, steps)
        } else {
            0.0
        };
        let combined = lfo_val * safe_lfo_depth + step_val * safe_step_depth;
        *slot = if combined.is_finite() {
            combined.clamp(-1.0, 1.0) as f32
        } else {
            0.0
        };
    }
    out
}
