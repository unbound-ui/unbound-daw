#![cfg_attr(not(test), no_std)]

use core::fmt;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_THRESHOLD_DB: f64 = -96.0;
const MAX_THRESHOLD_DB: f64 = 0.0;
const MIN_RATIO: f64 = 1.0;
const MAX_RATIO: f64 = 100.0;
const MIN_KNEE_WIDTH_DB: f64 = 0.0;
const MAX_KNEE_WIDTH_DB: f64 = 36.0;
const MIN_FLOOR_DB: f64 = -120.0;
const MAX_FLOOR_DB: f64 = 0.0;
const MIN_ATTACK_MS: f64 = 0.01;
const MAX_ATTACK_MS: f64 = 500.0;
const MIN_RELEASE_MS: f64 = 1.0;
const MAX_RELEASE_MS: f64 = 5_000.0;
const MIN_HOLD_MS: f64 = 0.0;
const MAX_HOLD_MS: f64 = 2_000.0;
const MIN_RMS_WINDOW_MS: f64 = 0.0;
const MAX_RMS_WINDOW_MS: f64 = 100.0;
const MIN_SC_HPF_HZ: f64 = 20.0;
const MIN_SC_LPF_HZ: f64 = 200.0;
const MAX_NYQUIST_FACTOR: f64 = 0.45;
const MIN_MAKEUP_GAIN_DB: f64 = -24.0;
const MAX_MAKEUP_GAIN_DB: f64 = 24.0;
const MAX_LOOKAHEAD_SAMPLES: usize = 4_096;
const ENV_FLOOR_DB: f64 = -144.0;
const DENORMAL_THRESHOLD: f64 = 1.0e-20;
const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;
const INV_LN_10: f64 = core::f64::consts::LOG10_E;
const TWO_PI: f64 = core::f64::consts::TAU;
const SQRT_HALF: f64 = 0.707_106_781_186_547_6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExpanderError {
    InvalidSampleRate,
    InvalidThresholdDb,
    InvalidRatio,
    InvalidKneeWidthDb,
    InvalidFloorDb,
    InvalidAttackMs,
    InvalidReleaseMs,
    InvalidHoldMs,
    InvalidRmsWindowMs,
    InvalidSidechainHpfHz,
    InvalidSidechainLpfHz,
    InvalidSidechainCutoffOrder,
    InvalidStereoLink,
    InvalidMakeupGainDb,
    InvalidMix,
    InvalidLookaheadSamples,
    InvalidBlockLength,
}

impl ExpanderError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限数值且处于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidThresholdDb => "扩展阈值必须为有限数值且处于 -96 dB 至 0 dB 之间",
            Self::InvalidRatio => "扩展比必须为有限数值且处于 1.0 至 100.0 之间",
            Self::InvalidKneeWidthDb => "软拐点宽度必须为有限数值且处于 0 dB 至 36 dB 之间",
            Self::InvalidFloorDb => "最大衰减底限必须为有限数值且处于 -120 dB 至 0 dB 之间",
            Self::InvalidAttackMs => "启动时间必须为有限数值且处于 0.01 ms 至 500 ms 之间",
            Self::InvalidReleaseMs => "释放时间必须为有限数值且处于 1 ms 至 5000 ms 之间",
            Self::InvalidHoldMs => "保持时间必须为有限数值且处于 0 ms 至 2000 ms 之间",
            Self::InvalidRmsWindowMs => "均方根检测窗长必须为有限数值且处于 0 ms 至 100 ms 之间",
            Self::InvalidSidechainHpfHz => {
                "侧链高通截止频率必须为 0 Hz 或处于 20 Hz 至采样率 0.45 倍之间"
            }
            Self::InvalidSidechainLpfHz => {
                "侧链低通截止频率必须为 0 Hz 或处于 200 Hz 至采样率 0.45 倍之间"
            }
            Self::InvalidSidechainCutoffOrder => "侧链高通截止频率必须严格低于低通截止频率",
            Self::InvalidStereoLink => "立体声链接系数必须为有限数值且处于 0.0 至 1.0 之间",
            Self::InvalidMakeupGainDb => "补偿增益必须为有限数值且处于 -24 dB 至 24 dB 之间",
            Self::InvalidMix => "干湿比必须为有限数值且处于 0.0 至 1.0 之间",
            Self::InvalidLookaheadSamples => "前瞻缓冲采样数不得超过 4096",
            Self::InvalidBlockLength => "音频块长度无效或左右及侧链声道长度不一致",
        }
    }
}

impl fmt::Display for ExpanderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectionMode {
    Peak,
    Rms,
    Hybrid,
}

impl DetectionMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Peak => "峰值检测",
            Self::Rms => "均方根检测",
            Self::Hybrid => "混合检测",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KneeCurveMode {
    Hard,
    QuadraticSoft,
    CubicSoft,
}

impl KneeCurveMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Hard => "硬拐点",
            Self::QuadraticSoft => "二次软拐点",
            Self::CubicSoft => "三次平滑软拐点",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DownwardExpanderConfig {
    pub sample_rate_hz: f64,
    pub threshold_db: f64,
    pub ratio: f64,
    pub knee_width_db: f64,
    pub knee_mode: KneeCurveMode,
    pub floor_db: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub hold_ms: f64,
    pub rms_window_ms: f64,
    pub detection_mode: DetectionMode,
    pub sidechain_hpf_hz: f64,
    pub sidechain_lpf_hz: f64,
    pub stereo_link: f64,
    pub makeup_gain_db: f64,
    pub mix: f64,
    pub lookahead_samples: usize,
    pub bypass: bool,
}

impl Default for DownwardExpanderConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            threshold_db: -36.0,
            ratio: 2.5,
            knee_width_db: 6.0,
            knee_mode: KneeCurveMode::QuadraticSoft,
            floor_db: -24.0,
            attack_ms: 2.0,
            release_ms: 120.0,
            hold_ms: 15.0,
            rms_window_ms: 10.0,
            detection_mode: DetectionMode::Hybrid,
            sidechain_hpf_hz: 80.0,
            sidechain_lpf_hz: 0.0,
            stereo_link: 1.0,
            makeup_gain_db: 0.0,
            mix: 1.0,
            lookahead_samples: 0,
            bypass: false,
        }
    }
}

impl DownwardExpanderConfig {
    pub fn gentle_noise_reduction(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            threshold_db: -48.0,
            ratio: 2.0,
            knee_width_db: 12.0,
            knee_mode: KneeCurveMode::CubicSoft,
            floor_db: -18.0,
            attack_ms: 3.0,
            release_ms: 180.0,
            hold_ms: 25.0,
            rms_window_ms: 15.0,
            detection_mode: DetectionMode::Rms,
            sidechain_hpf_hz: 100.0,
            sidechain_lpf_hz: 10_000.0,
            stereo_link: 1.0,
            makeup_gain_db: 0.0,
            mix: 1.0,
            lookahead_samples: 0,
            bypass: false,
        }
    }

    pub fn drum_bleed_control(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            threshold_db: -28.0,
            ratio: 4.0,
            knee_width_db: 4.0,
            knee_mode: KneeCurveMode::QuadraticSoft,
            floor_db: -36.0,
            attack_ms: 0.5,
            release_ms: 90.0,
            hold_ms: 12.0,
            rms_window_ms: 2.0,
            detection_mode: DetectionMode::Peak,
            sidechain_hpf_hz: 120.0,
            sidechain_lpf_hz: 6_000.0,
            stereo_link: 0.5,
            makeup_gain_db: 0.0,
            mix: 1.0,
            lookahead_samples: 48,
            bypass: false,
        }
    }

    pub fn validate(&self) -> Result<(), ExpanderError> {
        if !in_range_finite(self.sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ) {
            return Err(ExpanderError::InvalidSampleRate);
        }
        if !in_range_finite(self.threshold_db, MIN_THRESHOLD_DB, MAX_THRESHOLD_DB) {
            return Err(ExpanderError::InvalidThresholdDb);
        }
        if !in_range_finite(self.ratio, MIN_RATIO, MAX_RATIO) {
            return Err(ExpanderError::InvalidRatio);
        }
        if !in_range_finite(self.knee_width_db, MIN_KNEE_WIDTH_DB, MAX_KNEE_WIDTH_DB) {
            return Err(ExpanderError::InvalidKneeWidthDb);
        }
        if !in_range_finite(self.floor_db, MIN_FLOOR_DB, MAX_FLOOR_DB) {
            return Err(ExpanderError::InvalidFloorDb);
        }
        if !in_range_finite(self.attack_ms, MIN_ATTACK_MS, MAX_ATTACK_MS) {
            return Err(ExpanderError::InvalidAttackMs);
        }
        if !in_range_finite(self.release_ms, MIN_RELEASE_MS, MAX_RELEASE_MS) {
            return Err(ExpanderError::InvalidReleaseMs);
        }
        if !in_range_finite(self.hold_ms, MIN_HOLD_MS, MAX_HOLD_MS) {
            return Err(ExpanderError::InvalidHoldMs);
        }
        if !in_range_finite(self.rms_window_ms, MIN_RMS_WINDOW_MS, MAX_RMS_WINDOW_MS) {
            return Err(ExpanderError::InvalidRmsWindowMs);
        }
        let max_cutoff = self.sample_rate_hz * MAX_NYQUIST_FACTOR;
        if !self.sidechain_hpf_hz.is_finite()
            || (self.sidechain_hpf_hz != 0.0
                && !in_range_finite(self.sidechain_hpf_hz, MIN_SC_HPF_HZ, max_cutoff))
        {
            return Err(ExpanderError::InvalidSidechainHpfHz);
        }
        if !self.sidechain_lpf_hz.is_finite()
            || (self.sidechain_lpf_hz != 0.0
                && !in_range_finite(self.sidechain_lpf_hz, MIN_SC_LPF_HZ, max_cutoff))
        {
            return Err(ExpanderError::InvalidSidechainLpfHz);
        }
        if self.sidechain_hpf_hz > 0.0
            && self.sidechain_lpf_hz > 0.0
            && self.sidechain_hpf_hz >= self.sidechain_lpf_hz
        {
            return Err(ExpanderError::InvalidSidechainCutoffOrder);
        }
        if !in_range_finite(self.stereo_link, 0.0, 1.0) {
            return Err(ExpanderError::InvalidStereoLink);
        }
        if !in_range_finite(self.makeup_gain_db, MIN_MAKEUP_GAIN_DB, MAX_MAKEUP_GAIN_DB) {
            return Err(ExpanderError::InvalidMakeupGainDb);
        }
        if !in_range_finite(self.mix, 0.0, 1.0) {
            return Err(ExpanderError::InvalidMix);
        }
        if self.lookahead_samples > MAX_LOOKAHEAD_SAMPLES {
            return Err(ExpanderError::InvalidLookaheadSamples);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransferEvaluation {
    pub gain_reduction_db: f64,
    pub output_db: f64,
    pub knee_active: bool,
    pub floor_engaged: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExpanderTelemetry {
    pub input_peak_db: f64,
    pub sidechain_level_db: f64,
    pub target_gr_db: f64,
    pub smoothed_gr_db: f64,
    pub max_gr_db: f64,
    pub output_peak_db: f64,
    pub hold_active: bool,
    pub floor_engaged: bool,
    pub knee_active: bool,
    pub samples_processed: u64,
}

impl Default for ExpanderTelemetry {
    fn default() -> Self {
        Self {
            input_peak_db: ENV_FLOOR_DB,
            sidechain_level_db: ENV_FLOOR_DB,
            target_gr_db: 0.0,
            smoothed_gr_db: 0.0,
            max_gr_db: 0.0,
            output_peak_db: ENV_FLOOR_DB,
            hold_active: false,
            floor_engaged: false,
            knee_active: false,
            samples_processed: 0,
        }
    }
}

fn in_range_finite(value: f64, min_val: f64, max_val: f64) -> bool {
    value.is_finite() && value >= min_val && value <= max_val
}

fn flush_denormal(value: f64) -> f64 {
    if !value.is_finite() || value.abs() < DENORMAL_THRESHOLD {
        0.0
    } else {
        value
    }
}

fn sanitize_sample(sample: f32) -> f64 {
    let val = f64::from(sample);
    flush_denormal(val)
}

fn clamp_f64(value: f64, min_val: f64, max_val: f64) -> f64 {
    if !value.is_finite() {
        return min_val;
    }
    if value < min_val {
        min_val
    } else if value > max_val {
        max_val
    } else {
        value
    }
}

fn round_to_i64(value: f64) -> i64 {
    if value >= 0.0 {
        (value + 0.5) as i64
    } else {
        (value - 0.5) as i64
    }
}

pub fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x.is_sign_positive() {
            f64::INFINITY
        } else {
            0.0
        };
    }
    if x <= -708.0 {
        return 0.0;
    }
    if x >= 709.0 {
        return f64::INFINITY;
    }
    let k = round_to_i64(x / LN_2);
    let r = x - (k as f64) * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut idx = 1;
    while idx <= 16 {
        term *= r / (idx as f64);
        sum += term;
        idx += 1;
    }
    let biased = (k + 1023).clamp(0, 2047) as u64;
    let scale = f64::from_bits(biased << 52);
    sum * scale
}

pub fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return f64::NEG_INFINITY;
    }
    let bits = x.to_bits();
    let mut exp = ((bits >> 52) & 0x7ff) as i64 - 1023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000;
    let mut m = f64::from_bits(mant_bits);
    if m < SQRT_HALF {
        m *= 2.0;
        exp -= 1;
    } else if m > 1.0 / SQRT_HALF {
        m *= 0.5;
        exp += 1;
    }
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let mut power = y;
    let mut acc = 0.0;
    let mut denom = 1.0;
    let mut step = 0;
    while step < 12 {
        acc += power / denom;
        power *= y2;
        denom += 2.0;
        step += 1;
    }
    2.0 * acc + (exp as f64) * LN_2
}

pub fn log10_f64(x: f64) -> f64 {
    let val = ln_f64(x);
    if val.is_finite() {
        val * INV_LN_10
    } else {
        f64::NEG_INFINITY
    }
}

pub fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN_10)
}

pub fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let half_bits = (x.to_bits() >> 1) + 0x1ff8_0000_0000_0000;
    let mut guess = f64::from_bits(half_bits);
    let mut step = 0;
    while step < 6 {
        guess = 0.5 * (guess + x / guess);
        step += 1;
    }
    guess
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() {
        return if db.is_sign_positive() {
            f64::INFINITY
        } else {
            0.0
        };
    }
    if db <= ENV_FLOOR_DB {
        return 0.0;
    }
    pow10_f64(db * 0.05)
}

pub fn linear_to_db(amp: f64, floor_db: f64) -> f64 {
    if !amp.is_finite() || amp <= 0.0 {
        return floor_db;
    }
    let db = 20.0 * log10_f64(amp);
    if !db.is_finite() || db < floor_db {
        floor_db
    } else {
        db
    }
}

pub fn one_pole_coeff(time_ms: f64, sample_rate_hz: f64) -> f64 {
    if !time_ms.is_finite()
        || time_ms <= 0.0
        || !sample_rate_hz.is_finite()
        || sample_rate_hz <= 0.0
    {
        return 0.0;
    }
    let samples = time_ms * 0.001 * sample_rate_hz;
    if samples <= 0.0 {
        return 0.0;
    }
    exp_f64(-1.0 / samples)
}

pub fn evaluate_transfer(level_db: f64, cfg: &DownwardExpanderConfig) -> TransferEvaluation {
    let input = if level_db.is_finite() {
        level_db
    } else if level_db.is_sign_positive() {
        0.0
    } else {
        ENV_FLOOR_DB
    };
    let slope = (cfg.ratio - 1.0).max(0.0);
    let knee_w = cfg.knee_width_db.max(0.0);
    let half_w = 0.5 * knee_w;
    let upper = cfg.threshold_db + half_w;
    let lower = cfg.threshold_db - half_w;

    let (raw_gr, knee_active) = if slope == 0.0 {
        (0.0, false)
    } else if cfg.knee_mode == KneeCurveMode::Hard || knee_w <= 1.0e-6 {
        if input < cfg.threshold_db {
            (slope * (input - cfg.threshold_db), false)
        } else {
            (0.0, false)
        }
    } else if input >= upper {
        (0.0, false)
    } else if input <= lower {
        (slope * (input - cfg.threshold_db), false)
    } else {
        match cfg.knee_mode {
            KneeCurveMode::Hard => (0.0, false),
            KneeCurveMode::QuadraticSoft => {
                let d = input - upper;
                let gr = -slope * (d * d) / (2.0 * knee_w);
                (gr, true)
            }
            KneeCurveMode::CubicSoft => {
                let u = clamp_f64((upper - input) / knee_w, 0.0, 1.0);
                let blend = 0.5 * u * u * u * (2.0 - u);
                let gr = -slope * knee_w * blend;
                (gr, true)
            }
        }
    };

    let raw_non_pos = if raw_gr > 0.0 { 0.0 } else { raw_gr };
    let floor_engaged = raw_non_pos <= cfg.floor_db;
    let gr = if floor_engaged {
        cfg.floor_db
    } else {
        raw_non_pos
    };
    TransferEvaluation {
        gain_reduction_db: gr,
        output_db: input + gr,
        knee_active,
        floor_engaged,
    }
}

pub fn effective_slope_at_db(level_db: f64, cfg: &DownwardExpanderConfig) -> f64 {
    let eps = 1.0e-3;
    let a = evaluate_transfer(level_db - eps, cfg).output_db;
    let b = evaluate_transfer(level_db + eps, cfg).output_db;
    (b - a) / (2.0 * eps)
}

#[derive(Debug, Clone, Copy)]
struct SidechainFilter {
    hpf_enabled: bool,
    lpf_enabled: bool,
    hpf_coeff: f64,
    lpf_coeff: f64,
    hpf_prev_in: f64,
    hpf_prev_out: f64,
    lpf_state: f64,
}

impl SidechainFilter {
    fn new() -> Self {
        Self {
            hpf_enabled: false,
            lpf_enabled: false,
            hpf_coeff: 0.0,
            lpf_coeff: 0.0,
            hpf_prev_in: 0.0,
            hpf_prev_out: 0.0,
            lpf_state: 0.0,
        }
    }

    fn configure(&mut self, hpf_hz: f64, lpf_hz: f64, sample_rate_hz: f64) {
        if hpf_hz > 0.0 {
            self.hpf_enabled = true;
            self.hpf_coeff = exp_f64(-TWO_PI * hpf_hz / sample_rate_hz);
        } else {
            self.hpf_enabled = false;
            self.hpf_coeff = 0.0;
        }
        if lpf_hz > 0.0 {
            self.lpf_enabled = true;
            self.lpf_coeff = exp_f64(-TWO_PI * lpf_hz / sample_rate_hz);
        } else {
            self.lpf_enabled = false;
            self.lpf_coeff = 0.0;
        }
    }

    fn reset(&mut self) {
        self.hpf_prev_in = 0.0;
        self.hpf_prev_out = 0.0;
        self.lpf_state = 0.0;
    }

    fn process(&mut self, input: f64) -> f64 {
        let mut x = flush_denormal(input);
        if self.hpf_enabled {
            let y = self.hpf_coeff * (self.hpf_prev_out + x - self.hpf_prev_in);
            self.hpf_prev_in = x;
            self.hpf_prev_out = flush_denormal(y);
            x = self.hpf_prev_out;
        }
        if self.lpf_enabled {
            self.lpf_state =
                flush_denormal(self.lpf_coeff * self.lpf_state + (1.0 - self.lpf_coeff) * x);
            x = self.lpf_state;
        }
        x
    }
}

#[derive(Debug, Clone, Copy)]
struct DetectorState {
    peak_env: f64,
    rms_sq_env: f64,
}

impl DetectorState {
    fn new() -> Self {
        Self {
            peak_env: 0.0,
            rms_sq_env: 0.0,
        }
    }

    fn reset(&mut self) {
        self.peak_env = 0.0;
        self.rms_sq_env = 0.0;
    }

    fn process(
        &mut self,
        sample: f64,
        mode: DetectionMode,
        peak_att_coeff: f64,
        peak_rel_coeff: f64,
        rms_coeff: f64,
    ) -> f64 {
        let abs_x = sample.abs();
        let coeff = if abs_x > self.peak_env {
            peak_att_coeff
        } else {
            peak_rel_coeff
        };
        self.peak_env = flush_denormal(coeff * self.peak_env + (1.0 - coeff) * abs_x);

        let sq = abs_x * abs_x;
        if rms_coeff <= 0.0 {
            self.rms_sq_env = flush_denormal(sq);
        } else {
            self.rms_sq_env = flush_denormal(rms_coeff * self.rms_sq_env + (1.0 - rms_coeff) * sq);
        }

        match mode {
            DetectionMode::Peak => linear_to_db(self.peak_env, ENV_FLOOR_DB),
            DetectionMode::Rms => {
                if self.rms_sq_env <= 0.0 {
                    ENV_FLOOR_DB
                } else {
                    (10.0 * log10_f64(self.rms_sq_env)).max(ENV_FLOOR_DB)
                }
            }
            DetectionMode::Hybrid => {
                let peak_db = linear_to_db(self.peak_env, ENV_FLOOR_DB);
                let rms_db = if self.rms_sq_env <= 0.0 {
                    ENV_FLOOR_DB
                } else {
                    (10.0 * log10_f64(self.rms_sq_env)).max(ENV_FLOOR_DB)
                };
                if peak_db > rms_db + 6.0 {
                    0.5 * peak_db + 0.5 * rms_db
                } else {
                    rms_db
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct GainSmoother {
    current_gr_db: f64,
    hold_counter: usize,
    hold_samples: usize,
    attack_coeff: f64,
    release_coeff: f64,
}

impl GainSmoother {
    fn new() -> Self {
        Self {
            current_gr_db: 0.0,
            hold_counter: 0,
            hold_samples: 0,
            attack_coeff: 0.0,
            release_coeff: 0.0,
        }
    }

    fn configure(&mut self, cfg: &DownwardExpanderConfig) {
        self.attack_coeff = one_pole_coeff(cfg.attack_ms, cfg.sample_rate_hz);
        self.release_coeff = one_pole_coeff(cfg.release_ms, cfg.sample_rate_hz);
        let hold_f = cfg.hold_ms * 0.001 * cfg.sample_rate_hz;
        self.hold_samples = if hold_f.is_finite() && hold_f > 0.0 {
            round_to_i64(hold_f) as usize
        } else {
            0
        };
    }

    fn reset(&mut self) {
        self.current_gr_db = 0.0;
        self.hold_counter = 0;
    }

    fn step(&mut self, target_gr_db: f64, floor_db: f64) -> (f64, bool) {
        let clamped_target = clamp_f64(target_gr_db, floor_db, 0.0);
        let hold_active;
        if clamped_target > self.current_gr_db {
            self.hold_counter = self.hold_samples;
            self.current_gr_db =
                self.attack_coeff * self.current_gr_db + (1.0 - self.attack_coeff) * clamped_target;
            hold_active = false;
        } else if self.hold_counter > 0 {
            self.hold_counter -= 1;
            hold_active = true;
        } else {
            self.current_gr_db = self.release_coeff * self.current_gr_db
                + (1.0 - self.release_coeff) * clamped_target;
            hold_active = false;
        }
        self.current_gr_db = clamp_f64(self.current_gr_db, floor_db, 0.0);
        if self.current_gr_db.abs() < 1.0e-9 {
            self.current_gr_db = 0.0;
        }
        (self.current_gr_db, hold_active)
    }
}

#[derive(Debug, Clone)]
pub struct DownwardExpanderDsp {
    config: DownwardExpanderConfig,
    sc_filter_l: SidechainFilter,
    sc_filter_r: SidechainFilter,
    detector_l: DetectorState,
    detector_r: DetectorState,
    smoother_l: GainSmoother,
    smoother_r: GainSmoother,
    peak_att_coeff: f64,
    peak_rel_coeff: f64,
    rms_coeff: f64,
    makeup_linear: f64,
    delay_l: [f32; MAX_LOOKAHEAD_SAMPLES],
    delay_r: [f32; MAX_LOOKAHEAD_SAMPLES],
    delay_pos: usize,
    telemetry: ExpanderTelemetry,
}

impl DownwardExpanderDsp {
    pub fn new(config: DownwardExpanderConfig) -> Result<Self, ExpanderError> {
        config.validate()?;
        let mut dsp = Self {
            config,
            sc_filter_l: SidechainFilter::new(),
            sc_filter_r: SidechainFilter::new(),
            detector_l: DetectorState::new(),
            detector_r: DetectorState::new(),
            smoother_l: GainSmoother::new(),
            smoother_r: GainSmoother::new(),
            peak_att_coeff: 0.0,
            peak_rel_coeff: 0.0,
            rms_coeff: 0.0,
            makeup_linear: 1.0,
            delay_l: [0.0; MAX_LOOKAHEAD_SAMPLES],
            delay_r: [0.0; MAX_LOOKAHEAD_SAMPLES],
            delay_pos: 0,
            telemetry: ExpanderTelemetry::default(),
        };
        dsp.recompute_coefficients();
        Ok(dsp)
    }

    fn recompute_coefficients(&mut self) {
        self.sc_filter_l.configure(
            self.config.sidechain_hpf_hz,
            self.config.sidechain_lpf_hz,
            self.config.sample_rate_hz,
        );
        self.sc_filter_r.configure(
            self.config.sidechain_hpf_hz,
            self.config.sidechain_lpf_hz,
            self.config.sample_rate_hz,
        );
        self.smoother_l.configure(&self.config);
        self.smoother_r.configure(&self.config);
        self.peak_att_coeff = one_pole_coeff(self.config.attack_ms, self.config.sample_rate_hz);
        self.peak_rel_coeff = one_pole_coeff(self.config.release_ms, self.config.sample_rate_hz);
        self.rms_coeff = one_pole_coeff(self.config.rms_window_ms, self.config.sample_rate_hz);
        self.makeup_linear = db_to_linear(self.config.makeup_gain_db);
    }

    pub fn update_config(&mut self, config: DownwardExpanderConfig) -> Result<(), ExpanderError> {
        config.validate()?;
        self.config = config;
        self.recompute_coefficients();
        Ok(())
    }

    pub fn config(&self) -> &DownwardExpanderConfig {
        &self.config
    }

    pub fn telemetry(&self) -> ExpanderTelemetry {
        self.telemetry
    }

    pub fn latency_samples(&self) -> usize {
        self.config.lookahead_samples
    }

    pub fn reset(&mut self) {
        self.sc_filter_l.reset();
        self.sc_filter_r.reset();
        self.detector_l.reset();
        self.detector_r.reset();
        self.smoother_l.reset();
        self.smoother_r.reset();
        self.delay_l.fill(0.0);
        self.delay_r.fill(0.0);
        self.delay_pos = 0;
        self.telemetry = ExpanderTelemetry::default();
    }

    fn push_delay(&mut self, left: f32, right: f32) -> (f32, f32) {
        let la = self.config.lookahead_samples;
        if la == 0 {
            return (left, right);
        }
        let read_idx = (self.delay_pos + MAX_LOOKAHEAD_SAMPLES - la) % MAX_LOOKAHEAD_SAMPLES;
        let out_l = self.delay_l[read_idx];
        let out_r = self.delay_r[read_idx];
        self.delay_l[self.delay_pos] = left;
        self.delay_r[self.delay_pos] = right;
        self.delay_pos = (self.delay_pos + 1) % MAX_LOOKAHEAD_SAMPLES;
        (out_l, out_r)
    }

    pub fn process_sample_mono(&mut self, input: f32, sidechain: Option<f32>) -> f32 {
        let (out_l, _) = self.process_sample_stereo(input, input, sidechain, sidechain);
        out_l
    }

    pub fn process_sample_stereo(
        &mut self,
        left: f32,
        right: f32,
        sc_left: Option<f32>,
        sc_right: Option<f32>,
    ) -> (f32, f32) {
        let in_l = sanitize_sample(left);
        let in_r = sanitize_sample(right);
        let sc_in_l = sanitize_sample(sc_left.unwrap_or(left));
        let sc_in_r = sanitize_sample(sc_right.unwrap_or(right));

        let (del_l_f32, del_r_f32) = self.push_delay(in_l as f32, in_r as f32);
        let del_l = sanitize_sample(del_l_f32);
        let del_r = sanitize_sample(del_r_f32);

        self.telemetry.samples_processed = self.telemetry.samples_processed.saturating_add(1);
        let in_peak = in_l.abs().max(in_r.abs());
        self.telemetry.input_peak_db = linear_to_db(in_peak, ENV_FLOOR_DB);

        if self.config.bypass {
            self.telemetry.target_gr_db = 0.0;
            self.telemetry.smoothed_gr_db = 0.0;
            self.telemetry.hold_active = false;
            self.telemetry.floor_engaged = false;
            self.telemetry.knee_active = false;
            self.telemetry.output_peak_db =
                linear_to_db(del_l.abs().max(del_r.abs()), ENV_FLOOR_DB);
            return (del_l as f32, del_r as f32);
        }

        let filt_l = self.sc_filter_l.process(sc_in_l);
        let filt_r = self.sc_filter_r.process(sc_in_r);

        let level_db_l = self.detector_l.process(
            filt_l,
            self.config.detection_mode,
            self.peak_att_coeff,
            self.peak_rel_coeff,
            self.rms_coeff,
        );
        let level_db_r = self.detector_r.process(
            filt_r,
            self.config.detection_mode,
            self.peak_att_coeff,
            self.peak_rel_coeff,
            self.rms_coeff,
        );

        let max_db = level_db_l.max(level_db_r);
        let link = self.config.stereo_link;
        let eff_db_l = level_db_l * (1.0 - link) + max_db * link;
        let eff_db_r = level_db_r * (1.0 - link) + max_db * link;

        let eval_l = evaluate_transfer(eff_db_l, &self.config);
        let eval_r = evaluate_transfer(eff_db_r, &self.config);

        let (gr_l, hold_l) = self
            .smoother_l
            .step(eval_l.gain_reduction_db, self.config.floor_db);
        let (gr_r, hold_r) = self
            .smoother_r
            .step(eval_r.gain_reduction_db, self.config.floor_db);

        let gain_l = db_to_linear(gr_l) * self.makeup_linear;
        let gain_r = db_to_linear(gr_r) * self.makeup_linear;

        let wet_l = del_l * gain_l;
        let wet_r = del_r * gain_r;
        let mix = self.config.mix;
        let out_l = flush_denormal(del_l * (1.0 - mix) + wet_l * mix);
        let out_r = flush_denormal(del_r * (1.0 - mix) + wet_r * mix);

        let active_target = eval_l.gain_reduction_db.min(eval_r.gain_reduction_db);
        let active_gr = gr_l.min(gr_r);
        self.telemetry.sidechain_level_db = max_db;
        self.telemetry.target_gr_db = active_target;
        self.telemetry.smoothed_gr_db = active_gr;
        if active_gr < self.telemetry.max_gr_db {
            self.telemetry.max_gr_db = active_gr;
        }
        self.telemetry.hold_active = hold_l || hold_r;
        self.telemetry.floor_engaged = eval_l.floor_engaged || eval_r.floor_engaged;
        self.telemetry.knee_active = eval_l.knee_active || eval_r.knee_active;
        self.telemetry.output_peak_db = linear_to_db(out_l.abs().max(out_r.abs()), ENV_FLOOR_DB);

        (out_l as f32, out_r as f32)
    }

    pub fn process_block_stereo(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
        sc_left: Option<&[f32]>,
        sc_right: Option<&[f32]>,
    ) -> Result<(), ExpanderError> {
        let len = left.len();
        if right.len() != len {
            return Err(ExpanderError::InvalidBlockLength);
        }
        if let Some(sl) = sc_left
            && sl.len() != len
        {
            return Err(ExpanderError::InvalidBlockLength);
        }
        if let Some(sr) = sc_right
            && sr.len() != len
        {
            return Err(ExpanderError::InvalidBlockLength);
        }
        let mut idx = 0;
        while idx < len {
            let sl = sc_left.map(|buf| buf[idx]);
            let sr = sc_right.map(|buf| buf[idx]);
            let (out_l, out_r) = self.process_sample_stereo(left[idx], right[idx], sl, sr);
            left[idx] = out_l;
            right[idx] = out_r;
            idx += 1;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
