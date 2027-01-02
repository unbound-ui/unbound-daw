#![cfg_attr(not(test), no_std)]

use core::fmt;

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_DRIVE: f32 = 0.25;
const MAX_DRIVE: f32 = 24.0;
const MIN_STATIC_BIAS: f32 = -0.85;
const MAX_STATIC_BIAS: f32 = 0.85;
const MIN_BIAS_DRIFT_DEPTH: f32 = 0.0;
const MAX_BIAS_DRIFT_DEPTH: f32 = 0.95;
const MIN_GRID_THRESHOLD: f32 = -0.5;
const MAX_GRID_THRESHOLD: f32 = 0.5;
const MIN_ATTACK_MS: f32 = 0.2;
const MAX_ATTACK_MS: f32 = 250.0;
const MIN_RELEASE_MS: f32 = 5.0;
const MAX_RELEASE_MS: f32 = 2_000.0;
const MIN_DC_BLOCK_HZ: f32 = 2.0;
const MAX_DC_BLOCK_HZ: f32 = 80.0;
const MIN_AA_CUTOFF_HZ: f32 = 1_500.0;
const MIN_OUTPUT_TRIM_DB: f32 = -24.0;
const MAX_OUTPUT_TRIM_DB: f32 = 24.0;
const DENORMAL_THRESHOLD: f32 = 1.0e-20;
const INPUT_SANITY_CLAMP: f32 = 64.0;
const OUTPUT_CEILING: f32 = 4.0;
const TAU: f32 = 6.283_185_5;
const LN_2: f32 = 0.693_147_2;
const INV_LN_2: f32 = 1.442_695;
const LN_10_OVER_20: f32 = 0.115_129_255;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TubeTriodeError {
    InvalidSampleRate,
    InvalidDrive,
    InvalidStaticBias,
    InvalidBiasDriftDepth,
    InvalidGridThreshold,
    InvalidAttackMs,
    InvalidReleaseMs,
    InvalidEvenHarmonicAmount,
    InvalidOddHarmonicAmount,
    InvalidAsymmetryRatio,
    InvalidPreAaCutoffHz,
    InvalidPostAaCutoffHz,
    InvalidDcBlockCutoffHz,
    InvalidDryWetMix,
    InvalidOutputTrimDb,
    InvalidChannelCount,
    BufferLengthMismatch,
}

impl TubeTriodeError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效：必须为有限值且位于 8000 至 384000 赫兹之间",
            Self::InvalidDrive => "输入驱动增益无效：必须为有限值且位于 0.25 至 24.0 之间",
            Self::InvalidStaticBias => "静态阴极偏置无效：必须为有限值且位于 -0.85 至 0.85 之间",
            Self::InvalidBiasDriftDepth => {
                "动态偏置漂移深度无效：必须为有限值且位于 0.0 至 0.95 之间"
            }
            Self::InvalidGridThreshold => "栅极导通阈值无效：必须为有限值且位于 -0.5 至 0.5 之间",
            Self::InvalidAttackMs => {
                "栅极包络启动时间无效：必须为有限值且位于 0.2 至 250.0 毫秒之间"
            }
            Self::InvalidReleaseMs => {
                "栅极包络释放时间无效：必须为有限值且位于 5.0 至 2000.0 毫秒之间"
            }
            Self::InvalidEvenHarmonicAmount => {
                "偶次谐波比例无效：必须为有限值且位于 0.0 至 1.0 之间"
            }
            Self::InvalidOddHarmonicAmount => {
                "奇次谐波比例无效：必须为有限值且位于 0.0 至 1.0 之间"
            }
            Self::InvalidAsymmetryRatio => "非对称削波系数无效：必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidPreAaCutoffHz => {
                "前置抗混叠滤波截止频率无效：必须低于奈奎斯特频率且不小于 1500 赫兹"
            }
            Self::InvalidPostAaCutoffHz => {
                "后置抗混叠滤波截止频率无效：必须低于奈奎斯特频率且不小于 1500 赫兹"
            }
            Self::InvalidDcBlockCutoffHz => {
                "隔直高通截止频率无效：必须为有限值且位于 2.0 至 80.0 赫兹之间"
            }
            Self::InvalidDryWetMix => "干湿混合比无效：必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidOutputTrimDb => {
                "输出微调增益无效：必须为有限值且位于 -24.0 至 24.0 分贝之间"
            }
            Self::InvalidChannelCount => "声道数量无效：必须大于 0 且不超过最大固定容量",
            Self::BufferLengthMismatch => "音频缓冲区长度无效：交错缓冲区长度必须为声道数的整数倍",
        }
    }
}

impl fmt::Display for TubeTriodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TubeTriodeProfile {
    Warm12Ax7,
    Hot12Ax7,
    CleanTriode,
    AsymmetricVintage,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TubeTriodeConfig {
    pub sample_rate_hz: f32,
    pub drive: f32,
    pub static_bias: f32,
    pub bias_drift_depth: f32,
    pub grid_threshold: f32,
    pub bias_attack_ms: f32,
    pub bias_release_ms: f32,
    pub even_harmonic_amount: f32,
    pub odd_harmonic_amount: f32,
    pub asymmetry_ratio: f32,
    pub pre_aa_cutoff_hz: f32,
    pub post_aa_cutoff_hz: f32,
    pub dc_block_cutoff_hz: f32,
    pub dry_wet_mix: f32,
    pub output_trim_db: f32,
    pub auto_gain_compensate: bool,
    pub link_stereo_bias: bool,
}

impl TubeTriodeConfig {
    pub fn from_profile(profile: TubeTriodeProfile, sample_rate_hz: f32) -> Self {
        let nyquist_safe = if sample_rate_hz.is_finite() && sample_rate_hz >= MIN_SAMPLE_RATE_HZ {
            (sample_rate_hz * 0.42).clamp(MIN_AA_CUTOFF_HZ, 20_000.0)
        } else {
            18_000.0
        };
        match profile {
            TubeTriodeProfile::Warm12Ax7 => Self {
                sample_rate_hz,
                drive: 2.8,
                static_bias: -0.14,
                bias_drift_depth: 0.32,
                grid_threshold: 0.08,
                bias_attack_ms: 4.0,
                bias_release_ms: 85.0,
                even_harmonic_amount: 0.65,
                odd_harmonic_amount: 0.45,
                asymmetry_ratio: 0.55,
                pre_aa_cutoff_hz: nyquist_safe,
                post_aa_cutoff_hz: nyquist_safe,
                dc_block_cutoff_hz: 14.0,
                dry_wet_mix: 1.0,
                output_trim_db: 0.0,
                auto_gain_compensate: true,
                link_stereo_bias: true,
            },
            TubeTriodeProfile::Hot12Ax7 => Self {
                sample_rate_hz,
                drive: 6.5,
                static_bias: -0.22,
                bias_drift_depth: 0.55,
                grid_threshold: 0.04,
                bias_attack_ms: 2.0,
                bias_release_ms: 140.0,
                even_harmonic_amount: 0.78,
                odd_harmonic_amount: 0.72,
                asymmetry_ratio: 0.72,
                pre_aa_cutoff_hz: (nyquist_safe * 0.92).max(MIN_AA_CUTOFF_HZ),
                post_aa_cutoff_hz: (nyquist_safe * 0.88).max(MIN_AA_CUTOFF_HZ),
                dc_block_cutoff_hz: 18.0,
                dry_wet_mix: 1.0,
                output_trim_db: 0.0,
                auto_gain_compensate: true,
                link_stereo_bias: true,
            },
            TubeTriodeProfile::CleanTriode => Self {
                sample_rate_hz,
                drive: 1.35,
                static_bias: -0.06,
                bias_drift_depth: 0.12,
                grid_threshold: 0.18,
                bias_attack_ms: 8.0,
                bias_release_ms: 60.0,
                even_harmonic_amount: 0.35,
                odd_harmonic_amount: 0.20,
                asymmetry_ratio: 0.25,
                pre_aa_cutoff_hz: nyquist_safe,
                post_aa_cutoff_hz: nyquist_safe,
                dc_block_cutoff_hz: 10.0,
                dry_wet_mix: 0.75,
                output_trim_db: 0.0,
                auto_gain_compensate: true,
                link_stereo_bias: false,
            },
            TubeTriodeProfile::AsymmetricVintage => Self {
                sample_rate_hz,
                drive: 4.2,
                static_bias: -0.28,
                bias_drift_depth: 0.48,
                grid_threshold: 0.02,
                bias_attack_ms: 3.5,
                bias_release_ms: 160.0,
                even_harmonic_amount: 0.90,
                odd_harmonic_amount: 0.35,
                asymmetry_ratio: 0.85,
                pre_aa_cutoff_hz: (nyquist_safe * 0.85).max(MIN_AA_CUTOFF_HZ),
                post_aa_cutoff_hz: (nyquist_safe * 0.80).max(MIN_AA_CUTOFF_HZ),
                dc_block_cutoff_hz: 16.0,
                dry_wet_mix: 1.0,
                output_trim_db: 0.0,
                auto_gain_compensate: true,
                link_stereo_bias: true,
            },
        }
    }

    pub fn validate(&self) -> Result<(), TubeTriodeError> {
        if !is_in_range(self.sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ) {
            return Err(TubeTriodeError::InvalidSampleRate);
        }
        if !is_in_range(self.drive, MIN_DRIVE, MAX_DRIVE) {
            return Err(TubeTriodeError::InvalidDrive);
        }
        if !is_in_range(self.static_bias, MIN_STATIC_BIAS, MAX_STATIC_BIAS) {
            return Err(TubeTriodeError::InvalidStaticBias);
        }
        if !is_in_range(
            self.bias_drift_depth,
            MIN_BIAS_DRIFT_DEPTH,
            MAX_BIAS_DRIFT_DEPTH,
        ) {
            return Err(TubeTriodeError::InvalidBiasDriftDepth);
        }
        if !is_in_range(self.grid_threshold, MIN_GRID_THRESHOLD, MAX_GRID_THRESHOLD) {
            return Err(TubeTriodeError::InvalidGridThreshold);
        }
        if !is_in_range(self.bias_attack_ms, MIN_ATTACK_MS, MAX_ATTACK_MS) {
            return Err(TubeTriodeError::InvalidAttackMs);
        }
        if !is_in_range(self.bias_release_ms, MIN_RELEASE_MS, MAX_RELEASE_MS) {
            return Err(TubeTriodeError::InvalidReleaseMs);
        }
        if !is_in_range(self.even_harmonic_amount, 0.0, 1.0) {
            return Err(TubeTriodeError::InvalidEvenHarmonicAmount);
        }
        if !is_in_range(self.odd_harmonic_amount, 0.0, 1.0) {
            return Err(TubeTriodeError::InvalidOddHarmonicAmount);
        }
        if !is_in_range(self.asymmetry_ratio, 0.0, 1.0) {
            return Err(TubeTriodeError::InvalidAsymmetryRatio);
        }
        let max_aa = self.sample_rate_hz * 0.49;
        if !is_in_range(self.pre_aa_cutoff_hz, MIN_AA_CUTOFF_HZ, max_aa) {
            return Err(TubeTriodeError::InvalidPreAaCutoffHz);
        }
        if !is_in_range(self.post_aa_cutoff_hz, MIN_AA_CUTOFF_HZ, max_aa) {
            return Err(TubeTriodeError::InvalidPostAaCutoffHz);
        }
        if !is_in_range(self.dc_block_cutoff_hz, MIN_DC_BLOCK_HZ, MAX_DC_BLOCK_HZ) {
            return Err(TubeTriodeError::InvalidDcBlockCutoffHz);
        }
        if !is_in_range(self.dry_wet_mix, 0.0, 1.0) {
            return Err(TubeTriodeError::InvalidDryWetMix);
        }
        if !is_in_range(self.output_trim_db, MIN_OUTPUT_TRIM_DB, MAX_OUTPUT_TRIM_DB) {
            return Err(TubeTriodeError::InvalidOutputTrimDb);
        }
        Ok(())
    }
}

impl Default for TubeTriodeConfig {
    fn default() -> Self {
        Self::from_profile(TubeTriodeProfile::Warm12Ax7, 48_000.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TubeTriodeTelemetry {
    pub processed_samples: u64,
    pub non_finite_input_count: u64,
    pub subnormal_flush_count: u64,
    pub peak_input_abs: f32,
    pub peak_output_abs: f32,
    pub peak_grid_current: f32,
    pub current_bias_shift: f32,
    pub max_bias_drift: f32,
}

impl TubeTriodeTelemetry {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn health_status_text(&self) -> &'static str {
        if self.non_finite_input_count > 0 {
            "运行正常（已拦截并清零异常非有限输入样本）"
        } else if self.subnormal_flush_count > 0 {
            "运行正常（已自动冲刷次正规数状态）"
        } else {
            "运行正常（无异常样本或数值溢出）"
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct DerivedCoefficients {
    attack_coeff: f32,
    release_coeff: f32,
    pre_aa_alpha: f32,
    post_aa_alpha: f32,
    dc_block_pole: f32,
    wet_compensation_gain: f32,
    output_trim_linear: f32,
    dry_gain: f32,
    wet_gain: f32,
}

impl DerivedCoefficients {
    fn from_config(cfg: &TubeTriodeConfig) -> Self {
        let sr = cfg.sample_rate_hz;
        let attack_coeff = time_ms_to_coeff(cfg.bias_attack_ms, sr);
        let release_coeff = time_ms_to_coeff(cfg.bias_release_ms, sr);
        let pre_aa_alpha = cutoff_to_one_pole_alpha(cfg.pre_aa_cutoff_hz, sr);
        let post_aa_alpha = cutoff_to_one_pole_alpha(cfg.post_aa_cutoff_hz, sr);
        let dc_block_pole =
            exp_neg_approx((TAU * cfg.dc_block_cutoff_hz / sr).max(0.0)).clamp(0.85, 0.9999);
        let output_trim_linear = db_to_linear(cfg.output_trim_db);
        let wet_compensation_gain = if cfg.auto_gain_compensate {
            compute_auto_gain_compensation(cfg)
        } else {
            1.0
        };
        let dry_gain = 1.0 - cfg.dry_wet_mix;
        let wet_gain = cfg.dry_wet_mix;
        Self {
            attack_coeff,
            release_coeff,
            pre_aa_alpha,
            post_aa_alpha,
            dc_block_pole,
            wet_compensation_gain,
            output_trim_linear,
            dry_gain,
            wet_gain,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleLowPass {
    state: f32,
}

impl OnePoleLowPass {
    const fn new() -> Self {
        Self { state: 0.0 }
    }

    fn reset(&mut self) {
        self.state = 0.0;
    }

    fn process(&mut self, input: f32, alpha: f32, flush_count: &mut u64) -> f32 {
        let next = self.state + alpha * (input - self.state);
        self.state = flush_state(next, flush_count);
        self.state
    }
}

#[derive(Debug, Clone, Copy)]
struct DcBlocker {
    prev_input: f32,
    prev_output: f32,
}

impl DcBlocker {
    const fn new() -> Self {
        Self {
            prev_input: 0.0,
            prev_output: 0.0,
        }
    }

    fn reset(&mut self) {
        self.prev_input = 0.0;
        self.prev_output = 0.0;
    }

    fn process(&mut self, input: f32, pole: f32, flush_count: &mut u64) -> f32 {
        let out = input - self.prev_input + pole * self.prev_output;
        self.prev_input = flush_state(input, flush_count);
        self.prev_output = flush_state(out, flush_count);
        self.prev_output
    }
}

#[derive(Debug, Clone, Copy)]
struct GridBiasEnvelope {
    envelope: f32,
}

impl GridBiasEnvelope {
    const fn new() -> Self {
        Self { envelope: 0.0 }
    }

    fn reset(&mut self) {
        self.envelope = 0.0;
    }

    fn update(
        &mut self,
        grid_current: f32,
        attack_coeff: f32,
        release_coeff: f32,
        flush_count: &mut u64,
    ) -> f32 {
        let coeff = if grid_current > self.envelope {
            attack_coeff
        } else {
            release_coeff
        };
        let next = self.envelope + coeff * (grid_current - self.envelope);
        self.envelope = flush_state(next.clamp(0.0, 4.0), flush_count);
        self.envelope
    }
}

#[derive(Debug, Clone, Copy)]
pub struct TubeTriodeChannelProcessor {
    config: TubeTriodeConfig,
    coeffs: DerivedCoefficients,
    pre_aa: OnePoleLowPass,
    post_aa: OnePoleLowPass,
    dc_blocker: DcBlocker,
    bias_env: GridBiasEnvelope,
    telemetry: TubeTriodeTelemetry,
}

impl TubeTriodeChannelProcessor {
    pub fn new(config: TubeTriodeConfig) -> Result<Self, TubeTriodeError> {
        config.validate()?;
        let coeffs = DerivedCoefficients::from_config(&config);
        Ok(Self {
            config,
            coeffs,
            pre_aa: OnePoleLowPass::new(),
            post_aa: OnePoleLowPass::new(),
            dc_blocker: DcBlocker::new(),
            bias_env: GridBiasEnvelope::new(),
            telemetry: TubeTriodeTelemetry::default(),
        })
    }

    pub fn from_profile(
        profile: TubeTriodeProfile,
        sample_rate_hz: f32,
    ) -> Result<Self, TubeTriodeError> {
        Self::new(TubeTriodeConfig::from_profile(profile, sample_rate_hz))
    }

    pub fn config(&self) -> TubeTriodeConfig {
        self.config
    }

    pub fn update_config(&mut self, config: TubeTriodeConfig) -> Result<(), TubeTriodeError> {
        config.validate()?;
        self.config = config;
        self.coeffs = DerivedCoefficients::from_config(&config);
        Ok(())
    }

    pub fn reset(&mut self) {
        self.pre_aa.reset();
        self.post_aa.reset();
        self.dc_blocker.reset();
        self.bias_env.reset();
        self.telemetry.reset();
    }

    pub fn telemetry(&self) -> TubeTriodeTelemetry {
        self.telemetry
    }

    pub fn current_bias_envelope(&self) -> f32 {
        self.bias_env.envelope
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        self.process_sample_with_external_bias_shift(input, None)
    }

    pub fn process_block_in_place(&mut self, samples: &mut [f32]) {
        for sample in samples.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }

    fn process_sample_with_external_bias_shift(
        &mut self,
        input: f32,
        external_bias_shift: Option<f32>,
    ) -> f32 {
        let dry = sanitize_input(
            input,
            &mut self.telemetry.non_finite_input_count,
            &mut self.telemetry.subnormal_flush_count,
        );
        self.telemetry.processed_samples = self.telemetry.processed_samples.saturating_add(1);
        let dry_abs = dry.abs();
        if dry_abs > self.telemetry.peak_input_abs {
            self.telemetry.peak_input_abs = dry_abs;
        }

        let pre_filtered = self.pre_aa.process(
            dry,
            self.coeffs.pre_aa_alpha,
            &mut self.telemetry.subnormal_flush_count,
        );
        let driven = pre_filtered * self.config.drive;
        let grid_current = compute_grid_current(driven, self.config.grid_threshold);
        if grid_current > self.telemetry.peak_grid_current {
            self.telemetry.peak_grid_current = grid_current;
        }

        let local_env = self.bias_env.update(
            grid_current,
            self.coeffs.attack_coeff,
            self.coeffs.release_coeff,
            &mut self.telemetry.subnormal_flush_count,
        );

        let bias_shift = match external_bias_shift {
            Some(shift) => shift,
            None => -(self.config.bias_drift_depth * tanh_approx(local_env)),
        };
        self.telemetry.current_bias_shift = bias_shift;
        let shift_abs = bias_shift.abs();
        if shift_abs > self.telemetry.max_bias_drift {
            self.telemetry.max_bias_drift = shift_abs;
        }

        let dynamic_bias = (self.config.static_bias + bias_shift).clamp(-1.25, 1.25);
        let shaped = evaluate_triode_transfer(driven, dynamic_bias, &self.config);
        let dc_removed = self.dc_blocker.process(
            shaped,
            self.coeffs.dc_block_pole,
            &mut self.telemetry.subnormal_flush_count,
        );
        let post_filtered = self.post_aa.process(
            dc_removed,
            self.coeffs.post_aa_alpha,
            &mut self.telemetry.subnormal_flush_count,
        );

        let wet = post_filtered * self.coeffs.wet_compensation_gain;
        let mixed = (dry * self.coeffs.dry_gain + wet * self.coeffs.wet_gain)
            * self.coeffs.output_trim_linear;
        let output = flush_state(
            soft_ceiling_clamp(mixed, OUTPUT_CEILING),
            &mut self.telemetry.subnormal_flush_count,
        );

        let out_abs = output.abs();
        if out_abs > self.telemetry.peak_output_abs {
            self.telemetry.peak_output_abs = out_abs;
        }
        output
    }
}

#[derive(Debug, Clone, Copy)]
pub struct TubeTriodeWaveshaper<const MAX_CHANNELS: usize> {
    channels: [TubeTriodeChannelProcessor; MAX_CHANNELS],
    active_channels: usize,
    linked_bias_env: GridBiasEnvelope,
}

pub type StereoTubeTriodeWaveshaper = TubeTriodeWaveshaper<2>;

impl<const MAX_CHANNELS: usize> TubeTriodeWaveshaper<MAX_CHANNELS> {
    pub fn new(config: TubeTriodeConfig, active_channels: usize) -> Result<Self, TubeTriodeError> {
        if active_channels == 0 || active_channels > MAX_CHANNELS {
            return Err(TubeTriodeError::InvalidChannelCount);
        }
        let template = TubeTriodeChannelProcessor::new(config)?;
        Ok(Self {
            channels: [template; MAX_CHANNELS],
            active_channels,
            linked_bias_env: GridBiasEnvelope::new(),
        })
    }

    pub fn active_channels(&self) -> usize {
        self.active_channels
    }

    pub fn config(&self) -> TubeTriodeConfig {
        self.channels[0].config()
    }

    pub fn update_config(&mut self, config: TubeTriodeConfig) -> Result<(), TubeTriodeError> {
        config.validate()?;
        for ch in 0..self.active_channels {
            self.channels[ch].update_config(config)?;
        }
        Ok(())
    }

    pub fn reset(&mut self) {
        for ch in 0..self.active_channels {
            self.channels[ch].reset();
        }
        self.linked_bias_env.reset();
    }

    pub fn channel_telemetry(
        &self,
        channel_index: usize,
    ) -> Result<TubeTriodeTelemetry, TubeTriodeError> {
        if channel_index >= self.active_channels {
            return Err(TubeTriodeError::InvalidChannelCount);
        }
        Ok(self.channels[channel_index].telemetry())
    }

    pub fn process_frame_in_place(&mut self, frame: &mut [f32]) -> Result<(), TubeTriodeError> {
        if frame.len() != self.active_channels {
            return Err(TubeTriodeError::BufferLengthMismatch);
        }
        let cfg = self.channels[0].config;
        if cfg.link_stereo_bias && self.active_channels > 1 {
            let mut max_grid = 0.0_f32;
            for ch in 0..self.active_channels {
                let raw = frame[ch];
                let clean = if raw.is_finite() {
                    raw.clamp(-INPUT_SANITY_CLAMP, INPUT_SANITY_CLAMP)
                } else {
                    0.0
                };
                let g = compute_grid_current(clean * cfg.drive, cfg.grid_threshold);
                if g > max_grid {
                    max_grid = g;
                }
            }
            let coeffs = self.channels[0].coeffs;
            let mut linked_flush = 0_u64;
            let shared_env = self.linked_bias_env.update(
                max_grid,
                coeffs.attack_coeff,
                coeffs.release_coeff,
                &mut linked_flush,
            );
            let shared_shift = -(cfg.bias_drift_depth * tanh_approx(shared_env));
            for ch in 0..self.active_channels {
                frame[ch] = self.channels[ch]
                    .process_sample_with_external_bias_shift(frame[ch], Some(shared_shift));
            }
        } else {
            for ch in 0..self.active_channels {
                frame[ch] = self.channels[ch].process_sample(frame[ch]);
            }
        }
        Ok(())
    }

    pub fn process_interleaved_in_place(
        &mut self,
        interleaved: &mut [f32],
    ) -> Result<(), TubeTriodeError> {
        if !interleaved.len().is_multiple_of(self.active_channels) {
            return Err(TubeTriodeError::BufferLengthMismatch);
        }
        for frame in interleaved.chunks_exact_mut(self.active_channels) {
            self.process_frame_in_place(frame)?;
        }
        Ok(())
    }
}

impl StereoTubeTriodeWaveshaper {
    pub fn process_stereo_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), TubeTriodeError> {
        if left.len() != right.len() || self.active_channels < 2 {
            return Err(TubeTriodeError::BufferLengthMismatch);
        }
        for idx in 0..left.len() {
            let mut frame = [left[idx], right[idx]];
            self.process_frame_in_place(&mut frame)?;
            left[idx] = frame[0];
            right[idx] = frame[1];
        }
        Ok(())
    }
}

fn is_in_range(value: f32, min: f32, max: f32) -> bool {
    value.is_finite() && value >= min && value <= max
}

fn sanitize_input(value: f32, non_finite_count: &mut u64, flush_count: &mut u64) -> f32 {
    if !value.is_finite() {
        *non_finite_count = non_finite_count.saturating_add(1);
        return 0.0;
    }
    let clamped = value.clamp(-INPUT_SANITY_CLAMP, INPUT_SANITY_CLAMP);
    flush_state(clamped, flush_count)
}

fn flush_state(value: f32, flush_count: &mut u64) -> f32 {
    if !value.is_finite() {
        *flush_count = flush_count.saturating_add(1);
        return 0.0;
    }
    if value != 0.0 && (value.is_subnormal() || value.abs() < DENORMAL_THRESHOLD) {
        *flush_count = flush_count.saturating_add(1);
        return 0.0;
    }
    value
}

fn compute_grid_current(driven: f32, grid_threshold: f32) -> f32 {
    let excess = driven - grid_threshold;
    if excess > 0.0 {
        excess / (1.0 + 0.35 * excess)
    } else {
        0.0
    }
}

fn triode_curve_raw(v: f32, asymmetry_ratio: f32, even_amt: f32, odd_amt: f32) -> f32 {
    let asym_pos = 1.0 + 0.65 * asymmetry_ratio;
    let asym_neg = 1.0 - 0.35 * asymmetry_ratio;
    let shaped_odd = if v >= 0.0 {
        tanh_approx(v * asym_pos) / asym_pos
    } else {
        tanh_approx(v * asym_neg) / asym_neg
    };
    let soft_v = tanh_approx(v * 0.75);
    let quadratic_even = 0.42 * soft_v * soft_v;
    let odd_blend = odd_amt * shaped_odd + (1.0 - odd_amt) * (v / (1.0 + 0.12 * v.abs()));
    odd_blend + even_amt * quadratic_even
}

fn evaluate_triode_transfer(driven: f32, dynamic_bias: f32, cfg: &TubeTriodeConfig) -> f32 {
    let resting = triode_curve_raw(
        dynamic_bias,
        cfg.asymmetry_ratio,
        cfg.even_harmonic_amount,
        cfg.odd_harmonic_amount,
    );
    let active = triode_curve_raw(
        driven + dynamic_bias,
        cfg.asymmetry_ratio,
        cfg.even_harmonic_amount,
        cfg.odd_harmonic_amount,
    );
    active - resting
}

fn compute_auto_gain_compensation(cfg: &TubeTriodeConfig) -> f32 {
    let probe = 0.25_f32;
    let pos = evaluate_triode_transfer(probe * cfg.drive, cfg.static_bias, cfg);
    let neg = evaluate_triode_transfer(-probe * cfg.drive, cfg.static_bias, cfg);
    let span = 0.5 * (pos - neg).abs();
    if span > 0.02 {
        (probe / span).clamp(0.15, 2.5)
    } else {
        1.0
    }
}

fn soft_ceiling_clamp(value: f32, ceiling: f32) -> f32 {
    if value.abs() <= ceiling * 0.75 {
        value
    } else {
        ceiling * tanh_approx(value / ceiling)
    }
}

fn time_ms_to_coeff(time_ms: f32, sample_rate_hz: f32) -> f32 {
    let tau_samples = (time_ms * 0.001 * sample_rate_hz).max(1.0);
    (1.0 - exp_neg_approx(1.0 / tau_samples)).clamp(0.000_05, 1.0)
}

fn cutoff_to_one_pole_alpha(cutoff_hz: f32, sample_rate_hz: f32) -> f32 {
    let omega = (TAU * cutoff_hz / sample_rate_hz).max(0.0);
    (1.0 - exp_neg_approx(omega)).clamp(0.000_1, 0.999_9)
}

pub(crate) fn tanh_approx(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    if x > 4.5 {
        return 1.0;
    }
    if x < -4.5 {
        return -1.0;
    }
    let x2 = x * x;
    let num = x * (135_135.0 + x2 * (17_325.0 + x2 * (378.0 + x2)));
    let den = 135_135.0 + x2 * (62_370.0 + x2 * (3_150.0 + 28.0 * x2));
    (num / den).clamp(-1.0, 1.0)
}

pub(crate) fn exp_approx(x: f32) -> f32 {
    if !x.is_finite() {
        return 1.0;
    }
    let clamped = x.clamp(-80.0, 80.0);
    let scaled = clamped * INV_LN_2;
    let k = if scaled >= 0.0 {
        (scaled + 0.5) as i32
    } else {
        (scaled - 0.5) as i32
    };
    let r = clamped - (k as f32) * LN_2;
    let r2 = r * r;
    let r3 = r2 * r;
    let r4 = r2 * r2;
    let r5 = r4 * r;
    let poly = 1.0 + r + 0.5 * r2 + (1.0 / 6.0) * r3 + (1.0 / 24.0) * r4 + (1.0 / 120.0) * r5;
    let exp_bits = ((k + 127).clamp(1, 254) as u32) << 23;
    let pow2 = f32::from_bits(exp_bits);
    poly * pow2
}

pub(crate) fn exp_neg_approx(x: f32) -> f32 {
    exp_approx(-x.abs())
}

pub(crate) fn db_to_linear(db: f32) -> f32 {
    exp_approx(db * LN_10_OVER_20)
}

#[cfg(test)]
mod tests;
