use std::f64::consts::TAU;

use crate::RenderSeed;
use crate::smoother::flush_denormal;

use super::{
    DEFAULT_SAMPLE_RATE_HZ, read_input, read_param, sanitize_f64, sanitize_sample_rate,
    soft_clip_f64, write_output,
};

pub const VCO_IN_PITCH_VOCT: usize = 0;
pub const VCO_IN_LIN_FM: usize = 1;
pub const VCO_IN_EXP_FM: usize = 2;
pub const VCO_IN_PWM: usize = 3;
pub const VCO_IN_SYNC: usize = 4;

pub const VCO_PARAM_WAVEFORM: usize = 0;
pub const VCO_PARAM_BASE_FREQ_HZ: usize = 1;
pub const VCO_PARAM_DETUNE_SEMITONES: usize = 2;
pub const VCO_PARAM_LIN_FM_DEPTH_HZ: usize = 3;
pub const VCO_PARAM_EXP_FM_DEPTH_OCT: usize = 4;
pub const VCO_PARAM_PULSE_WIDTH: usize = 5;
pub const VCO_PARAM_PWM_DEPTH: usize = 6;

pub const VCO_OUT_MAIN: usize = 0;
pub const VCO_OUT_SINE: usize = 1;
pub const VCO_OUT_TRIANGLE: usize = 2;
pub const VCO_OUT_SAW: usize = 3;
pub const VCO_OUT_SQUARE: usize = 4;

const DEFAULT_BASE_FREQ_HZ: f64 = 261.625_565_300_598_6;
const MIN_BASE_FREQ_HZ: f64 = 0.1;
const MAX_BASE_FREQ_HZ: f64 = 20_000.0;
const MIN_PULSE_WIDTH: f64 = 0.05;
const MAX_PULSE_WIDTH: f64 = 0.95;
const SYNC_THRESHOLD: f64 = 0.5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VcoWaveform {
    Sine = 0,
    Triangle = 1,
    Saw = 2,
    Square = 3,
}

impl VcoWaveform {
    #[inline]
    pub fn from_param(value: f64) -> Self {
        let idx = value.round() as i32;
        match idx {
            1 => Self::Triangle,
            2 => Self::Saw,
            3 => Self::Square,
            _ => Self::Sine,
        }
    }
}

#[derive(Debug, Clone)]
pub struct VcoCore {
    sample_rate: f64,
    phase: f64,
    prev_sync_high: bool,
}

impl Default for VcoCore {
    fn default() -> Self {
        Self::new(DEFAULT_SAMPLE_RATE_HZ)
    }
}

impl VcoCore {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate: sanitize_sample_rate(sample_rate),
            phase: 0.0,
            prev_sync_high: false,
        }
    }

    pub fn reset(&mut self, sample_rate: f32, _seed: RenderSeed) {
        self.sample_rate = sanitize_sample_rate(sample_rate);
        self.phase = 0.0;
        self.prev_sync_high = false;
    }

    pub fn phase(&self) -> f64 {
        self.phase
    }

    #[inline]
    pub fn poly_blep(t: f64, dt: f64) -> f64 {
        if dt <= 1e-12 {
            return 0.0;
        }
        if t < dt {
            let x = t / dt;
            x + x - x * x - 1.0
        } else if t > 1.0 - dt {
            let x = (t - 1.0) / dt;
            x * x + x + x + 1.0
        } else {
            0.0
        }
    }

    #[inline]
    pub fn poly_blamp_corner(t: f64, dt: f64) -> f64 {
        if dt <= 1e-12 {
            return 0.0;
        }
        if t < dt {
            let u = 1.0 - t / dt;
            dt * (u * u * u) / 6.0
        } else if t > 1.0 - dt {
            let u = 1.0 - (1.0 - t) / dt;
            dt * (u * u * u) / 6.0
        } else {
            0.0
        }
    }

    pub fn process_sample(&mut self, inputs: &[f32], params: &[f32], outputs: &mut [f32]) {
        let waveform = VcoWaveform::from_param(read_param(params, VCO_PARAM_WAVEFORM, 2.0));
        let base_freq = read_param(params, VCO_PARAM_BASE_FREQ_HZ, DEFAULT_BASE_FREQ_HZ)
            .clamp(MIN_BASE_FREQ_HZ, MAX_BASE_FREQ_HZ);
        let detune_semi = read_param(params, VCO_PARAM_DETUNE_SEMITONES, 0.0).clamp(-48.0, 48.0);
        let lin_fm_depth = read_param(params, VCO_PARAM_LIN_FM_DEPTH_HZ, 0.0).clamp(0.0, 20_000.0);
        let exp_fm_depth = read_param(params, VCO_PARAM_EXP_FM_DEPTH_OCT, 0.0).clamp(0.0, 8.0);
        let base_pw =
            read_param(params, VCO_PARAM_PULSE_WIDTH, 0.5).clamp(MIN_PULSE_WIDTH, MAX_PULSE_WIDTH);
        let pwm_depth = read_param(params, VCO_PARAM_PWM_DEPTH, 0.0).clamp(0.0, 0.45);

        let pitch_voct = read_input(inputs, VCO_IN_PITCH_VOCT).clamp(-10.0, 10.0);
        let lin_fm = soft_clip_f64(read_input(inputs, VCO_IN_LIN_FM), 4.0);
        let exp_fm = soft_clip_f64(read_input(inputs, VCO_IN_EXP_FM), 4.0);
        let pwm_cv = read_input(inputs, VCO_IN_PWM).clamp(-1.0, 1.0);
        let sync_in = read_input(inputs, VCO_IN_SYNC);

        let sync_high = sync_in >= SYNC_THRESHOLD;
        if sync_high && !self.prev_sync_high {
            self.phase = 0.0;
        }
        self.prev_sync_high = sync_high;

        let total_octaves =
            (pitch_voct + detune_semi / 12.0 + exp_fm * exp_fm_depth).clamp(-10.0, 10.0);
        let exp_freq = base_freq * 2.0_f64.powf(total_octaves);
        let max_freq = self.sample_rate * 0.48;
        let inst_freq = sanitize_f64(exp_freq + lin_fm * lin_fm_depth).clamp(0.0, max_freq);
        let dt = (inst_freq / self.sample_rate).clamp(0.0, 0.48);
        let pw = (base_pw + pwm_cv * pwm_depth).clamp(MIN_PULSE_WIDTH, MAX_PULSE_WIDTH);

        let p = self.phase;
        let sine = (TAU * p).sin();

        let raw_saw = 2.0 * p - 1.0;
        let saw = raw_saw - Self::poly_blep(p, dt);

        let raw_square = if p < pw { 1.0 } else { -1.0 };
        let shifted_pw = (p - pw).rem_euclid(1.0);
        let square = raw_square + Self::poly_blep(p, dt) - Self::poly_blep(shifted_pw, dt);

        let raw_tri = if p < 0.5 {
            4.0 * p - 1.0
        } else {
            3.0 - 4.0 * p
        };
        let shifted_half = (p + 0.5).rem_euclid(1.0);
        let tri = raw_tri + 8.0 * Self::poly_blamp_corner(p, dt)
            - 8.0 * Self::poly_blamp_corner(shifted_half, dt);

        let sine_out = soft_clip_f64(sine, 2.0);
        let tri_out = soft_clip_f64(tri, 2.0);
        let saw_out = soft_clip_f64(saw, 2.0);
        let square_out = soft_clip_f64(square, 2.0);

        let main_out = match waveform {
            VcoWaveform::Sine => sine_out,
            VcoWaveform::Triangle => tri_out,
            VcoWaveform::Saw => saw_out,
            VcoWaveform::Square => square_out,
        };

        write_output(outputs, VCO_OUT_MAIN, main_out);
        if outputs.len() > VCO_OUT_SINE {
            write_output(outputs, VCO_OUT_SINE, sine_out);
        }
        if outputs.len() > VCO_OUT_TRIANGLE {
            write_output(outputs, VCO_OUT_TRIANGLE, tri_out);
        }
        if outputs.len() > VCO_OUT_SAW {
            write_output(outputs, VCO_OUT_SAW, saw_out);
        }
        if outputs.len() > VCO_OUT_SQUARE {
            write_output(outputs, VCO_OUT_SQUARE, square_out);
        }

        let next_phase = p + dt;
        self.phase = flush_denormal(if next_phase >= 1.0 {
            next_phase - next_phase.floor()
        } else {
            next_phase
        });
    }
}
