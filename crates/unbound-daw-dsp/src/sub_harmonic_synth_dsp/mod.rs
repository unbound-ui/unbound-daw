#[cfg(test)]
mod tests;

use core::fmt;

const PI: f32 = core::f32::consts::PI;
const TAU: f32 = core::f32::consts::TAU;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_CUTOFF_HZ: f32 = 10.0;
const MAX_CUTOFF_NYQUIST_RATIO: f32 = 0.45;
const MIN_HIGHPASS_HZ: f32 = 5.0;
const MAX_HIGHPASS_HZ: f32 = 120.0;
const MIN_GAIN: f32 = 0.0;
const MAX_GAIN: f32 = 2.0;
const MIN_DRIVE: f32 = 0.0;
const MAX_DRIVE: f32 = 1.0;
const MIN_ATTACK_MS: f32 = 0.2;
const MAX_ATTACK_MS: f32 = 200.0;
const MIN_RELEASE_MS: f32 = 5.0;
const MAX_RELEASE_MS: f32 = 1_000.0;
const MIN_GATE_THRESHOLD_DB: f32 = -96.0;
const MAX_GATE_THRESHOLD_DB: f32 = -6.0;
const MIN_HYSTERESIS: f32 = 0.0;
const MAX_HYSTERESIS: f32 = 0.1;
const DENORMAL_FLOOR: f32 = 1.0e-20;
const LN2: f32 = core::f32::consts::LN_2;
const LN10: f32 = core::f32::consts::LN_10;
const BUTTERWORTH_Q: f32 = 0.707_106_77;
const SUB_WAVE_LP_MULT: f32 = 1.35;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubHarmonicSynthError {
    InvalidSampleRate,
    InvalidCutoffRange,
    InvalidHighpassHz,
    InvalidMixGain,
    InvalidDrive,
    InvalidEnvelopeTime,
    InvalidGateThreshold,
    InvalidHysteresis,
    InvalidChannelLayout,
}

impl SubHarmonicSynthError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限值且处于 8000 至 384000 赫兹之间",
            Self::InvalidCutoffRange => "带通分频下限频率必须小于上限频率且位于有效奈奎斯特范围内",
            Self::InvalidHighpassHz => "次声波保护高通频率必须为有限值且处于 5 至 120 赫兹之间",
            Self::InvalidMixGain => "增益或混合比例参数必须为有限值且处于 0 至 2 之间",
            Self::InvalidDrive => "谐波激励参数必须为有限值且处于 0 至 1 之间",
            Self::InvalidEnvelopeTime => "包络启动或释放时间参数必须为有限值且处于合法范围",
            Self::InvalidGateThreshold => "门限阈值必须为有限值且处于 -96 至 -6 分贝之间",
            Self::InvalidHysteresis => "施密特迟滞阈值必须为有限值且处于 0 至 0.1 之间",
            Self::InvalidChannelLayout => "立体声左右声道缓冲长度必须一致",
        }
    }
}

impl fmt::Display for SubHarmonicSynthError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubHarmonicMode {
    OctaveDown,
    TwoOctavesDown,
    DualSubBlend,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DetectionMode {
    ZeroCrossingFlipFlop,
    HalfWaveRectified,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SubHarmonicSynthParams {
    pub sample_rate_hz: f32,
    pub low_cutoff_hz: f32,
    pub high_cutoff_hz: f32,
    pub highpass_hz: f32,
    pub sub_one_octave_gain: f32,
    pub sub_two_octave_gain: f32,
    pub dry_gain: f32,
    pub wet_gain: f32,
    pub drive: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
    pub gate_threshold_db: f32,
    pub hysteresis: f32,
    pub mode: SubHarmonicMode,
    pub detection: DetectionMode,
    pub mono_sum_input: bool,
    pub bypass: bool,
}

impl SubHarmonicSynthParams {
    pub fn new_default(sample_rate_hz: f32) -> Result<Self, SubHarmonicSynthError> {
        let params = Self {
            sample_rate_hz,
            low_cutoff_hz: 40.0,
            high_cutoff_hz: 140.0,
            highpass_hz: 24.0,
            sub_one_octave_gain: 0.65,
            sub_two_octave_gain: 0.30,
            dry_gain: 1.0,
            wet_gain: 0.75,
            drive: 0.15,
            attack_ms: 4.0,
            release_ms: 65.0,
            gate_threshold_db: -54.0,
            hysteresis: 0.002,
            mode: SubHarmonicMode::DualSubBlend,
            detection: DetectionMode::ZeroCrossingFlipFlop,
            mono_sum_input: true,
            bypass: false,
        };
        params.validate()?;
        Ok(params)
    }

    pub fn validate(&self) -> Result<(), SubHarmonicSynthError> {
        if !is_finite_f32(self.sample_rate_hz)
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(SubHarmonicSynthError::InvalidSampleRate);
        }
        let max_cutoff = self.sample_rate_hz * MAX_CUTOFF_NYQUIST_RATIO;
        if !is_finite_f32(self.low_cutoff_hz)
            || !is_finite_f32(self.high_cutoff_hz)
            || self.low_cutoff_hz < MIN_CUTOFF_HZ
            || self.high_cutoff_hz > max_cutoff
            || self.low_cutoff_hz >= self.high_cutoff_hz
        {
            return Err(SubHarmonicSynthError::InvalidCutoffRange);
        }
        if !is_finite_f32(self.highpass_hz)
            || self.highpass_hz < MIN_HIGHPASS_HZ
            || self.highpass_hz > MAX_HIGHPASS_HZ
            || self.highpass_hz > max_cutoff
        {
            return Err(SubHarmonicSynthError::InvalidHighpassHz);
        }
        for gain in [
            self.sub_one_octave_gain,
            self.sub_two_octave_gain,
            self.dry_gain,
            self.wet_gain,
        ] {
            if !is_finite_f32(gain) || gain < MIN_GAIN || gain > MAX_GAIN {
                return Err(SubHarmonicSynthError::InvalidMixGain);
            }
        }
        if !is_finite_f32(self.drive) || self.drive < MIN_DRIVE || self.drive > MAX_DRIVE {
            return Err(SubHarmonicSynthError::InvalidDrive);
        }
        if !is_finite_f32(self.attack_ms)
            || self.attack_ms < MIN_ATTACK_MS
            || self.attack_ms > MAX_ATTACK_MS
            || !is_finite_f32(self.release_ms)
            || self.release_ms < MIN_RELEASE_MS
            || self.release_ms > MAX_RELEASE_MS
        {
            return Err(SubHarmonicSynthError::InvalidEnvelopeTime);
        }
        if !is_finite_f32(self.gate_threshold_db)
            || self.gate_threshold_db < MIN_GATE_THRESHOLD_DB
            || self.gate_threshold_db > MAX_GATE_THRESHOLD_DB
        {
            return Err(SubHarmonicSynthError::InvalidGateThreshold);
        }
        if !is_finite_f32(self.hysteresis)
            || self.hysteresis < MIN_HYSTERESIS
            || self.hysteresis > MAX_HYSTERESIS
        {
            return Err(SubHarmonicSynthError::InvalidHysteresis);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SubHarmonicTelemetry {
    pub input_env: f32,
    pub sub1_env: f32,
    pub sub2_env: f32,
    pub output_peak: f32,
    pub gate_open: bool,
    pub zero_crossing_count: u64,
    pub sub1_flip_count: u64,
    pub sub2_flip_count: u64,
    pub sanitized_non_finite_count: u64,
}

impl SubHarmonicTelemetry {
    fn zeroed() -> Self {
        Self {
            input_env: 0.0,
            sub1_env: 0.0,
            sub2_env: 0.0,
            output_peak: 0.0,
            gate_open: false,
            zero_crossing_count: 0,
            sub1_flip_count: 0,
            sub2_flip_count: 0,
            sanitized_non_finite_count: 0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Biquad {
    fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn lowpass(sample_rate_hz: f32, cutoff_hz: f32, q: f32) -> Self {
        let clamped_hz = clamp_f32(
            cutoff_hz,
            MIN_CUTOFF_HZ,
            sample_rate_hz * MAX_CUTOFF_NYQUIST_RATIO,
        );
        let omega = TAU * clamped_hz / sample_rate_hz;
        let sin_w = sin_f32(omega);
        let cos_w = cos_f32(omega);
        let alpha = sin_w / (2.0 * max_f32(q, 0.1));
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let b1 = (1.0 - cos_w) * inv_a0;
        let b0 = 0.5 * b1;
        Self {
            b0,
            b1,
            b2: b0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn highpass(sample_rate_hz: f32, cutoff_hz: f32, q: f32) -> Self {
        let clamped_hz = clamp_f32(
            cutoff_hz,
            MIN_HIGHPASS_HZ,
            sample_rate_hz * MAX_CUTOFF_NYQUIST_RATIO,
        );
        let omega = TAU * clamped_hz / sample_rate_hz;
        let sin_w = sin_f32(omega);
        let cos_w = cos_f32(omega);
        let alpha = sin_w / (2.0 * max_f32(q, 0.1));
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let b0 = 0.5 * (1.0 + cos_w) * inv_a0;
        let b1 = -(1.0 + cos_w) * inv_a0;
        Self {
            b0,
            b1,
            b2: b0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, input: f32) -> f32 {
        let out = self.b0 * input + self.z1;
        let next_z1 = self.b1 * input - self.a1 * out + self.z2;
        let next_z2 = self.b2 * input - self.a2 * out;
        self.z1 = flush_denormal(next_z1);
        self.z2 = flush_denormal(next_z2);
        flush_denormal(out)
    }
}

#[derive(Clone, Copy, Debug)]
struct EnvelopeFollower {
    attack_coeff: f32,
    release_coeff: f32,
    value: f32,
}

impl EnvelopeFollower {
    fn new(sample_rate_hz: f32, attack_ms: f32, release_ms: f32) -> Self {
        Self {
            attack_coeff: time_constant_coeff(sample_rate_hz, attack_ms),
            release_coeff: time_constant_coeff(sample_rate_hz, release_ms),
            value: 0.0,
        }
    }

    fn update_coeffs(&mut self, sample_rate_hz: f32, attack_ms: f32, release_ms: f32) {
        self.attack_coeff = time_constant_coeff(sample_rate_hz, attack_ms);
        self.release_coeff = time_constant_coeff(sample_rate_hz, release_ms);
    }

    fn reset(&mut self) {
        self.value = 0.0;
    }

    fn process(&mut self, sample: f32) -> f32 {
        let rect = abs_f32(sample);
        let coeff = if rect > self.value {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        let next = coeff * self.value + (1.0 - coeff) * rect;
        self.value = flush_denormal(next);
        self.value
    }
}

#[derive(Clone, Copy, Debug)]
struct SubDivider {
    schmitt_high: bool,
    div2_state: f32,
    div4_state: f32,
    div2_toggle: bool,
    rect_phase: f32,
    prev_rect_high: bool,
}

impl SubDivider {
    fn new() -> Self {
        Self {
            schmitt_high: false,
            div2_state: 1.0,
            div4_state: 1.0,
            div2_toggle: false,
            rect_phase: 1.0,
            prev_rect_high: false,
        }
    }

    fn reset(&mut self) {
        self.schmitt_high = false;
        self.div2_state = 1.0;
        self.div4_state = 1.0;
        self.div2_toggle = false;
        self.rect_phase = 1.0;
        self.prev_rect_high = false;
    }

    fn process_zero_crossing(
        &mut self,
        sample: f32,
        hysteresis: f32,
        gate_open: bool,
        telemetry: &mut SubHarmonicTelemetry,
    ) -> (f32, f32) {
        if !gate_open {
            return (0.0, 0.0);
        }
        if !self.schmitt_high && sample > hysteresis {
            self.schmitt_high = true;
            telemetry.zero_crossing_count = telemetry.zero_crossing_count.saturating_add(1);
            self.div2_state = -self.div2_state;
            telemetry.sub1_flip_count = telemetry.sub1_flip_count.saturating_add(1);
            if self.div2_toggle {
                self.div4_state = -self.div4_state;
                telemetry.sub2_flip_count = telemetry.sub2_flip_count.saturating_add(1);
            }
            self.div2_toggle = !self.div2_toggle;
        } else if self.schmitt_high && sample < -hysteresis {
            self.schmitt_high = false;
        }
        (self.div2_state, self.div4_state)
    }

    fn process_half_wave(
        &mut self,
        sample: f32,
        hysteresis: f32,
        gate_open: bool,
        telemetry: &mut SubHarmonicTelemetry,
    ) -> (f32, f32) {
        if !gate_open {
            return (0.0, 0.0);
        }
        let rectified = max_f32(sample, 0.0);
        let is_high = rectified > hysteresis;
        if is_high && !self.prev_rect_high {
            telemetry.zero_crossing_count = telemetry.zero_crossing_count.saturating_add(1);
            self.rect_phase = -self.rect_phase;
            telemetry.sub1_flip_count = telemetry.sub1_flip_count.saturating_add(1);
            if self.div2_toggle {
                self.div4_state = -self.div4_state;
                telemetry.sub2_flip_count = telemetry.sub2_flip_count.saturating_add(1);
            }
            self.div2_toggle = !self.div2_toggle;
        }
        self.prev_rect_high = is_high;
        let sub1 = rectified * self.rect_phase * 2.0;
        let sub2 = rectified * self.div4_state * 2.0;
        (sub1, sub2)
    }
}

#[derive(Clone, Debug)]
pub struct SubHarmonicSynthDsp {
    params: SubHarmonicSynthParams,
    gate_threshold_lin: f32,
    detect_hp: Biquad,
    detect_lp: Biquad,
    sub1_lp_a: Biquad,
    sub1_lp_b: Biquad,
    sub2_lp_a: Biquad,
    sub2_lp_b: Biquad,
    output_hp: Biquad,
    env_follower: EnvelopeFollower,
    sub1_env_follower: EnvelopeFollower,
    sub2_env_follower: EnvelopeFollower,
    divider: SubDivider,
    telemetry: SubHarmonicTelemetry,
}

impl SubHarmonicSynthDsp {
    pub fn new(params: SubHarmonicSynthParams) -> Result<Self, SubHarmonicSynthError> {
        params.validate()?;
        let mut dsp = Self {
            params,
            gate_threshold_lin: db_to_linear_f32(params.gate_threshold_db),
            detect_hp: Biquad::identity(),
            detect_lp: Biquad::identity(),
            sub1_lp_a: Biquad::identity(),
            sub1_lp_b: Biquad::identity(),
            sub2_lp_a: Biquad::identity(),
            sub2_lp_b: Biquad::identity(),
            output_hp: Biquad::identity(),
            env_follower: EnvelopeFollower::new(
                params.sample_rate_hz,
                params.attack_ms,
                params.release_ms,
            ),
            sub1_env_follower: EnvelopeFollower::new(
                params.sample_rate_hz,
                params.attack_ms,
                params.release_ms,
            ),
            sub2_env_follower: EnvelopeFollower::new(
                params.sample_rate_hz,
                params.attack_ms,
                params.release_ms,
            ),
            divider: SubDivider::new(),
            telemetry: SubHarmonicTelemetry::zeroed(),
        };
        dsp.recompute_filters();
        Ok(dsp)
    }

    pub fn set_params(
        &mut self,
        params: SubHarmonicSynthParams,
    ) -> Result<(), SubHarmonicSynthError> {
        params.validate()?;
        self.params = params;
        self.gate_threshold_lin = db_to_linear_f32(params.gate_threshold_db);
        self.recompute_filters();
        Ok(())
    }

    pub fn params(&self) -> SubHarmonicSynthParams {
        self.params
    }

    pub fn telemetry(&self) -> SubHarmonicTelemetry {
        self.telemetry
    }

    pub fn reset(&mut self) {
        self.detect_hp.reset();
        self.detect_lp.reset();
        self.sub1_lp_a.reset();
        self.sub1_lp_b.reset();
        self.sub2_lp_a.reset();
        self.sub2_lp_b.reset();
        self.output_hp.reset();
        self.env_follower.reset();
        self.sub1_env_follower.reset();
        self.sub2_env_follower.reset();
        self.divider.reset();
        self.telemetry = SubHarmonicTelemetry::zeroed();
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        let dry = self.sanitize_input(input);
        if self.params.bypass {
            self.telemetry.output_peak = max_f32(self.telemetry.output_peak, abs_f32(dry));
            return dry;
        }
        let wet = self.compute_wet(dry);
        let out = self.sanitize_output(dry * self.params.dry_gain + wet * self.params.wet_gain);
        self.telemetry.output_peak = max_f32(self.telemetry.output_peak, abs_f32(out));
        out
    }

    pub fn process_stereo_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let dry_l = self.sanitize_input(left);
        let dry_r = self.sanitize_input(right);
        if self.params.bypass {
            self.telemetry.output_peak = max_f32(
                self.telemetry.output_peak,
                max_f32(abs_f32(dry_l), abs_f32(dry_r)),
            );
            return (dry_l, dry_r);
        }
        let detect_in = if self.params.mono_sum_input {
            0.5 * (dry_l + dry_r)
        } else {
            dry_l
        };
        let wet = self.compute_wet(detect_in) * self.params.wet_gain;
        let out_l = self.sanitize_output(dry_l * self.params.dry_gain + wet);
        let out_r = self.sanitize_output(dry_r * self.params.dry_gain + wet);
        self.telemetry.output_peak = max_f32(
            self.telemetry.output_peak,
            max_f32(abs_f32(out_l), abs_f32(out_r)),
        );
        (out_l, out_r)
    }

    pub fn process_mono_in_place(&mut self, buffer: &mut [f32]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }

    pub fn process_stereo_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), SubHarmonicSynthError> {
        if left.len() != right.len() {
            return Err(SubHarmonicSynthError::InvalidChannelLayout);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_stereo_frame(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }

    fn recompute_filters(&mut self) {
        let sr = self.params.sample_rate_hz;
        let low_hz = self.params.low_cutoff_hz;
        let high_hz = self.params.high_cutoff_hz;
        self.detect_hp = Biquad::highpass(sr, low_hz, BUTTERWORTH_Q);
        self.detect_lp = Biquad::lowpass(sr, high_hz, BUTTERWORTH_Q);

        let sub1_cutoff = clamp_f32(
            high_hz * 0.5 * SUB_WAVE_LP_MULT,
            MIN_CUTOFF_HZ,
            sr * MAX_CUTOFF_NYQUIST_RATIO,
        );
        let sub2_cutoff = clamp_f32(
            high_hz * 0.25 * SUB_WAVE_LP_MULT,
            MIN_CUTOFF_HZ,
            sr * MAX_CUTOFF_NYQUIST_RATIO,
        );
        self.sub1_lp_a = Biquad::lowpass(sr, sub1_cutoff, BUTTERWORTH_Q);
        self.sub1_lp_b = Biquad::lowpass(sr, sub1_cutoff, BUTTERWORTH_Q);
        self.sub2_lp_a = Biquad::lowpass(sr, sub2_cutoff, BUTTERWORTH_Q);
        self.sub2_lp_b = Biquad::lowpass(sr, sub2_cutoff, BUTTERWORTH_Q);
        self.output_hp = Biquad::highpass(sr, self.params.highpass_hz, BUTTERWORTH_Q);

        self.env_follower
            .update_coeffs(sr, self.params.attack_ms, self.params.release_ms);
        self.sub1_env_follower
            .update_coeffs(sr, self.params.attack_ms, self.params.release_ms);
        self.sub2_env_follower
            .update_coeffs(sr, self.params.attack_ms, self.params.release_ms);
    }

    fn sanitize_input(&mut self, value: f32) -> f32 {
        if is_finite_f32(value) {
            flush_denormal(value)
        } else {
            self.telemetry.sanitized_non_finite_count =
                self.telemetry.sanitized_non_finite_count.saturating_add(1);
            0.0
        }
    }

    fn sanitize_output(&mut self, value: f32) -> f32 {
        if is_finite_f32(value) {
            flush_denormal(value)
        } else {
            self.telemetry.sanitized_non_finite_count =
                self.telemetry.sanitized_non_finite_count.saturating_add(1);
            0.0
        }
    }

    fn compute_wet(&mut self, detect_in: f32) -> f32 {
        let hp_sig = self.detect_hp.process(detect_in);
        let band_sig = self.detect_lp.process(hp_sig);
        let env = self.env_follower.process(band_sig);
        let gate_open = env >= self.gate_threshold_lin;
        self.telemetry.input_env = env;
        self.telemetry.gate_open = gate_open;

        let (raw_sub1, raw_sub2) = match self.params.detection {
            DetectionMode::ZeroCrossingFlipFlop => self.divider.process_zero_crossing(
                band_sig,
                self.params.hysteresis,
                gate_open,
                &mut self.telemetry,
            ),
            DetectionMode::HalfWaveRectified => self.divider.process_half_wave(
                band_sig,
                self.params.hysteresis,
                gate_open,
                &mut self.telemetry,
            ),
        };

        let shaped_sub1 = self.sub1_lp_b.process(self.sub1_lp_a.process(raw_sub1));
        let shaped_sub2 = self.sub2_lp_b.process(self.sub2_lp_a.process(raw_sub2));

        let amp_sub1 = match self.params.detection {
            DetectionMode::ZeroCrossingFlipFlop => shaped_sub1 * env,
            DetectionMode::HalfWaveRectified => shaped_sub1,
        };
        let amp_sub2 = match self.params.detection {
            DetectionMode::ZeroCrossingFlipFlop => shaped_sub2 * env,
            DetectionMode::HalfWaveRectified => shaped_sub2,
        };

        let (w1, w2) = match self.params.mode {
            SubHarmonicMode::OctaveDown => (self.params.sub_one_octave_gain, 0.0),
            SubHarmonicMode::TwoOctavesDown => (0.0, self.params.sub_two_octave_gain),
            SubHarmonicMode::DualSubBlend => (
                self.params.sub_one_octave_gain,
                self.params.sub_two_octave_gain,
            ),
        };

        let sub1_out = amp_sub1 * w1;
        let sub2_out = amp_sub2 * w2;
        self.telemetry.sub1_env = self.sub1_env_follower.process(sub1_out);
        self.telemetry.sub2_env = self.sub2_env_follower.process(sub2_out);

        let mixed = sub1_out + sub2_out;
        let saturated = apply_drive(mixed, self.params.drive);
        self.output_hp.process(saturated)
    }
}

fn apply_drive(sample: f32, drive: f32) -> f32 {
    if drive <= 0.0 {
        return sample;
    }
    let pre = 1.0 + drive * 4.0;
    let shaped = tanh_f32(sample * pre);
    let norm = tanh_f32(pre);
    if norm > 1.0e-6 { shaped / norm } else { shaped }
}

fn time_constant_coeff(sample_rate_hz: f32, time_ms: f32) -> f32 {
    let tau_s = max_f32(time_ms * 0.001, 1.0e-5);
    let x = -1.0 / (sample_rate_hz * tau_s);
    clamp_f32(exp_f32(x), 0.0, 0.999_999)
}

fn flush_denormal(x: f32) -> f32 {
    if abs_f32(x) < DENORMAL_FLOOR { 0.0 } else { x }
}

fn abs_f32(x: f32) -> f32 {
    f32::from_bits(x.to_bits() & 0x7fff_ffff)
}

fn max_f32(a: f32, b: f32) -> f32 {
    if a > b { a } else { b }
}

fn clamp_f32(x: f32, lo: f32, hi: f32) -> f32 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

fn is_finite_f32(x: f32) -> bool {
    (x.to_bits() & 0x7f80_0000) != 0x7f80_0000
}

fn sin_f32(x: f32) -> f32 {
    let mut y = x;
    let k = (y / TAU) as i32;
    y -= (k as f32) * TAU;
    if y > PI {
        y -= TAU;
    } else if y < -PI {
        y += TAU;
    }
    let sign = if y < 0.0 { -1.0 } else { 1.0 };
    let mut a = abs_f32(y);
    if a > PI * 0.5 {
        a = PI - a;
    }
    let a2 = a * a;
    let poly =
        a * (1.0 - a2 * (1.0 / 6.0 - a2 * (1.0 / 120.0 - a2 * (1.0 / 5040.0 - a2 / 362_880.0))));
    sign * poly
}

fn cos_f32(x: f32) -> f32 {
    sin_f32(x + PI * 0.5)
}

fn exp_f32(x: f32) -> f32 {
    if x <= -87.0 {
        return 0.0;
    }
    if x >= 88.0 {
        return 3.4e38;
    }
    let scaled = x / LN2;
    let n = if scaled >= 0.0 {
        (scaled + 0.5) as i32
    } else {
        (scaled - 0.5) as i32
    };
    let r = x - (n as f32) * LN2;
    let r2 = r * r;
    let r3 = r2 * r;
    let r4 = r2 * r2;
    let r5 = r4 * r;
    let r6 = r4 * r2;
    let p = 1.0
        + r
        + r2 * 0.5
        + r3 * (1.0 / 6.0)
        + r4 * (1.0 / 24.0)
        + r5 * (1.0 / 120.0)
        + r6 * (1.0 / 720.0);
    let exp_bits = ((n + 127).clamp(1, 254) as u32) << 23;
    p * f32::from_bits(exp_bits)
}

fn tanh_f32(x: f32) -> f32 {
    if x > 10.0 {
        return 1.0;
    }
    if x < -10.0 {
        return -1.0;
    }
    let e2x = exp_f32(2.0 * x);
    (e2x - 1.0) / (e2x + 1.0)
}

fn db_to_linear_f32(db: f32) -> f32 {
    exp_f32(db * (LN10 / 20.0))
}
