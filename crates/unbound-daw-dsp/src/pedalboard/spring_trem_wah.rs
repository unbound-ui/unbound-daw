use std::f64::consts::PI;

use serde::{Deserialize, Serialize};

use crate::fx_delay_mod::{OnePoleHighPass, OnePoleLowPass, PhaseLfo};
use crate::pedalboard::{
    DEFAULT_PARAM_SMOOTH_TAU_MS, PedalboardError, equal_power_mix, sanitize_sample, soft_limit,
    validate_range, validate_sample_rate,
};
use crate::smoother::{ParamSmoother, flush_denormal};

#[derive(Debug, Clone)]
struct DelayAllpass {
    buffer: Vec<f64>,
    index: usize,
}

impl DelayAllpass {
    fn new(delay_samples: usize) -> Self {
        let len = delay_samples.max(2);
        Self {
            buffer: vec![0.0; len],
            index: 0,
        }
    }

    fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.index = 0;
    }

    #[inline]
    fn process(&mut self, input: f64, coeff: f64) -> f64 {
        let delayed = self.buffer[self.index];
        let v = flush_denormal(input + coeff * delayed);
        let out = flush_denormal(delayed - coeff * v);
        self.buffer[self.index] = v;
        self.index += 1;
        if self.index >= self.buffer.len() {
            self.index = 0;
        }
        out
    }
}

#[derive(Debug, Clone)]
struct FixedDelayLine {
    buffer: Vec<f64>,
    index: usize,
}

impl FixedDelayLine {
    fn new(delay_samples: usize) -> Self {
        let len = delay_samples.max(4);
        Self {
            buffer: vec![0.0; len],
            index: 0,
        }
    }

    fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.index = 0;
    }

    #[inline]
    fn read(&self) -> f64 {
        self.buffer[self.index]
    }

    #[inline]
    fn write_and_advance(&mut self, sample: f64) {
        self.buffer[self.index] = flush_denormal(sanitize_sample(sample));
        self.index += 1;
        if self.index >= self.buffer.len() {
            self.index = 0;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SpringReverbParams {
    pub decay: f64,
    pub tone: f64,
    pub drip: f64,
    pub mix: f64,
}

impl Default for SpringReverbParams {
    fn default() -> Self {
        Self {
            decay: 0.55,
            tone: 0.6,
            drip: 0.5,
            mix: 0.35,
        }
    }
}

impl SpringReverbParams {
    pub fn validate(&self) -> Result<(), PedalboardError> {
        validate_range("spring_reverb.decay", self.decay, 0.0, 1.0)?;
        validate_range("spring_reverb.tone", self.tone, 0.0, 1.0)?;
        validate_range("spring_reverb.drip", self.drip, 0.0, 1.0)?;
        validate_range("spring_reverb.mix", self.mix, 0.0, 1.0)?;
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct SpringReverbPedal {
    sample_rate_hz: f64,
    params: SpringReverbParams,
    decay_smoother: ParamSmoother,
    drip_smoother: ParamSmoother,
    mix_smoother: ParamSmoother,
    dispersion: [DelayAllpass; 4],
    tank_a: FixedDelayLine,
    tank_b: FixedDelayLine,
    damp_a: OnePoleLowPass,
    damp_b: OnePoleLowPass,
    hp_a: OnePoleHighPass,
    hp_b: OnePoleHighPass,
}

impl SpringReverbPedal {
    pub fn new(sample_rate_hz: f64, params: SpringReverbParams) -> Result<Self, PedalboardError> {
        validate_sample_rate(sample_rate_hz)?;
        params.validate()?;
        let disp_ms = [1.13, 1.71, 2.39, 3.17];
        let dispersion = [
            DelayAllpass::new(((disp_ms[0] * 0.001 * sample_rate_hz).round() as usize).max(2)),
            DelayAllpass::new(((disp_ms[1] * 0.001 * sample_rate_hz).round() as usize).max(2)),
            DelayAllpass::new(((disp_ms[2] * 0.001 * sample_rate_hz).round() as usize).max(2)),
            DelayAllpass::new(((disp_ms[3] * 0.001 * sample_rate_hz).round() as usize).max(2)),
        ];
        let tank_a_len = ((0.0313 * sample_rate_hz).round() as usize).max(16);
        let tank_b_len = ((0.0437 * sample_rate_hz).round() as usize).max(24);
        let cutoff_hz = spring_tone_hz(params.tone);
        Ok(Self {
            sample_rate_hz,
            params,
            decay_smoother: ParamSmoother::new(
                params.decay,
                DEFAULT_PARAM_SMOOTH_TAU_MS,
                sample_rate_hz,
            ),
            drip_smoother: ParamSmoother::new(
                params.drip,
                DEFAULT_PARAM_SMOOTH_TAU_MS,
                sample_rate_hz,
            ),
            mix_smoother: ParamSmoother::new(
                params.mix,
                DEFAULT_PARAM_SMOOTH_TAU_MS,
                sample_rate_hz,
            ),
            dispersion,
            tank_a: FixedDelayLine::new(tank_a_len),
            tank_b: FixedDelayLine::new(tank_b_len),
            damp_a: OnePoleLowPass::new(cutoff_hz, sample_rate_hz),
            damp_b: OnePoleLowPass::new(cutoff_hz * 0.92, sample_rate_hz),
            hp_a: OnePoleHighPass::new(115.0, sample_rate_hz),
            hp_b: OnePoleHighPass::new(130.0, sample_rate_hz),
        })
    }

    pub fn params(&self) -> SpringReverbParams {
        self.params
    }

    pub fn set_params(&mut self, params: SpringReverbParams) -> Result<(), PedalboardError> {
        params.validate()?;
        self.params = params;
        self.decay_smoother.set_target(params.decay);
        self.drip_smoother.set_target(params.drip);
        self.mix_smoother.set_target(params.mix);
        let cutoff_hz = spring_tone_hz(params.tone);
        self.damp_a.set_cutoff(cutoff_hz, self.sample_rate_hz);
        self.damp_b
            .set_cutoff(cutoff_hz * 0.92, self.sample_rate_hz);
        Ok(())
    }

    pub fn reset(&mut self) {
        self.decay_smoother.reset(self.params.decay);
        self.drip_smoother.reset(self.params.drip);
        self.mix_smoother.reset(self.params.mix);
        for ap in &mut self.dispersion {
            ap.reset();
        }
        self.tank_a.reset();
        self.tank_b.reset();
        self.damp_a.reset();
        self.damp_b.reset();
        self.hp_a.reset();
        self.hp_b.reset();
    }

    #[inline]
    pub fn process_frame(&mut self, in_l: f64, in_r: f64) -> (f64, f64) {
        let dry_l = sanitize_sample(in_l);
        let dry_r = sanitize_sample(in_r);
        let decay = self.decay_smoother.next();
        let drip = self.drip_smoother.next();
        let mix = self.mix_smoother.next();

        let mono_in = 0.5 * (dry_l + dry_r);
        let ap_coeff = 0.52 + drip * 0.28;
        let mut dispersed = mono_in;
        for ap in &mut self.dispersion {
            dispersed = ap.process(dispersed, ap_coeff);
        }

        let fb_gain = 0.28 + decay * 0.58;
        let read_a = self.hp_a.process(self.damp_a.process(self.tank_a.read()));
        let read_b = self.hp_b.process(self.damp_b.process(self.tank_b.read()));

        let write_a = soft_limit(dispersed + fb_gain * (0.72 * read_a - 0.28 * read_b));
        let write_b = soft_limit(dispersed * 0.9 + fb_gain * (0.28 * read_a + 0.72 * read_b));
        self.tank_a.write_and_advance(write_a);
        self.tank_b.write_and_advance(write_b);

        let wet_l = 0.7 * read_a + 0.3 * read_b;
        let wet_r = 0.3 * read_a + 0.7 * read_b;
        let out_l = flush_denormal(equal_power_mix(dry_l, wet_l, mix));
        let out_r = flush_denormal(equal_power_mix(dry_r, wet_r, mix));
        (out_l, out_r)
    }
}

#[inline]
fn spring_tone_hz(tone: f64) -> f64 {
    1_200.0 * 2.0_f64.powf(tone.clamp(0.0, 1.0) * 2.6)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TremoloWaveform {
    Sine,
    Triangle,
    Square,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TremoloParams {
    pub rate_hz: f64,
    pub depth: f64,
    pub waveform: TremoloWaveform,
    pub stereo_phase_deg: f64,
}

impl Default for TremoloParams {
    fn default() -> Self {
        Self {
            rate_hz: 4.5,
            depth: 0.65,
            waveform: TremoloWaveform::Sine,
            stereo_phase_deg: 90.0,
        }
    }
}

impl TremoloParams {
    pub fn validate(&self) -> Result<(), PedalboardError> {
        validate_range("tremolo.rate_hz", self.rate_hz, 0.5, 16.0)?;
        validate_range("tremolo.depth", self.depth, 0.0, 1.0)?;
        validate_range(
            "tremolo.stereo_phase_deg",
            self.stereo_phase_deg,
            0.0,
            180.0,
        )?;
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct TremoloPedal {
    sample_rate_hz: f64,
    params: TremoloParams,
    rate_smoother: ParamSmoother,
    depth_smoother: ParamSmoother,
    phase_offset_smoother: ParamSmoother,
    lfo: PhaseLfo,
    opto_l: OnePoleLowPass,
    opto_r: OnePoleLowPass,
}

impl TremoloPedal {
    pub fn new(sample_rate_hz: f64, params: TremoloParams) -> Result<Self, PedalboardError> {
        validate_sample_rate(sample_rate_hz)?;
        params.validate()?;
        Ok(Self {
            sample_rate_hz,
            params,
            rate_smoother: ParamSmoother::new(
                params.rate_hz,
                DEFAULT_PARAM_SMOOTH_TAU_MS,
                sample_rate_hz,
            ),
            depth_smoother: ParamSmoother::new(
                params.depth,
                DEFAULT_PARAM_SMOOTH_TAU_MS,
                sample_rate_hz,
            ),
            phase_offset_smoother: ParamSmoother::new(
                params.stereo_phase_deg / 360.0,
                DEFAULT_PARAM_SMOOTH_TAU_MS,
                sample_rate_hz,
            ),
            lfo: PhaseLfo::new(0.0),
            opto_l: OnePoleLowPass::new(38.0, sample_rate_hz),
            opto_r: OnePoleLowPass::new(38.0, sample_rate_hz),
        })
    }

    pub fn params(&self) -> TremoloParams {
        self.params
    }

    pub fn set_params(&mut self, params: TremoloParams) -> Result<(), PedalboardError> {
        params.validate()?;
        self.params = params;
        self.rate_smoother.set_target(params.rate_hz);
        self.depth_smoother.set_target(params.depth);
        self.phase_offset_smoother
            .set_target(params.stereo_phase_deg / 360.0);
        Ok(())
    }

    pub fn reset(&mut self) {
        self.rate_smoother.reset(self.params.rate_hz);
        self.depth_smoother.reset(self.params.depth);
        self.phase_offset_smoother
            .reset(self.params.stereo_phase_deg / 360.0);
        self.lfo.reset();
        self.opto_l.reset();
        self.opto_r.reset();
    }

    #[inline]
    pub fn process_frame(&mut self, in_l: f64, in_r: f64) -> (f64, f64) {
        let rate = self.rate_smoother.next();
        let depth = self.depth_smoother.next();
        let phase_offset = self.phase_offset_smoother.next();

        let phase_l = self.lfo.advance(rate, self.sample_rate_hz);
        let phase_r = (phase_l + phase_offset).rem_euclid(1.0);

        let raw_l = tremolo_wave(self.params.waveform, phase_l);
        let raw_r = tremolo_wave(self.params.waveform, phase_r);

        let smooth_l = self.opto_l.process(raw_l);
        let smooth_r = self.opto_r.process(raw_r);

        let gain_l = 1.0 - depth * 0.5 * (1.0 - smooth_l);
        let gain_r = 1.0 - depth * 0.5 * (1.0 - smooth_r);

        let out_l = flush_denormal(sanitize_sample(in_l) * gain_l);
        let out_r = flush_denormal(sanitize_sample(in_r) * gain_r);
        (out_l, out_r)
    }
}

#[inline]
fn tremolo_wave(waveform: TremoloWaveform, phase_cycles: f64) -> f64 {
    match waveform {
        TremoloWaveform::Sine => PhaseLfo::sine_at(phase_cycles),
        TremoloWaveform::Triangle => PhaseLfo::triangle_at(phase_cycles),
        TremoloWaveform::Square => {
            if phase_cycles.rem_euclid(1.0) < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AutoWahDirection {
    Up,
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AutoWahFilterMode {
    BandPass,
    LowPass,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AutoWahParams {
    pub sensitivity: f64,
    pub resonance: f64,
    pub range: f64,
    pub direction: AutoWahDirection,
    pub filter_mode: AutoWahFilterMode,
    pub mix: f64,
}

impl Default for AutoWahParams {
    fn default() -> Self {
        Self {
            sensitivity: 0.7,
            resonance: 0.6,
            range: 0.75,
            direction: AutoWahDirection::Up,
            filter_mode: AutoWahFilterMode::BandPass,
            mix: 0.85,
        }
    }
}

impl AutoWahParams {
    pub fn validate(&self) -> Result<(), PedalboardError> {
        validate_range("auto_wah.sensitivity", self.sensitivity, 0.0, 1.0)?;
        validate_range("auto_wah.resonance", self.resonance, 0.0, 1.0)?;
        validate_range("auto_wah.range", self.range, 0.0, 1.0)?;
        validate_range("auto_wah.mix", self.mix, 0.0, 1.0)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy)]
struct ZdfSvf {
    ic1eq: f64,
    ic2eq: f64,
}

impl ZdfSvf {
    const fn new() -> Self {
        Self {
            ic1eq: 0.0,
            ic2eq: 0.0,
        }
    }

    fn reset(&mut self) {
        self.ic1eq = 0.0;
        self.ic2eq = 0.0;
    }

    #[inline]
    fn process(
        &mut self,
        input: f64,
        cutoff_hz: f64,
        q: f64,
        sample_rate_hz: f64,
        mode: AutoWahFilterMode,
    ) -> f64 {
        let fc = cutoff_hz.clamp(80.0, 0.44 * sample_rate_hz);
        let g = (PI * fc / sample_rate_hz).tan();
        let k = 1.0 / q.clamp(0.6, 10.0);
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;

        let v3 = input - self.ic2eq;
        let v1 = a1 * self.ic1eq + a2 * v3;
        let v2 = self.ic2eq + a2 * self.ic1eq + a3 * v3;
        self.ic1eq = flush_denormal(2.0 * v1 - self.ic1eq);
        self.ic2eq = flush_denormal(2.0 * v2 - self.ic2eq);

        match mode {
            AutoWahFilterMode::BandPass => flush_denormal(v1 * k.sqrt().max(0.5)),
            AutoWahFilterMode::LowPass => flush_denormal(v2),
        }
    }
}

#[derive(Debug, Clone)]
pub struct AutoWahPedal {
    sample_rate_hz: f64,
    params: AutoWahParams,
    sensitivity_smoother: ParamSmoother,
    resonance_smoother: ParamSmoother,
    range_smoother: ParamSmoother,
    mix_smoother: ParamSmoother,
    env: f64,
    attack_coeff: f64,
    release_coeff: f64,
    svf_l: ZdfSvf,
    svf_r: ZdfSvf,
}

impl AutoWahPedal {
    pub fn new(sample_rate_hz: f64, params: AutoWahParams) -> Result<Self, PedalboardError> {
        validate_sample_rate(sample_rate_hz)?;
        params.validate()?;
        let attack_coeff = 1.0 - (-1.0 / (0.003 * sample_rate_hz).max(1.0)).exp();
        let release_coeff = 1.0 - (-1.0 / (0.085 * sample_rate_hz).max(1.0)).exp();
        Ok(Self {
            sample_rate_hz,
            params,
            sensitivity_smoother: ParamSmoother::new(
                params.sensitivity,
                DEFAULT_PARAM_SMOOTH_TAU_MS,
                sample_rate_hz,
            ),
            resonance_smoother: ParamSmoother::new(
                params.resonance,
                DEFAULT_PARAM_SMOOTH_TAU_MS,
                sample_rate_hz,
            ),
            range_smoother: ParamSmoother::new(
                params.range,
                DEFAULT_PARAM_SMOOTH_TAU_MS,
                sample_rate_hz,
            ),
            mix_smoother: ParamSmoother::new(
                params.mix,
                DEFAULT_PARAM_SMOOTH_TAU_MS,
                sample_rate_hz,
            ),
            env: 0.0,
            attack_coeff,
            release_coeff,
            svf_l: ZdfSvf::new(),
            svf_r: ZdfSvf::new(),
        })
    }

    pub fn params(&self) -> AutoWahParams {
        self.params
    }

    pub fn set_params(&mut self, params: AutoWahParams) -> Result<(), PedalboardError> {
        params.validate()?;
        self.params = params;
        self.sensitivity_smoother.set_target(params.sensitivity);
        self.resonance_smoother.set_target(params.resonance);
        self.range_smoother.set_target(params.range);
        self.mix_smoother.set_target(params.mix);
        Ok(())
    }

    pub fn reset(&mut self) {
        self.sensitivity_smoother.reset(self.params.sensitivity);
        self.resonance_smoother.reset(self.params.resonance);
        self.range_smoother.reset(self.params.range);
        self.mix_smoother.reset(self.params.mix);
        self.env = 0.0;
        self.svf_l.reset();
        self.svf_r.reset();
    }

    #[inline]
    pub fn process_frame(&mut self, in_l: f64, in_r: f64) -> (f64, f64) {
        let dry_l = sanitize_sample(in_l);
        let dry_r = sanitize_sample(in_r);
        let sensitivity = self.sensitivity_smoother.next();
        let resonance = self.resonance_smoother.next();
        let range = self.range_smoother.next();
        let mix = self.mix_smoother.next();

        let level = 0.5 * (dry_l.abs() + dry_r.abs());
        let coeff = if level > self.env {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.env = flush_denormal(self.env + coeff * (level - self.env));

        let driven_env = (self.env * (1.2 + sensitivity * 7.5)).clamp(0.0, 1.0);
        let sweep_norm = match self.params.direction {
            AutoWahDirection::Up => driven_env,
            AutoWahDirection::Down => 1.0 - driven_env,
        };
        let min_hz = 220.0;
        let max_octaves = 1.2 + range * 3.1;
        let cutoff_hz = min_hz * 2.0_f64.powf(sweep_norm * max_octaves);
        let q = 0.9 + resonance * 6.5;

        let wet_l = self.svf_l.process(
            dry_l,
            cutoff_hz,
            q,
            self.sample_rate_hz,
            self.params.filter_mode,
        );
        let wet_r = self.svf_r.process(
            dry_r,
            cutoff_hz,
            q,
            self.sample_rate_hz,
            self.params.filter_mode,
        );

        let out_l = flush_denormal(equal_power_mix(dry_l, wet_l, mix));
        let out_r = flush_denormal(equal_power_mix(dry_r, wet_r, mix));
        (out_l, out_r)
    }
}
