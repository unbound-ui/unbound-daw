#![cfg_attr(not(test), no_std)]

use core::fmt;

#[cfg(test)]
mod tests;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_HEAD_BUMP_GAIN_DB: f64 = -12.0;
const MAX_HEAD_BUMP_GAIN_DB: f64 = 12.0;
const MIN_HEAD_BUMP_Q_SCALE: f64 = 0.25;
const MAX_HEAD_BUMP_Q_SCALE: f64 = 4.0;
const MIN_GAP_LOSS_CUTOFF_SCALE: f64 = 0.25;
const MAX_GAP_LOSS_CUTOFF_SCALE: f64 = 2.0;
const MIN_AZIMUTH_SKEW_US: f64 = -250.0;
const MAX_AZIMUTH_SKEW_US: f64 = 250.0;
const MIN_CROSSTALK_DB: f64 = -120.0;
const MAX_CROSSTALK_DB: f64 = -6.0;
const MIN_CROSSTALK_FILTER_HZ: f64 = 100.0;
const MAX_CROSSTALK_FILTER_HZ: f64 = 20_000.0;
const MIN_SATURATION_DRIVE_DB: f64 = 0.0;
const MAX_SATURATION_DRIVE_DB: f64 = 24.0;
const DELAY_BUFFER_LEN: usize = 64;
const DELAY_BUFFER_MASK: usize = DELAY_BUFFER_LEN - 1;
const MAX_DELAY_SAMPLES: f64 = 60.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TapeSpeedIps {
    Ips7_5,
    Ips15,
    Ips30,
}

impl TapeSpeedIps {
    pub fn ips_value(self) -> f64 {
        match self {
            Self::Ips7_5 => 7.5,
            Self::Ips15 => 15.0,
            Self::Ips30 => 30.0,
        }
    }

    pub fn default_head_bump_hz(self) -> f64 {
        match self {
            Self::Ips7_5 => 55.0,
            Self::Ips15 => 85.0,
            Self::Ips30 => 135.0,
        }
    }

    pub fn default_head_bump_q(self) -> f64 {
        match self {
            Self::Ips7_5 => 1.35,
            Self::Ips15 => 1.15,
            Self::Ips30 => 0.95,
        }
    }

    pub fn default_head_bump_gain_db(self) -> f64 {
        match self {
            Self::Ips7_5 => 3.2,
            Self::Ips15 => 2.4,
            Self::Ips30 => 1.6,
        }
    }

    pub fn default_gap_loss_cutoff_hz(self) -> f64 {
        match self {
            Self::Ips7_5 => 11_500.0,
            Self::Ips15 => 16_500.0,
            Self::Ips30 => 21_000.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TapeHeadBumpError {
    InvalidSampleRate,
    InvalidHeadBumpGain,
    InvalidHeadBumpQScale,
    InvalidGapLossCutoffScale,
    InvalidAzimuthSkew,
    InvalidCrosstalkDb,
    InvalidCrosstalkFilterHz,
    InvalidSaturationDriveDb,
    BlockLengthMismatch,
}

impl fmt::Display for TapeHeadBumpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate => {
                write!(
                    f,
                    "采样率无效，必须为有限数值且位于 8000 至 384000 赫兹范围内"
                )
            }
            Self::InvalidHeadBumpGain => {
                write!(f, "磁头低频隆起增益无效，必须位于 -12.0 至 12.0 分贝范围内")
            }
            Self::InvalidHeadBumpQScale => {
                write!(
                    f,
                    "磁头低频隆起品质因数缩放系数无效，必须位于 0.25 至 4.0 范围内"
                )
            }
            Self::InvalidGapLossCutoffScale => {
                write!(
                    f,
                    "磁头间隙高频损耗截止缩放系数无效，必须位于 0.25 至 2.0 范围内"
                )
            }
            Self::InvalidAzimuthSkew => {
                write!(f, "方位角时间偏移无效，必须位于 -250.0 至 250.0 微秒范围内")
            }
            Self::InvalidCrosstalkDb => {
                write!(
                    f,
                    "相邻磁道串扰电平无效，必须位于 -120.0 至 -6.0 分贝范围内"
                )
            }
            Self::InvalidCrosstalkFilterHz => {
                write!(
                    f,
                    "串扰滤波截止频率无效，必须位于 100.0 至 20000.0 赫兹范围内且低于奈奎斯特频率"
                )
            }
            Self::InvalidSaturationDriveDb => {
                write!(f, "磁带饱和激励增益无效，必须位于 0.0 至 24.0 分贝范围内")
            }
            Self::BlockLengthMismatch => {
                write!(f, "左右声道音频缓冲区长度不一致，无法执行立体声批量处理")
            }
        }
    }
}

impl core::error::Error for TapeHeadBumpError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TapeHeadBumpConfig {
    pub sample_rate_hz: f64,
    pub tape_speed: TapeSpeedIps,
    pub head_bump_gain_db: f64,
    pub head_bump_q_scale: f64,
    pub gap_loss_cutoff_scale: f64,
    pub azimuth_skew_us: f64,
    pub crosstalk_db: f64,
    pub crosstalk_filter_hz: f64,
    pub saturation_drive_db: f64,
}

impl TapeHeadBumpConfig {
    pub fn for_speed(sample_rate_hz: f64, tape_speed: TapeSpeedIps) -> Self {
        Self {
            sample_rate_hz,
            tape_speed,
            head_bump_gain_db: tape_speed.default_head_bump_gain_db(),
            head_bump_q_scale: 1.0,
            gap_loss_cutoff_scale: 1.0,
            azimuth_skew_us: 0.0,
            crosstalk_db: -42.0,
            crosstalk_filter_hz: 1_200.0,
            saturation_drive_db: 0.0,
        }
    }

    pub fn validate(&self) -> Result<(), TapeHeadBumpError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(TapeHeadBumpError::InvalidSampleRate);
        }
        if !self.head_bump_gain_db.is_finite()
            || self.head_bump_gain_db < MIN_HEAD_BUMP_GAIN_DB
            || self.head_bump_gain_db > MAX_HEAD_BUMP_GAIN_DB
        {
            return Err(TapeHeadBumpError::InvalidHeadBumpGain);
        }
        if !self.head_bump_q_scale.is_finite()
            || self.head_bump_q_scale < MIN_HEAD_BUMP_Q_SCALE
            || self.head_bump_q_scale > MAX_HEAD_BUMP_Q_SCALE
        {
            return Err(TapeHeadBumpError::InvalidHeadBumpQScale);
        }
        if !self.gap_loss_cutoff_scale.is_finite()
            || self.gap_loss_cutoff_scale < MIN_GAP_LOSS_CUTOFF_SCALE
            || self.gap_loss_cutoff_scale > MAX_GAP_LOSS_CUTOFF_SCALE
        {
            return Err(TapeHeadBumpError::InvalidGapLossCutoffScale);
        }
        if !self.azimuth_skew_us.is_finite()
            || self.azimuth_skew_us < MIN_AZIMUTH_SKEW_US
            || self.azimuth_skew_us > MAX_AZIMUTH_SKEW_US
        {
            return Err(TapeHeadBumpError::InvalidAzimuthSkew);
        }
        if !self.crosstalk_db.is_finite()
            || self.crosstalk_db < MIN_CROSSTALK_DB
            || self.crosstalk_db > MAX_CROSSTALK_DB
        {
            return Err(TapeHeadBumpError::InvalidCrosstalkDb);
        }
        let nyquist = self.sample_rate_hz * 0.49;
        if !self.crosstalk_filter_hz.is_finite()
            || self.crosstalk_filter_hz < MIN_CROSSTALK_FILTER_HZ
            || self.crosstalk_filter_hz > MAX_CROSSTALK_FILTER_HZ
            || self.crosstalk_filter_hz >= nyquist
        {
            return Err(TapeHeadBumpError::InvalidCrosstalkFilterHz);
        }
        if !self.saturation_drive_db.is_finite()
            || self.saturation_drive_db < MIN_SATURATION_DRIVE_DB
            || self.saturation_drive_db > MAX_SATURATION_DRIVE_DB
        {
            return Err(TapeHeadBumpError::InvalidSaturationDriveDb);
        }
        Ok(())
    }
}

impl Default for TapeHeadBumpConfig {
    fn default() -> Self {
        Self::for_speed(48_000.0, TapeSpeedIps::Ips15)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TapeHeadBumpTelemetry {
    pub processed_frames: u64,
    pub non_finite_input_count: u64,
    pub effective_head_bump_hz: f64,
    pub effective_head_bump_q: f64,
    pub effective_gap_loss_hz: f64,
    pub effective_azimuth_delay_samples: f64,
    pub peak_output_left: f64,
    pub peak_output_right: f64,
    pub peak_crosstalk_bleed: f64,
    pub peak_saturation_reduction_db: f64,
}

#[derive(Debug, Clone, Copy)]
struct PeakingBiquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl PeakingBiquad {
    fn new(sample_rate_hz: f64, center_hz: f64, q: f64, gain_db: f64) -> Self {
        let mut filter = Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        };
        filter.update_coefficients(sample_rate_hz, center_hz, q, gain_db);
        filter
    }

    fn update_coefficients(&mut self, sample_rate_hz: f64, center_hz: f64, q: f64, gain_db: f64) {
        let clamped_hz = clamp_f64(center_hz, 10.0, sample_rate_hz * 0.45);
        let a_amp = pow10_f64(gain_db / 40.0);
        let w0 = core::f64::consts::TAU * clamped_hz / sample_rate_hz;
        let (sin_w0, cos_w0) = sin_cos_f64(w0);
        let alpha = sin_w0 / (2.0 * q);
        let b0 = 1.0 + alpha * a_amp;
        let b1 = -2.0 * cos_w0;
        let b2 = 1.0 - alpha * a_amp;
        let a0 = 1.0 + alpha / a_amp;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha / a_amp;
        let inv_a0 = 1.0 / a0;
        self.b0 = b0 * inv_a0;
        self.b1 = b1 * inv_a0;
        self.b2 = b2 * inv_a0;
        self.a1 = a1 * inv_a0;
        self.a2 = a2 * inv_a0;
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleLowpass {
    alpha: f64,
    z1: f64,
}

impl OnePoleLowpass {
    fn new(sample_rate_hz: f64, cutoff_hz: f64) -> Self {
        let mut filter = Self {
            alpha: 1.0,
            z1: 0.0,
        };
        filter.update_cutoff(sample_rate_hz, cutoff_hz);
        filter
    }

    fn update_cutoff(&mut self, sample_rate_hz: f64, cutoff_hz: f64) {
        let clamped_hz = clamp_f64(cutoff_hz, 20.0, sample_rate_hz * 0.49);
        let omega = core::f64::consts::TAU * clamped_hz / sample_rate_hz;
        self.alpha = clamp_f64(1.0 - exp_f64(-omega), 1e-6, 1.0);
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
    }

    fn process(&mut self, x: f64) -> f64 {
        self.z1 += self.alpha * (x - self.z1);
        self.z1
    }
}

#[derive(Debug, Clone, Copy)]
struct ThiranAzimuthDelay {
    buffer: [f64; DELAY_BUFFER_LEN],
    write_index: usize,
    int_delay: usize,
    eta: f64,
    allpass_x1: f64,
    allpass_y1: f64,
    use_allpass: bool,
}

impl ThiranAzimuthDelay {
    fn new(delay_samples: f64) -> Self {
        let mut delay = Self {
            buffer: [0.0; DELAY_BUFFER_LEN],
            write_index: 0,
            int_delay: 0,
            eta: 0.0,
            allpass_x1: 0.0,
            allpass_y1: 0.0,
            use_allpass: false,
        };
        delay.update_delay(delay_samples);
        delay
    }

    fn update_delay(&mut self, delay_samples: f64) {
        let clamped = clamp_f64(delay_samples, 0.0, MAX_DELAY_SAMPLES);
        if clamped <= 1e-9 {
            self.int_delay = 0;
            self.eta = 0.0;
            self.use_allpass = false;
            return;
        }
        let mut int_part = floor_f64(clamped) as usize;
        let mut frac_part = clamped - (int_part as f64);
        if frac_part < 0.5 && int_part >= 1 {
            int_part -= 1;
            frac_part += 1.0;
        }
        self.int_delay = int_part;
        self.eta = (1.0 - frac_part) / (1.0 + frac_part);
        self.use_allpass = true;
    }

    fn reset(&mut self) {
        let mut idx = 0;
        while idx < DELAY_BUFFER_LEN {
            self.buffer[idx] = 0.0;
            idx += 1;
        }
        self.write_index = 0;
        self.allpass_x1 = 0.0;
        self.allpass_y1 = 0.0;
    }

    fn process(&mut self, x: f64) -> f64 {
        self.buffer[self.write_index] = x;
        let read_index = (self.write_index + DELAY_BUFFER_LEN - self.int_delay) & DELAY_BUFFER_MASK;
        let delayed = self.buffer[read_index];
        self.write_index = (self.write_index + 1) & DELAY_BUFFER_MASK;
        if !self.use_allpass {
            return delayed;
        }
        let y = self.eta * delayed + self.allpass_x1 - self.eta * self.allpass_y1;
        self.allpass_x1 = delayed;
        self.allpass_y1 = y;
        y
    }
}

#[derive(Debug, Clone)]
pub struct TapeHeadBumpAzimuthCrosstalkProcessor {
    config: TapeHeadBumpConfig,
    head_bump_left: PeakingBiquad,
    head_bump_right: PeakingBiquad,
    gap_loss_left: OnePoleLowpass,
    gap_loss_right: OnePoleLowpass,
    azimuth_left: ThiranAzimuthDelay,
    azimuth_right: ThiranAzimuthDelay,
    crosstalk_filter_left: OnePoleLowpass,
    crosstalk_filter_right: OnePoleLowpass,
    crosstalk_gain: f64,
    saturation_drive: f64,
    telemetry: TapeHeadBumpTelemetry,
}

impl TapeHeadBumpAzimuthCrosstalkProcessor {
    pub fn new(config: TapeHeadBumpConfig) -> Result<Self, TapeHeadBumpError> {
        config.validate()?;
        let effective_bump_hz = config.tape_speed.default_head_bump_hz();
        let effective_bump_q = config.tape_speed.default_head_bump_q() * config.head_bump_q_scale;
        let effective_gap_hz = clamp_f64(
            config.tape_speed.default_gap_loss_cutoff_hz() * config.gap_loss_cutoff_scale,
            200.0,
            config.sample_rate_hz * 0.48,
        );
        let delay_samples_signed = config.azimuth_skew_us * 1e-6 * config.sample_rate_hz;
        let (left_delay, right_delay) = if delay_samples_signed >= 0.0 {
            (0.0, delay_samples_signed)
        } else {
            (-delay_samples_signed, 0.0)
        };
        let crosstalk_gain = if config.crosstalk_db <= MIN_CROSSTALK_DB + 1e-9 {
            0.0
        } else {
            pow10_f64(config.crosstalk_db / 20.0)
        };
        let saturation_drive = pow10_f64(config.saturation_drive_db / 20.0);

        Ok(Self {
            config,
            head_bump_left: PeakingBiquad::new(
                config.sample_rate_hz,
                effective_bump_hz,
                effective_bump_q,
                config.head_bump_gain_db,
            ),
            head_bump_right: PeakingBiquad::new(
                config.sample_rate_hz,
                effective_bump_hz,
                effective_bump_q,
                config.head_bump_gain_db,
            ),
            gap_loss_left: OnePoleLowpass::new(config.sample_rate_hz, effective_gap_hz),
            gap_loss_right: OnePoleLowpass::new(config.sample_rate_hz, effective_gap_hz),
            azimuth_left: ThiranAzimuthDelay::new(left_delay),
            azimuth_right: ThiranAzimuthDelay::new(right_delay),
            crosstalk_filter_left: OnePoleLowpass::new(
                config.sample_rate_hz,
                config.crosstalk_filter_hz,
            ),
            crosstalk_filter_right: OnePoleLowpass::new(
                config.sample_rate_hz,
                config.crosstalk_filter_hz,
            ),
            crosstalk_gain,
            saturation_drive,
            telemetry: TapeHeadBumpTelemetry {
                processed_frames: 0,
                non_finite_input_count: 0,
                effective_head_bump_hz: effective_bump_hz,
                effective_head_bump_q: effective_bump_q,
                effective_gap_loss_hz: effective_gap_hz,
                effective_azimuth_delay_samples: delay_samples_signed,
                peak_output_left: 0.0,
                peak_output_right: 0.0,
                peak_crosstalk_bleed: 0.0,
                peak_saturation_reduction_db: 0.0,
            },
        })
    }

    pub fn update_config(&mut self, config: TapeHeadBumpConfig) -> Result<(), TapeHeadBumpError> {
        config.validate()?;
        let effective_bump_hz = config.tape_speed.default_head_bump_hz();
        let effective_bump_q = config.tape_speed.default_head_bump_q() * config.head_bump_q_scale;
        let effective_gap_hz = clamp_f64(
            config.tape_speed.default_gap_loss_cutoff_hz() * config.gap_loss_cutoff_scale,
            200.0,
            config.sample_rate_hz * 0.48,
        );
        let delay_samples_signed = config.azimuth_skew_us * 1e-6 * config.sample_rate_hz;
        let (left_delay, right_delay) = if delay_samples_signed >= 0.0 {
            (0.0, delay_samples_signed)
        } else {
            (-delay_samples_signed, 0.0)
        };

        self.config = config;
        self.head_bump_left.update_coefficients(
            config.sample_rate_hz,
            effective_bump_hz,
            effective_bump_q,
            config.head_bump_gain_db,
        );
        self.head_bump_right.update_coefficients(
            config.sample_rate_hz,
            effective_bump_hz,
            effective_bump_q,
            config.head_bump_gain_db,
        );
        self.gap_loss_left
            .update_cutoff(config.sample_rate_hz, effective_gap_hz);
        self.gap_loss_right
            .update_cutoff(config.sample_rate_hz, effective_gap_hz);
        self.azimuth_left.update_delay(left_delay);
        self.azimuth_right.update_delay(right_delay);
        self.crosstalk_filter_left
            .update_cutoff(config.sample_rate_hz, config.crosstalk_filter_hz);
        self.crosstalk_filter_right
            .update_cutoff(config.sample_rate_hz, config.crosstalk_filter_hz);
        self.crosstalk_gain = if config.crosstalk_db <= MIN_CROSSTALK_DB + 1e-9 {
            0.0
        } else {
            pow10_f64(config.crosstalk_db / 20.0)
        };
        self.saturation_drive = pow10_f64(config.saturation_drive_db / 20.0);

        self.telemetry.effective_head_bump_hz = effective_bump_hz;
        self.telemetry.effective_head_bump_q = effective_bump_q;
        self.telemetry.effective_gap_loss_hz = effective_gap_hz;
        self.telemetry.effective_azimuth_delay_samples = delay_samples_signed;
        Ok(())
    }

    pub fn config(&self) -> TapeHeadBumpConfig {
        self.config
    }

    pub fn telemetry(&self) -> TapeHeadBumpTelemetry {
        self.telemetry
    }

    pub fn reset(&mut self) {
        self.head_bump_left.reset();
        self.head_bump_right.reset();
        self.gap_loss_left.reset();
        self.gap_loss_right.reset();
        self.azimuth_left.reset();
        self.azimuth_right.reset();
        self.crosstalk_filter_left.reset();
        self.crosstalk_filter_right.reset();
        self.telemetry.processed_frames = 0;
        self.telemetry.non_finite_input_count = 0;
        self.telemetry.peak_output_left = 0.0;
        self.telemetry.peak_output_right = 0.0;
        self.telemetry.peak_crosstalk_bleed = 0.0;
        self.telemetry.peak_saturation_reduction_db = 0.0;
    }

    pub fn process_frame(&mut self, left: f64, right: f64) -> (f64, f64) {
        let safe_left = if left.is_finite() {
            left
        } else {
            self.telemetry.non_finite_input_count =
                self.telemetry.non_finite_input_count.saturating_add(1);
            0.0
        };
        let safe_right = if right.is_finite() {
            right
        } else {
            self.telemetry.non_finite_input_count =
                self.telemetry.non_finite_input_count.saturating_add(1);
            0.0
        };

        let bump_l = self.head_bump_left.process(safe_left);
        let bump_r = self.head_bump_right.process(safe_right);

        let gap_l = self.gap_loss_left.process(bump_l);
        let gap_r = self.gap_loss_right.process(bump_r);

        let az_l = self.azimuth_left.process(gap_l);
        let az_r = self.azimuth_right.process(gap_r);

        let bleed_l_to_r = self.crosstalk_filter_left.process(az_l) * self.crosstalk_gain;
        let bleed_r_to_l = self.crosstalk_filter_right.process(az_r) * self.crosstalk_gain;

        let peak_bleed = max_f64(abs_f64(bleed_l_to_r), abs_f64(bleed_r_to_l));
        if peak_bleed > self.telemetry.peak_crosstalk_bleed {
            self.telemetry.peak_crosstalk_bleed = peak_bleed;
        }

        let mixed_l = az_l + bleed_r_to_l;
        let mixed_r = az_r + bleed_l_to_r;

        let (out_l, red_l) = apply_tape_saturation(mixed_l, self.saturation_drive);
        let (out_r, red_r) = apply_tape_saturation(mixed_r, self.saturation_drive);

        let abs_l = abs_f64(out_l);
        let abs_r = abs_f64(out_r);
        if abs_l > self.telemetry.peak_output_left {
            self.telemetry.peak_output_left = abs_l;
        }
        if abs_r > self.telemetry.peak_output_right {
            self.telemetry.peak_output_right = abs_r;
        }
        let max_red = max_f64(red_l, red_r);
        if max_red > self.telemetry.peak_saturation_reduction_db {
            self.telemetry.peak_saturation_reduction_db = max_red;
        }
        self.telemetry.processed_frames = self.telemetry.processed_frames.saturating_add(1);

        (out_l, out_r)
    }

    pub fn process_block(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), TapeHeadBumpError> {
        if left.len() != right.len() {
            return Err(TapeHeadBumpError::BlockLengthMismatch);
        }
        let mut idx = 0;
        while idx < left.len() {
            let (out_l, out_r) = self.process_frame(left[idx], right[idx]);
            left[idx] = out_l;
            right[idx] = out_r;
            idx += 1;
        }
        Ok(())
    }
}

fn apply_tape_saturation(sample: f64, drive: f64) -> (f64, f64) {
    let driven = sample * drive;
    let saturated = tanh_f64(driven);
    let abs_driven = abs_f64(driven);
    let abs_sat = abs_f64(saturated);
    let reduction_db = if abs_driven > abs_sat && abs_sat > 1e-12 {
        db_from_linear(abs_driven / abs_sat)
    } else {
        0.0
    };
    (saturated, reduction_db)
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn max_f64(a: f64, b: f64) -> f64 {
    if a >= b { a } else { b }
}

fn clamp_f64(x: f64, min_val: f64, max_val: f64) -> f64 {
    if x < min_val {
        min_val
    } else if x > max_val {
        max_val
    } else {
        x
    }
}

fn floor_f64(x: f64) -> f64 {
    let truncated = x as i64;
    let as_float = truncated as f64;
    if x < as_float {
        as_float - 1.0
    } else {
        as_float
    }
}

fn exp_f64(x: f64) -> f64 {
    if x <= -700.0 {
        return 0.0;
    }
    if x >= 700.0 {
        return f64::INFINITY;
    }
    let k = floor_f64(x * core::f64::consts::LOG2_E + 0.5) as i64;
    let r = x - (k as f64) * core::f64::consts::LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1.0;
    while n <= 14.0 {
        term *= r / n;
        sum += term;
        n += 1.0;
    }
    let exp_bits = ((k + 1023) as u64) << 52;
    sum * f64::from_bits(exp_bits)
}

fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * core::f64::consts::LN_10)
}

fn tanh_f64(x: f64) -> f64 {
    if x >= 18.0 {
        return 1.0;
    }
    if x <= -18.0 {
        return -1.0;
    }
    let abs_x = abs_f64(x);
    let e = exp_f64(-2.0 * abs_x);
    let mag = (1.0 - e) / (1.0 + e);
    if x < 0.0 { -mag } else { mag }
}

fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return f64::NEG_INFINITY;
    }
    let bits = x.to_bits();
    let exp = ((bits >> 52) & 0x7ff) as i64 - 1023;
    let mantissa_bits = (bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000;
    let m = f64::from_bits(mantissa_bits);
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let mut power = y;
    let mut sum = 0.0;
    let mut denom = 1.0;
    let mut idx = 0;
    while idx < 10 {
        sum += power / denom;
        power *= y2;
        denom += 2.0;
        idx += 1;
    }
    2.0 * sum + (exp as f64) * core::f64::consts::LN_2
}

fn db_from_linear(linear: f64) -> f64 {
    if linear <= 1e-12 {
        return -240.0;
    }
    20.0 * ln_f64(linear) / core::f64::consts::LN_10
}

fn sin_cos_f64(x: f64) -> (f64, f64) {
    let pi = core::f64::consts::PI;
    let tau = core::f64::consts::TAU;
    let half_pi = core::f64::consts::FRAC_PI_2;
    let k = floor_f64((x + pi) / tau);
    let r = x - k * tau;
    let (angle, cos_sign) = if r > half_pi {
        (pi - r, -1.0)
    } else if r < -half_pi {
        (-pi - r, -1.0)
    } else {
        (r, 1.0)
    };
    let a2 = angle * angle;
    let mut sin_term = angle;
    let mut sin_sum = angle;
    let mut cos_term = 1.0;
    let mut cos_sum = 1.0;
    let mut idx = 1.0;
    while idx <= 8.0 {
        let m1 = 2.0 * idx;
        let m2 = m1 + 1.0;
        cos_term = -cos_term * a2 / ((m1 - 1.0) * m1);
        cos_sum += cos_term;
        sin_term = -sin_term * a2 / (m1 * m2);
        sin_sum += sin_term;
        idx += 1.0;
    }
    (sin_sum, cos_sum * cos_sign)
}
