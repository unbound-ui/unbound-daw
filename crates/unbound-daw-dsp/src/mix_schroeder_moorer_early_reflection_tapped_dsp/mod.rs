#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::fmt;

#[cfg(test)]
mod tests;

const MAX_PRE_DELAY_SAMPLES: usize = 2048;
const MAX_EARLY_BUFFER_SAMPLES: usize = 4096;
const MAX_COMB_DELAY_SAMPLES: usize = 2048;
const MAX_ALLPASS_DELAY_SAMPLES: usize = 512;
const MAX_COMB_COUNT: usize = 8;
const ALLPASS_COUNT: usize = 4;
const EARLY_TAP_COUNT: usize = 16;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 192_000.0;
const MIN_DECAY_TIME_SEC: f64 = 0.05;
const MAX_DECAY_TIME_SEC: f64 = 25.0;
const MIN_PRE_DELAY_MS: f64 = 0.0;
const MAX_PRE_DELAY_MS: f64 = 200.0;
const MIN_ROOM_SIZE: f64 = 0.25;
const MAX_ROOM_SIZE: f64 = 2.0;
const MIN_DAMPING_HZ: f64 = 200.0;
const MAX_DAMPING_HZ: f64 = 20_000.0;
const MIN_LOW_CUT_HZ: f64 = 20.0;
const MAX_LOW_CUT_HZ: f64 = 1_500.0;
const MIN_HIGH_CUT_HZ: f64 = 1_000.0;
const MAX_HIGH_CUT_HZ: f64 = 22_000.0;
const MIN_LEVEL_DB: f64 = -60.0;
const MAX_LEVEL_DB: f64 = 12.0;
const MIN_OUTPUT_GAIN_DB: f64 = -36.0;
const MAX_OUTPUT_GAIN_DB: f64 = 18.0;
const MIN_MOD_RATE_HZ: f64 = 0.0;
const MAX_MOD_RATE_HZ: f64 = 6.0;
const MIN_MOD_DEPTH_MS: f64 = 0.0;
const MAX_MOD_DEPTH_MS: f64 = 4.0;
const MAX_STEREO_WIDTH: f64 = 2.0;
const MAX_COMB_FEEDBACK: f64 = 0.992;
const MAX_ALLPASS_GAIN: f64 = 0.85;
const DENORMAL_THRESHOLD_F32: f32 = 1.0e-20;
const DENORMAL_THRESHOLD_F64: f64 = 1.0e-30;
const PI_F64: f64 = core::f64::consts::PI;
const TAU_F64: f64 = core::f64::consts::TAU;
const LN2_F64: f64 = core::f64::consts::LN_2;
const LN10_F64: f64 = core::f64::consts::LN_10;

const BASE_COMB_DELAYS_MS: [f64; MAX_COMB_COUNT] = [29.7, 37.1, 41.1, 43.7, 47.9, 53.3, 59.9, 67.3];
const RIGHT_COMB_SPREAD_MS: [f64; MAX_COMB_COUNT] =
    [0.53, 0.71, 0.89, 1.07, 1.31, 1.57, 1.91, 2.23];
const BASE_ALLPASS_DELAYS_MS: [f64; ALLPASS_COUNT] = [5.0, 1.7, 8.3, 12.1];
const RIGHT_ALLPASS_SPREAD_MS: [f64; ALLPASS_COUNT] = [0.27, 0.41, 0.63, 0.83];

const BASE_EARLY_TAPS_MS: [f64; EARLY_TAP_COUNT] = [
    2.1, 4.3, 6.7, 9.2, 11.8, 14.9, 18.4, 22.1, 26.3, 31.2, 36.7, 42.5, 49.1, 56.4, 64.8, 74.2,
];
const BASE_EARLY_GAINS: [f64; EARLY_TAP_COUNT] = [
    0.84, 0.76, 0.71, 0.65, 0.59, 0.54, 0.49, 0.45, 0.40, 0.36, 0.32, 0.28, 0.25, 0.22, 0.19, 0.16,
];
const BASE_EARLY_PANS: [f64; EARLY_TAP_COUNT] = [
    -0.82, 0.74, -0.58, 0.66, -0.90, 0.42, -0.35, 0.88, -0.68, 0.52, -0.24, 0.79, -0.73, 0.31,
    -0.46, 0.61,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReverbError {
    InvalidSampleRate,
    InvalidPreDelayMs,
    InvalidRoomSize,
    InvalidDecayTimeSec,
    InvalidDampingCutoffHz,
    InvalidDiffusion,
    InvalidEarlyLevelDb,
    InvalidLateLevelDb,
    InvalidMix,
    InvalidStereoWidth,
    InvalidOutputGainDb,
    InvalidLowCutHz,
    InvalidHighCutHz,
    InvalidModRateHz,
    InvalidModDepthMs,
    InvalidTapDelayMs,
    InvalidTapGain,
    InvalidTapPan,
    InvalidCombConfig,
    InvalidAllpassConfig,
    BufferLengthMismatch,
    InterleavedLengthOdd,
    NonFiniteInputSample,
}

impl ReverbError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 Hz 到 192000 Hz 之间且为有限值",
            Self::InvalidPreDelayMs => "预延迟无效，必须在 0 ms 到 200 ms 之间且为有限值",
            Self::InvalidRoomSize => "房间尺寸系数无效，必须在 0.25 到 2.0 之间且为有限值",
            Self::InvalidDecayTimeSec => {
                "混响衰减时间 RT60 无效，必须在 0.05 s 到 25.0 s 之间且为有限值"
            }
            Self::InvalidDampingCutoffHz => {
                "高频阻尼截止频率无效，必须在 200 Hz 到 20000 Hz 之间且为有限值"
            }
            Self::InvalidDiffusion => "扩散系数无效，必须在 0.0 到 1.0 之间且为有限值",
            Self::InvalidEarlyLevelDb => "早期反射电平无效，必须在 -60 dB 到 +12 dB 之间且为有限值",
            Self::InvalidLateLevelDb => "尾音混响电平无效，必须在 -60 dB 到 +12 dB 之间且为有限值",
            Self::InvalidMix => "干湿比参数无效，必须在 0.0 到 1.0 之间且为有限值",
            Self::InvalidStereoWidth => "立体声宽度无效，必须在 0.0 到 2.0 之间且为有限值",
            Self::InvalidOutputGainDb => "输出增益无效，必须在 -36 dB 到 +18 dB 之间且为有限值",
            Self::InvalidLowCutHz => "湿声低切频率无效，必须在 20 Hz 到 1500 Hz 之间且为有限值",
            Self::InvalidHighCutHz => "湿声高切频率无效，必须在 1000 Hz 到 22000 Hz 之间且为有限值",
            Self::InvalidModRateHz => "尾音调制速率无效，必须在 0.0 Hz 到 6.0 Hz 之间且为有限值",
            Self::InvalidModDepthMs => "尾音调制深度无效，必须在 0.0 ms 到 4.0 ms 之间且为有限值",
            Self::InvalidTapDelayMs => "早期反射抽头延迟无效，必须为非负有限值且不超过 180 ms",
            Self::InvalidTapGain => "早期反射抽头增益无效，必须为有限值且绝对值不超过 2.0",
            Self::InvalidTapPan => "早期反射抽头声像无效，必须在 -1.0 到 1.0 之间且为有限值",
            Self::InvalidCombConfig => "低通梳状滤波器配置无效，延迟采样数或反馈系数超出安全边界",
            Self::InvalidAllpassConfig => "全通扩散滤波器配置无效，延迟采样数或增益超出稳定边界",
            Self::BufferLengthMismatch => "输入与输出音频缓冲区长度不一致",
            Self::InterleavedLengthOdd => "交错立体声缓冲区长度必须为偶数",
            Self::NonFiniteInputSample => "检测到非有限输入采样（NaN 或 Inf）",
        }
    }
}

impl fmt::Display for ReverbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for ReverbError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoomPreset {
    SmallVocalBooth,
    StudioLiveRoom,
    WoodenChamber,
    ConcertHall,
    Cathedral,
    PlateHybrid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EarlyReflectionMode {
    Balanced,
    WideStereo,
    FocusedCenter,
    DiffuseCloud,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TailTopology {
    ClassicMoorer6Comb4Allpass,
    Dense8Comb4Allpass,
    Airy4Comb4Allpass,
}

impl TailTopology {
    pub fn comb_count(self) -> usize {
        match self {
            Self::ClassicMoorer6Comb4Allpass => 6,
            Self::Dense8Comb4Allpass => 8,
            Self::Airy4Comb4Allpass => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StereoRoutingMode {
    TrueStereo,
    MonoToStereo,
    MidSideTail,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EarlyTapSpec {
    pub delay_ms: f64,
    pub gain_l: f64,
    pub gain_r: f64,
    pub pan: f64,
    pub polarity_invert: bool,
}

impl EarlyTapSpec {
    pub fn validate(&self) -> Result<(), ReverbError> {
        if !self.delay_ms.is_finite() || self.delay_ms < 0.0 || self.delay_ms > 180.0 {
            return Err(ReverbError::InvalidTapDelayMs);
        }
        if !self.gain_l.is_finite()
            || !self.gain_r.is_finite()
            || abs_f64(self.gain_l) > 2.0
            || abs_f64(self.gain_r) > 2.0
        {
            return Err(ReverbError::InvalidTapGain);
        }
        if !self.pan.is_finite() || self.pan < -1.0 || self.pan > 1.0 {
            return Err(ReverbError::InvalidTapPan);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReverbConfig {
    pub sample_rate_hz: f64,
    pub pre_delay_ms: f64,
    pub room_size: f64,
    pub decay_time_sec: f64,
    pub damping_cutoff_hz: f64,
    pub diffusion: f64,
    pub early_level_db: f64,
    pub late_level_db: f64,
    pub wet_mix: f64,
    pub stereo_width: f64,
    pub output_gain_db: f64,
    pub low_cut_hz: f64,
    pub high_cut_hz: f64,
    pub mod_rate_hz: f64,
    pub mod_depth_ms: f64,
    pub early_mode: EarlyReflectionMode,
    pub tail_topology: TailTopology,
    pub stereo_routing: StereoRoutingMode,
    pub strict_finite_input: bool,
    pub bypass: bool,
    pub freeze: bool,
}

impl ReverbConfig {
    pub fn from_preset(preset: RoomPreset, sample_rate_hz: f64) -> Result<Self, ReverbError> {
        let cfg = match preset {
            RoomPreset::SmallVocalBooth => Self {
                sample_rate_hz,
                pre_delay_ms: 4.0,
                room_size: 0.45,
                decay_time_sec: 0.48,
                damping_cutoff_hz: 6_800.0,
                diffusion: 0.62,
                early_level_db: 0.0,
                late_level_db: -6.5,
                wet_mix: 0.22,
                stereo_width: 0.90,
                output_gain_db: 0.0,
                low_cut_hz: 120.0,
                high_cut_hz: 10_500.0,
                mod_rate_hz: 0.45,
                mod_depth_ms: 0.12,
                early_mode: EarlyReflectionMode::FocusedCenter,
                tail_topology: TailTopology::Airy4Comb4Allpass,
                stereo_routing: StereoRoutingMode::TrueStereo,
                strict_finite_input: false,
                bypass: false,
                freeze: false,
            },
            RoomPreset::StudioLiveRoom => Self {
                sample_rate_hz,
                pre_delay_ms: 12.0,
                room_size: 0.85,
                decay_time_sec: 1.15,
                damping_cutoff_hz: 7_400.0,
                diffusion: 0.72,
                early_level_db: -1.0,
                late_level_db: -3.0,
                wet_mix: 0.28,
                stereo_width: 1.10,
                output_gain_db: 0.0,
                low_cut_hz: 90.0,
                high_cut_hz: 12_000.0,
                mod_rate_hz: 0.65,
                mod_depth_ms: 0.25,
                early_mode: EarlyReflectionMode::Balanced,
                tail_topology: TailTopology::ClassicMoorer6Comb4Allpass,
                stereo_routing: StereoRoutingMode::TrueStereo,
                strict_finite_input: false,
                bypass: false,
                freeze: false,
            },
            RoomPreset::WoodenChamber => Self {
                sample_rate_hz,
                pre_delay_ms: 18.0,
                room_size: 1.05,
                decay_time_sec: 1.75,
                damping_cutoff_hz: 5_200.0,
                diffusion: 0.78,
                early_level_db: -0.5,
                late_level_db: -2.0,
                wet_mix: 0.34,
                stereo_width: 1.25,
                output_gain_db: 0.0,
                low_cut_hz: 110.0,
                high_cut_hz: 9_200.0,
                mod_rate_hz: 0.55,
                mod_depth_ms: 0.35,
                early_mode: EarlyReflectionMode::WideStereo,
                tail_topology: TailTopology::ClassicMoorer6Comb4Allpass,
                stereo_routing: StereoRoutingMode::TrueStereo,
                strict_finite_input: false,
                bypass: false,
                freeze: false,
            },
            RoomPreset::ConcertHall => Self {
                sample_rate_hz,
                pre_delay_ms: 34.0,
                room_size: 1.45,
                decay_time_sec: 2.85,
                damping_cutoff_hz: 4_800.0,
                diffusion: 0.84,
                early_level_db: -1.5,
                late_level_db: 0.0,
                wet_mix: 0.38,
                stereo_width: 1.35,
                output_gain_db: 0.0,
                low_cut_hz: 75.0,
                high_cut_hz: 11_000.0,
                mod_rate_hz: 0.42,
                mod_depth_ms: 0.55,
                early_mode: EarlyReflectionMode::WideStereo,
                tail_topology: TailTopology::Dense8Comb4Allpass,
                stereo_routing: StereoRoutingMode::TrueStereo,
                strict_finite_input: false,
                bypass: false,
                freeze: false,
            },
            RoomPreset::Cathedral => Self {
                sample_rate_hz,
                pre_delay_ms: 52.0,
                room_size: 1.85,
                decay_time_sec: 5.60,
                damping_cutoff_hz: 3_400.0,
                diffusion: 0.88,
                early_level_db: -3.5,
                late_level_db: 1.5,
                wet_mix: 0.46,
                stereo_width: 1.50,
                output_gain_db: -1.0,
                low_cut_hz: 95.0,
                high_cut_hz: 8_500.0,
                mod_rate_hz: 0.28,
                mod_depth_ms: 0.85,
                early_mode: EarlyReflectionMode::DiffuseCloud,
                tail_topology: TailTopology::Dense8Comb4Allpass,
                stereo_routing: StereoRoutingMode::MonoToStereo,
                strict_finite_input: false,
                bypass: false,
                freeze: false,
            },
            RoomPreset::PlateHybrid => Self {
                sample_rate_hz,
                pre_delay_ms: 8.0,
                room_size: 0.92,
                decay_time_sec: 2.15,
                damping_cutoff_hz: 9_800.0,
                diffusion: 0.92,
                early_level_db: -9.0,
                late_level_db: 0.5,
                wet_mix: 0.32,
                stereo_width: 1.40,
                output_gain_db: 0.0,
                low_cut_hz: 160.0,
                high_cut_hz: 14_500.0,
                mod_rate_hz: 1.15,
                mod_depth_ms: 0.45,
                early_mode: EarlyReflectionMode::DiffuseCloud,
                tail_topology: TailTopology::Dense8Comb4Allpass,
                stereo_routing: StereoRoutingMode::MidSideTail,
                strict_finite_input: false,
                bypass: false,
                freeze: false,
            },
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), ReverbError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(ReverbError::InvalidSampleRate);
        }
        if !self.pre_delay_ms.is_finite()
            || self.pre_delay_ms < MIN_PRE_DELAY_MS
            || self.pre_delay_ms > MAX_PRE_DELAY_MS
        {
            return Err(ReverbError::InvalidPreDelayMs);
        }
        if !self.room_size.is_finite()
            || self.room_size < MIN_ROOM_SIZE
            || self.room_size > MAX_ROOM_SIZE
        {
            return Err(ReverbError::InvalidRoomSize);
        }
        if !self.decay_time_sec.is_finite()
            || self.decay_time_sec < MIN_DECAY_TIME_SEC
            || self.decay_time_sec > MAX_DECAY_TIME_SEC
        {
            return Err(ReverbError::InvalidDecayTimeSec);
        }
        if !self.damping_cutoff_hz.is_finite()
            || self.damping_cutoff_hz < MIN_DAMPING_HZ
            || self.damping_cutoff_hz > MAX_DAMPING_HZ
        {
            return Err(ReverbError::InvalidDampingCutoffHz);
        }
        if !self.diffusion.is_finite() || self.diffusion < 0.0 || self.diffusion > 1.0 {
            return Err(ReverbError::InvalidDiffusion);
        }
        if !self.early_level_db.is_finite()
            || self.early_level_db < MIN_LEVEL_DB
            || self.early_level_db > MAX_LEVEL_DB
        {
            return Err(ReverbError::InvalidEarlyLevelDb);
        }
        if !self.late_level_db.is_finite()
            || self.late_level_db < MIN_LEVEL_DB
            || self.late_level_db > MAX_LEVEL_DB
        {
            return Err(ReverbError::InvalidLateLevelDb);
        }
        if !self.wet_mix.is_finite() || self.wet_mix < 0.0 || self.wet_mix > 1.0 {
            return Err(ReverbError::InvalidMix);
        }
        if !self.stereo_width.is_finite()
            || self.stereo_width < 0.0
            || self.stereo_width > MAX_STEREO_WIDTH
        {
            return Err(ReverbError::InvalidStereoWidth);
        }
        if !self.output_gain_db.is_finite()
            || self.output_gain_db < MIN_OUTPUT_GAIN_DB
            || self.output_gain_db > MAX_OUTPUT_GAIN_DB
        {
            return Err(ReverbError::InvalidOutputGainDb);
        }
        if !self.low_cut_hz.is_finite()
            || self.low_cut_hz < MIN_LOW_CUT_HZ
            || self.low_cut_hz > MAX_LOW_CUT_HZ
        {
            return Err(ReverbError::InvalidLowCutHz);
        }
        if !self.high_cut_hz.is_finite()
            || self.high_cut_hz < MIN_HIGH_CUT_HZ
            || self.high_cut_hz > MAX_HIGH_CUT_HZ
            || self.high_cut_hz <= self.low_cut_hz
        {
            return Err(ReverbError::InvalidHighCutHz);
        }
        if !self.mod_rate_hz.is_finite()
            || self.mod_rate_hz < MIN_MOD_RATE_HZ
            || self.mod_rate_hz > MAX_MOD_RATE_HZ
        {
            return Err(ReverbError::InvalidModRateHz);
        }
        if !self.mod_depth_ms.is_finite()
            || self.mod_depth_ms < MIN_MOD_DEPTH_MS
            || self.mod_depth_ms > MAX_MOD_DEPTH_MS
        {
            return Err(ReverbError::InvalidModDepthMs);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReverbTelemetry {
    pub early_rms_l: f32,
    pub early_rms_r: f32,
    pub late_rms_l: f32,
    pub late_rms_r: f32,
    pub output_peak_l: f32,
    pub output_peak_r: f32,
    pub active_combs: usize,
    pub effective_rt60_sec: f64,
    pub sanitized_sample_count: u64,
    pub processed_frames: u64,
}

impl ReverbTelemetry {
    pub fn zeroed(active_combs: usize, effective_rt60_sec: f64) -> Self {
        Self {
            early_rms_l: 0.0,
            early_rms_r: 0.0,
            late_rms_l: 0.0,
            late_rms_r: 0.0,
            output_peak_l: 0.0,
            output_peak_r: 0.0,
            active_combs,
            effective_rt60_sec,
            sanitized_sample_count: 0,
            processed_frames: 0,
        }
    }
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn abs_f32(x: f32) -> f32 {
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

fn floor_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return x;
    }
    let truncated = x as i64;
    let t_f64 = truncated as f64;
    if t_f64 > x { t_f64 - 1.0 } else { t_f64 }
}

fn flush_denormal_f32(x: f32) -> f32 {
    if !x.is_finite() || abs_f32(x) < DENORMAL_THRESHOLD_F32 {
        0.0
    } else {
        x
    }
}

fn flush_denormal_f64(x: f64) -> f64 {
    if !x.is_finite() || abs_f64(x) < DENORMAL_THRESHOLD_F64 {
        0.0
    } else {
        x
    }
}

fn sanitize_f32(x: f32) -> (f32, bool) {
    if x.is_finite() {
        (flush_denormal_f32(x), false)
    } else {
        (0.0, true)
    }
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut guess = f64::from_bits((x.to_bits() >> 1) + 0x1ff8_0000_0000_0000);
    if !guess.is_finite() || guess <= 0.0 {
        guess = x;
    }
    let mut i = 0;
    while i < 6 {
        guess = 0.5 * (guess + x / guess);
        i += 1;
    }
    guess
}

fn exp_f64(x: f64) -> f64 {
    if x < -700.0 {
        return 0.0;
    }
    if x > 700.0 {
        return f64::MAX;
    }
    let k_f = floor_f64(x / LN2_F64 + 0.5);
    let k = k_f as i64;
    let r = x - k_f * LN2_F64;
    let r2 = r * r;
    let r3 = r2 * r;
    let r4 = r2 * r2;
    let r5 = r4 * r;
    let r6 = r3 * r3;
    let r7 = r6 * r;
    let r8 = r4 * r4;
    let r9 = r8 * r;
    let r10 = r8 * r2;
    let r11 = r10 * r;
    let poly = 1.0
        + r
        + r2 * 0.5
        + r3 * (1.0 / 6.0)
        + r4 * (1.0 / 24.0)
        + r5 * (1.0 / 120.0)
        + r6 * (1.0 / 720.0)
        + r7 * (1.0 / 5040.0)
        + r8 * (1.0 / 40_320.0)
        + r9 * (1.0 / 362_880.0)
        + r10 * (1.0 / 3_628_800.0)
        + r11 * (1.0 / 39_916_800.0);
    let exp_bits = ((k + 1023) as u64) << 52;
    poly * f64::from_bits(exp_bits)
}

fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return -700.0;
    }
    let bits = x.to_bits();
    let exp_raw = ((bits >> 52) & 0x7ff) as i64;
    let mut k = exp_raw - 1023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000;
    let mut m = f64::from_bits(mant_bits);
    if m > core::f64::consts::SQRT_2 {
        m *= 0.5;
        k += 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut term = t;
    let mut sum = term;
    let mut n = 3;
    while n <= 13 {
        term *= t2;
        sum += term / (n as f64);
        n += 2;
    }
    2.0 * sum + (k as f64) * LN2_F64
}

fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN10_F64)
}

fn sin_cos_f64(angle: f64) -> (f64, f64) {
    let wrapped = angle - floor_f64((angle + PI_F64) / TAU_F64) * TAU_F64;
    let (quad_s, quad_c, r) = if wrapped > PI_F64 * 0.5 {
        (1.0, -1.0, PI_F64 - wrapped)
    } else if wrapped < -PI_F64 * 0.5 {
        (-1.0, -1.0, -PI_F64 - wrapped)
    } else {
        (1.0, 1.0, wrapped)
    };
    let r2 = r * r;
    let s = r * (1.0 - r2 * (1.0 / 6.0 - r2 * (1.0 / 120.0 - r2 * (1.0 / 5040.0))));
    let c = 1.0 - r2 * (0.5 - r2 * (1.0 / 24.0 - r2 * (1.0 / 720.0)));
    (quad_s * s, quad_c * c)
}

fn db_to_linear_f64(db: f64) -> f64 {
    if db <= -120.0 {
        0.0
    } else {
        pow10_f64(db * 0.05)
    }
}

fn ms_to_samples(ms: f64, sample_rate_hz: f64) -> f64 {
    ms * 0.001 * sample_rate_hz
}

fn clamp_delay_samples(raw: f64, max_len: usize) -> usize {
    let min_d = 4.0;
    let max_d = (max_len - 4) as f64;
    let clamped = clamp_f64(raw + 0.5, min_d, max_d);
    clamped as usize
}

fn soft_limit_f32(x: f32) -> f32 {
    let abs_x = abs_f32(x);
    if abs_x <= 0.98 {
        flush_denormal_f32(x)
    } else {
        let sign = if x < 0.0 { -1.0 } else { 1.0 };
        let excess = (abs_x - 0.98) as f64;
        let compressed = 0.98 + 0.20 * (1.0 - exp_f64(-excess * 5.0));
        sign * (compressed as f32)
    }
}

#[derive(Clone, Copy)]
struct DelayLine<const N: usize> {
    buffer: [f32; N],
    write_pos: usize,
}

impl<const N: usize> DelayLine<N> {
    fn new() -> Self {
        Self {
            buffer: [0.0; N],
            write_pos: 0,
        }
    }

    fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write_pos = 0;
    }

    fn push(&mut self, sample: f32) {
        self.buffer[self.write_pos] = flush_denormal_f32(sample);
        self.write_pos += 1;
        if self.write_pos >= N {
            self.write_pos = 0;
        }
    }

    fn read_at(&self, delay_samples: usize) -> f32 {
        let clamped = if delay_samples >= N {
            N - 1
        } else {
            delay_samples
        };
        let mut idx = self.write_pos as isize - 1 - clamped as isize;
        while idx < 0 {
            idx += N as isize;
        }
        self.buffer[idx as usize]
    }

    fn read_linear(&self, delay_samples: f64) -> f32 {
        let max_d = (N - 3) as f64;
        let clamped = clamp_f64(delay_samples, 0.0, max_d);
        let base = floor_f64(clamped) as usize;
        let frac = (clamped - base as f64) as f32;
        let y0 = self.read_at(base);
        let y1 = self.read_at(base + 1);
        flush_denormal_f32(y0 + (y1 - y0) * frac)
    }
}

#[derive(Clone, Copy)]
struct OnePoleLowpass {
    coeff: f64,
    state: f64,
}

impl OnePoleLowpass {
    fn new(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let mut s = Self {
            coeff: 0.0,
            state: 0.0,
        };
        s.set_cutoff(cutoff_hz, sample_rate_hz);
        s
    }

    fn set_cutoff(&mut self, cutoff_hz: f64, sample_rate_hz: f64) {
        let nyquist = sample_rate_hz * 0.49;
        let fc = clamp_f64(cutoff_hz, 20.0, nyquist);
        let coeff = exp_f64(-TAU_F64 * fc / sample_rate_hz);
        self.coeff = clamp_f64(coeff, 0.0, 0.999);
    }

    fn coeff(&self) -> f64 {
        self.coeff
    }

    fn reset(&mut self) {
        self.state = 0.0;
    }

    fn process(&mut self, input: f64) -> f64 {
        let out = (1.0 - self.coeff) * input + self.coeff * self.state;
        self.state = flush_denormal_f64(out);
        self.state
    }
}

#[derive(Clone, Copy)]
struct OnePoleHighpass {
    coeff: f64,
    prev_in: f64,
    prev_out: f64,
}

impl OnePoleHighpass {
    fn new(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let mut s = Self {
            coeff: 0.995,
            prev_in: 0.0,
            prev_out: 0.0,
        };
        s.set_cutoff(cutoff_hz, sample_rate_hz);
        s
    }

    fn set_cutoff(&mut self, cutoff_hz: f64, sample_rate_hz: f64) {
        let nyquist = sample_rate_hz * 0.45;
        let fc = clamp_f64(cutoff_hz, 5.0, nyquist);
        self.coeff = clamp_f64(exp_f64(-TAU_F64 * fc / sample_rate_hz), 0.0, 0.9995);
    }

    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }

    fn process(&mut self, input: f64) -> f64 {
        let out = self.coeff * (self.prev_out + input - self.prev_in);
        self.prev_in = flush_denormal_f64(input);
        self.prev_out = flush_denormal_f64(out);
        self.prev_out
    }
}

#[derive(Clone, Copy)]
struct LowpassCombFilter {
    delay: DelayLine<MAX_COMB_DELAY_SAMPLES>,
    delay_samples: usize,
    feedback: f64,
    damping: OnePoleLowpass,
}

impl LowpassCombFilter {
    fn new(
        delay_samples: usize,
        feedback: f64,
        damping_hz: f64,
        sample_rate_hz: f64,
    ) -> Result<Self, ReverbError> {
        if delay_samples < 4 || delay_samples >= MAX_COMB_DELAY_SAMPLES - 3 {
            return Err(ReverbError::InvalidCombConfig);
        }
        if !feedback.is_finite() || abs_f64(feedback) > MAX_COMB_FEEDBACK {
            return Err(ReverbError::InvalidCombConfig);
        }
        Ok(Self {
            delay: DelayLine::new(),
            delay_samples,
            feedback,
            damping: OnePoleLowpass::new(damping_hz, sample_rate_hz),
        })
    }

    fn configure(
        &mut self,
        delay_samples: usize,
        feedback: f64,
        damping_hz: f64,
        sample_rate_hz: f64,
    ) {
        let max_d = MAX_COMB_DELAY_SAMPLES - 4;
        self.delay_samples = if delay_samples < 4 {
            4
        } else if delay_samples > max_d {
            max_d
        } else {
            delay_samples
        };
        self.feedback = clamp_f64(feedback, -MAX_COMB_FEEDBACK, MAX_COMB_FEEDBACK);
        self.damping.set_cutoff(damping_hz, sample_rate_hz);
    }

    fn reset(&mut self) {
        self.delay.reset();
        self.damping.reset();
    }

    fn delay_samples(&self) -> usize {
        self.delay_samples
    }

    fn process_sample(&mut self, input: f64, mod_offset_samples: f64, freeze: bool) -> f64 {
        let read_delay = clamp_f64(
            self.delay_samples as f64 + mod_offset_samples,
            2.0,
            (MAX_COMB_DELAY_SAMPLES - 4) as f64,
        );
        let delayed = self.delay.read_linear(read_delay) as f64;
        let filtered = if freeze {
            delayed
        } else {
            self.damping.process(delayed)
        };
        let fb = if freeze { 0.9999 } else { self.feedback };
        let write_val = flush_denormal_f64(if freeze {
            filtered * fb
        } else {
            input + filtered * fb
        });
        self.delay.push(write_val as f32);
        delayed
    }
}

#[derive(Clone, Copy)]
struct SchroederAllpassFilter {
    delay: DelayLine<MAX_ALLPASS_DELAY_SAMPLES>,
    delay_samples: usize,
    gain: f64,
}

impl SchroederAllpassFilter {
    fn new(delay_samples: usize, gain: f64) -> Result<Self, ReverbError> {
        if delay_samples < 2 || delay_samples >= MAX_ALLPASS_DELAY_SAMPLES - 3 {
            return Err(ReverbError::InvalidAllpassConfig);
        }
        if !gain.is_finite() || abs_f64(gain) > MAX_ALLPASS_GAIN {
            return Err(ReverbError::InvalidAllpassConfig);
        }
        Ok(Self {
            delay: DelayLine::new(),
            delay_samples,
            gain,
        })
    }

    fn configure(&mut self, delay_samples: usize, gain: f64) {
        let max_d = MAX_ALLPASS_DELAY_SAMPLES - 4;
        self.delay_samples = if delay_samples < 2 {
            2
        } else if delay_samples > max_d {
            max_d
        } else {
            delay_samples
        };
        self.gain = clamp_f64(gain, -MAX_ALLPASS_GAIN, MAX_ALLPASS_GAIN);
    }

    fn reset(&mut self) {
        self.delay.reset();
    }

    fn process_sample(&mut self, input: f64) -> f64 {
        let delayed = self.delay.read_at(self.delay_samples) as f64;
        let buf_in = flush_denormal_f64(input + self.gain * delayed);
        self.delay.push(buf_in as f32);
        flush_denormal_f64(delayed - self.gain * buf_in)
    }
}

#[derive(Clone, Copy)]
struct ParamSmoother {
    current: f64,
    coeff: f64,
}

impl ParamSmoother {
    fn new(initial: f64, time_ms: f64, sample_rate_hz: f64) -> Self {
        let mut s = Self {
            current: initial,
            coeff: 0.0,
        };
        s.set_time_ms(time_ms, sample_rate_hz);
        s
    }

    fn set_time_ms(&mut self, time_ms: f64, sample_rate_hz: f64) {
        let samples = ms_to_samples(time_ms, sample_rate_hz);
        self.coeff = if samples <= 1.0 {
            0.0
        } else {
            exp_f64(-1.0 / samples)
        };
    }

    fn reset(&mut self, value: f64) {
        self.current = value;
    }

    fn next(&mut self, target: f64) -> f64 {
        self.current = target + self.coeff * (self.current - target);
        self.current
    }
}

#[derive(Clone, Copy)]
struct EarlyReflectionEngine {
    delay_l: DelayLine<MAX_EARLY_BUFFER_SAMPLES>,
    delay_r: DelayLine<MAX_EARLY_BUFFER_SAMPLES>,
    taps: [EarlyTapSpec; EARLY_TAP_COUNT],
    tap_samples: [f64; EARLY_TAP_COUNT],
    air_lp_l: OnePoleLowpass,
    air_lp_r: OnePoleLowpass,
}

impl EarlyReflectionEngine {
    fn new(config: &ReverbConfig) -> Self {
        let mut engine = Self {
            delay_l: DelayLine::new(),
            delay_r: DelayLine::new(),
            taps: [EarlyTapSpec {
                delay_ms: 0.0,
                gain_l: 0.0,
                gain_r: 0.0,
                pan: 0.0,
                polarity_invert: false,
            }; EARLY_TAP_COUNT],
            tap_samples: [0.0; EARLY_TAP_COUNT],
            air_lp_l: OnePoleLowpass::new(config.damping_cutoff_hz, config.sample_rate_hz),
            air_lp_r: OnePoleLowpass::new(config.damping_cutoff_hz, config.sample_rate_hz),
        };
        engine.recompute(config);
        engine
    }

    fn recompute(&mut self, config: &ReverbConfig) {
        let width_scale = match config.early_mode {
            EarlyReflectionMode::Balanced => 1.0,
            EarlyReflectionMode::WideStereo => 1.32,
            EarlyReflectionMode::FocusedCenter => 0.48,
            EarlyReflectionMode::DiffuseCloud => 1.15,
        };
        let norm = 1.0 / 3.2;
        let mut i = 0;
        while i < EARLY_TAP_COUNT {
            let scaled_ms = clamp_f64(BASE_EARLY_TAPS_MS[i] * config.room_size, 1.0, 175.0);
            let pan = clamp_f64(BASE_EARLY_PANS[i] * width_scale, -1.0, 1.0);
            let angle = (pan + 1.0) * 0.25 * PI_F64;
            let (s_ang, c_ang) = sin_cos_f64(angle);
            let base_gain = BASE_EARLY_GAINS[i] * norm;
            let invert = match config.early_mode {
                EarlyReflectionMode::DiffuseCloud => (i & 1) == 1,
                _ => (i % 4) == 2,
            };
            let sign = if invert { -1.0 } else { 1.0 };
            let tap = EarlyTapSpec {
                delay_ms: scaled_ms,
                gain_l: base_gain * c_ang * sign,
                gain_r: base_gain * s_ang * sign,
                pan,
                polarity_invert: invert,
            };
            self.taps[i] = tap;
            let max_d = (MAX_EARLY_BUFFER_SAMPLES - 4) as f64;
            self.tap_samples[i] =
                clamp_f64(ms_to_samples(scaled_ms, config.sample_rate_hz), 1.0, max_d);
            i += 1;
        }
        let air_fc = clamp_f64(
            config.damping_cutoff_hz * 1.15,
            MIN_DAMPING_HZ,
            MAX_DAMPING_HZ,
        );
        self.air_lp_l.set_cutoff(air_fc, config.sample_rate_hz);
        self.air_lp_r.set_cutoff(air_fc, config.sample_rate_hz);
    }

    fn reset(&mut self) {
        self.delay_l.reset();
        self.delay_r.reset();
        self.air_lp_l.reset();
        self.air_lp_r.reset();
    }

    fn set_custom_taps(
        &mut self,
        taps: &[EarlyTapSpec; EARLY_TAP_COUNT],
        sample_rate_hz: f64,
    ) -> Result<(), ReverbError> {
        let mut i = 0;
        while i < EARLY_TAP_COUNT {
            taps[i].validate()?;
            i += 1;
        }
        let max_d = (MAX_EARLY_BUFFER_SAMPLES - 4) as f64;
        i = 0;
        while i < EARLY_TAP_COUNT {
            self.taps[i] = taps[i];
            self.tap_samples[i] =
                clamp_f64(ms_to_samples(taps[i].delay_ms, sample_rate_hz), 1.0, max_d);
            i += 1;
        }
        Ok(())
    }

    fn process_sample(&mut self, in_l: f64, in_r: f64) -> (f64, f64) {
        self.delay_l.push(in_l as f32);
        self.delay_r.push(in_r as f32);
        let mut sum_l = 0.0;
        let mut sum_r = 0.0;
        let mut i = 0;
        while i < EARLY_TAP_COUNT {
            let tap = &self.taps[i];
            let d = self.tap_samples[i];
            let src_l = self.delay_l.read_linear(d) as f64;
            let src_r = self.delay_r.read_linear(d) as f64;
            if (i & 1) == 0 {
                sum_l += src_l * tap.gain_l;
                sum_r += src_r * tap.gain_r;
            } else {
                sum_l += src_r * tap.gain_l;
                sum_r += src_l * tap.gain_r;
            }
            i += 1;
        }
        (self.air_lp_l.process(sum_l), self.air_lp_r.process(sum_r))
    }
}

fn compute_comb_feedback(delay_samples: usize, decay_time_sec: f64, sample_rate_hz: f64) -> f64 {
    let rt60 = clamp_f64(decay_time_sec, MIN_DECAY_TIME_SEC, MAX_DECAY_TIME_SEC);
    let exponent = -3.0 * (delay_samples as f64) / (rt60 * sample_rate_hz);
    clamp_f64(pow10_f64(exponent), 0.0, MAX_COMB_FEEDBACK)
}

pub struct SchroederMoorerReverb {
    config: ReverbConfig,
    pre_delay_l: DelayLine<MAX_PRE_DELAY_SAMPLES>,
    pre_delay_r: DelayLine<MAX_PRE_DELAY_SAMPLES>,
    pre_delay_samples: f64,
    early: EarlyReflectionEngine,
    combs_l: [LowpassCombFilter; MAX_COMB_COUNT],
    combs_r: [LowpassCombFilter; MAX_COMB_COUNT],
    allpass_l: [SchroederAllpassFilter; ALLPASS_COUNT],
    allpass_r: [SchroederAllpassFilter; ALLPASS_COUNT],
    low_cut_l: OnePoleHighpass,
    low_cut_r: OnePoleHighpass,
    high_cut_l: OnePoleLowpass,
    high_cut_r: OnePoleLowpass,
    dc_block_l: OnePoleHighpass,
    dc_block_r: OnePoleHighpass,
    early_gain_smooth: ParamSmoother,
    late_gain_smooth: ParamSmoother,
    mix_smooth: ParamSmoother,
    out_gain_smooth: ParamSmoother,
    width_smooth: ParamSmoother,
    mod_phase: f64,
    early_energy_l: f64,
    early_energy_r: f64,
    late_energy_l: f64,
    late_energy_r: f64,
    peak_l: f32,
    peak_r: f32,
    sanitized_sample_count: u64,
    processed_frames: u64,
}

impl SchroederMoorerReverb {
    pub fn new(config: ReverbConfig) -> Result<Self, ReverbError> {
        config.validate()?;
        let dummy_comb =
            LowpassCombFilter::new(64, 0.5, config.damping_cutoff_hz, config.sample_rate_hz)?;
        let dummy_ap = SchroederAllpassFilter::new(32, 0.5)?;
        let mut reverb = Self {
            config,
            pre_delay_l: DelayLine::new(),
            pre_delay_r: DelayLine::new(),
            pre_delay_samples: 0.0,
            early: EarlyReflectionEngine::new(&config),
            combs_l: [dummy_comb; MAX_COMB_COUNT],
            combs_r: [dummy_comb; MAX_COMB_COUNT],
            allpass_l: [dummy_ap; ALLPASS_COUNT],
            allpass_r: [dummy_ap; ALLPASS_COUNT],
            low_cut_l: OnePoleHighpass::new(config.low_cut_hz, config.sample_rate_hz),
            low_cut_r: OnePoleHighpass::new(config.low_cut_hz, config.sample_rate_hz),
            high_cut_l: OnePoleLowpass::new(config.high_cut_hz, config.sample_rate_hz),
            high_cut_r: OnePoleLowpass::new(config.high_cut_hz, config.sample_rate_hz),
            dc_block_l: OnePoleHighpass::new(10.0, config.sample_rate_hz),
            dc_block_r: OnePoleHighpass::new(10.0, config.sample_rate_hz),
            early_gain_smooth: ParamSmoother::new(
                db_to_linear_f64(config.early_level_db),
                10.0,
                config.sample_rate_hz,
            ),
            late_gain_smooth: ParamSmoother::new(
                db_to_linear_f64(config.late_level_db),
                10.0,
                config.sample_rate_hz,
            ),
            mix_smooth: ParamSmoother::new(config.wet_mix, 10.0, config.sample_rate_hz),
            out_gain_smooth: ParamSmoother::new(
                db_to_linear_f64(config.output_gain_db),
                10.0,
                config.sample_rate_hz,
            ),
            width_smooth: ParamSmoother::new(config.stereo_width, 10.0, config.sample_rate_hz),
            mod_phase: 0.0,
            early_energy_l: 0.0,
            early_energy_r: 0.0,
            late_energy_l: 0.0,
            late_energy_r: 0.0,
            peak_l: 0.0,
            peak_r: 0.0,
            sanitized_sample_count: 0,
            processed_frames: 0,
        };
        reverb.recompute_dsp();
        Ok(reverb)
    }

    pub fn from_preset(preset: RoomPreset, sample_rate_hz: f64) -> Result<Self, ReverbError> {
        let cfg = ReverbConfig::from_preset(preset, sample_rate_hz)?;
        Self::new(cfg)
    }

    pub fn config(&self) -> &ReverbConfig {
        &self.config
    }

    pub fn update_config(&mut self, config: ReverbConfig) -> Result<(), ReverbError> {
        config.validate()?;
        let rate_changed = abs_f64(config.sample_rate_hz - self.config.sample_rate_hz) > 0.01;
        self.config = config;
        self.recompute_dsp();
        if rate_changed {
            self.reset();
        }
        Ok(())
    }

    pub fn set_custom_early_taps(
        &mut self,
        taps: &[EarlyTapSpec; EARLY_TAP_COUNT],
    ) -> Result<(), ReverbError> {
        self.early.set_custom_taps(taps, self.config.sample_rate_hz)
    }

    pub fn early_taps(&self) -> &[EarlyTapSpec; EARLY_TAP_COUNT] {
        &self.early.taps
    }

    pub fn active_comb_delays_samples(&self) -> [usize; MAX_COMB_COUNT] {
        let mut out = [0usize; MAX_COMB_COUNT];
        let mut i = 0;
        while i < MAX_COMB_COUNT {
            out[i] = self.combs_l[i].delay_samples();
            i += 1;
        }
        out
    }

    pub fn estimate_rt60_at_hz(&self, freq_hz: f64) -> f64 {
        let fc = clamp_f64(freq_hz, 20.0, self.config.sample_rate_hz * 0.49);
        let active = self.config.tail_topology.comb_count();
        let mut sum_delay = 0.0;
        let mut i = 0;
        while i < active {
            sum_delay += self.combs_l[i].delay_samples() as f64;
            i += 1;
        }
        let avg_delay = sum_delay / (active as f64);
        let g = compute_comb_feedback(
            avg_delay as usize,
            self.config.decay_time_sec,
            self.config.sample_rate_hz,
        );
        let a = self.combs_l[0].damping.coeff();
        let omega = TAU_F64 * fc / self.config.sample_rate_hz;
        let (_s, c) = sin_cos_f64(omega);
        let num = (1.0 - a) * (1.0 - a);
        let den = 1.0 + a * a - 2.0 * a * c;
        let lp_mag = sqrt_f64(clamp_f64(num / clamp_f64(den, 1.0e-12, 10.0), 1.0e-12, 1.0));
        let eff_g = clamp_f64(g * lp_mag, 1.0e-6, 0.999999);
        let db_per_loop = -20.0 * (ln_f64(eff_g) / LN10_F64);
        if db_per_loop <= 1.0e-9 {
            return MAX_DECAY_TIME_SEC;
        }
        clamp_f64(
            60.0 * (avg_delay / self.config.sample_rate_hz) / db_per_loop,
            0.01,
            120.0,
        )
    }

    pub fn telemetry(&self) -> ReverbTelemetry {
        let denom = if self.processed_frames == 0 {
            1.0
        } else {
            self.processed_frames as f64
        };
        let _ = denom;
        ReverbTelemetry {
            early_rms_l: sqrt_f64(clamp_f64(self.early_energy_l, 0.0, 100.0)) as f32,
            early_rms_r: sqrt_f64(clamp_f64(self.early_energy_r, 0.0, 100.0)) as f32,
            late_rms_l: sqrt_f64(clamp_f64(self.late_energy_l, 0.0, 100.0)) as f32,
            late_rms_r: sqrt_f64(clamp_f64(self.late_energy_r, 0.0, 100.0)) as f32,
            output_peak_l: self.peak_l,
            output_peak_r: self.peak_r,
            active_combs: self.config.tail_topology.comb_count(),
            effective_rt60_sec: self.estimate_rt60_at_hz(1_000.0),
            sanitized_sample_count: self.sanitized_sample_count,
            processed_frames: self.processed_frames,
        }
    }

    pub fn reset(&mut self) {
        self.pre_delay_l.reset();
        self.pre_delay_r.reset();
        self.early.reset();
        let mut i = 0;
        while i < MAX_COMB_COUNT {
            self.combs_l[i].reset();
            self.combs_r[i].reset();
            i += 1;
        }
        i = 0;
        while i < ALLPASS_COUNT {
            self.allpass_l[i].reset();
            self.allpass_r[i].reset();
            i += 1;
        }
        self.low_cut_l.reset();
        self.low_cut_r.reset();
        self.high_cut_l.reset();
        self.high_cut_r.reset();
        self.dc_block_l.reset();
        self.dc_block_r.reset();
        self.early_gain_smooth
            .reset(db_to_linear_f64(self.config.early_level_db));
        self.late_gain_smooth
            .reset(db_to_linear_f64(self.config.late_level_db));
        self.mix_smooth.reset(self.config.wet_mix);
        self.out_gain_smooth
            .reset(db_to_linear_f64(self.config.output_gain_db));
        self.width_smooth.reset(self.config.stereo_width);
        self.mod_phase = 0.0;
        self.early_energy_l = 0.0;
        self.early_energy_r = 0.0;
        self.late_energy_l = 0.0;
        self.late_energy_r = 0.0;
        self.peak_l = 0.0;
        self.peak_r = 0.0;
        self.sanitized_sample_count = 0;
        self.processed_frames = 0;
    }

    fn recompute_dsp(&mut self) {
        let fs = self.config.sample_rate_hz;
        let max_pd = (MAX_PRE_DELAY_SAMPLES - 3) as f64;
        self.pre_delay_samples =
            clamp_f64(ms_to_samples(self.config.pre_delay_ms, fs), 0.0, max_pd);
        self.early.recompute(&self.config);

        let mut i = 0;
        while i < MAX_COMB_COUNT {
            let dl_ms = BASE_COMB_DELAYS_MS[i] * self.config.room_size;
            let dr_ms = (BASE_COMB_DELAYS_MS[i] + RIGHT_COMB_SPREAD_MS[i]) * self.config.room_size;
            let dl = clamp_delay_samples(ms_to_samples(dl_ms, fs), MAX_COMB_DELAY_SAMPLES);
            let dr = clamp_delay_samples(ms_to_samples(dr_ms, fs), MAX_COMB_DELAY_SAMPLES);
            let fb_l = compute_comb_feedback(dl, self.config.decay_time_sec, fs);
            let fb_r = compute_comb_feedback(dr, self.config.decay_time_sec, fs);
            self.combs_l[i].configure(dl, fb_l, self.config.damping_cutoff_hz, fs);
            self.combs_r[i].configure(dr, fb_r, self.config.damping_cutoff_hz, fs);
            i += 1;
        }

        let ap_gain = clamp_f64(0.32 + self.config.diffusion * 0.44, 0.20, MAX_ALLPASS_GAIN);
        i = 0;
        while i < ALLPASS_COUNT {
            let dl_ms = BASE_ALLPASS_DELAYS_MS[i] * (0.65 + 0.35 * self.config.room_size);
            let dr_ms = (BASE_ALLPASS_DELAYS_MS[i] + RIGHT_ALLPASS_SPREAD_MS[i])
                * (0.65 + 0.35 * self.config.room_size);
            let dl = clamp_delay_samples(ms_to_samples(dl_ms, fs), MAX_ALLPASS_DELAY_SAMPLES);
            let dr = clamp_delay_samples(ms_to_samples(dr_ms, fs), MAX_ALLPASS_DELAY_SAMPLES);
            self.allpass_l[i].configure(dl, ap_gain);
            self.allpass_r[i].configure(dr, ap_gain);
            i += 1;
        }

        self.low_cut_l.set_cutoff(self.config.low_cut_hz, fs);
        self.low_cut_r.set_cutoff(self.config.low_cut_hz, fs);
        self.high_cut_l.set_cutoff(self.config.high_cut_hz, fs);
        self.high_cut_r.set_cutoff(self.config.high_cut_hz, fs);
        self.dc_block_l.set_cutoff(10.0, fs);
        self.dc_block_r.set_cutoff(10.0, fs);
        self.early_gain_smooth.set_time_ms(10.0, fs);
        self.late_gain_smooth.set_time_ms(10.0, fs);
        self.mix_smooth.set_time_ms(10.0, fs);
        self.out_gain_smooth.set_time_ms(10.0, fs);
        self.width_smooth.set_time_ms(10.0, fs);
    }

    pub fn process_sample(&mut self, in_l: f32, in_r: f32) -> (f32, f32) {
        let (dry_l, bad_l) = sanitize_f32(in_l);
        let (dry_r, bad_r) = sanitize_f32(in_r);
        if bad_l {
            self.sanitized_sample_count += 1;
        }
        if bad_r {
            self.sanitized_sample_count += 1;
        }
        self.processed_frames += 1;

        if self.config.bypass {
            let out_g = self
                .out_gain_smooth
                .next(db_to_linear_f64(self.config.output_gain_db)) as f32;
            let ol = soft_limit_f32(dry_l * out_g);
            let or = soft_limit_f32(dry_r * out_g);
            self.update_peaks(ol, or);
            return (ol, or);
        }

        let (feed_l, feed_r) = match self.config.stereo_routing {
            StereoRoutingMode::TrueStereo => (dry_l as f64, dry_r as f64),
            StereoRoutingMode::MonoToStereo => {
                let m = 0.5 * (dry_l as f64 + dry_r as f64);
                (m, m)
            }
            StereoRoutingMode::MidSideTail => {
                let mid = 0.5 * (dry_l as f64 + dry_r as f64);
                let side = 0.5 * (dry_l as f64 - dry_r as f64);
                (mid + side * 0.75, mid - side * 0.75)
            }
        };

        self.pre_delay_l.push(feed_l as f32);
        self.pre_delay_r.push(feed_r as f32);
        let pd_l = if self.pre_delay_samples <= 0.5 {
            feed_l
        } else {
            self.pre_delay_l.read_linear(self.pre_delay_samples) as f64
        };
        let pd_r = if self.pre_delay_samples <= 0.5 {
            feed_r
        } else {
            self.pre_delay_r.read_linear(self.pre_delay_samples) as f64
        };

        let (early_l, early_r) = self.early.process_sample(pd_l, pd_r);

        let comb_in_l = pd_l + early_l * 0.35;
        let comb_in_r = pd_r + early_r * 0.35;

        let mod_depth_samples = ms_to_samples(self.config.mod_depth_ms, self.config.sample_rate_hz);
        self.mod_phase += self.config.mod_rate_hz / self.config.sample_rate_hz;
        if self.mod_phase >= 1.0 {
            self.mod_phase -= 1.0;
        }
        let base_phase = self.mod_phase * TAU_F64;

        let active_combs = self.config.tail_topology.comb_count();
        let comb_norm = 1.0 / sqrt_f64(active_combs as f64);
        let mut late_l = 0.0;
        let mut late_r = 0.0;
        let mut i = 0;
        while i < active_combs {
            let phase_offset = (i as f64) * (TAU_F64 / (active_combs as f64));
            let (s_mod, c_mod) = sin_cos_f64(base_phase + phase_offset);
            late_l += self.combs_l[i].process_sample(
                comb_in_l,
                s_mod * mod_depth_samples,
                self.config.freeze,
            );
            late_r += self.combs_r[i].process_sample(
                comb_in_r,
                c_mod * mod_depth_samples,
                self.config.freeze,
            );
            i += 1;
        }
        late_l *= comb_norm * 0.55;
        late_r *= comb_norm * 0.55;

        i = 0;
        while i < ALLPASS_COUNT {
            late_l = self.allpass_l[i].process_sample(late_l);
            late_r = self.allpass_r[i].process_sample(late_r);
            i += 1;
        }

        let early_gain = self
            .early_gain_smooth
            .next(db_to_linear_f64(self.config.early_level_db));
        let late_gain = self
            .late_gain_smooth
            .next(db_to_linear_f64(self.config.late_level_db));
        let mix = self.mix_smooth.next(self.config.wet_mix);
        let out_gain = self
            .out_gain_smooth
            .next(db_to_linear_f64(self.config.output_gain_db));
        let width = self.width_smooth.next(self.config.stereo_width);

        let e_l = early_l * early_gain;
        let e_r = early_r * early_gain;
        let t_l = late_l * late_gain;
        let t_r = late_r * late_gain;

        let mut wet_l = self.high_cut_l.process(self.low_cut_l.process(e_l + t_l));
        let mut wet_r = self.high_cut_r.process(self.low_cut_r.process(e_r + t_r));
        wet_l = self.dc_block_l.process(wet_l);
        wet_r = self.dc_block_r.process(wet_r);

        let mid = 0.5 * (wet_l + wet_r);
        let side = 0.5 * (wet_l - wet_r) * width;
        wet_l = mid + side;
        wet_r = mid - side;

        let dry_scale = 1.0 - mix;
        let out_l = soft_limit_f32(((dry_l as f64 * dry_scale + wet_l * mix) * out_gain) as f32);
        let out_r = soft_limit_f32(((dry_r as f64 * dry_scale + wet_r * mix) * out_gain) as f32);

        let env_coeff = 0.992;
        self.early_energy_l = env_coeff * self.early_energy_l + (1.0 - env_coeff) * (e_l * e_l);
        self.early_energy_r = env_coeff * self.early_energy_r + (1.0 - env_coeff) * (e_r * e_r);
        self.late_energy_l = env_coeff * self.late_energy_l + (1.0 - env_coeff) * (t_l * t_l);
        self.late_energy_r = env_coeff * self.late_energy_r + (1.0 - env_coeff) * (t_r * t_r);
        self.update_peaks(out_l, out_r);

        (out_l, out_r)
    }

    fn update_peaks(&mut self, ol: f32, or: f32) {
        let al = abs_f32(ol);
        let ar = abs_f32(or);
        if al > self.peak_l {
            self.peak_l = al;
        }
        if ar > self.peak_r {
            self.peak_r = ar;
        }
    }

    pub fn process_block(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> Result<(), ReverbError> {
        let len = in_l.len();
        if in_r.len() != len || out_l.len() != len || out_r.len() != len {
            return Err(ReverbError::BufferLengthMismatch);
        }
        if self.config.strict_finite_input {
            let mut i = 0;
            while i < len {
                if !in_l[i].is_finite() || !in_r[i].is_finite() {
                    return Err(ReverbError::NonFiniteInputSample);
                }
                i += 1;
            }
        }
        let mut i = 0;
        while i < len {
            let (ol, or) = self.process_sample(in_l[i], in_r[i]);
            out_l[i] = ol;
            out_r[i] = or;
            i += 1;
        }
        Ok(())
    }

    pub fn process_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), ReverbError> {
        let len = left.len();
        if right.len() != len {
            return Err(ReverbError::BufferLengthMismatch);
        }
        if self.config.strict_finite_input {
            let mut i = 0;
            while i < len {
                if !left[i].is_finite() || !right[i].is_finite() {
                    return Err(ReverbError::NonFiniteInputSample);
                }
                i += 1;
            }
        }
        let mut i = 0;
        while i < len {
            let (ol, or) = self.process_sample(left[i], right[i]);
            left[i] = ol;
            right[i] = or;
            i += 1;
        }
        Ok(())
    }

    pub fn process_interleaved(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<(), ReverbError> {
        if input.len() != output.len() {
            return Err(ReverbError::BufferLengthMismatch);
        }
        if (input.len() & 1) != 0 {
            return Err(ReverbError::InterleavedLengthOdd);
        }
        if self.config.strict_finite_input {
            let mut i = 0;
            while i < input.len() {
                if !input[i].is_finite() {
                    return Err(ReverbError::NonFiniteInputSample);
                }
                i += 1;
            }
        }
        let mut i = 0;
        while i < input.len() {
            let (ol, or) = self.process_sample(input[i], input[i + 1]);
            output[i] = ol;
            output[i + 1] = or;
            i += 2;
        }
        Ok(())
    }
}
