use core::error::Error;
use core::fmt;

const DENORMAL_THRESHOLD: f64 = 1.0e-24;
const LN_2: f64 = 0.693_147_180_559_945_3;
const LN_10: f64 = 2.302_585_092_994_046;
const TWO_PI: f64 = 6.283_185_307_179_586;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_DRIVE_DB: f64 = -24.0;
const MAX_DRIVE_DB: f64 = 24.0;
const MIN_TRIM_DB: f64 = -24.0;
const MAX_TRIM_DB: f64 = 24.0;
const MAX_SMOOTHING_MS: f64 = 500.0;
const MIN_AUTO_GAIN: f64 = 0.25;
const MAX_AUTO_GAIN: f64 = 4.0;
const ENV_EPSILON: f64 = 1.0e-6;
const DC_BLOCK_HZ: f64 = 15.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TapeBiasError {
    InvalidSampleRate,
    InvalidInputDriveDb,
    InvalidBiasDrive,
    InvalidAsymmetry,
    InvalidEvenHarmonic,
    InvalidOddHarmonic,
    InvalidHysteresisDepth,
    InvalidRolloffHz,
    InvalidMix,
    InvalidOutputTrimDb,
    InvalidSmoothingMs,
    InvalidAutoGainStrength,
    InvalidBlockLength,
}

impl TapeBiasError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效：必须为有限数值且位于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidInputDriveDb => {
                "输入驱动增益无效：必须为有限数值且位于 -24 dB 至 +24 dB 之间"
            }
            Self::InvalidBiasDrive => "偏磁电流驱动无效：必须为有限数值且位于 -1.0 至 +1.0 之间",
            Self::InvalidAsymmetry => "非对称系数无效：必须为有限数值且位于 -1.0 至 +1.0 之间",
            Self::InvalidEvenHarmonic => "偶次谐波分量无效：必须为有限数值且位于 0.0 至 1.0 之间",
            Self::InvalidOddHarmonic => "奇次谐波分量无效：必须为有限数值且位于 0.0 至 1.0 之间",
            Self::InvalidHysteresisDepth => "磁滞深度无效：必须为有限数值且位于 0.0 至 1.0 之间",
            Self::InvalidRolloffHz => {
                "高频自擦除截止频率无效：必须为有限数值且大于 0 Hz 且低于奈奎斯特频率"
            }
            Self::InvalidMix => "干湿混合比例无效：必须为有限数值且位于 0.0 至 1.0 之间",
            Self::InvalidOutputTrimDb => {
                "输出微调增益无效：必须为有限数值且位于 -24 dB 至 +24 dB 之间"
            }
            Self::InvalidSmoothingMs => {
                "参数平滑时间无效：必须为有限数值且位于 0.0 ms 至 500.0 ms 之间"
            }
            Self::InvalidAutoGainStrength => {
                "自动增益补偿强度无效：必须为有限数值且位于 0.0 至 1.0 之间"
            }
            Self::InvalidBlockLength => "立体声处理缓冲长度不一致：左右声道采样数量必须相同",
        }
    }
}

impl fmt::Display for TapeBiasError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for TapeBiasError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TapeSpeed {
    Ips3_75,
    Ips7_5,
    Ips15,
    Ips30,
}

impl TapeSpeed {
    pub fn default_rolloff_hz(self) -> f64 {
        match self {
            Self::Ips3_75 => 7_500.0,
            Self::Ips7_5 => 12_000.0,
            Self::Ips15 => 18_000.0,
            Self::Ips30 => 24_000.0,
        }
    }

    pub fn saturation_scale(self) -> f64 {
        match self {
            Self::Ips3_75 => 1.30,
            Self::Ips7_5 => 1.15,
            Self::Ips15 => 1.00,
            Self::Ips30 => 0.88,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaturationFormula {
    SoftTanh,
    CubicAsymmetric,
    HysteresisBlend,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuardState {
    Normal,
    FlushedDenormal,
    TrippedNonFinite,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TapeBiasConfig {
    pub sample_rate_hz: f64,
    pub tape_speed: TapeSpeed,
    pub formula: SaturationFormula,
    pub input_drive_db: f64,
    pub bias_drive: f64,
    pub asymmetry: f64,
    pub even_harmonic: f64,
    pub odd_harmonic: f64,
    pub hysteresis_depth: f64,
    pub hf_rolloff_hz_override: Option<f64>,
    pub auto_gain_enabled: bool,
    pub auto_gain_strength: f64,
    pub mix: f64,
    pub output_trim_db: f64,
    pub smoothing_ms: f64,
    pub bypass: bool,
}

impl Default for TapeBiasConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            tape_speed: TapeSpeed::Ips15,
            formula: SaturationFormula::HysteresisBlend,
            input_drive_db: 6.0,
            bias_drive: 0.0,
            asymmetry: 0.15,
            even_harmonic: 0.25,
            odd_harmonic: 0.65,
            hysteresis_depth: 0.35,
            hf_rolloff_hz_override: None,
            auto_gain_enabled: true,
            auto_gain_strength: 1.0,
            mix: 1.0,
            output_trim_db: 0.0,
            smoothing_ms: 5.0,
            bypass: false,
        }
    }
}

impl TapeBiasConfig {
    pub fn validate(&self) -> Result<(), TapeBiasError> {
        if !in_finite_range(self.sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ) {
            return Err(TapeBiasError::InvalidSampleRate);
        }
        if !in_finite_range(self.input_drive_db, MIN_DRIVE_DB, MAX_DRIVE_DB) {
            return Err(TapeBiasError::InvalidInputDriveDb);
        }
        if !in_finite_range(self.bias_drive, -1.0, 1.0) {
            return Err(TapeBiasError::InvalidBiasDrive);
        }
        if !in_finite_range(self.asymmetry, -1.0, 1.0) {
            return Err(TapeBiasError::InvalidAsymmetry);
        }
        if !in_finite_range(self.even_harmonic, 0.0, 1.0) {
            return Err(TapeBiasError::InvalidEvenHarmonic);
        }
        if !in_finite_range(self.odd_harmonic, 0.0, 1.0) {
            return Err(TapeBiasError::InvalidOddHarmonic);
        }
        if !in_finite_range(self.hysteresis_depth, 0.0, 1.0) {
            return Err(TapeBiasError::InvalidHysteresisDepth);
        }
        if let Some(hz) = self.hf_rolloff_hz_override {
            let nyquist = 0.5 * self.sample_rate_hz;
            if !hz.is_finite() || hz <= 0.0 || hz >= nyquist {
                return Err(TapeBiasError::InvalidRolloffHz);
            }
        }
        if !in_finite_range(self.auto_gain_strength, 0.0, 1.0) {
            return Err(TapeBiasError::InvalidAutoGainStrength);
        }
        if !in_finite_range(self.mix, 0.0, 1.0) {
            return Err(TapeBiasError::InvalidMix);
        }
        if !in_finite_range(self.output_trim_db, MIN_TRIM_DB, MAX_TRIM_DB) {
            return Err(TapeBiasError::InvalidOutputTrimDb);
        }
        if !in_finite_range(self.smoothing_ms, 0.0, MAX_SMOOTHING_MS) {
            return Err(TapeBiasError::InvalidSmoothingMs);
        }
        Ok(())
    }

    pub fn effective_rolloff_hz(&self) -> f64 {
        let nyquist_cap = 0.45 * self.sample_rate_hz;
        let base = match self.hf_rolloff_hz_override {
            Some(hz) => hz,
            None => self.tape_speed.default_rolloff_hz(),
        };
        clamp_f64(base, 500.0, nyquist_cap)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TapeBiasTelemetry {
    pub input_peak: f64,
    pub output_peak: f64,
    pub current_auto_gain: f64,
    pub denormals_flushed: u64,
    pub nan_fuse_trips: u64,
    pub guard_state: GuardState,
    pub effective_rolloff_hz: f64,
}

#[derive(Clone, Copy, Debug)]
struct TapeBiasChannel {
    dc_prev_in: f64,
    dc_prev_out: f64,
    magnetization: f64,
    prev_driven: f64,
    hf_state: f64,
    in_env_sq: f64,
    out_env_sq: f64,
    comp_gain: f64,
    cur_drive_lin: f64,
    cur_bias: f64,
    cur_asym: f64,
    cur_mix: f64,
    cur_trim_lin: f64,
}

impl TapeBiasChannel {
    fn new(config: &TapeBiasConfig) -> Self {
        Self {
            dc_prev_in: 0.0,
            dc_prev_out: 0.0,
            magnetization: 0.0,
            prev_driven: 0.0,
            hf_state: 0.0,
            in_env_sq: 0.0,
            out_env_sq: 0.0,
            comp_gain: 1.0,
            cur_drive_lin: db_to_lin(config.input_drive_db),
            cur_bias: config.bias_drive,
            cur_asym: config.asymmetry,
            cur_mix: config.mix,
            cur_trim_lin: db_to_lin(config.output_trim_db),
        }
    }

    fn reset_state(&mut self) {
        self.dc_prev_in = 0.0;
        self.dc_prev_out = 0.0;
        self.magnetization = 0.0;
        self.prev_driven = 0.0;
        self.hf_state = 0.0;
        self.in_env_sq = 0.0;
        self.out_env_sq = 0.0;
        self.comp_gain = 1.0;
    }

    fn sync_params(&mut self, config: &TapeBiasConfig) {
        self.cur_drive_lin = db_to_lin(config.input_drive_db);
        self.cur_bias = config.bias_drive;
        self.cur_asym = config.asymmetry;
        self.cur_mix = config.mix;
        self.cur_trim_lin = db_to_lin(config.output_trim_db);
    }
}

#[derive(Clone, Copy, Debug)]
pub struct TapeBiasProcessor {
    config: TapeBiasConfig,
    channels: [TapeBiasChannel; 2],
    smooth_coeff: f64,
    hf_alpha: f64,
    dc_r: f64,
    env_alpha: f64,
    gain_smooth_alpha: f64,
    telemetry: TapeBiasTelemetry,
}

impl TapeBiasProcessor {
    pub fn new(config: TapeBiasConfig) -> Result<Self, TapeBiasError> {
        config.validate()?;
        let ch = TapeBiasChannel::new(&config);
        let mut proc = Self {
            config,
            channels: [ch, ch],
            smooth_coeff: 1.0,
            hf_alpha: 1.0,
            dc_r: 0.998,
            env_alpha: 0.001,
            gain_smooth_alpha: 0.002,
            telemetry: TapeBiasTelemetry {
                input_peak: 0.0,
                output_peak: 0.0,
                current_auto_gain: 1.0,
                denormals_flushed: 0,
                nan_fuse_trips: 0,
                guard_state: GuardState::Normal,
                effective_rolloff_hz: config.effective_rolloff_hz(),
            },
        };
        proc.recompute_coeffs();
        Ok(proc)
    }

    pub fn update_config(&mut self, config: TapeBiasConfig) -> Result<(), TapeBiasError> {
        config.validate()?;
        self.config = config;
        self.telemetry.effective_rolloff_hz = config.effective_rolloff_hz();
        self.recompute_coeffs();
        Ok(())
    }

    pub fn config(&self) -> TapeBiasConfig {
        self.config
    }

    pub fn reset(&mut self) {
        self.channels[0].reset_state();
        self.channels[1].reset_state();
        self.channels[0].sync_params(&self.config);
        self.channels[1].sync_params(&self.config);
        self.telemetry.guard_state = GuardState::Normal;
        self.telemetry.current_auto_gain = 1.0;
    }

    pub fn reset_telemetry(&mut self) {
        self.telemetry.input_peak = 0.0;
        self.telemetry.output_peak = 0.0;
        self.telemetry.denormals_flushed = 0;
        self.telemetry.nan_fuse_trips = 0;
        self.telemetry.guard_state = GuardState::Normal;
    }

    pub fn telemetry(&self) -> TapeBiasTelemetry {
        self.telemetry
    }

    pub fn process_sample(&mut self, input: f64) -> f64 {
        self.process_channel(0, input)
    }

    pub fn process_stereo_frame(&mut self, left: f64, right: f64) -> (f64, f64) {
        let out_l = self.process_channel(0, left);
        let out_r = self.process_channel(1, right);
        (out_l, out_r)
    }

    pub fn process_block_mono(&mut self, samples: &mut [f64]) {
        for s in samples.iter_mut() {
            *s = self.process_channel(0, *s);
        }
    }

    pub fn process_block_stereo(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), TapeBiasError> {
        if left.len() != right.len() {
            return Err(TapeBiasError::InvalidBlockLength);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_stereo_frame(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }

    fn recompute_coeffs(&mut self) {
        let sr = self.config.sample_rate_hz;
        self.smooth_coeff = if self.config.smoothing_ms <= 0.0 {
            1.0
        } else {
            let tau = self.config.smoothing_ms * 0.001;
            1.0 - exp_approx(-1.0 / (tau * sr))
        };
        let rolloff = self.config.effective_rolloff_hz();
        self.hf_alpha = clamp_f64(1.0 - exp_approx(-TWO_PI * rolloff / sr), 0.001, 1.0);
        self.dc_r = clamp_f64(exp_approx(-TWO_PI * DC_BLOCK_HZ / sr), 0.9, 0.999_9);
        self.env_alpha = clamp_f64(1.0 - exp_approx(-1.0 / (0.040 * sr)), 0.000_05, 0.1);
        self.gain_smooth_alpha = clamp_f64(1.0 - exp_approx(-1.0 / (0.025 * sr)), 0.000_05, 0.1);
    }

    fn flush_denormal(&mut self, value: f64) -> f64 {
        if value != 0.0 && abs_f64(value) < DENORMAL_THRESHOLD {
            self.telemetry.denormals_flushed = self.telemetry.denormals_flushed.saturating_add(1);
            if self.telemetry.guard_state == GuardState::Normal {
                self.telemetry.guard_state = GuardState::FlushedDenormal;
            }
            0.0
        } else {
            value
        }
    }

    fn trip_fuse(&mut self, ch_idx: usize) -> f64 {
        self.telemetry.nan_fuse_trips = self.telemetry.nan_fuse_trips.saturating_add(1);
        self.telemetry.guard_state = GuardState::TrippedNonFinite;
        self.channels[ch_idx].reset_state();
        0.0
    }

    fn process_channel(&mut self, ch_idx: usize, raw_input: f64) -> f64 {
        if !raw_input.is_finite() {
            return self.trip_fuse(ch_idx);
        }
        let x = self.flush_denormal(raw_input);
        let in_abs = abs_f64(x);
        if in_abs > self.telemetry.input_peak {
            self.telemetry.input_peak = in_abs;
        }
        if self.config.bypass {
            if in_abs > self.telemetry.output_peak {
                self.telemetry.output_peak = in_abs;
            }
            return x;
        }

        let target_drive = db_to_lin(self.config.input_drive_db);
        let target_trim = db_to_lin(self.config.output_trim_db);
        let sc = self.smooth_coeff;
        let speed_scale = self.config.tape_speed.saturation_scale();
        let even_amt = self.config.even_harmonic;
        let odd_amt = self.config.odd_harmonic;
        let hyst_depth = self.config.hysteresis_depth;
        let formula = self.config.formula;
        let dc_r = self.dc_r;
        let hf_alpha = self.hf_alpha;
        let env_alpha = self.env_alpha;
        let gain_alpha = self.gain_smooth_alpha;
        let agc_enabled = self.config.auto_gain_enabled;
        let agc_strength = self.config.auto_gain_strength;

        let (wet_out, cur_mix, cur_trim, comp_gain) = {
            let ch = &mut self.channels[ch_idx];
            ch.cur_drive_lin += sc * (target_drive - ch.cur_drive_lin);
            ch.cur_bias += sc * (self.config.bias_drive - ch.cur_bias);
            ch.cur_asym += sc * (self.config.asymmetry - ch.cur_asym);
            ch.cur_mix += sc * (self.config.mix - ch.cur_mix);
            ch.cur_trim_lin += sc * (target_trim - ch.cur_trim_lin);

            let driven = x * ch.cur_drive_lin * speed_scale;
            let bias_offset = ch.cur_bias * 0.45;
            let baseline = eval_waveshaper(bias_offset, ch.cur_asym, even_amt, odd_amt, formula);
            let shaped = eval_waveshaper(
                driven + bias_offset,
                ch.cur_asym,
                even_amt,
                odd_amt,
                formula,
            ) - baseline;

            let delta = abs_f64(driven - ch.prev_driven);
            ch.prev_driven = driven;
            let hyst_rate = clamp_f64(0.18 + 0.65 * delta, 0.18, 0.98);
            ch.magnetization += hyst_rate * (shaped - ch.magnetization);
            let after_hyst = match formula {
                SaturationFormula::HysteresisBlend => {
                    shaped * (1.0 - hyst_depth * 0.55) + ch.magnetization * (hyst_depth * 0.55)
                }
                SaturationFormula::SoftTanh | SaturationFormula::CubicAsymmetric => {
                    shaped * (1.0 - hyst_depth * 0.25) + ch.magnetization * (hyst_depth * 0.25)
                }
            };

            let dc_out = after_hyst - ch.dc_prev_in + dc_r * ch.dc_prev_out;
            ch.dc_prev_in = after_hyst;
            ch.dc_prev_out = dc_out;

            ch.hf_state += hf_alpha * (dc_out - ch.hf_state);
            let filtered = ch.hf_state;

            ch.in_env_sq += env_alpha * (x * x - ch.in_env_sq);
            ch.out_env_sq += env_alpha * (filtered * filtered - ch.out_env_sq);

            if agc_enabled {
                let in_rms = sqrt_approx(ch.in_env_sq);
                let out_rms = sqrt_approx(ch.out_env_sq);
                let desired = if in_rms > ENV_EPSILON && out_rms > ENV_EPSILON {
                    let ratio = clamp_f64(in_rms / out_rms, MIN_AUTO_GAIN, MAX_AUTO_GAIN);
                    1.0 + agc_strength * (ratio - 1.0)
                } else {
                    1.0
                };
                ch.comp_gain += gain_alpha * (desired - ch.comp_gain);
            } else {
                ch.comp_gain += gain_alpha * (1.0 - ch.comp_gain);
            }

            let compensated = filtered * ch.comp_gain;
            (compensated, ch.cur_mix, ch.cur_trim_lin, ch.comp_gain)
        };

        let mixed = (x * (1.0 - cur_mix) + wet_out * cur_mix) * cur_trim;
        if !mixed.is_finite() {
            return self.trip_fuse(ch_idx);
        }
        let cleaned = self.flush_denormal(mixed);
        self.channels[ch_idx].dc_prev_out = self.flush_denormal(self.channels[ch_idx].dc_prev_out);
        self.channels[ch_idx].hf_state = self.flush_denormal(self.channels[ch_idx].hf_state);
        self.channels[ch_idx].magnetization =
            self.flush_denormal(self.channels[ch_idx].magnetization);

        self.telemetry.current_auto_gain = comp_gain;
        let out_abs = abs_f64(cleaned);
        if out_abs > self.telemetry.output_peak {
            self.telemetry.output_peak = out_abs;
        }
        cleaned
    }
}

fn eval_waveshaper(
    u: f64,
    asymmetry: f64,
    even_harmonic: f64,
    odd_harmonic: f64,
    formula: SaturationFormula,
) -> f64 {
    let odd_tanh = tanh_approx(u);
    let odd_cubic = {
        let abs_u = abs_f64(u);
        u / (1.0 + 0.5 * abs_u + 0.15 * u * u)
    };
    let odd_core = match formula {
        SaturationFormula::SoftTanh => odd_tanh,
        SaturationFormula::CubicAsymmetric => odd_cubic,
        SaturationFormula::HysteresisBlend => 0.65 * odd_tanh + 0.35 * odd_cubic,
    };
    let even_term = (u * u) / (1.0 + abs_f64(u) + 0.5 * u * u);
    let shaped = odd_core * (0.4 + 0.6 * odd_harmonic) + even_term * asymmetry * even_harmonic;
    tanh_approx(shaped)
}

pub fn db_to_lin(db: f64) -> f64 {
    exp_approx(db * (LN_10 / 20.0))
}

fn in_finite_range(v: f64, lo: f64, hi: f64) -> bool {
    v.is_finite() && v >= lo && v <= hi
}

fn clamp_f64(v: f64, lo: f64, hi: f64) -> f64 {
    if v < lo {
        lo
    } else if v > hi {
        hi
    } else {
        v
    }
}

fn abs_f64(v: f64) -> f64 {
    if v < 0.0 { -v } else { v }
}

fn exp_approx(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let clamped = clamp_f64(x, -80.0, 80.0);
    let k_f = (clamped / LN_2) + if clamped >= 0.0 { 0.5 } else { -0.5 };
    let k = k_f as i32;
    let r = clamped - (k as f64) * LN_2;
    let r2 = r * r;
    let r3 = r2 * r;
    let r4 = r3 * r;
    let r5 = r4 * r;
    let r6 = r5 * r;
    let poly = 1.0 + r + 0.5 * r2 + r3 / 6.0 + r4 / 24.0 + r5 / 120.0 + r6 / 720.0;
    let exp_bits = ((k + 1023) as u64) << 52;
    poly * f64::from_bits(exp_bits)
}

fn tanh_approx(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    if x > 10.0 {
        return 1.0;
    }
    if x < -10.0 {
        return -1.0;
    }
    let e2x = exp_approx(2.0 * x);
    (e2x - 1.0) / (e2x + 1.0)
}

fn sqrt_approx(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let mut y = f64::from_bits((bits >> 1) + 0x1ff8_0000_0000_0000);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y
}

#[cfg(test)]
mod tests;
