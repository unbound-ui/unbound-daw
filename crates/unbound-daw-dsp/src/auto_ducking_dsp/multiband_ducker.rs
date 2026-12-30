use std::f64::consts::{FRAC_1_SQRT_2, PI};

use crate::smoother::flush_denormal;

use super::config::{AutoDuckingConfig, MIN_DUCK_DEPTH_DB, validate_sample_rate};
use super::error::AutoDuckingDspError;
use super::lookahead::LookaheadDelayLine;
use super::telemetry::{AutoDuckingTelemetry, DuckingPhase};

pub const CROSSOVER_LOW_MID_HZ: f64 = 250.0;
pub const CROSSOVER_MID_HIGH_HZ: f64 = 4_000.0;

const DETECTOR_ATTACK_MS: f64 = 2.0;
const DETECTOR_RELEASE_MS: f64 = 10.0;
const SPEECH_HYSTERESIS_DB: f64 = 2.0;
const ACTIVITY_KNEE_DB: f64 = 12.0;
const SETTLE_EPSILON_DB: f64 = 0.05;
const IDLE_EPSILON_DB: f64 = 1e-4;
const LINEAR_FLOOR: f64 = 1e-12;

#[inline]
fn sanitize_sample(sample: f32) -> f64 {
    if sample.is_finite() {
        flush_denormal(f64::from(sample))
    } else {
        0.0
    }
}

#[inline]
fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db * 0.05)
}

#[inline]
fn time_constant_alpha(ms: f64, sample_rate_hz: f64, factor: f64) -> f64 {
    let samples = (ms * 0.001 * sample_rate_hz).max(1.0);
    (1.0 - (-factor / samples).exp()).clamp(1e-6, 1.0)
}

#[derive(Debug, Clone, Copy)]
struct BiquadSection {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl BiquadSection {
    fn butterworth_lowpass(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let clamped_fc = cutoff_hz.clamp(10.0, sample_rate_hz * 0.45);
        let w0 = 2.0 * PI * clamped_fc / sample_rate_hz;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * FRAC_1_SQRT_2);
        let inv_a0 = 1.0 / (1.0 + alpha);
        let b0 = (1.0 - cos_w0) * 0.5 * inv_a0;
        let b1 = (1.0 - cos_w0) * inv_a0;
        let b2 = b0;
        let a1 = (-2.0 * cos_w0) * inv_a0;
        let a2 = (1.0 - alpha) * inv_a0;
        Self {
            b0,
            b1,
            b2,
            a1,
            a2,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn butterworth_highpass(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let clamped_fc = cutoff_hz.clamp(10.0, sample_rate_hz * 0.45);
        let w0 = 2.0 * PI * clamped_fc / sample_rate_hz;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * FRAC_1_SQRT_2);
        let inv_a0 = 1.0 / (1.0 + alpha);
        let b0 = (1.0 + cos_w0) * 0.5 * inv_a0;
        let b1 = -(1.0 + cos_w0) * inv_a0;
        let b2 = b0;
        let a1 = (-2.0 * cos_w0) * inv_a0;
        let a2 = (1.0 - alpha) * inv_a0;
        Self {
            b0,
            b1,
            b2,
            a1,
            a2,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn allpass_second_order(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let clamped_fc = cutoff_hz.clamp(10.0, sample_rate_hz * 0.45);
        let w0 = 2.0 * PI * clamped_fc / sample_rate_hz;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * FRAC_1_SQRT_2);
        let inv_a0 = 1.0 / (1.0 + alpha);
        let b0 = (1.0 - alpha) * inv_a0;
        let b1 = (-2.0 * cos_w0) * inv_a0;
        let b2 = 1.0;
        let a1 = b1;
        let a2 = b0;
        Self {
            b0,
            b1,
            b2,
            a1,
            a2,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    fn process(&mut self, input: f64) -> f64 {
        let output = flush_denormal(self.b0 * input + self.z1);
        self.z1 = flush_denormal(self.b1 * input - self.a1 * output + self.z2);
        self.z2 = flush_denormal(self.b2 * input - self.a2 * output);
        output
    }
}

#[derive(Debug, Clone, Copy)]
struct Lr4ThreeBandSplitter {
    low_lp_1: BiquadSection,
    low_lp_2: BiquadSection,
    low_ap_high: BiquadSection,
    mid_high_hp_1: BiquadSection,
    mid_high_hp_2: BiquadSection,
    mid_lp_1: BiquadSection,
    mid_lp_2: BiquadSection,
    high_hp_1: BiquadSection,
    high_hp_2: BiquadSection,
}

impl Lr4ThreeBandSplitter {
    fn new(sample_rate_hz: f64) -> Self {
        Self {
            low_lp_1: BiquadSection::butterworth_lowpass(CROSSOVER_LOW_MID_HZ, sample_rate_hz),
            low_lp_2: BiquadSection::butterworth_lowpass(CROSSOVER_LOW_MID_HZ, sample_rate_hz),
            low_ap_high: BiquadSection::allpass_second_order(CROSSOVER_MID_HIGH_HZ, sample_rate_hz),
            mid_high_hp_1: BiquadSection::butterworth_highpass(
                CROSSOVER_LOW_MID_HZ,
                sample_rate_hz,
            ),
            mid_high_hp_2: BiquadSection::butterworth_highpass(
                CROSSOVER_LOW_MID_HZ,
                sample_rate_hz,
            ),
            mid_lp_1: BiquadSection::butterworth_lowpass(CROSSOVER_MID_HIGH_HZ, sample_rate_hz),
            mid_lp_2: BiquadSection::butterworth_lowpass(CROSSOVER_MID_HIGH_HZ, sample_rate_hz),
            high_hp_1: BiquadSection::butterworth_highpass(CROSSOVER_MID_HIGH_HZ, sample_rate_hz),
            high_hp_2: BiquadSection::butterworth_highpass(CROSSOVER_MID_HIGH_HZ, sample_rate_hz),
        }
    }

    fn reset(&mut self) {
        self.low_lp_1.reset();
        self.low_lp_2.reset();
        self.low_ap_high.reset();
        self.mid_high_hp_1.reset();
        self.mid_high_hp_2.reset();
        self.mid_lp_1.reset();
        self.mid_lp_2.reset();
        self.high_hp_1.reset();
        self.high_hp_2.reset();
    }

    #[inline]
    fn split(&mut self, input: f64) -> (f64, f64, f64) {
        let low_raw = self.low_lp_2.process(self.low_lp_1.process(input));
        let low = self.low_ap_high.process(low_raw);
        let mid_high = self
            .mid_high_hp_2
            .process(self.mid_high_hp_1.process(input));
        let mid = self.mid_lp_2.process(self.mid_lp_1.process(mid_high));
        let high = self.high_hp_2.process(self.high_hp_1.process(mid_high));
        (low, mid, high)
    }
}

#[derive(Debug, Clone)]
pub struct SmartSidechainDucker {
    sample_rate_hz: f64,
    config: AutoDuckingConfig,
    delay_samples: usize,
    hold_total_samples: usize,
    det_attack_alpha: f64,
    det_release_alpha: f64,
    env_attack_alpha: f64,
    env_release_alpha: f64,
    delay_l: LookaheadDelayLine,
    delay_r: LookaheadDelayLine,
    splitter_l: Lr4ThreeBandSplitter,
    splitter_r: Lr4ThreeBandSplitter,
    detector_power: f64,
    speech_gate_open: bool,
    hold_remaining_samples: usize,
    current_duck_db: f64,
    phase: DuckingPhase,
}

impl SmartSidechainDucker {
    pub fn new(
        sample_rate_hz: f64,
        config: AutoDuckingConfig,
    ) -> Result<Self, AutoDuckingDspError> {
        validate_sample_rate(sample_rate_hz)?;
        config.validate()?;
        let delay_l = LookaheadDelayLine::new(sample_rate_hz);
        let delay_r = LookaheadDelayLine::new(sample_rate_hz);
        let mut ducker = Self {
            sample_rate_hz,
            config,
            delay_samples: 0,
            hold_total_samples: 0,
            det_attack_alpha: time_constant_alpha(DETECTOR_ATTACK_MS, sample_rate_hz, 1.0),
            det_release_alpha: time_constant_alpha(DETECTOR_RELEASE_MS, sample_rate_hz, 1.0),
            env_attack_alpha: 1.0,
            env_release_alpha: 1.0,
            delay_l,
            delay_r,
            splitter_l: Lr4ThreeBandSplitter::new(sample_rate_hz),
            splitter_r: Lr4ThreeBandSplitter::new(sample_rate_hz),
            detector_power: 0.0,
            speech_gate_open: false,
            hold_remaining_samples: 0,
            current_duck_db: 0.0,
            phase: DuckingPhase::Idle,
        };
        ducker.apply_derived_coefficients();
        Ok(ducker)
    }

    fn apply_derived_coefficients(&mut self) {
        let raw_delay = (self.config.lookahead_ms * 0.001 * self.sample_rate_hz)
            .round()
            .max(0.0) as usize;
        self.delay_samples = raw_delay.min(self.delay_l.max_delay_samples());
        self.hold_total_samples = (self.config.hold_ms * 0.001 * self.sample_rate_hz)
            .round()
            .max(0.0) as usize;
        self.env_attack_alpha =
            time_constant_alpha(self.config.attack_ms, self.sample_rate_hz, 2.2);
        self.env_release_alpha =
            time_constant_alpha(self.config.release_ms, self.sample_rate_hz, 2.2);
    }

    pub fn set_config(&mut self, config: AutoDuckingConfig) -> Result<(), AutoDuckingDspError> {
        config.validate()?;
        self.config = config;
        self.apply_derived_coefficients();
        Ok(())
    }

    pub fn config(&self) -> AutoDuckingConfig {
        self.config
    }

    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub fn latency_samples(&self) -> usize {
        self.delay_samples
    }

    pub fn reset(&mut self) {
        self.delay_l.reset();
        self.delay_r.reset();
        self.splitter_l.reset();
        self.splitter_r.reset();
        self.detector_power = 0.0;
        self.speech_gate_open = false;
        self.hold_remaining_samples = 0;
        self.current_duck_db = 0.0;
        self.phase = DuckingPhase::Idle;
    }

    #[inline]
    fn step_envelope(&mut self, voice_sample: f64) -> f64 {
        let inst_power = voice_sample * voice_sample;
        let det_alpha = if inst_power > self.detector_power {
            self.det_attack_alpha
        } else {
            self.det_release_alpha
        };
        self.detector_power =
            flush_denormal(self.detector_power + det_alpha * (inst_power - self.detector_power));
        let det_rms = self.detector_power.max(0.0).sqrt();
        let det_db = 20.0 * det_rms.max(LINEAR_FLOOR).log10();

        if self.speech_gate_open {
            if det_db < self.config.threshold_dbfs - SPEECH_HYSTERESIS_DB {
                self.speech_gate_open = false;
            }
        } else if det_db >= self.config.threshold_dbfs {
            self.speech_gate_open = true;
        }

        let target_db = self.config.duck_depth_db;
        if self.speech_gate_open {
            self.hold_remaining_samples = self.hold_total_samples;
            self.current_duck_db = flush_denormal(
                self.current_duck_db + self.env_attack_alpha * (target_db - self.current_duck_db),
            );
            if target_db.abs() <= IDLE_EPSILON_DB {
                self.current_duck_db = 0.0;
                self.phase = DuckingPhase::Idle;
            } else if (self.current_duck_db - target_db).abs() <= SETTLE_EPSILON_DB {
                self.phase = DuckingPhase::Holding;
            } else {
                self.phase = DuckingPhase::Attacking;
            }
        } else if self.hold_remaining_samples > 0 && self.current_duck_db < -IDLE_EPSILON_DB {
            self.hold_remaining_samples -= 1;
            self.phase = DuckingPhase::Holding;
        } else if self.current_duck_db < -IDLE_EPSILON_DB {
            self.current_duck_db = flush_denormal(
                self.current_duck_db + self.env_release_alpha * (0.0 - self.current_duck_db),
            );
            if self.current_duck_db.abs() <= IDLE_EPSILON_DB {
                self.current_duck_db = 0.0;
                self.phase = DuckingPhase::Idle;
            } else {
                self.phase = DuckingPhase::Releasing;
            }
        } else {
            self.current_duck_db = 0.0;
            self.phase = DuckingPhase::Idle;
        }

        ((det_db - (self.config.threshold_dbfs - ACTIVITY_KNEE_DB)) / ACTIVITY_KNEE_DB)
            .clamp(0.0, 1.0)
    }

    pub fn process_stereo_block(
        &mut self,
        music_l: &mut [f32],
        music_r: &mut [f32],
        voice_sidechain: &[f32],
    ) -> Result<AutoDuckingTelemetry, AutoDuckingDspError> {
        let len = music_l.len();
        if music_r.len() != len || voice_sidechain.len() != len {
            return Err(AutoDuckingDspError::BufferLengthMismatch {
                music_l: len,
                music_r: music_r.len(),
                voice_sidechain: voice_sidechain.len(),
            });
        }

        if self.config.bypass {
            for i in 0..len {
                let in_l = sanitize_sample(music_l[i]);
                let in_r = sanitize_sample(music_r[i]);
                let out_l = self.delay_l.push_and_read(in_l, self.delay_samples);
                let out_r = self.delay_r.push_and_read(in_r, self.delay_samples);
                music_l[i] = out_l as f32;
                music_r[i] = out_r as f32;
            }
            return Ok(AutoDuckingTelemetry {
                speech_activity: 0.0,
                total_duck_db: 0.0,
                voice_band_duck_db: 0.0,
                phase: DuckingPhase::Idle,
            });
        }

        let mut last_activity = 0.0;
        let low_w = self.config.low_band_weight;
        let mid_w = self.config.voice_band_weight;
        let high_w = self.config.high_band_weight;
        let delay = self.delay_samples;

        for i in 0..len {
            let in_l = sanitize_sample(music_l[i]);
            let in_r = sanitize_sample(music_r[i]);
            let voice = sanitize_sample(voice_sidechain[i]);

            last_activity = self.step_envelope(voice);

            let delayed_l = self.delay_l.push_and_read(in_l, delay);
            let delayed_r = self.delay_r.push_and_read(in_r, delay);

            let duck_db = self.current_duck_db;
            let low_db = (duck_db * low_w).clamp(MIN_DUCK_DEPTH_DB, 0.0);
            let mid_db = (duck_db * mid_w).clamp(MIN_DUCK_DEPTH_DB, 0.0);
            let high_db = (duck_db * high_w).clamp(MIN_DUCK_DEPTH_DB, 0.0);

            let gain_low = db_to_linear(low_db);
            let gain_mid = db_to_linear(mid_db);
            let gain_high = db_to_linear(high_db);

            let (l_low, l_mid, l_high) = self.splitter_l.split(delayed_l);
            let (r_low, r_mid, r_high) = self.splitter_r.split(delayed_r);

            let out_l = flush_denormal(l_low * gain_low + l_mid * gain_mid + l_high * gain_high);
            let out_r = flush_denormal(r_low * gain_low + r_mid * gain_mid + r_high * gain_high);

            music_l[i] = out_l as f32;
            music_r[i] = out_r as f32;
        }

        let voice_band_duck_db =
            (self.current_duck_db * self.config.voice_band_weight).clamp(MIN_DUCK_DEPTH_DB, 0.0);

        Ok(AutoDuckingTelemetry {
            speech_activity: last_activity,
            total_duck_db: self.current_duck_db,
            voice_band_duck_db,
            phase: self.phase,
        })
    }

    pub fn render_offline_stereo(
        sample_rate_hz: f64,
        config: AutoDuckingConfig,
        music_l: &[f32],
        music_r: &[f32],
        voice_sidechain: &[f32],
    ) -> Result<(Vec<f32>, Vec<f32>, AutoDuckingTelemetry), AutoDuckingDspError> {
        let len = music_l.len();
        if music_r.len() != len || voice_sidechain.len() != len {
            return Err(AutoDuckingDspError::BufferLengthMismatch {
                music_l: len,
                music_r: music_r.len(),
                voice_sidechain: voice_sidechain.len(),
            });
        }
        let mut ducker = Self::new(sample_rate_hz, config)?;
        let mut out_l = music_l.to_vec();
        let mut out_r = music_r.to_vec();
        let telemetry = ducker.process_stereo_block(&mut out_l, &mut out_r, voice_sidechain)?;
        Ok((out_l, out_r, telemetry))
    }
}
