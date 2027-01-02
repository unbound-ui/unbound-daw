#![cfg_attr(not(test), no_std)]

use core::fmt;

#[cfg(test)]
mod tests;

const MIN_SAMPLE_RATE: f32 = 8_000.0;
const MAX_SAMPLE_RATE: f32 = 384_000.0;
const DEFAULT_SAMPLE_RATE: f32 = 48_000.0;

const MIN_PRE_DELAY_MS: f32 = 0.0;
const MAX_PRE_DELAY_MS: f32 = 80.0;

const MIN_DECAY_SECONDS: f32 = 0.08;
const MAX_DECAY_SECONDS: f32 = 30.0;

const MIN_DIFFUSION: f32 = 0.0;
const MAX_DIFFUSION: f32 = 0.88;

const MIN_DAMPING_HZ: f32 = 400.0;
const MAX_DAMPING_RATIO: f32 = 0.45;

const MIN_DAMPING_Q: f32 = 0.35;
const MAX_DAMPING_Q: f32 = 1.6;

const MIN_LOW_CUT_HZ: f32 = 20.0;
const MAX_LOW_CUT_HZ: f32 = 1_600.0;

const MIN_MOD_RATE_HZ: f32 = 0.05;
const MAX_MOD_RATE_HZ: f32 = 8.0;

const MIN_MOD_DEPTH: f32 = 0.0;
const MAX_MOD_DEPTH: f32 = 1.0;

const MIN_STEREO_WIDTH: f32 = 0.0;
const MAX_STEREO_WIDTH: f32 = 2.0;

const MIN_WET_DRY: f32 = 0.0;
const MAX_WET_DRY: f32 = 1.0;

const MIN_GAIN_DB: f32 = -36.0;
const MAX_GAIN_DB: f32 = 18.0;

const MIN_DRIVE: f32 = 0.0;
const MAX_DRIVE: f32 = 1.0;

const PRE_DELAY_CAPACITY: usize = 4_096;
const INPUT_AP_CAP_0: usize = 512;
const INPUT_AP_CAP_1: usize = 512;
const INPUT_AP_CAP_2: usize = 1_024;
const INPUT_AP_CAP_3: usize = 1_024;
const TANK_AP_CAP_A: usize = 1_536;
const TANK_AP_CAP_B: usize = 2_048;
const TANK_DELAY_CAP_A: usize = 4_096;
const TANK_DELAY_CAP_B: usize = 4_096;

const TAP_COUNT_PER_SIDE: usize = 6;
const INPUT_DIFFUSER_STAGES: usize = 4;

const PI_F32: f32 = 3.141_592_7;
const TAU_F32: f32 = 6.283_185_5;
const HALF_PI_F32: f32 = 1.570_796_4;
const LN2_F32: f32 = 0.693_147_2;
const LN10_F32: f32 = 2.302_585_1;
const INV_LN2_F32: f32 = 1.442_695;
const INV_LN10_F32: f32 = 0.434_294_5;
const DENORMAL_FLOOR: f32 = 1.0e-20;
const SAFETY_CLIP_LIMIT: f32 = 4.0;
const DC_BLOCK_DEFAULT_R: f32 = 0.995;

const INPUT_AP_BASE_MS_L: [f32; INPUT_DIFFUSER_STAGES] = [4.771, 3.595, 12.735, 9.307];
const INPUT_AP_BASE_MS_R: [f32; INPUT_DIFFUSER_STAGES] = [5.113, 3.889, 13.411, 9.883];
const INPUT_AP_COEFF_WEIGHTS: [f32; INPUT_DIFFUSER_STAGES] = [1.0, 1.0, 0.84, 0.84];

const TANK_AP_A_BASE_MS_L: f32 = 22.58;
const TANK_AP_A_BASE_MS_R: f32 = 30.51;
const TANK_DELAY_A_BASE_MS_L: f32 = 61.20;
const TANK_DELAY_A_BASE_MS_R: f32 = 54.60;
const TANK_AP_B_BASE_MS_L: f32 = 41.32;
const TANK_AP_B_BASE_MS_R: f32 = 35.87;
const TANK_DELAY_B_BASE_MS_L: f32 = 47.45;
const TANK_DELAY_B_BASE_MS_R: f32 = 52.10;

const DEFAULT_TAP_RATIOS_L: [f32; TAP_COUNT_PER_SIDE] = [0.17, 0.34, 0.51, 0.68, 0.83, 0.95];
const DEFAULT_TAP_RATIOS_R: [f32; TAP_COUNT_PER_SIDE] = [0.21, 0.38, 0.56, 0.72, 0.86, 0.97];
const DEFAULT_TAP_GAINS: [f32; TAP_COUNT_PER_SIDE] = [0.58, 0.49, 0.44, 0.39, 0.35, 0.30];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlateReverbError {
    InvalidSampleRate,
    InvalidPreDelay,
    InvalidDecayTime,
    InvalidDiffusionGain,
    InvalidDampingFrequency,
    InvalidDampingQ,
    InvalidLowCutFrequency,
    InvalidModulationRate,
    InvalidModulationDepth,
    InvalidStereoWidth,
    InvalidWetDryMix,
    InvalidGainDb,
    InvalidTapDelay,
    InvalidTapGain,
    InvalidTapIndex,
    InvalidStageIndex,
    InvalidBufferLength,
    InvalidPresetIndex,
    InvalidDriveAmount,
    NonFiniteParameter,
}

impl fmt::Display for PlateReverbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate => write!(f, "采样率超出允许范围（8000 至 384000 Hz）"),
            Self::InvalidPreDelay => write!(f, "预延迟时间超出允许范围（0 至 80 ms）"),
            Self::InvalidDecayTime => write!(f, "混响衰减时间超出允许范围（0.08 至 30 s）"),
            Self::InvalidDiffusionGain => write!(f, "扩散系数超出允许范围（0 至 0.88）"),
            Self::InvalidDampingFrequency => write!(f, "高频阻尼截止频率超出允许范围"),
            Self::InvalidDampingQ => write!(f, "高频阻尼品质因数超出允许范围（0.35 至 1.6）"),
            Self::InvalidLowCutFrequency => {
                write!(f, "低频衰减截止频率超出允许范围（20 至 1600 Hz）")
            }
            Self::InvalidModulationRate => write!(f, "调制速率超出允许范围（0.05 至 8 Hz）"),
            Self::InvalidModulationDepth => write!(f, "调制深度超出允许范围（0 至 1）"),
            Self::InvalidStereoWidth => write!(f, "立体声宽度超出允许范围（0 至 2）"),
            Self::InvalidWetDryMix => write!(f, "干湿比超出允许范围（0 至 1）"),
            Self::InvalidGainDb => write!(f, "增益超出允许范围（-36 至 +18 dB）"),
            Self::InvalidTapDelay => write!(f, "抽头延迟比例超出允许范围（0.02 至 0.99）"),
            Self::InvalidTapGain => write!(f, "抽头增益超出允许范围（0 至 1.5）"),
            Self::InvalidTapIndex => write!(f, "抽头索引超出允许范围（0 至 5）"),
            Self::InvalidStageIndex => write!(f, "全通级数索引超出允许范围（0 至 3）"),
            Self::InvalidBufferLength => write!(f, "立体声缓冲区长度不匹配或非偶数"),
            Self::InvalidPresetIndex => write!(f, "钢板混响预设索引无效"),
            Self::InvalidDriveAmount => write!(f, "钢板饱和激励量超出允许范围（0 至 1）"),
            Self::NonFiniteParameter => write!(f, "参数包含非有限数值（NaN 或无穷大）"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlatePreset {
    ClassicStudio,
    BrightVocal,
    WarmSnare,
    DarkChamber,
    AiryTail,
    DenseHall,
    ShortSlap,
    InfiniteFreeze,
}

impl PlatePreset {
    pub fn from_index(index: usize) -> Result<Self, PlateReverbError> {
        match index {
            0 => Ok(Self::ClassicStudio),
            1 => Ok(Self::BrightVocal),
            2 => Ok(Self::WarmSnare),
            3 => Ok(Self::DarkChamber),
            4 => Ok(Self::AiryTail),
            5 => Ok(Self::DenseHall),
            6 => Ok(Self::ShortSlap),
            7 => Ok(Self::InfiniteFreeze),
            _ => Err(PlateReverbError::InvalidPresetIndex),
        }
    }

    pub fn name_zh(self) -> &'static str {
        match self {
            Self::ClassicStudio => "经典录音室钢板",
            Self::BrightVocal => "明亮人声钢板",
            Self::WarmSnare => "温暖军鼓钢板",
            Self::DarkChamber => "暗色金属腔体",
            Self::AiryTail => "空气感长尾钢板",
            Self::DenseHall => "高密度厅堂钢板",
            Self::ShortSlap => "短促反射钢板",
            Self::InfiniteFreeze => "无限尾音冻结",
        }
    }

    pub fn all() -> [Self; 8] {
        [
            Self::ClassicStudio,
            Self::BrightVocal,
            Self::WarmSnare,
            Self::DarkChamber,
            Self::AiryTail,
            Self::DenseHall,
            Self::ShortSlap,
            Self::InfiniteFreeze,
        ]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DampingSlope {
    Gentle,
    Standard,
    Steep,
}

impl DampingSlope {
    pub fn q_factor(self) -> f32 {
        match self {
            Self::Gentle => 0.52,
            Self::Standard => 0.707_106_8,
            Self::Steep => 1.05,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Gentle => "平缓阻尼",
            Self::Standard => "标准阻尼",
            Self::Steep => "陡峭阻尼",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StereoMode {
    Stereo,
    MonoSum,
    DualMono,
    PingPong,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TapPolarity {
    Positive,
    Negative,
}

impl TapPolarity {
    fn sign(self) -> f32 {
        match self {
            Self::Positive => 1.0,
            Self::Negative => -1.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TapReadout {
    pub delay_ratio: f32,
    pub gain: f32,
    pub polarity: TapPolarity,
    pub cross_feed: f32,
}

impl TapReadout {
    pub fn new(
        delay_ratio: f32,
        gain: f32,
        polarity: TapPolarity,
        cross_feed: f32,
    ) -> Result<Self, PlateReverbError> {
        ensure_finite(delay_ratio)?;
        ensure_finite(gain)?;
        ensure_finite(cross_feed)?;
        if !(0.02..=0.99).contains(&delay_ratio) {
            return Err(PlateReverbError::InvalidTapDelay);
        }
        if !(0.0..=1.5).contains(&gain) {
            return Err(PlateReverbError::InvalidTapGain);
        }
        let clamped_cross = clamp_f32(cross_feed, 0.0, 1.0);
        Ok(Self {
            delay_ratio,
            gain,
            polarity,
            cross_feed: clamped_cross,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TapMatrixConfig {
    pub left_taps: [TapReadout; TAP_COUNT_PER_SIDE],
    pub right_taps: [TapReadout; TAP_COUNT_PER_SIDE],
}

impl Default for TapMatrixConfig {
    fn default() -> Self {
        let mut left_taps = [TapReadout {
            delay_ratio: 0.25,
            gain: 0.4,
            polarity: TapPolarity::Positive,
            cross_feed: 0.25,
        }; TAP_COUNT_PER_SIDE];
        let mut right_taps = left_taps;
        let mut i = 0usize;
        while i < TAP_COUNT_PER_SIDE {
            let pol_l = if i % 2 == 0 {
                TapPolarity::Positive
            } else {
                TapPolarity::Negative
            };
            let pol_r = if i % 2 == 0 {
                TapPolarity::Negative
            } else {
                TapPolarity::Positive
            };
            left_taps[i] = TapReadout {
                delay_ratio: DEFAULT_TAP_RATIOS_L[i],
                gain: DEFAULT_TAP_GAINS[i],
                polarity: pol_l,
                cross_feed: 0.22 + (i as f32) * 0.06,
            };
            right_taps[i] = TapReadout {
                delay_ratio: DEFAULT_TAP_RATIOS_R[i],
                gain: DEFAULT_TAP_GAINS[i],
                polarity: pol_r,
                cross_feed: 0.24 + (i as f32) * 0.06,
            };
            i += 1;
        }
        Self {
            left_taps,
            right_taps,
        }
    }
}

impl TapMatrixConfig {
    pub fn validate(&self) -> Result<(), PlateReverbError> {
        let mut i = 0usize;
        while i < TAP_COUNT_PER_SIDE {
            let tl = self.left_taps[i];
            let tr = self.right_taps[i];
            ensure_finite(tl.delay_ratio)?;
            ensure_finite(tl.gain)?;
            ensure_finite(tl.cross_feed)?;
            ensure_finite(tr.delay_ratio)?;
            ensure_finite(tr.gain)?;
            ensure_finite(tr.cross_feed)?;
            if !(0.02..=0.99).contains(&tl.delay_ratio) || !(0.02..=0.99).contains(&tr.delay_ratio)
            {
                return Err(PlateReverbError::InvalidTapDelay);
            }
            if !(0.0..=1.5).contains(&tl.gain) || !(0.0..=1.5).contains(&tr.gain) {
                return Err(PlateReverbError::InvalidTapGain);
            }
            i += 1;
        }
        Ok(())
    }

    pub fn set_left_tap(&mut self, index: usize, tap: TapReadout) -> Result<(), PlateReverbError> {
        if index >= TAP_COUNT_PER_SIDE {
            return Err(PlateReverbError::InvalidTapIndex);
        }
        self.left_taps[index] = tap;
        self.validate()
    }

    pub fn set_right_tap(&mut self, index: usize, tap: TapReadout) -> Result<(), PlateReverbError> {
        if index >= TAP_COUNT_PER_SIDE {
            return Err(PlateReverbError::InvalidTapIndex);
        }
        self.right_taps[index] = tap;
        self.validate()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlateConfig {
    pub sample_rate: f32,
    pub pre_delay_ms: f32,
    pub decay_seconds: f32,
    pub input_diffusion: f32,
    pub tank_diffusion: f32,
    pub damping_hz: f32,
    pub damping_q: f32,
    pub damping_slope: DampingSlope,
    pub low_cut_hz: f32,
    pub mod_rate_hz: f32,
    pub mod_depth: f32,
    pub stereo_width: f32,
    pub wet_dry: f32,
    pub input_gain_db: f32,
    pub output_gain_db: f32,
    pub drive: f32,
    pub stereo_mode: StereoMode,
    pub freeze: bool,
    pub bypass: bool,
    pub input_diffuser_enabled: bool,
    pub dc_block_enabled: bool,
}

impl Default for PlateConfig {
    fn default() -> Self {
        Self::from_preset(DEFAULT_SAMPLE_RATE, PlatePreset::ClassicStudio)
    }
}

impl PlateConfig {
    pub fn from_preset(sample_rate: f32, preset: PlatePreset) -> Self {
        let sr = clamp_f32(
            finite_or(sample_rate, DEFAULT_SAMPLE_RATE),
            MIN_SAMPLE_RATE,
            MAX_SAMPLE_RATE,
        );
        let max_damp = sr * MAX_DAMPING_RATIO;
        match preset {
            PlatePreset::ClassicStudio => Self {
                sample_rate: sr,
                pre_delay_ms: 18.0,
                decay_seconds: 2.4,
                input_diffusion: 0.72,
                tank_diffusion: 0.68,
                damping_hz: min_f32(6_800.0, max_damp),
                damping_q: 0.707_106_8,
                damping_slope: DampingSlope::Standard,
                low_cut_hz: 110.0,
                mod_rate_hz: 0.65,
                mod_depth: 0.35,
                stereo_width: 1.15,
                wet_dry: 0.32,
                input_gain_db: 0.0,
                output_gain_db: 0.0,
                drive: 0.12,
                stereo_mode: StereoMode::Stereo,
                freeze: false,
                bypass: false,
                input_diffuser_enabled: true,
                dc_block_enabled: true,
            },
            PlatePreset::BrightVocal => Self {
                sample_rate: sr,
                pre_delay_ms: 28.0,
                decay_seconds: 2.1,
                input_diffusion: 0.78,
                tank_diffusion: 0.70,
                damping_hz: min_f32(10_500.0, max_damp),
                damping_q: 0.65,
                damping_slope: DampingSlope::Gentle,
                low_cut_hz: 180.0,
                mod_rate_hz: 0.85,
                mod_depth: 0.42,
                stereo_width: 1.35,
                wet_dry: 0.28,
                input_gain_db: 0.0,
                output_gain_db: 0.0,
                drive: 0.08,
                stereo_mode: StereoMode::Stereo,
                freeze: false,
                bypass: false,
                input_diffuser_enabled: true,
                dc_block_enabled: true,
            },
            PlatePreset::WarmSnare => Self {
                sample_rate: sr,
                pre_delay_ms: 8.0,
                decay_seconds: 1.35,
                input_diffusion: 0.76,
                tank_diffusion: 0.74,
                damping_hz: min_f32(4_200.0, max_damp),
                damping_q: 0.78,
                damping_slope: DampingSlope::Standard,
                low_cut_hz: 140.0,
                mod_rate_hz: 0.50,
                mod_depth: 0.22,
                stereo_width: 1.05,
                wet_dry: 0.36,
                input_gain_db: 0.0,
                output_gain_db: 0.5,
                drive: 0.28,
                stereo_mode: StereoMode::Stereo,
                freeze: false,
                bypass: false,
                input_diffuser_enabled: true,
                dc_block_enabled: true,
            },
            PlatePreset::DarkChamber => Self {
                sample_rate: sr,
                pre_delay_ms: 14.0,
                decay_seconds: 3.4,
                input_diffusion: 0.80,
                tank_diffusion: 0.72,
                damping_hz: min_f32(2_400.0, max_damp),
                damping_q: 0.90,
                damping_slope: DampingSlope::Steep,
                low_cut_hz: 85.0,
                mod_rate_hz: 0.42,
                mod_depth: 0.38,
                stereo_width: 1.25,
                wet_dry: 0.40,
                input_gain_db: 0.0,
                output_gain_db: 0.5,
                drive: 0.22,
                stereo_mode: StereoMode::Stereo,
                freeze: false,
                bypass: false,
                input_diffuser_enabled: true,
                dc_block_enabled: true,
            },
            PlatePreset::AiryTail => Self {
                sample_rate: sr,
                pre_delay_ms: 35.0,
                decay_seconds: 5.2,
                input_diffusion: 0.74,
                tank_diffusion: 0.66,
                damping_hz: min_f32(12_000.0, max_damp),
                damping_q: 0.55,
                damping_slope: DampingSlope::Gentle,
                low_cut_hz: 220.0,
                mod_rate_hz: 0.92,
                mod_depth: 0.55,
                stereo_width: 1.50,
                wet_dry: 0.44,
                input_gain_db: -1.0,
                output_gain_db: 0.0,
                drive: 0.05,
                stereo_mode: StereoMode::Stereo,
                freeze: false,
                bypass: false,
                input_diffuser_enabled: true,
                dc_block_enabled: true,
            },
            PlatePreset::DenseHall => Self {
                sample_rate: sr,
                pre_delay_ms: 24.0,
                decay_seconds: 4.1,
                input_diffusion: 0.84,
                tank_diffusion: 0.78,
                damping_hz: min_f32(5_500.0, max_damp),
                damping_q: 0.707_106_8,
                damping_slope: DampingSlope::Standard,
                low_cut_hz: 95.0,
                mod_rate_hz: 0.58,
                mod_depth: 0.45,
                stereo_width: 1.40,
                wet_dry: 0.38,
                input_gain_db: -0.5,
                output_gain_db: 0.0,
                drive: 0.14,
                stereo_mode: StereoMode::Stereo,
                freeze: false,
                bypass: false,
                input_diffuser_enabled: true,
                dc_block_enabled: true,
            },
            PlatePreset::ShortSlap => Self {
                sample_rate: sr,
                pre_delay_ms: 42.0,
                decay_seconds: 0.48,
                input_diffusion: 0.62,
                tank_diffusion: 0.54,
                damping_hz: min_f32(7_800.0, max_damp),
                damping_q: 0.707_106_8,
                damping_slope: DampingSlope::Standard,
                low_cut_hz: 150.0,
                mod_rate_hz: 0.35,
                mod_depth: 0.15,
                stereo_width: 0.95,
                wet_dry: 0.30,
                input_gain_db: 0.0,
                output_gain_db: 0.0,
                drive: 0.10,
                stereo_mode: StereoMode::PingPong,
                freeze: false,
                bypass: false,
                input_diffuser_enabled: true,
                dc_block_enabled: true,
            },
            PlatePreset::InfiniteFreeze => Self {
                sample_rate: sr,
                pre_delay_ms: 10.0,
                decay_seconds: 24.0,
                input_diffusion: 0.80,
                tank_diffusion: 0.75,
                damping_hz: min_f32(8_200.0, max_damp),
                damping_q: 0.62,
                damping_slope: DampingSlope::Gentle,
                low_cut_hz: 60.0,
                mod_rate_hz: 0.72,
                mod_depth: 0.48,
                stereo_width: 1.30,
                wet_dry: 0.75,
                input_gain_db: -2.0,
                output_gain_db: 0.0,
                drive: 0.06,
                stereo_mode: StereoMode::Stereo,
                freeze: true,
                bypass: false,
                input_diffuser_enabled: true,
                dc_block_enabled: true,
            },
        }
    }

    pub fn validate(&self) -> Result<(), PlateReverbError> {
        ensure_finite(self.sample_rate)?;
        ensure_finite(self.pre_delay_ms)?;
        ensure_finite(self.decay_seconds)?;
        ensure_finite(self.input_diffusion)?;
        ensure_finite(self.tank_diffusion)?;
        ensure_finite(self.damping_hz)?;
        ensure_finite(self.damping_q)?;
        ensure_finite(self.low_cut_hz)?;
        ensure_finite(self.mod_rate_hz)?;
        ensure_finite(self.mod_depth)?;
        ensure_finite(self.stereo_width)?;
        ensure_finite(self.wet_dry)?;
        ensure_finite(self.input_gain_db)?;
        ensure_finite(self.output_gain_db)?;
        ensure_finite(self.drive)?;

        if !(MIN_SAMPLE_RATE..=MAX_SAMPLE_RATE).contains(&self.sample_rate) {
            return Err(PlateReverbError::InvalidSampleRate);
        }
        if !(MIN_PRE_DELAY_MS..=MAX_PRE_DELAY_MS).contains(&self.pre_delay_ms) {
            return Err(PlateReverbError::InvalidPreDelay);
        }
        if !(MIN_DECAY_SECONDS..=MAX_DECAY_SECONDS).contains(&self.decay_seconds) {
            return Err(PlateReverbError::InvalidDecayTime);
        }
        if !(MIN_DIFFUSION..=MAX_DIFFUSION).contains(&self.input_diffusion)
            || !(MIN_DIFFUSION..=MAX_DIFFUSION).contains(&self.tank_diffusion)
        {
            return Err(PlateReverbError::InvalidDiffusionGain);
        }
        let max_damp = self.sample_rate * MAX_DAMPING_RATIO;
        if !(MIN_DAMPING_HZ..=max_damp).contains(&self.damping_hz) {
            return Err(PlateReverbError::InvalidDampingFrequency);
        }
        if !(MIN_DAMPING_Q..=MAX_DAMPING_Q).contains(&self.damping_q) {
            return Err(PlateReverbError::InvalidDampingQ);
        }
        if !(MIN_LOW_CUT_HZ..=MAX_LOW_CUT_HZ).contains(&self.low_cut_hz)
            || self.low_cut_hz >= self.damping_hz
        {
            return Err(PlateReverbError::InvalidLowCutFrequency);
        }
        if !(MIN_MOD_RATE_HZ..=MAX_MOD_RATE_HZ).contains(&self.mod_rate_hz) {
            return Err(PlateReverbError::InvalidModulationRate);
        }
        if !(MIN_MOD_DEPTH..=MAX_MOD_DEPTH).contains(&self.mod_depth) {
            return Err(PlateReverbError::InvalidModulationDepth);
        }
        if !(MIN_STEREO_WIDTH..=MAX_STEREO_WIDTH).contains(&self.stereo_width) {
            return Err(PlateReverbError::InvalidStereoWidth);
        }
        if !(MIN_WET_DRY..=MAX_WET_DRY).contains(&self.wet_dry) {
            return Err(PlateReverbError::InvalidWetDryMix);
        }
        if !(MIN_GAIN_DB..=MAX_GAIN_DB).contains(&self.input_gain_db)
            || !(MIN_GAIN_DB..=MAX_GAIN_DB).contains(&self.output_gain_db)
        {
            return Err(PlateReverbError::InvalidGainDb);
        }
        if !(MIN_DRIVE..=MAX_DRIVE).contains(&self.drive) {
            return Err(PlateReverbError::InvalidDriveAmount);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReverbMeterSnapshot {
    pub input_peak: f32,
    pub output_peak: f32,
    pub input_rms: f32,
    pub output_rms: f32,
    pub tank_energy: f32,
    pub tail_level_db: f32,
    pub clip_count: u64,
    pub denormal_flush_count: u64,
    pub processed_frames: u64,
}

impl Default for ReverbMeterSnapshot {
    fn default() -> Self {
        Self {
            input_peak: 0.0,
            output_peak: 0.0,
            input_rms: 0.0,
            output_rms: 0.0,
            tank_energy: 0.0,
            tail_level_db: -120.0,
            clip_count: 0,
            denormal_flush_count: 0,
            processed_frames: 0,
        }
    }
}

fn ensure_finite(value: f32) -> Result<(), PlateReverbError> {
    if value.is_finite() {
        Ok(())
    } else {
        Err(PlateReverbError::NonFiniteParameter)
    }
}

fn finite_or(value: f32, fallback: f32) -> f32 {
    if value.is_finite() { value } else { fallback }
}

fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
}

fn min_f32(a: f32, b: f32) -> f32 {
    if a < b { a } else { b }
}

fn max_f32(a: f32, b: f32) -> f32 {
    if a > b { a } else { b }
}

fn clamp_f32(x: f32, low: f32, high: f32) -> f32 {
    if x < low {
        low
    } else if x > high {
        high
    } else {
        x
    }
}

fn floor_f32(x: f32) -> f32 {
    let i = x as i32;
    let f = i as f32;
    if f > x { f - 1.0 } else { f }
}

fn sanitize_sample(x: f32, denorm_counter: &mut u64) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    if abs_f32(x) < DENORMAL_FLOOR {
        if x != 0.0 {
            *denorm_counter = denorm_counter.saturating_add(1);
        }
        0.0
    } else {
        x
    }
}

fn wrap_radians(mut angle: f32) -> f32 {
    if !angle.is_finite() {
        return 0.0;
    }
    let turns = floor_f32((angle + PI_F32) / TAU_F32);
    angle -= turns * TAU_F32;
    if angle > PI_F32 {
        angle -= TAU_F32;
    }
    if angle < -PI_F32 {
        angle += TAU_F32;
    }
    angle
}

pub fn sin_approx(radians: f32) -> f32 {
    let x = wrap_radians(radians);
    let mut y = x;
    if y > HALF_PI_F32 {
        y = PI_F32 - y;
    } else if y < -HALF_PI_F32 {
        y = -PI_F32 - y;
    }
    let y2 = y * y;
    let num = y
        * (1.0
            + y2 * (-0.166_666_67
                + y2 * (0.008_333_33 + y2 * (-0.000_198_41 + y2 * 0.000_002_756))));
    clamp_f32(num, -1.0, 1.0)
}

pub fn cos_approx(radians: f32) -> f32 {
    sin_approx(radians + HALF_PI_F32)
}

pub fn tan_approx(radians: f32) -> f32 {
    let s = sin_approx(radians);
    let c = cos_approx(radians);
    if abs_f32(c) < 1.0e-5 {
        if s >= 0.0 { 1.0e5 } else { -1.0e5 }
    } else {
        s / c
    }
}

pub fn sqrt_approx(x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut guess = f32::from_bits((x.to_bits() >> 1) + 0x1fc0_0000);
    let mut k = 0usize;
    while k < 4 {
        guess = 0.5 * (guess + x / guess);
        k += 1;
    }
    guess
}

pub fn exp_approx(x: f32) -> f32 {
    if !x.is_finite() {
        return if x > 0.0 { 1.0e12 } else { 0.0 };
    }
    let xc = clamp_f32(x, -80.0, 26.0);
    let scaled = xc * INV_LN2_F32;
    let n = floor_f32(scaled) as i32;
    let r = xc - (n as f32) * LN2_F32;
    let r2 = r * r;
    let poly = 1.0
        + r
        + r2 * 0.5
        + r2 * r * 0.166_666_67
        + r2 * r2 * 0.041_666_668
        + r2 * r2 * r * 0.008_333_334;
    let biased = ((n + 127).clamp(1, 254) as u32) << 23;
    let scale = f32::from_bits(biased);
    poly * scale
}

pub fn ln_approx(x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0 {
        return -80.0;
    }
    let bits = x.to_bits();
    let exp_biased = ((bits >> 23) & 0xff) as i32;
    let mut e = exp_biased - 127;
    let mant_bits = (bits & 0x007f_ffff) | 0x3f80_0000;
    let mut m = f32::from_bits(mant_bits);
    if m > 1.414_213_5 {
        m *= 0.5;
        e += 1;
    }
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let series = 2.0
        * y
        * (1.0
            + y2 * 0.333_333_34
            + y2 * y2 * 0.2
            + y2 * y2 * y2 * 0.142_857_15
            + y2 * y2 * y2 * y2 * 0.111_111_11);
    series + (e as f32) * LN2_F32
}

pub fn pow10_approx(x: f32) -> f32 {
    exp_approx(x * LN10_F32)
}

pub fn db_to_linear(db: f32) -> f32 {
    if !db.is_finite() || db <= -120.0 {
        return 0.0;
    }
    pow10_approx(clamp_f32(db, -120.0, 48.0) * 0.05)
}

pub fn linear_to_db(linear: f32) -> f32 {
    let a = abs_f32(linear);
    if !a.is_finite() || a <= 1.0e-6 {
        return -120.0;
    }
    20.0 * ln_approx(a) * INV_LN10_F32
}

pub fn soft_clip_tanh(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    if x > 3.0 {
        return 1.0;
    }
    if x < -3.0 {
        return -1.0;
    }
    let x2 = x * x;
    x * (27.0 + x2) / (27.0 + 9.0 * x2)
}

pub fn rt60_to_feedback_gain(loop_delay_samples: f32, sample_rate: f32, decay_seconds: f32) -> f32 {
    let sr = max_f32(sample_rate, MIN_SAMPLE_RATE);
    let rt60 = clamp_f32(decay_seconds, MIN_DECAY_SECONDS, MAX_DECAY_SECONDS);
    let loop_s = max_f32(loop_delay_samples, 1.0) / sr;
    let exponent = -3.0 * loop_s / rt60;
    clamp_f32(pow10_approx(exponent), 0.0, 0.999_5)
}

#[derive(Clone, Debug)]
pub struct FixedRingBuffer<const N: usize> {
    data: [f32; N],
    write_pos: usize,
    filled: usize,
}

impl<const N: usize> Default for FixedRingBuffer<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> FixedRingBuffer<N> {
    pub fn new() -> Self {
        Self {
            data: [0.0; N],
            write_pos: 0,
            filled: 0,
        }
    }

    pub fn capacity(&self) -> usize {
        N
    }

    pub fn len(&self) -> usize {
        self.filled
    }

    pub fn is_empty(&self) -> bool {
        self.filled == 0
    }

    pub fn write_index(&self) -> usize {
        self.write_pos
    }

    pub fn reset(&mut self) {
        self.data.fill(0.0);
        self.write_pos = 0;
        self.filled = 0;
    }

    pub fn push(&mut self, sample: f32) {
        if N == 0 {
            return;
        }
        self.data[self.write_pos] = sample;
        self.write_pos += 1;
        if self.write_pos >= N {
            self.write_pos = 0;
        }
        if self.filled < N {
            self.filled += 1;
        }
    }

    pub fn read_integer(&self, delay_samples: usize) -> f32 {
        if N == 0 {
            return 0.0;
        }
        let d = delay_samples.min(N - 1);
        let idx = if self.write_pos >= d {
            self.write_pos - d
        } else {
            self.write_pos + N - d
        };
        self.data[idx]
    }

    pub fn read_linear(&self, delay_samples: f32) -> f32 {
        if N < 2 {
            return self.read_integer(0);
        }
        let max_d = (N - 2) as f32;
        let d = clamp_f32(finite_or(delay_samples, 0.0), 0.0, max_d);
        let base = floor_f32(d);
        let frac = d - base;
        let i0 = base as usize;
        let s0 = self.read_integer(i0);
        let s1 = self.read_integer(i0 + 1);
        s0 + (s1 - s0) * frac
    }

    pub fn read_cubic(&self, delay_samples: f32) -> f32 {
        if N < 4 {
            return self.read_linear(delay_samples);
        }
        let max_d = (N - 3) as f32;
        let d = clamp_f32(finite_or(delay_samples, 1.0), 1.0, max_d);
        let base = floor_f32(d);
        let t = d - base;
        let i1 = base as usize;
        let ym1 = self.read_integer(i1 - 1);
        let y0 = self.read_integer(i1);
        let y1 = self.read_integer(i1 + 1);
        let y2 = self.read_integer(i1 + 2);
        let c0 = y0;
        let c1 = 0.5 * (y1 - ym1);
        let c2 = ym1 - 2.5 * y0 + 2.0 * y1 - 0.5 * y2;
        let c3 = 0.5 * (y2 - ym1) + 1.5 * (y0 - y1);
        ((c3 * t + c2) * t + c1) * t + c0
    }
}

#[derive(Clone, Copy, Debug)]
struct ParamSmoother {
    current: f32,
    target: f32,
    coeff: f32,
}

impl ParamSmoother {
    fn new(initial: f32, time_ms: f32, sample_rate: f32) -> Self {
        let coeff = Self::compute_coeff(time_ms, sample_rate);
        Self {
            current: initial,
            target: initial,
            coeff,
        }
    }

    fn compute_coeff(time_ms: f32, sample_rate: f32) -> f32 {
        let sr = max_f32(sample_rate, MIN_SAMPLE_RATE);
        let tau_samples = max_f32(time_ms * 0.001 * sr, 1.0);
        clamp_f32(exp_approx(-1.0 / tau_samples), 0.0, 0.999_9)
    }

    fn set_sample_rate(&mut self, time_ms: f32, sample_rate: f32) {
        self.coeff = Self::compute_coeff(time_ms, sample_rate);
    }

    fn set_target(&mut self, target: f32) {
        if target.is_finite() {
            self.target = target;
        }
    }

    fn snap(&mut self, value: f32) {
        if value.is_finite() {
            self.current = value;
            self.target = value;
        }
    }

    fn next(&mut self) -> f32 {
        self.current = self.target + self.coeff * (self.current - self.target);
        self.current
    }

    fn value(&self) -> f32 {
        self.current
    }
}

#[derive(Clone, Debug)]
pub struct PreDelayLine {
    left_buf: FixedRingBuffer<PRE_DELAY_CAPACITY>,
    right_buf: FixedRingBuffer<PRE_DELAY_CAPACITY>,
    delay_smoother: ParamSmoother,
    sample_rate: f32,
    target_ms: f32,
}

impl PreDelayLine {
    pub fn new(sample_rate: f32, delay_ms: f32) -> Result<Self, PlateReverbError> {
        ensure_finite(sample_rate)?;
        ensure_finite(delay_ms)?;
        if !(MIN_SAMPLE_RATE..=MAX_SAMPLE_RATE).contains(&sample_rate) {
            return Err(PlateReverbError::InvalidSampleRate);
        }
        if !(MIN_PRE_DELAY_MS..=MAX_PRE_DELAY_MS).contains(&delay_ms) {
            return Err(PlateReverbError::InvalidPreDelay);
        }
        let max_delay_samples = (PRE_DELAY_CAPACITY - 4) as f32;
        let target_samples = clamp_f32(delay_ms * 0.001 * sample_rate, 0.0, max_delay_samples);
        Ok(Self {
            left_buf: FixedRingBuffer::new(),
            right_buf: FixedRingBuffer::new(),
            delay_smoother: ParamSmoother::new(target_samples, 18.0, sample_rate),
            sample_rate,
            target_ms: delay_ms,
        })
    }

    pub fn set_delay_ms(&mut self, delay_ms: f32) -> Result<(), PlateReverbError> {
        ensure_finite(delay_ms)?;
        if !(MIN_PRE_DELAY_MS..=MAX_PRE_DELAY_MS).contains(&delay_ms) {
            return Err(PlateReverbError::InvalidPreDelay);
        }
        self.target_ms = delay_ms;
        let max_delay_samples = (PRE_DELAY_CAPACITY - 4) as f32;
        let target_samples = clamp_f32(delay_ms * 0.001 * self.sample_rate, 0.0, max_delay_samples);
        self.delay_smoother.set_target(target_samples);
        Ok(())
    }

    pub fn set_sample_rate(&mut self, sample_rate: f32) -> Result<(), PlateReverbError> {
        ensure_finite(sample_rate)?;
        if !(MIN_SAMPLE_RATE..=MAX_SAMPLE_RATE).contains(&sample_rate) {
            return Err(PlateReverbError::InvalidSampleRate);
        }
        self.sample_rate = sample_rate;
        self.delay_smoother.set_sample_rate(18.0, sample_rate);
        let max_delay_samples = (PRE_DELAY_CAPACITY - 4) as f32;
        let target_samples =
            clamp_f32(self.target_ms * 0.001 * sample_rate, 0.0, max_delay_samples);
        self.delay_smoother.snap(target_samples);
        Ok(())
    }

    pub fn snap_delay(&mut self) {
        let max_delay_samples = (PRE_DELAY_CAPACITY - 4) as f32;
        let target_samples = clamp_f32(
            self.target_ms * 0.001 * self.sample_rate,
            0.0,
            max_delay_samples,
        );
        self.delay_smoother.snap(target_samples);
    }

    pub fn current_delay_samples(&self) -> f32 {
        self.delay_smoother.value()
    }

    pub fn reset(&mut self) {
        self.left_buf.reset();
        self.right_buf.reset();
        self.snap_delay();
    }

    pub fn process_stereo(&mut self, left: f32, right: f32) -> (f32, f32) {
        self.left_buf.push(left);
        self.right_buf.push(right);
        let d = self.delay_smoother.next();
        if d <= 0.05 {
            (left, right)
        } else if d < 1.5 {
            (self.left_buf.read_linear(d), self.right_buf.read_linear(d))
        } else {
            (self.left_buf.read_cubic(d), self.right_buf.read_cubic(d))
        }
    }
}

#[derive(Clone, Debug)]
pub struct AllpassStage<const N: usize> {
    buffer: FixedRingBuffer<N>,
    delay_samples: f32,
    feedback: f32,
}

impl<const N: usize> AllpassStage<N> {
    pub fn new(delay_samples: f32, feedback: f32) -> Self {
        let max_d = (N.saturating_sub(4)) as f32;
        let d = clamp_f32(finite_or(delay_samples, 16.0), 1.0, max_f32(max_d, 1.0));
        let g = clamp_f32(finite_or(feedback, 0.5), -0.92, 0.92);
        Self {
            buffer: FixedRingBuffer::new(),
            delay_samples: d,
            feedback: g,
        }
    }

    pub fn set_delay_samples(&mut self, delay_samples: f32) {
        let max_d = (N.saturating_sub(4)) as f32;
        self.delay_samples = clamp_f32(finite_or(delay_samples, 16.0), 1.0, max_f32(max_d, 1.0));
    }

    pub fn set_feedback(&mut self, feedback: f32) {
        self.feedback = clamp_f32(finite_or(feedback, 0.5), -0.92, 0.92);
    }

    pub fn delay_samples(&self) -> f32 {
        self.delay_samples
    }

    pub fn feedback(&self) -> f32 {
        self.feedback
    }

    pub fn reset(&mut self) {
        self.buffer.reset();
    }

    pub fn process(&mut self, input: f32, denorm_counter: &mut u64) -> f32 {
        let delayed = self.buffer.read_linear(self.delay_samples);
        let g = self.feedback;
        let v = sanitize_sample(input - g * delayed, denorm_counter);
        let out = sanitize_sample(delayed + g * v, denorm_counter);
        self.buffer.push(v);
        out
    }

    pub fn process_modulated(
        &mut self,
        input: f32,
        mod_offset_samples: f32,
        denorm_counter: &mut u64,
    ) -> f32 {
        let max_d = (N.saturating_sub(4)) as f32;
        let d = clamp_f32(
            self.delay_samples + mod_offset_samples,
            1.5,
            max_f32(max_d, 1.5),
        );
        let delayed = self.buffer.read_cubic(d);
        let g = self.feedback;
        let v = sanitize_sample(input - g * delayed, denorm_counter);
        let out = sanitize_sample(delayed + g * v, denorm_counter);
        self.buffer.push(v);
        out
    }
}

#[derive(Clone, Debug)]
pub struct FourStageAllpassDiffuser {
    stage0: AllpassStage<INPUT_AP_CAP_0>,
    stage1: AllpassStage<INPUT_AP_CAP_1>,
    stage2: AllpassStage<INPUT_AP_CAP_2>,
    stage3: AllpassStage<INPUT_AP_CAP_3>,
    stage_enabled: [bool; INPUT_DIFFUSER_STAGES],
    diffusion: f32,
    sample_rate: f32,
    right_side: bool,
}

impl FourStageAllpassDiffuser {
    pub fn new(sample_rate: f32, diffusion: f32, right_side: bool) -> Self {
        let sr = clamp_f32(
            finite_or(sample_rate, DEFAULT_SAMPLE_RATE),
            MIN_SAMPLE_RATE,
            MAX_SAMPLE_RATE,
        );
        let d = clamp_f32(finite_or(diffusion, 0.72), MIN_DIFFUSION, MAX_DIFFUSION);
        let base_ms = if right_side {
            INPUT_AP_BASE_MS_R
        } else {
            INPUT_AP_BASE_MS_L
        };
        let scale = sr * 0.001;
        Self {
            stage0: AllpassStage::new(base_ms[0] * scale, d * INPUT_AP_COEFF_WEIGHTS[0]),
            stage1: AllpassStage::new(base_ms[1] * scale, d * INPUT_AP_COEFF_WEIGHTS[1]),
            stage2: AllpassStage::new(base_ms[2] * scale, d * INPUT_AP_COEFF_WEIGHTS[2]),
            stage3: AllpassStage::new(base_ms[3] * scale, d * INPUT_AP_COEFF_WEIGHTS[3]),
            stage_enabled: [true; INPUT_DIFFUSER_STAGES],
            diffusion: d,
            sample_rate: sr,
            right_side,
        }
    }

    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        let sr = clamp_f32(
            finite_or(sample_rate, DEFAULT_SAMPLE_RATE),
            MIN_SAMPLE_RATE,
            MAX_SAMPLE_RATE,
        );
        self.sample_rate = sr;
        let base_ms = if self.right_side {
            INPUT_AP_BASE_MS_R
        } else {
            INPUT_AP_BASE_MS_L
        };
        let scale = sr * 0.001;
        self.stage0.set_delay_samples(base_ms[0] * scale);
        self.stage1.set_delay_samples(base_ms[1] * scale);
        self.stage2.set_delay_samples(base_ms[2] * scale);
        self.stage3.set_delay_samples(base_ms[3] * scale);
    }

    pub fn set_diffusion(&mut self, diffusion: f32) -> Result<(), PlateReverbError> {
        ensure_finite(diffusion)?;
        if !(MIN_DIFFUSION..=MAX_DIFFUSION).contains(&diffusion) {
            return Err(PlateReverbError::InvalidDiffusionGain);
        }
        self.diffusion = diffusion;
        self.stage0
            .set_feedback(diffusion * INPUT_AP_COEFF_WEIGHTS[0]);
        self.stage1
            .set_feedback(diffusion * INPUT_AP_COEFF_WEIGHTS[1]);
        self.stage2
            .set_feedback(diffusion * INPUT_AP_COEFF_WEIGHTS[2]);
        self.stage3
            .set_feedback(diffusion * INPUT_AP_COEFF_WEIGHTS[3]);
        Ok(())
    }

    pub fn set_stage_enabled(
        &mut self,
        stage_index: usize,
        enabled: bool,
    ) -> Result<(), PlateReverbError> {
        if stage_index >= INPUT_DIFFUSER_STAGES {
            return Err(PlateReverbError::InvalidStageIndex);
        }
        self.stage_enabled[stage_index] = enabled;
        Ok(())
    }

    pub fn is_stage_enabled(&self, stage_index: usize) -> Result<bool, PlateReverbError> {
        if stage_index >= INPUT_DIFFUSER_STAGES {
            return Err(PlateReverbError::InvalidStageIndex);
        }
        Ok(self.stage_enabled[stage_index])
    }

    pub fn stage_delay_samples(&self, stage_index: usize) -> Result<f32, PlateReverbError> {
        match stage_index {
            0 => Ok(self.stage0.delay_samples()),
            1 => Ok(self.stage1.delay_samples()),
            2 => Ok(self.stage2.delay_samples()),
            3 => Ok(self.stage3.delay_samples()),
            _ => Err(PlateReverbError::InvalidStageIndex),
        }
    }

    pub fn stage_feedback(&self, stage_index: usize) -> Result<f32, PlateReverbError> {
        match stage_index {
            0 => Ok(self.stage0.feedback()),
            1 => Ok(self.stage1.feedback()),
            2 => Ok(self.stage2.feedback()),
            3 => Ok(self.stage3.feedback()),
            _ => Err(PlateReverbError::InvalidStageIndex),
        }
    }

    pub fn diffusion(&self) -> f32 {
        self.diffusion
    }

    pub fn sample_rate(&self) -> f32 {
        self.sample_rate
    }

    pub fn reset(&mut self) {
        self.stage0.reset();
        self.stage1.reset();
        self.stage2.reset();
        self.stage3.reset();
    }

    pub fn process(&mut self, input: f32, denorm_counter: &mut u64) -> f32 {
        let mut x = input;
        if self.stage_enabled[0] {
            x = self.stage0.process(x, denorm_counter);
        }
        if self.stage_enabled[1] {
            x = self.stage1.process(x, denorm_counter);
        }
        if self.stage_enabled[2] {
            x = self.stage2.process(x, denorm_counter);
        }
        if self.stage_enabled[3] {
            x = self.stage3.process(x, denorm_counter);
        }
        x
    }
}

#[derive(Clone, Copy, Debug)]
pub struct TwoPoleDampingFilter {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
    cutoff_hz: f32,
    q: f32,
    sample_rate: f32,
}

impl TwoPoleDampingFilter {
    pub fn new(sample_rate: f32, cutoff_hz: f32, q: f32) -> Self {
        let mut filter = Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
            cutoff_hz: 6_800.0,
            q: 0.707_106_8,
            sample_rate: DEFAULT_SAMPLE_RATE,
        };
        filter.update_coefficients(sample_rate, cutoff_hz, q);
        filter
    }

    pub fn update_coefficients(&mut self, sample_rate: f32, cutoff_hz: f32, q: f32) {
        let sr = clamp_f32(
            finite_or(sample_rate, DEFAULT_SAMPLE_RATE),
            MIN_SAMPLE_RATE,
            MAX_SAMPLE_RATE,
        );
        let max_fc = sr * MAX_DAMPING_RATIO;
        let fc = clamp_f32(finite_or(cutoff_hz, 6_800.0), MIN_DAMPING_HZ, max_fc);
        let qv = clamp_f32(finite_or(q, 0.707_106_8), MIN_DAMPING_Q, MAX_DAMPING_Q);

        let w0 = TAU_F32 * fc / sr;
        let cos_w0 = cos_approx(w0);
        let sin_w0 = sin_approx(w0);
        let alpha = sin_w0 / (2.0 * qv);

        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / max_f32(a0, 1.0e-6);
        let b1_raw = 1.0 - cos_w0;
        let b0_raw = 0.5 * b1_raw;

        self.b0 = b0_raw * inv_a0;
        self.b1 = b1_raw * inv_a0;
        self.b2 = b0_raw * inv_a0;
        self.a1 = (-2.0 * cos_w0) * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
        self.cutoff_hz = fc;
        self.q = qv;
        self.sample_rate = sr;
    }

    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    pub fn process(&mut self, input: f32, denorm_counter: &mut u64) -> f32 {
        let out = self.b0 * input + self.z1;
        let next_z1 = self.b1 * input - self.a1 * out + self.z2;
        let next_z2 = self.b2 * input - self.a2 * out;
        self.z1 = sanitize_sample(next_z1, denorm_counter);
        self.z2 = sanitize_sample(next_z2, denorm_counter);
        sanitize_sample(out, denorm_counter)
    }

    pub fn magnitude_db_at(&self, freq_hz: f32) -> f32 {
        let fc = clamp_f32(finite_or(freq_hz, 1_000.0), 1.0, self.sample_rate * 0.49);
        let w = TAU_F32 * fc / self.sample_rate;
        let c1 = cos_approx(w);
        let s1 = sin_approx(w);
        let c2 = cos_approx(2.0 * w);
        let s2 = sin_approx(2.0 * w);

        let nr = self.b0 + self.b1 * c1 + self.b2 * c2;
        let ni = -(self.b1 * s1 + self.b2 * s2);
        let dr = 1.0 + self.a1 * c1 + self.a2 * c2;
        let di = -(self.a1 * s1 + self.a2 * s2);

        let num = sqrt_approx(nr * nr + ni * ni);
        let den = max_f32(sqrt_approx(dr * dr + di * di), 1.0e-6);
        linear_to_db(num / den)
    }

    pub fn cutoff_hz(&self) -> f32 {
        self.cutoff_hz
    }

    pub fn q_factor(&self) -> f32 {
        self.q
    }
}

#[derive(Clone, Copy, Debug)]
pub struct LowDecayFilter {
    coeff: f32,
    prev_in: f32,
    prev_out: f32,
    cutoff_hz: f32,
    sample_rate: f32,
}

impl LowDecayFilter {
    pub fn new(sample_rate: f32, cutoff_hz: f32) -> Self {
        let mut filter = Self {
            coeff: 0.98,
            prev_in: 0.0,
            prev_out: 0.0,
            cutoff_hz: 110.0,
            sample_rate: DEFAULT_SAMPLE_RATE,
        };
        filter.update(sample_rate, cutoff_hz);
        filter
    }

    pub fn update(&mut self, sample_rate: f32, cutoff_hz: f32) {
        let sr = clamp_f32(
            finite_or(sample_rate, DEFAULT_SAMPLE_RATE),
            MIN_SAMPLE_RATE,
            MAX_SAMPLE_RATE,
        );
        let fc = clamp_f32(finite_or(cutoff_hz, 110.0), MIN_LOW_CUT_HZ, MAX_LOW_CUT_HZ);
        let r = exp_approx(-TAU_F32 * fc / sr);
        self.coeff = clamp_f32(r, 0.25, 0.999);
        self.cutoff_hz = fc;
        self.sample_rate = sr;
    }

    pub fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }

    pub fn process(&mut self, input: f32, denorm_counter: &mut u64) -> f32 {
        let out = 0.5 * (1.0 + self.coeff) * (input - self.prev_in) + self.coeff * self.prev_out;
        self.prev_in = sanitize_sample(input, denorm_counter);
        self.prev_out = sanitize_sample(out, denorm_counter);
        self.prev_out
    }

    pub fn magnitude_db_at(&self, freq_hz: f32) -> f32 {
        let fc = clamp_f32(finite_or(freq_hz, 100.0), 1.0, self.sample_rate * 0.49);
        let w = TAU_F32 * fc / self.sample_rate;
        let c = cos_approx(w);
        let s = sin_approx(w);
        let k = 0.5 * (1.0 + self.coeff);
        let nr = k * (1.0 - c);
        let ni = k * s;
        let dr = 1.0 - self.coeff * c;
        let di = self.coeff * s;
        let num = sqrt_approx(nr * nr + ni * ni);
        let den = max_f32(sqrt_approx(dr * dr + di * di), 1.0e-6);
        linear_to_db(num / den)
    }

    pub fn cutoff_hz(&self) -> f32 {
        self.cutoff_hz
    }
}

#[derive(Clone, Copy, Debug)]
struct DcBlocker {
    r: f32,
    prev_in: f32,
    prev_out: f32,
}

impl DcBlocker {
    fn new(r: f32) -> Self {
        Self {
            r: clamp_f32(r, 0.9, 0.999_5),
            prev_in: 0.0,
            prev_out: 0.0,
        }
    }

    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }

    fn process(&mut self, input: f32, denorm_counter: &mut u64) -> f32 {
        let out = input - self.prev_in + self.r * self.prev_out;
        self.prev_in = sanitize_sample(input, denorm_counter);
        self.prev_out = sanitize_sample(out, denorm_counter);
        self.prev_out
    }
}

#[derive(Clone, Copy, Debug)]
struct PlateLfo {
    phase: f32,
    inc: f32,
    sample_rate: f32,
    rate_hz: f32,
}

impl PlateLfo {
    fn new(sample_rate: f32, rate_hz: f32) -> Self {
        let sr = clamp_f32(
            finite_or(sample_rate, DEFAULT_SAMPLE_RATE),
            MIN_SAMPLE_RATE,
            MAX_SAMPLE_RATE,
        );
        let r = clamp_f32(finite_or(rate_hz, 0.65), MIN_MOD_RATE_HZ, MAX_MOD_RATE_HZ);
        Self {
            phase: 0.0,
            inc: TAU_F32 * r / sr,
            sample_rate: sr,
            rate_hz: r,
        }
    }

    fn set_params(&mut self, sample_rate: f32, rate_hz: f32) {
        let sr = clamp_f32(
            finite_or(sample_rate, DEFAULT_SAMPLE_RATE),
            MIN_SAMPLE_RATE,
            MAX_SAMPLE_RATE,
        );
        let r = clamp_f32(finite_or(rate_hz, 0.65), MIN_MOD_RATE_HZ, MAX_MOD_RATE_HZ);
        self.sample_rate = sr;
        self.rate_hz = r;
        self.inc = TAU_F32 * r / sr;
    }

    fn reset(&mut self) {
        self.phase = 0.0;
    }

    fn next_quadrature(&mut self) -> (f32, f32) {
        let s = sin_approx(self.phase);
        let c = cos_approx(self.phase);
        self.phase += self.inc;
        if self.phase >= TAU_F32 {
            self.phase -= TAU_F32;
        }
        (s, c)
    }
}

#[derive(Clone, Copy, Debug)]
struct PlateSaturator {
    drive: f32,
}

impl PlateSaturator {
    fn new(drive: f32) -> Self {
        Self {
            drive: clamp_f32(finite_or(drive, 0.12), MIN_DRIVE, MAX_DRIVE),
        }
    }

    fn set_drive(&mut self, drive: f32) {
        self.drive = clamp_f32(finite_or(drive, 0.12), MIN_DRIVE, MAX_DRIVE);
    }

    fn process(&self, input: f32, clip_counter: &mut u64) -> f32 {
        let x = finite_or(input, 0.0);
        let shaped = if self.drive <= 0.001 {
            x
        } else {
            let k = 1.0 + self.drive * 2.4;
            let norm = max_f32(soft_clip_tanh(k), 0.25);
            let wet = soft_clip_tanh(x * k) / norm;
            x + (wet - x) * self.drive
        };
        if shaped > SAFETY_CLIP_LIMIT {
            *clip_counter = clip_counter.saturating_add(1);
            SAFETY_CLIP_LIMIT
        } else if shaped < -SAFETY_CLIP_LIMIT {
            *clip_counter = clip_counter.saturating_add(1);
            -SAFETY_CLIP_LIMIT
        } else {
            shaped
        }
    }
}

#[derive(Clone, Debug)]
pub struct PlateReverbTank {
    ap_a_l: AllpassStage<TANK_AP_CAP_A>,
    ap_a_r: AllpassStage<TANK_AP_CAP_A>,
    delay_a_l: FixedRingBuffer<TANK_DELAY_CAP_A>,
    delay_a_r: FixedRingBuffer<TANK_DELAY_CAP_A>,
    damp_l: TwoPoleDampingFilter,
    damp_r: TwoPoleDampingFilter,
    low_cut_l: LowDecayFilter,
    low_cut_r: LowDecayFilter,
    ap_b_l: AllpassStage<TANK_AP_CAP_B>,
    ap_b_r: AllpassStage<TANK_AP_CAP_B>,
    delay_b_l: FixedRingBuffer<TANK_DELAY_CAP_B>,
    delay_b_r: FixedRingBuffer<TANK_DELAY_CAP_B>,
    dc_l: DcBlocker,
    dc_r: DcBlocker,
    sat_l: PlateSaturator,
    sat_r: PlateSaturator,
    lfo: PlateLfo,
    delay_a_samples_l: f32,
    delay_a_samples_r: f32,
    delay_b_samples_l: f32,
    delay_b_samples_r: f32,
    cross_l: f32,
    cross_r: f32,
    feedback_gain: f32,
    mod_depth_samples: f32,
    sample_rate: f32,
    decay_seconds: f32,
    freeze: bool,
    dc_block_enabled: bool,
}

impl PlateReverbTank {
    pub fn new(config: &PlateConfig) -> Self {
        let sr = config.sample_rate;
        let ms = sr * 0.001;
        let delay_a_l = clamp_f32(
            TANK_DELAY_A_BASE_MS_L * ms,
            32.0,
            (TANK_DELAY_CAP_A - 8) as f32,
        );
        let delay_a_r = clamp_f32(
            TANK_DELAY_A_BASE_MS_R * ms,
            32.0,
            (TANK_DELAY_CAP_A - 8) as f32,
        );
        let delay_b_l = clamp_f32(
            TANK_DELAY_B_BASE_MS_L * ms,
            32.0,
            (TANK_DELAY_CAP_B - 8) as f32,
        );
        let delay_b_r = clamp_f32(
            TANK_DELAY_B_BASE_MS_R * ms,
            32.0,
            (TANK_DELAY_CAP_B - 8) as f32,
        );
        let ap_a_l_d = TANK_AP_A_BASE_MS_L * ms;
        let ap_a_r_d = TANK_AP_A_BASE_MS_R * ms;
        let ap_b_l_d = TANK_AP_B_BASE_MS_L * ms;
        let ap_b_r_d = TANK_AP_B_BASE_MS_R * ms;
        let total_loop_samples =
            0.5 * (delay_a_l + delay_b_l + delay_a_r + delay_b_r + ap_a_l_d + ap_b_l_d);
        let fb = rt60_to_feedback_gain(total_loop_samples, sr, config.decay_seconds);
        let effective_q = clamp_f32(
            0.5 * (config.damping_q + config.damping_slope.q_factor()),
            MIN_DAMPING_Q,
            MAX_DAMPING_Q,
        );
        let mod_depth_samples = config.mod_depth * 0.000_95 * sr;

        Self {
            ap_a_l: AllpassStage::new(ap_a_l_d, -config.tank_diffusion * 0.92),
            ap_a_r: AllpassStage::new(ap_a_r_d, -config.tank_diffusion * 0.92),
            delay_a_l: FixedRingBuffer::new(),
            delay_a_r: FixedRingBuffer::new(),
            damp_l: TwoPoleDampingFilter::new(sr, config.damping_hz, effective_q),
            damp_r: TwoPoleDampingFilter::new(sr, config.damping_hz, effective_q),
            low_cut_l: LowDecayFilter::new(sr, config.low_cut_hz),
            low_cut_r: LowDecayFilter::new(sr, config.low_cut_hz),
            ap_b_l: AllpassStage::new(ap_b_l_d, config.tank_diffusion * 0.72),
            ap_b_r: AllpassStage::new(ap_b_r_d, config.tank_diffusion * 0.72),
            delay_b_l: FixedRingBuffer::new(),
            delay_b_r: FixedRingBuffer::new(),
            dc_l: DcBlocker::new(DC_BLOCK_DEFAULT_R),
            dc_r: DcBlocker::new(DC_BLOCK_DEFAULT_R),
            sat_l: PlateSaturator::new(config.drive),
            sat_r: PlateSaturator::new(config.drive),
            lfo: PlateLfo::new(sr, config.mod_rate_hz),
            delay_a_samples_l: delay_a_l,
            delay_a_samples_r: delay_a_r,
            delay_b_samples_l: delay_b_l,
            delay_b_samples_r: delay_b_r,
            cross_l: 0.0,
            cross_r: 0.0,
            feedback_gain: fb,
            mod_depth_samples,
            sample_rate: sr,
            decay_seconds: config.decay_seconds,
            freeze: config.freeze,
            dc_block_enabled: config.dc_block_enabled,
        }
    }

    pub fn update_from_config(&mut self, config: &PlateConfig) {
        let sr = config.sample_rate;
        let ms = sr * 0.001;
        self.delay_a_samples_l = clamp_f32(
            TANK_DELAY_A_BASE_MS_L * ms,
            32.0,
            (TANK_DELAY_CAP_A - 8) as f32,
        );
        self.delay_a_samples_r = clamp_f32(
            TANK_DELAY_A_BASE_MS_R * ms,
            32.0,
            (TANK_DELAY_CAP_A - 8) as f32,
        );
        self.delay_b_samples_l = clamp_f32(
            TANK_DELAY_B_BASE_MS_L * ms,
            32.0,
            (TANK_DELAY_CAP_B - 8) as f32,
        );
        self.delay_b_samples_r = clamp_f32(
            TANK_DELAY_B_BASE_MS_R * ms,
            32.0,
            (TANK_DELAY_CAP_B - 8) as f32,
        );

        self.ap_a_l.set_delay_samples(TANK_AP_A_BASE_MS_L * ms);
        self.ap_a_r.set_delay_samples(TANK_AP_A_BASE_MS_R * ms);
        self.ap_b_l.set_delay_samples(TANK_AP_B_BASE_MS_L * ms);
        self.ap_b_r.set_delay_samples(TANK_AP_B_BASE_MS_R * ms);
        self.ap_a_l.set_feedback(-config.tank_diffusion * 0.92);
        self.ap_a_r.set_feedback(-config.tank_diffusion * 0.92);
        self.ap_b_l.set_feedback(config.tank_diffusion * 0.72);
        self.ap_b_r.set_feedback(config.tank_diffusion * 0.72);

        let effective_q = clamp_f32(
            0.5 * (config.damping_q + config.damping_slope.q_factor()),
            MIN_DAMPING_Q,
            MAX_DAMPING_Q,
        );
        self.damp_l
            .update_coefficients(sr, config.damping_hz, effective_q);
        self.damp_r
            .update_coefficients(sr, config.damping_hz, effective_q);
        self.low_cut_l.update(sr, config.low_cut_hz);
        self.low_cut_r.update(sr, config.low_cut_hz);
        self.sat_l.set_drive(config.drive);
        self.sat_r.set_drive(config.drive);
        self.lfo.set_params(sr, config.mod_rate_hz);

        let total_loop_samples = 0.5
            * (self.delay_a_samples_l
                + self.delay_b_samples_l
                + self.delay_a_samples_r
                + self.delay_b_samples_r
                + self.ap_a_l.delay_samples()
                + self.ap_b_l.delay_samples());
        self.feedback_gain = rt60_to_feedback_gain(total_loop_samples, sr, config.decay_seconds);
        self.mod_depth_samples = config.mod_depth * 0.000_95 * sr;
        self.sample_rate = sr;
        self.decay_seconds = config.decay_seconds;
        self.freeze = config.freeze;
        self.dc_block_enabled = config.dc_block_enabled;
    }

    pub fn reset(&mut self) {
        self.ap_a_l.reset();
        self.ap_a_r.reset();
        self.delay_a_l.reset();
        self.delay_a_r.reset();
        self.damp_l.reset();
        self.damp_r.reset();
        self.low_cut_l.reset();
        self.low_cut_r.reset();
        self.ap_b_l.reset();
        self.ap_b_r.reset();
        self.delay_b_l.reset();
        self.delay_b_r.reset();
        self.dc_l.reset();
        self.dc_r.reset();
        self.lfo.reset();
        self.cross_l = 0.0;
        self.cross_r = 0.0;
    }

    pub fn feedback_gain(&self) -> f32 {
        if self.freeze {
            0.999_8
        } else {
            self.feedback_gain
        }
    }

    pub fn damping_magnitude_db_at(&self, freq_hz: f32) -> f32 {
        self.damp_l.magnitude_db_at(freq_hz)
    }

    pub fn low_cut_magnitude_db_at(&self, freq_hz: f32) -> f32 {
        self.low_cut_l.magnitude_db_at(freq_hz)
    }

    pub fn process_frame(
        &mut self,
        in_left: f32,
        in_right: f32,
        tap_matrix: &TapMatrixConfig,
        denorm_counter: &mut u64,
        clip_counter: &mut u64,
    ) -> (f32, f32, f32) {
        let (mod_sin, mod_cos) = self.lfo.next_quadrature();
        let mod_l = mod_sin * self.mod_depth_samples;
        let mod_r = mod_cos * self.mod_depth_samples;

        let fb = self.feedback_gain();
        let inject_l = if self.freeze { 0.0 } else { in_left };
        let inject_r = if self.freeze { 0.0 } else { in_right };

        let x_l = sanitize_sample(inject_l + fb * self.cross_r, denorm_counter);
        let x_r = sanitize_sample(inject_r + fb * self.cross_l, denorm_counter);

        let ap1_l = self.ap_a_l.process_modulated(x_l, mod_l, denorm_counter);
        let ap1_r = self.ap_a_r.process_modulated(x_r, mod_r, denorm_counter);

        self.delay_a_l.push(ap1_l);
        self.delay_a_r.push(ap1_r);

        let da_l = self.delay_a_l.read_linear(self.delay_a_samples_l);
        let da_r = self.delay_a_r.read_linear(self.delay_a_samples_r);

        let (damped_l, damped_r) = if self.freeze {
            (da_l, da_r)
        } else {
            let dl = self.damp_l.process(da_l, denorm_counter);
            let dr = self.damp_r.process(da_r, denorm_counter);
            (
                self.low_cut_l.process(dl, denorm_counter),
                self.low_cut_r.process(dr, denorm_counter),
            )
        };

        let ap2_l = self.ap_b_l.process(damped_l * fb, denorm_counter);
        let ap2_r = self.ap_b_r.process(damped_r * fb, denorm_counter);

        self.delay_b_l.push(ap2_l);
        self.delay_b_r.push(ap2_r);

        let mut db_l = self.delay_b_l.read_linear(self.delay_b_samples_l);
        let mut db_r = self.delay_b_r.read_linear(self.delay_b_samples_r);

        if self.dc_block_enabled {
            db_l = self.dc_l.process(db_l, denorm_counter);
            db_r = self.dc_r.process(db_r, denorm_counter);
        }

        self.cross_l = self.sat_l.process(db_l, clip_counter);
        self.cross_r = self.sat_r.process(db_r, clip_counter);

        let (out_l, out_r) = self.read_stereo_taps(tap_matrix);
        let energy = 0.5 * (self.cross_l * self.cross_l + self.cross_r * self.cross_r);
        (
            sanitize_sample(out_l, denorm_counter),
            sanitize_sample(out_r, denorm_counter),
            sanitize_sample(energy, denorm_counter),
        )
    }

    fn read_stereo_taps(&self, tap_matrix: &TapMatrixConfig) -> (f32, f32) {
        let mut sum_l = 0.0;
        let mut sum_r = 0.0;
        let mut norm_l = 0.0;
        let mut norm_r = 0.0;

        let mut i = 0usize;
        while i < TAP_COUNT_PER_SIDE {
            let tl = tap_matrix.left_taps[i];
            let tr = tap_matrix.right_taps[i];

            let tap_a_l = self
                .delay_a_l
                .read_linear(self.delay_a_samples_l * tl.delay_ratio);
            let tap_b_r = self
                .delay_b_r
                .read_linear(self.delay_b_samples_r * tl.delay_ratio);
            let mixed_l = tap_a_l * (1.0 - tl.cross_feed) + tap_b_r * tl.cross_feed;
            sum_l += mixed_l * tl.gain * tl.polarity.sign();
            norm_l += tl.gain;

            let tap_a_r = self
                .delay_a_r
                .read_linear(self.delay_a_samples_r * tr.delay_ratio);
            let tap_b_l = self
                .delay_b_l
                .read_linear(self.delay_b_samples_l * tr.delay_ratio);
            let mixed_r = tap_a_r * (1.0 - tr.cross_feed) + tap_b_l * tr.cross_feed;
            sum_r += mixed_r * tr.gain * tr.polarity.sign();
            norm_r += tr.gain;

            i += 1;
        }

        let inv_l = 1.0 / max_f32(sqrt_approx(norm_l), 1.0);
        let inv_r = 1.0 / max_f32(sqrt_approx(norm_r), 1.0);
        (sum_l * inv_l, sum_r * inv_r)
    }

    pub fn effective_loop_delay_ms(&self) -> f32 {
        let avg_samples = 0.5
            * (self.delay_a_samples_l
                + self.delay_b_samples_l
                + self.delay_a_samples_r
                + self.delay_b_samples_r
                + self.ap_a_l.delay_samples()
                + self.ap_b_l.delay_samples());
        avg_samples * 1_000.0 / max_f32(self.sample_rate, MIN_SAMPLE_RATE)
    }
}

#[derive(Clone, Debug)]
pub struct PlateReverbProcessor {
    config: PlateConfig,
    tap_matrix: TapMatrixConfig,
    pre_delay: PreDelayLine,
    diffuser_l: FourStageAllpassDiffuser,
    diffuser_r: FourStageAllpassDiffuser,
    tank: PlateReverbTank,
    wet_smoother: ParamSmoother,
    width_smoother: ParamSmoother,
    in_gain_smoother: ParamSmoother,
    out_gain_smoother: ParamSmoother,
    meters: ReverbMeterSnapshot,
    input_sq_accum: f32,
    output_sq_accum: f32,
    meter_frames_accum: u64,
}

impl PlateReverbProcessor {
    pub fn new(config: PlateConfig) -> Result<Self, PlateReverbError> {
        config.validate()?;
        let pre_delay = PreDelayLine::new(config.sample_rate, config.pre_delay_ms)?;
        let diffuser_l =
            FourStageAllpassDiffuser::new(config.sample_rate, config.input_diffusion, false);
        let diffuser_r =
            FourStageAllpassDiffuser::new(config.sample_rate, config.input_diffusion, true);
        let tank = PlateReverbTank::new(&config);
        let in_lin = db_to_linear(config.input_gain_db);
        let out_lin = db_to_linear(config.output_gain_db);

        Ok(Self {
            config,
            tap_matrix: TapMatrixConfig::default(),
            pre_delay,
            diffuser_l,
            diffuser_r,
            tank,
            wet_smoother: ParamSmoother::new(config.wet_dry, 16.0, config.sample_rate),
            width_smoother: ParamSmoother::new(config.stereo_width, 16.0, config.sample_rate),
            in_gain_smoother: ParamSmoother::new(in_lin, 12.0, config.sample_rate),
            out_gain_smoother: ParamSmoother::new(out_lin, 12.0, config.sample_rate),
            meters: ReverbMeterSnapshot::default(),
            input_sq_accum: 0.0,
            output_sq_accum: 0.0,
            meter_frames_accum: 0,
        })
    }

    pub fn from_preset(sample_rate: f32, preset: PlatePreset) -> Result<Self, PlateReverbError> {
        let cfg = PlateConfig::from_preset(sample_rate, preset);
        Self::new(cfg)
    }

    pub fn apply_preset(&mut self, preset: PlatePreset) -> Result<(), PlateReverbError> {
        let cfg = PlateConfig::from_preset(self.config.sample_rate, preset);
        self.set_config(cfg)
    }

    pub fn set_config(&mut self, config: PlateConfig) -> Result<(), PlateReverbError> {
        config.validate()?;
        let sr_changed = abs_f32(config.sample_rate - self.config.sample_rate) > 1.0;
        self.config = config;
        if sr_changed {
            self.pre_delay.set_sample_rate(config.sample_rate)?;
            self.diffuser_l.set_sample_rate(config.sample_rate);
            self.diffuser_r.set_sample_rate(config.sample_rate);
            self.wet_smoother.set_sample_rate(16.0, config.sample_rate);
            self.width_smoother
                .set_sample_rate(16.0, config.sample_rate);
            self.in_gain_smoother
                .set_sample_rate(12.0, config.sample_rate);
            self.out_gain_smoother
                .set_sample_rate(12.0, config.sample_rate);
        }
        self.pre_delay.set_delay_ms(config.pre_delay_ms)?;
        self.diffuser_l.set_diffusion(config.input_diffusion)?;
        self.diffuser_r.set_diffusion(config.input_diffusion)?;
        self.tank.update_from_config(&config);
        self.wet_smoother.set_target(config.wet_dry);
        self.width_smoother.set_target(config.stereo_width);
        self.in_gain_smoother
            .set_target(db_to_linear(config.input_gain_db));
        self.out_gain_smoother
            .set_target(db_to_linear(config.output_gain_db));
        Ok(())
    }

    pub fn config(&self) -> &PlateConfig {
        &self.config
    }

    pub fn set_tap_matrix(&mut self, matrix: TapMatrixConfig) -> Result<(), PlateReverbError> {
        matrix.validate()?;
        self.tap_matrix = matrix;
        Ok(())
    }

    pub fn tap_matrix(&self) -> &TapMatrixConfig {
        &self.tap_matrix
    }

    pub fn set_pre_delay_ms(&mut self, ms: f32) -> Result<(), PlateReverbError> {
        ensure_finite(ms)?;
        if !(MIN_PRE_DELAY_MS..=MAX_PRE_DELAY_MS).contains(&ms) {
            return Err(PlateReverbError::InvalidPreDelay);
        }
        self.config.pre_delay_ms = ms;
        self.pre_delay.set_delay_ms(ms)
    }

    pub fn set_decay_seconds(&mut self, seconds: f32) -> Result<(), PlateReverbError> {
        ensure_finite(seconds)?;
        if !(MIN_DECAY_SECONDS..=MAX_DECAY_SECONDS).contains(&seconds) {
            return Err(PlateReverbError::InvalidDecayTime);
        }
        self.config.decay_seconds = seconds;
        self.tank.update_from_config(&self.config);
        Ok(())
    }

    pub fn set_input_diffusion(&mut self, diffusion: f32) -> Result<(), PlateReverbError> {
        ensure_finite(diffusion)?;
        if !(MIN_DIFFUSION..=MAX_DIFFUSION).contains(&diffusion) {
            return Err(PlateReverbError::InvalidDiffusionGain);
        }
        self.config.input_diffusion = diffusion;
        self.diffuser_l.set_diffusion(diffusion)?;
        self.diffuser_r.set_diffusion(diffusion)
    }

    pub fn set_tank_diffusion(&mut self, diffusion: f32) -> Result<(), PlateReverbError> {
        ensure_finite(diffusion)?;
        if !(MIN_DIFFUSION..=MAX_DIFFUSION).contains(&diffusion) {
            return Err(PlateReverbError::InvalidDiffusionGain);
        }
        self.config.tank_diffusion = diffusion;
        self.tank.update_from_config(&self.config);
        Ok(())
    }

    pub fn set_damping_hz(&mut self, cutoff_hz: f32) -> Result<(), PlateReverbError> {
        ensure_finite(cutoff_hz)?;
        let max_fc = self.config.sample_rate * MAX_DAMPING_RATIO;
        if !(MIN_DAMPING_HZ..=max_fc).contains(&cutoff_hz) {
            return Err(PlateReverbError::InvalidDampingFrequency);
        }
        if cutoff_hz <= self.config.low_cut_hz {
            return Err(PlateReverbError::InvalidLowCutFrequency);
        }
        self.config.damping_hz = cutoff_hz;
        self.tank.update_from_config(&self.config);
        Ok(())
    }

    pub fn set_low_cut_hz(&mut self, cutoff_hz: f32) -> Result<(), PlateReverbError> {
        ensure_finite(cutoff_hz)?;
        if !(MIN_LOW_CUT_HZ..=MAX_LOW_CUT_HZ).contains(&cutoff_hz)
            || cutoff_hz >= self.config.damping_hz
        {
            return Err(PlateReverbError::InvalidLowCutFrequency);
        }
        self.config.low_cut_hz = cutoff_hz;
        self.tank.update_from_config(&self.config);
        Ok(())
    }

    pub fn set_damping_slope(&mut self, slope: DampingSlope) {
        self.config.damping_slope = slope;
        self.tank.update_from_config(&self.config);
    }

    pub fn set_wet_dry(&mut self, wet_dry: f32) -> Result<(), PlateReverbError> {
        ensure_finite(wet_dry)?;
        if !(MIN_WET_DRY..=MAX_WET_DRY).contains(&wet_dry) {
            return Err(PlateReverbError::InvalidWetDryMix);
        }
        self.config.wet_dry = wet_dry;
        self.wet_smoother.set_target(wet_dry);
        Ok(())
    }

    pub fn set_stereo_width(&mut self, width: f32) -> Result<(), PlateReverbError> {
        ensure_finite(width)?;
        if !(MIN_STEREO_WIDTH..=MAX_STEREO_WIDTH).contains(&width) {
            return Err(PlateReverbError::InvalidStereoWidth);
        }
        self.config.stereo_width = width;
        self.width_smoother.set_target(width);
        Ok(())
    }

    pub fn set_modulation(&mut self, rate_hz: f32, depth: f32) -> Result<(), PlateReverbError> {
        ensure_finite(rate_hz)?;
        ensure_finite(depth)?;
        if !(MIN_MOD_RATE_HZ..=MAX_MOD_RATE_HZ).contains(&rate_hz) {
            return Err(PlateReverbError::InvalidModulationRate);
        }
        if !(MIN_MOD_DEPTH..=MAX_MOD_DEPTH).contains(&depth) {
            return Err(PlateReverbError::InvalidModulationDepth);
        }
        self.config.mod_rate_hz = rate_hz;
        self.config.mod_depth = depth;
        self.tank.update_from_config(&self.config);
        Ok(())
    }

    pub fn set_drive(&mut self, drive: f32) -> Result<(), PlateReverbError> {
        ensure_finite(drive)?;
        if !(MIN_DRIVE..=MAX_DRIVE).contains(&drive) {
            return Err(PlateReverbError::InvalidDriveAmount);
        }
        self.config.drive = drive;
        self.tank.update_from_config(&self.config);
        Ok(())
    }

    pub fn set_input_gain_db(&mut self, gain_db: f32) -> Result<(), PlateReverbError> {
        ensure_finite(gain_db)?;
        if !(MIN_GAIN_DB..=MAX_GAIN_DB).contains(&gain_db) {
            return Err(PlateReverbError::InvalidGainDb);
        }
        self.config.input_gain_db = gain_db;
        self.in_gain_smoother.set_target(db_to_linear(gain_db));
        Ok(())
    }

    pub fn set_output_gain_db(&mut self, gain_db: f32) -> Result<(), PlateReverbError> {
        ensure_finite(gain_db)?;
        if !(MIN_GAIN_DB..=MAX_GAIN_DB).contains(&gain_db) {
            return Err(PlateReverbError::InvalidGainDb);
        }
        self.config.output_gain_db = gain_db;
        self.out_gain_smoother.set_target(db_to_linear(gain_db));
        Ok(())
    }

    pub fn set_freeze(&mut self, freeze: bool) {
        self.config.freeze = freeze;
        self.tank.update_from_config(&self.config);
    }

    pub fn set_bypass(&mut self, bypass: bool) {
        self.config.bypass = bypass;
    }

    pub fn set_stereo_mode(&mut self, mode: StereoMode) {
        self.config.stereo_mode = mode;
    }

    pub fn set_input_diffuser_stage_enabled(
        &mut self,
        stage_index: usize,
        enabled: bool,
    ) -> Result<(), PlateReverbError> {
        self.diffuser_l.set_stage_enabled(stage_index, enabled)?;
        self.diffuser_r.set_stage_enabled(stage_index, enabled)
    }

    pub fn snap_smoothers(&mut self) {
        self.pre_delay.snap_delay();
        self.wet_smoother.snap(self.config.wet_dry);
        self.width_smoother.snap(self.config.stereo_width);
        self.in_gain_smoother
            .snap(db_to_linear(self.config.input_gain_db));
        self.out_gain_smoother
            .snap(db_to_linear(self.config.output_gain_db));
    }

    pub fn reset(&mut self) {
        self.pre_delay.reset();
        self.diffuser_l.reset();
        self.diffuser_r.reset();
        self.tank.reset();
        self.snap_smoothers();
        self.reset_meters();
    }

    pub fn reset_meters(&mut self) {
        self.meters = ReverbMeterSnapshot::default();
        self.input_sq_accum = 0.0;
        self.output_sq_accum = 0.0;
        self.meter_frames_accum = 0;
    }

    pub fn metering(&self) -> ReverbMeterSnapshot {
        self.meters
    }

    pub fn effective_pre_delay_samples(&self) -> f32 {
        self.pre_delay.current_delay_samples()
    }

    pub fn effective_tank_loop_ms(&self) -> f32 {
        self.tank.effective_loop_delay_ms()
    }

    pub fn damping_response_db(&self, freq_hz: f32) -> f32 {
        self.tank.damping_magnitude_db_at(freq_hz)
    }

    pub fn low_cut_response_db(&self, freq_hz: f32) -> f32 {
        self.tank.low_cut_magnitude_db_at(freq_hz)
    }

    pub fn tank_feedback_gain(&self) -> f32 {
        self.tank.feedback_gain()
    }

    pub fn process_sample(&mut self, left: f32, right: f32) -> (f32, f32) {
        let mut denorm_count = self.meters.denormal_flush_count;
        let mut clip_count = self.meters.clip_count;

        let dry_l = sanitize_sample(left, &mut denorm_count);
        let dry_r = sanitize_sample(right, &mut denorm_count);

        let in_peak = max_f32(abs_f32(dry_l), abs_f32(dry_r));
        if in_peak > self.meters.input_peak {
            self.meters.input_peak = in_peak;
        }

        if self.config.bypass {
            self.meters.denormal_flush_count = denorm_count;
            self.meters.processed_frames = self.meters.processed_frames.saturating_add(1);
            return (dry_l, dry_r);
        }

        let in_gain = self.in_gain_smoother.next();
        let out_gain = self.out_gain_smoother.next();
        let wet = clamp_f32(self.wet_smoother.next(), 0.0, 1.0);
        let dry = 1.0 - wet;
        let width = clamp_f32(self.width_smoother.next(), 0.0, 2.0);

        let (mode_l, mode_r) = match self.config.stereo_mode {
            StereoMode::Stereo => (dry_l * in_gain, dry_r * in_gain),
            StereoMode::MonoSum => {
                let m = 0.5 * (dry_l + dry_r) * in_gain;
                (m, m)
            }
            StereoMode::DualMono => (dry_l * in_gain, dry_l * in_gain),
            StereoMode::PingPong => (dry_r * in_gain, dry_l * in_gain),
        };

        let (pd_l, pd_r) = self.pre_delay.process_stereo(mode_l, mode_r);

        let (diff_l, diff_r) = if self.config.input_diffuser_enabled {
            (
                self.diffuser_l.process(pd_l, &mut denorm_count),
                self.diffuser_r.process(pd_r, &mut denorm_count),
            )
        } else {
            (pd_l, pd_r)
        };

        let (tank_l, tank_r, energy) = self.tank.process_frame(
            diff_l,
            diff_r,
            &self.tap_matrix,
            &mut denorm_count,
            &mut clip_count,
        );

        let mid = 0.5 * (tank_l + tank_r);
        let side = 0.5 * (tank_l - tank_r) * width;
        let wet_l = mid + side;
        let wet_r = mid - side;

        let out_l = clamp_f32(
            (dry_l * dry + wet_l * wet) * out_gain,
            -SAFETY_CLIP_LIMIT,
            SAFETY_CLIP_LIMIT,
        );
        let out_r = clamp_f32(
            (dry_r * dry + wet_r * wet) * out_gain,
            -SAFETY_CLIP_LIMIT,
            SAFETY_CLIP_LIMIT,
        );

        let out_peak = max_f32(abs_f32(out_l), abs_f32(out_r));
        if out_peak > self.meters.output_peak {
            self.meters.output_peak = out_peak;
        }

        self.input_sq_accum += 0.5 * (dry_l * dry_l + dry_r * dry_r);
        self.output_sq_accum += 0.5 * (out_l * out_l + out_r * out_r);
        self.meter_frames_accum = self.meter_frames_accum.saturating_add(1);
        let inv_n = 1.0 / max_f32(self.meter_frames_accum as f32, 1.0);
        self.meters.input_rms = sqrt_approx(self.input_sq_accum * inv_n);
        self.meters.output_rms = sqrt_approx(self.output_sq_accum * inv_n);
        self.meters.tank_energy = energy;
        self.meters.tail_level_db = linear_to_db(sqrt_approx(energy));
        self.meters.clip_count = clip_count;
        self.meters.denormal_flush_count = denorm_count;
        self.meters.processed_frames = self.meters.processed_frames.saturating_add(1);

        (out_l, out_r)
    }

    pub fn process_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), PlateReverbError> {
        if left.len() != right.len() {
            return Err(PlateReverbError::InvalidBufferLength);
        }
        let mut i = 0usize;
        while i < left.len() {
            let (ol, or) = self.process_sample(left[i], right[i]);
            left[i] = ol;
            right[i] = or;
            i += 1;
        }
        Ok(())
    }

    pub fn process_interleaved(&mut self, buffer: &mut [f32]) -> Result<(), PlateReverbError> {
        if buffer.len() % 2 != 0 {
            return Err(PlateReverbError::InvalidBufferLength);
        }
        let mut i = 0usize;
        while i < buffer.len() {
            let (ol, or) = self.process_sample(buffer[i], buffer[i + 1]);
            buffer[i] = ol;
            buffer[i + 1] = or;
            i += 2;
        }
        Ok(())
    }

    pub fn measure_impulse_energy(&mut self, frames: usize) -> f32 {
        let mut energy = 0.0;
        let mut i = 0usize;
        while i < frames {
            let inp = if i == 0 { 1.0 } else { 0.0 };
            let (ol, or) = self.process_sample(inp, inp);
            energy += 0.5 * (ol * ol + or * or);
            i += 1;
        }
        energy
    }
}

pub fn default_plate_48k() -> Result<PlateReverbProcessor, PlateReverbError> {
    PlateReverbProcessor::from_preset(DEFAULT_SAMPLE_RATE, PlatePreset::ClassicStudio)
}
