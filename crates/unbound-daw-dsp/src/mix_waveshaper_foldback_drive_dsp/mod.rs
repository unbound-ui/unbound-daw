#![cfg_attr(not(test), no_std)]

use core::fmt;

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_DRIVE_LINEAR: f32 = 0.0;
const MAX_DRIVE_LINEAR: f32 = 64.0;
const MIN_THRESHOLD: f32 = 0.02;
const MAX_THRESHOLD: f32 = 2.0;
const MIN_MIX: f32 = 0.0;
const MAX_MIX: f32 = 1.0;
const MIN_OUTPUT_TRIM_LINEAR: f32 = 0.0;
const MAX_OUTPUT_TRIM_LINEAR: f32 = 4.0;
const MIN_SMOOTHING_MS: f32 = 0.0;
const MAX_SMOOTHING_MS: f32 = 250.0;
const MIN_MAX_FOLDS: u8 = 1;
const MAX_MAX_FOLDS: u8 = 64;

const DEFAULT_SAMPLE_RATE_HZ: f32 = 48_000.0;
const DEFAULT_DRIVE_LINEAR: f32 = 1.0;
const DEFAULT_THRESHOLD: f32 = 0.5;
const DEFAULT_WET_MIX: f32 = 1.0;
const DEFAULT_OUTPUT_TRIM_LINEAR: f32 = 1.0;
const DEFAULT_SMOOTHING_MS: f32 = 2.0;
const DEFAULT_MAX_FOLDS: u8 = 16;

const EPSILON_SNAP: f32 = 1.0e-6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FoldbackDriveError {
    InvalidSampleRate,
    InvalidDrive,
    InvalidThreshold,
    InvalidMix,
    InvalidOutputTrim,
    InvalidSmoothingMs,
    InvalidFoldLimit,
    MismatchedChannelBuffers,
}

impl FoldbackDriveError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且处于有效范围内",
            Self::InvalidDrive => "驱动增益必须为有限值且处于 0.0 到 64.0 之间",
            Self::InvalidThreshold => "折返阈值必须为有限正数且处于 0.02 到 2.0 之间",
            Self::InvalidMix => "湿干混合比例必须为有限值且处于 0.0 到 1.0 之间",
            Self::InvalidOutputTrim => "输出微调增益必须为有限值且处于 0.0 到 4.0 之间",
            Self::InvalidSmoothingMs => "参数平滑时间常数必须为有限值且处于 0.0 到 250.0 毫秒之间",
            Self::InvalidFoldLimit => "最大折返次数必须处于 1 到 64 之间",
            Self::MismatchedChannelBuffers => "输入与输出声道缓冲长度必须一致",
        }
    }
}

impl fmt::Display for FoldbackDriveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FoldbackDriveConfig {
    pub sample_rate_hz: f32,
    pub drive_linear: f32,
    pub threshold: f32,
    pub wet_mix: f32,
    pub output_trim_linear: f32,
    pub smoothing_ms: f32,
    pub max_folds: u8,
    pub bypassed: bool,
}

impl Default for FoldbackDriveConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            drive_linear: DEFAULT_DRIVE_LINEAR,
            threshold: DEFAULT_THRESHOLD,
            wet_mix: DEFAULT_WET_MIX,
            output_trim_linear: DEFAULT_OUTPUT_TRIM_LINEAR,
            smoothing_ms: DEFAULT_SMOOTHING_MS,
            max_folds: DEFAULT_MAX_FOLDS,
            bypassed: false,
        }
    }
}

impl FoldbackDriveConfig {
    pub fn validate(&self) -> Result<(), FoldbackDriveError> {
        if !is_in_range(self.sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ) {
            return Err(FoldbackDriveError::InvalidSampleRate);
        }
        validate_drive(self.drive_linear)?;
        validate_threshold(self.threshold)?;
        validate_mix(self.wet_mix)?;
        validate_output_trim(self.output_trim_linear)?;
        if !is_in_range(self.smoothing_ms, MIN_SMOOTHING_MS, MAX_SMOOTHING_MS) {
            return Err(FoldbackDriveError::InvalidSmoothingMs);
        }
        if self.max_folds < MIN_MAX_FOLDS || self.max_folds > MAX_MAX_FOLDS {
            return Err(FoldbackDriveError::InvalidFoldLimit);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct FoldbackDriveTelemetry {
    pub peak_input: f32,
    pub peak_output: f32,
    pub last_folds: u8,
    pub max_folds_hit: u32,
    pub clamped_samples: u64,
    pub processed_samples: u64,
}

#[derive(Clone, Copy, Debug)]
pub struct FoldbackDriveDsp {
    config: FoldbackDriveConfig,
    current_drive: f32,
    current_threshold: f32,
    current_wet_mix: f32,
    current_output_trim: f32,
    smooth_coeff: f32,
    telemetry: FoldbackDriveTelemetry,
}

impl FoldbackDriveDsp {
    pub fn new(config: FoldbackDriveConfig) -> Result<Self, FoldbackDriveError> {
        config.validate()?;
        let smooth_coeff = compute_smooth_coeff(config.sample_rate_hz, config.smoothing_ms);
        Ok(Self {
            config,
            current_drive: config.drive_linear,
            current_threshold: config.threshold,
            current_wet_mix: config.wet_mix,
            current_output_trim: config.output_trim_linear,
            smooth_coeff,
            telemetry: FoldbackDriveTelemetry::default(),
        })
    }

    pub fn config(&self) -> FoldbackDriveConfig {
        self.config
    }

    pub fn telemetry(&self) -> FoldbackDriveTelemetry {
        self.telemetry
    }

    pub fn reset(&mut self) {
        self.current_drive = self.config.drive_linear;
        self.current_threshold = self.config.threshold;
        self.current_wet_mix = self.config.wet_mix;
        self.current_output_trim = self.config.output_trim_linear;
        self.telemetry = FoldbackDriveTelemetry::default();
    }

    pub fn reset_telemetry(&mut self) {
        self.telemetry = FoldbackDriveTelemetry::default();
    }

    pub fn set_config(&mut self, config: FoldbackDriveConfig) -> Result<(), FoldbackDriveError> {
        config.validate()?;
        self.config = config;
        self.smooth_coeff = compute_smooth_coeff(config.sample_rate_hz, config.smoothing_ms);
        Ok(())
    }

    pub fn set_drive_linear(&mut self, drive_linear: f32) -> Result<(), FoldbackDriveError> {
        validate_drive(drive_linear)?;
        self.config.drive_linear = drive_linear;
        Ok(())
    }

    pub fn set_threshold(&mut self, threshold: f32) -> Result<(), FoldbackDriveError> {
        validate_threshold(threshold)?;
        self.config.threshold = threshold;
        Ok(())
    }

    pub fn set_wet_mix(&mut self, wet_mix: f32) -> Result<(), FoldbackDriveError> {
        validate_mix(wet_mix)?;
        self.config.wet_mix = wet_mix;
        Ok(())
    }

    pub fn set_output_trim_linear(&mut self, trim_linear: f32) -> Result<(), FoldbackDriveError> {
        validate_output_trim(trim_linear)?;
        self.config.output_trim_linear = trim_linear;
        Ok(())
    }

    pub fn set_bypassed(&mut self, bypassed: bool) {
        self.config.bypassed = bypassed;
    }

    pub fn fold_sample(input: f32, threshold: f32, max_folds: u8) -> (f32, u8) {
        let safe_input = sanitize_sample(input);
        let safe_threshold = if is_in_range(threshold, MIN_THRESHOLD, MAX_THRESHOLD) {
            threshold
        } else {
            DEFAULT_THRESHOLD
        };
        let limit = max_folds.clamp(MIN_MAX_FOLDS, MAX_MAX_FOLDS);
        fold_symmetric(safe_input, safe_threshold, limit)
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        self.advance_smoothers();
        self.process_one_with_current_params(input)
    }

    pub fn process_block(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<(), FoldbackDriveError> {
        if input.len() != output.len() {
            return Err(FoldbackDriveError::MismatchedChannelBuffers);
        }
        for (src, dst) in input.iter().zip(output.iter_mut()) {
            *dst = self.process_sample(*src);
        }
        Ok(())
    }

    pub fn process_in_place(&mut self, buffer: &mut [f32]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }

    pub fn process_stereo(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> Result<(), FoldbackDriveError> {
        if in_l.len() != in_r.len() || in_l.len() != out_l.len() || in_l.len() != out_r.len() {
            return Err(FoldbackDriveError::MismatchedChannelBuffers);
        }
        for (((sl, sr), dl), dr) in in_l
            .iter()
            .zip(in_r.iter())
            .zip(out_l.iter_mut())
            .zip(out_r.iter_mut())
        {
            self.advance_smoothers();
            *dl = self.process_one_with_current_params(*sl);
            *dr = self.process_one_with_current_params(*sr);
        }
        Ok(())
    }

    pub fn process_stereo_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), FoldbackDriveError> {
        if left.len() != right.len() {
            return Err(FoldbackDriveError::MismatchedChannelBuffers);
        }
        for (sl, sr) in left.iter_mut().zip(right.iter_mut()) {
            self.advance_smoothers();
            *sl = self.process_one_with_current_params(*sl);
            *sr = self.process_one_with_current_params(*sr);
        }
        Ok(())
    }

    fn advance_smoothers(&mut self) {
        self.current_drive = smooth_step(
            self.current_drive,
            self.config.drive_linear,
            self.smooth_coeff,
        );
        self.current_threshold = smooth_step(
            self.current_threshold,
            self.config.threshold,
            self.smooth_coeff,
        );
        self.current_wet_mix =
            smooth_step(self.current_wet_mix, self.config.wet_mix, self.smooth_coeff);
        self.current_output_trim = smooth_step(
            self.current_output_trim,
            self.config.output_trim_linear,
            self.smooth_coeff,
        );
    }

    fn process_one_with_current_params(&mut self, input: f32) -> f32 {
        let dry = sanitize_sample(input);
        let in_abs = abs_f32(dry);
        if in_abs > self.telemetry.peak_input {
            self.telemetry.peak_input = in_abs;
        }
        self.telemetry.processed_samples = self.telemetry.processed_samples.saturating_add(1);

        let output = if self.config.bypassed {
            self.telemetry.last_folds = 0;
            dry
        } else {
            let driven = sanitize_sample(dry * self.current_drive);
            let (folded, folds) =
                fold_symmetric(driven, self.current_threshold, self.config.max_folds);
            let wet = sanitize_sample(folded * self.current_output_trim);
            let mixed =
                sanitize_sample(dry * (1.0 - self.current_wet_mix) + wet * self.current_wet_mix);
            self.telemetry.last_folds = folds;
            if folds > 0
                && abs_f32(folded) >= self.current_threshold
                && folds == self.config.max_folds
            {
                self.telemetry.clamped_samples = self.telemetry.clamped_samples.saturating_add(1);
            }
            if u32::from(folds) > self.telemetry.max_folds_hit {
                self.telemetry.max_folds_hit = u32::from(folds);
            }
            mixed
        };

        let out_abs = abs_f32(output);
        if out_abs > self.telemetry.peak_output {
            self.telemetry.peak_output = out_abs;
        }
        output
    }
}

fn validate_drive(drive_linear: f32) -> Result<(), FoldbackDriveError> {
    if !is_in_range(drive_linear, MIN_DRIVE_LINEAR, MAX_DRIVE_LINEAR) {
        return Err(FoldbackDriveError::InvalidDrive);
    }
    Ok(())
}

fn validate_threshold(threshold: f32) -> Result<(), FoldbackDriveError> {
    if !is_in_range(threshold, MIN_THRESHOLD, MAX_THRESHOLD) {
        return Err(FoldbackDriveError::InvalidThreshold);
    }
    Ok(())
}

fn validate_mix(wet_mix: f32) -> Result<(), FoldbackDriveError> {
    if !is_in_range(wet_mix, MIN_MIX, MAX_MIX) {
        return Err(FoldbackDriveError::InvalidMix);
    }
    Ok(())
}

fn validate_output_trim(trim_linear: f32) -> Result<(), FoldbackDriveError> {
    if !is_in_range(trim_linear, MIN_OUTPUT_TRIM_LINEAR, MAX_OUTPUT_TRIM_LINEAR) {
        return Err(FoldbackDriveError::InvalidOutputTrim);
    }
    Ok(())
}

fn is_in_range(value: f32, min: f32, max: f32) -> bool {
    value.is_finite() && value >= min && value <= max
}

fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
}

fn sanitize_sample(x: f32) -> f32 {
    if x.is_finite() { x } else { 0.0 }
}

fn compute_smooth_coeff(sample_rate_hz: f32, smoothing_ms: f32) -> f32 {
    if smoothing_ms <= 0.0 {
        return 1.0;
    }
    let dt = 1.0 / sample_rate_hz;
    let tau = smoothing_ms * 0.001;
    let coeff = dt / (tau + dt);
    coeff.clamp(0.0, 1.0)
}

fn smooth_step(current: f32, target: f32, coeff: f32) -> f32 {
    let diff = target - current;
    if abs_f32(diff) <= EPSILON_SNAP || coeff >= 1.0 {
        target
    } else {
        current + diff * coeff
    }
}

fn fold_symmetric(input: f32, threshold: f32, max_folds: u8) -> (f32, u8) {
    let mut y = input;
    let mut folds = 0u8;
    let double_t = 2.0 * threshold;
    while (y > threshold || y < -threshold) && folds < max_folds {
        if y > threshold {
            y = double_t - y;
        } else {
            y = -double_t - y;
        }
        folds = folds.saturating_add(1);
    }
    if y > threshold {
        y = threshold;
    } else if y < -threshold {
        y = -threshold;
    }
    (y, folds)
}

#[cfg(test)]
mod tests;
