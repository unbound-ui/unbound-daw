use std::f64::consts::TAU;

pub const DEFAULT_SH_SEED: u32 = 0x9E37_79B9;
pub const DENORMAL_FLUSH_THRESHOLD: f32 = 1.0e-24;
pub const MAX_LFO_RATE_HZ: f32 = 1000.0;
pub const MAX_SMOOTHING_MS: f32 = 10_000.0;
pub const MAX_ENV_TIME_MS: f32 = 60_000.0;
pub const MIN_SAMPLE_RATE_HZ: f32 = 1.0;
pub const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;

#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
pub enum LfoEnvelopeError {
    #[error("invalid sample rate: {0}")]
    InvalidSampleRate(f32),
    #[error("invalid parameter {name}: {value}")]
    InvalidParameter { name: &'static str, value: f32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LfoPolarity {
    Bipolar,
    Unipolar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LfoWaveform {
    Sine,
    Triangle,
    SawUp,
    SawDown,
    Square,
    SampleAndHold,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LfoParams {
    pub waveform: LfoWaveform,
    pub rate_hz: f32,
    pub phase_offset: f32,
    pub depth: f32,
    pub smoothing_ms: f32,
}

impl Default for LfoParams {
    fn default() -> Self {
        Self {
            waveform: LfoWaveform::Sine,
            rate_hz: 1.0,
            phase_offset: 0.0,
            depth: 1.0,
            smoothing_ms: 0.0,
        }
    }
}

impl LfoParams {
    pub fn validated(&self) -> Result<Self, LfoEnvelopeError> {
        if !self.rate_hz.is_finite() || self.rate_hz < 0.0 || self.rate_hz > MAX_LFO_RATE_HZ {
            return Err(LfoEnvelopeError::InvalidParameter {
                name: "rate_hz",
                value: self.rate_hz,
            });
        }
        if !self.phase_offset.is_finite() {
            return Err(LfoEnvelopeError::InvalidParameter {
                name: "phase_offset",
                value: self.phase_offset,
            });
        }
        if !self.depth.is_finite() || self.depth < 0.0 || self.depth > 1.0 {
            return Err(LfoEnvelopeError::InvalidParameter {
                name: "depth",
                value: self.depth,
            });
        }
        if !self.smoothing_ms.is_finite()
            || self.smoothing_ms < 0.0
            || self.smoothing_ms > MAX_SMOOTHING_MS
        {
            return Err(LfoEnvelopeError::InvalidParameter {
                name: "smoothing_ms",
                value: self.smoothing_ms,
            });
        }
        Ok(*self)
    }

    #[must_use]
    pub fn sanitized(&self) -> Self {
        Self {
            waveform: self.waveform,
            rate_hz: sanitize_finite(self.rate_hz, 0.0).clamp(0.0, MAX_LFO_RATE_HZ),
            phase_offset: wrap_phase(self.phase_offset),
            depth: sanitize_finite(self.depth, 0.0).clamp(0.0, 1.0),
            smoothing_ms: sanitize_finite(self.smoothing_ms, 0.0).clamp(0.0, MAX_SMOOTHING_MS),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdsrStage {
    Idle,
    Attack,
    Decay,
    Sustain,
    Release,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AdsrParams {
    pub attack_ms: f32,
    pub decay_ms: f32,
    pub sustain_level: f32,
    pub release_ms: f32,
}

impl Default for AdsrParams {
    fn default() -> Self {
        Self {
            attack_ms: 10.0,
            decay_ms: 100.0,
            sustain_level: 0.7,
            release_ms: 150.0,
        }
    }
}

impl AdsrParams {
    pub fn validated(&self) -> Result<Self, LfoEnvelopeError> {
        if !self.attack_ms.is_finite() || self.attack_ms < 0.0 || self.attack_ms > MAX_ENV_TIME_MS {
            return Err(LfoEnvelopeError::InvalidParameter {
                name: "attack_ms",
                value: self.attack_ms,
            });
        }
        if !self.decay_ms.is_finite() || self.decay_ms < 0.0 || self.decay_ms > MAX_ENV_TIME_MS {
            return Err(LfoEnvelopeError::InvalidParameter {
                name: "decay_ms",
                value: self.decay_ms,
            });
        }
        if !self.sustain_level.is_finite() || self.sustain_level < 0.0 || self.sustain_level > 1.0 {
            return Err(LfoEnvelopeError::InvalidParameter {
                name: "sustain_level",
                value: self.sustain_level,
            });
        }
        if !self.release_ms.is_finite()
            || self.release_ms < 0.0
            || self.release_ms > MAX_ENV_TIME_MS
        {
            return Err(LfoEnvelopeError::InvalidParameter {
                name: "release_ms",
                value: self.release_ms,
            });
        }
        Ok(*self)
    }

    #[must_use]
    pub fn sanitized(&self) -> Self {
        Self {
            attack_ms: sanitize_finite(self.attack_ms, 0.0).clamp(0.0, MAX_ENV_TIME_MS),
            decay_ms: sanitize_finite(self.decay_ms, 0.0).clamp(0.0, MAX_ENV_TIME_MS),
            sustain_level: sanitize_finite(self.sustain_level, 0.0).clamp(0.0, 1.0),
            release_ms: sanitize_finite(self.release_ms, 0.0).clamp(0.0, MAX_ENV_TIME_MS),
        }
    }
}

#[must_use]
pub fn sanitize_finite(value: f32, fallback: f32) -> f32 {
    if value.is_finite() { value } else { fallback }
}

#[must_use]
pub fn flush_denormal(value: f32) -> f32 {
    if value.abs() < DENORMAL_FLUSH_THRESHOLD {
        0.0
    } else {
        value
    }
}

#[must_use]
pub fn sanitize_sample_bipolar(value: f32) -> f32 {
    flush_denormal(sanitize_finite(value, 0.0).clamp(-1.0, 1.0))
}

#[must_use]
pub fn sanitize_sample_unipolar(value: f32) -> f32 {
    flush_denormal(sanitize_finite(value, 0.0).clamp(0.0, 1.0))
}

#[must_use]
pub fn wrap_phase(phase: f32) -> f32 {
    if !phase.is_finite() {
        return 0.0;
    }
    let wrapped = phase.rem_euclid(1.0);
    if wrapped >= 1.0 || wrapped < 0.0 {
        0.0
    } else {
        flush_denormal(wrapped)
    }
}

fn wrap_phase_f64(phase: f64) -> f64 {
    if !phase.is_finite() {
        return 0.0;
    }
    let wrapped = phase.rem_euclid(1.0);
    if wrapped >= 1.0 || wrapped < 0.0 {
        0.0
    } else {
        wrapped
    }
}

fn validate_sample_rate(sample_rate_hz: f32) -> Result<f32, LfoEnvelopeError> {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(LfoEnvelopeError::InvalidSampleRate(sample_rate_hz));
    }
    Ok(sample_rate_hz)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Xorshift32 {
    state: u32,
}

impl Xorshift32 {
    #[must_use]
    pub const fn new(seed: u32) -> Self {
        let initial = if seed == 0 { DEFAULT_SH_SEED } else { seed };
        Self { state: initial }
    }

    pub const fn reset(&mut self, seed: u32) {
        self.state = if seed == 0 { DEFAULT_SH_SEED } else { seed };
    }

    #[must_use]
    pub const fn next_u32(&mut self) -> u32 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.state = if x == 0 { DEFAULT_SH_SEED } else { x };
        self.state
    }

    #[must_use]
    pub fn next_bipolar_f32(&mut self) -> f32 {
        let raw = self.next_u32() as f64;
        let normalized = (raw / (u32::MAX as f64)) * 2.0 - 1.0;
        sanitize_sample_bipolar(normalized as f32)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OnePoleSmoother {
    coeff: f32,
    state: f32,
}

impl OnePoleSmoother {
    #[must_use]
    pub fn new(sample_rate_hz: f32, smoothing_ms: f32, initial: f32) -> Self {
        let mut smoother = Self {
            coeff: 0.0,
            state: flush_denormal(sanitize_finite(initial, 0.0)),
        };
        smoother.set_smoothing_ms(sample_rate_hz, smoothing_ms);
        smoother
    }

    pub fn set_smoothing_ms(&mut self, sample_rate_hz: f32, smoothing_ms: f32) {
        let sr = sanitize_finite(sample_rate_hz, 48_000.0).max(MIN_SAMPLE_RATE_HZ) as f64;
        let ms = sanitize_finite(smoothing_ms, 0.0).clamp(0.0, MAX_SMOOTHING_MS) as f64;
        if ms <= 0.0 {
            self.coeff = 0.0;
        } else {
            let tau_samples = (ms * 0.001) * sr;
            let coeff = (-1.0 / tau_samples).exp();
            self.coeff = coeff.clamp(0.0, 0.999_999) as f32;
        }
    }

    pub fn reset(&mut self, value: f32) {
        self.state = flush_denormal(sanitize_finite(value, 0.0));
    }

    #[must_use]
    pub fn process(&mut self, target: f32) -> f32 {
        let clean_target = sanitize_finite(target, 0.0);
        if self.coeff <= 0.0 {
            self.state = flush_denormal(clean_target);
        } else {
            let next = self.coeff * self.state + (1.0 - self.coeff) * clean_target;
            self.state = flush_denormal(sanitize_finite(next, clean_target));
        }
        self.state
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LfoProcessor {
    sample_rate_hz: f32,
    params: LfoParams,
    polarity: LfoPolarity,
    phase: f64,
    phase_inc: f64,
    sh_seed: u32,
    rng: Xorshift32,
    held_value: f32,
    smoother: OnePoleSmoother,
}

impl LfoProcessor {
    pub fn new(
        sample_rate_hz: f32,
        params: LfoParams,
        polarity: LfoPolarity,
        seed: u32,
    ) -> Result<Self, LfoEnvelopeError> {
        let sr = validate_sample_rate(sample_rate_hz)?;
        let valid_params = params.validated()?;
        let sh_seed = if seed == 0 { DEFAULT_SH_SEED } else { seed };
        let mut rng = Xorshift32::new(sh_seed);
        let held_value = rng.next_bipolar_f32();
        let phase_inc = (valid_params.rate_hz as f64) / (sr as f64);
        let mut processor = Self {
            sample_rate_hz: sr,
            params: valid_params,
            polarity,
            phase: 0.0,
            phase_inc,
            sh_seed,
            rng,
            held_value,
            smoother: OnePoleSmoother::new(sr, valid_params.smoothing_ms, 0.0),
        };
        let initial = processor.evaluate_current_raw();
        processor.smoother.reset(initial);
        Ok(processor)
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f32) -> Result<(), LfoEnvelopeError> {
        let sr = validate_sample_rate(sample_rate_hz)?;
        self.sample_rate_hz = sr;
        self.phase_inc = (self.params.rate_hz as f64) / (sr as f64);
        self.smoother.set_smoothing_ms(sr, self.params.smoothing_ms);
        Ok(())
    }

    pub fn set_params(&mut self, params: LfoParams) -> Result<(), LfoEnvelopeError> {
        let valid = params.validated()?;
        self.params = valid;
        self.phase_inc = (valid.rate_hz as f64) / (self.sample_rate_hz as f64);
        self.smoother
            .set_smoothing_ms(self.sample_rate_hz, valid.smoothing_ms);
        Ok(())
    }

    pub fn set_params_clamped(&mut self, params: LfoParams) {
        let clean = params.sanitized();
        self.params = clean;
        self.phase_inc = (clean.rate_hz as f64) / (self.sample_rate_hz as f64);
        self.smoother
            .set_smoothing_ms(self.sample_rate_hz, clean.smoothing_ms);
    }

    pub fn set_polarity(&mut self, polarity: LfoPolarity) {
        self.polarity = polarity;
    }

    pub fn reset_phase(&mut self) {
        self.phase = 0.0;
        self.rng.reset(self.sh_seed);
        self.held_value = self.rng.next_bipolar_f32();
        let initial = self.evaluate_current_raw();
        self.smoother.reset(initial);
    }

    pub fn sync_to_phase(&mut self, normalized_phase: f32) {
        self.phase = wrap_phase_f64(sanitize_finite(normalized_phase, 0.0) as f64);
    }

    #[must_use]
    pub const fn current_phase(&self) -> f64 {
        self.phase
    }

    #[must_use]
    pub const fn params(&self) -> LfoParams {
        self.params
    }

    #[must_use]
    pub const fn polarity(&self) -> LfoPolarity {
        self.polarity
    }

    fn evaluate_current_raw(&self) -> f32 {
        let offset = sanitize_finite(self.params.phase_offset, 0.0) as f64;
        let p = wrap_phase_f64(self.phase + offset);
        let bipolar = match self.params.waveform {
            LfoWaveform::Sine => (p * TAU).sin() as f32,
            LfoWaveform::Triangle => {
                if p < 0.25 {
                    (p * 4.0) as f32
                } else if p < 0.75 {
                    (2.0 - p * 4.0) as f32
                } else {
                    (p * 4.0 - 4.0) as f32
                }
            }
            LfoWaveform::SawUp => (p * 2.0 - 1.0) as f32,
            LfoWaveform::SawDown => (1.0 - p * 2.0) as f32,
            LfoWaveform::Square => {
                if p < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            }
            LfoWaveform::SampleAndHold => self.held_value,
        };
        let depth = sanitize_finite(self.params.depth, 0.0).clamp(0.0, 1.0);
        let scaled = sanitize_sample_bipolar(bipolar) * depth;
        match self.polarity {
            LfoPolarity::Bipolar => sanitize_sample_bipolar(scaled),
            LfoPolarity::Unipolar => sanitize_sample_unipolar(scaled * 0.5 + 0.5),
        }
    }

    #[must_use]
    pub fn next_sample(&mut self) -> f32 {
        let raw = self.evaluate_current_raw();
        let smoothed = self.smoother.process(raw);
        let output = match self.polarity {
            LfoPolarity::Bipolar => sanitize_sample_bipolar(smoothed),
            LfoPolarity::Unipolar => sanitize_sample_unipolar(smoothed),
        };
        let next_phase = self.phase + self.phase_inc;
        if next_phase >= 1.0 {
            self.phase = wrap_phase_f64(next_phase);
            if matches!(self.params.waveform, LfoWaveform::SampleAndHold) {
                self.held_value = self.rng.next_bipolar_f32();
            }
        } else {
            self.phase = wrap_phase_f64(next_phase);
        }
        output
    }

    pub fn process_block(&mut self, out: &mut [f32]) {
        for slot in out {
            *slot = self.next_sample();
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AdsrEnvelope {
    sample_rate_hz: f32,
    params: AdsrParams,
    stage: AdsrStage,
    value: f32,
    release_start_value: f32,
    attack_step: f32,
    decay_step: f32,
    release_step: f32,
}

impl AdsrEnvelope {
    pub fn new(sample_rate_hz: f32, params: AdsrParams) -> Result<Self, LfoEnvelopeError> {
        let sr = validate_sample_rate(sample_rate_hz)?;
        let valid = params.validated()?;
        let mut env = Self {
            sample_rate_hz: sr,
            params: valid,
            stage: AdsrStage::Idle,
            value: 0.0,
            release_start_value: 0.0,
            attack_step: 1.0,
            decay_step: 1.0,
            release_step: 1.0,
        };
        env.recompute_steps();
        Ok(env)
    }

    fn recompute_steps(&mut self) {
        let sr = self.sample_rate_hz as f64;
        self.attack_step = Self::ms_to_step(sr, self.params.attack_ms, 1.0);
        let decay_span = (1.0 - self.params.sustain_level).max(0.0);
        self.decay_step = Self::ms_to_step(sr, self.params.decay_ms, decay_span);
        let release_span = self.release_start_value.max(0.0);
        self.release_step = Self::ms_to_step(sr, self.params.release_ms, release_span);
    }

    fn ms_to_step(sample_rate_hz: f64, duration_ms: f32, span: f32) -> f32 {
        let clean_ms = sanitize_finite(duration_ms, 0.0).clamp(0.0, MAX_ENV_TIME_MS) as f64;
        let clean_span = sanitize_finite(span, 0.0).max(0.0) as f64;
        if clean_ms <= 0.0 || clean_span <= 0.0 {
            return 1.0;
        }
        let samples = (clean_ms * 0.001 * sample_rate_hz).max(1.0);
        (clean_span / samples) as f32
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f32) -> Result<(), LfoEnvelopeError> {
        let sr = validate_sample_rate(sample_rate_hz)?;
        self.sample_rate_hz = sr;
        self.recompute_steps();
        Ok(())
    }

    pub fn set_params(&mut self, params: AdsrParams) -> Result<(), LfoEnvelopeError> {
        let valid = params.validated()?;
        self.params = valid;
        self.recompute_steps();
        Ok(())
    }

    pub fn set_params_clamped(&mut self, params: AdsrParams) {
        self.params = params.sanitized();
        self.recompute_steps();
    }

    pub fn note_on(&mut self) {
        if self.params.attack_ms <= 0.0 {
            self.value = 1.0;
            if self.params.decay_ms <= 0.0 {
                self.value = sanitize_sample_unipolar(self.params.sustain_level);
                self.stage = AdsrStage::Sustain;
            } else {
                self.stage = AdsrStage::Decay;
            }
        } else {
            self.stage = AdsrStage::Attack;
        }
        self.recompute_steps();
    }

    pub fn note_off(&mut self) {
        if self.stage == AdsrStage::Idle {
            return;
        }
        if self.params.release_ms <= 0.0 || self.value <= 0.0 {
            self.value = 0.0;
            self.release_start_value = 0.0;
            self.stage = AdsrStage::Idle;
        } else {
            self.release_start_value = sanitize_sample_unipolar(self.value);
            self.release_step = Self::ms_to_step(
                self.sample_rate_hz as f64,
                self.params.release_ms,
                self.release_start_value,
            );
            self.stage = AdsrStage::Release;
        }
    }

    pub fn reset(&mut self) {
        self.stage = AdsrStage::Idle;
        self.value = 0.0;
        self.release_start_value = 0.0;
    }

    #[must_use]
    pub const fn stage(&self) -> AdsrStage {
        self.stage
    }

    #[must_use]
    pub fn current_value(&self) -> f32 {
        sanitize_sample_unipolar(self.value)
    }

    #[must_use]
    pub const fn is_active(&self) -> bool {
        !matches!(self.stage, AdsrStage::Idle)
    }

    #[must_use]
    pub fn next_sample(&mut self) -> f32 {
        match self.stage {
            AdsrStage::Idle => {
                self.value = 0.0;
            }
            AdsrStage::Attack => {
                let next = sanitize_finite(self.value, 0.0) + self.attack_step;
                if next >= 1.0 {
                    self.value = 1.0;
                    if self.params.decay_ms <= 0.0 {
                        self.value = sanitize_sample_unipolar(self.params.sustain_level);
                        self.stage = AdsrStage::Sustain;
                    } else {
                        self.stage = AdsrStage::Decay;
                    }
                } else {
                    self.value = sanitize_sample_unipolar(next);
                }
            }
            AdsrStage::Decay => {
                let target = sanitize_sample_unipolar(self.params.sustain_level);
                let next = sanitize_finite(self.value, 0.0) - self.decay_step;
                if next <= target {
                    self.value = target;
                    self.stage = AdsrStage::Sustain;
                } else {
                    self.value = sanitize_sample_unipolar(next);
                }
            }
            AdsrStage::Sustain => {
                self.value = sanitize_sample_unipolar(self.params.sustain_level);
            }
            AdsrStage::Release => {
                let next = sanitize_finite(self.value, 0.0) - self.release_step;
                if next <= 0.0 {
                    self.value = 0.0;
                    self.release_start_value = 0.0;
                    self.stage = AdsrStage::Idle;
                } else {
                    self.value = sanitize_sample_unipolar(next);
                }
            }
        }
        sanitize_sample_unipolar(self.value)
    }

    pub fn process_block(&mut self, out: &mut [f32]) {
        for slot in out {
            *slot = self.next_sample();
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LfoEnvelopeCore {
    pub lfo: LfoProcessor,
    pub envelope: AdsrEnvelope,
}

impl LfoEnvelopeCore {
    pub fn new(
        sample_rate_hz: f32,
        lfo_params: LfoParams,
        polarity: LfoPolarity,
        sh_seed: u32,
        adsr_params: AdsrParams,
    ) -> Result<Self, LfoEnvelopeError> {
        let lfo = LfoProcessor::new(sample_rate_hz, lfo_params, polarity, sh_seed)?;
        let envelope = AdsrEnvelope::new(sample_rate_hz, adsr_params)?;
        Ok(Self { lfo, envelope })
    }

    pub fn reset(&mut self) {
        self.lfo.reset_phase();
        self.envelope.reset();
    }

    #[must_use]
    pub fn next_modulated_sample(&mut self) -> f32 {
        let lfo_val = self.lfo.next_sample();
        let env_val = self.envelope.next_sample();
        let raw = lfo_val * env_val;
        match self.lfo.polarity() {
            LfoPolarity::Bipolar => sanitize_sample_bipolar(raw),
            LfoPolarity::Unipolar => sanitize_sample_unipolar(raw),
        }
    }

    pub fn process_block_modulated(&mut self, out: &mut [f32]) {
        for slot in out {
            *slot = self.next_modulated_sample();
        }
    }
}

#[cfg(test)]
mod tests;
