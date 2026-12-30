use std::f64::consts::TAU;

use super::{DSP_STEP_COUNT, DspLfoWaveform, sanitize_f64};

fn sanitize_sample_rate(sample_rate: f64) -> f64 {
    sanitize_f64(sample_rate).clamp(8_000.0, 384_000.0)
}

#[derive(Debug, Clone, Copy)]
struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next_bipolar(&mut self) -> f64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        let unit = ((z >> 11) as f64) * (1.0 / ((1_u64 << 53) as f64));
        unit * 2.0 - 1.0
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct EnvelopeConfig {
    pub enabled: bool,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub sensitivity: f64,
    pub hp_hz: f64,
}

#[derive(Debug, Clone)]
pub(crate) struct EnvelopeFollower {
    sample_rate: f64,
    hp_prev_x: f64,
    hp_prev_y: f64,
    level: f64,
}

impl EnvelopeFollower {
    pub(crate) fn new(sample_rate: f64) -> Self {
        Self {
            sample_rate: sanitize_sample_rate(sample_rate),
            hp_prev_x: 0.0,
            hp_prev_y: 0.0,
            level: 0.0,
        }
    }

    pub(crate) fn set_sample_rate(&mut self, sample_rate: f64) {
        self.sample_rate = sanitize_sample_rate(sample_rate);
    }

    pub(crate) fn reset(&mut self) {
        self.hp_prev_x = 0.0;
        self.hp_prev_y = 0.0;
        self.level = 0.0;
    }

    pub(crate) fn tick(&mut self, in_l: f64, in_r: f64, cfg: EnvelopeConfig) -> f64 {
        if !cfg.enabled {
            self.hp_prev_x = 0.0;
            self.hp_prev_y = 0.0;
            let decay = (-1.0 / (0.02 * self.sample_rate)).exp();
            self.level = sanitize_f64(self.level * decay);
            return 0.0;
        }

        let mono = 0.5 * (sanitize_f64(in_l) + sanitize_f64(in_r));
        let hp_cutoff = sanitize_f64(cfg.hp_hz)
            .clamp(20.0, 2_000.0)
            .min(0.45 * self.sample_rate);
        let dt = 1.0 / self.sample_rate;
        let rc = 1.0 / (TAU * hp_cutoff);
        let alpha_hp = rc / (rc + dt);
        let hp_y = sanitize_f64(alpha_hp * (self.hp_prev_y + mono - self.hp_prev_x));
        self.hp_prev_x = mono;
        self.hp_prev_y = hp_y;

        let rectified = hp_y.abs();
        let attack_s = sanitize_f64(cfg.attack_ms).clamp(1.0, 150.0) * 0.001;
        let release_s = sanitize_f64(cfg.release_ms).clamp(10.0, 1_200.0) * 0.001;
        let time_s = if rectified > self.level {
            attack_s
        } else {
            release_s
        };
        let coeff = (-1.0 / (time_s * self.sample_rate)).exp();
        self.level = sanitize_f64(rectified + coeff * (self.level - rectified));

        let sens = sanitize_f64(cfg.sensitivity).clamp(0.0, 4.0);
        (self.level * sens).clamp(0.0, 1.0)
    }
}

#[derive(Debug, Clone)]
pub(crate) struct StereoLfo {
    sample_rate: f64,
    phase_l: f64,
    rng_l: SplitMix64,
    rng_r: SplitMix64,
    hold_l: f64,
    hold_r: f64,
}

const LFO_SEED_L: u64 = 0xD1B5_4A32_D192_ED03;
const LFO_SEED_R: u64 = 0x94D0_49BB_1331_11EB;

impl StereoLfo {
    pub(crate) fn new(sample_rate: f64) -> Self {
        let mut rng_l = SplitMix64::new(LFO_SEED_L);
        let mut rng_r = SplitMix64::new(LFO_SEED_R);
        let hold_l = rng_l.next_bipolar();
        let hold_r = rng_r.next_bipolar();
        Self {
            sample_rate: sanitize_sample_rate(sample_rate),
            phase_l: 0.0,
            rng_l,
            rng_r,
            hold_l,
            hold_r,
        }
    }

    pub(crate) fn set_sample_rate(&mut self, sample_rate: f64) {
        self.sample_rate = sanitize_sample_rate(sample_rate);
    }

    pub(crate) fn reset(&mut self) {
        self.phase_l = 0.0;
        self.rng_l = SplitMix64::new(LFO_SEED_L);
        self.rng_r = SplitMix64::new(LFO_SEED_R);
        self.hold_l = self.rng_l.next_bipolar();
        self.hold_r = self.rng_r.next_bipolar();
    }

    pub(crate) fn tick(
        &mut self,
        enabled: bool,
        waveform: DspLfoWaveform,
        rate_hz: f64,
        stereo_phase_deg: f64,
    ) -> (f64, f64) {
        if !enabled {
            return (0.0, 0.0);
        }

        let rate = sanitize_f64(rate_hz).clamp(0.05, 20.0);
        let offset = (sanitize_f64(stereo_phase_deg) / 360.0).rem_euclid(1.0);
        let phase_l = self.phase_l;
        let phase_r = (phase_l + offset).rem_euclid(1.0);

        let val_l = eval_waveform(waveform, phase_l, self.hold_l);
        let val_r = eval_waveform(waveform, phase_r, self.hold_r);

        let inc = rate / self.sample_rate;
        let next_unwrapped_l = phase_l + inc;
        if next_unwrapped_l >= 1.0 {
            self.hold_l = self.rng_l.next_bipolar();
        }
        if (phase_l + offset).floor() < (next_unwrapped_l + offset).floor() {
            self.hold_r = self.rng_r.next_bipolar();
        }
        self.phase_l = next_unwrapped_l.rem_euclid(1.0);

        (
            sanitize_f64(val_l).clamp(-1.0, 1.0),
            sanitize_f64(val_r).clamp(-1.0, 1.0),
        )
    }
}

fn eval_waveform(waveform: DspLfoWaveform, phase: f64, held: f64) -> f64 {
    match waveform {
        DspLfoWaveform::Sine => (phase * TAU).sin(),
        DspLfoWaveform::Triangle => 1.0 - 4.0 * ((phase + 0.25).rem_euclid(1.0) - 0.5).abs(),
        DspLfoWaveform::Sawtooth => phase * 2.0 - 1.0,
        DspLfoWaveform::Square => {
            if phase < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
        DspLfoWaveform::SampleHold => held,
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct StepSeqConfig {
    pub enabled: bool,
    pub active_count: u8,
    pub rate_hz: f64,
    pub glide_ms: f64,
    pub swing: f64,
}

#[derive(Debug, Clone)]
pub(crate) struct StepSequencer {
    sample_rate: f64,
    phase: f64,
    active_step: usize,
    smoothed_value: f64,
}

impl StepSequencer {
    pub(crate) fn new(sample_rate: f64) -> Self {
        Self {
            sample_rate: sanitize_sample_rate(sample_rate),
            phase: 0.0,
            active_step: 0,
            smoothed_value: 0.0,
        }
    }

    pub(crate) fn set_sample_rate(&mut self, sample_rate: f64) {
        self.sample_rate = sanitize_sample_rate(sample_rate);
    }

    pub(crate) fn reset(&mut self) {
        self.phase = 0.0;
        self.active_step = 0;
        self.smoothed_value = 0.0;
    }

    pub(crate) fn tick(&mut self, cfg: StepSeqConfig, steps: &[f32; DSP_STEP_COUNT]) -> (u8, f64) {
        let count = usize::from(cfg.active_count.clamp(2, DSP_STEP_COUNT as u8));
        if self.active_step >= count {
            self.active_step %= count;
        }

        if !cfg.enabled {
            let decay = (-1.0 / (0.02 * self.sample_rate)).exp();
            self.smoothed_value = sanitize_f64(self.smoothed_value * decay);
            return (self.active_step as u8, 0.0);
        }

        let rate = sanitize_f64(cfg.rate_hz).clamp(0.05, 40.0);
        let sw = sanitize_f64(cfg.swing).clamp(0.0, 0.5);
        let duration_factor = if (self.active_step & 1) == 0 {
            1.0 + sw
        } else {
            1.0 - sw
        };
        self.phase += rate / (self.sample_rate * duration_factor);
        if self.phase >= 1.0 {
            self.phase -= 1.0;
            self.active_step = (self.active_step + 1) % count;
        }

        let target = sanitize_f64(f64::from(steps[self.active_step])).clamp(-1.0, 1.0);
        let g_ms = sanitize_f64(cfg.glide_ms).clamp(0.0, 500.0);
        if g_ms <= 0.001 {
            self.smoothed_value = target;
        } else {
            let coeff = (-1.0 / ((g_ms * 0.001) * self.sample_rate)).exp();
            self.smoothed_value = sanitize_f64(target + coeff * (self.smoothed_value - target));
        }

        (self.active_step as u8, self.smoothed_value.clamp(-1.0, 1.0))
    }
}
