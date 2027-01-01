use core::error::Error;
use core::fmt;

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_DRIVE_DB: f32 = -24.0;
const MAX_DRIVE_DB: f32 = 24.0;
const MIN_TRIM_DB: f32 = -24.0;
const MAX_TRIM_DB: f32 = 24.0;
const MIN_LOW_FREQ_HZ: f32 = 10.0;
const MAX_LOW_FREQ_HZ: f32 = 400.0;
const MIN_HIGH_ROLLOFF_HZ: f32 = 2_000.0;
const MAX_HIGH_ROLLOFF_HZ: f32 = 96_000.0;
const MIN_SMOOTHING_MS: f32 = 0.0;
const MAX_SMOOTHING_MS: f32 = 500.0;
const SUBNORMAL_FLOOR: f32 = 1.0e-20;
const PI_F32: f32 = core::f32::consts::PI;
const TAU_F32: f32 = core::f32::consts::TAU;
const LN_10_OVER_20: f32 = 0.115_129_255;

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum CoreMaterial {
    IronSilicon,
    Permalloy,
    Amorphous,
    NickelIron,
}

impl CoreMaterial {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::IronSilicon => "硅钢片铁芯",
            Self::Permalloy => "坡莫合金铁芯",
            Self::Amorphous => "非晶合金铁芯",
            Self::NickelIron => "镍铁合金铁芯",
        }
    }

    fn params(self) -> MaterialParams {
        match self {
            Self::IronSilicon => MaterialParams {
                sat_flux: 0.92,
                even_harm: 0.16,
                odd_harm: 0.34,
                lf_phase_scale: 1.15,
                hysteresis_inertia: 0.38,
            },
            Self::Permalloy => MaterialParams {
                sat_flux: 1.12,
                even_harm: 0.12,
                odd_harm: 0.22,
                lf_phase_scale: 0.85,
                hysteresis_inertia: 0.24,
            },
            Self::Amorphous => MaterialParams {
                sat_flux: 1.05,
                even_harm: 0.09,
                odd_harm: 0.18,
                lf_phase_scale: 0.95,
                hysteresis_inertia: 0.20,
            },
            Self::NickelIron => MaterialParams {
                sat_flux: 0.98,
                even_harm: 0.20,
                odd_harm: 0.28,
                lf_phase_scale: 1.05,
                hysteresis_inertia: 0.31,
            },
        }
    }
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum CoreMode {
    LinearClean,
    MagneticWarm,
    HeavySaturate,
}

impl CoreMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::LinearClean => "线性直通",
            Self::MagneticWarm => "磁芯润色",
            Self::HeavySaturate => "重度饱和",
        }
    }

    fn drive_scale(self) -> f32 {
        match self {
            Self::LinearClean => 0.35,
            Self::MagneticWarm => 1.0,
            Self::HeavySaturate => 2.15,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
struct MaterialParams {
    sat_flux: f32,
    even_harm: f32,
    odd_harm: f32,
    lf_phase_scale: f32,
    hysteresis_inertia: f32,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum TransformerError {
    InvalidSampleRate,
    InvalidDriveDb,
    InvalidOutputTrimDb,
    InvalidLowFreqHz,
    InvalidHighRolloffHz,
    CutoffAboveNyquist,
    InvalidHysteresisAmount,
    InvalidBiasAmount,
    InvalidWetMix,
    InvalidPhaseShiftAmount,
    InvalidSmoothingMs,
    InvalidBufferLength,
    InvalidQueryFrequency,
}

impl TransformerError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须是 8000 至 384000 Hz 之间的有限值",
            Self::InvalidDriveDb => "激励增益必须是 -24 至 24 dB 之间的有限值",
            Self::InvalidOutputTrimDb => "输出补偿必须是 -24 至 24 dB 之间的有限值",
            Self::InvalidLowFreqHz => "低频相移特征频率必须是 10 至 400 Hz 之间的有限值",
            Self::InvalidHighRolloffHz => "高频滚降截止频率必须是 2000 至 96000 Hz 之间的有限值",
            Self::CutoffAboveNyquist => "截止频率必须低于奈奎斯特频率",
            Self::InvalidHysteresisAmount => "磁滞系数必须是 0.0 至 1.0 之间的有限值",
            Self::InvalidBiasAmount => "直流偏磁必须是 -1.0 至 1.0 之间的有限值",
            Self::InvalidWetMix => "干湿混合比必须是 0.0 至 1.0 之间的有限值",
            Self::InvalidPhaseShiftAmount => "低频相移强度必须是 0.0 至 1.0 之间的有限值",
            Self::InvalidSmoothingMs => "参数平滑时间必须是 0 至 500 ms 之间的有限值",
            Self::InvalidBufferLength => "左右声道缓冲区长度必须一致且非空",
            Self::InvalidQueryFrequency => "查询频率必须是大于 0 且低于奈奎斯特频率的有限值",
        }
    }
}

impl fmt::Display for TransformerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for TransformerError {}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct TransformerConfig {
    pub sample_rate_hz: f32,
    pub material: CoreMaterial,
    pub mode: CoreMode,
    pub drive_db: f32,
    pub output_trim_db: f32,
    pub low_freq_hz: f32,
    pub low_phase_amount: f32,
    pub high_rolloff_hz: f32,
    pub hysteresis_amount: f32,
    pub dc_bias: f32,
    pub wet_mix: f32,
    pub smoothing_ms: f32,
    pub bypass: bool,
}

impl Default for TransformerConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            material: CoreMaterial::IronSilicon,
            mode: CoreMode::MagneticWarm,
            drive_db: 6.0,
            output_trim_db: 0.0,
            low_freq_hz: 45.0,
            low_phase_amount: 0.65,
            high_rolloff_hz: 18_500.0,
            hysteresis_amount: 0.35,
            dc_bias: 0.05,
            wet_mix: 1.0,
            smoothing_ms: 8.0,
            bypass: false,
        }
    }
}

impl TransformerConfig {
    pub fn validate(&self) -> Result<(), TransformerError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(TransformerError::InvalidSampleRate);
        }
        if !self.drive_db.is_finite()
            || self.drive_db < MIN_DRIVE_DB
            || self.drive_db > MAX_DRIVE_DB
        {
            return Err(TransformerError::InvalidDriveDb);
        }
        if !self.output_trim_db.is_finite()
            || self.output_trim_db < MIN_TRIM_DB
            || self.output_trim_db > MAX_TRIM_DB
        {
            return Err(TransformerError::InvalidOutputTrimDb);
        }
        if !self.low_freq_hz.is_finite()
            || self.low_freq_hz < MIN_LOW_FREQ_HZ
            || self.low_freq_hz > MAX_LOW_FREQ_HZ
        {
            return Err(TransformerError::InvalidLowFreqHz);
        }
        if !self.high_rolloff_hz.is_finite()
            || self.high_rolloff_hz < MIN_HIGH_ROLLOFF_HZ
            || self.high_rolloff_hz > MAX_HIGH_ROLLOFF_HZ
        {
            return Err(TransformerError::InvalidHighRolloffHz);
        }
        let nyquist = 0.5 * self.sample_rate_hz;
        if self.low_freq_hz >= nyquist || self.high_rolloff_hz >= nyquist {
            return Err(TransformerError::CutoffAboveNyquist);
        }
        if !self.hysteresis_amount.is_finite()
            || self.hysteresis_amount < 0.0
            || self.hysteresis_amount > 1.0
        {
            return Err(TransformerError::InvalidHysteresisAmount);
        }
        if !self.dc_bias.is_finite() || self.dc_bias < -1.0 || self.dc_bias > 1.0 {
            return Err(TransformerError::InvalidBiasAmount);
        }
        if !self.wet_mix.is_finite() || self.wet_mix < 0.0 || self.wet_mix > 1.0 {
            return Err(TransformerError::InvalidWetMix);
        }
        if !self.low_phase_amount.is_finite()
            || self.low_phase_amount < 0.0
            || self.low_phase_amount > 1.0
        {
            return Err(TransformerError::InvalidPhaseShiftAmount);
        }
        if !self.smoothing_ms.is_finite()
            || self.smoothing_ms < MIN_SMOOTHING_MS
            || self.smoothing_ms > MAX_SMOOTHING_MS
        {
            return Err(TransformerError::InvalidSmoothingMs);
        }
        Ok(())
    }
}

#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct TransformerTelemetry {
    pub peak_flux: f32,
    pub peak_output: f32,
    pub harmonic_activity: f32,
    pub lf_phase_shift_deg_at_cutoff: f32,
    pub processed_frames: u64,
    pub sanitized_samples: u64,
}

#[derive(Copy, Clone, Debug, Default)]
struct ChannelState {
    flux_state: f32,
    hysteresis_state: f32,
    allpass_x1: f32,
    allpass_y1: f32,
    rolloff_state: f32,
    dc_block_x1: f32,
    dc_block_y1: f32,
}

impl ChannelState {
    fn reset(&mut self) {
        *self = Self::default();
    }
}

#[derive(Clone, Debug)]
pub struct AnalogTransformerCore {
    config: TransformerConfig,
    left: ChannelState,
    right: ChannelState,
    current_drive_lin: f32,
    target_drive_lin: f32,
    current_trim_lin: f32,
    target_trim_lin: f32,
    current_wet_mix: f32,
    target_wet_mix: f32,
    smooth_alpha: f32,
    allpass_coeff: f32,
    rolloff_alpha: f32,
    dc_block_coeff: f32,
    telemetry: TransformerTelemetry,
}

impl AnalogTransformerCore {
    pub fn new(config: TransformerConfig) -> Result<Self, TransformerError> {
        config.validate()?;
        let drive_lin = db_to_linear(config.drive_db) * config.mode.drive_scale();
        let trim_lin = db_to_linear(config.output_trim_db);
        let smooth_alpha = smoothing_alpha(config.smoothing_ms, config.sample_rate_hz);
        let ap_coeff = allpass_coeff(config.low_freq_hz, config.sample_rate_hz);
        let ro_alpha = one_pole_alpha(config.high_rolloff_hz, config.sample_rate_hz);
        let dc_coeff = clamp_f32(1.0 - (TAU_F32 * 8.0 / config.sample_rate_hz), 0.90, 0.9999);
        let cutoff_shift =
            compute_allpass_phase_deg(config.low_freq_hz, config.sample_rate_hz, ap_coeff)
                * config.low_phase_amount
                * config.material.params().lf_phase_scale;
        Ok(Self {
            config,
            left: ChannelState::default(),
            right: ChannelState::default(),
            current_drive_lin: drive_lin,
            target_drive_lin: drive_lin,
            current_trim_lin: trim_lin,
            target_trim_lin: trim_lin,
            current_wet_mix: config.wet_mix,
            target_wet_mix: config.wet_mix,
            smooth_alpha,
            allpass_coeff: ap_coeff,
            rolloff_alpha: ro_alpha,
            dc_block_coeff: dc_coeff,
            telemetry: TransformerTelemetry {
                lf_phase_shift_deg_at_cutoff: cutoff_shift,
                ..TransformerTelemetry::default()
            },
        })
    }

    pub fn update_config(&mut self, config: TransformerConfig) -> Result<(), TransformerError> {
        config.validate()?;
        self.config = config;
        self.target_drive_lin = db_to_linear(config.drive_db) * config.mode.drive_scale();
        self.target_trim_lin = db_to_linear(config.output_trim_db);
        self.target_wet_mix = config.wet_mix;
        self.smooth_alpha = smoothing_alpha(config.smoothing_ms, config.sample_rate_hz);
        self.allpass_coeff = allpass_coeff(config.low_freq_hz, config.sample_rate_hz);
        self.rolloff_alpha = one_pole_alpha(config.high_rolloff_hz, config.sample_rate_hz);
        self.dc_block_coeff =
            clamp_f32(1.0 - (TAU_F32 * 8.0 / config.sample_rate_hz), 0.90, 0.9999);
        self.telemetry.lf_phase_shift_deg_at_cutoff = compute_allpass_phase_deg(
            config.low_freq_hz,
            config.sample_rate_hz,
            self.allpass_coeff,
        ) * config.low_phase_amount
            * config.material.params().lf_phase_scale;
        Ok(())
    }

    pub fn config(&self) -> TransformerConfig {
        self.config
    }

    pub fn telemetry(&self) -> TransformerTelemetry {
        self.telemetry
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
        self.current_drive_lin = self.target_drive_lin;
        self.current_trim_lin = self.target_trim_lin;
        self.current_wet_mix = self.target_wet_mix;
        let cutoff_shift = compute_allpass_phase_deg(
            self.config.low_freq_hz,
            self.config.sample_rate_hz,
            self.allpass_coeff,
        ) * self.config.low_phase_amount
            * self.config.material.params().lf_phase_scale;
        self.telemetry = TransformerTelemetry {
            lf_phase_shift_deg_at_cutoff: cutoff_shift,
            ..TransformerTelemetry::default()
        };
    }

    pub fn estimate_lf_phase_shift_deg(&self, freq_hz: f32) -> Result<f32, TransformerError> {
        let nyquist = 0.5 * self.config.sample_rate_hz;
        if !freq_hz.is_finite() || freq_hz <= 0.0 || freq_hz >= nyquist {
            return Err(TransformerError::InvalidQueryFrequency);
        }
        let base_deg =
            compute_allpass_phase_deg(freq_hz, self.config.sample_rate_hz, self.allpass_coeff);
        Ok(base_deg * self.config.low_phase_amount * self.config.material.params().lf_phase_scale)
    }

    pub fn process_sample_mono(&mut self, input: f32) -> f32 {
        let (dry, sanitized) = sanitize_sample(input);
        if sanitized {
            self.telemetry.sanitized_samples = self.telemetry.sanitized_samples.saturating_add(1);
        }
        self.step_smoothing();
        if self.config.bypass {
            self.telemetry.processed_frames = self.telemetry.processed_frames.saturating_add(1);
            return dry;
        }
        let wet = process_channel(
            dry,
            &mut self.left,
            &self.config,
            self.current_drive_lin,
            self.current_trim_lin,
            self.allpass_coeff,
            self.rolloff_alpha,
            self.dc_block_coeff,
            &mut self.telemetry,
        );
        let out = flush_subnormal(dry + (wet - dry) * self.current_wet_mix);
        let abs_out = abs_f32(out);
        if abs_out > self.telemetry.peak_output {
            self.telemetry.peak_output = abs_out;
        }
        self.telemetry.processed_frames = self.telemetry.processed_frames.saturating_add(1);
        out
    }

    pub fn process_frame_stereo(&mut self, left: f32, right: f32) -> (f32, f32) {
        let (dry_l, san_l) = sanitize_sample(left);
        let (dry_r, san_r) = sanitize_sample(right);
        if san_l {
            self.telemetry.sanitized_samples = self.telemetry.sanitized_samples.saturating_add(1);
        }
        if san_r {
            self.telemetry.sanitized_samples = self.telemetry.sanitized_samples.saturating_add(1);
        }
        self.step_smoothing();
        if self.config.bypass {
            self.telemetry.processed_frames = self.telemetry.processed_frames.saturating_add(1);
            return (dry_l, dry_r);
        }
        let wet_l = process_channel(
            dry_l,
            &mut self.left,
            &self.config,
            self.current_drive_lin,
            self.current_trim_lin,
            self.allpass_coeff,
            self.rolloff_alpha,
            self.dc_block_coeff,
            &mut self.telemetry,
        );
        let wet_r = process_channel(
            dry_r,
            &mut self.right,
            &self.config,
            self.current_drive_lin,
            self.current_trim_lin,
            self.allpass_coeff,
            self.rolloff_alpha,
            self.dc_block_coeff,
            &mut self.telemetry,
        );
        let out_l = flush_subnormal(dry_l + (wet_l - dry_l) * self.current_wet_mix);
        let out_r = flush_subnormal(dry_r + (wet_r - dry_r) * self.current_wet_mix);
        let peak = abs_f32(out_l).max(abs_f32(out_r));
        if peak > self.telemetry.peak_output {
            self.telemetry.peak_output = peak;
        }
        self.telemetry.processed_frames = self.telemetry.processed_frames.saturating_add(1);
        (out_l, out_r)
    }

    pub fn process_stereo_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), TransformerError> {
        if left.is_empty() || left.len() != right.len() {
            return Err(TransformerError::InvalidBufferLength);
        }
        for i in 0..left.len() {
            let (out_l, out_r) = self.process_frame_stereo(left[i], right[i]);
            left[i] = out_l;
            right[i] = out_r;
        }
        Ok(())
    }

    fn step_smoothing(&mut self) {
        self.current_drive_lin +=
            (self.target_drive_lin - self.current_drive_lin) * self.smooth_alpha;
        self.current_trim_lin += (self.target_trim_lin - self.current_trim_lin) * self.smooth_alpha;
        self.current_wet_mix += (self.target_wet_mix - self.current_wet_mix) * self.smooth_alpha;
    }
}

#[allow(clippy::too_many_arguments)]
fn process_channel(
    dry: f32,
    state: &mut ChannelState,
    config: &TransformerConfig,
    drive_lin: f32,
    trim_lin: f32,
    allpass_coeff: f32,
    rolloff_alpha: f32,
    dc_block_coeff: f32,
    telemetry: &mut TransformerTelemetry,
) -> f32 {
    let mat = config.material.params();
    let excited = dry * drive_lin;

    let hyst_drive = config.hysteresis_amount * mat.hysteresis_inertia;
    let magnetizing = excited + state.hysteresis_state * hyst_drive;
    state.flux_state = flush_subnormal(state.flux_state + (magnetizing - state.flux_state) * 0.62);
    let bias = config.dc_bias * 0.35;
    let flux_norm = (state.flux_state + bias) / mat.sat_flux;
    let sat_core = tanh_f32(flux_norm) * mat.sat_flux;
    let bias_offset = tanh_f32(bias / mat.sat_flux) * mat.sat_flux;
    let sym = sat_core - bias_offset;
    let even_term = mat.even_harm * sym * sym * 0.35 * if sym >= 0.0 { 1.0 } else { -0.5 };
    let odd_term = mat.odd_harm * (sym - tanh_f32(sym));
    let saturated = match config.mode {
        CoreMode::LinearClean => dry + 0.12 * (sym - dry),
        CoreMode::MagneticWarm => sym + even_term + 0.55 * odd_term,
        CoreMode::HeavySaturate => tanh_f32(1.35 * (sym + even_term + odd_term)),
    };
    state.hysteresis_state = flush_subnormal(sat_core * 0.85 + state.hysteresis_state * 0.15);

    let abs_flux = abs_f32(flux_norm);
    if abs_flux > telemetry.peak_flux {
        telemetry.peak_flux = abs_flux;
    }
    let delta_harm = abs_f32(saturated - excited);
    telemetry.harmonic_activity =
        flush_subnormal(telemetry.harmonic_activity * 0.995 + delta_harm * 0.005);

    let ap_y = flush_subnormal(
        allpass_coeff * saturated + state.allpass_x1 - allpass_coeff * state.allpass_y1,
    );
    state.allpass_x1 = flush_subnormal(saturated);
    state.allpass_y1 = ap_y;
    let phased = saturated + (-ap_y - saturated) * config.low_phase_amount;

    state.rolloff_state =
        flush_subnormal(state.rolloff_state + rolloff_alpha * (phased - state.rolloff_state));
    let rolled = state.rolloff_state;

    let dc_out = flush_subnormal(rolled - state.dc_block_x1 + dc_block_coeff * state.dc_block_y1);
    state.dc_block_x1 = flush_subnormal(rolled);
    state.dc_block_y1 = dc_out;

    flush_subnormal(dc_out * trim_lin)
}

fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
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

fn flush_subnormal(x: f32) -> f32 {
    if abs_f32(x) < SUBNORMAL_FLOOR || !x.is_finite() {
        0.0
    } else {
        x
    }
}

fn sanitize_sample(x: f32) -> (f32, bool) {
    if x.is_finite() {
        (flush_subnormal(x), false)
    } else {
        (0.0, true)
    }
}

fn exp_f32(x: f32) -> f32 {
    let clamped = clamp_f32(x, -20.0, 20.0);
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut k = 1.0;
    while k <= 14.0 {
        term *= clamped / k;
        sum += term;
        k += 1.0;
    }
    sum
}

fn tanh_f32(x: f32) -> f32 {
    let v = clamp_f32(x, -6.0, 6.0);
    let v2 = v * v;
    let num = v * (135_135.0 + v2 * (17_325.0 + v2 * (378.0 + v2)));
    let den = 135_135.0 + v2 * (62_370.0 + v2 * (3_150.0 + v2 * 28.0));
    if abs_f32(den) < SUBNORMAL_FLOOR {
        0.0
    } else {
        clamp_f32(num / den, -1.0, 1.0)
    }
}

fn db_to_linear(db: f32) -> f32 {
    exp_f32(db * LN_10_OVER_20)
}

fn smoothing_alpha(smoothing_ms: f32, sample_rate_hz: f32) -> f32 {
    if smoothing_ms <= 0.0 {
        return 1.0;
    }
    let samples = smoothing_ms * 0.001 * sample_rate_hz;
    if samples <= 1.0 {
        1.0
    } else {
        clamp_f32(1.0 - exp_f32(-1.0 / samples), 0.0001, 1.0)
    }
}

fn one_pole_alpha(cutoff_hz: f32, sample_rate_hz: f32) -> f32 {
    let omega = TAU_F32 * clamp_f32(cutoff_hz, 1.0, 0.49 * sample_rate_hz) / sample_rate_hz;
    clamp_f32(1.0 - exp_f32(-omega), 0.0001, 1.0)
}

fn sin_f32(x: f32) -> f32 {
    let mut a = x;
    while a > PI_F32 {
        a -= TAU_F32;
    }
    while a < -PI_F32 {
        a += TAU_F32;
    }
    let x2 = a * a;
    a * (1.0 - x2 * (1.0 / 6.0 - x2 * (1.0 / 120.0 - x2 * (1.0 / 5040.0))))
}

fn cos_f32(x: f32) -> f32 {
    sin_f32(x + 0.5 * PI_F32)
}

fn tan_f32(x: f32) -> f32 {
    let c = cos_f32(x);
    if abs_f32(c) < 1.0e-6 {
        if sin_f32(x) >= 0.0 { 1.0e6 } else { -1.0e6 }
    } else {
        sin_f32(x) / c
    }
}

fn allpass_coeff(cutoff_hz: f32, sample_rate_hz: f32) -> f32 {
    let w = PI_F32 * clamp_f32(cutoff_hz, 1.0, 0.48 * sample_rate_hz) / sample_rate_hz;
    let t = tan_f32(w);
    clamp_f32((t - 1.0) / (t + 1.0), -0.9999, 0.9999)
}

fn atan_f32(x: f32) -> f32 {
    let ax = abs_f32(x);
    let inv = ax > 1.0;
    let z = if inv { 1.0 / ax } else { ax };
    let z2 = z * z;
    let base = z * (0.999_866 - z2 * (0.330_299_5 - z2 * (0.180_141 - z2 * 0.085_133)));
    let out = if inv { 0.5 * PI_F32 - base } else { base };
    if x < 0.0 { -out } else { out }
}

fn compute_allpass_phase_deg(freq_hz: f32, sample_rate_hz: f32, a: f32) -> f32 {
    let w = TAU_F32 * clamp_f32(freq_hz, 0.1, 0.49 * sample_rate_hz) / sample_rate_hz;
    let cw = cos_f32(w);
    let sw = sin_f32(w);
    let num_re = a + cw;
    let num_im = -sw;
    let den_re = 1.0 + a * cw;
    let den_im = -a * sw;
    let den_mag2 = den_re * den_re + den_im * den_im;
    if den_mag2 < SUBNORMAL_FLOOR {
        return 0.0;
    }
    let re = (num_re * den_re + num_im * den_im) / den_mag2;
    let im = (num_im * den_re - num_re * den_im) / den_mag2;
    let rad = if re > 0.0 {
        atan_f32(im / re)
    } else if re < 0.0 && im >= 0.0 {
        atan_f32(im / re) + PI_F32
    } else if re < 0.0 && im < 0.0 {
        atan_f32(im / re) - PI_F32
    } else if im > 0.0 {
        0.5 * PI_F32
    } else if im < 0.0 {
        -0.5 * PI_F32
    } else {
        0.0
    };
    clamp_f32(180.0 - abs_f32(rad * (180.0 / PI_F32)), 0.0, 180.0)
}
