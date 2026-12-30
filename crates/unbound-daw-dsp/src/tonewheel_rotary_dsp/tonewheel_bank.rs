use std::f64::consts::TAU;

use crate::smoother::flush_denormal;

use super::{
    DspOrganRotaryParams, DspTonewheelModel, ORGAN_DSP_DRAWBAR_COUNT, ORGAN_DSP_KEY_COUNT,
    ORGAN_DSP_MIDI_BASE, ORGAN_DSP_TONEWHEEL_COUNT,
};

const DRAWBAR_SEMITONE_OFFSETS: [i32; ORGAN_DSP_DRAWBAR_COUNT] =
    [-12, 7, 0, 12, 19, 24, 28, 31, 36];

const GEAR_RATIOS: [(f64, f64); 12] = [
    (85.0, 104.0),
    (71.0, 82.0),
    (67.0, 73.0),
    (105.0, 108.0),
    (103.0, 100.0),
    (84.0, 77.0),
    (74.0, 64.0),
    (98.0, 80.0),
    (96.0, 74.0),
    (88.0, 64.0),
    (67.0, 46.0),
    (108.0, 70.0),
];

const KEY_CLICK_SEED: u64 = 0xB312_2910_5865_A100;

#[derive(Debug, Clone, Copy)]
struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    const fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn reset(&mut self) {
        self.state = KEY_CLICK_SEED;
    }

    #[inline]
    fn next_bipolar(&mut self) -> f64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        let bits = (z ^ (z >> 31)) >> 11;
        let unit = (bits as f64) * (1.0 / ((1_u64 << 53) as f64));
        unit * 2.0 - 1.0
    }
}

#[derive(Debug, Clone, Copy)]
pub struct HarmonicPercussionUnit {
    env: f64,
    active: bool,
    wheel_index: usize,
    fast_decay_coeff: f64,
    slow_decay_coeff: f64,
}

impl HarmonicPercussionUnit {
    pub fn new(sample_rate: f64) -> Self {
        let sr = sample_rate.max(8_000.0);
        let fast_decay_coeff = (-1.0 / (0.180 * sr)).exp();
        let slow_decay_coeff = (-1.0 / (0.520 * sr)).exp();
        Self {
            env: 0.0,
            active: false,
            wheel_index: 24,
            fast_decay_coeff,
            slow_decay_coeff,
        }
    }

    pub fn reset(&mut self) {
        self.env = 0.0;
        self.active = false;
        self.wheel_index = 24;
    }

    pub fn trigger(&mut self, key_index: usize, velocity: f64, third_harmonic: bool) {
        let drawbar_idx = if third_harmonic { 4 } else { 3 };
        self.wheel_index = foldback_wheel_index(key_index, drawbar_idx);
        self.env = velocity.clamp(0.1, 1.0);
        self.active = true;
    }

    #[inline]
    pub fn process_sample(
        &mut self,
        wheel_samples: &[f64; ORGAN_DSP_TONEWHEEL_COUNT],
        enabled: bool,
        fast: bool,
        soft: bool,
    ) -> f64 {
        if !enabled || !self.active {
            self.env = 0.0;
            self.active = false;
            return 0.0;
        }
        let gain = if soft { 0.45 } else { 0.90 };
        let sample = wheel_samples[self.wheel_index] * self.env * gain;
        let coeff = if fast {
            self.fast_decay_coeff
        } else {
            self.slow_decay_coeff
        };
        self.env = flush_denormal(self.env * coeff);
        if self.env < 1e-6 {
            self.env = 0.0;
            self.active = false;
        }
        sample
    }
}

#[inline]
pub fn foldback_wheel_index(key_index: usize, drawbar_index: usize) -> usize {
    let offset = DRAWBAR_SEMITONE_OFFSETS[drawbar_index.min(ORGAN_DSP_DRAWBAR_COUNT - 1)];
    let mut wheel = (key_index as i32) + 12 + offset;
    while wheel < 0 {
        wheel += 12;
    }
    while wheel >= ORGAN_DSP_TONEWHEEL_COUNT as i32 {
        wheel -= 12;
    }
    wheel as usize
}

pub fn compute_wheel_frequency(wheel_index: usize, model: DspTonewheelModel) -> f64 {
    match model {
        DspTonewheelModel::StudioModernEqual => {
            let midi_note = 24.0 + (wheel_index as f64);
            440.0 * 2.0_f64.powf((midi_note - 69.0) / 12.0)
        }
        DspTonewheelModel::Vintage1958B3
        | DspTonewheelModel::Clean1965A100
        | DspTonewheelModel::MellowC3 => {
            let octave = wheel_index / 12;
            let pitch_class = wheel_index % 12;
            let (drive, driven) = GEAR_RATIOS[pitch_class];
            let base_c1_octave = 40.0 * (drive / driven);
            base_c1_octave * 2.0_f64.powi(octave as i32)
        }
    }
}

fn compute_wheel_taper(wheel_index: usize, model: DspTonewheelModel) -> f64 {
    let norm = (wheel_index as f64) / ((ORGAN_DSP_TONEWHEEL_COUNT - 1) as f64);
    match model {
        DspTonewheelModel::Vintage1958B3 => 1.0 - 0.14 * norm * norm + 0.06 * (1.0 - norm),
        DspTonewheelModel::Clean1965A100 => 1.0 - 0.06 * norm * norm,
        DspTonewheelModel::MellowC3 => 1.0 - 0.24 * norm * norm,
        DspTonewheelModel::StudioModernEqual => 1.0,
    }
}

fn model_harmonic_warmth(model: DspTonewheelModel) -> f64 {
    match model {
        DspTonewheelModel::Vintage1958B3 => 0.035,
        DspTonewheelModel::Clean1965A100 => 0.012,
        DspTonewheelModel::MellowC3 => 0.024,
        DspTonewheelModel::StudioModernEqual => 0.0,
    }
}

#[derive(Debug, Clone)]
pub struct TonewheelGeneratorBank {
    sample_rate: f64,
    model: DspTonewheelModel,
    phases: [f64; ORGAN_DSP_TONEWHEEL_COUNT],
    phase_inc: [f64; ORGAN_DSP_TONEWHEEL_COUNT],
    wheel_taper: [f64; ORGAN_DSP_TONEWHEEL_COUNT],
    key_down: [bool; ORGAN_DSP_KEY_COUNT],
    key_vel: [f64; ORGAN_DSP_KEY_COUNT],
    key_env: [f64; ORGAN_DSP_KEY_COUNT],
    active_keys: u8,
    contact_attack_alpha: f64,
    contact_release_alpha: f64,
    click_env: f64,
    click_decay_coeff: f64,
    click_hp_prev_in: f64,
    click_hp_prev_out: f64,
    click_hp_coeff: f64,
    rng: SplitMix64,
    percussion: HarmonicPercussionUnit,
    drawbar_levels: [f64; ORGAN_DSP_DRAWBAR_COUNT],
    meter_release_coeff: f64,
    foldback_table: [[usize; ORGAN_DSP_DRAWBAR_COUNT]; ORGAN_DSP_KEY_COUNT],
}

impl TonewheelGeneratorBank {
    pub fn new(sample_rate: f64, model: DspTonewheelModel) -> Self {
        let sr = sample_rate.max(8_000.0);
        let mut foldback_table = [[0_usize; ORGAN_DSP_DRAWBAR_COUNT]; ORGAN_DSP_KEY_COUNT];
        let mut key_idx = 0;
        while key_idx < ORGAN_DSP_KEY_COUNT {
            let mut db_idx = 0;
            while db_idx < ORGAN_DSP_DRAWBAR_COUNT {
                foldback_table[key_idx][db_idx] = foldback_wheel_index(key_idx, db_idx);
                db_idx += 1;
            }
            key_idx += 1;
        }

        let mut bank = Self {
            sample_rate: sr,
            model,
            phases: [0.0; ORGAN_DSP_TONEWHEEL_COUNT],
            phase_inc: [0.0; ORGAN_DSP_TONEWHEEL_COUNT],
            wheel_taper: [1.0; ORGAN_DSP_TONEWHEEL_COUNT],
            key_down: [false; ORGAN_DSP_KEY_COUNT],
            key_vel: [0.0; ORGAN_DSP_KEY_COUNT],
            key_env: [0.0; ORGAN_DSP_KEY_COUNT],
            active_keys: 0,
            contact_attack_alpha: 1.0 - (-1.0 / (0.0008 * sr)).exp(),
            contact_release_alpha: 1.0 - (-1.0 / (0.0020 * sr)).exp(),
            click_env: 0.0,
            click_decay_coeff: (-1.0 / (0.0025 * sr)).exp(),
            click_hp_prev_in: 0.0,
            click_hp_prev_out: 0.0,
            click_hp_coeff: (-TAU * 2200.0 / sr).exp(),
            rng: SplitMix64::new(KEY_CLICK_SEED),
            percussion: HarmonicPercussionUnit::new(sr),
            drawbar_levels: [0.0; ORGAN_DSP_DRAWBAR_COUNT],
            meter_release_coeff: (-1.0 / (0.080 * sr)).exp(),
            foldback_table,
        };
        bank.rebuild_wheel_table(model);
        bank.init_deterministic_phases();
        bank
    }

    fn init_deterministic_phases(&mut self) {
        let mut w = 0;
        while w < ORGAN_DSP_TONEWHEEL_COUNT {
            let frac = ((w as u64).wrapping_mul(2_654_435_761) & 0xFFFF) as f64 / 65536.0;
            self.phases[w] = frac * TAU;
            w += 1;
        }
    }

    pub fn set_model(&mut self, model: DspTonewheelModel) {
        if self.model != model {
            self.rebuild_wheel_table(model);
        }
    }

    fn rebuild_wheel_table(&mut self, model: DspTonewheelModel) {
        self.model = model;
        let nyquist_guard = self.sample_rate * 0.45;
        let mut w = 0;
        while w < ORGAN_DSP_TONEWHEEL_COUNT {
            let freq = compute_wheel_frequency(w, model).min(nyquist_guard);
            self.phase_inc[w] = TAU * freq / self.sample_rate;
            self.wheel_taper[w] = compute_wheel_taper(w, model);
            w += 1;
        }
    }

    pub fn reset(&mut self) {
        self.init_deterministic_phases();
        self.key_down = [false; ORGAN_DSP_KEY_COUNT];
        self.key_vel = [0.0; ORGAN_DSP_KEY_COUNT];
        self.key_env = [0.0; ORGAN_DSP_KEY_COUNT];
        self.active_keys = 0;
        self.click_env = 0.0;
        self.click_hp_prev_in = 0.0;
        self.click_hp_prev_out = 0.0;
        self.rng.reset();
        self.percussion.reset();
        self.drawbar_levels = [0.0; ORGAN_DSP_DRAWBAR_COUNT];
    }

    pub fn note_on(
        &mut self,
        midi_note: u8,
        velocity: f32,
        percussion_enabled: bool,
        percussion_third: bool,
    ) {
        if midi_note < ORGAN_DSP_MIDI_BASE {
            return;
        }
        let key_idx = usize::from(midi_note - ORGAN_DSP_MIDI_BASE);
        if key_idx >= ORGAN_DSP_KEY_COUNT {
            return;
        }
        let vel = if velocity.is_finite() {
            f64::from(velocity).clamp(0.05, 1.0)
        } else {
            0.8
        };
        let was_all_released = self.active_keys == 0;
        if !self.key_down[key_idx] {
            self.key_down[key_idx] = true;
            self.active_keys = self.active_keys.saturating_add(1);
        }
        self.key_vel[key_idx] = vel;
        self.click_env = (self.click_env + 0.75 * vel).min(1.5);
        if percussion_enabled && was_all_released {
            self.percussion.trigger(key_idx, vel, percussion_third);
        }
    }

    pub fn note_off(&mut self, midi_note: u8) {
        if midi_note < ORGAN_DSP_MIDI_BASE {
            return;
        }
        let key_idx = usize::from(midi_note - ORGAN_DSP_MIDI_BASE);
        if key_idx >= ORGAN_DSP_KEY_COUNT {
            return;
        }
        if self.key_down[key_idx] {
            self.key_down[key_idx] = false;
            self.active_keys = self.active_keys.saturating_sub(1);
            self.click_env = (self.click_env + 0.25).min(1.2);
        }
    }

    pub const fn active_keys(&self) -> u8 {
        self.active_keys
    }

    pub fn harmonic_bar_levels(&self) -> [f32; ORGAN_DSP_DRAWBAR_COUNT] {
        let mut out = [0.0_f32; ORGAN_DSP_DRAWBAR_COUNT];
        let mut i = 0;
        while i < ORGAN_DSP_DRAWBAR_COUNT {
            out[i] = self.drawbar_levels[i].clamp(0.0, 1.0) as f32;
            i += 1;
        }
        out
    }

    #[inline]
    pub fn process_sample(&mut self, params: &DspOrganRotaryParams) -> f64 {
        let drawbars = &params.upper_drawbars;
        let percussion_enabled = params.percussion_enabled;
        let percussion_fast = params.percussion_fast;
        let percussion_soft = params.percussion_soft;
        let key_click_level = f64::from(params.key_click_level);
        let tonewheel_leakage = f64::from(params.tonewheel_leakage);
        let warmth = model_harmonic_warmth(self.model);
        let mut wheel_samples = [0.0_f64; ORGAN_DSP_TONEWHEEL_COUNT];
        let mut leakage_bus = 0.0_f64;
        let mut w = 0;
        while w < ORGAN_DSP_TONEWHEEL_COUNT {
            let phase = self.phases[w];
            let s1 = phase.sin();
            let s = if warmth > 0.0 {
                s1 + warmth * (2.0 * phase).sin()
            } else {
                s1
            } * self.wheel_taper[w];
            wheel_samples[w] = s;
            leakage_bus += s;
            let next_phase = phase + self.phase_inc[w];
            self.phases[w] = if next_phase >= TAU {
                next_phase - TAU
            } else {
                next_phase
            };
            w += 1;
        }

        let mut drawbar_gains = [0.0_f64; ORGAN_DSP_DRAWBAR_COUNT];
        let mut db_idx = 0;
        while db_idx < ORGAN_DSP_DRAWBAR_COUNT {
            let step = f64::from(drawbars[db_idx].min(8));
            let mut g = step / 8.0;
            if percussion_enabled && db_idx == ORGAN_DSP_DRAWBAR_COUNT - 1 {
                g *= 0.25;
            }
            drawbar_gains[db_idx] = g;
            db_idx += 1;
        }

        let mut drawbar_accum = [0.0_f64; ORGAN_DSP_DRAWBAR_COUNT];
        let mut env_sum = 0.0_f64;
        let mut key_idx = 0;
        while key_idx < ORGAN_DSP_KEY_COUNT {
            let target = if self.key_down[key_idx] {
                self.key_vel[key_idx]
            } else {
                0.0
            };
            let current = self.key_env[key_idx];
            let alpha = if target > current {
                self.contact_attack_alpha
            } else {
                self.contact_release_alpha
            };
            let next_env = flush_denormal(current + (target - current) * alpha);
            self.key_env[key_idx] = next_env;

            if next_env > 1e-6 {
                env_sum += next_env;
                let mut d = 0;
                while d < ORGAN_DSP_DRAWBAR_COUNT {
                    let g = drawbar_gains[d];
                    if g > 0.0 {
                        let wheel_i = self.foldback_table[key_idx][d];
                        drawbar_accum[d] += wheel_samples[wheel_i] * next_env * g;
                    }
                    d += 1;
                }
            }
            key_idx += 1;
        }

        let busbar_taper = 1.0 / (1.0 + 0.045 * env_sum);
        let mut organ_sum = 0.0_f64;
        let mut d = 0;
        while d < ORGAN_DSP_DRAWBAR_COUNT {
            let bar_sig = drawbar_accum[d] * busbar_taper;
            organ_sum += bar_sig;
            let bar_abs = bar_sig.abs().min(1.0);
            let prev_meter = self.drawbar_levels[d];
            self.drawbar_levels[d] = if bar_abs > prev_meter {
                bar_abs
            } else {
                flush_denormal(prev_meter * self.meter_release_coeff)
            };
            d += 1;
        }

        let perc_sig = self.percussion.process_sample(
            &wheel_samples,
            percussion_enabled,
            percussion_fast,
            percussion_soft,
        );

        let click_sig = if self.click_env > 1e-6 && key_click_level > 0.0 {
            let noise = self.rng.next_bipolar() * self.click_env;
            let hp = self.click_hp_coeff * (self.click_hp_prev_out + noise - self.click_hp_prev_in);
            self.click_hp_prev_in = noise;
            self.click_hp_prev_out = flush_denormal(hp);
            self.click_env = flush_denormal(self.click_env * self.click_decay_coeff);
            self.click_hp_prev_out * key_click_level * 0.35
        } else {
            self.click_env = 0.0;
            self.click_hp_prev_in = 0.0;
            self.click_hp_prev_out = 0.0;
            0.0
        };

        let leakage_sig = leakage_bus * (tonewheel_leakage * 0.0025);
        flush_denormal((organ_sum * 0.22) + (perc_sig * 0.28) + click_sig + leakage_sig)
    }
}
