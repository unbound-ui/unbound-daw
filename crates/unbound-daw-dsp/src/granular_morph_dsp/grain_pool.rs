use std::f64::consts::{FRAC_PI_4, PI, SQRT_2, TAU};

use crate::smoother::flush_denormal;

use super::telemetry::{
    GRANMORPH_FRAME_SAMPLES, GRANMORPH_MAX_GRAINS, GRANMORPH_WAVETABLE_FRAMES, GrainTelemetryItem,
};
use super::window_lut::{GrainWindowKind, WindowLutBank};

pub const GRANMORPH_SOFT_STEAL_MS: f64 = 1.5;

const FRAME_SAMPLE_MASK: usize = GRANMORPH_FRAME_SAMPLES - 1;

#[derive(Debug, Clone, Copy)]
pub struct GrainSpawnSpec {
    pub wavetable_pos: f64,
    pub duration_samples: u32,
    pub base_freq_hz: f64,
    pub pitch_ratio: f64,
    pub formant_ratio: f64,
    pub formant_strength: f64,
    pub pan: f64,
    pub reverse: bool,
    pub start_phase: f64,
    pub velocity: f64,
    pub window_kind: GrainWindowKind,
    pub window_shape: f64,
}

#[derive(Debug, Clone, Copy, Default)]
struct StealFadeTail {
    active: bool,
    wavetable_pos: f64,
    phase_fund: f64,
    phase_inc_fund: f64,
    formant_ratio_over_pitch: f64,
    formant_strength: f64,
    pan_l: f64,
    pan_r: f64,
    reverse: bool,
    initial_amp: f64,
    remaining_samples: u32,
    total_samples: u32,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct MorphGrainSlot {
    active: bool,
    wavetable_pos: f64,
    age_samples: u32,
    duration_samples: u32,
    phase_fund: f64,
    phase_inc_fund: f64,
    pitch_ratio: f64,
    formant_ratio_over_pitch: f64,
    formant_strength: f64,
    pan: f64,
    pan_l: f64,
    pan_r: f64,
    reverse: bool,
    velocity: f64,
    window_kind: GrainWindowKind,
    window_shape: f64,
    last_window_amp: f64,
    steal_tail: StealFadeTail,
}

impl MorphGrainSlot {
    #[inline]
    fn life_progress(&self) -> f64 {
        if !self.active || self.duration_samples == 0 {
            return 0.0;
        }
        (f64::from(self.age_samples) / f64::from(self.duration_samples)).clamp(0.0, 1.0)
    }

    fn start_new(&mut self, spec: GrainSpawnSpec, sample_rate: f64, soft_steal_samples: u32) {
        if self.active && self.last_window_amp > 1e-6 && soft_steal_samples > 0 {
            self.steal_tail = StealFadeTail {
                active: true,
                wavetable_pos: self.wavetable_pos,
                phase_fund: self.phase_fund,
                phase_inc_fund: self.phase_inc_fund,
                formant_ratio_over_pitch: self.formant_ratio_over_pitch,
                formant_strength: self.formant_strength,
                pan_l: self.pan_l,
                pan_r: self.pan_r,
                reverse: self.reverse,
                initial_amp: self.last_window_amp * self.velocity,
                remaining_samples: soft_steal_samples,
                total_samples: soft_steal_samples,
            };
        }

        let safe_pos = if spec.wavetable_pos.is_finite() {
            spec.wavetable_pos.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let safe_pitch = if spec.pitch_ratio.is_finite() {
            spec.pitch_ratio.clamp(0.125, 16.0)
        } else {
            1.0
        };
        let safe_formant = if spec.formant_ratio.is_finite() {
            spec.formant_ratio.clamp(0.25, 4.0)
        } else {
            1.0
        };
        let safe_freq = if spec.base_freq_hz.is_finite() {
            spec.base_freq_hz.clamp(16.0, sample_rate * 0.42)
        } else {
            261.625_6
        };
        let pan = if spec.pan.is_finite() {
            spec.pan.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        let angle = (pan + 1.0) * FRAC_PI_4;

        self.active = true;
        self.wavetable_pos = safe_pos;
        self.age_samples = 0;
        self.duration_samples = spec.duration_samples.max(8);
        self.phase_fund = wrap_unit(spec.start_phase);
        self.phase_inc_fund = (safe_freq * safe_pitch / sample_rate).clamp(1e-6, 0.45);
        self.pitch_ratio = safe_pitch;
        self.formant_ratio_over_pitch = (safe_formant / safe_pitch).clamp(0.125, 8.0);
        self.formant_strength = if spec.formant_strength.is_finite() {
            spec.formant_strength.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.pan = pan;
        self.pan_l = angle.cos();
        self.pan_r = angle.sin();
        self.reverse = spec.reverse;
        self.velocity = if spec.velocity.is_finite() {
            spec.velocity.clamp(0.0, 1.0)
        } else {
            0.8
        };
        self.window_kind = spec.window_kind;
        self.window_shape = if spec.window_shape.is_finite() {
            spec.window_shape.clamp(0.0, 1.0)
        } else {
            0.5
        };
        self.last_window_amp = 0.0;
    }

    #[inline]
    fn process_sample(
        &mut self,
        wavetable_data: &[f32],
        window_luts: &WindowLutBank,
    ) -> (f64, f64, f64) {
        let mut out_l = 0.0_f64;
        let mut out_r = 0.0_f64;
        let mut energy = 0.0_f64;

        if self.steal_tail.active {
            let tail = &mut self.steal_tail;
            let fade_u = f64::from(tail.remaining_samples) / f64::from(tail.total_samples.max(1));
            let fade_gain = 0.5 * (1.0 - (PI * fade_u).cos());
            let sample = read_dual_phase_wavetable(
                wavetable_data,
                tail.wavetable_pos,
                tail.phase_fund,
                tail.formant_ratio_over_pitch,
                tail.formant_strength,
            );
            let amp = tail.initial_amp * fade_gain;
            let weighted = sample * amp;
            out_l += weighted * tail.pan_l;
            out_r += weighted * tail.pan_r;
            energy += amp * amp;

            tail.phase_fund = advance_phase(tail.phase_fund, tail.phase_inc_fund, tail.reverse);
            if tail.remaining_samples <= 1 {
                tail.active = false;
                tail.remaining_samples = 0;
            } else {
                tail.remaining_samples -= 1;
            }
        }

        if self.active {
            let u = f64::from(self.age_samples) / f64::from(self.duration_samples.max(1));
            let win = window_luts.evaluate(self.window_kind, self.window_shape, u);
            self.last_window_amp = win;
            let sample = read_dual_phase_wavetable(
                wavetable_data,
                self.wavetable_pos,
                self.phase_fund,
                self.formant_ratio_over_pitch,
                self.formant_strength,
            );
            let amp = win * self.velocity;
            let weighted = sample * amp;
            out_l += weighted * self.pan_l;
            out_r += weighted * self.pan_r;
            energy += win * win;

            self.phase_fund = advance_phase(self.phase_fund, self.phase_inc_fund, self.reverse);
            self.age_samples += 1;
            if self.age_samples >= self.duration_samples {
                self.active = false;
                self.last_window_amp = 0.0;
            }
        }

        (flush_denormal(out_l), flush_denormal(out_r), energy)
    }

    fn telemetry(&self) -> GrainTelemetryItem {
        GrainTelemetryItem {
            active: self.active,
            stealing: self.steal_tail.active,
            wavetable_pos: self.wavetable_pos as f32,
            life_progress: self.life_progress() as f32,
            window_amp: self.last_window_amp as f32,
            pitch_ratio: self.pitch_ratio as f32,
            pan: self.pan as f32,
            reverse: self.reverse,
        }
    }
}

#[derive(Debug, Clone)]
pub struct GrainPool {
    slots: [MorphGrainSlot; GRANMORPH_MAX_GRAINS],
    sample_rate: f64,
    soft_steal_samples: u32,
    steal_count: u64,
}

impl GrainPool {
    pub fn new(sample_rate: f64) -> Self {
        let sr = sample_rate.clamp(8_000.0, 384_000.0);
        let soft_steal_samples = ((GRANMORPH_SOFT_STEAL_MS * 0.001 * sr).round() as u32).max(4);
        Self {
            slots: [MorphGrainSlot::default(); GRANMORPH_MAX_GRAINS],
            sample_rate: sr,
            soft_steal_samples,
            steal_count: 0,
        }
    }

    pub fn steal_count(&self) -> u64 {
        self.steal_count
    }

    pub fn spawn(&mut self, spec: GrainSpawnSpec) {
        if let Some(free_slot) = self
            .slots
            .iter_mut()
            .find(|slot| !slot.active && !slot.steal_tail.active)
        {
            free_slot.start_new(spec, self.sample_rate, self.soft_steal_samples);
            return;
        }
        if let Some(inactive_slot) = self.slots.iter_mut().find(|slot| !slot.active) {
            inactive_slot.start_new(spec, self.sample_rate, self.soft_steal_samples);
            return;
        }

        let mut victim_idx = 0_usize;
        let mut best_score = -1.0_f64;
        for (idx, slot) in self.slots.iter().enumerate() {
            let progress = slot.life_progress();
            let tail_penalty = if slot.steal_tail.active { 0.5 } else { 0.0 };
            let score = progress - tail_penalty;
            if score > best_score {
                best_score = score;
                victim_idx = idx;
            }
        }
        self.steal_count = self.steal_count.saturating_add(1);
        self.slots[victim_idx].start_new(spec, self.sample_rate, self.soft_steal_samples);
    }

    #[inline]
    pub fn process_sample(
        &mut self,
        wavetable_data: &[f32],
        window_luts: &WindowLutBank,
    ) -> (f64, f64, f64) {
        let mut sum_l = 0.0_f64;
        let mut sum_r = 0.0_f64;
        let mut sum_energy = 0.0_f64;
        for slot in &mut self.slots {
            if !slot.active && !slot.steal_tail.active {
                continue;
            }
            let (l, r, e) = slot.process_sample(wavetable_data, window_luts);
            sum_l += l;
            sum_r += r;
            sum_energy += e;
        }
        (sum_l, sum_r, sum_energy)
    }

    pub fn active_count(&self) -> u8 {
        self.slots.iter().filter(|slot| slot.active).count() as u8
    }

    pub fn fill_telemetry(&self, out: &mut [GrainTelemetryItem; GRANMORPH_MAX_GRAINS]) {
        for (dst, src) in out.iter_mut().zip(self.slots.iter()) {
            *dst = src.telemetry();
        }
    }
}

#[inline]
fn wrap_unit(phase: f64) -> f64 {
    if !phase.is_finite() {
        return 0.0;
    }
    let frac = phase - phase.floor();
    if frac < 0.0 {
        frac + 1.0
    } else if frac >= 1.0 {
        0.0
    } else {
        frac
    }
}

#[inline]
fn advance_phase(phase: f64, inc: f64, reverse: bool) -> f64 {
    let next = if reverse { phase - inc } else { phase + inc };
    wrap_unit(next)
}

#[inline]
fn read_dual_phase_wavetable(
    wavetable_data: &[f32],
    wavetable_pos: f64,
    phase_fund: f64,
    formant_ratio_over_pitch: f64,
    formant_strength: f64,
) -> f64 {
    let raw = sample_wavetable_morph(wavetable_data, wavetable_pos, phase_fund);
    if formant_strength <= 1e-6 {
        return raw;
    }
    let effective_ratio = formant_ratio_over_pitch.max(1.0);
    let phase_formant = wrap_unit(phase_fund * effective_ratio);
    let sync_win = 0.5 * (1.0 - (TAU * phase_fund).cos());
    let formant_sample =
        sample_wavetable_morph(wavetable_data, wavetable_pos, phase_formant) * sync_win * SQRT_2;
    raw * (1.0 - formant_strength) + formant_sample * formant_strength
}

#[inline]
pub fn sample_wavetable_morph(wavetable_data: &[f32], wavetable_pos: f64, phase: f64) -> f64 {
    let frame_max = (GRANMORPH_WAVETABLE_FRAMES - 1) as f64;
    let frame_pos = wavetable_pos.clamp(0.0, 1.0) * frame_max;
    let frame_a = (frame_pos.floor() as usize).min(GRANMORPH_WAVETABLE_FRAMES - 1);
    let frame_b = (frame_a + 1).min(GRANMORPH_WAVETABLE_FRAMES - 1);
    let frame_frac = frame_pos - (frame_a as f64);

    let a = sample_frame_hermite(wavetable_data, frame_a, phase);
    if frame_a == frame_b || frame_frac <= 1e-9 {
        return a;
    }
    let b = sample_frame_hermite(wavetable_data, frame_b, phase);
    a + (b - a) * frame_frac
}

#[inline]
pub fn sample_frame_hermite(wavetable_data: &[f32], frame_idx: usize, phase: f64) -> f64 {
    let base = frame_idx * GRANMORPH_FRAME_SAMPLES;
    if base + GRANMORPH_FRAME_SAMPLES > wavetable_data.len() {
        return 0.0;
    }
    let frame = &wavetable_data[base..base + GRANMORPH_FRAME_SAMPLES];
    let idx_f = wrap_unit(phase) * (GRANMORPH_FRAME_SAMPLES as f64);
    let i1 = (idx_f as usize) & FRAME_SAMPLE_MASK;
    let t = idx_f - (i1 as f64);
    let i0 = i1.wrapping_sub(1) & FRAME_SAMPLE_MASK;
    let i2 = (i1 + 1) & FRAME_SAMPLE_MASK;
    let i3 = (i1 + 2) & FRAME_SAMPLE_MASK;

    let y0 = f64::from(frame[i0]);
    let y1 = f64::from(frame[i1]);
    let y2 = f64::from(frame[i2]);
    let y3 = f64::from(frame[i3]);

    let c0 = y1;
    let c1 = 0.5 * (y2 - y0);
    let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
    let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
    ((c3 * t + c2) * t + c1) * t + c0
}
