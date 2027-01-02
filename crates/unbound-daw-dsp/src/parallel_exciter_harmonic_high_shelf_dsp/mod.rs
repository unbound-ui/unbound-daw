#![cfg_attr(not(test), no_std)]

use core::f64::consts::{LN_2, LN_10, PI, TAU};
use core::fmt;

const MIN_SAMPLE_RATE_HZ: f32 = 16_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 192_000.0;
const MIN_HPF_HZ: f32 = 2_000.0;
const MAX_HPF_HZ: f32 = 12_000.0;
const MIN_AIR_SHELF_HZ: f32 = 6_000.0;
const MAX_AIR_SHELF_HZ: f32 = 18_000.0;
const MIN_AIR_SHELF_GAIN_DB: f32 = -6.0;
const MAX_AIR_SHELF_GAIN_DB: f32 = 12.0;
const MIN_ANTI_ALIAS_HZ: f32 = 8_000.0;
const MAX_ANTI_ALIAS_HZ: f32 = 22_000.0;
const NYQUIST_HPF_RATIO: f32 = 0.45;
const NYQUIST_HIGH_RATIO: f32 = 0.48;
const BUTTERWORTH_Q: f64 = 0.707_106_781_186_547_6;
const DC_BLOCKER_HZ: f64 = 18.0;
const EPSILON_F64: f64 = 1.0e-24;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ParallelExciterError {
    InvalidSampleRate,
    InvalidSidechainHpf,
    InvalidEvenDrive,
    InvalidOddDrive,
    InvalidAirShelfFreq,
    InvalidAirShelfGain,
    InvalidAntiAliasLpf,
    InvalidDryWetMix,
    InvalidPhaseAlignFreq,
    BufferLengthMismatch,
}

impl ParallelExciterError {
    pub fn message(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 16000 至 192000 赫兹之间",
            Self::InvalidSidechainHpf => {
                "并联高通提取频率无效，必须在 2000 至 12000 赫兹且低于奈奎斯特安全上限"
            }
            Self::InvalidEvenDrive => "偶次谐波激励量无效，必须在 0.0 至 1.0 之间",
            Self::InvalidOddDrive => "奇次谐波激励量无效，必须在 0.0 至 1.0 之间",
            Self::InvalidAirShelfFreq => {
                "高频空气感搁架频率无效，必须在 6000 至 18000 赫兹且低于奈奎斯特安全上限"
            }
            Self::InvalidAirShelfGain => "高频空气感搁架增益无效，必须在 -6.0 至 12.0 分贝之间",
            Self::InvalidAntiAliasLpf => {
                "防混叠高切低通频率无效，必须在 8000 至 22000 赫兹、不低于提取高通频率且低于奈奎斯特安全上限"
            }
            Self::InvalidDryWetMix => "并联干湿混合比无效，必须在 0.0 至 1.0 之间",
            Self::InvalidPhaseAlignFreq => {
                "相位对齐补偿频率无效，必须在 2000 至 12000 赫兹且低于奈奎斯特安全上限"
            }
            Self::BufferLengthMismatch => "输入与输出音频缓冲区长度不一致",
        }
    }
}

impl fmt::Display for ParallelExciterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct ParallelExciterConfig {
    pub sample_rate_hz: f32,
    pub bypass: bool,
    pub sidechain_hpf_hz: f32,
    pub even_harmonic_drive: f32,
    pub odd_harmonic_drive: f32,
    pub air_shelf_hz: f32,
    pub air_shelf_gain_db: f32,
    pub anti_alias_lpf_hz: f32,
    pub dry_wet_mix: f32,
    pub phase_align_enabled: bool,
    pub phase_align_hz: f32,
}

impl Default for ParallelExciterConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            bypass: false,
            sidechain_hpf_hz: 4_000.0,
            even_harmonic_drive: 0.35,
            odd_harmonic_drive: 0.25,
            air_shelf_hz: 10_000.0,
            air_shelf_gain_db: 3.0,
            anti_alias_lpf_hz: 18_500.0,
            dry_wet_mix: 0.25,
            phase_align_enabled: true,
            phase_align_hz: 4_000.0,
        }
    }
}

impl ParallelExciterConfig {
    pub fn validate(&self) -> Result<(), ParallelExciterError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(ParallelExciterError::InvalidSampleRate);
        }

        let hpf_upper = self.sample_rate_hz * NYQUIST_HPF_RATIO;
        let high_upper = self.sample_rate_hz * NYQUIST_HIGH_RATIO;

        if !self.sidechain_hpf_hz.is_finite()
            || self.sidechain_hpf_hz < MIN_HPF_HZ
            || self.sidechain_hpf_hz > MAX_HPF_HZ
            || self.sidechain_hpf_hz >= hpf_upper
        {
            return Err(ParallelExciterError::InvalidSidechainHpf);
        }

        if !self.even_harmonic_drive.is_finite()
            || self.even_harmonic_drive < 0.0
            || self.even_harmonic_drive > 1.0
        {
            return Err(ParallelExciterError::InvalidEvenDrive);
        }

        if !self.odd_harmonic_drive.is_finite()
            || self.odd_harmonic_drive < 0.0
            || self.odd_harmonic_drive > 1.0
        {
            return Err(ParallelExciterError::InvalidOddDrive);
        }

        if !self.air_shelf_hz.is_finite()
            || self.air_shelf_hz < MIN_AIR_SHELF_HZ
            || self.air_shelf_hz > MAX_AIR_SHELF_HZ
            || self.air_shelf_hz >= high_upper
        {
            return Err(ParallelExciterError::InvalidAirShelfFreq);
        }

        if !self.air_shelf_gain_db.is_finite()
            || self.air_shelf_gain_db < MIN_AIR_SHELF_GAIN_DB
            || self.air_shelf_gain_db > MAX_AIR_SHELF_GAIN_DB
        {
            return Err(ParallelExciterError::InvalidAirShelfGain);
        }

        if !self.anti_alias_lpf_hz.is_finite()
            || self.anti_alias_lpf_hz < MIN_ANTI_ALIAS_HZ
            || self.anti_alias_lpf_hz > MAX_ANTI_ALIAS_HZ
            || self.anti_alias_lpf_hz < self.sidechain_hpf_hz
            || self.anti_alias_lpf_hz >= high_upper
        {
            return Err(ParallelExciterError::InvalidAntiAliasLpf);
        }

        if !self.dry_wet_mix.is_finite() || self.dry_wet_mix < 0.0 || self.dry_wet_mix > 1.0 {
            return Err(ParallelExciterError::InvalidDryWetMix);
        }

        if !self.phase_align_hz.is_finite()
            || self.phase_align_hz < MIN_HPF_HZ
            || self.phase_align_hz > MAX_HPF_HZ
            || self.phase_align_hz >= hpf_upper
        {
            return Err(ParallelExciterError::InvalidPhaseAlignFreq);
        }

        Ok(())
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct BlockHarmonicTelemetry {
    pub sample_count: usize,
    pub dry_rms: f32,
    pub harmonic_rms: f32,
    pub output_rms: f32,
    pub harmonic_energy_ratio: f32,
    pub dc_offset_after_blocker: f32,
    pub peak_output: f32,
    pub anti_alias_active: bool,
}

impl Default for BlockHarmonicTelemetry {
    fn default() -> Self {
        Self {
            sample_count: 0,
            dry_rms: 0.0,
            harmonic_rms: 0.0,
            output_rms: 0.0,
            harmonic_energy_ratio: 0.0,
            dc_offset_after_blocker: 0.0,
            peak_output: 0.0,
            anti_alias_active: false,
        }
    }
}

#[derive(Copy, Clone, Debug)]
struct BiquadFilter {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl BiquadFilter {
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

    fn high_pass(sample_rate_hz: f64, cutoff_hz: f64, q: f64) -> Self {
        let omega = TAU * cutoff_hz / sample_rate_hz;
        let cos_w = cos_f64(omega);
        let sin_w = sin_f64(omega);
        let alpha = sin_w / (2.0 * q);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let one_plus_cos = 1.0 + cos_w;
        Self {
            b0: (0.5 * one_plus_cos) * inv_a0,
            b1: -one_plus_cos * inv_a0,
            b2: (0.5 * one_plus_cos) * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn low_pass(sample_rate_hz: f64, cutoff_hz: f64, q: f64) -> Self {
        let omega = TAU * cutoff_hz / sample_rate_hz;
        let cos_w = cos_f64(omega);
        let sin_w = sin_f64(omega);
        let alpha = sin_w / (2.0 * q);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let one_minus_cos = 1.0 - cos_w;
        Self {
            b0: (0.5 * one_minus_cos) * inv_a0,
            b1: one_minus_cos * inv_a0,
            b2: (0.5 * one_minus_cos) * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn high_shelf(sample_rate_hz: f64, shelf_hz: f64, gain_db: f64) -> Self {
        if abs_f64(gain_db) < 1.0e-6 {
            return Self::identity();
        }
        let amp = exp_f64(gain_db * (LN_10 / 40.0));
        let omega = TAU * shelf_hz / sample_rate_hz;
        let cos_w = cos_f64(omega);
        let sin_w = sin_f64(omega);
        let sqrt_amp = sqrt_f64(amp);
        let alpha = 0.5 * sin_w * sqrt_f64(2.0);
        let two_sqrt_a_alpha = 2.0 * sqrt_amp * alpha;
        let a_plus_1 = amp + 1.0;
        let a_minus_1 = amp - 1.0;

        let b0 = amp * (a_plus_1 + a_minus_1 * cos_w + two_sqrt_a_alpha);
        let b1 = -2.0 * amp * (a_minus_1 + a_plus_1 * cos_w);
        let b2 = amp * (a_plus_1 + a_minus_1 * cos_w - two_sqrt_a_alpha);
        let a0 = a_plus_1 - a_minus_1 * cos_w + two_sqrt_a_alpha;
        let a1 = 2.0 * (a_minus_1 - a_plus_1 * cos_w);
        let a2 = a_plus_1 - a_minus_1 * cos_w - two_sqrt_a_alpha;
        let inv_a0 = 1.0 / a0;

        Self {
            b0: b0 * inv_a0,
            b1: b1 * inv_a0,
            b2: b2 * inv_a0,
            a1: a1 * inv_a0,
            a2: a2 * inv_a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn all_pass(sample_rate_hz: f64, center_hz: f64, q: f64) -> Self {
        let omega = TAU * center_hz / sample_rate_hz;
        let cos_w = cos_f64(omega);
        let sin_w = sin_f64(omega);
        let alpha = sin_w / (2.0 * q);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        Self {
            b0: (1.0 - alpha) * inv_a0,
            b1: (-2.0 * cos_w) * inv_a0,
            b2: (1.0 + alpha) * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn update_coeffs(&mut self, other: Self) {
        self.b0 = other.b0;
        self.b1 = other.b1;
        self.b2 = other.b2;
        self.a1 = other.a1;
        self.a2 = other.a2;
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, input: f64) -> f64 {
        let output = self.b0 * input + self.z1;
        self.z1 = self.b1 * input - self.a1 * output + self.z2;
        self.z2 = self.b2 * input - self.a2 * output;
        output
    }
}

#[derive(Copy, Clone, Debug)]
struct DcBlocker {
    pole: f64,
    prev_in: f64,
    prev_out: f64,
}

impl DcBlocker {
    fn new(sample_rate_hz: f64) -> Self {
        let raw_pole = 1.0 - (TAU * DC_BLOCKER_HZ / sample_rate_hz);
        let pole = clamp_f64(raw_pole, 0.990, 0.9995);
        Self {
            pole,
            prev_in: 0.0,
            prev_out: 0.0,
        }
    }

    fn update_sample_rate(&mut self, sample_rate_hz: f64) {
        let raw_pole = 1.0 - (TAU * DC_BLOCKER_HZ / sample_rate_hz);
        self.pole = clamp_f64(raw_pole, 0.990, 0.9995);
    }

    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }

    fn process(&mut self, input: f64) -> f64 {
        let output = input - self.prev_in + self.pole * self.prev_out;
        self.prev_in = input;
        self.prev_out = output;
        output
    }
}

#[derive(Copy, Clone, Debug)]
pub struct ParallelExciterDsp {
    config: ParallelExciterConfig,
    hpf_stage_1: BiquadFilter,
    hpf_stage_2: BiquadFilter,
    even_dc_blocker: DcBlocker,
    air_shelf: BiquadFilter,
    anti_alias_stage_1: BiquadFilter,
    anti_alias_stage_2: BiquadFilter,
    dry_phase_align: BiquadFilter,
    last_telemetry: BlockHarmonicTelemetry,
}

impl ParallelExciterDsp {
    pub fn new(config: ParallelExciterConfig) -> Result<Self, ParallelExciterError> {
        config.validate()?;
        let fs = config.sample_rate_hz as f64;
        let hpf = BiquadFilter::high_pass(fs, config.sidechain_hpf_hz as f64, BUTTERWORTH_Q);
        let lpf = BiquadFilter::low_pass(fs, config.anti_alias_lpf_hz as f64, BUTTERWORTH_Q);
        let shelf = BiquadFilter::high_shelf(
            fs,
            config.air_shelf_hz as f64,
            config.air_shelf_gain_db as f64,
        );
        let all_pass = BiquadFilter::all_pass(fs, config.phase_align_hz as f64, BUTTERWORTH_Q);

        Ok(Self {
            config,
            hpf_stage_1: hpf,
            hpf_stage_2: hpf,
            even_dc_blocker: DcBlocker::new(fs),
            air_shelf: shelf,
            anti_alias_stage_1: lpf,
            anti_alias_stage_2: lpf,
            dry_phase_align: all_pass,
            last_telemetry: BlockHarmonicTelemetry::default(),
        })
    }

    pub fn config(&self) -> ParallelExciterConfig {
        self.config
    }

    pub fn update_config(
        &mut self,
        config: ParallelExciterConfig,
    ) -> Result<(), ParallelExciterError> {
        config.validate()?;
        let fs = config.sample_rate_hz as f64;
        let hpf = BiquadFilter::high_pass(fs, config.sidechain_hpf_hz as f64, BUTTERWORTH_Q);
        let lpf = BiquadFilter::low_pass(fs, config.anti_alias_lpf_hz as f64, BUTTERWORTH_Q);
        let shelf = BiquadFilter::high_shelf(
            fs,
            config.air_shelf_hz as f64,
            config.air_shelf_gain_db as f64,
        );
        let all_pass = BiquadFilter::all_pass(fs, config.phase_align_hz as f64, BUTTERWORTH_Q);

        self.hpf_stage_1.update_coeffs(hpf);
        self.hpf_stage_2.update_coeffs(hpf);
        self.even_dc_blocker.update_sample_rate(fs);
        self.air_shelf.update_coeffs(shelf);
        self.anti_alias_stage_1.update_coeffs(lpf);
        self.anti_alias_stage_2.update_coeffs(lpf);
        self.dry_phase_align.update_coeffs(all_pass);
        self.config = config;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.hpf_stage_1.reset();
        self.hpf_stage_2.reset();
        self.even_dc_blocker.reset();
        self.air_shelf.reset();
        self.anti_alias_stage_1.reset();
        self.anti_alias_stage_2.reset();
        self.dry_phase_align.reset();
        self.last_telemetry = BlockHarmonicTelemetry::default();
    }

    pub fn last_telemetry(&self) -> BlockHarmonicTelemetry {
        self.last_telemetry
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        let dry_f32 = sanitize_f32(input);
        if self.config.bypass || self.config.dry_wet_mix == 0.0 {
            return dry_f32;
        }
        let (out, _, _) = self.process_sample_internal(dry_f32 as f64);
        out as f32
    }

    pub fn process_block(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<BlockHarmonicTelemetry, ParallelExciterError> {
        if input.len() != output.len() {
            return Err(ParallelExciterError::BufferLengthMismatch);
        }

        let count = input.len();
        if count == 0 {
            let empty = BlockHarmonicTelemetry::default();
            self.last_telemetry = empty;
            return Ok(empty);
        }

        let pure_passthrough = self.config.bypass || self.config.dry_wet_mix == 0.0;
        let mut dry_energy = 0.0_f64;
        let mut harmonic_energy = 0.0_f64;
        let mut output_energy = 0.0_f64;
        let mut dc_sum = 0.0_f64;
        let mut peak_out = 0.0_f64;

        let mut idx = 0_usize;
        while idx < count {
            let dry_f32 = sanitize_f32(input[idx]);
            let dry = dry_f32 as f64;
            dry_energy += dry * dry;

            let out_sample = if pure_passthrough {
                dry
            } else {
                let (mixed, wet_contrib, even_post_dc) = self.process_sample_internal(dry);
                harmonic_energy += wet_contrib * wet_contrib;
                dc_sum += even_post_dc;
                mixed
            };

            output_energy += out_sample * out_sample;
            let abs_out = abs_f64(out_sample);
            if abs_out > peak_out {
                peak_out = abs_out;
            }
            output[idx] = out_sample as f32;
            idx += 1;
        }

        let inv_n = 1.0 / (count as f64);
        let denom = dry_energy + harmonic_energy;
        let ratio = if denom > EPSILON_F64 {
            clamp_f64(harmonic_energy / denom, 0.0, 1.0)
        } else {
            0.0
        };

        let telemetry = BlockHarmonicTelemetry {
            sample_count: count,
            dry_rms: sqrt_f64(dry_energy * inv_n) as f32,
            harmonic_rms: sqrt_f64(harmonic_energy * inv_n) as f32,
            output_rms: sqrt_f64(output_energy * inv_n) as f32,
            harmonic_energy_ratio: ratio as f32,
            dc_offset_after_blocker: (dc_sum * inv_n) as f32,
            peak_output: peak_out as f32,
            anti_alias_active: !pure_passthrough && harmonic_energy > EPSILON_F64,
        };
        self.last_telemetry = telemetry;
        Ok(telemetry)
    }

    pub fn process_in_place(&mut self, buffer: &mut [f32]) -> BlockHarmonicTelemetry {
        let count = buffer.len();
        if count == 0 {
            let empty = BlockHarmonicTelemetry::default();
            self.last_telemetry = empty;
            return empty;
        }

        let pure_passthrough = self.config.bypass || self.config.dry_wet_mix == 0.0;
        let mut dry_energy = 0.0_f64;
        let mut harmonic_energy = 0.0_f64;
        let mut output_energy = 0.0_f64;
        let mut dc_sum = 0.0_f64;
        let mut peak_out = 0.0_f64;

        let mut idx = 0_usize;
        while idx < count {
            let dry_f32 = sanitize_f32(buffer[idx]);
            let dry = dry_f32 as f64;
            dry_energy += dry * dry;

            let out_sample = if pure_passthrough {
                dry
            } else {
                let (mixed, wet_contrib, even_post_dc) = self.process_sample_internal(dry);
                harmonic_energy += wet_contrib * wet_contrib;
                dc_sum += even_post_dc;
                mixed
            };

            output_energy += out_sample * out_sample;
            let abs_out = abs_f64(out_sample);
            if abs_out > peak_out {
                peak_out = abs_out;
            }
            buffer[idx] = out_sample as f32;
            idx += 1;
        }

        let inv_n = 1.0 / (count as f64);
        let denom = dry_energy + harmonic_energy;
        let ratio = if denom > EPSILON_F64 {
            clamp_f64(harmonic_energy / denom, 0.0, 1.0)
        } else {
            0.0
        };

        let telemetry = BlockHarmonicTelemetry {
            sample_count: count,
            dry_rms: sqrt_f64(dry_energy * inv_n) as f32,
            harmonic_rms: sqrt_f64(harmonic_energy * inv_n) as f32,
            output_rms: sqrt_f64(output_energy * inv_n) as f32,
            harmonic_energy_ratio: ratio as f32,
            dc_offset_after_blocker: (dc_sum * inv_n) as f32,
            peak_output: peak_out as f32,
            anti_alias_active: !pure_passthrough && harmonic_energy > EPSILON_F64,
        };
        self.last_telemetry = telemetry;
        telemetry
    }

    fn process_sample_internal(&mut self, dry: f64) -> (f64, f64, f64) {
        let hp1 = self.hpf_stage_1.process(dry);
        let hp = self.hpf_stage_2.process(hp1);

        let even_drive = self.config.even_harmonic_drive as f64;
        let odd_drive = self.config.odd_harmonic_drive as f64;

        let even_raw = if even_drive > 0.0 {
            let sq = hp * hp;
            even_drive * (sq / (1.0 + 0.5 * abs_f64(hp)))
        } else {
            0.0
        };
        let even_harm = self.even_dc_blocker.process(even_raw);

        let odd_harm = if odd_drive > 0.0 {
            let sq = hp * hp;
            odd_drive * ((hp * sq) / (1.0 + sq))
        } else {
            0.0
        };

        let harmonics_raw = even_harm + odd_harm;
        let air_shaped = self.air_shelf.process(harmonics_raw);
        let aa1 = self.anti_alias_stage_1.process(air_shaped);
        let wet_filtered = self.anti_alias_stage_2.process(aa1);

        let wet_contrib = (self.config.dry_wet_mix as f64) * wet_filtered;
        let dry_aligned = if self.config.phase_align_enabled {
            self.dry_phase_align.process(dry)
        } else {
            dry
        };

        (dry_aligned + wet_contrib, wet_contrib, even_harm)
    }
}

#[derive(Copy, Clone, Debug)]
pub struct ParallelExciterStereo {
    left: ParallelExciterDsp,
    right: ParallelExciterDsp,
}

impl ParallelExciterStereo {
    pub fn new(config: ParallelExciterConfig) -> Result<Self, ParallelExciterError> {
        let left = ParallelExciterDsp::new(config)?;
        let right = ParallelExciterDsp::new(config)?;
        Ok(Self { left, right })
    }

    pub fn update_config(
        &mut self,
        config: ParallelExciterConfig,
    ) -> Result<(), ParallelExciterError> {
        self.left.update_config(config)?;
        self.right.update_config(config)
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    pub fn process_stereo_block(
        &mut self,
        left_in: &[f32],
        right_in: &[f32],
        left_out: &mut [f32],
        right_out: &mut [f32],
    ) -> Result<(BlockHarmonicTelemetry, BlockHarmonicTelemetry), ParallelExciterError> {
        if left_in.len() != left_out.len()
            || right_in.len() != right_out.len()
            || left_in.len() != right_in.len()
        {
            return Err(ParallelExciterError::BufferLengthMismatch);
        }
        let left_tel = self.left.process_block(left_in, left_out)?;
        let right_tel = self.right.process_block(right_in, right_out)?;
        Ok((left_tel, right_tel))
    }
}

fn sanitize_f32(x: f32) -> f32 {
    if x.is_finite() { x } else { 0.0 }
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

pub(crate) fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut guess = f64::from_bits((x.to_bits() >> 1) + (0x3ff0_0000_0000_0000_u64 >> 1));
    let mut iter = 0_usize;
    while iter < 7 {
        guess = 0.5 * (guess + x / guess);
        iter += 1;
    }
    guess
}

pub(crate) fn sin_f64(x: f64) -> f64 {
    let turns = (x / TAU) as i64;
    let mut r = x - (turns as f64) * TAU;
    if r > PI {
        r -= TAU;
    } else if r < -PI {
        r += TAU;
    }
    if r > 0.5 * PI {
        r = PI - r;
    } else if r < -0.5 * PI {
        r = -PI - r;
    }
    let r2 = r * r;
    let mut term = r;
    let mut sum = r;
    let mut k = 1_usize;
    while k <= 8 {
        let d1 = (2 * k) as f64;
        let d2 = (2 * k + 1) as f64;
        term = -term * r2 / (d1 * d2);
        sum += term;
        k += 1;
    }
    sum
}

pub(crate) fn cos_f64(x: f64) -> f64 {
    sin_f64(x + 0.5 * PI)
}

fn exp_f64(x: f64) -> f64 {
    let clamped = clamp_f64(x, -700.0, 700.0);
    let scaled = clamped / LN_2;
    let k = if scaled >= 0.0 {
        (scaled + 0.5) as i64
    } else {
        (scaled - 0.5) as i64
    };
    let r = clamped - (k as f64) * LN_2;
    let mut term = 1.0_f64;
    let mut sum = 1.0_f64;
    let mut i = 1_usize;
    while i <= 14 {
        term = term * r / (i as f64);
        sum += term;
        i += 1;
    }
    let exp_bits = ((k + 1023) as u64) << 52;
    sum * f64::from_bits(exp_bits)
}

#[cfg(test)]
mod tests;
