use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f64::consts::PI;
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum WordClockLtcError {
    UnsupportedSampleRate(u32),
    InvalidWordClockConfig(String),
    InvalidTimecodeField { field: String, value: u8, max: u8 },
    InvalidDropFrameTimecode { minutes: u8, frames: u8 },
    InvalidUserBitNibble { index: usize, value: u8 },
    InvalidBinaryGroupFlags(u8),
    InvalidLtcSyncWord(u16),
    LtcParityMismatch,
    DropFrameFlagMismatch,
    TimecodeOverflow(u64),
    InvalidPllConfig(String),
    NonFiniteMeasurement(String),
    InvalidNominalFrequency(f64),
    InvalidElapsedDuration(f64),
    EmptyJitterSamples,
    InvalidClampLimit(f64),
}

impl fmt::Display for WordClockLtcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedSampleRate(hz) => {
                write!(f, "不支持的字时钟标称采样率：{} 赫兹", hz)
            }
            Self::InvalidWordClockConfig(msg) => {
                write!(f, "字时钟配置无效：{}", msg)
            }
            Self::InvalidTimecodeField { field, value, max } => {
                write!(
                    f,
                    "线性时间码字段「{}」越界：当前值 {}，最大允许值 {}",
                    field, value, max
                )
            }
            Self::InvalidDropFrameTimecode { minutes, frames } => {
                write!(
                    f,
                    "丢帧时间码非法：第 {} 分第 0 秒不允许出现第 {} 帧",
                    minutes, frames
                )
            }
            Self::InvalidUserBitNibble { index, value } => {
                write!(
                    f,
                    "线性时间码用户位分组 {} 越界：当前值 {}，最大允许值 15",
                    index, value
                )
            }
            Self::InvalidBinaryGroupFlags(flags) => {
                write!(
                    f,
                    "线性时间码二进制分组标志越界：当前值 {}，最大允许值 7",
                    flags
                )
            }
            Self::InvalidLtcSyncWord(word) => {
                write!(f, "线性时间码同步字校验失败：检测到十六进制值 {:04X}", word)
            }
            Self::LtcParityMismatch => {
                write!(f, "线性时间码双相标记偶校验失败")
            }
            Self::DropFrameFlagMismatch => {
                write!(f, "线性时间码帧内丢帧标志与目标帧率配置不一致")
            }
            Self::TimecodeOverflow(total) => {
                write!(f, "线性时间码总帧数超出二十四小时上限：{}", total)
            }
            Self::InvalidPllConfig(msg) => {
                write!(f, "锁相环参数配置无效：{}", msg)
            }
            Self::NonFiniteMeasurement(name) => {
                write!(f, "测量值「{}」必须为有限实数", name)
            }
            Self::InvalidNominalFrequency(freq) => {
                write!(f, "标称频率必须为正有限实数：当前值 {}", freq)
            }
            Self::InvalidElapsedDuration(sec) => {
                write!(f, "统计时长必须为正有限实数：当前值 {}", sec)
            }
            Self::EmptyJitterSamples => {
                write!(f, "抖动测量样本序列不能为空")
            }
            Self::InvalidClampLimit(limit) => {
                write!(f, "重采样微调限幅阈值必须为非负有限实数：当前值 {}", limit)
            }
        }
    }
}

impl Error for WordClockLtcError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WordClockNominalRate {
    Hz44100,
    Hz48000,
    Hz88200,
    Hz96000,
    Hz176400,
    Hz192000,
}

impl WordClockNominalRate {
    pub fn from_hz(hz: u32) -> Result<Self, WordClockLtcError> {
        match hz {
            44_100 => Ok(Self::Hz44100),
            48_000 => Ok(Self::Hz48000),
            88_200 => Ok(Self::Hz88200),
            96_000 => Ok(Self::Hz96000),
            176_400 => Ok(Self::Hz176400),
            192_000 => Ok(Self::Hz192000),
            other => Err(WordClockLtcError::UnsupportedSampleRate(other)),
        }
    }

    pub fn hz(&self) -> u32 {
        match self {
            Self::Hz44100 => 44_100,
            Self::Hz48000 => 48_000,
            Self::Hz88200 => 88_200,
            Self::Hz96000 => 96_000,
            Self::Hz176400 => 176_400,
            Self::Hz192000 => 192_000,
        }
    }

    pub fn base_family_hz(&self) -> u32 {
        match self {
            Self::Hz44100 | Self::Hz88200 | Self::Hz176400 => 44_100,
            Self::Hz48000 | Self::Hz96000 | Self::Hz192000 => 48_000,
        }
    }

    pub fn multiplier(&self) -> u8 {
        match self {
            Self::Hz44100 | Self::Hz48000 => 1,
            Self::Hz88200 | Self::Hz96000 => 2,
            Self::Hz176400 | Self::Hz192000 => 4,
        }
    }

    pub fn period_ns(&self) -> f64 {
        1_000_000_000.0 / f64::from(self.hz())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PullRateMode {
    None,
    PullDown01Percent,
    PullUp01Percent,
    PullDown4Percent,
    PullUp4Percent,
    PullDown4And01Percent,
    PullUp4AndDown01Percent,
}

impl PullRateMode {
    pub fn ratio_num_den(&self) -> (u64, u64) {
        match self {
            Self::None => (1, 1),
            Self::PullDown01Percent => (1000, 1001),
            Self::PullUp01Percent => (1001, 1000),
            Self::PullDown4Percent => (24, 25),
            Self::PullUp4Percent => (25, 24),
            Self::PullDown4And01Percent => (24_000, 25_025),
            Self::PullUp4AndDown01Percent => (25_000, 24_024),
        }
    }

    pub fn ratio(&self) -> f64 {
        let (num, den) = self.ratio_num_den();
        (num as f64) / (den as f64)
    }

    pub fn offset_ppm(&self) -> f64 {
        (self.ratio() - 1.0) * 1_000_000.0
    }

    pub fn effective_sample_rate_hz(&self, nominal: WordClockNominalRate) -> f64 {
        f64::from(nominal.hz()) * self.ratio()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct WordClockConfig {
    pub nominal_rate: WordClockNominalRate,
    pub pull_mode: PullRateMode,
    pub termination_ohm: u16,
    pub max_allowed_drift_ppm: f64,
    pub max_allowed_jitter_rms_ps: f64,
    pub max_allowed_jitter_pp_ps: f64,
}

impl WordClockConfig {
    pub fn validate(&self) -> Result<(), WordClockLtcError> {
        if self.termination_ohm != 75 && self.termination_ohm != 50 {
            return Err(WordClockLtcError::InvalidWordClockConfig(
                "终端匹配阻抗仅支持七十五欧姆或五十欧姆".to_string(),
            ));
        }
        if !self.max_allowed_drift_ppm.is_finite() || self.max_allowed_drift_ppm <= 0.0 {
            return Err(WordClockLtcError::InvalidWordClockConfig(
                "最大允许时钟漂移阈值必须为正有限实数".to_string(),
            ));
        }
        if !self.max_allowed_jitter_rms_ps.is_finite() || self.max_allowed_jitter_rms_ps <= 0.0 {
            return Err(WordClockLtcError::InvalidWordClockConfig(
                "最大允许均方根抖动阈值必须为正有限实数".to_string(),
            ));
        }
        if !self.max_allowed_jitter_pp_ps.is_finite()
            || self.max_allowed_jitter_pp_ps < self.max_allowed_jitter_rms_ps
        {
            return Err(WordClockLtcError::InvalidWordClockConfig(
                "最大允许峰峰值抖动阈值必须大于或等于均方根抖动阈值".to_string(),
            ));
        }
        Ok(())
    }

    pub fn effective_sample_rate_hz(&self) -> f64 {
        self.pull_mode.effective_sample_rate_hz(self.nominal_rate)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LtcFrameRate {
    Fps23976,
    Fps24,
    Fps25,
    Fps2997Df,
    Fps2997Ndf,
    Fps30,
}

impl LtcFrameRate {
    pub fn nominal_fps(&self) -> u8 {
        match self {
            Self::Fps23976 | Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps2997Df | Self::Fps2997Ndf | Self::Fps30 => 30,
        }
    }

    pub fn exact_fps(&self) -> f64 {
        match self {
            Self::Fps23976 => 24_000.0 / 1001.0,
            Self::Fps24 => 24.0,
            Self::Fps25 => 25.0,
            Self::Fps2997Df | Self::Fps2997Ndf => 30_000.0 / 1001.0,
            Self::Fps30 => 30.0,
        }
    }

    pub fn is_drop_frame(&self) -> bool {
        matches!(self, Self::Fps2997Df)
    }

    pub fn frame_duration_us(&self) -> f64 {
        1_000_000.0 / self.exact_fps()
    }

    pub fn bit_rate_hz(&self) -> f64 {
        self.exact_fps() * 80.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LtcTimecode {
    pub hours: u8,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
    pub frame_rate: LtcFrameRate,
    pub color_frame: bool,
    pub binary_group_flags: u8,
    pub user_bits: [u8; 8],
}

impl LtcTimecode {
    pub fn validate(&self) -> Result<(), WordClockLtcError> {
        if self.hours > 23 {
            return Err(WordClockLtcError::InvalidTimecodeField {
                field: "小时".to_string(),
                value: self.hours,
                max: 23,
            });
        }
        if self.minutes > 59 {
            return Err(WordClockLtcError::InvalidTimecodeField {
                field: "分钟".to_string(),
                value: self.minutes,
                max: 59,
            });
        }
        if self.seconds > 59 {
            return Err(WordClockLtcError::InvalidTimecodeField {
                field: "秒".to_string(),
                value: self.seconds,
                max: 59,
            });
        }
        let max_frame = self.frame_rate.nominal_fps().saturating_sub(1);
        if self.frames > max_frame {
            return Err(WordClockLtcError::InvalidTimecodeField {
                field: "帧".to_string(),
                value: self.frames,
                max: max_frame,
            });
        }
        if self.frame_rate.is_drop_frame()
            && self.seconds == 0
            && (self.minutes % 10) != 0
            && self.frames < 2
        {
            return Err(WordClockLtcError::InvalidDropFrameTimecode {
                minutes: self.minutes,
                frames: self.frames,
            });
        }
        if self.binary_group_flags > 7 {
            return Err(WordClockLtcError::InvalidBinaryGroupFlags(
                self.binary_group_flags,
            ));
        }
        for (idx, nibble) in self.user_bits.iter().enumerate() {
            if *nibble > 0x0F {
                return Err(WordClockLtcError::InvalidUserBitNibble {
                    index: idx,
                    value: *nibble,
                });
            }
        }
        Ok(())
    }

    pub fn to_total_frames(&self) -> Result<u64, WordClockLtcError> {
        self.validate()?;
        let fps = u64::from(self.frame_rate.nominal_fps());
        let h = u64::from(self.hours);
        let m = u64::from(self.minutes);
        let s = u64::from(self.seconds);
        let f = u64::from(self.frames);
        if self.frame_rate.is_drop_frame() {
            let total_minutes = h * 60 + m;
            let dropped = 2 * (total_minutes - (total_minutes / 10));
            let raw = (h * 3600 + m * 60 + s) * 30 + f;
            Ok(raw - dropped)
        } else {
            Ok((h * 3600 + m * 60 + s) * fps + f)
        }
    }

    pub fn from_total_frames(
        total_frames: u64,
        frame_rate: LtcFrameRate,
    ) -> Result<Self, WordClockLtcError> {
        let day_frames = if frame_rate.is_drop_frame() {
            24 * 60 * 60 * 30 - 2 * (24 * 60 - 24 * 6)
        } else {
            24 * 3600 * u64::from(frame_rate.nominal_fps())
        };
        if total_frames >= day_frames {
            return Err(WordClockLtcError::TimecodeOverflow(total_frames));
        }
        let (hours, minutes, seconds, frames) = if frame_rate.is_drop_frame() {
            let frames_per_10min: u64 = 17_982;
            let frames_per_min: u64 = 1_798;
            let ten_min_blocks = total_frames / frames_per_10min;
            let rem = total_frames % frames_per_10min;
            let extra_min = if rem < 2 {
                0
            } else {
                (rem - 2) / frames_per_min
            };
            let dropped = 2 * (9 * ten_min_blocks + extra_min);
            let adjusted = total_frames + dropped;
            let f = (adjusted % 30) as u8;
            let total_sec = adjusted / 30;
            let s = (total_sec % 60) as u8;
            let total_min = total_sec / 60;
            let m = (total_min % 60) as u8;
            let h = (total_min / 60) as u8;
            (h, m, s, f)
        } else {
            let fps = u64::from(frame_rate.nominal_fps());
            let f = (total_frames % fps) as u8;
            let total_sec = total_frames / fps;
            let s = (total_sec % 60) as u8;
            let total_min = total_sec / 60;
            let m = (total_min % 60) as u8;
            let h = (total_min / 60) as u8;
            (h, m, s, f)
        };
        let tc = Self {
            hours,
            minutes,
            seconds,
            frames,
            frame_rate,
            color_frame: false,
            binary_group_flags: 0,
            user_bits: [0; 8],
        };
        tc.validate()?;
        Ok(tc)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LtcSyncDirection {
    Forward,
    Reverse,
    Invalid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LtcFrame80 {
    pub bytes: [u8; 10],
}

const LTC_SYNC_WORD_FORWARD: u16 = 0xBFFC;
const LTC_SYNC_WORD_REVERSE: u16 = 0x3FFD;

impl LtcFrame80 {
    pub fn get_bit(&self, index: usize) -> bool {
        if index >= 80 {
            return false;
        }
        let byte_idx = index / 8;
        let bit_idx = index % 8;
        ((self.bytes[byte_idx] >> bit_idx) & 1) == 1
    }

    pub fn set_bit(&mut self, index: usize, value: bool) {
        if index >= 80 {
            return;
        }
        let byte_idx = index / 8;
        let bit_idx = index % 8;
        if value {
            self.bytes[byte_idx] |= 1u8 << bit_idx;
        } else {
            self.bytes[byte_idx] &= !(1u8 << bit_idx);
        }
    }

    fn set_bits_u8(&mut self, start: usize, width: usize, value: u8) {
        for offset in 0..width {
            let bit = ((value >> offset) & 1) == 1;
            self.set_bit(start + offset, bit);
        }
    }

    fn get_bits_u8(&self, start: usize, width: usize) -> u8 {
        let mut out = 0u8;
        for offset in 0..width {
            if self.get_bit(start + offset) {
                out |= 1u8 << offset;
            }
        }
        out
    }

    pub fn sync_word(&self) -> u16 {
        u16::from_le_bytes([self.bytes[8], self.bytes[9]])
    }

    pub fn ones_count(&self) -> u32 {
        let mut total = 0u32;
        for b in self.bytes {
            total += b.count_ones();
        }
        total
    }

    pub fn has_even_parity(&self) -> bool {
        (self.ones_count() % 2) == 0
    }
}

pub fn detect_ltc_sync_word(frame: &LtcFrame80) -> LtcSyncDirection {
    match frame.sync_word() {
        LTC_SYNC_WORD_FORWARD => LtcSyncDirection::Forward,
        LTC_SYNC_WORD_REVERSE => LtcSyncDirection::Reverse,
        _ => LtcSyncDirection::Invalid,
    }
}

pub fn encode_ltc_frame80(tc: &LtcTimecode) -> Result<LtcFrame80, WordClockLtcError> {
    tc.validate()?;
    let mut frame = LtcFrame80 { bytes: [0u8; 10] };

    frame.set_bits_u8(0, 4, tc.frames % 10);
    frame.set_bits_u8(4, 4, tc.user_bits[0]);

    frame.set_bits_u8(8, 2, tc.frames / 10);
    frame.set_bit(10, tc.frame_rate.is_drop_frame());
    frame.set_bit(11, tc.color_frame);
    frame.set_bits_u8(12, 4, tc.user_bits[1]);

    frame.set_bits_u8(16, 4, tc.seconds % 10);
    frame.set_bits_u8(20, 4, tc.user_bits[2]);

    frame.set_bits_u8(24, 3, tc.seconds / 10);
    frame.set_bits_u8(28, 4, tc.user_bits[3]);

    frame.set_bits_u8(32, 4, tc.minutes % 10);
    frame.set_bits_u8(36, 4, tc.user_bits[4]);

    frame.set_bits_u8(40, 3, tc.minutes / 10);
    frame.set_bits_u8(44, 4, tc.user_bits[5]);

    frame.set_bits_u8(48, 4, tc.hours % 10);
    frame.set_bits_u8(52, 4, tc.user_bits[6]);

    frame.set_bits_u8(56, 2, tc.hours / 10);
    frame.set_bits_u8(60, 4, tc.user_bits[7]);

    let bgf0 = (tc.binary_group_flags & 0b001) != 0;
    let bgf1 = (tc.binary_group_flags & 0b010) != 0;
    let bgf2 = (tc.binary_group_flags & 0b100) != 0;

    let parity_bit_index = if matches!(tc.frame_rate, LtcFrameRate::Fps25) {
        frame.set_bit(27, bgf0);
        frame.set_bit(43, bgf2);
        frame.set_bit(58, bgf1);
        59
    } else {
        frame.set_bit(43, bgf0);
        frame.set_bit(58, bgf1);
        frame.set_bit(59, bgf2);
        27
    };

    let sync_bytes = LTC_SYNC_WORD_FORWARD.to_le_bytes();
    frame.bytes[8] = sync_bytes[0];
    frame.bytes[9] = sync_bytes[1];

    frame.set_bit(parity_bit_index, false);
    if !frame.has_even_parity() {
        frame.set_bit(parity_bit_index, true);
    }

    Ok(frame)
}

pub fn decode_ltc_frame80(
    frame: &LtcFrame80,
    frame_rate: LtcFrameRate,
) -> Result<LtcTimecode, WordClockLtcError> {
    if detect_ltc_sync_word(frame) != LtcSyncDirection::Forward {
        return Err(WordClockLtcError::InvalidLtcSyncWord(frame.sync_word()));
    }
    if !frame.has_even_parity() {
        return Err(WordClockLtcError::LtcParityMismatch);
    }
    let drop_flag = frame.get_bit(10);
    if drop_flag != frame_rate.is_drop_frame() {
        return Err(WordClockLtcError::DropFrameFlagMismatch);
    }

    let frames_units = frame.get_bits_u8(0, 4);
    let frames_tens = frame.get_bits_u8(8, 2);
    if frames_units > 9 {
        return Err(WordClockLtcError::InvalidTimecodeField {
            field: "帧个位".to_string(),
            value: frames_units,
            max: 9,
        });
    }
    let seconds_units = frame.get_bits_u8(16, 4);
    let seconds_tens = frame.get_bits_u8(24, 3);
    if seconds_units > 9 {
        return Err(WordClockLtcError::InvalidTimecodeField {
            field: "秒个位".to_string(),
            value: seconds_units,
            max: 9,
        });
    }
    let minutes_units = frame.get_bits_u8(32, 4);
    let minutes_tens = frame.get_bits_u8(40, 3);
    if minutes_units > 9 {
        return Err(WordClockLtcError::InvalidTimecodeField {
            field: "分个位".to_string(),
            value: minutes_units,
            max: 9,
        });
    }
    let hours_units = frame.get_bits_u8(48, 4);
    let hours_tens = frame.get_bits_u8(56, 2);
    if hours_units > 9 {
        return Err(WordClockLtcError::InvalidTimecodeField {
            field: "时个位".to_string(),
            value: hours_units,
            max: 9,
        });
    }

    let (bgf0, bgf1, bgf2) = if matches!(frame_rate, LtcFrameRate::Fps25) {
        (frame.get_bit(27), frame.get_bit(58), frame.get_bit(43))
    } else {
        (frame.get_bit(43), frame.get_bit(58), frame.get_bit(59))
    };
    let binary_group_flags = u8::from(bgf0) | (u8::from(bgf1) << 1) | (u8::from(bgf2) << 2);

    let user_bits = [
        frame.get_bits_u8(4, 4),
        frame.get_bits_u8(12, 4),
        frame.get_bits_u8(20, 4),
        frame.get_bits_u8(28, 4),
        frame.get_bits_u8(36, 4),
        frame.get_bits_u8(44, 4),
        frame.get_bits_u8(52, 4),
        frame.get_bits_u8(60, 4),
    ];

    let tc = LtcTimecode {
        hours: hours_tens * 10 + hours_units,
        minutes: minutes_tens * 10 + minutes_units,
        seconds: seconds_tens * 10 + seconds_units,
        frames: frames_tens * 10 + frames_units,
        frame_rate,
        color_frame: frame.get_bit(11),
        binary_group_flags,
        user_bits,
    };
    tc.validate()?;
    Ok(tc)
}

#[derive(Debug, Clone, PartialEq)]
pub struct PllLoopConfig {
    pub natural_freq_hz: f64,
    pub damping_ratio: f64,
    pub update_rate_hz: f64,
    pub lock_phase_threshold_us: f64,
    pub unlock_phase_threshold_us: f64,
    pub lock_freq_threshold_ppm: f64,
    pub unlock_freq_threshold_ppm: f64,
    pub lock_confirm_ticks: u32,
    pub unlock_confirm_ticks: u32,
    pub max_ratio_adjust_ppm: f64,
    pub holdover_timeout_ticks: u32,
}

impl PllLoopConfig {
    pub fn validate(&self) -> Result<(), WordClockLtcError> {
        if !self.natural_freq_hz.is_finite() || self.natural_freq_hz <= 0.0 {
            return Err(WordClockLtcError::InvalidPllConfig(
                "自然频率必须为正有限实数".to_string(),
            ));
        }
        if !self.damping_ratio.is_finite() || self.damping_ratio <= 0.0 {
            return Err(WordClockLtcError::InvalidPllConfig(
                "阻尼比必须为正有限实数".to_string(),
            ));
        }
        if !self.update_rate_hz.is_finite()
            || self.update_rate_hz <= 0.0
            || self.natural_freq_hz >= self.update_rate_hz * 0.25
        {
            return Err(WordClockLtcError::InvalidPllConfig(
                "环路更新频率必须大于自然频率的四倍".to_string(),
            ));
        }
        if !self.lock_phase_threshold_us.is_finite() || self.lock_phase_threshold_us <= 0.0 {
            return Err(WordClockLtcError::InvalidPllConfig(
                "锁定相位阈值必须为正有限实数".to_string(),
            ));
        }
        if !self.unlock_phase_threshold_us.is_finite()
            || self.unlock_phase_threshold_us < self.lock_phase_threshold_us
        {
            return Err(WordClockLtcError::InvalidPllConfig(
                "失锁相位阈值必须大于或等于锁定相位阈值".to_string(),
            ));
        }
        if !self.lock_freq_threshold_ppm.is_finite() || self.lock_freq_threshold_ppm <= 0.0 {
            return Err(WordClockLtcError::InvalidPllConfig(
                "锁定频偏阈值必须为正有限实数".to_string(),
            ));
        }
        if !self.unlock_freq_threshold_ppm.is_finite()
            || self.unlock_freq_threshold_ppm < self.lock_freq_threshold_ppm
        {
            return Err(WordClockLtcError::InvalidPllConfig(
                "失锁频偏阈值必须大于或等于锁定频偏阈值".to_string(),
            ));
        }
        if self.lock_confirm_ticks == 0 || self.unlock_confirm_ticks == 0 {
            return Err(WordClockLtcError::InvalidPllConfig(
                "锁定与失锁确认周期数必须大于零".to_string(),
            ));
        }
        if !self.max_ratio_adjust_ppm.is_finite() || self.max_ratio_adjust_ppm <= 0.0 {
            return Err(WordClockLtcError::InvalidPllConfig(
                "重采样微调限幅必须为正有限实数".to_string(),
            ));
        }
        if self.holdover_timeout_ticks == 0 {
            return Err(WordClockLtcError::InvalidPllConfig(
                "保持模式超时周期数必须大于零".to_string(),
            ));
        }
        Ok(())
    }

    pub fn compute_second_order_gains(&self) -> Result<PllLoopGains, WordClockLtcError> {
        self.validate()?;
        let dt = 1.0 / self.update_rate_hz;
        let omega_n = 2.0 * PI * self.natural_freq_hz;
        let kp = 2.0 * self.damping_ratio * omega_n;
        let ki = omega_n * omega_n;
        let noise_bandwidth_hz =
            (omega_n * 0.5) * (self.damping_ratio + 1.0 / (4.0 * self.damping_ratio));
        Ok(PllLoopGains {
            dt_sec: dt,
            omega_n_rad_s: omega_n,
            proportional_gain: kp,
            integral_gain: ki,
            noise_bandwidth_hz,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PllLoopGains {
    pub dt_sec: f64,
    pub omega_n_rad_s: f64,
    pub proportional_gain: f64,
    pub integral_gain: f64,
    pub noise_bandwidth_hz: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PllLockState {
    Unlocked,
    Acquiring,
    Locked,
    Holdover,
    Fault,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PllPhaseSample {
    pub measured_time_us: f64,
    pub reference_time_us: f64,
    pub signal_present: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PllStepOutput {
    pub phase_error_us: f64,
    pub freq_offset_ppm: f64,
    pub clamped_resample_ratio: f64,
    pub ratio_was_clamped: bool,
    pub state: PllLockState,
}

#[derive(Debug, Clone)]
pub struct SecondOrderPll {
    config: PllLoopConfig,
    gains: PllLoopGains,
    state: PllLockState,
    integrator_ppm: f64,
    last_freq_offset_ppm: f64,
    in_lock_streak: u32,
    out_lock_streak: u32,
    holdover_ticks: u32,
    tick_index: u64,
    state_transitions: BTreeMap<u64, PllLockState>,
}

impl SecondOrderPll {
    pub fn new(config: PllLoopConfig) -> Result<Self, WordClockLtcError> {
        let gains = config.compute_second_order_gains()?;
        let mut state_transitions = BTreeMap::new();
        state_transitions.insert(0, PllLockState::Unlocked);
        Ok(Self {
            config,
            gains,
            state: PllLockState::Unlocked,
            integrator_ppm: 0.0,
            last_freq_offset_ppm: 0.0,
            in_lock_streak: 0,
            out_lock_streak: 0,
            holdover_ticks: 0,
            tick_index: 0,
            state_transitions,
        })
    }

    pub fn estimate_phase_error_us(sample: PllPhaseSample) -> Result<f64, WordClockLtcError> {
        if !sample.measured_time_us.is_finite() {
            return Err(WordClockLtcError::NonFiniteMeasurement(
                "实测时间戳".to_string(),
            ));
        }
        if !sample.reference_time_us.is_finite() {
            return Err(WordClockLtcError::NonFiniteMeasurement(
                "参考时间戳".to_string(),
            ));
        }
        Ok(sample.reference_time_us - sample.measured_time_us)
    }

    pub fn step(&mut self, sample: PllPhaseSample) -> Result<PllStepOutput, WordClockLtcError> {
        self.tick_index += 1;
        let prev_state = self.state;

        if !sample.signal_present {
            self.in_lock_streak = 0;
            self.holdover_ticks = self.holdover_ticks.saturating_add(1);
            if self.state == PllLockState::Locked || self.state == PllLockState::Holdover {
                if self.holdover_ticks > self.config.holdover_timeout_ticks {
                    self.state = PllLockState::Fault;
                } else {
                    self.state = PllLockState::Holdover;
                }
            } else {
                self.state = PllLockState::Unlocked;
            }
            if self.state != prev_state {
                self.state_transitions.insert(self.tick_index, self.state);
            }
            let clamp_res = clamp_resample_ratio_from_ppm(
                self.last_freq_offset_ppm,
                self.config.max_ratio_adjust_ppm,
            )?;
            return Ok(PllStepOutput {
                phase_error_us: 0.0,
                freq_offset_ppm: clamp_res.applied_ppm,
                clamped_resample_ratio: clamp_res.clamped_ratio,
                ratio_was_clamped: clamp_res.was_clamped,
                state: self.state,
            });
        }

        self.holdover_ticks = 0;
        let phase_error_us = Self::estimate_phase_error_us(sample)?;
        let phase_error_sec = phase_error_us * 1e-6;

        let p_term_ppm = self.gains.proportional_gain * phase_error_sec * 1_000_000.0;
        let i_delta_ppm =
            self.gains.integral_gain * phase_error_sec * self.gains.dt_sec * 1_000_000.0;
        let max_int = self.config.max_ratio_adjust_ppm;
        self.integrator_ppm = (self.integrator_ppm + i_delta_ppm).clamp(-max_int, max_int);

        let raw_freq_ppm = p_term_ppm + self.integrator_ppm;
        let clamp_res =
            clamp_resample_ratio_from_ppm(raw_freq_ppm, self.config.max_ratio_adjust_ppm)?;
        self.last_freq_offset_ppm = clamp_res.applied_ppm;

        let abs_phase = phase_error_us.abs();
        let abs_freq = clamp_res.applied_ppm.abs();

        match self.state {
            PllLockState::Unlocked | PllLockState::Fault => {
                self.out_lock_streak = 0;
                if abs_phase <= self.config.lock_phase_threshold_us
                    && abs_freq <= self.config.lock_freq_threshold_ppm
                {
                    self.in_lock_streak = self.in_lock_streak.saturating_add(1);
                    if self.in_lock_streak >= self.config.lock_confirm_ticks {
                        self.state = PllLockState::Locked;
                    } else {
                        self.state = PllLockState::Acquiring;
                    }
                } else {
                    self.in_lock_streak = 0;
                    self.state = PllLockState::Acquiring;
                }
            }
            PllLockState::Acquiring | PllLockState::Holdover => {
                self.out_lock_streak = 0;
                if abs_phase <= self.config.lock_phase_threshold_us
                    && abs_freq <= self.config.lock_freq_threshold_ppm
                {
                    self.in_lock_streak = self.in_lock_streak.saturating_add(1);
                    if self.in_lock_streak >= self.config.lock_confirm_ticks {
                        self.state = PllLockState::Locked;
                    } else {
                        self.state = PllLockState::Acquiring;
                    }
                } else {
                    self.in_lock_streak = 0;
                    self.state = PllLockState::Acquiring;
                }
            }
            PllLockState::Locked => {
                if abs_phase > self.config.unlock_phase_threshold_us
                    || abs_freq > self.config.unlock_freq_threshold_ppm
                {
                    self.out_lock_streak = self.out_lock_streak.saturating_add(1);
                    if self.out_lock_streak >= self.config.unlock_confirm_ticks {
                        self.state = PllLockState::Unlocked;
                        self.in_lock_streak = 0;
                        self.out_lock_streak = 0;
                    }
                } else {
                    self.out_lock_streak = 0;
                }
            }
        }

        if self.state != prev_state {
            self.state_transitions.insert(self.tick_index, self.state);
        }

        Ok(PllStepOutput {
            phase_error_us,
            freq_offset_ppm: clamp_res.applied_ppm,
            clamped_resample_ratio: clamp_res.clamped_ratio,
            ratio_was_clamped: clamp_res.was_clamped,
            state: self.state,
        })
    }

    pub fn state(&self) -> PllLockState {
        self.state
    }

    pub fn state_transitions(&self) -> &BTreeMap<u64, PllLockState> {
        &self.state_transitions
    }

    pub fn reset(&mut self) {
        self.state = PllLockState::Unlocked;
        self.integrator_ppm = 0.0;
        self.last_freq_offset_ppm = 0.0;
        self.in_lock_streak = 0;
        self.out_lock_streak = 0;
        self.holdover_ticks = 0;
        self.tick_index = 0;
        self.state_transitions.clear();
        self.state_transitions.insert(0, PllLockState::Unlocked);
    }
}

pub fn compute_clock_drift_ppm(
    nominal_hz: f64,
    measured_hz: f64,
) -> Result<f64, WordClockLtcError> {
    if !nominal_hz.is_finite() || nominal_hz <= 0.0 {
        return Err(WordClockLtcError::InvalidNominalFrequency(nominal_hz));
    }
    if !measured_hz.is_finite() || measured_hz <= 0.0 {
        return Err(WordClockLtcError::NonFiniteMeasurement(
            "实测频率".to_string(),
        ));
    }
    Ok(((measured_hz - nominal_hz) / nominal_hz) * 1_000_000.0)
}

pub fn compute_clock_drift_from_samples_ppm(
    nominal_hz: f64,
    elapsed_samples: u64,
    elapsed_seconds: f64,
) -> Result<f64, WordClockLtcError> {
    if !elapsed_seconds.is_finite() || elapsed_seconds <= 0.0 {
        return Err(WordClockLtcError::InvalidElapsedDuration(elapsed_seconds));
    }
    let measured_hz = (elapsed_samples as f64) / elapsed_seconds;
    compute_clock_drift_ppm(nominal_hz, measured_hz)
}

#[derive(Debug, Clone, PartialEq)]
pub struct JitterMetrics {
    pub sample_count: usize,
    pub mean_offset_ps: f64,
    pub rms_ps: f64,
    pub rms_ns: f64,
    pub peak_to_peak_ps: f64,
    pub peak_to_peak_ns: f64,
    pub max_abs_ps: f64,
}

pub fn evaluate_jitter_metrics(
    period_errors_ps: &[f64],
) -> Result<JitterMetrics, WordClockLtcError> {
    if period_errors_ps.is_empty() {
        return Err(WordClockLtcError::EmptyJitterSamples);
    }
    let mut sum = 0.0;
    let mut min_val = f64::INFINITY;
    let mut max_val = f64::NEG_INFINITY;
    let mut max_abs = 0.0f64;

    for &sample in period_errors_ps {
        if !sample.is_finite() {
            return Err(WordClockLtcError::NonFiniteMeasurement(
                "周期抖动误差".to_string(),
            ));
        }
        sum += sample;
        if sample < min_val {
            min_val = sample;
        }
        if sample > max_val {
            max_val = sample;
        }
        let abs_v = sample.abs();
        if abs_v > max_abs {
            max_abs = abs_v;
        }
    }

    let n = period_errors_ps.len() as f64;
    let mean = sum / n;
    let mut sq_sum = 0.0;
    for &sample in period_errors_ps {
        let diff = sample - mean;
        sq_sum += diff * diff;
    }
    let rms_ps = (sq_sum / n).sqrt();
    let peak_to_peak_ps = max_val - min_val;

    Ok(JitterMetrics {
        sample_count: period_errors_ps.len(),
        mean_offset_ps: mean,
        rms_ps,
        rms_ns: rms_ps * 0.001,
        peak_to_peak_ps,
        peak_to_peak_ns: peak_to_peak_ps * 0.001,
        max_abs_ps: max_abs,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResampleRatioClampResult {
    pub raw_ratio: f64,
    pub clamped_ratio: f64,
    pub applied_ppm: f64,
    pub was_clamped: bool,
}

pub fn clamp_resample_ratio_from_ppm(
    drift_ppm: f64,
    max_adjust_ppm: f64,
) -> Result<ResampleRatioClampResult, WordClockLtcError> {
    if !drift_ppm.is_finite() {
        return Err(WordClockLtcError::NonFiniteMeasurement(
            "时钟漂移百万分率".to_string(),
        ));
    }
    if !max_adjust_ppm.is_finite() || max_adjust_ppm < 0.0 {
        return Err(WordClockLtcError::InvalidClampLimit(max_adjust_ppm));
    }
    let raw_ratio = 1.0 + drift_ppm * 1e-6;
    let clamped_ppm = drift_ppm.clamp(-max_adjust_ppm, max_adjust_ppm);
    let clamped_ratio = 1.0 + clamped_ppm * 1e-6;
    let was_clamped = (clamped_ppm - drift_ppm).abs() > f64::EPSILON;
    Ok(ResampleRatioClampResult {
        raw_ratio,
        clamped_ratio,
        applied_ppm: clamped_ppm,
        was_clamped,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ValidationSeverity {
    Pass,
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ValidationFinding {
    pub code: String,
    pub severity: ValidationSeverity,
    pub message: String,
    pub measured_value: f64,
    pub limit_value: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WordClockLtcValidationReport {
    pub nominal_rate_hz: u32,
    pub effective_rate_hz: f64,
    pub drift_ppm: f64,
    pub jitter: JitterMetrics,
    pub pll_state: PllLockState,
    pub resample_ratio: ResampleRatioClampResult,
    pub findings: Vec<ValidationFinding>,
    pub severity_counts: BTreeMap<ValidationSeverity, usize>,
    pub checked_items: BTreeSet<String>,
    pub passed: bool,
}

pub fn run_deterministic_validation(
    clock_cfg: &WordClockConfig,
    measured_rate_hz: f64,
    jitter_samples_ps: &[f64],
    pll_state: PllLockState,
    max_resample_adjust_ppm: f64,
) -> Result<WordClockLtcValidationReport, WordClockLtcError> {
    clock_cfg.validate()?;
    let effective_rate_hz = clock_cfg.effective_sample_rate_hz();
    let drift_ppm = compute_clock_drift_ppm(effective_rate_hz, measured_rate_hz)?;
    let jitter = evaluate_jitter_metrics(jitter_samples_ps)?;
    let resample_ratio = clamp_resample_ratio_from_ppm(drift_ppm, max_resample_adjust_ppm)?;

    let mut findings = Vec::new();
    let mut checked_items = BTreeSet::new();

    checked_items.insert("drift_ppm".to_string());
    let abs_drift = drift_ppm.abs();
    if abs_drift > clock_cfg.max_allowed_drift_ppm {
        findings.push(ValidationFinding {
            code: "WCLK_DRIFT_EXCEEDED".to_string(),
            severity: ValidationSeverity::Error,
            message: "字时钟频率漂移超出允许上限".to_string(),
            measured_value: abs_drift,
            limit_value: clock_cfg.max_allowed_drift_ppm,
        });
    } else if abs_drift > clock_cfg.max_allowed_drift_ppm * 0.8 {
        findings.push(ValidationFinding {
            code: "WCLK_DRIFT_HIGH".to_string(),
            severity: ValidationSeverity::Warning,
            message: "字时钟频率漂移接近允许上限".to_string(),
            measured_value: abs_drift,
            limit_value: clock_cfg.max_allowed_drift_ppm,
        });
    } else {
        findings.push(ValidationFinding {
            code: "WCLK_DRIFT_OK".to_string(),
            severity: ValidationSeverity::Pass,
            message: "字时钟频率漂移处于正常范围".to_string(),
            measured_value: abs_drift,
            limit_value: clock_cfg.max_allowed_drift_ppm,
        });
    }

    checked_items.insert("jitter_rms".to_string());
    if jitter.rms_ps > clock_cfg.max_allowed_jitter_rms_ps {
        findings.push(ValidationFinding {
            code: "WCLK_JITTER_RMS_EXCEEDED".to_string(),
            severity: ValidationSeverity::Error,
            message: "字时钟均方根抖动超出允许上限".to_string(),
            measured_value: jitter.rms_ps,
            limit_value: clock_cfg.max_allowed_jitter_rms_ps,
        });
    } else {
        findings.push(ValidationFinding {
            code: "WCLK_JITTER_RMS_OK".to_string(),
            severity: ValidationSeverity::Pass,
            message: "字时钟均方根抖动满足规范".to_string(),
            measured_value: jitter.rms_ps,
            limit_value: clock_cfg.max_allowed_jitter_rms_ps,
        });
    }

    checked_items.insert("jitter_pp".to_string());
    if jitter.peak_to_peak_ps > clock_cfg.max_allowed_jitter_pp_ps {
        findings.push(ValidationFinding {
            code: "WCLK_JITTER_PP_EXCEEDED".to_string(),
            severity: ValidationSeverity::Error,
            message: "字时钟峰峰值抖动超出允许上限".to_string(),
            measured_value: jitter.peak_to_peak_ps,
            limit_value: clock_cfg.max_allowed_jitter_pp_ps,
        });
    } else {
        findings.push(ValidationFinding {
            code: "WCLK_JITTER_PP_OK".to_string(),
            severity: ValidationSeverity::Pass,
            message: "字时钟峰峰值抖动满足规范".to_string(),
            measured_value: jitter.peak_to_peak_ps,
            limit_value: clock_cfg.max_allowed_jitter_pp_ps,
        });
    }

    checked_items.insert("pll_lock".to_string());
    match pll_state {
        PllLockState::Locked => findings.push(ValidationFinding {
            code: "PLL_LOCKED".to_string(),
            severity: ValidationSeverity::Pass,
            message: "锁相环处于稳定锁定状态".to_string(),
            measured_value: 1.0,
            limit_value: 1.0,
        }),
        PllLockState::Acquiring | PllLockState::Holdover => findings.push(ValidationFinding {
            code: "PLL_TRANSIENT".to_string(),
            severity: ValidationSeverity::Warning,
            message: "锁相环处于捕获或保持过渡状态".to_string(),
            measured_value: 0.5,
            limit_value: 1.0,
        }),
        PllLockState::Unlocked | PllLockState::Fault => findings.push(ValidationFinding {
            code: "PLL_UNLOCKED".to_string(),
            severity: ValidationSeverity::Error,
            message: "锁相环处于失锁或故障状态".to_string(),
            measured_value: 0.0,
            limit_value: 1.0,
        }),
    }

    checked_items.insert("resample_clamp".to_string());
    if resample_ratio.was_clamped {
        findings.push(ValidationFinding {
            code: "RESAMPLE_RATIO_CLAMPED".to_string(),
            severity: ValidationSeverity::Warning,
            message: "重采样微调比率已触发限幅保护".to_string(),
            measured_value: drift_ppm.abs(),
            limit_value: max_resample_adjust_ppm,
        });
    } else {
        findings.push(ValidationFinding {
            code: "RESAMPLE_RATIO_OK".to_string(),
            severity: ValidationSeverity::Pass,
            message: "重采样微调比率处于限幅范围内".to_string(),
            measured_value: drift_ppm.abs(),
            limit_value: max_resample_adjust_ppm,
        });
    }

    let mut severity_counts = BTreeMap::new();
    for finding in &findings {
        let entry = severity_counts.entry(finding.severity).or_insert(0usize);
        *entry += 1;
    }

    let error_count = match severity_counts.get(&ValidationSeverity::Error) {
        Some(c) => *c,
        None => 0,
    };

    Ok(WordClockLtcValidationReport {
        nominal_rate_hz: clock_cfg.nominal_rate.hz(),
        effective_rate_hz,
        drift_ppm,
        jitter,
        pll_state,
        resample_ratio,
        findings,
        severity_counts,
        checked_items,
        passed: error_count == 0,
    })
}

#[cfg(test)]
mod tests;
