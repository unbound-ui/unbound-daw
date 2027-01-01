use core::error::Error;
use core::fmt;

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_BASE_DELAY_MS: f32 = 1.0;
const MAX_BASE_DELAY_MS: f32 = 30.0;
const MIN_WOW_RATE_HZ: f32 = 0.05;
const MAX_WOW_RATE_HZ: f32 = 2.5;
const MAX_WOW_DEPTH_MS: f32 = 8.0;
const MIN_FLUTTER_RATE_HZ: f32 = 3.0;
const MAX_FLUTTER_RATE_HZ: f32 = 18.0;
const MAX_FLUTTER_DEPTH_MS: f32 = 3.0;
const MAX_STEREO_PHASE_DEG: f32 = 180.0;
const MIN_ROLLOFF_HZ: f32 = 1_200.0;
const MAX_ROLLOFF_NYQUIST_RATIO: f32 = 0.45;
const MIN_TRIM_DB: f32 = -24.0;
const MAX_TRIM_DB: f32 = 12.0;
const MAX_DELAY_SAMPLES: usize = 16_384;
const DELAY_MASK: usize = MAX_DELAY_SAMPLES - 1;
const DENORMAL_THRESHOLD: f32 = 1.0e-24;
const PI: f32 = core::f32::consts::PI;
const TAU: f32 = core::f32::consts::TAU;
const LN_10_OVER_20: f32 = 0.115_129_255;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum DelayInterpMode {
    Linear,
    Cubic,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum VinylWarmthError {
    InvalidSampleRate,
    InvalidBaseDelayMs,
    InvalidWowRateHz,
    InvalidWowDepthMs,
    InvalidFlutterRateHz,
    InvalidFlutterDepthMs,
    InvalidDriftAmount,
    InvalidStereoPhaseDeg,
    InvalidWarmthDrive,
    InvalidEvenHarmonic,
    InvalidOddHarmonic,
    InvalidRolloffHz,
    InvalidMix,
    InvalidOutputTrimDb,
    DelayOverflow,
    ChannelLengthMismatch,
}

impl VinylWarmthError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限值且位于 8000 至 384000 赫兹之间",
            Self::InvalidBaseDelayMs => "基础延迟时间必须为有限值且位于 1.0 至 30.0 毫秒之间",
            Self::InvalidWowRateHz => "慢速转速抖动频率必须为有限值且位于 0.05 至 2.5 赫兹之间",
            Self::InvalidWowDepthMs => "慢速转速抖动深度必须为有限值且位于 0.0 至 8.0 毫秒之间",
            Self::InvalidFlutterRateHz => "快速转速抖动频率必须为有限值且位于 3.0 至 18.0 赫兹之间",
            Self::InvalidFlutterDepthMs => "快速转速抖动深度必须为有限值且位于 0.0 至 3.0 毫秒之间",
            Self::InvalidDriftAmount => "随机转速漂移量必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidStereoPhaseDeg => "立体声相位偏移必须为有限值且位于 0.0 至 180.0 度之间",
            Self::InvalidWarmthDrive => "温润饱和驱动量必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidEvenHarmonic => "偶次谐波分量必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidOddHarmonic => "奇次谐波分量必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidRolloffHz => {
                "高频滚降截止频率必须为有限值且位于 1200 赫兹至采样率的 0.45 倍之间"
            }
            Self::InvalidMix => "干湿混合比例必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidOutputTrimDb => "输出微调增益必须为有限值且位于 -24.0 至 12.0 分贝之间",
            Self::DelayOverflow => "调制总延迟采样数超出固定环形缓冲区容量",
            Self::ChannelLengthMismatch => "左右声道输入缓冲区长度不一致",
        }
    }
}

impl fmt::Display for VinylWarmthError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for VinylWarmthError {}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct VinylWarmthConfig {
    pub sample_rate_hz: f32,
    pub base_delay_ms: f32,
    pub wow_rate_hz: f32,
    pub wow_depth_ms: f32,
    pub flutter_rate_hz: f32,
    pub flutter_depth_ms: f32,
    pub drift_amount: f32,
    pub stereo_phase_deg: f32,
    pub interp_mode: DelayInterpMode,
    pub warmth_drive: f32,
    pub even_harmonic: f32,
    pub odd_harmonic: f32,
    pub hf_rolloff_hz: f32,
    pub mix: f32,
    pub output_trim_db: f32,
    pub bypass: bool,
}

impl Default for VinylWarmthConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            base_delay_ms: 6.0,
            wow_rate_hz: 0.45,
            wow_depth_ms: 1.2,
            flutter_rate_hz: 6.8,
            flutter_depth_ms: 0.22,
            drift_amount: 0.15,
            stereo_phase_deg: 35.0,
            interp_mode: DelayInterpMode::Cubic,
            warmth_drive: 0.35,
            even_harmonic: 0.22,
            odd_harmonic: 0.18,
            hf_rolloff_hz: 11_500.0,
            mix: 1.0,
            output_trim_db: 0.0,
            bypass: false,
        }
    }
}

impl VinylWarmthConfig {
    pub fn validate(&self) -> Result<(), VinylWarmthError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(VinylWarmthError::InvalidSampleRate);
        }
        if !self.base_delay_ms.is_finite()
            || self.base_delay_ms < MIN_BASE_DELAY_MS
            || self.base_delay_ms > MAX_BASE_DELAY_MS
        {
            return Err(VinylWarmthError::InvalidBaseDelayMs);
        }
        if !self.wow_rate_hz.is_finite()
            || self.wow_rate_hz < MIN_WOW_RATE_HZ
            || self.wow_rate_hz > MAX_WOW_RATE_HZ
        {
            return Err(VinylWarmthError::InvalidWowRateHz);
        }
        if !self.wow_depth_ms.is_finite()
            || self.wow_depth_ms < 0.0
            || self.wow_depth_ms > MAX_WOW_DEPTH_MS
        {
            return Err(VinylWarmthError::InvalidWowDepthMs);
        }
        if !self.flutter_rate_hz.is_finite()
            || self.flutter_rate_hz < MIN_FLUTTER_RATE_HZ
            || self.flutter_rate_hz > MAX_FLUTTER_RATE_HZ
        {
            return Err(VinylWarmthError::InvalidFlutterRateHz);
        }
        if !self.flutter_depth_ms.is_finite()
            || self.flutter_depth_ms < 0.0
            || self.flutter_depth_ms > MAX_FLUTTER_DEPTH_MS
        {
            return Err(VinylWarmthError::InvalidFlutterDepthMs);
        }
        if !self.drift_amount.is_finite() || !(0.0..=1.0).contains(&self.drift_amount) {
            return Err(VinylWarmthError::InvalidDriftAmount);
        }
        if !self.stereo_phase_deg.is_finite()
            || self.stereo_phase_deg < 0.0
            || self.stereo_phase_deg > MAX_STEREO_PHASE_DEG
        {
            return Err(VinylWarmthError::InvalidStereoPhaseDeg);
        }
        if !self.warmth_drive.is_finite() || !(0.0..=1.0).contains(&self.warmth_drive) {
            return Err(VinylWarmthError::InvalidWarmthDrive);
        }
        if !self.even_harmonic.is_finite() || !(0.0..=1.0).contains(&self.even_harmonic) {
            return Err(VinylWarmthError::InvalidEvenHarmonic);
        }
        if !self.odd_harmonic.is_finite() || !(0.0..=1.0).contains(&self.odd_harmonic) {
            return Err(VinylWarmthError::InvalidOddHarmonic);
        }
        let max_rolloff = self.sample_rate_hz * MAX_ROLLOFF_NYQUIST_RATIO;
        if !self.hf_rolloff_hz.is_finite()
            || self.hf_rolloff_hz < MIN_ROLLOFF_HZ
            || self.hf_rolloff_hz > max_rolloff
        {
            return Err(VinylWarmthError::InvalidRolloffHz);
        }
        if !self.mix.is_finite() || !(0.0..=1.0).contains(&self.mix) {
            return Err(VinylWarmthError::InvalidMix);
        }
        if !self.output_trim_db.is_finite()
            || self.output_trim_db < MIN_TRIM_DB
            || self.output_trim_db > MAX_TRIM_DB
        {
            return Err(VinylWarmthError::InvalidOutputTrimDb);
        }
        let max_total_ms =
            self.base_delay_ms + self.wow_depth_ms + self.flutter_depth_ms + self.drift_amount;
        let max_samples = max_total_ms * 0.001 * self.sample_rate_hz + 4.0;
        if max_samples >= (MAX_DELAY_SAMPLES - 4) as f32 {
            return Err(VinylWarmthError::DelayOverflow);
        }
        Ok(())
    }
}

#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct VinylWarmthTelemetry {
    pub processed_frames: u64,
    pub flushed_denormals: u64,
    pub sanitized_non_finite: u64,
    pub last_delay_samples_left: f32,
    pub last_delay_samples_right: f32,
    pub peak_output: f32,
}

#[derive(Clone, Debug)]
struct ChannelState {
    buffer: [f32; MAX_DELAY_SAMPLES],
    write_idx: usize,
    dc_prev_in: f32,
    dc_prev_out: f32,
    lp_stage1: f32,
    lp_stage2: f32,
}

impl ChannelState {
    fn new() -> Self {
        Self {
            buffer: [0.0; MAX_DELAY_SAMPLES],
            write_idx: 0,
            dc_prev_in: 0.0,
            dc_prev_out: 0.0,
            lp_stage1: 0.0,
            lp_stage2: 0.0,
        }
    }

    fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write_idx = 0;
        self.dc_prev_in = 0.0;
        self.dc_prev_out = 0.0;
        self.lp_stage1 = 0.0;
        self.lp_stage2 = 0.0;
    }

    fn push_and_read(&mut self, input: f32, delay_samples: f32, mode: DelayInterpMode) -> f32 {
        self.buffer[self.write_idx] = input;
        let max_delay = (MAX_DELAY_SAMPLES - 4) as f32;
        let clamped_delay = delay_samples.clamp(1.0, max_delay);
        let int_delay = clamped_delay as usize;
        let frac = clamped_delay - int_delay as f32;

        let out = match mode {
            DelayInterpMode::Linear => {
                let idx0 = self.write_idx.wrapping_sub(int_delay) & DELAY_MASK;
                let idx1 = idx0.wrapping_sub(1) & DELAY_MASK;
                let s0 = self.buffer[idx0];
                let s1 = self.buffer[idx1];
                s0 + (s1 - s0) * frac
            }
            DelayInterpMode::Cubic => {
                let idx_m1 = self.write_idx.wrapping_sub(int_delay.saturating_sub(1)) & DELAY_MASK;
                let idx0 = self.write_idx.wrapping_sub(int_delay) & DELAY_MASK;
                let idx1 = idx0.wrapping_sub(1) & DELAY_MASK;
                let idx2 = idx1.wrapping_sub(1) & DELAY_MASK;
                let y0 = self.buffer[idx_m1];
                let y1 = self.buffer[idx0];
                let y2 = self.buffer[idx1];
                let y3 = self.buffer[idx2];
                catmull_rom(y0, y1, y2, y3, frac)
            }
        };

        self.write_idx = (self.write_idx + 1) & DELAY_MASK;
        out
    }
}

#[derive(Clone, Debug)]
pub struct VinylWarmthProcessor {
    config: VinylWarmthConfig,
    left: ChannelState,
    right: ChannelState,
    wow_phase: f32,
    flutter_phase: f32,
    drift_state: u32,
    drift_value: f32,
    drift_target: f32,
    drift_counter: u32,
    lp_alpha: f32,
    dc_coeff: f32,
    trim_gain: f32,
    telemetry: VinylWarmthTelemetry,
}

impl VinylWarmthProcessor {
    pub fn new(config: VinylWarmthConfig) -> Result<Self, VinylWarmthError> {
        config.validate()?;
        let (lp_alpha, dc_coeff, trim_gain) = compute_coeffs(&config);
        Ok(Self {
            config,
            left: ChannelState::new(),
            right: ChannelState::new(),
            wow_phase: 0.0,
            flutter_phase: 0.0,
            drift_state: 0x9E37_79B9,
            drift_value: 0.0,
            drift_target: 0.0,
            drift_counter: 0,
            lp_alpha,
            dc_coeff,
            trim_gain,
            telemetry: VinylWarmthTelemetry::default(),
        })
    }

    pub fn config(&self) -> VinylWarmthConfig {
        self.config
    }

    pub fn set_config(&mut self, config: VinylWarmthConfig) -> Result<(), VinylWarmthError> {
        config.validate()?;
        self.config = config;
        let (lp_alpha, dc_coeff, trim_gain) = compute_coeffs(&self.config);
        self.lp_alpha = lp_alpha;
        self.dc_coeff = dc_coeff;
        self.trim_gain = trim_gain;
        Ok(())
    }

    pub fn telemetry(&self) -> VinylWarmthTelemetry {
        self.telemetry
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
        self.wow_phase = 0.0;
        self.flutter_phase = 0.0;
        self.drift_state = 0x9E37_79B9;
        self.drift_value = 0.0;
        self.drift_target = 0.0;
        self.drift_counter = 0;
        self.telemetry = VinylWarmthTelemetry::default();
    }

    pub fn process_frame(&mut self, left_in: f32, right_in: f32) -> (f32, f32) {
        let dry_l = sanitize_sample(left_in, &mut self.telemetry);
        let dry_r = sanitize_sample(right_in, &mut self.telemetry);

        self.telemetry.processed_frames = self.telemetry.processed_frames.saturating_add(1);

        if self.config.bypass {
            let peak = abs_f32(dry_l).max(abs_f32(dry_r));
            if peak > self.telemetry.peak_output {
                self.telemetry.peak_output = peak;
            }
            return (dry_l, dry_r);
        }

        let inv_sr = 1.0 / self.config.sample_rate_hz;
        let drift_mod = self.step_drift();
        let stereo_offset = self.config.stereo_phase_deg / 360.0;

        let wow_l = fast_sin_norm(self.wow_phase);
        let wow_r = fast_sin_norm(wrap_phase_01(self.wow_phase + stereo_offset));
        let flt_l = fast_sin_norm(self.flutter_phase);
        let flt_r = fast_sin_norm(wrap_phase_01(self.flutter_phase + stereo_offset * 0.5));

        let ms_to_samples = 0.001 * self.config.sample_rate_hz;
        let base_s = self.config.base_delay_ms * ms_to_samples;
        let wow_s = self.config.wow_depth_ms * ms_to_samples;
        let flt_s = self.config.flutter_depth_ms * ms_to_samples;
        let drift_s = self.config.drift_amount * ms_to_samples;

        let min_guard = 1.5;
        let delay_l = (base_s + wow_s * wow_l + flt_s * flt_l + drift_s * drift_mod).max(min_guard);
        let delay_r = (base_s + wow_s * wow_r + flt_s * flt_r + drift_s * drift_mod).max(min_guard);

        self.telemetry.last_delay_samples_left = delay_l;
        self.telemetry.last_delay_samples_right = delay_r;

        self.wow_phase = wrap_phase_01(self.wow_phase + self.config.wow_rate_hz * inv_sr);
        self.flutter_phase =
            wrap_phase_01(self.flutter_phase + self.config.flutter_rate_hz * inv_sr);

        let delayed_l = self
            .left
            .push_and_read(dry_l, delay_l, self.config.interp_mode);
        let delayed_r = self
            .right
            .push_and_read(dry_r, delay_r, self.config.interp_mode);

        let sat_l = apply_warm_saturation(
            delayed_l,
            self.config.warmth_drive,
            self.config.even_harmonic,
            self.config.odd_harmonic,
        );
        let sat_r = apply_warm_saturation(
            delayed_r,
            self.config.warmth_drive,
            self.config.even_harmonic,
            self.config.odd_harmonic,
        );

        let dc_coeff = self.dc_coeff;
        let lp_alpha = self.lp_alpha;

        let wet_l = process_tone_stage(
            &mut self.left,
            sat_l,
            dc_coeff,
            lp_alpha,
            &mut self.telemetry,
        );
        let wet_r = process_tone_stage(
            &mut self.right,
            sat_r,
            dc_coeff,
            lp_alpha,
            &mut self.telemetry,
        );

        let mix = self.config.mix;
        let inv_mix = 1.0 - mix;
        let out_l = sanitize_sample(
            (dry_l * inv_mix + wet_l * mix) * self.trim_gain,
            &mut self.telemetry,
        );
        let out_r = sanitize_sample(
            (dry_r * inv_mix + wet_r * mix) * self.trim_gain,
            &mut self.telemetry,
        );

        let peak = abs_f32(out_l).max(abs_f32(out_r));
        if peak > self.telemetry.peak_output {
            self.telemetry.peak_output = peak;
        }

        (out_l, out_r)
    }

    pub fn process_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), VinylWarmthError> {
        if left.len() != right.len() {
            return Err(VinylWarmthError::ChannelLengthMismatch);
        }
        for idx in 0..left.len() {
            let (out_l, out_r) = self.process_frame(left[idx], right[idx]);
            left[idx] = out_l;
            right[idx] = out_r;
        }
        Ok(())
    }

    fn step_drift(&mut self) -> f32 {
        let update_interval = (self.config.sample_rate_hz * 0.25) as u32;
        let interval = update_interval.max(1);
        if self.drift_counter == 0 {
            let mut x = self.drift_state;
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            self.drift_state = x;
            let norm = (x as f32) / (u32::MAX as f32);
            self.drift_target = norm * 2.0 - 1.0;
            self.drift_counter = interval;
        } else {
            self.drift_counter -= 1;
        }
        let slew = 2.0 / (self.config.sample_rate_hz * 0.4 + 1.0);
        self.drift_value += (self.drift_target - self.drift_value) * slew;
        flush_denormal_raw(self.drift_value)
    }
}

fn process_tone_stage(
    ch: &mut ChannelState,
    input: f32,
    dc_coeff: f32,
    lp_alpha: f32,
    telemetry: &mut VinylWarmthTelemetry,
) -> f32 {
    let dc_out = input - ch.dc_prev_in + dc_coeff * ch.dc_prev_out;
    let dc_clean = sanitize_sample(dc_out, telemetry);
    ch.dc_prev_in = sanitize_sample(input, telemetry);
    ch.dc_prev_out = dc_clean;

    let lp1 = ch.lp_stage1 + lp_alpha * (dc_clean - ch.lp_stage1);
    let lp1_clean = sanitize_sample(lp1, telemetry);
    ch.lp_stage1 = lp1_clean;

    let lp2 = ch.lp_stage2 + lp_alpha * (lp1_clean - ch.lp_stage2);
    let lp2_clean = sanitize_sample(lp2, telemetry);
    ch.lp_stage2 = lp2_clean;

    lp2_clean
}

fn compute_coeffs(config: &VinylWarmthConfig) -> (f32, f32, f32) {
    let wc = TAU * config.hf_rolloff_hz / config.sample_rate_hz;
    let lp_alpha = (1.0 - approx_exp_neg(wc)).clamp(0.001, 0.999);
    let dc_wc = TAU * 12.0 / config.sample_rate_hz;
    let dc_coeff = approx_exp_neg(dc_wc).clamp(0.95, 0.9999);
    let trim_gain = db_to_linear(config.output_trim_db);
    (lp_alpha, dc_coeff, trim_gain)
}

fn apply_warm_saturation(x: f32, drive: f32, even_amt: f32, odd_amt: f32) -> f32 {
    if drive <= 0.0 || (even_amt <= 0.0 && odd_amt <= 0.0) {
        return x;
    }
    let gain = 1.0 + drive * 2.4;
    let driven = x * gain;
    let odd_sig = approx_tanh(driven);
    let abs_d = abs_f32(driven);
    let even_sig = (driven * driven) / (1.0 + abs_d + 0.25);
    let blend = x * (1.0 - drive * 0.55) + (odd_sig * odd_amt + even_sig * even_amt * 0.45) * drive;
    let norm = 1.0 / (1.0 + drive * 0.25);
    blend * norm
}

fn catmull_rom(y0: f32, y1: f32, y2: f32, y3: f32, t: f32) -> f32 {
    let c0 = y1;
    let c1 = 0.5 * (y2 - y0);
    let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
    let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
    ((c3 * t + c2) * t + c1) * t + c0
}

fn wrap_phase_01(phase: f32) -> f32 {
    let mut p = phase;
    while p >= 1.0 {
        p -= 1.0;
    }
    while p < 0.0 {
        p += 1.0;
    }
    p
}

fn fast_sin_norm(phase01: f32) -> f32 {
    let p = wrap_phase_01(phase01);
    let x = if p < 0.5 {
        p * TAU - PI
    } else {
        (p - 1.0) * TAU - PI
    };
    let shifted = if p < 0.5 { x + PI } else { (p - 0.5) * TAU };
    let sign = if p < 0.5 { 1.0 } else { -1.0 };
    let b = 4.0 / PI;
    let c = -4.0 / (PI * PI);
    let y = b * shifted + c * shifted * abs_f32(shifted);
    let refined = 0.225 * (y * abs_f32(y) - y) + y;
    sign * refined
}

fn approx_tanh(x: f32) -> f32 {
    if x >= 3.0 {
        return 1.0;
    }
    if x <= -3.0 {
        return -1.0;
    }
    let x2 = x * x;
    x * (27.0 + x2) / (27.0 + 9.0 * x2)
}

fn approx_exp_neg(x: f32) -> f32 {
    if x <= 0.0 {
        return 1.0;
    }
    if x >= 16.0 {
        return 0.0;
    }
    let scaled = x * 0.0625;
    let t = 1.0 - scaled + 0.5 * scaled * scaled - scaled * scaled * scaled * 0.166_666_67;
    let clamped = t.max(0.0);
    let t2 = clamped * clamped;
    let t4 = t2 * t2;
    let t8 = t4 * t4;
    t8 * t8
}

fn db_to_linear(db: f32) -> f32 {
    let x = db * LN_10_OVER_20;
    if x <= 0.0 {
        approx_exp_neg(-x)
    } else {
        let inv = approx_exp_neg(x);
        if inv <= 1.0e-12 { 1.0e12 } else { 1.0 / inv }
    }
}

fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
}

fn flush_denormal_raw(x: f32) -> f32 {
    if abs_f32(x) < DENORMAL_THRESHOLD {
        0.0
    } else {
        x
    }
}

fn sanitize_sample(x: f32, telemetry: &mut VinylWarmthTelemetry) -> f32 {
    if !x.is_finite() {
        telemetry.sanitized_non_finite = telemetry.sanitized_non_finite.saturating_add(1);
        return 0.0;
    }
    if x != 0.0 && abs_f32(x) < DENORMAL_THRESHOLD {
        telemetry.flushed_denormals = telemetry.flushed_denormals.saturating_add(1);
        return 0.0;
    }
    x
}

#[cfg(test)]
mod tests;
