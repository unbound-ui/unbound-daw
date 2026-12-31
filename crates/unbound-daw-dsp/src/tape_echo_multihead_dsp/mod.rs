use core::fmt;

const DELAY_BUF_LEN: usize = 32_768;
const DELAY_BUF_MASK: usize = DELAY_BUF_LEN - 1;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_SPEED_RATIO: f32 = 0.25;
const MAX_SPEED_RATIO: f32 = 4.0;
const MAX_FEEDBACK: f32 = 1.25;
const TWO_PI: f32 = 6.283_185_5;
const PI: f32 = 3.141_592_7;
const BASE_HEAD_MS: [f32; 3] = [118.0, 234.0, 358.0];
const WOW_RATE_HZ: f32 = 0.65;
const FLUTTER_RATE_HZ: f32 = 5.8;
const SPRING_COMB_LEN_A: usize = 1_117;
const SPRING_COMB_LEN_B: usize = 1_451;
const SPRING_AP_LEN_A: usize = 223;
const SPRING_AP_LEN_B: usize = 347;
const SELF_OSC_THRESHOLD: f32 = 0.92;

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum TapeEchoError {
    InvalidSampleRate,
    InvalidSpeedRatio,
    InvalidHeadSelector,
    InvalidParameter,
    InvalidFeedback,
    InvalidMix,
    InvalidTone,
    InvalidBuffer,
}

impl TapeEchoError {
    #[must_use]
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且位于 8000 至 384000 赫兹之间",
            Self::InvalidSpeedRatio => "磁带速度倍率必须为有限正数且位于 0.25 至 4.0 之间",
            Self::InvalidHeadSelector => "磁头模式编号必须位于 1 至 12 之间",
            Self::InvalidParameter => "参数值必须为有限数值",
            Self::InvalidFeedback => "反馈强度必须位于 0.0 至 1.25 之间",
            Self::InvalidMix => "干湿比或音量参数必须位于 0.0 至 1.0 之间",
            Self::InvalidTone => "带通截止频率必须满足 20 赫兹 <= 低切 < 高切 < 奈奎斯特频率",
            Self::InvalidBuffer => "输入与输出音频缓冲长度不一致或为空",
        }
    }
}

impl fmt::Display for TapeEchoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum TapeHeadMode {
    Head1,
    Head2,
    Head3,
    Head1And2,
    Head2And3,
    Head1And3,
    Head1And2And3,
    ReverbOnly,
    Head1AndReverb,
    Head2AndReverb,
    Head3AndReverb,
    AllAndReverb,
}

impl TapeHeadMode {
    pub fn from_selector(selector: u8) -> Result<Self, TapeEchoError> {
        match selector {
            1 => Ok(Self::Head1),
            2 => Ok(Self::Head2),
            3 => Ok(Self::Head3),
            4 => Ok(Self::Head1And2),
            5 => Ok(Self::Head2And3),
            6 => Ok(Self::Head1And3),
            7 => Ok(Self::Head1And2And3),
            8 => Ok(Self::ReverbOnly),
            9 => Ok(Self::Head1AndReverb),
            10 => Ok(Self::Head2AndReverb),
            11 => Ok(Self::Head3AndReverb),
            12 => Ok(Self::AllAndReverb),
            _ => Err(TapeEchoError::InvalidHeadSelector),
        }
    }

    #[must_use]
    pub fn selector_number(self) -> u8 {
        match self {
            Self::Head1 => 1,
            Self::Head2 => 2,
            Self::Head3 => 3,
            Self::Head1And2 => 4,
            Self::Head2And3 => 5,
            Self::Head1And3 => 6,
            Self::Head1And2And3 => 7,
            Self::ReverbOnly => 8,
            Self::Head1AndReverb => 9,
            Self::Head2AndReverb => 10,
            Self::Head3AndReverb => 11,
            Self::AllAndReverb => 12,
        }
    }

    #[must_use]
    pub fn head_gains(self) -> [f32; 3] {
        match self {
            Self::Head1 | Self::Head1AndReverb => [1.0, 0.0, 0.0],
            Self::Head2 | Self::Head2AndReverb => [0.0, 1.0, 0.0],
            Self::Head3 | Self::Head3AndReverb => [0.0, 0.0, 1.0],
            Self::Head1And2 => [0.707, 0.707, 0.0],
            Self::Head2And3 => [0.0, 0.707, 0.707],
            Self::Head1And3 => [0.707, 0.0, 0.707],
            Self::Head1And2And3 | Self::AllAndReverb => [0.577, 0.577, 0.577],
            Self::ReverbOnly => [0.0, 0.0, 0.0],
        }
    }

    #[must_use]
    pub fn reverb_enabled(self) -> bool {
        matches!(
            self,
            Self::ReverbOnly
                | Self::Head1AndReverb
                | Self::Head2AndReverb
                | Self::Head3AndReverb
                | Self::AllAndReverb
        )
    }

    #[must_use]
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Head1 => "磁头 1",
            Self::Head2 => "磁头 2",
            Self::Head3 => "磁头 3",
            Self::Head1And2 => "磁头 1+2",
            Self::Head2And3 => "磁头 2+3",
            Self::Head1And3 => "磁头 1+3",
            Self::Head1And2And3 => "磁头 1+2+3",
            Self::ReverbOnly => "仅弹簧混响",
            Self::Head1AndReverb => "磁头 1+混响",
            Self::Head2AndReverb => "磁头 2+混响",
            Self::Head3AndReverb => "磁头 3+混响",
            Self::AllAndReverb => "全磁头+混响",
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct TapeEchoParams {
    pub mode: TapeHeadMode,
    pub repeat_rate_ratio: f32,
    pub intensity: f32,
    pub echo_volume: f32,
    pub dry_mix: f32,
    pub reverb_volume: f32,
    pub wow_depth: f32,
    pub flutter_depth: f32,
    pub bandpass_low_hz: f32,
    pub bandpass_high_hz: f32,
    pub drive: f32,
    pub stereo_spread: f32,
    pub bypass: bool,
}

impl Default for TapeEchoParams {
    fn default() -> Self {
        Self {
            mode: TapeHeadMode::Head1And2,
            repeat_rate_ratio: 1.0,
            intensity: 0.52,
            echo_volume: 0.45,
            dry_mix: 1.0,
            reverb_volume: 0.25,
            wow_depth: 0.22,
            flutter_depth: 0.16,
            bandpass_low_hz: 110.0,
            bandpass_high_hz: 4_600.0,
            drive: 0.35,
            stereo_spread: 0.55,
            bypass: false,
        }
    }
}

impl TapeEchoParams {
    pub fn validate(self, sample_rate_hz: f32) -> Result<(), TapeEchoError> {
        validate_sample_rate(sample_rate_hz)?;
        if !self.repeat_rate_ratio.is_finite()
            || !(MIN_SPEED_RATIO..=MAX_SPEED_RATIO).contains(&self.repeat_rate_ratio)
        {
            return Err(TapeEchoError::InvalidSpeedRatio);
        }
        if !self.intensity.is_finite() || !(0.0..=MAX_FEEDBACK).contains(&self.intensity) {
            return Err(TapeEchoError::InvalidFeedback);
        }
        let unit_fields = [
            self.echo_volume,
            self.dry_mix,
            self.reverb_volume,
            self.wow_depth,
            self.flutter_depth,
            self.drive,
            self.stereo_spread,
        ];
        for value in unit_fields {
            if !value.is_finite() || !(0.0..=1.0).contains(&value) {
                return Err(TapeEchoError::InvalidMix);
            }
        }
        let nyquist = sample_rate_hz * 0.49;
        if !self.bandpass_low_hz.is_finite()
            || !self.bandpass_high_hz.is_finite()
            || self.bandpass_low_hz < 20.0
            || self.bandpass_low_hz >= self.bandpass_high_hz
            || self.bandpass_high_hz >= nyquist
        {
            return Err(TapeEchoError::InvalidTone);
        }
        Ok(())
    }

    #[must_use]
    pub fn clamped(self, sample_rate_hz: f32) -> Self {
        let sr =
            sanitize_finite(sample_rate_hz, 48_000.0).clamp(MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ);
        let nyquist = sr * 0.48;
        let low = sanitize_finite(self.bandpass_low_hz, 110.0).clamp(20.0, nyquist * 0.5);
        let high = sanitize_finite(self.bandpass_high_hz, 4_600.0).clamp(low + 20.0, nyquist);
        Self {
            mode: self.mode,
            repeat_rate_ratio: sanitize_finite(self.repeat_rate_ratio, 1.0)
                .clamp(MIN_SPEED_RATIO, MAX_SPEED_RATIO),
            intensity: sanitize_finite(self.intensity, 0.52).clamp(0.0, MAX_FEEDBACK),
            echo_volume: sanitize_finite(self.echo_volume, 0.45).clamp(0.0, 1.0),
            dry_mix: sanitize_finite(self.dry_mix, 1.0).clamp(0.0, 1.0),
            reverb_volume: sanitize_finite(self.reverb_volume, 0.25).clamp(0.0, 1.0),
            wow_depth: sanitize_finite(self.wow_depth, 0.22).clamp(0.0, 1.0),
            flutter_depth: sanitize_finite(self.flutter_depth, 0.16).clamp(0.0, 1.0),
            bandpass_low_hz: low,
            bandpass_high_hz: high,
            drive: sanitize_finite(self.drive, 0.35).clamp(0.0, 1.0),
            stereo_spread: sanitize_finite(self.stereo_spread, 0.55).clamp(0.0, 1.0),
            bypass: self.bypass,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct TapeEchoTelemetry {
    pub head_delays_ms: [f32; 3],
    pub head_gains: [f32; 3],
    pub feedback_energy: f32,
    pub wow_phase_norm: f32,
    pub flutter_phase_norm: f32,
    pub saturation_peak: f32,
    pub output_peak: f32,
    pub is_self_oscillating: bool,
    pub frames_processed: u64,
}

#[derive(Clone, Debug)]
struct SpringTank {
    comb_a: [f32; SPRING_COMB_LEN_A],
    comb_b: [f32; SPRING_COMB_LEN_B],
    ap_a: [f32; SPRING_AP_LEN_A],
    ap_b: [f32; SPRING_AP_LEN_B],
    idx_comb_a: usize,
    idx_comb_b: usize,
    idx_ap_a: usize,
    idx_ap_b: usize,
    damp_a: f32,
    damp_b: f32,
}

impl SpringTank {
    fn new() -> Self {
        Self {
            comb_a: [0.0; SPRING_COMB_LEN_A],
            comb_b: [0.0; SPRING_COMB_LEN_B],
            ap_a: [0.0; SPRING_AP_LEN_A],
            ap_b: [0.0; SPRING_AP_LEN_B],
            idx_comb_a: 0,
            idx_comb_b: 0,
            idx_ap_a: 0,
            idx_ap_b: 0,
            damp_a: 0.0,
            damp_b: 0.0,
        }
    }

    fn reset(&mut self) {
        self.comb_a.fill(0.0);
        self.comb_b.fill(0.0);
        self.ap_a.fill(0.0);
        self.ap_b.fill(0.0);
        self.idx_comb_a = 0;
        self.idx_comb_b = 0;
        self.idx_ap_a = 0;
        self.idx_ap_b = 0;
        self.damp_a = 0.0;
        self.damp_b = 0.0;
    }

    fn process(&mut self, input: f32) -> (f32, f32) {
        let ca = self.comb_a[self.idx_comb_a];
        self.damp_a = ca * 0.62 + self.damp_a * 0.38;
        self.comb_a[self.idx_comb_a] = input + self.damp_a * 0.72;
        self.idx_comb_a += 1;
        if self.idx_comb_a >= SPRING_COMB_LEN_A {
            self.idx_comb_a = 0;
        }

        let cb = self.comb_b[self.idx_comb_b];
        self.damp_b = cb * 0.62 + self.damp_b * 0.38;
        self.comb_b[self.idx_comb_b] = input + self.damp_b * 0.69;
        self.idx_comb_b += 1;
        if self.idx_comb_b >= SPRING_COMB_LEN_B {
            self.idx_comb_b = 0;
        }

        let ap_in_a = ca * 0.6 + cb * 0.4;
        let ap_buf_a = self.ap_a[self.idx_ap_a];
        let ap_out_a = -0.5 * ap_in_a + ap_buf_a;
        self.ap_a[self.idx_ap_a] = ap_in_a + 0.5 * ap_buf_a;
        self.idx_ap_a += 1;
        if self.idx_ap_a >= SPRING_AP_LEN_A {
            self.idx_ap_a = 0;
        }

        let ap_in_b = cb * 0.6 + ca * 0.4;
        let ap_buf_b = self.ap_b[self.idx_ap_b];
        let ap_out_b = -0.5 * ap_in_b + ap_buf_b;
        self.ap_b[self.idx_ap_b] = ap_in_b + 0.5 * ap_buf_b;
        self.idx_ap_b += 1;
        if self.idx_ap_b >= SPRING_AP_LEN_B {
            self.idx_ap_b = 0;
        }

        (ap_out_a, ap_out_b)
    }
}

#[derive(Clone, Debug)]
pub struct TapeEchoMultiheadDsp {
    sample_rate_hz: f32,
    params: TapeEchoParams,
    delay_buf: [f32; DELAY_BUF_LEN],
    write_idx: usize,
    wow_phase: f32,
    flutter_phase: f32,
    hp_prev_x: f32,
    hp_prev_y: f32,
    lp_state: f32,
    feedback_sample: f32,
    feedback_energy: f32,
    saturation_peak: f32,
    output_peak: f32,
    smooth_speed: f32,
    smooth_intensity: f32,
    smooth_echo_vol: f32,
    smooth_dry_mix: f32,
    hp_coeff: f32,
    lp_alpha: f32,
    param_alpha: f32,
    frames_processed: u64,
    spring: SpringTank,
}

impl TapeEchoMultiheadDsp {
    pub fn new(sample_rate_hz: f32, params: TapeEchoParams) -> Result<Self, TapeEchoError> {
        params.validate(sample_rate_hz)?;
        let hp_coeff = highpass_coeff(params.bandpass_low_hz, sample_rate_hz);
        let lp_alpha = one_pole_alpha(params.bandpass_high_hz, sample_rate_hz);
        let param_alpha = one_pole_alpha(18.0, sample_rate_hz);
        Ok(Self {
            sample_rate_hz,
            params,
            delay_buf: [0.0; DELAY_BUF_LEN],
            write_idx: 0,
            wow_phase: 0.0,
            flutter_phase: 0.0,
            hp_prev_x: 0.0,
            hp_prev_y: 0.0,
            lp_state: 0.0,
            feedback_sample: 0.0,
            feedback_energy: 0.0,
            saturation_peak: 0.0,
            output_peak: 0.0,
            smooth_speed: params.repeat_rate_ratio,
            smooth_intensity: params.intensity,
            smooth_echo_vol: params.echo_volume,
            smooth_dry_mix: params.dry_mix,
            hp_coeff,
            lp_alpha,
            param_alpha,
            frames_processed: 0,
            spring: SpringTank::new(),
        })
    }

    #[must_use]
    pub fn sample_rate_hz(&self) -> f32 {
        self.sample_rate_hz
    }

    #[must_use]
    pub fn params(&self) -> TapeEchoParams {
        self.params
    }

    pub fn set_params(&mut self, params: TapeEchoParams) -> Result<(), TapeEchoError> {
        params.validate(self.sample_rate_hz)?;
        self.params = params;
        self.hp_coeff = highpass_coeff(params.bandpass_low_hz, self.sample_rate_hz);
        self.lp_alpha = one_pole_alpha(params.bandpass_high_hz, self.sample_rate_hz);
        Ok(())
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f32) -> Result<(), TapeEchoError> {
        self.params.validate(sample_rate_hz)?;
        self.sample_rate_hz = sample_rate_hz;
        self.hp_coeff = highpass_coeff(self.params.bandpass_low_hz, sample_rate_hz);
        self.lp_alpha = one_pole_alpha(self.params.bandpass_high_hz, sample_rate_hz);
        self.param_alpha = one_pole_alpha(18.0, sample_rate_hz);
        self.reset();
        Ok(())
    }

    pub fn reset(&mut self) {
        self.delay_buf.fill(0.0);
        self.write_idx = 0;
        self.wow_phase = 0.0;
        self.flutter_phase = 0.0;
        self.hp_prev_x = 0.0;
        self.hp_prev_y = 0.0;
        self.lp_state = 0.0;
        self.feedback_sample = 0.0;
        self.feedback_energy = 0.0;
        self.saturation_peak = 0.0;
        self.output_peak = 0.0;
        self.smooth_speed = self.params.repeat_rate_ratio;
        self.smooth_intensity = self.params.intensity;
        self.smooth_echo_vol = self.params.echo_volume;
        self.smooth_dry_mix = self.params.dry_mix;
        self.frames_processed = 0;
        self.spring.reset();
    }

    #[must_use]
    pub fn process_mono_frame(&mut self, input: f32) -> (f32, f32) {
        self.process_stereo_frame(input, input)
    }

    #[must_use]
    pub fn process_stereo_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let dry_l = sanitize_finite(left, 0.0);
        let dry_r = sanitize_finite(right, 0.0);

        if self.params.bypass {
            self.frames_processed = self.frames_processed.saturating_add(1);
            let peak = dry_l.abs().max(dry_r.abs());
            if peak > self.output_peak {
                self.output_peak = peak;
            }
            return (dry_l, dry_r);
        }

        self.smooth_speed += (self.params.repeat_rate_ratio - self.smooth_speed) * self.param_alpha;
        self.smooth_intensity += (self.params.intensity - self.smooth_intensity) * self.param_alpha;
        self.smooth_echo_vol += (self.params.echo_volume - self.smooth_echo_vol) * self.param_alpha;
        self.smooth_dry_mix += (self.params.dry_mix - self.smooth_dry_mix) * self.param_alpha;

        let wow_lfo = sin_approx(self.wow_phase);
        let flutter_lfo = sin_approx(self.flutter_phase);
        self.wow_phase = wrap_unit_phase(self.wow_phase + WOW_RATE_HZ / self.sample_rate_hz);
        self.flutter_phase =
            wrap_unit_phase(self.flutter_phase + FLUTTER_RATE_HZ / self.sample_rate_hz);

        let mod_ms = wow_lfo * (self.params.wow_depth * 3.8)
            + flutter_lfo * (self.params.flutter_depth * 0.75);

        let mono_in = 0.5 * (dry_l + dry_r);
        let write_raw = mono_in + self.feedback_sample * self.smooth_intensity;
        let saturated = soft_tape_saturate(write_raw, self.params.drive);
        let sat_abs = saturated.abs();
        if sat_abs > self.saturation_peak {
            self.saturation_peak = sat_abs;
        }

        self.delay_buf[self.write_idx] = saturated;

        let gains = self.params.mode.head_gains();
        let spread = self.params.stereo_spread;
        let head_pans = [-spread, 0.0, spread];
        let max_delay = (DELAY_BUF_LEN - 4) as f32;

        let mut head_sum = 0.0_f32;
        let mut echo_l = 0.0_f32;
        let mut echo_r = 0.0_f32;

        for idx in 0..3 {
            let head_ms = (BASE_HEAD_MS[idx] / self.smooth_speed + mod_ms).max(1.0);
            let delay_samples = (head_ms * 0.001 * self.sample_rate_hz).clamp(1.0, max_delay);
            let tap = read_cubic_hermite(&self.delay_buf, self.write_idx, delay_samples);
            let weighted = tap * gains[idx];
            head_sum += weighted;
            let pan = head_pans[idx];
            let gain_l = 0.5 * (1.0 - pan);
            let gain_r = 0.5 * (1.0 + pan);
            echo_l += weighted * (gain_l * 1.414_213_5).min(1.0);
            echo_r += weighted * (gain_r * 1.414_213_5).min(1.0);
        }

        let fb_source = if self.params.mode == TapeHeadMode::ReverbOnly {
            0.0
        } else {
            head_sum
        };
        let hp_y = self.hp_coeff * (self.hp_prev_y + fb_source - self.hp_prev_x);
        self.hp_prev_x = fb_source;
        self.hp_prev_y = hp_y;
        self.lp_state += (hp_y - self.lp_state) * self.lp_alpha;
        self.feedback_sample = sanitize_finite(self.lp_state, 0.0);

        let fb_abs = self.feedback_sample.abs();
        self.feedback_energy = self.feedback_energy * 0.992 + fb_abs * 0.008;

        let (rev_l, rev_r) = if self.params.mode.reverb_enabled() {
            let rev_in = mono_in * 0.55 + head_sum * 0.45;
            self.spring.process(rev_in)
        } else {
            (0.0, 0.0)
        };

        let rev_gain = if self.params.mode.reverb_enabled() {
            self.params.reverb_volume
        } else {
            0.0
        };

        let out_l = sanitize_finite(
            dry_l * self.smooth_dry_mix + echo_l * self.smooth_echo_vol + rev_l * rev_gain,
            0.0,
        );
        let out_r = sanitize_finite(
            dry_r * self.smooth_dry_mix + echo_r * self.smooth_echo_vol + rev_r * rev_gain,
            0.0,
        );

        let out_abs = out_l.abs().max(out_r.abs());
        if out_abs > self.output_peak {
            self.output_peak = out_abs;
        }

        self.write_idx = (self.write_idx + 1) & DELAY_BUF_MASK;
        self.frames_processed = self.frames_processed.saturating_add(1);
        (out_l, out_r)
    }

    pub fn process_stereo_block(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> Result<(), TapeEchoError> {
        let len = in_l.len();
        if len == 0 || in_r.len() != len || out_l.len() != len || out_r.len() != len {
            return Err(TapeEchoError::InvalidBuffer);
        }
        for i in 0..len {
            let (l, r) = self.process_stereo_frame(in_l[i], in_r[i]);
            out_l[i] = l;
            out_r[i] = r;
        }
        Ok(())
    }

    #[must_use]
    pub fn telemetry(&self) -> TapeEchoTelemetry {
        let head_delays_ms = [
            BASE_HEAD_MS[0] / self.smooth_speed,
            BASE_HEAD_MS[1] / self.smooth_speed,
            BASE_HEAD_MS[2] / self.smooth_speed,
        ];
        TapeEchoTelemetry {
            head_delays_ms,
            head_gains: self.params.mode.head_gains(),
            feedback_energy: self.feedback_energy,
            wow_phase_norm: self.wow_phase,
            flutter_phase_norm: self.flutter_phase,
            saturation_peak: self.saturation_peak,
            output_peak: self.output_peak,
            is_self_oscillating: self.params.intensity >= SELF_OSC_THRESHOLD
                && self.feedback_energy > 0.05,
            frames_processed: self.frames_processed,
        }
    }
}

fn validate_sample_rate(sample_rate_hz: f32) -> Result<(), TapeEchoError> {
    if !sample_rate_hz.is_finite()
        || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz)
    {
        return Err(TapeEchoError::InvalidSampleRate);
    }
    Ok(())
}

fn sanitize_finite(value: f32, fallback: f32) -> f32 {
    if value.is_finite() { value } else { fallback }
}

fn wrap_unit_phase(phase: f32) -> f32 {
    let mut p = phase;
    while p >= 1.0 {
        p -= 1.0;
    }
    while p < 0.0 {
        p += 1.0;
    }
    p
}

fn sin_approx(phase_turns: f32) -> f32 {
    let p = wrap_unit_phase(phase_turns);
    let x = if p > 0.5 { p - 1.0 } else { p } * TWO_PI;
    let x_fold = if x > PI * 0.5 {
        PI - x
    } else if x < -PI * 0.5 {
        -PI - x
    } else {
        x
    };
    let x2 = x_fold * x_fold;
    let x3 = x_fold * x2;
    let x5 = x3 * x2;
    let x7 = x5 * x2;
    (x_fold - x3 * (1.0 / 6.0) + x5 * (1.0 / 120.0) - x7 * (1.0 / 5_040.0)).clamp(-1.0, 1.0)
}

fn tanh_approx(x: f32) -> f32 {
    let clamped = sanitize_finite(x, 0.0).clamp(-3.0, 3.0);
    let x2 = clamped * clamped;
    (clamped * (27.0 + x2) / (27.0 + 9.0 * x2)).clamp(-1.0, 1.0)
}

fn exp_neg_approx(x: f32) -> f32 {
    let v = sanitize_finite(x, 0.0).clamp(0.0, 12.0);
    let half = v * 0.125;
    let t =
        (1.0 / (1.0 + half + 0.5 * half * half + (1.0 / 6.0) * half * half * half)).clamp(0.0, 1.0);
    let t2 = t * t;
    let t4 = t2 * t2;
    t4 * t4
}

fn one_pole_alpha(cutoff_hz: f32, sample_rate_hz: f32) -> f32 {
    let ratio = (TWO_PI * cutoff_hz / sample_rate_hz).max(0.0);
    (1.0 - exp_neg_approx(ratio)).clamp(0.000_1, 1.0)
}

fn highpass_coeff(cutoff_hz: f32, sample_rate_hz: f32) -> f32 {
    let ratio = (TWO_PI * cutoff_hz / sample_rate_hz).max(0.0);
    exp_neg_approx(ratio).clamp(0.05, 0.999_9)
}

fn soft_tape_saturate(sample: f32, drive: f32) -> f32 {
    let pre_gain = 1.0 + drive.clamp(0.0, 1.0) * 2.4;
    let biased = sample * pre_gain + 0.02 * drive;
    let sat = tanh_approx(biased);
    let dc_comp = tanh_approx(0.02 * drive);
    (sat - dc_comp).clamp(-1.0, 1.0)
}

fn read_cubic_hermite(buf: &[f32; DELAY_BUF_LEN], write_idx: usize, delay_samples: f32) -> f32 {
    let int_delay = delay_samples as usize;
    let frac = delay_samples - int_delay as f32;
    let base = write_idx.wrapping_sub(int_delay) & DELAY_BUF_MASK;
    let y0 = buf[(base + 1) & DELAY_BUF_MASK];
    let y1 = buf[base];
    let y2 = buf[base.wrapping_sub(1) & DELAY_BUF_MASK];
    let y3 = buf[base.wrapping_sub(2) & DELAY_BUF_MASK];
    let c0 = y1;
    let c1 = 0.5 * (y2 - y0);
    let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
    let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
    ((c3 * frac + c2) * frac + c1) * frac + c0
}

#[cfg(test)]
mod tests;
