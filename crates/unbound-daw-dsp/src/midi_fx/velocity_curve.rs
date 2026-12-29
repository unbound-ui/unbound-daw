use unbound_daw_core::midi_fx::{VelocityCurveMode, VelocityCurveParams};

use crate::DeterministicRng;
use crate::midi_fx::types::{MidiFxEvent, MidiFxEventBuffer, MidiFxEventKind};

pub fn transform_velocity_curve(
    input_velocity: u8,
    params: &VelocityCurveParams,
    rng: &mut DeterministicRng,
) -> u8 {
    let clamped_in = input_velocity.clamp(params.in_min, params.in_max);
    let base_vel = match params.mode {
        VelocityCurveMode::Fixed => f64::from(params.fixed_velocity),
        VelocityCurveMode::Linear | VelocityCurveMode::Exponential | VelocityCurveMode::SCurve => {
            let span = f64::from(params.in_max.saturating_sub(params.in_min));
            let t = if span <= 0.0 {
                1.0
            } else {
                (f64::from(clamped_in.saturating_sub(params.in_min)) / span).clamp(0.0, 1.0)
            };
            let shaped = match params.mode {
                VelocityCurveMode::Linear => t,
                VelocityCurveMode::Exponential => {
                    let gamma = 2.0_f64.powf(-params.curve_amount * 2.0);
                    t.powf(gamma)
                }
                VelocityCurveMode::SCurve => {
                    let s = t * t * (3.0 - 2.0 * t);
                    let blend = params.curve_amount.abs().clamp(0.0, 1.0);
                    if params.curve_amount >= 0.0 {
                        t + (s - t) * blend
                    } else {
                        let inv_s = 2.0 * t - s;
                        t + (inv_s - t) * blend
                    }
                }
                VelocityCurveMode::Fixed => t,
            };
            let out_lo = f64::from(params.out_min);
            let out_hi = f64::from(params.out_max);
            out_lo + shaped.clamp(0.0, 1.0) * (out_hi - out_lo)
        }
    };

    let jitter = if params.randomize_amount > 0.0 {
        rng.next_f64_bipolar() * params.randomize_amount * 63.0
    } else {
        0.0
    };
    (base_vel + jitter).round().clamp(1.0, 127.0) as u8
}

#[derive(Debug, Clone)]
pub struct VelocityCurveProcessor {
    params: VelocityCurveParams,
    rng: DeterministicRng,
}

impl VelocityCurveProcessor {
    pub const fn new(params: VelocityCurveParams, rng: DeterministicRng) -> Self {
        Self { params, rng }
    }

    pub fn set_params(&mut self, params: VelocityCurveParams) {
        self.params = params;
    }

    pub fn process_block(&mut self, input: &[MidiFxEvent], output: &mut MidiFxEventBuffer) {
        output.clear();
        for &ev in input {
            let mapped = match ev.kind {
                MidiFxEventKind::NoteOn => MidiFxEvent::note_on(
                    ev.frame_offset,
                    ev.pitch,
                    transform_velocity_curve(ev.velocity, &self.params, &mut self.rng),
                ),
                MidiFxEventKind::NoteOff => ev,
            };
            let _ = output.push(mapped);
        }
        output.sort_stable_in_place();
    }

    pub fn all_notes_off(&mut self, _frame_offset: u32, _output: &mut MidiFxEventBuffer) {}
}
