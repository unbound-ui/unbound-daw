#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::fmt;

const MAX_BANDS: usize = 4;
const MIN_SAMPLE_RATE_HZ: f64 = 8000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 768000.0;
const MIN_CROSSOVER_HZ: f64 = 10.0;
const MAX_NYQUIST_RATIO: f64 = 0.45;
const MIN_CROSSOVER_SPACING_RATIO: f64 = 1.05;
const MIN_THRESHOLD_DB: f64 = -96.0;
const MAX_THRESHOLD_DB: f64 = 12.0;
const MIN_RATIO: f64 = 1.0;
const MAX_COMP_RATIO: f64 = 100.0;
const MAX_EXP_RATIO: f64 = 16.0;
const MIN_KNEE_DB: f64 = 0.0;
const MAX_KNEE_DB: f64 = 24.0;
const MIN_ATTACK_MS: f64 = 0.05;
const MAX_ATTACK_MS: f64 = 1000.0;
const MIN_RELEASE_MS: f64 = 1.0;
const MAX_RELEASE_MS: f64 = 10000.0;
const MIN_RMS_WINDOW_MS: f64 = 0.5;
const MAX_RMS_WINDOW_MS: f64 = 500.0;
const MIN_MAKEUP_DB: f64 = -24.0;
const MAX_MAKEUP_DB: f64 = 24.0;
const MIN_MAX_EXPANSION_DB: f64 = 0.0;
const MAX_MAX_EXPANSION_DB: f64 = 36.0;
const MIN_OUTPUT_GAIN_DB: f64 = -24.0;
const MAX_OUTPUT_GAIN_DB: f64 = 24.0;
const DENORMAL_THRESHOLD: f64 = 1.0e-24;
const MIN_LEVEL_LINEAR: f64 = 1.0e-6;
const LEVEL_FLOOR_DB: f64 = -120.0;

const PI: f64 = 3.14159265358979323846264338327950288;
const TWO_PI: f64 = 6.28318530717958647692528676655900577;
const HALF_PI: f64 = 1.57079632679489661923132169163975144;
const QUARTER_PI: f64 = 0.78539816339744830961566084581987572;
const SQRT_2: f64 = 1.41421356237309504880168872420969808;
const INV_SQRT_2: f64 = 0.70710678118654752440084436210484904;
const LN_2: f64 = 0.69314718055994530941723212145817657;
const INV_LN_2: f64 = 1.44269504088896340735992468100189214;
const LN_10: f64 = 2.30258509299404568401799145468436421;
const INV_LN_10: f64 = 0.43429448190325182765112891891660508;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MultibandLr4Error {
    InvalidSampleRate,
    InvalidCrossoverFrequency,
    UnorderedCrossoverFrequencies,
    InvalidBandIndex,
    InvalidThresholdDb,
    InvalidRatio,
    InvalidKneeWidthDb,
    InvalidAttackMs,
    InvalidReleaseMs,
    InvalidRmsWindowMs,
    InvalidMakeupGainDb,
    InvalidMaxExpansionDb,
    InvalidStereoLink,
    InvalidDryWetMix,
    InvalidOutputGainDb,
    BufferLengthMismatch,
}

impl MultibandLr4Error {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率参数无效，必须为有限正数且位于允许范围内",
            Self::InvalidCrossoverFrequency => {
                "分频点频率无效，必须为有限正数且严格低于奈奎斯特安全上限"
            }
            Self::UnorderedCrossoverFrequencies => "多段分频点频率必须严格递增并保持最小间隔比例",
            Self::InvalidBandIndex => "频段索引越界，超出当前分频拓扑的激活频段数量",
            Self::InvalidThresholdDb => "动态阈值参数无效，必须为有限数且位于允许分贝范围内",
            Self::InvalidRatio => "压缩或扩展比率无效，必须为有限数且位于对应模式允许范围内",
            Self::InvalidKneeWidthDb => "软拐点宽度参数无效，必须为非负有限数且位于允许范围内",
            Self::InvalidAttackMs => "启动时间参数无效，必须为正有限数且位于允许毫秒范围内",
            Self::InvalidReleaseMs => "释放时间参数无效，必须为正有限数且位于允许毫秒范围内",
            Self::InvalidRmsWindowMs => "均方根检波窗口参数无效，必须为正有限数且位于允许范围内",
            Self::InvalidMakeupGainDb => "补偿增益参数无效，必须为有限数且位于允许分贝范围内",
            Self::InvalidMaxExpansionDb => {
                "最大向上扩展上限参数无效，必须为非负有限数且位于允许范围内"
            }
            Self::InvalidStereoLink => "立体声链接系数无效，必须位于零到一之间",
            Self::InvalidDryWetMix => "全局干湿混合比例无效，必须位于零到一之间",
            Self::InvalidOutputGainDb => "全局输出增益参数无效，必须为有限数且位于允许分贝范围内",
            Self::BufferLengthMismatch => "输入输出声道缓冲区长度不一致或交错缓冲区长度不是偶数",
        }
    }
}

impl fmt::Display for MultibandLr4Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl Error for MultibandLr4Error {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BandTopology {
    ThreeBand,
    FourBand,
}

impl BandTopology {
    pub fn band_count(self) -> usize {
        match self {
            Self::ThreeBand => 3,
            Self::FourBand => 4,
        }
    }

    pub fn crossover_count(self) -> usize {
        match self {
            Self::ThreeBand => 2,
            Self::FourBand => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BandDynamicsMode {
    DownwardCompression,
    UpwardExpansion,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectorMode {
    Peak,
    Rms,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BandDynamicsConfig {
    pub mode: BandDynamicsMode,
    pub detector: DetectorMode,
    pub threshold_db: f64,
    pub ratio: f64,
    pub knee_width_db: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub rms_window_ms: f64,
    pub makeup_gain_db: f64,
    pub max_expansion_db: f64,
    pub stereo_link: f64,
    pub solo: bool,
    pub mute: bool,
    pub bypass: bool,
}

impl Default for BandDynamicsConfig {
    fn default() -> Self {
        Self {
            mode: BandDynamicsMode::DownwardCompression,
            detector: DetectorMode::Rms,
            threshold_db: -18.0,
            ratio: 2.5,
            knee_width_db: 6.0,
            attack_ms: 10.0,
            release_ms: 120.0,
            rms_window_ms: 15.0,
            makeup_gain_db: 0.0,
            max_expansion_db: 12.0,
            stereo_link: 1.0,
            solo: false,
            mute: false,
            bypass: false,
        }
    }
}

impl BandDynamicsConfig {
    pub fn validate(&self) -> Result<(), MultibandLr4Error> {
        if !self.threshold_db.is_finite()
            || self.threshold_db < MIN_THRESHOLD_DB
            || self.threshold_db > MAX_THRESHOLD_DB
        {
            return Err(MultibandLr4Error::InvalidThresholdDb);
        }
        let max_ratio = match self.mode {
            BandDynamicsMode::DownwardCompression => MAX_COMP_RATIO,
            BandDynamicsMode::UpwardExpansion => MAX_EXP_RATIO,
        };
        if !self.ratio.is_finite() || self.ratio < MIN_RATIO || self.ratio > max_ratio {
            return Err(MultibandLr4Error::InvalidRatio);
        }
        if !self.knee_width_db.is_finite()
            || self.knee_width_db < MIN_KNEE_DB
            || self.knee_width_db > MAX_KNEE_DB
        {
            return Err(MultibandLr4Error::InvalidKneeWidthDb);
        }
        if !self.attack_ms.is_finite()
            || self.attack_ms < MIN_ATTACK_MS
            || self.attack_ms > MAX_ATTACK_MS
        {
            return Err(MultibandLr4Error::InvalidAttackMs);
        }
        if !self.release_ms.is_finite()
            || self.release_ms < MIN_RELEASE_MS
            || self.release_ms > MAX_RELEASE_MS
        {
            return Err(MultibandLr4Error::InvalidReleaseMs);
        }
        if !self.rms_window_ms.is_finite()
            || self.rms_window_ms < MIN_RMS_WINDOW_MS
            || self.rms_window_ms > MAX_RMS_WINDOW_MS
        {
            return Err(MultibandLr4Error::InvalidRmsWindowMs);
        }
        if !self.makeup_gain_db.is_finite()
            || self.makeup_gain_db < MIN_MAKEUP_DB
            || self.makeup_gain_db > MAX_MAKEUP_DB
        {
            return Err(MultibandLr4Error::InvalidMakeupGainDb);
        }
        if !self.max_expansion_db.is_finite()
            || self.max_expansion_db < MIN_MAX_EXPANSION_DB
            || self.max_expansion_db > MAX_MAX_EXPANSION_DB
        {
            return Err(MultibandLr4Error::InvalidMaxExpansionDb);
        }
        if !self.stereo_link.is_finite() || self.stereo_link < 0.0 || self.stereo_link > 1.0 {
            return Err(MultibandLr4Error::InvalidStereoLink);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MultibandLr4Config {
    pub sample_rate_hz: f64,
    pub topology: BandTopology,
    pub crossover_hz: [f64; 3],
    pub bands: [BandDynamicsConfig; MAX_BANDS],
    pub dry_wet_mix: f64,
    pub phase_aligned_parallel: bool,
    pub output_gain_db: f64,
    pub global_bypass: bool,
}

impl MultibandLr4Config {
    pub fn three_band_default(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            topology: BandTopology::ThreeBand,
            crossover_hz: [250.0, 2500.0, 8000.0],
            bands: [BandDynamicsConfig::default(); MAX_BANDS],
            dry_wet_mix: 1.0,
            phase_aligned_parallel: true,
            output_gain_db: 0.0,
            global_bypass: false,
        }
    }

    pub fn four_band_default(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            topology: BandTopology::FourBand,
            crossover_hz: [150.0, 800.0, 4000.0],
            bands: [BandDynamicsConfig::default(); MAX_BANDS],
            dry_wet_mix: 1.0,
            phase_aligned_parallel: true,
            output_gain_db: 0.0,
            global_bypass: false,
        }
    }

    pub fn validate(&self) -> Result<(), MultibandLr4Error> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(MultibandLr4Error::InvalidSampleRate);
        }
        let max_freq = self.sample_rate_hz * MAX_NYQUIST_RATIO;
        let xover_count = self.topology.crossover_count();
        for idx in 0..xover_count {
            let freq = self.crossover_hz[idx];
            if !freq.is_finite() || freq < MIN_CROSSOVER_HZ || freq > max_freq {
                return Err(MultibandLr4Error::InvalidCrossoverFrequency);
            }
            if idx > 0 {
                let prev = self.crossover_hz[idx - 1];
                if freq < prev * MIN_CROSSOVER_SPACING_RATIO {
                    return Err(MultibandLr4Error::UnorderedCrossoverFrequencies);
                }
            }
        }
        let band_count = self.topology.band_count();
        for idx in 0..band_count {
            self.bands[idx].validate()?;
        }
        if !self.dry_wet_mix.is_finite() || self.dry_wet_mix < 0.0 || self.dry_wet_mix > 1.0 {
            return Err(MultibandLr4Error::InvalidDryWetMix);
        }
        if !self.output_gain_db.is_finite()
            || self.output_gain_db < MIN_OUTPUT_GAIN_DB
            || self.output_gain_db > MAX_OUTPUT_GAIN_DB
        {
            return Err(MultibandLr4Error::InvalidOutputGainDb);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BandTelemetry {
    pub input_level_db: f64,
    pub output_level_db: f64,
    pub gain_reduction_db: f64,
    pub gain_change_db: f64,
    pub is_active: bool,
}

impl Default for BandTelemetry {
    fn default() -> Self {
        Self {
            input_level_db: LEVEL_FLOOR_DB,
            output_level_db: LEVEL_FLOOR_DB,
            gain_reduction_db: 0.0,
            gain_change_db: 0.0,
            is_active: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProcessorTelemetry {
    pub band_count: usize,
    pub bands: [BandTelemetry; MAX_BANDS],
    pub input_peak_db: f64,
    pub output_peak_db: f64,
    pub sanitized_samples: u64,
    pub processed_frames: u64,
}

impl Default for ProcessorTelemetry {
    fn default() -> Self {
        Self {
            band_count: 3,
            bands: [BandTelemetry::default(); MAX_BANDS],
            input_peak_db: LEVEL_FLOOR_DB,
            output_peak_db: LEVEL_FLOOR_DB,
            sanitized_samples: 0,
            processed_frames: 0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl BiquadCoeffs {
    fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    fn butterworth_lp2(freq_hz: f64, sample_rate_hz: f64) -> Self {
        let omega = TWO_PI * freq_hz / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w * INV_SQRT_2;
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let one_minus_cos = 1.0 - cos_w;
        Self {
            b0: 0.5 * one_minus_cos * inv_a0,
            b1: one_minus_cos * inv_a0,
            b2: 0.5 * one_minus_cos * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    fn butterworth_hp2(freq_hz: f64, sample_rate_hz: f64) -> Self {
        let omega = TWO_PI * freq_hz / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w * INV_SQRT_2;
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let one_plus_cos = 1.0 + cos_w;
        Self {
            b0: 0.5 * one_plus_cos * inv_a0,
            b1: -one_plus_cos * inv_a0,
            b2: 0.5 * one_plus_cos * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    fn lr4_allpass2(freq_hz: f64, sample_rate_hz: f64) -> Self {
        let omega = TWO_PI * freq_hz / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w * INV_SQRT_2;
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let a1 = (-2.0 * cos_w) * inv_a0;
        let a2 = (1.0 - alpha) * inv_a0;
        Self {
            b0: a2,
            b1: a1,
            b2: 1.0,
            a1,
            a2,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, input: f64, coeffs: &BiquadCoeffs) -> f64 {
        let out = flush_denormal(coeffs.b0 * input + self.z1);
        self.z1 = flush_denormal(coeffs.b1 * input - coeffs.a1 * out + self.z2);
        self.z2 = flush_denormal(coeffs.b2 * input - coeffs.a2 * out);
        out
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct Lr4CascadeState {
    stage1: BiquadState,
    stage2: BiquadState,
}

impl Lr4CascadeState {
    fn reset(&mut self) {
        self.stage1.reset();
        self.stage2.reset();
    }

    fn process(&mut self, input: f64, coeffs: &BiquadCoeffs) -> f64 {
        let mid = self.stage1.process(input, coeffs);
        self.stage2.process(mid, coeffs)
    }
}

#[derive(Debug, Clone, Copy)]
struct CrossoverStageCoeffs {
    lp: BiquadCoeffs,
    hp: BiquadCoeffs,
    ap: BiquadCoeffs,
}

impl CrossoverStageCoeffs {
    fn build(freq_hz: f64, sample_rate_hz: f64) -> Self {
        Self {
            lp: BiquadCoeffs::butterworth_lp2(freq_hz, sample_rate_hz),
            hp: BiquadCoeffs::butterworth_hp2(freq_hz, sample_rate_hz),
            ap: BiquadCoeffs::lr4_allpass2(freq_hz, sample_rate_hz),
        }
    }

    fn identity() -> Self {
        Self {
            lp: BiquadCoeffs::identity(),
            hp: BiquadCoeffs::identity(),
            ap: BiquadCoeffs::identity(),
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct MonoCrossoverState {
    lp_stage0: Lr4CascadeState,
    hp_stage0: Lr4CascadeState,
    lp_stage1: Lr4CascadeState,
    hp_stage1: Lr4CascadeState,
    lp_stage2: Lr4CascadeState,
    hp_stage2: Lr4CascadeState,
    ap_band0: BiquadState,
    ap_band1: BiquadState,
    ap_band2: BiquadState,
    ap_band3: BiquadState,
    ap_dry0: BiquadState,
    ap_dry1: BiquadState,
    ap_dry2: BiquadState,
}

impl MonoCrossoverState {
    fn reset(&mut self) {
        self.lp_stage0.reset();
        self.hp_stage0.reset();
        self.lp_stage1.reset();
        self.hp_stage1.reset();
        self.lp_stage2.reset();
        self.hp_stage2.reset();
        self.ap_band0.reset();
        self.ap_band1.reset();
        self.ap_band2.reset();
        self.ap_band3.reset();
        self.ap_dry0.reset();
        self.ap_dry1.reset();
        self.ap_dry2.reset();
    }

    fn split_three_band(
        &mut self,
        input: f64,
        stages: &[CrossoverStageCoeffs; 3],
    ) -> [f64; MAX_BANDS] {
        let low_raw = self.lp_stage0.process(input, &stages[0].lp);
        let mid_high = self.hp_stage0.process(input, &stages[0].hp);
        let mid = self.lp_stage1.process(mid_high, &stages[1].lp);
        let high = self.hp_stage1.process(mid_high, &stages[1].hp);
        let low = self.ap_band0.process(low_raw, &stages[1].ap);
        [low, mid, high, 0.0]
    }

    fn split_four_band(
        &mut self,
        input: f64,
        stages: &[CrossoverStageCoeffs; 3],
    ) -> [f64; MAX_BANDS] {
        let lower_half = self.lp_stage1.process(input, &stages[1].lp);
        let upper_half = self.hp_stage1.process(input, &stages[1].hp);
        let band0_raw = self.lp_stage0.process(lower_half, &stages[0].lp);
        let band1_raw = self.hp_stage0.process(lower_half, &stages[0].hp);
        let band2_raw = self.lp_stage2.process(upper_half, &stages[2].lp);
        let band3_raw = self.hp_stage2.process(upper_half, &stages[2].hp);
        let band0 = self.ap_band0.process(band0_raw, &stages[2].ap);
        let band1 = self.ap_band1.process(band1_raw, &stages[2].ap);
        let band2 = self.ap_band2.process(band2_raw, &stages[0].ap);
        let band3 = self.ap_band3.process(band3_raw, &stages[0].ap);
        [band0, band1, band2, band3]
    }

    fn align_dry(
        &mut self,
        input: f64,
        topology: BandTopology,
        stages: &[CrossoverStageCoeffs; 3],
    ) -> f64 {
        match topology {
            BandTopology::ThreeBand => {
                let s0 = self.ap_dry0.process(input, &stages[0].ap);
                self.ap_dry1.process(s0, &stages[1].ap)
            }
            BandTopology::FourBand => {
                let s0 = self.ap_dry0.process(input, &stages[0].ap);
                let s1 = self.ap_dry1.process(s0, &stages[1].ap);
                self.ap_dry2.process(s1, &stages[2].ap)
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct BandDynamicsCoeffs {
    attack_coeff: f64,
    release_coeff: f64,
    rms_coeff: f64,
    makeup_linear: f64,
}

impl BandDynamicsCoeffs {
    fn from_config(config: &BandDynamicsConfig, sample_rate_hz: f64) -> Self {
        Self {
            attack_coeff: time_constant_coeff(config.attack_ms, sample_rate_hz),
            release_coeff: time_constant_coeff(config.release_ms, sample_rate_hz),
            rms_coeff: time_constant_coeff(config.rms_window_ms, sample_rate_hz),
            makeup_linear: db_to_linear(config.makeup_gain_db),
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct BandDynamicsState {
    rms_sq_l: f64,
    rms_sq_r: f64,
    env_gain_db_l: f64,
    env_gain_db_r: f64,
    in_peak_lin: f64,
    out_peak_lin: f64,
    last_gain_change_db: f64,
}

impl BandDynamicsState {
    fn reset(&mut self) {
        self.rms_sq_l = 0.0;
        self.rms_sq_r = 0.0;
        self.env_gain_db_l = 0.0;
        self.env_gain_db_r = 0.0;
        self.in_peak_lin = 0.0;
        self.out_peak_lin = 0.0;
        self.last_gain_change_db = 0.0;
    }

    fn reset_meters(&mut self) {
        self.in_peak_lin = 0.0;
        self.out_peak_lin = 0.0;
    }

    fn process_stereo(
        &mut self,
        in_l: f64,
        in_r: f64,
        config: &BandDynamicsConfig,
        coeffs: &BandDynamicsCoeffs,
    ) -> (f64, f64) {
        let abs_l = in_l.abs();
        let abs_r = in_r.abs();
        let frame_in_peak = if abs_l > abs_r { abs_l } else { abs_r };
        if frame_in_peak > self.in_peak_lin {
            self.in_peak_lin = frame_in_peak;
        }

        if config.bypass {
            self.last_gain_change_db = 0.0;
            if frame_in_peak > self.out_peak_lin {
                self.out_peak_lin = frame_in_peak;
            }
            return (in_l, in_r);
        }

        let (det_l, det_r) = match config.detector {
            DetectorMode::Peak => (abs_l, abs_r),
            DetectorMode::Rms => {
                let one_minus = 1.0 - coeffs.rms_coeff;
                self.rms_sq_l =
                    flush_denormal(coeffs.rms_coeff * self.rms_sq_l + one_minus * in_l * in_l);
                self.rms_sq_r =
                    flush_denormal(coeffs.rms_coeff * self.rms_sq_r + one_minus * in_r * in_r);
                (sqrt_f64(self.rms_sq_l), sqrt_f64(self.rms_sq_r))
            }
        };

        let linked = if det_l > det_r { det_l } else { det_r };
        let link = config.stereo_link;
        let inv_link = 1.0 - link;
        let eff_det_l = det_l * inv_link + linked * link;
        let eff_det_r = det_r * inv_link + linked * link;

        let target_db_l = compute_target_gain_change_db(linear_to_db(eff_det_l), config);
        let target_db_r = compute_target_gain_change_db(linear_to_db(eff_det_r), config);

        self.env_gain_db_l = smooth_gain_envelope(
            self.env_gain_db_l,
            target_db_l,
            coeffs.attack_coeff,
            coeffs.release_coeff,
        );
        self.env_gain_db_r = smooth_gain_envelope(
            self.env_gain_db_r,
            target_db_r,
            coeffs.attack_coeff,
            coeffs.release_coeff,
        );

        let gain_l = db_to_linear(self.env_gain_db_l) * coeffs.makeup_linear;
        let gain_r = db_to_linear(self.env_gain_db_r) * coeffs.makeup_linear;

        let out_l = flush_denormal(in_l * gain_l);
        let out_r = flush_denormal(in_r * gain_r);

        let out_peak = if out_l.abs() > out_r.abs() {
            out_l.abs()
        } else {
            out_r.abs()
        };
        if out_peak > self.out_peak_lin {
            self.out_peak_lin = out_peak;
        }

        self.last_gain_change_db = if self.env_gain_db_l.abs() >= self.env_gain_db_r.abs() {
            self.env_gain_db_l
        } else {
            self.env_gain_db_r
        };

        (out_l, out_r)
    }
}

pub struct MultibandLr4CrossoverCompressor {
    config: MultibandLr4Config,
    stages: [CrossoverStageCoeffs; 3],
    xover_l: MonoCrossoverState,
    xover_r: MonoCrossoverState,
    band_coeffs: [BandDynamicsCoeffs; MAX_BANDS],
    band_states: [BandDynamicsState; MAX_BANDS],
    output_gain_linear: f64,
    input_peak_lin: f64,
    output_peak_lin: f64,
    sanitized_samples: u64,
    processed_frames: u64,
}

impl MultibandLr4CrossoverCompressor {
    pub fn new(config: MultibandLr4Config) -> Result<Self, MultibandLr4Error> {
        config.validate()?;
        let stages = build_stage_coeffs(&config);
        let band_coeffs = build_band_coeffs(&config);
        let output_gain_linear = db_to_linear(config.output_gain_db);
        Ok(Self {
            config,
            stages,
            xover_l: MonoCrossoverState::default(),
            xover_r: MonoCrossoverState::default(),
            band_coeffs,
            band_states: [BandDynamicsState::default(); MAX_BANDS],
            output_gain_linear,
            input_peak_lin: 0.0,
            output_peak_lin: 0.0,
            sanitized_samples: 0,
            processed_frames: 0,
        })
    }

    pub fn config(&self) -> &MultibandLr4Config {
        &self.config
    }

    pub fn update_config(&mut self, config: MultibandLr4Config) -> Result<(), MultibandLr4Error> {
        config.validate()?;
        let topology_changed = self.config.topology != config.topology
            || self.config.sample_rate_hz != config.sample_rate_hz;
        self.config = config;
        self.stages = build_stage_coeffs(&self.config);
        self.band_coeffs = build_band_coeffs(&self.config);
        self.output_gain_linear = db_to_linear(self.config.output_gain_db);
        if topology_changed {
            self.reset();
        }
        Ok(())
    }

    pub fn update_band_config(
        &mut self,
        band_index: usize,
        config: BandDynamicsConfig,
    ) -> Result<(), MultibandLr4Error> {
        if band_index >= self.config.topology.band_count() {
            return Err(MultibandLr4Error::InvalidBandIndex);
        }
        config.validate()?;
        self.config.bands[band_index] = config;
        self.band_coeffs[band_index] =
            BandDynamicsCoeffs::from_config(&config, self.config.sample_rate_hz);
        Ok(())
    }

    pub fn set_dry_wet_mix(&mut self, mix: f64) -> Result<(), MultibandLr4Error> {
        if !mix.is_finite() || mix < 0.0 || mix > 1.0 {
            return Err(MultibandLr4Error::InvalidDryWetMix);
        }
        self.config.dry_wet_mix = mix;
        Ok(())
    }

    pub fn set_output_gain_db(&mut self, gain_db: f64) -> Result<(), MultibandLr4Error> {
        if !gain_db.is_finite() || gain_db < MIN_OUTPUT_GAIN_DB || gain_db > MAX_OUTPUT_GAIN_DB {
            return Err(MultibandLr4Error::InvalidOutputGainDb);
        }
        self.config.output_gain_db = gain_db;
        self.output_gain_linear = db_to_linear(gain_db);
        Ok(())
    }

    pub fn set_bypass(&mut self, bypass: bool) {
        self.config.global_bypass = bypass;
    }

    pub fn reset(&mut self) {
        self.xover_l.reset();
        self.xover_r.reset();
        for idx in 0..MAX_BANDS {
            self.band_states[idx].reset();
        }
        self.input_peak_lin = 0.0;
        self.output_peak_lin = 0.0;
        self.sanitized_samples = 0;
        self.processed_frames = 0;
    }

    pub fn reset_telemetry(&mut self) {
        self.input_peak_lin = 0.0;
        self.output_peak_lin = 0.0;
        for idx in 0..MAX_BANDS {
            self.band_states[idx].reset_meters();
        }
    }

    pub fn split_frame(&mut self, left: f64, right: f64) -> ([f64; MAX_BANDS], [f64; MAX_BANDS]) {
        let in_l = self.sanitize_input(left);
        let in_r = self.sanitize_input(right);
        match self.config.topology {
            BandTopology::ThreeBand => (
                self.xover_l.split_three_band(in_l, &self.stages),
                self.xover_r.split_three_band(in_r, &self.stages),
            ),
            BandTopology::FourBand => (
                self.xover_l.split_four_band(in_l, &self.stages),
                self.xover_r.split_four_band(in_r, &self.stages),
            ),
        }
    }

    pub fn process_frame(&mut self, left: f64, right: f64) -> (f64, f64) {
        let in_l = self.sanitize_input(left);
        let in_r = self.sanitize_input(right);

        let in_peak = if in_l.abs() > in_r.abs() {
            in_l.abs()
        } else {
            in_r.abs()
        };
        if in_peak > self.input_peak_lin {
            self.input_peak_lin = in_peak;
        }
        self.processed_frames = self.processed_frames.saturating_add(1);

        if self.config.global_bypass {
            if in_peak > self.output_peak_lin {
                self.output_peak_lin = in_peak;
            }
            return (in_l, in_r);
        }

        let (bands_l, bands_r) = match self.config.topology {
            BandTopology::ThreeBand => (
                self.xover_l.split_three_band(in_l, &self.stages),
                self.xover_r.split_three_band(in_r, &self.stages),
            ),
            BandTopology::FourBand => (
                self.xover_l.split_four_band(in_l, &self.stages),
                self.xover_r.split_four_band(in_r, &self.stages),
            ),
        };

        let aligned_dry_l = self
            .xover_l
            .align_dry(in_l, self.config.topology, &self.stages);
        let aligned_dry_r = self
            .xover_r
            .align_dry(in_r, self.config.topology, &self.stages);

        let band_count = self.config.topology.band_count();
        let mut any_solo = false;
        for idx in 0..band_count {
            if self.config.bands[idx].solo {
                any_solo = true;
                break;
            }
        }

        let mut wet_l = 0.0;
        let mut wet_r = 0.0;
        for idx in 0..band_count {
            let band_cfg = &self.config.bands[idx];
            let (out_b_l, out_b_r) = self.band_states[idx].process_stereo(
                bands_l[idx],
                bands_r[idx],
                band_cfg,
                &self.band_coeffs[idx],
            );
            let audible = if any_solo {
                band_cfg.solo && !band_cfg.mute
            } else {
                !band_cfg.mute
            };
            if audible {
                wet_l += out_b_l;
                wet_r += out_b_r;
            }
        }

        let mix = self.config.dry_wet_mix;
        let (mixed_l, mixed_r) = if mix <= 0.0 {
            (in_l, in_r)
        } else if mix >= 1.0 {
            (wet_l, wet_r)
        } else {
            let dry_l = if self.config.phase_aligned_parallel {
                aligned_dry_l
            } else {
                in_l
            };
            let dry_r = if self.config.phase_aligned_parallel {
                aligned_dry_r
            } else {
                in_r
            };
            let dry_weight = 1.0 - mix;
            (
                dry_l * dry_weight + wet_l * mix,
                dry_r * dry_weight + wet_r * mix,
            )
        };

        let out_l = self.sanitize_output(mixed_l * self.output_gain_linear);
        let out_r = self.sanitize_output(mixed_r * self.output_gain_linear);

        let out_peak = if out_l.abs() > out_r.abs() {
            out_l.abs()
        } else {
            out_r.abs()
        };
        if out_peak > self.output_peak_lin {
            self.output_peak_lin = out_peak;
        }

        (out_l, out_r)
    }

    pub fn process_stereo_block(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), MultibandLr4Error> {
        if left.len() != right.len() {
            return Err(MultibandLr4Error::BufferLengthMismatch);
        }
        for idx in 0..left.len() {
            let (out_l, out_r) = self.process_frame(left[idx], right[idx]);
            left[idx] = out_l;
            right[idx] = out_r;
        }
        Ok(())
    }

    pub fn process_stereo_block_f32(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), MultibandLr4Error> {
        if left.len() != right.len() {
            return Err(MultibandLr4Error::BufferLengthMismatch);
        }
        for idx in 0..left.len() {
            let (out_l, out_r) = self.process_frame(left[idx] as f64, right[idx] as f64);
            left[idx] = out_l as f32;
            right[idx] = out_r as f32;
        }
        Ok(())
    }

    pub fn process_interleaved_f32(&mut self, buffer: &mut [f32]) -> Result<(), MultibandLr4Error> {
        if buffer.len() % 2 != 0 {
            return Err(MultibandLr4Error::BufferLengthMismatch);
        }
        let mut idx = 0;
        while idx < buffer.len() {
            let (out_l, out_r) = self.process_frame(buffer[idx] as f64, buffer[idx + 1] as f64);
            buffer[idx] = out_l as f32;
            buffer[idx + 1] = out_r as f32;
            idx += 2;
        }
        Ok(())
    }

    pub fn telemetry(&self) -> ProcessorTelemetry {
        let band_count = self.config.topology.band_count();
        let mut bands = [BandTelemetry::default(); MAX_BANDS];
        for idx in 0..band_count {
            let st = &self.band_states[idx];
            let gr = if st.last_gain_change_db < 0.0 {
                -st.last_gain_change_db
            } else {
                0.0
            };
            bands[idx] = BandTelemetry {
                input_level_db: linear_to_db(st.in_peak_lin),
                output_level_db: linear_to_db(st.out_peak_lin),
                gain_reduction_db: gr,
                gain_change_db: st.last_gain_change_db,
                is_active: true,
            };
        }
        ProcessorTelemetry {
            band_count,
            bands,
            input_peak_db: linear_to_db(self.input_peak_lin),
            output_peak_db: linear_to_db(self.output_peak_lin),
            sanitized_samples: self.sanitized_samples,
            processed_frames: self.processed_frames,
        }
    }

    fn sanitize_input(&mut self, value: f64) -> f64 {
        if !value.is_finite() {
            self.sanitized_samples = self.sanitized_samples.saturating_add(1);
            return 0.0;
        }
        if value != 0.0 && value.abs() < DENORMAL_THRESHOLD {
            self.sanitized_samples = self.sanitized_samples.saturating_add(1);
            return 0.0;
        }
        value
    }

    fn sanitize_output(&mut self, value: f64) -> f64 {
        if !value.is_finite() {
            self.sanitized_samples = self.sanitized_samples.saturating_add(1);
            return 0.0;
        }
        if value != 0.0 && value.abs() < DENORMAL_THRESHOLD {
            return 0.0;
        }
        value
    }
}

fn build_stage_coeffs(config: &MultibandLr4Config) -> [CrossoverStageCoeffs; 3] {
    let sr = config.sample_rate_hz;
    match config.topology {
        BandTopology::ThreeBand => [
            CrossoverStageCoeffs::build(config.crossover_hz[0], sr),
            CrossoverStageCoeffs::build(config.crossover_hz[1], sr),
            CrossoverStageCoeffs::identity(),
        ],
        BandTopology::FourBand => [
            CrossoverStageCoeffs::build(config.crossover_hz[0], sr),
            CrossoverStageCoeffs::build(config.crossover_hz[1], sr),
            CrossoverStageCoeffs::build(config.crossover_hz[2], sr),
        ],
    }
}

fn build_band_coeffs(config: &MultibandLr4Config) -> [BandDynamicsCoeffs; MAX_BANDS] {
    let sr = config.sample_rate_hz;
    [
        BandDynamicsCoeffs::from_config(&config.bands[0], sr),
        BandDynamicsCoeffs::from_config(&config.bands[1], sr),
        BandDynamicsCoeffs::from_config(&config.bands[2], sr),
        BandDynamicsCoeffs::from_config(&config.bands[3], sr),
    ]
}

fn compute_target_gain_change_db(input_db: f64, config: &BandDynamicsConfig) -> f64 {
    let threshold = config.threshold_db;
    let ratio = config.ratio;
    let knee = config.knee_width_db;
    let over = input_db - threshold;

    match config.mode {
        BandDynamicsMode::DownwardCompression => {
            if ratio <= 1.0 {
                return 0.0;
            }
            let slope = (1.0 / ratio) - 1.0;
            if knee <= 0.0 {
                if over > 0.0 { slope * over } else { 0.0 }
            } else {
                let half_knee = 0.5 * knee;
                if over <= -half_knee {
                    0.0
                } else if over >= half_knee {
                    slope * over
                } else {
                    let delta = over + half_knee;
                    slope * (delta * delta) / (2.0 * knee)
                }
            }
        }
        BandDynamicsMode::UpwardExpansion => {
            if ratio <= 1.0 || config.max_expansion_db <= 0.0 {
                return 0.0;
            }
            let slope = ratio - 1.0;
            let raw_boost = if knee <= 0.0 {
                if over > 0.0 { slope * over } else { 0.0 }
            } else {
                let half_knee = 0.5 * knee;
                if over <= -half_knee {
                    0.0
                } else if over >= half_knee {
                    slope * over
                } else {
                    let delta = over + half_knee;
                    slope * (delta * delta) / (2.0 * knee)
                }
            };
            if raw_boost > config.max_expansion_db {
                config.max_expansion_db
            } else {
                raw_boost
            }
        }
    }
}

fn smooth_gain_envelope(current: f64, target: f64, attack_coeff: f64, release_coeff: f64) -> f64 {
    let coeff = if target.abs() > current.abs() {
        attack_coeff
    } else {
        release_coeff
    };
    flush_denormal(coeff * current + (1.0 - coeff) * target)
}

fn time_constant_coeff(time_ms: f64, sample_rate_hz: f64) -> f64 {
    let time_sec = time_ms * 0.001;
    let samples = time_sec * sample_rate_hz;
    if samples <= 0.0 {
        return 0.0;
    }
    exp_f64(-1.0 / samples)
}

fn flush_denormal(value: f64) -> f64 {
    if !value.is_finite() || value.abs() < DENORMAL_THRESHOLD {
        0.0
    } else {
        value
    }
}

fn db_to_linear(db: f64) -> f64 {
    exp_f64(db * (0.05 * LN_10))
}

fn linear_to_db(linear: f64) -> f64 {
    if !linear.is_finite() || linear <= MIN_LEVEL_LINEAR {
        return LEVEL_FLOOR_DB;
    }
    20.0 * ln_f64(linear) * INV_LN_10
}

fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let exp = ((bits >> 52) & 0x7ff) as i64 - 1023;
    let half_exp = exp >> 1;
    let guess_bits = ((half_exp + 1023) as u64) << 52;
    let mut y = f64::from_bits(guess_bits);
    if (exp & 1) != 0 {
        y *= SQRT_2;
    }
    for _ in 0..7 {
        y = 0.5 * (y + x / y);
    }
    y
}

fn floor_f64(x: f64) -> f64 {
    let trunc = x as i64 as f64;
    if x < trunc { trunc - 1.0 } else { trunc }
}

fn sin_cos_f64(x: f64) -> (f64, f64) {
    let k_float = floor_f64(x / TWO_PI + 0.5);
    let mut r = x - k_float * TWO_PI;
    if r > PI {
        r -= TWO_PI;
    } else if r < -PI {
        r += TWO_PI;
    }

    let mut quadrant: i32 = 0;
    if r > HALF_PI {
        r -= PI;
        quadrant = 2;
    } else if r < -HALF_PI {
        r += PI;
        quadrant = 2;
    }

    let mut swap = false;
    let mut sign_s = 1.0;
    let mut sign_c = 1.0;
    if quadrant == 2 {
        sign_s = -1.0;
        sign_c = -1.0;
    }

    if r > QUARTER_PI {
        r = HALF_PI - r;
        swap = true;
    } else if r < -QUARTER_PI {
        r = -HALF_PI - r;
        swap = true;
        sign_s = -sign_s;
        sign_c = -sign_c;
    }

    let r2 = r * r;
    let sin_terms = [
        1.0 / 6227020800.0,
        -1.0 / 39916800.0,
        1.0 / 362880.0,
        -1.0 / 5040.0,
        1.0 / 120.0,
        -1.0 / 6.0,
        1.0,
    ];
    let mut s_acc = 0.0;
    for &c in &sin_terms {
        s_acc = s_acc * r2 + c;
    }
    let s_poly = r * s_acc;

    let cos_terms = [
        1.0 / 479001600.0,
        -1.0 / 3628800.0,
        1.0 / 40320.0,
        -1.0 / 720.0,
        1.0 / 24.0,
        -0.5,
        1.0,
    ];
    let mut c_poly = 0.0;
    for &c in &cos_terms {
        c_poly = c_poly * r2 + c;
    }

    if swap {
        (sign_s * c_poly, sign_c * s_poly)
    } else {
        (sign_s * s_poly, sign_c * c_poly)
    }
}

fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return -700.0;
    }
    let bits = x.to_bits();
    let mut exp = ((bits >> 52) & 0x7ff) as i64 - 1023;
    let mantissa_bits = (bits & 0x000f_ffff_ffff_ffff) | (1023u64 << 52);
    let mut m = f64::from_bits(mantissa_bits);
    if m > SQRT_2 {
        m *= 0.5;
        exp += 1;
    }
    let u = (m - 1.0) / (m + 1.0);
    let u2 = u * u;
    let ln_terms = [
        1.0 / 13.0,
        1.0 / 11.0,
        1.0 / 9.0,
        1.0 / 7.0,
        1.0 / 5.0,
        1.0 / 3.0,
        1.0,
    ];
    let mut poly = 0.0;
    for &c in &ln_terms {
        poly = poly * u2 + c;
    }
    2.0 * u * poly + (exp as f64) * LN_2
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    if x < -700.0 {
        return 0.0;
    }
    if x > 700.0 {
        return f64::from_bits((2046u64) << 52);
    }
    let k_float = floor_f64(x * INV_LN_2 + 0.5);
    let k = k_float as i64;
    let r = x - k_float * LN_2;
    let exp_terms = [
        1.0 / 39916800.0,
        1.0 / 3628800.0,
        1.0 / 362880.0,
        1.0 / 40320.0,
        1.0 / 5040.0,
        1.0 / 720.0,
        1.0 / 120.0,
        1.0 / 24.0,
        1.0 / 6.0,
        0.5,
        1.0,
        1.0,
    ];
    let mut poly = 0.0;
    for &c in &exp_terms {
        poly = poly * r + c;
    }
    let scale_bits = ((k + 1023) as u64) << 52;
    poly * f64::from_bits(scale_bits)
}

#[cfg(test)]
mod tests;
