#![cfg_attr(not(test), no_std)]

use core::fmt;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_PEAK_REDUCTION: f64 = 0.0;
const MAX_PEAK_REDUCTION: f64 = 100.0;
const MIN_MAKEUP_GAIN_DB: f64 = -24.0;
const MAX_MAKEUP_GAIN_DB: f64 = 40.0;
const MIN_SC_HPF_HZ: f64 = 20.0;
const MAX_SC_HPF_HZ: f64 = 300.0;
const R37_PIVOT_HZ: f64 = 1_000.0;
const R37_MAX_BOOST_GAIN: f64 = 2.6;
const DC_BLOCKER_HZ: f64 = 5.0;
const VU_BALLISTIC_MS: f64 = 300.0;
const LN2: f64 = 0.693_147_180_559_945_3;
const INV_LN2: f64 = 1.442_695_040_888_963_4;
const LN10: f64 = 2.302_585_092_994_046;
const INV_LN10: f64 = 0.434_294_481_903_251_8;
const SQRT2: f64 = 1.414_213_562_373_095_1;
const TWO_PI: f64 = 6.283_185_307_179_586;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OptoMode {
    Compress,
    Limit,
}

impl OptoMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Compress => "压缩模式",
            Self::Limit => "限制模式",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum T4bCellProfile {
    VintageStandard,
    FastModern,
    SlowMastering,
}

impl T4bCellProfile {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::VintageStandard => "经典标准光电管",
            Self::FastModern => "现代快速光电管",
            Self::SlowMastering => "母带缓释光电管",
        }
    }

    fn timing_params(self) -> T4bTimingParams {
        match self {
            Self::VintageStandard => T4bTimingParams {
                attack_ms: 10.0,
                fast_release_ms: 60.0,
                slow_release_min_ms: 450.0,
                slow_release_max_ms: 4_200.0,
                memory_charge_ms: 220.0,
                memory_decay_ms: 1_800.0,
                slow_stage_weight: 0.48,
            },
            Self::FastModern => T4bTimingParams {
                attack_ms: 6.0,
                fast_release_ms: 35.0,
                slow_release_min_ms: 220.0,
                slow_release_max_ms: 1_800.0,
                memory_charge_ms: 140.0,
                memory_decay_ms: 1_000.0,
                slow_stage_weight: 0.40,
            },
            Self::SlowMastering => T4bTimingParams {
                attack_ms: 16.0,
                fast_release_ms: 95.0,
                slow_release_min_ms: 750.0,
                slow_release_max_ms: 6_500.0,
                memory_charge_ms: 320.0,
                memory_decay_ms: 2_600.0,
                slow_stage_weight: 0.55,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SidechainTopology {
    Feedback,
    Feedforward,
}

impl SidechainTopology {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Feedback => "经典反馈侧链",
            Self::Feedforward => "现代前馈侧链",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OptoError {
    InvalidSampleRate,
    InvalidPeakReduction,
    InvalidMakeupGain,
    InvalidR37Emphasis,
    InvalidSidechainHpf,
    InvalidMix,
    InvalidTubeWarmth,
    InvalidStereoLink,
    MismatchedBufferLength,
    EmptyProbeBuffer,
}

impl OptoError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 至 384000 赫兹之间",
            Self::InvalidPeakReduction => "峰值衰减量无效，必须在 0 至 100 之间",
            Self::InvalidMakeupGain => "输出补偿增益无效，必须在 -24 至 40 分贝之间",
            Self::InvalidR37Emphasis => "高频预加重参数无效，必须在 0 至 1 之间",
            Self::InvalidSidechainHpf => "侧链高通截止频率无效，必须为 0 或 20 至 300 赫兹",
            Self::InvalidMix => "干湿混合比无效，必须在 0 至 1 之间",
            Self::InvalidTubeWarmth => "电子管温暖度无效，必须在 0 至 1 之间",
            Self::InvalidStereoLink => "立体声联动系数无效，必须在 0 至 1 之间",
            Self::MismatchedBufferLength => "输入与输出或侧链缓冲区长度不一致",
            Self::EmptyProbeBuffer => "静态特性探测缓冲区不能为空",
        }
    }
}

impl fmt::Display for OptoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct T4bTimingParams {
    attack_ms: f64,
    fast_release_ms: f64,
    slow_release_min_ms: f64,
    slow_release_max_ms: f64,
    memory_charge_ms: f64,
    memory_decay_ms: f64,
    slow_stage_weight: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OptoCompressorConfig {
    pub sample_rate_hz: f64,
    pub mode: OptoMode,
    pub cell_profile: T4bCellProfile,
    pub topology: SidechainTopology,
    pub peak_reduction: f64,
    pub makeup_gain_db: f64,
    pub r37_emphasis: f64,
    pub sidechain_hpf_hz: f64,
    pub mix: f64,
    pub tube_warmth: f64,
    pub bypassed: bool,
}

impl Default for OptoCompressorConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            mode: OptoMode::Compress,
            cell_profile: T4bCellProfile::VintageStandard,
            topology: SidechainTopology::Feedback,
            peak_reduction: 50.0,
            makeup_gain_db: 0.0,
            r37_emphasis: 0.25,
            sidechain_hpf_hz: 0.0,
            mix: 1.0,
            tube_warmth: 0.2,
            bypassed: false,
        }
    }
}

impl OptoCompressorConfig {
    pub fn validate(&self) -> Result<(), OptoError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(OptoError::InvalidSampleRate);
        }
        if !self.peak_reduction.is_finite()
            || self.peak_reduction < MIN_PEAK_REDUCTION
            || self.peak_reduction > MAX_PEAK_REDUCTION
        {
            return Err(OptoError::InvalidPeakReduction);
        }
        if !self.makeup_gain_db.is_finite()
            || self.makeup_gain_db < MIN_MAKEUP_GAIN_DB
            || self.makeup_gain_db > MAX_MAKEUP_GAIN_DB
        {
            return Err(OptoError::InvalidMakeupGain);
        }
        if !self.r37_emphasis.is_finite() || self.r37_emphasis < 0.0 || self.r37_emphasis > 1.0 {
            return Err(OptoError::InvalidR37Emphasis);
        }
        if !self.sidechain_hpf_hz.is_finite()
            || (self.sidechain_hpf_hz != 0.0
                && (self.sidechain_hpf_hz < MIN_SC_HPF_HZ || self.sidechain_hpf_hz > MAX_SC_HPF_HZ))
        {
            return Err(OptoError::InvalidSidechainHpf);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(OptoError::InvalidMix);
        }
        if !self.tube_warmth.is_finite() || self.tube_warmth < 0.0 || self.tube_warmth > 1.0 {
            return Err(OptoError::InvalidTubeWarmth);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OptoStereoConfig {
    pub mono: OptoCompressorConfig,
    pub stereo_link: f64,
}

impl Default for OptoStereoConfig {
    fn default() -> Self {
        Self {
            mono: OptoCompressorConfig::default(),
            stereo_link: 1.0,
        }
    }
}

impl OptoStereoConfig {
    pub fn validate(&self) -> Result<(), OptoError> {
        self.mono.validate()?;
        if !self.stereo_link.is_finite() || self.stereo_link < 0.0 || self.stereo_link > 1.0 {
            return Err(OptoError::InvalidStereoLink);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OptoMetrics {
    pub gain_reduction_db: f64,
    pub peak_gain_reduction_db: f64,
    pub vu_gain_reduction_db: f64,
    pub el_luminance: f64,
    pub fast_cell_state: f64,
    pub slow_cell_state: f64,
    pub slow_memory_state: f64,
    pub effective_release_ms: f64,
    pub input_peak_linear: f64,
    pub output_peak_linear: f64,
    pub processed_samples: u64,
    pub sanitized_samples: u64,
    pub bypassed: bool,
}

impl OptoMetrics {
    fn new(bypassed: bool, base_release_ms: f64) -> Self {
        Self {
            gain_reduction_db: 0.0,
            peak_gain_reduction_db: 0.0,
            vu_gain_reduction_db: 0.0,
            el_luminance: 0.0,
            fast_cell_state: 0.0,
            slow_cell_state: 0.0,
            slow_memory_state: 0.0,
            effective_release_ms: base_release_ms,
            input_peak_linear: 0.0,
            output_peak_linear: 0.0,
            processed_samples: 0,
            sanitized_samples: 0,
            bypassed,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OptoTransferPoint {
    pub input_db: f64,
    pub output_db: f64,
    pub gain_reduction_db: f64,
}

#[derive(Clone, Copy, Debug)]
struct SidechainFilterState {
    hpf_prev_in: f64,
    hpf_prev_out: f64,
    r37_lp_state: f64,
    detector_env: f64,
}

impl SidechainFilterState {
    fn new() -> Self {
        Self {
            hpf_prev_in: 0.0,
            hpf_prev_out: 0.0,
            r37_lp_state: 0.0,
            detector_env: 0.0,
        }
    }

    fn reset(&mut self) {
        self.hpf_prev_in = 0.0;
        self.hpf_prev_out = 0.0;
        self.r37_lp_state = 0.0;
        self.detector_env = 0.0;
    }
}

#[derive(Clone, Copy, Debug)]
struct T4bCellState {
    fast_cell: f64,
    slow_cell: f64,
    slow_memory: f64,
    vu_gr_db: f64,
    last_gain: f64,
    last_gr_db: f64,
    last_luminance: f64,
    last_effective_release_ms: f64,
}

impl T4bCellState {
    fn new(base_release_ms: f64) -> Self {
        Self {
            fast_cell: 0.0,
            slow_cell: 0.0,
            slow_memory: 0.0,
            vu_gr_db: 0.0,
            last_gain: 1.0,
            last_gr_db: 0.0,
            last_luminance: 0.0,
            last_effective_release_ms: base_release_ms,
        }
    }

    fn reset(&mut self, base_release_ms: f64) {
        self.fast_cell = 0.0;
        self.slow_cell = 0.0;
        self.slow_memory = 0.0;
        self.vu_gr_db = 0.0;
        self.last_gain = 1.0;
        self.last_gr_db = 0.0;
        self.last_luminance = 0.0;
        self.last_effective_release_ms = base_release_ms;
    }
}

#[derive(Clone, Copy, Debug)]
struct OutputStageState {
    dc_prev_in: f64,
    dc_prev_out: f64,
}

impl OutputStageState {
    fn new() -> Self {
        Self {
            dc_prev_in: 0.0,
            dc_prev_out: 0.0,
        }
    }

    fn reset(&mut self) {
        self.dc_prev_in = 0.0;
        self.dc_prev_out = 0.0;
    }
}

#[derive(Clone, Copy, Debug)]
struct DerivedCoeffs {
    timing: T4bTimingParams,
    attack_coeff: f64,
    fast_release_coeff: f64,
    memory_charge_coeff: f64,
    memory_decay_coeff: f64,
    detector_coeff: f64,
    hpf_alpha: f64,
    r37_lp_coeff: f64,
    dc_alpha: f64,
    vu_coeff: f64,
    makeup_linear: f64,
}

impl DerivedCoeffs {
    fn from_config(config: &OptoCompressorConfig) -> Self {
        let sr = config.sample_rate_hz;
        let timing = config.cell_profile.timing_params();
        let hpf_alpha = if config.sidechain_hpf_hz > 0.0 {
            let rc = 1.0 / (TWO_PI * config.sidechain_hpf_hz);
            let dt = 1.0 / sr;
            rc / (rc + dt)
        } else {
            0.0
        };
        let r37_lp_coeff = 1.0 - exp_f64(-TWO_PI * R37_PIVOT_HZ / sr);
        let dc_rc = 1.0 / (TWO_PI * DC_BLOCKER_HZ);
        let dc_dt = 1.0 / sr;
        let dc_alpha = dc_rc / (dc_rc + dc_dt);
        Self {
            timing,
            attack_coeff: one_pole_coeff(timing.attack_ms, sr),
            fast_release_coeff: one_pole_coeff(timing.fast_release_ms, sr),
            memory_charge_coeff: one_pole_coeff(timing.memory_charge_ms, sr),
            memory_decay_coeff: one_pole_coeff(timing.memory_decay_ms, sr),
            detector_coeff: one_pole_coeff(2.0, sr),
            hpf_alpha,
            r37_lp_coeff,
            dc_alpha,
            vu_coeff: one_pole_coeff(VU_BALLISTIC_MS, sr),
            makeup_linear: db_to_linear(config.makeup_gain_db),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct OptocouplerLa2aCompressor {
    config: OptoCompressorConfig,
    coeffs: DerivedCoeffs,
    sidechain: SidechainFilterState,
    cell: T4bCellState,
    output_stage: OutputStageState,
    last_attenuated: f64,
    metrics: OptoMetrics,
}

impl OptocouplerLa2aCompressor {
    pub fn new(config: OptoCompressorConfig) -> Result<Self, OptoError> {
        config.validate()?;
        let coeffs = DerivedCoeffs::from_config(&config);
        let base_rel = coeffs.timing.slow_release_min_ms;
        Ok(Self {
            config,
            coeffs,
            sidechain: SidechainFilterState::new(),
            cell: T4bCellState::new(base_rel),
            output_stage: OutputStageState::new(),
            last_attenuated: 0.0,
            metrics: OptoMetrics::new(config.bypassed, base_rel),
        })
    }

    pub fn config(&self) -> OptoCompressorConfig {
        self.config
    }

    pub fn set_config(&mut self, config: OptoCompressorConfig) -> Result<(), OptoError> {
        config.validate()?;
        self.config = config;
        self.coeffs = DerivedCoeffs::from_config(&config);
        self.metrics.bypassed = config.bypassed;
        Ok(())
    }

    pub fn reset(&mut self) {
        let base_rel = self.coeffs.timing.slow_release_min_ms;
        self.sidechain.reset();
        self.cell.reset(base_rel);
        self.output_stage.reset();
        self.last_attenuated = 0.0;
        self.metrics = OptoMetrics::new(self.config.bypassed, base_rel);
    }

    pub fn reset_peak_metrics(&mut self) {
        self.metrics.peak_gain_reduction_db = self.metrics.gain_reduction_db;
        self.metrics.input_peak_linear = 0.0;
        self.metrics.output_peak_linear = 0.0;
    }

    pub fn metrics(&self) -> OptoMetrics {
        self.metrics
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        let (clean_in, sanitized) = sanitize_sample(input);
        if sanitized {
            self.metrics.sanitized_samples = self.metrics.sanitized_samples.saturating_add(1);
        }
        let sc_raw = match self.config.topology {
            SidechainTopology::Feedback => self.last_attenuated,
            SidechainTopology::Feedforward => clean_in,
        };
        self.process_internal(clean_in, sc_raw) as f32
    }

    pub fn process_sample_with_sidechain(&mut self, input: f32, sidechain_key: f32) -> f32 {
        let (clean_in, san_in) = sanitize_sample(input);
        let (clean_sc, san_sc) = sanitize_sample(sidechain_key);
        if san_in {
            self.metrics.sanitized_samples = self.metrics.sanitized_samples.saturating_add(1);
        }
        if san_sc {
            self.metrics.sanitized_samples = self.metrics.sanitized_samples.saturating_add(1);
        }
        self.process_internal(clean_in, clean_sc) as f32
    }

    pub fn process_block(&mut self, input: &[f32], output: &mut [f32]) -> Result<(), OptoError> {
        if input.len() != output.len() {
            return Err(OptoError::MismatchedBufferLength);
        }
        let mut idx = 0usize;
        while idx < input.len() {
            output[idx] = self.process_sample(input[idx]);
            idx += 1;
        }
        Ok(())
    }

    pub fn process_block_in_place(&mut self, buffer: &mut [f32]) {
        let mut idx = 0usize;
        while idx < buffer.len() {
            buffer[idx] = self.process_sample(buffer[idx]);
            idx += 1;
        }
    }

    pub fn process_block_with_sidechain(
        &mut self,
        input: &[f32],
        sidechain_key: &[f32],
        output: &mut [f32],
    ) -> Result<(), OptoError> {
        if input.len() != output.len() || input.len() != sidechain_key.len() {
            return Err(OptoError::MismatchedBufferLength);
        }
        let mut idx = 0usize;
        while idx < input.len() {
            output[idx] = self.process_sample_with_sidechain(input[idx], sidechain_key[idx]);
            idx += 1;
        }
        Ok(())
    }

    fn process_internal(&mut self, clean_in: f64, sc_raw: f64) -> f64 {
        self.metrics.processed_samples = self.metrics.processed_samples.saturating_add(1);
        let in_abs = clean_in.abs();
        if in_abs > self.metrics.input_peak_linear {
            self.metrics.input_peak_linear = in_abs;
        }

        if self.config.bypassed {
            self.last_attenuated = clean_in;
            self.metrics.gain_reduction_db = 0.0;
            self.metrics.el_luminance = 0.0;
            if in_abs > self.metrics.output_peak_linear {
                self.metrics.output_peak_linear = in_abs;
            }
            return clean_in;
        }

        let sc_level = condition_sidechain(&mut self.sidechain, sc_raw, &self.config, &self.coeffs);
        let luminance =
            compute_el_luminance(sc_level, self.config.peak_reduction, self.config.mode);
        let opto_gain = step_t4b_cell(
            &mut self.cell,
            luminance,
            self.config.mode,
            self.config.sample_rate_hz,
            &self.coeffs,
        );

        let attenuated = clean_in * opto_gain;
        self.last_attenuated = attenuated;

        let wet = apply_output_stage(
            &mut self.output_stage,
            attenuated,
            self.coeffs.makeup_linear,
            self.config.tube_warmth,
            self.coeffs.dc_alpha,
        );
        let out = clean_in * (1.0 - self.config.mix) + wet * self.config.mix;
        let out_clean = if out.is_finite() { out } else { 0.0 };

        let out_abs = out_clean.abs();
        if out_abs > self.metrics.output_peak_linear {
            self.metrics.output_peak_linear = out_abs;
        }
        self.sync_metrics();
        out_clean
    }

    fn sync_metrics(&mut self) {
        self.metrics.gain_reduction_db = self.cell.last_gr_db;
        if self.cell.last_gr_db > self.metrics.peak_gain_reduction_db {
            self.metrics.peak_gain_reduction_db = self.cell.last_gr_db;
        }
        self.metrics.vu_gain_reduction_db = self.cell.vu_gr_db;
        self.metrics.el_luminance = self.cell.last_luminance;
        self.metrics.fast_cell_state = self.cell.fast_cell;
        self.metrics.slow_cell_state = self.cell.slow_cell;
        self.metrics.slow_memory_state = self.cell.slow_memory;
        self.metrics.effective_release_ms = self.cell.last_effective_release_ms;
    }
}

#[derive(Clone, Copy, Debug)]
pub struct OptocouplerLa2aStereoCompressor {
    config: OptoStereoConfig,
    coeffs: DerivedCoeffs,
    sidechain_left: SidechainFilterState,
    sidechain_right: SidechainFilterState,
    cell_left: T4bCellState,
    cell_right: T4bCellState,
    output_left: OutputStageState,
    output_right: OutputStageState,
    last_attenuated_left: f64,
    last_attenuated_right: f64,
    metrics_left: OptoMetrics,
    metrics_right: OptoMetrics,
}

impl OptocouplerLa2aStereoCompressor {
    pub fn new(config: OptoStereoConfig) -> Result<Self, OptoError> {
        config.validate()?;
        let coeffs = DerivedCoeffs::from_config(&config.mono);
        let base_rel = coeffs.timing.slow_release_min_ms;
        Ok(Self {
            config,
            coeffs,
            sidechain_left: SidechainFilterState::new(),
            sidechain_right: SidechainFilterState::new(),
            cell_left: T4bCellState::new(base_rel),
            cell_right: T4bCellState::new(base_rel),
            output_left: OutputStageState::new(),
            output_right: OutputStageState::new(),
            last_attenuated_left: 0.0,
            last_attenuated_right: 0.0,
            metrics_left: OptoMetrics::new(config.mono.bypassed, base_rel),
            metrics_right: OptoMetrics::new(config.mono.bypassed, base_rel),
        })
    }

    pub fn config(&self) -> OptoStereoConfig {
        self.config
    }

    pub fn set_config(&mut self, config: OptoStereoConfig) -> Result<(), OptoError> {
        config.validate()?;
        self.config = config;
        self.coeffs = DerivedCoeffs::from_config(&config.mono);
        self.metrics_left.bypassed = config.mono.bypassed;
        self.metrics_right.bypassed = config.mono.bypassed;
        Ok(())
    }

    pub fn reset(&mut self) {
        let base_rel = self.coeffs.timing.slow_release_min_ms;
        self.sidechain_left.reset();
        self.sidechain_right.reset();
        self.cell_left.reset(base_rel);
        self.cell_right.reset(base_rel);
        self.output_left.reset();
        self.output_right.reset();
        self.last_attenuated_left = 0.0;
        self.last_attenuated_right = 0.0;
        self.metrics_left = OptoMetrics::new(self.config.mono.bypassed, base_rel);
        self.metrics_right = OptoMetrics::new(self.config.mono.bypassed, base_rel);
    }

    pub fn metrics_left(&self) -> OptoMetrics {
        self.metrics_left
    }

    pub fn metrics_right(&self) -> OptoMetrics {
        self.metrics_right
    }

    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let (clean_l, san_l) = sanitize_sample(left);
        let (clean_r, san_r) = sanitize_sample(right);
        if san_l {
            self.metrics_left.sanitized_samples =
                self.metrics_left.sanitized_samples.saturating_add(1);
        }
        if san_r {
            self.metrics_right.sanitized_samples =
                self.metrics_right.sanitized_samples.saturating_add(1);
        }
        let (sc_l_raw, sc_r_raw) = match self.config.mono.topology {
            SidechainTopology::Feedback => (self.last_attenuated_left, self.last_attenuated_right),
            SidechainTopology::Feedforward => (clean_l, clean_r),
        };
        self.process_frame_internal(clean_l, clean_r, sc_l_raw, sc_r_raw)
    }

    pub fn process_frame_with_sidechain(
        &mut self,
        left: f32,
        right: f32,
        key_left: f32,
        key_right: f32,
    ) -> (f32, f32) {
        let (clean_l, san_l) = sanitize_sample(left);
        let (clean_r, san_r) = sanitize_sample(right);
        let (clean_kl, san_kl) = sanitize_sample(key_left);
        let (clean_kr, san_kr) = sanitize_sample(key_right);
        if san_l || san_kl {
            self.metrics_left.sanitized_samples =
                self.metrics_left.sanitized_samples.saturating_add(1);
        }
        if san_r || san_kr {
            self.metrics_right.sanitized_samples =
                self.metrics_right.sanitized_samples.saturating_add(1);
        }
        self.process_frame_internal(clean_l, clean_r, clean_kl, clean_kr)
    }

    pub fn process_stereo_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), OptoError> {
        if left.len() != right.len() {
            return Err(OptoError::MismatchedBufferLength);
        }
        let mut idx = 0usize;
        while idx < left.len() {
            let (out_l, out_r) = self.process_frame(left[idx], right[idx]);
            left[idx] = out_l;
            right[idx] = out_r;
            idx += 1;
        }
        Ok(())
    }

    fn process_frame_internal(
        &mut self,
        clean_l: f64,
        clean_r: f64,
        sc_l_raw: f64,
        sc_r_raw: f64,
    ) -> (f32, f32) {
        self.metrics_left.processed_samples = self.metrics_left.processed_samples.saturating_add(1);
        self.metrics_right.processed_samples =
            self.metrics_right.processed_samples.saturating_add(1);

        let abs_l = clean_l.abs();
        let abs_r = clean_r.abs();
        if abs_l > self.metrics_left.input_peak_linear {
            self.metrics_left.input_peak_linear = abs_l;
        }
        if abs_r > self.metrics_right.input_peak_linear {
            self.metrics_right.input_peak_linear = abs_r;
        }

        if self.config.mono.bypassed {
            self.last_attenuated_left = clean_l;
            self.last_attenuated_right = clean_r;
            self.metrics_left.gain_reduction_db = 0.0;
            self.metrics_right.gain_reduction_db = 0.0;
            self.metrics_left.el_luminance = 0.0;
            self.metrics_right.el_luminance = 0.0;
            if abs_l > self.metrics_left.output_peak_linear {
                self.metrics_left.output_peak_linear = abs_l;
            }
            if abs_r > self.metrics_right.output_peak_linear {
                self.metrics_right.output_peak_linear = abs_r;
            }
            return (clean_l as f32, clean_r as f32);
        }

        let sc_l = condition_sidechain(
            &mut self.sidechain_left,
            sc_l_raw,
            &self.config.mono,
            &self.coeffs,
        );
        let sc_r = condition_sidechain(
            &mut self.sidechain_right,
            sc_r_raw,
            &self.config.mono,
            &self.coeffs,
        );
        let linked_bus = if sc_l > sc_r { sc_l } else { sc_r };
        let link = self.config.stereo_link;
        let det_l = sc_l * (1.0 - link) + linked_bus * link;
        let det_r = sc_r * (1.0 - link) + linked_bus * link;

        let lum_l = compute_el_luminance(
            det_l,
            self.config.mono.peak_reduction,
            self.config.mono.mode,
        );
        let lum_r = compute_el_luminance(
            det_r,
            self.config.mono.peak_reduction,
            self.config.mono.mode,
        );

        let gain_l = step_t4b_cell(
            &mut self.cell_left,
            lum_l,
            self.config.mono.mode,
            self.config.mono.sample_rate_hz,
            &self.coeffs,
        );
        let gain_r = step_t4b_cell(
            &mut self.cell_right,
            lum_r,
            self.config.mono.mode,
            self.config.mono.sample_rate_hz,
            &self.coeffs,
        );

        let att_l = clean_l * gain_l;
        let att_r = clean_r * gain_r;
        self.last_attenuated_left = att_l;
        self.last_attenuated_right = att_r;

        let wet_l = apply_output_stage(
            &mut self.output_left,
            att_l,
            self.coeffs.makeup_linear,
            self.config.mono.tube_warmth,
            self.coeffs.dc_alpha,
        );
        let wet_r = apply_output_stage(
            &mut self.output_right,
            att_r,
            self.coeffs.makeup_linear,
            self.config.mono.tube_warmth,
            self.coeffs.dc_alpha,
        );

        let mix = self.config.mono.mix;
        let out_l_raw = clean_l * (1.0 - mix) + wet_l * mix;
        let out_r_raw = clean_r * (1.0 - mix) + wet_r * mix;
        let out_l = if out_l_raw.is_finite() {
            out_l_raw
        } else {
            0.0
        };
        let out_r = if out_r_raw.is_finite() {
            out_r_raw
        } else {
            0.0
        };

        let out_abs_l = out_l.abs();
        let out_abs_r = out_r.abs();
        if out_abs_l > self.metrics_left.output_peak_linear {
            self.metrics_left.output_peak_linear = out_abs_l;
        }
        if out_abs_r > self.metrics_right.output_peak_linear {
            self.metrics_right.output_peak_linear = out_abs_r;
        }

        sync_channel_metrics(&mut self.metrics_left, &self.cell_left);
        sync_channel_metrics(&mut self.metrics_right, &self.cell_right);
        (out_l as f32, out_r as f32)
    }
}

pub fn evaluate_static_transfer_db(
    config: &OptoCompressorConfig,
    input_db: f64,
) -> Result<OptoTransferPoint, OptoError> {
    config.validate()?;
    let clamped_in_db = if input_db.is_finite() {
        input_db.clamp(-96.0, 12.0)
    } else {
        -96.0
    };
    let in_lin = db_to_linear(clamped_in_db);
    let gain = solve_static_opto_gain(in_lin, config.peak_reduction, config.mode, config.topology);
    let gr_db = (-linear_to_db(gain)).max(0.0);
    let out_lin = in_lin * gain * db_to_linear(config.makeup_gain_db);
    let mixed_lin = in_lin * (1.0 - config.mix) + out_lin * config.mix;
    let out_db = linear_to_db(mixed_lin);
    Ok(OptoTransferPoint {
        input_db: clamped_in_db,
        output_db: out_db,
        gain_reduction_db: gr_db,
    })
}

pub fn sample_static_transfer_curve(
    config: &OptoCompressorConfig,
    min_input_db: f64,
    max_input_db: f64,
    out_points: &mut [OptoTransferPoint],
) -> Result<(), OptoError> {
    config.validate()?;
    if out_points.is_empty() {
        return Err(OptoError::EmptyProbeBuffer);
    }
    let start_db = if min_input_db.is_finite() {
        min_input_db.clamp(-96.0, 12.0)
    } else {
        -60.0
    };
    let end_db = if max_input_db.is_finite() {
        max_input_db.clamp(-96.0, 12.0)
    } else {
        0.0
    };
    let count = out_points.len();
    let mut idx = 0usize;
    while idx < count {
        let ratio = if count == 1 {
            0.0
        } else {
            (idx as f64) / ((count - 1) as f64)
        };
        let in_db = start_db + (end_db - start_db) * ratio;
        out_points[idx] = evaluate_static_transfer_db(config, in_db)?;
        idx += 1;
    }
    Ok(())
}

pub fn estimate_effective_release_ms(profile: T4bCellProfile, slow_memory_state: f64) -> f64 {
    let timing = profile.timing_params();
    let mem = if slow_memory_state.is_finite() {
        slow_memory_state.clamp(0.0, 1.0)
    } else {
        0.0
    };
    timing.slow_release_min_ms + (timing.slow_release_max_ms - timing.slow_release_min_ms) * mem
}

fn sync_channel_metrics(metrics: &mut OptoMetrics, cell: &T4bCellState) {
    metrics.gain_reduction_db = cell.last_gr_db;
    if cell.last_gr_db > metrics.peak_gain_reduction_db {
        metrics.peak_gain_reduction_db = cell.last_gr_db;
    }
    metrics.vu_gain_reduction_db = cell.vu_gr_db;
    metrics.el_luminance = cell.last_luminance;
    metrics.fast_cell_state = cell.fast_cell;
    metrics.slow_cell_state = cell.slow_cell;
    metrics.slow_memory_state = cell.slow_memory;
    metrics.effective_release_ms = cell.last_effective_release_ms;
}

fn sanitize_sample(sample: f32) -> (f64, bool) {
    if sample.is_finite() {
        (sample as f64, false)
    } else {
        (0.0, true)
    }
}

fn condition_sidechain(
    state: &mut SidechainFilterState,
    raw_sample: f64,
    config: &OptoCompressorConfig,
    coeffs: &DerivedCoeffs,
) -> f64 {
    let hp_out = if config.sidechain_hpf_hz > 0.0 {
        let y = coeffs.hpf_alpha * (state.hpf_prev_out + raw_sample - state.hpf_prev_in);
        state.hpf_prev_in = raw_sample;
        state.hpf_prev_out = flush_denormal(y);
        state.hpf_prev_out
    } else {
        raw_sample
    };

    state.r37_lp_state =
        flush_denormal(state.r37_lp_state + coeffs.r37_lp_coeff * (hp_out - state.r37_lp_state));
    let hf_component = hp_out - state.r37_lp_state;
    let emphasized = hp_out + config.r37_emphasis * R37_MAX_BOOST_GAIN * hf_component;

    let rect = emphasized.abs();
    state.detector_env =
        flush_denormal(state.detector_env + coeffs.detector_coeff * (rect - state.detector_env));
    state.detector_env
}

fn compute_el_luminance(sc_level: f64, peak_reduction: f64, mode: OptoMode) -> f64 {
    if peak_reduction <= 0.0 || sc_level <= 1e-9 {
        return 0.0;
    }
    let pr_norm = (peak_reduction / 100.0).clamp(0.0, 1.0);
    let drive_gain = 0.25 + pr_norm * pr_norm * 14.5;
    let driven = sc_level * drive_gain;
    let threshold = match mode {
        OptoMode::Compress => 0.14,
        OptoMode::Limit => 0.10,
    };
    let knee = match mode {
        OptoMode::Compress => 0.12,
        OptoMode::Limit => 0.05,
    };
    let delta = driven - threshold;
    let soft_excess = if delta <= -knee {
        0.0
    } else if delta >= knee {
        delta
    } else {
        let u = delta + knee;
        (u * u) / (4.0 * knee)
    };
    if soft_excess <= 0.0 {
        return 0.0;
    }
    let lum_scale = match mode {
        OptoMode::Compress => 1.65,
        OptoMode::Limit => 3.40,
    };
    let shaped = match mode {
        OptoMode::Compress => sqrt_f64(soft_excess * soft_excess + 0.04) - 0.2 + soft_excess * 0.45,
        OptoMode::Limit => soft_excess * 1.45 + soft_excess * soft_excess * 0.35,
    };
    (shaped * lum_scale).max(0.0)
}

fn opto_gain_from_illumination(effective_illum: f64, mode: OptoMode) -> f64 {
    let clamped = effective_illum.max(0.0);
    let cell_sensitivity = match mode {
        OptoMode::Compress => 1.25,
        OptoMode::Limit => 2.10,
    };
    let denom = 1.0 + cell_sensitivity * clamped;
    (1.0 / denom).clamp(0.01, 1.0)
}

fn step_t4b_cell(
    cell: &mut T4bCellState,
    target_luminance: f64,
    mode: OptoMode,
    sample_rate_hz: f64,
    coeffs: &DerivedCoeffs,
) -> f64 {
    let fast_coeff = if target_luminance > cell.fast_cell {
        coeffs.attack_coeff
    } else {
        coeffs.fast_release_coeff
    };
    cell.fast_cell =
        flush_denormal(cell.fast_cell + fast_coeff * (target_luminance - cell.fast_cell));

    let mem_target = (cell.fast_cell / (1.0 + cell.fast_cell)).clamp(0.0, 1.0);
    let mem_coeff = if mem_target > cell.slow_memory {
        coeffs.memory_charge_coeff
    } else {
        coeffs.memory_decay_coeff
    };
    cell.slow_memory =
        flush_denormal(cell.slow_memory + mem_coeff * (mem_target - cell.slow_memory));

    let eff_slow_ms = coeffs.timing.slow_release_min_ms
        + (coeffs.timing.slow_release_max_ms - coeffs.timing.slow_release_min_ms)
            * cell.slow_memory;
    let slow_coeff = if cell.fast_cell > cell.slow_cell {
        coeffs.memory_charge_coeff
    } else {
        one_pole_coeff(eff_slow_ms, sample_rate_hz)
    };
    cell.slow_cell =
        flush_denormal(cell.slow_cell + slow_coeff * (cell.fast_cell - cell.slow_cell));

    let slow_w = coeffs.timing.slow_stage_weight;
    let blended = (1.0 - slow_w) * cell.fast_cell + slow_w * cell.slow_cell;
    let effective_illum = if cell.fast_cell > blended {
        cell.fast_cell
    } else {
        blended
    };

    let gain = opto_gain_from_illumination(effective_illum, mode);
    let gr_db = (-linear_to_db(gain)).max(0.0);

    cell.vu_gr_db = flush_denormal(cell.vu_gr_db + coeffs.vu_coeff * (gr_db - cell.vu_gr_db));
    cell.last_gain = gain;
    cell.last_gr_db = gr_db;
    cell.last_luminance = target_luminance;
    cell.last_effective_release_ms = eff_slow_ms;
    gain
}

fn solve_static_opto_gain(
    input_linear: f64,
    peak_reduction: f64,
    mode: OptoMode,
    topology: SidechainTopology,
) -> f64 {
    if peak_reduction <= 0.0 || input_linear <= 1e-9 {
        return 1.0;
    }
    match topology {
        SidechainTopology::Feedforward => {
            let lum = compute_el_luminance(input_linear, peak_reduction, mode);
            opto_gain_from_illumination(lum, mode)
        }
        SidechainTopology::Feedback => {
            let mut low = 0.01_f64;
            let mut high = 1.0_f64;
            let mut iter = 0usize;
            while iter < 36 {
                let mid = 0.5 * (low + high);
                let lum = compute_el_luminance(input_linear * mid, peak_reduction, mode);
                let g = opto_gain_from_illumination(lum, mode);
                if g > mid {
                    low = mid;
                } else {
                    high = mid;
                }
                iter += 1;
            }
            0.5 * (low + high)
        }
    }
}

fn apply_output_stage(
    state: &mut OutputStageState,
    sample: f64,
    makeup_linear: f64,
    tube_warmth: f64,
    dc_alpha: f64,
) -> f64 {
    let boosted = sample * makeup_linear;
    if tube_warmth <= 0.0 {
        return boosted;
    }
    let drive = 1.0 + 1.45 * tube_warmth;
    let bias = 0.14 * tube_warmth;
    let tb = tanh_f64(bias);
    let slope_norm = drive * (1.0 - tb * tb);
    let shaped = (tanh_f64(drive * boosted + bias) - tb) / slope_norm;
    let dc_out = dc_alpha * (state.dc_prev_out + shaped - state.dc_prev_in);
    state.dc_prev_in = shaped;
    state.dc_prev_out = flush_denormal(dc_out);
    state.dc_prev_out
}

fn flush_denormal(x: f64) -> f64 {
    if !x.is_finite() || x.abs() < 1e-30 {
        0.0
    } else {
        x
    }
}

fn one_pole_coeff(time_ms: f64, sample_rate: f64) -> f64 {
    let tau_samples = (time_ms * 0.001 * sample_rate).max(1.0);
    1.0 - exp_f64(-1.0 / tau_samples)
}

fn db_to_linear(db: f64) -> f64 {
    pow10_f64(db * 0.05)
}

fn linear_to_db(linear: f64) -> f64 {
    if !linear.is_finite() || linear <= 1e-12 {
        -240.0
    } else {
        20.0 * log10_f64(linear)
    }
}

fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let mut y = f64::from_bits((bits >> 1) + (0x3ff0_0000_0000_0000_u64 >> 1));
    let mut iter = 0usize;
    while iter < 6 {
        y = 0.5 * (y + x / y);
        iter += 1;
    }
    y
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    if x <= -700.0 {
        return 0.0;
    }
    if x >= 700.0 {
        return 1e304;
    }
    let scaled = x * INV_LN2;
    let k = if scaled >= 0.0 {
        (scaled + 0.5) as i32
    } else {
        (scaled - 0.5) as i32
    };
    let r = x - (k as f64) * LN2;
    let mut term = 1.0_f64;
    let mut sum = 1.0_f64;
    let mut n = 1usize;
    while n <= 12 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    let exp_bits = ((k + 1023) as u64) << 52;
    sum * f64::from_bits(exp_bits)
}

fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return -100.0;
    }
    let bits = x.to_bits();
    let raw_exp = ((bits >> 52) & 0x7ff) as i32;
    let mut exp_i = raw_exp - 1023;
    let mut m = f64::from_bits((bits & 0x000f_ffff_ffff_ffff_u64) | 0x3ff0_0000_0000_0000_u64);
    if m > SQRT2 {
        m *= 0.5;
        exp_i += 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut pow_t = t;
    let mut series = 0.0_f64;
    let mut denom = 1.0_f64;
    let mut step = 0usize;
    while step < 7 {
        series += pow_t / denom;
        pow_t *= t2;
        denom += 2.0;
        step += 1;
    }
    (exp_i as f64) * LN2 + 2.0 * series
}

fn log10_f64(x: f64) -> f64 {
    ln_f64(x) * INV_LN10
}

fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN10)
}

fn tanh_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    if x >= 18.0 {
        return 1.0;
    }
    if x <= -18.0 {
        return -1.0;
    }
    let e2x = exp_f64(2.0 * x);
    (e2x - 1.0) / (e2x + 1.0)
}

#[cfg(test)]
mod tests;
