#![cfg_attr(not(test), no_std)]

use core::fmt;

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_RATE_HZ: f32 = 0.05;
const MAX_RATE_HZ: f32 = 25.0;
const MIN_SMOOTH_MS: f32 = 0.0;
const MAX_SMOOTH_MS: f32 = 200.0;
const MIN_RELEASE_MS: f32 = 1.0;
const MAX_RELEASE_MS: f32 = 500.0;
const MIN_SOFTNESS: f32 = 0.01;
const MAX_SOFTNESS: f32 = 1.0;
const MIN_GAIN_DB: f32 = -24.0;
const MAX_GAIN_DB: f32 = 24.0;
const LN10_OVER_20: f32 = 0.115_129_255;
const TWO_PI: f32 = core::f32::consts::TAU;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum TremoloError {
    InvalidSampleRate,
    InvalidRateHz,
    InvalidDepth,
    InvalidBias,
    InvalidPhaseOffset,
    InvalidSmoothMs,
    InvalidReleaseMs,
    InvalidSoftness,
    InvalidDrive,
    InvalidMix,
    InvalidGainDb,
    ChannelLengthMismatch,
    InterleavedLengthOdd,
    BufferEmpty,
}

impl TremoloError {
    pub fn as_zh_str(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限值且位于 8000 到 384000 Hz 范围内",
            Self::InvalidRateHz => "调制频率必须为有限值且大于零",
            Self::InvalidDepth => "调制深度必须为有限值",
            Self::InvalidBias => "偏置系数必须为有限值",
            Self::InvalidPhaseOffset => "立体声相位差必须为有限值",
            Self::InvalidSmoothMs => "平滑时间常数必须为有限值且不小于零",
            Self::InvalidReleaseMs => "光电释放时间必须为有限值且大于零",
            Self::InvalidSoftness => "方波软化系数必须为有限值且大于零",
            Self::InvalidDrive => "光电饱和驱动必须为有限值",
            Self::InvalidMix => "干湿混合比例必须为有限值",
            Self::InvalidGainDb => "输出增益必须为有限值",
            Self::ChannelLengthMismatch => "左右声道缓冲区长度不一致",
            Self::InterleavedLengthOdd => "交错立体声缓冲区长度必须为偶数",
            Self::BufferEmpty => "音频缓冲区不能为空",
        }
    }
}

impl fmt::Display for TremoloError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_zh_str())
    }
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum LfoWaveform {
    #[default]
    BiasSine,
    BiasSquare,
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum StereoMode {
    #[default]
    Normal,
    Inverted,
    Mono,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct TremoloConfig {
    pub sample_rate_hz: f32,
    pub rate_hz: f32,
    pub depth: f32,
    pub bias: f32,
    pub waveform: LfoWaveform,
    pub stereo_phase_deg: f32,
    pub stereo_mode: StereoMode,
    pub smooth_ms: f32,
    pub opto_release_ms: f32,
    pub square_softness: f32,
    pub drive: f32,
    pub mix: f32,
    pub output_gain_db: f32,
    pub bypass: bool,
}

impl Default for TremoloConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            rate_hz: 4.0,
            depth: 0.65,
            bias: 0.25,
            waveform: LfoWaveform::BiasSine,
            stereo_phase_deg: 90.0,
            stereo_mode: StereoMode::Normal,
            smooth_ms: 8.0,
            opto_release_ms: 35.0,
            square_softness: 0.15,
            drive: 0.1,
            mix: 1.0,
            output_gain_db: 0.0,
            bypass: false,
        }
    }
}

impl TremoloConfig {
    pub fn validate(&self) -> Result<(), TremoloError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(TremoloError::InvalidSampleRate);
        }
        if !self.rate_hz.is_finite() || self.rate_hz <= 0.0 {
            return Err(TremoloError::InvalidRateHz);
        }
        if !self.depth.is_finite() {
            return Err(TremoloError::InvalidDepth);
        }
        if !self.bias.is_finite() {
            return Err(TremoloError::InvalidBias);
        }
        if !self.stereo_phase_deg.is_finite() {
            return Err(TremoloError::InvalidPhaseOffset);
        }
        if !self.smooth_ms.is_finite() || self.smooth_ms < MIN_SMOOTH_MS {
            return Err(TremoloError::InvalidSmoothMs);
        }
        if !self.opto_release_ms.is_finite() || self.opto_release_ms <= 0.0 {
            return Err(TremoloError::InvalidReleaseMs);
        }
        if !self.square_softness.is_finite() || self.square_softness <= 0.0 {
            return Err(TremoloError::InvalidSoftness);
        }
        if !self.drive.is_finite() {
            return Err(TremoloError::InvalidDrive);
        }
        if !self.mix.is_finite() {
            return Err(TremoloError::InvalidMix);
        }
        if !self.output_gain_db.is_finite() {
            return Err(TremoloError::InvalidGainDb);
        }
        Ok(())
    }

    pub fn sanitized(mut self) -> Result<Self, TremoloError> {
        self.validate()?;
        self.rate_hz = self.rate_hz.clamp(MIN_RATE_HZ, MAX_RATE_HZ);
        self.depth = self.depth.clamp(0.0, 1.0);
        self.bias = self.bias.clamp(-1.0, 1.0);
        self.stereo_phase_deg = wrap_degrees(self.stereo_phase_deg);
        self.smooth_ms = self.smooth_ms.clamp(MIN_SMOOTH_MS, MAX_SMOOTH_MS);
        self.opto_release_ms = self.opto_release_ms.clamp(MIN_RELEASE_MS, MAX_RELEASE_MS);
        self.square_softness = self.square_softness.clamp(MIN_SOFTNESS, MAX_SOFTNESS);
        self.drive = self.drive.clamp(0.0, 1.0);
        self.mix = self.mix.clamp(0.0, 1.0);
        self.output_gain_db = self.output_gain_db.clamp(MIN_GAIN_DB, MAX_GAIN_DB);
        Ok(self)
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
struct SmoothRamp {
    current: f32,
    target: f32,
    coeff: f32,
}

impl SmoothRamp {
    fn new(initial: f32, time_ms: f32, sample_rate_hz: f32) -> Self {
        Self {
            current: initial,
            target: initial,
            coeff: one_pole_coeff(time_ms, sample_rate_hz),
        }
    }

    fn set_target(&mut self, target: f32) {
        self.target = target;
    }

    fn set_time_ms(&mut self, time_ms: f32, sample_rate_hz: f32) {
        self.coeff = one_pole_coeff(time_ms, sample_rate_hz);
    }

    fn snap(&mut self, value: f32) {
        self.current = value;
        self.target = value;
    }

    fn step(&mut self) -> f32 {
        self.current += (self.target - self.current) * self.coeff;
        self.current
    }
}

#[derive(Clone, Debug)]
pub struct StereoBiasTremolo {
    config: TremoloConfig,
    phase: f32,
    rate_ramp: SmoothRamp,
    depth_ramp: SmoothRamp,
    bias_ramp: SmoothRamp,
    phase_offset_ramp: SmoothRamp,
    mix_ramp: SmoothRamp,
    gain_ramp: SmoothRamp,
    drive_ramp: SmoothRamp,
    opto_attack_coeff: f32,
    opto_release_coeff: f32,
    opto_state_l: f32,
    opto_state_r: f32,
    last_gain_l: f32,
    last_gain_r: f32,
    processed_frames: u64,
}

impl StereoBiasTremolo {
    pub fn new(config: TremoloConfig) -> Result<Self, TremoloError> {
        let cfg = config.sanitized()?;
        let sr = cfg.sample_rate_hz;
        let sm = cfg.smooth_ms;
        let phase_offset_turns = cfg.stereo_phase_deg / 360.0;
        let gain_lin = db_to_linear(cfg.output_gain_db);
        Ok(Self {
            config: cfg,
            phase: 0.0,
            rate_ramp: SmoothRamp::new(cfg.rate_hz, sm, sr),
            depth_ramp: SmoothRamp::new(cfg.depth, sm, sr),
            bias_ramp: SmoothRamp::new(cfg.bias, sm, sr),
            phase_offset_ramp: SmoothRamp::new(phase_offset_turns, sm, sr),
            mix_ramp: SmoothRamp::new(cfg.mix, sm, sr),
            gain_ramp: SmoothRamp::new(gain_lin, sm, sr),
            drive_ramp: SmoothRamp::new(cfg.drive, sm, sr),
            opto_attack_coeff: one_pole_coeff(sm.max(0.5), sr),
            opto_release_coeff: one_pole_coeff(cfg.opto_release_ms, sr),
            opto_state_l: 1.0,
            opto_state_r: 1.0,
            last_gain_l: 1.0,
            last_gain_r: 1.0,
            processed_frames: 0,
        })
    }

    pub fn config(&self) -> TremoloConfig {
        self.config
    }

    pub fn phase(&self) -> f32 {
        self.phase
    }

    pub fn last_gain_pair(&self) -> (f32, f32) {
        (self.last_gain_l, self.last_gain_r)
    }

    pub fn processed_frames(&self) -> u64 {
        self.processed_frames
    }

    pub fn set_config(&mut self, config: TremoloConfig) -> Result<(), TremoloError> {
        let cfg = config.sanitized()?;
        let sr = cfg.sample_rate_hz;
        let sm = cfg.smooth_ms;
        self.rate_ramp.set_time_ms(sm, sr);
        self.depth_ramp.set_time_ms(sm, sr);
        self.bias_ramp.set_time_ms(sm, sr);
        self.phase_offset_ramp.set_time_ms(sm, sr);
        self.mix_ramp.set_time_ms(sm, sr);
        self.gain_ramp.set_time_ms(sm, sr);
        self.drive_ramp.set_time_ms(sm, sr);

        self.rate_ramp.set_target(cfg.rate_hz);
        self.depth_ramp.set_target(cfg.depth);
        self.bias_ramp.set_target(cfg.bias);
        self.phase_offset_ramp
            .set_target(cfg.stereo_phase_deg / 360.0);
        self.mix_ramp.set_target(cfg.mix);
        self.gain_ramp.set_target(db_to_linear(cfg.output_gain_db));
        self.drive_ramp.set_target(cfg.drive);

        self.opto_attack_coeff = one_pole_coeff(sm.max(0.5), sr);
        self.opto_release_coeff = one_pole_coeff(cfg.opto_release_ms, sr);
        self.config = cfg;
        Ok(())
    }

    pub fn set_rate_hz(&mut self, rate_hz: f32) -> Result<(), TremoloError> {
        if !rate_hz.is_finite() || rate_hz <= 0.0 {
            return Err(TremoloError::InvalidRateHz);
        }
        let clamped = rate_hz.clamp(MIN_RATE_HZ, MAX_RATE_HZ);
        self.config.rate_hz = clamped;
        self.rate_ramp.set_target(clamped);
        Ok(())
    }

    pub fn set_depth(&mut self, depth: f32) -> Result<(), TremoloError> {
        if !depth.is_finite() {
            return Err(TremoloError::InvalidDepth);
        }
        let clamped = depth.clamp(0.0, 1.0);
        self.config.depth = clamped;
        self.depth_ramp.set_target(clamped);
        Ok(())
    }

    pub fn set_bias(&mut self, bias: f32) -> Result<(), TremoloError> {
        if !bias.is_finite() {
            return Err(TremoloError::InvalidBias);
        }
        let clamped = bias.clamp(-1.0, 1.0);
        self.config.bias = clamped;
        self.bias_ramp.set_target(clamped);
        Ok(())
    }

    pub fn set_stereo_phase_deg(&mut self, phase_deg: f32) -> Result<(), TremoloError> {
        if !phase_deg.is_finite() {
            return Err(TremoloError::InvalidPhaseOffset);
        }
        let wrapped = wrap_degrees(phase_deg);
        self.config.stereo_phase_deg = wrapped;
        self.phase_offset_ramp.set_target(wrapped / 360.0);
        Ok(())
    }

    pub fn set_waveform(&mut self, waveform: LfoWaveform) {
        self.config.waveform = waveform;
    }

    pub fn set_stereo_mode(&mut self, mode: StereoMode) {
        self.config.stereo_mode = mode;
    }

    pub fn set_mix(&mut self, mix: f32) -> Result<(), TremoloError> {
        if !mix.is_finite() {
            return Err(TremoloError::InvalidMix);
        }
        let clamped = mix.clamp(0.0, 1.0);
        self.config.mix = clamped;
        self.mix_ramp.set_target(clamped);
        Ok(())
    }

    pub fn set_bypass(&mut self, bypass: bool) {
        self.config.bypass = bypass;
    }

    pub fn reset(&mut self) {
        self.phase = 0.0;
        self.rate_ramp.snap(self.config.rate_hz);
        self.depth_ramp.snap(self.config.depth);
        self.bias_ramp.snap(self.config.bias);
        self.phase_offset_ramp
            .snap(self.config.stereo_phase_deg / 360.0);
        self.mix_ramp.snap(self.config.mix);
        self.gain_ramp
            .snap(db_to_linear(self.config.output_gain_db));
        self.drive_ramp.snap(self.config.drive);
        self.opto_state_l = 1.0;
        self.opto_state_r = 1.0;
        self.last_gain_l = 1.0;
        self.last_gain_r = 1.0;
        self.processed_frames = 0;
    }

    pub fn process_sample(&mut self, left: f32, right: f32) -> (f32, f32) {
        let dry_l = sanitize_sample(left);
        let dry_r = sanitize_sample(right);

        let rate = self.rate_ramp.step();
        let depth = self.depth_ramp.step();
        let bias = self.bias_ramp.step();
        let phase_offset = self.phase_offset_ramp.step();
        let mix = self.mix_ramp.step();
        let out_gain = self.gain_ramp.step();
        let drive = self.drive_ramp.step();

        let phase_l = self.phase;
        let phase_r = match self.config.stereo_mode {
            StereoMode::Normal => wrap_phase_01(self.phase + phase_offset),
            StereoMode::Inverted => wrap_phase_01(self.phase + 0.5),
            StereoMode::Mono => self.phase,
        };

        let raw_l = sample_lfo(
            phase_l,
            bias,
            self.config.waveform,
            self.config.square_softness,
        );
        let raw_r = sample_lfo(
            phase_r,
            bias,
            self.config.waveform,
            self.config.square_softness,
        );

        let target_gain_l = 1.0 - depth * (1.0 - opto_curve(raw_l));
        let target_gain_r = 1.0 - depth * (1.0 - opto_curve(raw_r));

        self.opto_state_l = follow_opto(
            self.opto_state_l,
            target_gain_l,
            self.opto_attack_coeff,
            self.opto_release_coeff,
        );
        self.opto_state_r = follow_opto(
            self.opto_state_r,
            target_gain_r,
            self.opto_attack_coeff,
            self.opto_release_coeff,
        );

        self.last_gain_l = self.opto_state_l;
        self.last_gain_r = self.opto_state_r;

        self.phase = wrap_phase_01(self.phase + rate / self.config.sample_rate_hz);
        self.processed_frames = self.processed_frames.saturating_add(1);

        if self.config.bypass {
            return (dry_l, dry_r);
        }

        let mod_l = dry_l * self.opto_state_l;
        let mod_r = dry_r * self.opto_state_r;

        let wet_l = apply_opto_drive(mod_l, drive);
        let wet_r = apply_opto_drive(mod_r, drive);

        let blended_l = (dry_l * (1.0 - mix) + wet_l * mix) * out_gain;
        let blended_r = (dry_r * (1.0 - mix) + wet_r * mix) * out_gain;

        (sanitize_sample(blended_l), sanitize_sample(blended_r))
    }

    pub fn process_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<usize, TremoloError> {
        if left.is_empty() && right.is_empty() {
            return Err(TremoloError::BufferEmpty);
        }
        if left.len() != right.len() {
            return Err(TremoloError::ChannelLengthMismatch);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_sample(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(left.len())
    }

    pub fn process_interleaved(&mut self, stereo: &mut [f32]) -> Result<usize, TremoloError> {
        if stereo.is_empty() {
            return Err(TremoloError::BufferEmpty);
        }
        if !stereo.len().is_multiple_of(2) {
            return Err(TremoloError::InterleavedLengthOdd);
        }
        let frames = stereo.len() / 2;
        for frame in stereo.chunks_exact_mut(2) {
            let (out_l, out_r) = self.process_sample(frame[0], frame[1]);
            frame[0] = out_l;
            frame[1] = out_r;
        }
        Ok(frames)
    }
}

fn sanitize_sample(sample: f32) -> f32 {
    if sample.is_finite() { sample } else { 0.0 }
}

fn wrap_phase_01(phase: f32) -> f32 {
    let mut p = phase % 1.0;
    if p < 0.0 {
        p += 1.0;
    }
    if p >= 1.0 {
        p = 0.0;
    }
    p
}

fn wrap_degrees(deg: f32) -> f32 {
    let mut d = deg % 360.0;
    if d < 0.0 {
        d += 360.0;
    }
    d
}

fn sample_lfo(phase: f32, bias: f32, waveform: LfoWaveform, square_softness: f32) -> f32 {
    let s = sin_turn(phase);
    let biased = (s + bias * 0.55).clamp(-1.0, 1.0);
    match waveform {
        LfoWaveform::BiasSine => 0.5 + 0.5 * biased,
        LfoWaveform::BiasSquare => {
            let steepness = 2.0 + (1.0 - square_softness) * 14.0;
            let shaped = tanh_approx(biased * steepness);
            0.5 + 0.5 * shaped
        }
    }
}

fn opto_curve(unipolar: f32) -> f32 {
    let u = unipolar.clamp(0.0, 1.0);
    let shaped = u * u * (3.0 - 2.0 * u);
    (0.15 * u + 0.85 * shaped).clamp(0.0, 1.0)
}

fn follow_opto(state: f32, target: f32, attack_coeff: f32, release_coeff: f32) -> f32 {
    let coeff = if target < state {
        attack_coeff
    } else {
        release_coeff
    };
    (state + (target - state) * coeff).clamp(0.0, 1.0)
}

fn apply_opto_drive(sample: f32, drive: f32) -> f32 {
    if drive <= 0.000_1 {
        return sample;
    }
    let gain = 1.0 + drive * 2.5;
    let norm = tanh_approx(gain);
    if norm <= 0.000_1 {
        return sample;
    }
    tanh_approx(sample * gain) / norm
}

fn sin_turn(turn: f32) -> f32 {
    let t = wrap_phase_01(turn);
    let (quad, sign) = if t <= 0.25 {
        (t, 1.0)
    } else if t <= 0.5 {
        (0.5 - t, 1.0)
    } else if t <= 0.75 {
        (t - 0.5, -1.0)
    } else {
        (1.0 - t, -1.0)
    };
    let x = quad * TWO_PI;
    let x2 = x * x;
    let poly = x * (1.0 - x2 * (1.0 / 6.0 - x2 * (1.0 / 120.0 - x2 * (1.0 / 5_040.0))));
    (poly * sign).clamp(-1.0, 1.0)
}

fn tanh_approx(x: f32) -> f32 {
    if x >= 3.0 {
        return 1.0;
    }
    if x <= -3.0 {
        return -1.0;
    }
    let x2 = x * x;
    (x * (27.0 + x2)) / (27.0 + 9.0 * x2)
}

fn exp_approx(x: f32) -> f32 {
    if x <= -20.0 {
        return 0.0;
    }
    if x >= 20.0 {
        return 485_165_195.4;
    }
    let neg = x < 0.0;
    let mut mag = if neg { -x } else { x };
    let mut halvings = 0u32;
    while mag > 0.5 && halvings < 12 {
        mag *= 0.5;
        halvings += 1;
    }
    let mut res = 1.0 + mag * (1.0 + mag * (0.5 + mag * (1.0 / 6.0 + mag * (1.0 / 24.0))));
    for _ in 0..halvings {
        res *= res;
    }
    if neg { 1.0 / res } else { res }
}

fn db_to_linear(db: f32) -> f32 {
    exp_approx(db * LN10_OVER_20)
}

fn one_pole_coeff(time_ms: f32, sample_rate_hz: f32) -> f32 {
    if time_ms <= 0.0 || sample_rate_hz <= 0.0 {
        return 1.0;
    }
    let tau_samples = time_ms * 0.001 * sample_rate_hz;
    if tau_samples <= 0.0 {
        return 1.0;
    }
    let coeff = 1.0 - exp_approx(-1.0 / tau_samples);
    coeff.clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests;
