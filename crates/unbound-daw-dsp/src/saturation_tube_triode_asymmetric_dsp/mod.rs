#![cfg_attr(not(test), no_std)]

use core::fmt;

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_DRIVE_DB: f32 = 0.0;
const MAX_DRIVE_DB: f32 = 36.0;
const MIN_CATHODE_BIAS: f32 = -0.8;
const MAX_CATHODE_BIAS: f32 = 0.8;
const MIN_SAG_ATTACK_MS: f32 = 0.5;
const MAX_SAG_ATTACK_MS: f32 = 200.0;
const MIN_SAG_RELEASE_MS: f32 = 5.0;
const MAX_SAG_RELEASE_MS: f32 = 2_000.0;
const MIN_DC_BLOCKER_HZ: f32 = 5.0;
const MAX_DC_BLOCKER_HZ: f32 = 80.0;
const MIN_OUTPUT_GAIN_DB: f32 = -24.0;
const MAX_OUTPUT_GAIN_DB: f32 = 24.0;
const FIXED_CHUNK_CAPACITY: usize = 64;

const PI_F64: f64 = 3.141_592_653_589_793;
const TAU_F64: f64 = 6.283_185_307_179_586;
const HALF_PI_F64: f64 = 1.570_796_326_794_896_6;
const LN_2_F64: f64 = 0.693_147_180_559_945_3;
const LN_10_F64: f64 = 2.302_585_092_994_046;

const HB_C1: f32 = 0.311_98;
const HB_C3: f32 = -0.082_56;
const HB_C5: f32 = 0.025_61;
const HB_C7: f32 = -0.005_03;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OversamplingFactor {
    X1,
    X2,
    X4,
}

impl OversamplingFactor {
    pub fn multiplier(self) -> usize {
        match self {
            Self::X1 => 1,
            Self::X2 => 2,
            Self::X4 => 4,
        }
    }

    pub fn latency_samples(self) -> usize {
        match self {
            Self::X1 => 0,
            Self::X2 => 7,
            Self::X4 => 10,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TriodeSaturationError {
    InvalidSampleRate { value: f32 },
    InvalidDriveDb { value: f32 },
    InvalidCathodeBias { value: f32 },
    InvalidGridConduction { value: f32 },
    InvalidPlateCutoffSoftness { value: f32 },
    InvalidEvenOddBalance { value: f32 },
    InvalidSagAmount { value: f32 },
    InvalidSagAttackMs { value: f32 },
    InvalidSagReleaseMs { value: f32 },
    InvalidDcBlockerHz { value: f32 },
    InvalidOutputGainDb { value: f32 },
    InvalidDryWetMix { value: f32 },
    InvalidStereoSagLink { value: f32 },
    EmptyAudioBuffer,
    BufferLengthMismatch { expected: usize, actual: usize },
    InvalidFundamentalFrequency { value: f32 },
    InsufficientAnalysisSamples { actual: usize, minimum: usize },
}

impl fmt::Display for TriodeSaturationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { value } => {
                write!(
                    f,
                    "采样率超出允许范围（需在 8000 至 384000 赫兹之间）：{}",
                    value
                )
            }
            Self::InvalidDriveDb { value } => {
                write!(
                    f,
                    "驱动增益超出允许范围（需在 0 至 36 分贝之间）：{}",
                    value
                )
            }
            Self::InvalidCathodeBias { value } => {
                write!(
                    f,
                    "阴极偏置超出允许范围（需在 -0.8 至 0.8 之间）：{}",
                    value
                )
            }
            Self::InvalidGridConduction { value } => {
                write!(f, "栅极导通强度超出允许范围（需在 0 至 1 之间）：{}", value)
            }
            Self::InvalidPlateCutoffSoftness { value } => {
                write!(
                    f,
                    "屏极截止柔和度超出允许范围（需在 0 至 1 之间）：{}",
                    value
                )
            }
            Self::InvalidEvenOddBalance { value } => {
                write!(
                    f,
                    "偶次与奇次谐波比例超出允许范围（需在 0 至 1 之间）：{}",
                    value
                )
            }
            Self::InvalidSagAmount { value } => {
                write!(
                    f,
                    "动态偏置漂移深度超出允许范围（需在 0 至 1 之间）：{}",
                    value
                )
            }
            Self::InvalidSagAttackMs { value } => {
                write!(
                    f,
                    "动态偏置漂移起音时间超出允许范围（需在 0.5 至 200 毫秒之间）：{}",
                    value
                )
            }
            Self::InvalidSagReleaseMs { value } => {
                write!(
                    f,
                    "动态偏置漂移释放时间超出允许范围（需在 5 至 2000 毫秒之间）：{}",
                    value
                )
            }
            Self::InvalidDcBlockerHz { value } => {
                write!(
                    f,
                    "去直流阻断截止频率超出允许范围（需在 5 至 80 赫兹之间）：{}",
                    value
                )
            }
            Self::InvalidOutputGainDb { value } => {
                write!(
                    f,
                    "输出补偿增益超出允许范围（需在 -24 至 24 分贝之间）：{}",
                    value
                )
            }
            Self::InvalidDryWetMix { value } => {
                write!(f, "干湿混合比例超出允许范围（需在 0 至 1 之间）：{}", value)
            }
            Self::InvalidStereoSagLink { value } => {
                write!(
                    f,
                    "立体声偏置漂移联动系数超出允许范围（需在 0 至 1 之间）：{}",
                    value
                )
            }
            Self::EmptyAudioBuffer => write!(f, "音频处理缓冲区不能为空"),
            Self::BufferLengthMismatch { expected, actual } => {
                write!(
                    f,
                    "音频输入与输出缓冲区长度不一致：期望 {} 个采样，实际 {} 个采样",
                    expected, actual
                )
            }
            Self::InvalidFundamentalFrequency { value } => {
                write!(
                    f,
                    "基频超出可分析范围（需大于 0 且低于奈奎斯特频率的五分之一）：{}",
                    value
                )
            }
            Self::InsufficientAnalysisSamples { actual, minimum } => {
                write!(
                    f,
                    "谐波分析采样点数不足：当前 {} 点，至少需要 {} 点",
                    actual, minimum
                )
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TubeTriodeConfig {
    pub sample_rate_hz: f32,
    pub drive_db: f32,
    pub cathode_bias: f32,
    pub grid_conduction: f32,
    pub plate_cutoff_softness: f32,
    pub even_odd_balance: f32,
    pub sag_amount: f32,
    pub sag_attack_ms: f32,
    pub sag_release_ms: f32,
    pub dc_blocker_hz: f32,
    pub oversampling: OversamplingFactor,
    pub output_gain_db: f32,
    pub auto_gain_comp: bool,
    pub dry_wet_mix: f32,
}

impl Default for TubeTriodeConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            drive_db: 12.0,
            cathode_bias: 0.18,
            grid_conduction: 0.65,
            plate_cutoff_softness: 0.55,
            even_odd_balance: 0.72,
            sag_amount: 0.35,
            sag_attack_ms: 8.0,
            sag_release_ms: 120.0,
            dc_blocker_hz: 20.0,
            oversampling: OversamplingFactor::X2,
            output_gain_db: 0.0,
            auto_gain_comp: true,
            dry_wet_mix: 1.0,
        }
    }
}

impl TubeTriodeConfig {
    pub fn validate(&self) -> Result<(), TriodeSaturationError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(TriodeSaturationError::InvalidSampleRate {
                value: self.sample_rate_hz,
            });
        }
        if !self.drive_db.is_finite()
            || self.drive_db < MIN_DRIVE_DB
            || self.drive_db > MAX_DRIVE_DB
        {
            return Err(TriodeSaturationError::InvalidDriveDb {
                value: self.drive_db,
            });
        }
        if !self.cathode_bias.is_finite()
            || self.cathode_bias < MIN_CATHODE_BIAS
            || self.cathode_bias > MAX_CATHODE_BIAS
        {
            return Err(TriodeSaturationError::InvalidCathodeBias {
                value: self.cathode_bias,
            });
        }
        if !self.grid_conduction.is_finite()
            || self.grid_conduction < 0.0
            || self.grid_conduction > 1.0
        {
            return Err(TriodeSaturationError::InvalidGridConduction {
                value: self.grid_conduction,
            });
        }
        if !self.plate_cutoff_softness.is_finite()
            || self.plate_cutoff_softness < 0.0
            || self.plate_cutoff_softness > 1.0
        {
            return Err(TriodeSaturationError::InvalidPlateCutoffSoftness {
                value: self.plate_cutoff_softness,
            });
        }
        if !self.even_odd_balance.is_finite()
            || self.even_odd_balance < 0.0
            || self.even_odd_balance > 1.0
        {
            return Err(TriodeSaturationError::InvalidEvenOddBalance {
                value: self.even_odd_balance,
            });
        }
        if !self.sag_amount.is_finite() || self.sag_amount < 0.0 || self.sag_amount > 1.0 {
            return Err(TriodeSaturationError::InvalidSagAmount {
                value: self.sag_amount,
            });
        }
        if !self.sag_attack_ms.is_finite()
            || self.sag_attack_ms < MIN_SAG_ATTACK_MS
            || self.sag_attack_ms > MAX_SAG_ATTACK_MS
        {
            return Err(TriodeSaturationError::InvalidSagAttackMs {
                value: self.sag_attack_ms,
            });
        }
        if !self.sag_release_ms.is_finite()
            || self.sag_release_ms < MIN_SAG_RELEASE_MS
            || self.sag_release_ms > MAX_SAG_RELEASE_MS
        {
            return Err(TriodeSaturationError::InvalidSagReleaseMs {
                value: self.sag_release_ms,
            });
        }
        if !self.dc_blocker_hz.is_finite()
            || self.dc_blocker_hz < MIN_DC_BLOCKER_HZ
            || self.dc_blocker_hz > MAX_DC_BLOCKER_HZ
        {
            return Err(TriodeSaturationError::InvalidDcBlockerHz {
                value: self.dc_blocker_hz,
            });
        }
        if !self.output_gain_db.is_finite()
            || self.output_gain_db < MIN_OUTPUT_GAIN_DB
            || self.output_gain_db > MAX_OUTPUT_GAIN_DB
        {
            return Err(TriodeSaturationError::InvalidOutputGainDb {
                value: self.output_gain_db,
            });
        }
        if !self.dry_wet_mix.is_finite() || self.dry_wet_mix < 0.0 || self.dry_wet_mix > 1.0 {
            return Err(TriodeSaturationError::InvalidDryWetMix {
                value: self.dry_wet_mix,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlockProcessingMetrics {
    pub processed_samples: usize,
    pub input_peak: f32,
    pub output_peak: f32,
    pub input_rms: f32,
    pub output_rms: f32,
    pub output_dc_mean: f32,
    pub max_bias_sag_shift: f32,
    pub positive_peak: f32,
    pub negative_peak: f32,
    pub asymmetry_index: f32,
    pub estimated_nonlinear_distortion: f32,
    pub non_finite_sanitized_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HarmonicAnalysisReport {
    pub fundamental_magnitude: f32,
    pub harmonic_2_magnitude: f32,
    pub harmonic_3_magnitude: f32,
    pub harmonic_4_magnitude: f32,
    pub harmonic_5_magnitude: f32,
    pub dc_component: f32,
    pub thd_ratio: f32,
    pub thd_percent: f32,
    pub even_harmonic_rms: f32,
    pub odd_harmonic_rms: f32,
    pub even_to_odd_ratio: f32,
}

#[derive(Debug, Clone, Copy)]
struct DcBlocker {
    prev_in: f32,
    prev_out: f32,
    pole: f32,
}

impl DcBlocker {
    fn new(cutoff_hz: f32, sample_rate_hz: f32) -> Self {
        let pole = compute_dc_pole(cutoff_hz, sample_rate_hz);
        Self {
            prev_in: 0.0,
            prev_out: 0.0,
            pole,
        }
    }

    fn update(&mut self, cutoff_hz: f32, sample_rate_hz: f32) {
        self.pole = compute_dc_pole(cutoff_hz, sample_rate_hz);
    }

    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }

    fn process(&mut self, input: f32) -> f32 {
        let out = input - self.prev_in + self.pole * self.prev_out;
        let out = flush_subnormal(out);
        self.prev_in = input;
        self.prev_out = out;
        out
    }
}

#[derive(Debug, Clone, Copy)]
struct HalfBandStage {
    up_history: [f32; 8],
    down_even: [f32; 8],
    down_odd: [f32; 8],
}

impl HalfBandStage {
    fn new() -> Self {
        Self {
            up_history: [0.0; 8],
            down_even: [0.0; 8],
            down_odd: [0.0; 8],
        }
    }

    fn reset(&mut self) {
        self.up_history = [0.0; 8];
        self.down_even = [0.0; 8];
        self.down_odd = [0.0; 8];
    }

    fn upsample_2x(&mut self, input: f32) -> [f32; 2] {
        let mut idx = 7;
        while idx > 0 {
            self.up_history[idx] = self.up_history[idx - 1];
            idx -= 1;
        }
        self.up_history[0] = input;

        let even_out = self.up_history[3];
        let odd_sum = HB_C1 * (self.up_history[3] + self.up_history[4])
            + HB_C3 * (self.up_history[2] + self.up_history[5])
            + HB_C5 * (self.up_history[1] + self.up_history[6])
            + HB_C7 * (self.up_history[0] + self.up_history[7]);
        let odd_out = 2.0 * odd_sum;

        [even_out, odd_out]
    }

    fn downsample_2x(&mut self, pair: [f32; 2]) -> f32 {
        let mut idx = 7;
        while idx > 0 {
            self.down_even[idx] = self.down_even[idx - 1];
            self.down_odd[idx] = self.down_odd[idx - 1];
            idx -= 1;
        }
        self.down_even[0] = pair[0];
        self.down_odd[0] = pair[1];

        let center = 0.5 * self.down_even[3];
        let odd_part = HB_C1 * (self.down_odd[3] + self.down_odd[4])
            + HB_C3 * (self.down_odd[2] + self.down_odd[5])
            + HB_C5 * (self.down_odd[1] + self.down_odd[6])
            + HB_C7 * (self.down_odd[0] + self.down_odd[7]);
        flush_subnormal(center + odd_part)
    }
}

#[derive(Debug, Clone, Copy)]
struct BiasSagEnvelope {
    envelope: f32,
    attack_coeff: f32,
    release_coeff: f32,
}

impl BiasSagEnvelope {
    fn new(attack_ms: f32, release_ms: f32, sample_rate_hz: f32) -> Self {
        Self {
            envelope: 0.0,
            attack_coeff: time_ms_to_coeff(attack_ms, sample_rate_hz),
            release_coeff: time_ms_to_coeff(release_ms, sample_rate_hz),
        }
    }

    fn update(&mut self, attack_ms: f32, release_ms: f32, sample_rate_hz: f32) {
        self.attack_coeff = time_ms_to_coeff(attack_ms, sample_rate_hz);
        self.release_coeff = time_ms_to_coeff(release_ms, sample_rate_hz);
    }

    fn reset(&mut self) {
        self.envelope = 0.0;
    }

    fn advance(&mut self, level: f32) -> f32 {
        let clamped = clamp_f32(level, 0.0, 4.0);
        let coeff = if clamped > self.envelope {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.envelope = flush_subnormal(self.envelope + coeff * (clamped - self.envelope));
        self.envelope
    }
}

#[derive(Debug, Clone, Copy)]
pub struct TubeTriodeSaturator {
    config: TubeTriodeConfig,
    drive_linear: f32,
    output_gain_linear: f32,
    auto_comp_linear: f32,
    sag_env: BiasSagEnvelope,
    dc_blocker: DcBlocker,
    os_stage_1: HalfBandStage,
    os_stage_2: HalfBandStage,
    last_bias_sag_shift: f32,
    last_effective_bias: f32,
}

impl TubeTriodeSaturator {
    pub fn new(config: TubeTriodeConfig) -> Result<Self, TriodeSaturationError> {
        config.validate()?;
        let drive_linear = db_to_linear(config.drive_db);
        let output_gain_linear = db_to_linear(config.output_gain_db);
        let auto_comp_linear = compute_auto_comp(drive_linear, config.auto_gain_comp);
        let sag_env = BiasSagEnvelope::new(
            config.sag_attack_ms,
            config.sag_release_ms,
            config.sample_rate_hz,
        );
        let dc_blocker = DcBlocker::new(config.dc_blocker_hz, config.sample_rate_hz);

        Ok(Self {
            config,
            drive_linear,
            output_gain_linear,
            auto_comp_linear,
            sag_env,
            dc_blocker,
            os_stage_1: HalfBandStage::new(),
            os_stage_2: HalfBandStage::new(),
            last_bias_sag_shift: 0.0,
            last_effective_bias: config.cathode_bias,
        })
    }

    pub fn config(&self) -> TubeTriodeConfig {
        self.config
    }

    pub fn update_config(&mut self, config: TubeTriodeConfig) -> Result<(), TriodeSaturationError> {
        config.validate()?;
        self.config = config;
        self.drive_linear = db_to_linear(config.drive_db);
        self.output_gain_linear = db_to_linear(config.output_gain_db);
        self.auto_comp_linear = compute_auto_comp(self.drive_linear, config.auto_gain_comp);
        self.sag_env.update(
            config.sag_attack_ms,
            config.sag_release_ms,
            config.sample_rate_hz,
        );
        self.dc_blocker
            .update(config.dc_blocker_hz, config.sample_rate_hz);
        Ok(())
    }

    pub fn reset(&mut self) {
        self.sag_env.reset();
        self.dc_blocker.reset();
        self.os_stage_1.reset();
        self.os_stage_2.reset();
        self.last_bias_sag_shift = 0.0;
        self.last_effective_bias = self.config.cathode_bias;
    }

    pub fn latency_samples(&self) -> usize {
        self.config.oversampling.latency_samples()
    }

    pub fn current_bias_sag_shift(&self) -> f32 {
        self.last_bias_sag_shift
    }

    pub fn current_effective_bias(&self) -> f32 {
        self.last_effective_bias
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        let (sanitized, _) = sanitize_sample(input);
        let env = self.sag_env.advance(abs_f32(sanitized));
        self.process_sanitized_with_sag_envelope(sanitized, env)
    }

    fn process_sanitized_with_sag_envelope(&mut self, dry: f32, sag_envelope: f32) -> f32 {
        let sag_shift = clamp_f32(self.config.sag_amount * sag_envelope * 0.48, 0.0, 0.75);
        let effective_bias = clamp_f32(self.config.cathode_bias - sag_shift, -0.95, 0.95);
        let sag_headroom_scale = 1.0 / (1.0 + 0.32 * self.config.sag_amount * sag_envelope);

        self.last_bias_sag_shift = sag_shift;
        self.last_effective_bias = effective_bias;

        let driven = dry * self.drive_linear;
        let shaped = match self.config.oversampling {
            OversamplingFactor::X1 => self.shape_single(driven, effective_bias, sag_headroom_scale),
            OversamplingFactor::X2 => {
                let up = self.os_stage_1.upsample_2x(driven);
                let s0 = self.shape_single(up[0], effective_bias, sag_headroom_scale);
                let s1 = self.shape_single(up[1], effective_bias, sag_headroom_scale);
                self.os_stage_1.downsample_2x([s0, s1])
            }
            OversamplingFactor::X4 => {
                let up1 = self.os_stage_1.upsample_2x(driven);
                let up2_a = self.os_stage_2.upsample_2x(up1[0]);
                let p0 = self.shape_single(up2_a[0], effective_bias, sag_headroom_scale);
                let p1 = self.shape_single(up2_a[1], effective_bias, sag_headroom_scale);
                let dn2_a = self.os_stage_2.downsample_2x([p0, p1]);

                let up2_b = self.os_stage_2.upsample_2x(up1[1]);
                let p2 = self.shape_single(up2_b[0], effective_bias, sag_headroom_scale);
                let p3 = self.shape_single(up2_b[1], effective_bias, sag_headroom_scale);
                let dn2_b = self.os_stage_2.downsample_2x([p2, p3]);

                self.os_stage_1.downsample_2x([dn2_a, dn2_b])
            }
        };

        let dc_free = self.dc_blocker.process(shaped);
        let wet = dc_free * self.auto_comp_linear * self.output_gain_linear;
        let mix = self.config.dry_wet_mix;
        let out = dry * (1.0 - mix) + wet * mix;
        if out.is_finite() {
            flush_subnormal(out)
        } else {
            0.0
        }
    }

    fn shape_single(&self, driven: f32, effective_bias: f32, sag_headroom_scale: f32) -> f32 {
        evaluate_triode_transfer(
            driven,
            effective_bias,
            self.config.grid_conduction,
            self.config.plate_cutoff_softness,
            self.config.even_odd_balance,
            sag_headroom_scale,
        )
    }

    pub fn process_block_in_place(
        &mut self,
        buffer: &mut [f32],
    ) -> Result<BlockProcessingMetrics, TriodeSaturationError> {
        if buffer.is_empty() {
            return Err(TriodeSaturationError::EmptyAudioBuffer);
        }

        let mut acc = MetricsAccumulator::new();
        let mut scratch = [0.0_f32; FIXED_CHUNK_CAPACITY];
        let mut offset = 0;

        while offset < buffer.len() {
            let remaining = buffer.len() - offset;
            let chunk_len = if remaining < FIXED_CHUNK_CAPACITY {
                remaining
            } else {
                FIXED_CHUNK_CAPACITY
            };

            let mut i = 0;
            while i < chunk_len {
                scratch[i] = buffer[offset + i];
                i += 1;
            }

            let mut j = 0;
            while j < chunk_len {
                let raw_in = scratch[j];
                let (sanitized, was_sanitized) = sanitize_sample(raw_in);
                let env = self.sag_env.advance(abs_f32(sanitized));
                let out = self.process_sanitized_with_sag_envelope(sanitized, env);
                buffer[offset + j] = out;
                acc.record(sanitized, out, self.last_bias_sag_shift, was_sanitized);
                j += 1;
            }

            offset += chunk_len;
        }

        Ok(acc.finalize())
    }

    pub fn process_block(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<BlockProcessingMetrics, TriodeSaturationError> {
        if input.is_empty() {
            return Err(TriodeSaturationError::EmptyAudioBuffer);
        }
        if input.len() != output.len() {
            return Err(TriodeSaturationError::BufferLengthMismatch {
                expected: input.len(),
                actual: output.len(),
            });
        }

        let mut acc = MetricsAccumulator::new();
        let mut i = 0;
        while i < input.len() {
            let (sanitized, was_sanitized) = sanitize_sample(input[i]);
            let env = self.sag_env.advance(abs_f32(sanitized));
            let out = self.process_sanitized_with_sag_envelope(sanitized, env);
            output[i] = out;
            acc.record(sanitized, out, self.last_bias_sag_shift, was_sanitized);
            i += 1;
        }

        Ok(acc.finalize())
    }
}

#[derive(Debug, Clone, Copy)]
pub struct StereoTubeTriodeSaturator {
    left: TubeTriodeSaturator,
    right: TubeTriodeSaturator,
    stereo_sag_link: f32,
}

impl StereoTubeTriodeSaturator {
    pub fn new(
        config: TubeTriodeConfig,
        stereo_sag_link: f32,
    ) -> Result<Self, TriodeSaturationError> {
        if !stereo_sag_link.is_finite() || stereo_sag_link < 0.0 || stereo_sag_link > 1.0 {
            return Err(TriodeSaturationError::InvalidStereoSagLink {
                value: stereo_sag_link,
            });
        }
        let left = TubeTriodeSaturator::new(config)?;
        let right = TubeTriodeSaturator::new(config)?;
        Ok(Self {
            left,
            right,
            stereo_sag_link,
        })
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    pub fn left_bias_sag_shift(&self) -> f32 {
        self.left.current_bias_sag_shift()
    }

    pub fn right_bias_sag_shift(&self) -> f32 {
        self.right.current_bias_sag_shift()
    }

    pub fn process_frame(&mut self, left_in: f32, right_in: f32) -> (f32, f32) {
        let (l_clean, _) = sanitize_sample(left_in);
        let (r_clean, _) = sanitize_sample(right_in);
        let l_abs = abs_f32(l_clean);
        let r_abs = abs_f32(r_clean);
        let linked_level = if l_abs > r_abs { l_abs } else { r_abs };

        let l_det = l_abs * (1.0 - self.stereo_sag_link) + linked_level * self.stereo_sag_link;
        let r_det = r_abs * (1.0 - self.stereo_sag_link) + linked_level * self.stereo_sag_link;

        let l_env = self.left.sag_env.advance(l_det);
        let r_env = self.right.sag_env.advance(r_det);

        let l_out = self
            .left
            .process_sanitized_with_sag_envelope(l_clean, l_env);
        let r_out = self
            .right
            .process_sanitized_with_sag_envelope(r_clean, r_env);
        (l_out, r_out)
    }

    pub fn process_stereo_block(
        &mut self,
        left_buf: &mut [f32],
        right_buf: &mut [f32],
    ) -> Result<(BlockProcessingMetrics, BlockProcessingMetrics), TriodeSaturationError> {
        if left_buf.is_empty() {
            return Err(TriodeSaturationError::EmptyAudioBuffer);
        }
        if left_buf.len() != right_buf.len() {
            return Err(TriodeSaturationError::BufferLengthMismatch {
                expected: left_buf.len(),
                actual: right_buf.len(),
            });
        }

        let mut left_acc = MetricsAccumulator::new();
        let mut right_acc = MetricsAccumulator::new();
        let mut i = 0;
        while i < left_buf.len() {
            let (l_clean, l_san) = sanitize_sample(left_buf[i]);
            let (r_clean, r_san) = sanitize_sample(right_buf[i]);
            let l_abs = abs_f32(l_clean);
            let r_abs = abs_f32(r_clean);
            let linked_level = if l_abs > r_abs { l_abs } else { r_abs };

            let l_det = l_abs * (1.0 - self.stereo_sag_link) + linked_level * self.stereo_sag_link;
            let r_det = r_abs * (1.0 - self.stereo_sag_link) + linked_level * self.stereo_sag_link;

            let l_env = self.left.sag_env.advance(l_det);
            let r_env = self.right.sag_env.advance(r_det);

            let l_out = self
                .left
                .process_sanitized_with_sag_envelope(l_clean, l_env);
            let r_out = self
                .right
                .process_sanitized_with_sag_envelope(r_clean, r_env);

            left_buf[i] = l_out;
            right_buf[i] = r_out;

            left_acc.record(l_clean, l_out, self.left.last_bias_sag_shift, l_san);
            right_acc.record(r_clean, r_out, self.right.last_bias_sag_shift, r_san);
            i += 1;
        }

        Ok((left_acc.finalize(), right_acc.finalize()))
    }
}

pub fn evaluate_triode_transfer(
    driven_sample: f32,
    effective_bias: f32,
    grid_conduction: f32,
    plate_cutoff_softness: f32,
    even_odd_balance: f32,
    sag_headroom_scale: f32,
) -> f32 {
    let pos_k = 1.0 + 1.85 * clamp_f32(grid_conduction, 0.0, 1.0);
    let neg_k = 0.52 + 0.88 * (1.0 - clamp_f32(plate_cutoff_softness, 0.0, 1.0));
    let sym_k = 0.5 * (pos_k + neg_k);

    let quiescent = raw_asymmetric_curve(effective_bias, pos_k, neg_k);
    let asym_val = raw_asymmetric_curve(driven_sample + effective_bias, pos_k, neg_k) - quiescent;
    let sym_val = tanh_f32(driven_sample * sym_k) / sym_k;

    let balance = clamp_f32(even_odd_balance, 0.0, 1.0);
    let blended = sym_val * (1.0 - balance) + asym_val * balance;
    flush_subnormal(blended * sag_headroom_scale)
}

pub fn estimate_harmonic_distortion(
    samples: &[f32],
    sample_rate_hz: f32,
    fundamental_hz: f32,
) -> Result<HarmonicAnalysisReport, TriodeSaturationError> {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(TriodeSaturationError::InvalidSampleRate {
            value: sample_rate_hz,
        });
    }
    if !fundamental_hz.is_finite()
        || fundamental_hz <= 0.0
        || fundamental_hz >= sample_rate_hz * 0.2
    {
        return Err(TriodeSaturationError::InvalidFundamentalFrequency {
            value: fundamental_hz,
        });
    }
    let min_samples = 32;
    if samples.len() < min_samples {
        return Err(TriodeSaturationError::InsufficientAnalysisSamples {
            actual: samples.len(),
            minimum: min_samples,
        });
    }

    let n_f64 = samples.len() as f64;
    let mut sum_dc = 0.0_f64;
    let mut i = 0;
    while i < samples.len() {
        let (s, _) = sanitize_sample(samples[i]);
        sum_dc += s as f64;
        i += 1;
    }
    let dc_component = (sum_dc / n_f64) as f32;

    let h1 = measure_tone_magnitude(samples, sample_rate_hz as f64, fundamental_hz as f64);
    let h2 = measure_tone_magnitude(samples, sample_rate_hz as f64, fundamental_hz as f64 * 2.0);
    let h3 = measure_tone_magnitude(samples, sample_rate_hz as f64, fundamental_hz as f64 * 3.0);
    let h4 = measure_tone_magnitude(samples, sample_rate_hz as f64, fundamental_hz as f64 * 4.0);
    let h5 = measure_tone_magnitude(samples, sample_rate_hz as f64, fundamental_hz as f64 * 5.0);

    let even_rms = sqrt_f64(h2 * h2 + h4 * h4);
    let odd_rms = sqrt_f64(h3 * h3 + h5 * h5);
    let total_harmonic_rms = sqrt_f64(h2 * h2 + h3 * h3 + h4 * h4 + h5 * h5);

    let thd_ratio = if h1 > 1.0e-9 {
        (total_harmonic_rms / h1) as f32
    } else {
        0.0
    };
    let even_to_odd_ratio = if odd_rms > 1.0e-9 {
        (even_rms / odd_rms) as f32
    } else if even_rms > 1.0e-9 {
        1.0e6
    } else {
        0.0
    };

    Ok(HarmonicAnalysisReport {
        fundamental_magnitude: h1 as f32,
        harmonic_2_magnitude: h2 as f32,
        harmonic_3_magnitude: h3 as f32,
        harmonic_4_magnitude: h4 as f32,
        harmonic_5_magnitude: h5 as f32,
        dc_component,
        thd_ratio,
        thd_percent: thd_ratio * 100.0,
        even_harmonic_rms: even_rms as f32,
        odd_harmonic_rms: odd_rms as f32,
        even_to_odd_ratio,
    })
}

struct MetricsAccumulator {
    count: usize,
    input_peak: f32,
    output_peak: f32,
    positive_peak: f32,
    negative_peak: f32,
    input_sq_sum: f64,
    output_sq_sum: f64,
    output_sum: f64,
    cross_sum: f64,
    max_bias_sag_shift: f32,
    non_finite_sanitized_count: usize,
}

impl MetricsAccumulator {
    fn new() -> Self {
        Self {
            count: 0,
            input_peak: 0.0,
            output_peak: 0.0,
            positive_peak: 0.0,
            negative_peak: 0.0,
            input_sq_sum: 0.0,
            output_sq_sum: 0.0,
            output_sum: 0.0,
            cross_sum: 0.0,
            max_bias_sag_shift: 0.0,
            non_finite_sanitized_count: 0,
        }
    }

    fn record(&mut self, input: f32, output: f32, sag_shift: f32, was_sanitized: bool) {
        self.count += 1;
        let in_abs = abs_f32(input);
        let out_abs = abs_f32(output);
        if in_abs > self.input_peak {
            self.input_peak = in_abs;
        }
        if out_abs > self.output_peak {
            self.output_peak = out_abs;
        }
        if output > self.positive_peak {
            self.positive_peak = output;
        }
        if output < self.negative_peak {
            self.negative_peak = output;
        }
        if sag_shift > self.max_bias_sag_shift {
            self.max_bias_sag_shift = sag_shift;
        }
        if was_sanitized {
            self.non_finite_sanitized_count += 1;
        }

        let in_d = input as f64;
        let out_d = output as f64;
        self.input_sq_sum += in_d * in_d;
        self.output_sq_sum += out_d * out_d;
        self.output_sum += out_d;
        self.cross_sum += in_d * out_d;
    }

    fn finalize(self) -> BlockProcessingMetrics {
        let denom = if self.count > 0 {
            self.count as f64
        } else {
            1.0
        };
        let input_rms = sqrt_f64(self.input_sq_sum / denom) as f32;
        let output_rms = sqrt_f64(self.output_sq_sum / denom) as f32;
        let output_dc_mean = (self.output_sum / denom) as f32;

        let neg_mag = abs_f32(self.negative_peak);
        let peak_sum = self.positive_peak + neg_mag;
        let asymmetry_index = if peak_sum > 1.0e-7 {
            abs_f32(self.positive_peak - neg_mag) / peak_sum
        } else {
            0.0
        };

        let estimated_nonlinear_distortion =
            if self.input_sq_sum > 1.0e-12 && self.output_sq_sum > 1.0e-12 {
                let corr_sq =
                    (self.cross_sum * self.cross_sum) / (self.input_sq_sum * self.output_sq_sum);
                let residual = if corr_sq < 1.0 { 1.0 - corr_sq } else { 0.0 };
                sqrt_f64(residual) as f32
            } else {
                0.0
            };

        BlockProcessingMetrics {
            processed_samples: self.count,
            input_peak: self.input_peak,
            output_peak: self.output_peak,
            input_rms,
            output_rms,
            output_dc_mean,
            max_bias_sag_shift: self.max_bias_sag_shift,
            positive_peak: self.positive_peak,
            negative_peak: self.negative_peak,
            asymmetry_index,
            estimated_nonlinear_distortion,
            non_finite_sanitized_count: self.non_finite_sanitized_count,
        }
    }
}

fn raw_asymmetric_curve(v: f32, pos_k: f32, neg_k: f32) -> f32 {
    if v >= 0.0 {
        let compressed = tanh_f32(v * pos_k) / pos_k;
        compressed / (1.0 + 0.14 * pos_k * v)
    } else {
        tanh_f32(v * neg_k) / neg_k
    }
}

fn measure_tone_magnitude(samples: &[f32], sample_rate_hz: f64, freq_hz: f64) -> f64 {
    let n = samples.len();
    let omega = TAU_F64 * freq_hz / sample_rate_hz;
    let mut re = 0.0_f64;
    let mut im = 0.0_f64;
    let mut i = 0;
    while i < n {
        let (s, _) = sanitize_sample(samples[i]);
        let phase = omega * (i as f64);
        let (sin_v, cos_v) = sin_cos_f64(phase);
        let val = s as f64;
        re += val * cos_v;
        im -= val * sin_v;
        i += 1;
    }
    (2.0 / (n as f64)) * sqrt_f64(re * re + im * im)
}

fn compute_auto_comp(drive_linear: f32, enabled: bool) -> f32 {
    if !enabled {
        return 1.0;
    }
    1.0 / (1.0 + 0.52 * (drive_linear - 1.0))
}

fn compute_dc_pole(cutoff_hz: f32, sample_rate_hz: f32) -> f32 {
    let exponent = -TAU_F64 * (cutoff_hz as f64) / (sample_rate_hz as f64);
    clamp_f32(exp_f64(exponent) as f32, 0.85, 0.9999)
}

fn time_ms_to_coeff(time_ms: f32, sample_rate_hz: f32) -> f32 {
    let tau_samples = (time_ms as f64) * 0.001 * (sample_rate_hz as f64);
    if tau_samples <= 1.0e-6 {
        return 1.0;
    }
    let coeff = 1.0 - exp_f64(-1.0 / tau_samples);
    clamp_f32(coeff as f32, 1.0e-6, 1.0)
}

fn sanitize_sample(sample: f32) -> (f32, bool) {
    if sample.is_finite() {
        (clamp_f32(sample, -16.0, 16.0), false)
    } else {
        (0.0, true)
    }
}

fn flush_subnormal(value: f32) -> f32 {
    if abs_f32(value) < 1.0e-30 { 0.0 } else { value }
}

fn abs_f32(x: f32) -> f32 {
    f32::from_bits(x.to_bits() & 0x7fff_ffff)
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

fn db_to_linear(db: f32) -> f32 {
    exp_f64((db as f64) * (LN_10_F64 / 20.0)) as f32
}

fn tanh_f32(x: f32) -> f32 {
    if x > 10.0 {
        return 1.0;
    }
    if x < -10.0 {
        return -1.0;
    }
    let e2 = exp_f64(2.0 * (x as f64));
    ((e2 - 1.0) / (e2 + 1.0)) as f32
}

fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut g = f64::from_bits((x.to_bits() >> 1) + 0x1ff8_0000_0000_0000);
    let mut iter = 0;
    while iter < 6 {
        g = 0.5 * (g + x / g);
        iter += 1;
    }
    g
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x > 0.0 { f64::MAX } else { 0.0 };
    }
    if x < -700.0 {
        return 0.0;
    }
    if x > 700.0 {
        return f64::MAX;
    }
    let k_float = x / LN_2_F64;
    let k = if k_float >= 0.0 {
        (k_float + 0.5) as i64
    } else {
        (k_float - 0.5) as i64
    };
    let r = x - (k as f64) * LN_2_F64;

    let mut term = 1.0_f64;
    let mut sum = 1.0_f64;
    let mut i = 1_u32;
    while i <= 12 {
        term *= r / (i as f64);
        sum += term;
        i += 1;
    }

    let exp_bits = ((k + 1023) as u64) << 52;
    let scale = f64::from_bits(exp_bits);
    sum * scale
}

fn sin_cos_f64(angle: f64) -> (f64, f64) {
    let turns = (angle / TAU_F64) as i64 as f64;
    let mut r = angle - turns * TAU_F64;
    while r > PI_F64 {
        r -= TAU_F64;
    }
    while r < -PI_F64 {
        r += TAU_F64;
    }

    let (x, cos_sign) = if r > HALF_PI_F64 {
        (PI_F64 - r, -1.0)
    } else if r < -HALF_PI_F64 {
        (-PI_F64 - r, -1.0)
    } else {
        (r, 1.0)
    };

    let x2 = x * x;
    let sin_v = x
        * (1.0
            - x2 * (1.0 / 6.0
                - x2 * (1.0 / 120.0
                    - x2 * (1.0 / 5_040.0 - x2 * (1.0 / 362_880.0 - x2 * (1.0 / 39_916_800.0))))));

    let cos_v = cos_sign
        * (1.0
            - x2 * (0.5
                - x2 * (1.0 / 24.0
                    - x2 * (1.0 / 720.0
                        - x2 * (1.0 / 40_320.0
                            - x2 * (1.0 / 3_628_800.0 - x2 * (1.0 / 479_001_600.0)))))));

    (sin_v, cos_v)
}

#[cfg(test)]
mod tests;
