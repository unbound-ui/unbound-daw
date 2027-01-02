use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const LTC_FRAME_BYTES: usize = 10;
const LTC_FRAME_BITS: usize = 80;
const LTC_HALF_BITS: usize = 160;
const LTC_SYNC_WORD_FWD: u16 = 0xBFFC;
const LTC_SYNC_WORD_REV: u16 = 0x3FFD;
const MAX_HOURS: u8 = 24;
const MAX_MINUTES: u8 = 60;
const MAX_SECONDS: u8 = 60;
const DEFAULT_MAX_PPM_TRIM: f64 = 500.0;
const ITU_BT1359_AUDIO_LEAD_LIMIT_MS: f64 = -15.0;
const ITU_BT1359_AUDIO_LAG_LIMIT_MS: f64 = 45.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LtcError {
    InvalidTimecode(String),
    InvalidDropFramePosition(String),
    InvalidSyncWord(u16),
    InvalidUserBitNibble(usize, u8),
    InvalidSampleRate(u32),
    InvalidAmplitude(String),
    InvalidConfig(String),
    InvalidFormatString(String),
    DecodeBufferTooShort(usize),
    NoFrameDecoded,
}

impl fmt::Display for LtcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTimecode(msg) => write!(f, "时间码数值非法：{msg}"),
            Self::InvalidDropFramePosition(msg) => write!(f, "掉帧时间码位置非法：{msg}"),
            Self::InvalidSyncWord(word) => write!(f, "同步字校验失败：0x{word:04X}"),
            Self::InvalidUserBitNibble(idx, val) => {
                write!(f, "用户位组 {idx} 超出半字节范围：{val}")
            }
            Self::InvalidSampleRate(sr) => write!(f, "采样率非法：{sr}"),
            Self::InvalidAmplitude(msg) => write!(f, "编码幅度非法：{msg}"),
            Self::InvalidConfig(msg) => write!(f, "配置参数非法：{msg}"),
            Self::InvalidFormatString(msg) => write!(f, "时间码文本格式非法：{msg}"),
            Self::DecodeBufferTooShort(len) => write!(f, "解码采样缓冲区过短：{len}"),
            Self::NoFrameDecoded => write!(f, "未能从采样序列中解码出有效帧"),
        }
    }
}

impl std::error::Error for LtcError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SmpteFrameRate {
    Fps23976,
    Fps24,
    Fps25,
    Fps2997Df,
    Fps30,
}

impl SmpteFrameRate {
    pub fn all() -> [Self; 5] {
        [
            Self::Fps23976,
            Self::Fps24,
            Self::Fps25,
            Self::Fps2997Df,
            Self::Fps30,
        ]
    }

    pub fn nominal_fps(self) -> u8 {
        match self {
            Self::Fps23976 | Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps2997Df | Self::Fps30 => 30,
        }
    }

    pub fn rate_num(self) -> u64 {
        match self {
            Self::Fps23976 => 24_000,
            Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps2997Df => 30_000,
            Self::Fps30 => 30,
        }
    }

    pub fn rate_den(self) -> u64 {
        match self {
            Self::Fps23976 | Self::Fps2997Df => 1_001,
            Self::Fps24 | Self::Fps25 | Self::Fps30 => 1,
        }
    }

    pub fn exact_fps(self) -> f64 {
        self.rate_num() as f64 / self.rate_den() as f64
    }

    pub fn is_drop_frame(self) -> bool {
        matches!(self, Self::Fps2997Df)
    }

    pub fn bit_rate_bps(self) -> f64 {
        self.exact_fps() * LTC_FRAME_BITS as f64
    }

    pub fn frame_duration_us(self) -> f64 {
        1_000_000.0 * self.rate_den() as f64 / self.rate_num() as f64
    }

    pub fn frames_per_hour(self) -> u64 {
        if self.is_drop_frame() {
            107_892
        } else {
            self.nominal_fps() as u64 * 3_600
        }
    }

    pub fn frames_per_ten_minutes(self) -> u64 {
        if self.is_drop_frame() {
            17_982
        } else {
            self.nominal_fps() as u64 * 600
        }
    }

    pub fn frames_per_minute(self) -> u64 {
        if self.is_drop_frame() {
            1_798
        } else {
            self.nominal_fps() as u64 * 60
        }
    }

    pub fn frames_per_day(self) -> u64 {
        self.frames_per_hour() * 24
    }

    pub fn samples_per_frame_f64(self, sample_rate_hz: u32) -> Result<f64, LtcError> {
        if sample_rate_hz < 8_000 || sample_rate_hz > 384_000 {
            return Err(LtcError::InvalidSampleRate(sample_rate_hz));
        }
        Ok(sample_rate_hz as f64 * self.rate_den() as f64 / self.rate_num() as f64)
    }

    pub fn biphase_half_bit_samples(self, sample_rate_hz: u32) -> Result<f64, LtcError> {
        Ok(self.samples_per_frame_f64(sample_rate_hz)? / LTC_HALF_BITS as f64)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Fps23976 => "23.976fps",
            Self::Fps24 => "24fps",
            Self::Fps25 => "25fps",
            Self::Fps2997Df => "29.97fps-DF",
            Self::Fps30 => "30fps",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmpteTimecode {
    pub rate: SmpteFrameRate,
    pub hours: u8,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
    pub drop_frame: bool,
    pub color_frame: bool,
}

impl SmpteTimecode {
    pub fn new(
        rate: SmpteFrameRate,
        hours: u8,
        minutes: u8,
        seconds: u8,
        frames: u8,
    ) -> Result<Self, LtcError> {
        let tc = Self {
            rate,
            hours,
            minutes,
            seconds,
            frames,
            drop_frame: rate.is_drop_frame(),
            color_frame: false,
        };
        tc.validate()?;
        Ok(tc)
    }

    pub fn validate(&self) -> Result<(), LtcError> {
        if self.hours >= MAX_HOURS {
            return Err(LtcError::InvalidTimecode(format!(
                "小时 {} 超出 0..23",
                self.hours
            )));
        }
        if self.minutes >= MAX_MINUTES {
            return Err(LtcError::InvalidTimecode(format!(
                "分钟 {} 超出 0..59",
                self.minutes
            )));
        }
        if self.seconds >= MAX_SECONDS {
            return Err(LtcError::InvalidTimecode(format!(
                "秒 {} 超出 0..59",
                self.seconds
            )));
        }
        let max_f = self.rate.nominal_fps();
        if self.frames >= max_f {
            return Err(LtcError::InvalidTimecode(format!(
                "帧 {} 超出 0..{}",
                self.frames,
                max_f.saturating_sub(1)
            )));
        }
        if self.rate.is_drop_frame()
            && self.seconds == 0
            && self.minutes % 10 != 0
            && self.frames < 2
        {
            return Err(LtcError::InvalidDropFramePosition(format!(
                "{:02}:{:02}:{:02};{:02} 属于应跳过的掉帧位置",
                self.hours, self.minutes, self.seconds, self.frames
            )));
        }
        Ok(())
    }

    pub fn to_total_frames(&self) -> Result<u64, LtcError> {
        self.validate()?;
        let h = self.hours as u64;
        let m = self.minutes as u64;
        let s = self.seconds as u64;
        let f = self.frames as u64;
        let nominal = self.rate.nominal_fps() as u64;
        let raw = ((h * 3_600) + (m * 60) + s) * nominal + f;
        if self.rate.is_drop_frame() {
            let total_minutes = h * 60 + m;
            let dropped = 2 * (total_minutes - (total_minutes / 10));
            Ok(raw - dropped)
        } else {
            Ok(raw)
        }
    }

    pub fn from_total_frames(rate: SmpteFrameRate, total_frames: u64) -> Self {
        let day = rate.frames_per_day();
        let mut rem = total_frames % day;
        if rate.is_drop_frame() {
            let d = rem / 17_982;
            let m = rem % 17_982;
            if m >= 2 {
                rem = rem + 18 * d + 2 * ((m - 2) / 1_798);
            } else {
                rem = rem + 18 * d;
            }
        }
        let nominal = rate.nominal_fps() as u64;
        let frames = (rem % nominal) as u8;
        let total_seconds = rem / nominal;
        let seconds = (total_seconds % 60) as u8;
        let total_minutes = total_seconds / 60;
        let minutes = (total_minutes % 60) as u8;
        let hours = ((total_minutes / 60) % 24) as u8;
        Self {
            rate,
            hours,
            minutes,
            seconds,
            frames,
            drop_frame: rate.is_drop_frame(),
            color_frame: false,
        }
    }

    pub fn advance_frames(&self, delta: i64) -> Result<Self, LtcError> {
        let current = self.to_total_frames()? as i128;
        let day = self.rate.frames_per_day() as i128;
        let next = (current + delta as i128).rem_euclid(day) as u64;
        let mut out = Self::from_total_frames(self.rate, next);
        out.color_frame = self.color_frame;
        Ok(out)
    }

    pub fn format_string(&self) -> String {
        let sep = if self.drop_frame { ';' } else { ':' };
        format!(
            "{:02}:{:02}:{:02}{sep}{:02}",
            self.hours, self.minutes, self.seconds, self.frames
        )
    }

    pub fn parse(rate: SmpteFrameRate, text: &str) -> Result<Self, LtcError> {
        let trimmed = text.trim();
        let bytes = trimmed.as_bytes();
        if bytes.len() != 11 || bytes[2] != b':' || bytes[5] != b':' {
            return Err(LtcError::InvalidFormatString(trimmed.to_string()));
        }
        let sep = bytes[8];
        if sep != b':' && sep != b';' {
            return Err(LtcError::InvalidFormatString(trimmed.to_string()));
        }
        if rate.is_drop_frame() && sep != b';' {
            return Err(LtcError::InvalidFormatString(
                "掉帧帧率必须使用分号分隔帧位".to_string(),
            ));
        }
        let parse_pair = |s: &str| -> Result<u8, LtcError> {
            s.parse::<u8>()
                .map_err(|_| LtcError::InvalidFormatString(trimmed.to_string()))
        };
        let hours = parse_pair(&trimmed[0..2])?;
        let minutes = parse_pair(&trimmed[3..5])?;
        let seconds = parse_pair(&trimmed[6..8])?;
        let frames = parse_pair(&trimmed[9..11])?;
        Self::new(rate, hours, minutes, seconds, frames)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecodedLtcFrame {
    pub timecode: SmpteTimecode,
    pub user_bits: [u8; 8],
    pub bgf: [bool; 3],
    pub reverse: bool,
    pub parity_ok: bool,
    pub sample_offset: u64,
    pub jitter_us: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LtcFrameBits {
    pub bytes: [u8; LTC_FRAME_BYTES],
}

impl LtcFrameBits {
    fn set_bit(bytes: &mut [u8; LTC_FRAME_BYTES], idx: usize, val: bool) {
        let byte_idx = idx / 8;
        let bit_idx = idx % 8;
        if val {
            bytes[byte_idx] |= 1u8 << bit_idx;
        } else {
            bytes[byte_idx] &= !(1u8 << bit_idx);
        }
    }

    pub fn get_bit(&self, idx: usize) -> bool {
        let byte_idx = idx / 8;
        let bit_idx = idx % 8;
        (self.bytes[byte_idx] >> bit_idx) & 1 == 1
    }

    fn set_bits_val(bytes: &mut [u8; LTC_FRAME_BYTES], start: usize, len: usize, val: u8) {
        for i in 0..len {
            Self::set_bit(bytes, start + i, ((val >> i) & 1) == 1);
        }
    }

    fn get_bits_val(&self, start: usize, len: usize) -> u8 {
        let mut out = 0u8;
        for i in 0..len {
            if self.get_bit(start + i) {
                out |= 1u8 << i;
            }
        }
        out
    }

    pub fn encode(tc: SmpteTimecode, user_bits: [u8; 8], bgf: [bool; 3]) -> Result<Self, LtcError> {
        tc.validate()?;
        for (idx, ub) in user_bits.iter().enumerate() {
            if *ub > 0x0F {
                return Err(LtcError::InvalidUserBitNibble(idx, *ub));
            }
        }
        let mut bytes = [0u8; LTC_FRAME_BYTES];
        Self::set_bits_val(&mut bytes, 0, 4, tc.frames % 10);
        Self::set_bits_val(&mut bytes, 4, 4, user_bits[0]);
        Self::set_bits_val(&mut bytes, 8, 2, tc.frames / 10);
        Self::set_bit(&mut bytes, 10, tc.drop_frame);
        Self::set_bit(&mut bytes, 11, tc.color_frame);
        Self::set_bits_val(&mut bytes, 12, 4, user_bits[1]);
        Self::set_bits_val(&mut bytes, 16, 4, tc.seconds % 10);
        Self::set_bits_val(&mut bytes, 20, 4, user_bits[2]);
        Self::set_bits_val(&mut bytes, 24, 3, tc.seconds / 10);
        Self::set_bits_val(&mut bytes, 28, 4, user_bits[3]);
        Self::set_bits_val(&mut bytes, 32, 4, tc.minutes % 10);
        Self::set_bits_val(&mut bytes, 36, 4, user_bits[4]);
        Self::set_bits_val(&mut bytes, 40, 3, tc.minutes / 10);
        Self::set_bit(&mut bytes, 43, bgf[0]);
        Self::set_bits_val(&mut bytes, 44, 4, user_bits[5]);
        Self::set_bits_val(&mut bytes, 48, 4, tc.hours % 10);
        Self::set_bits_val(&mut bytes, 52, 4, user_bits[6]);
        Self::set_bits_val(&mut bytes, 56, 2, tc.hours / 10);
        Self::set_bit(&mut bytes, 58, bgf[1]);
        Self::set_bit(&mut bytes, 59, bgf[2]);
        Self::set_bits_val(&mut bytes, 60, 4, user_bits[7]);
        let sync = LTC_SYNC_WORD_FWD.to_le_bytes();
        bytes[8] = sync[0];
        bytes[9] = sync[1];

        let polarity_bit = if matches!(tc.rate, SmpteFrameRate::Fps25) {
            59
        } else {
            27
        };
        Self::set_bit(&mut bytes, polarity_bit, false);
        let zeros = bytes.iter().map(|b| b.count_zeros()).sum::<u32>();
        if zeros % 2 != 0 {
            Self::set_bit(&mut bytes, polarity_bit, true);
        }

        Ok(Self { bytes })
    }

    pub fn biphase_polarity_even(&self) -> bool {
        let zeros = self.bytes.iter().map(|b| b.count_zeros()).sum::<u32>();
        zeros % 2 == 0
    }

    pub fn sync_word(&self) -> u16 {
        u16::from_le_bytes([self.bytes[8], self.bytes[9]])
    }

    pub fn reversed_bits(&self) -> Self {
        let mut out = [0u8; LTC_FRAME_BYTES];
        for i in 0..LTC_FRAME_BITS {
            if self.get_bit(LTC_FRAME_BITS - 1 - i) {
                Self::set_bit(&mut out, i, true);
            }
        }
        Self { bytes: out }
    }

    pub fn decode(
        rate: SmpteFrameRate,
        bytes: [u8; LTC_FRAME_BYTES],
    ) -> Result<(SmpteTimecode, [u8; 8], [bool; 3], bool, bool), LtcError> {
        let raw = Self { bytes };
        let sync = raw.sync_word();
        let (frame, reverse) = if sync == LTC_SYNC_WORD_FWD {
            (raw, false)
        } else if u16::from_le_bytes([bytes[0], bytes[1]]) == LTC_SYNC_WORD_REV {
            let rev = raw.reversed_bits();
            if rev.sync_word() != LTC_SYNC_WORD_FWD {
                return Err(LtcError::InvalidSyncWord(sync));
            }
            (rev, true)
        } else {
            return Err(LtcError::InvalidSyncWord(sync));
        };

        let frames = frame.get_bits_val(0, 4) + frame.get_bits_val(8, 2) * 10;
        let seconds = frame.get_bits_val(16, 4) + frame.get_bits_val(24, 3) * 10;
        let minutes = frame.get_bits_val(32, 4) + frame.get_bits_val(40, 3) * 10;
        let hours = frame.get_bits_val(48, 4) + frame.get_bits_val(56, 2) * 10;
        let drop_frame = frame.get_bit(10);
        let color_frame = frame.get_bit(11);
        let mut tc = SmpteTimecode::new(rate, hours, minutes, seconds, frames)?;
        tc.drop_frame = drop_frame;
        tc.color_frame = color_frame;

        let user_bits = [
            frame.get_bits_val(4, 4),
            frame.get_bits_val(12, 4),
            frame.get_bits_val(20, 4),
            frame.get_bits_val(28, 4),
            frame.get_bits_val(36, 4),
            frame.get_bits_val(44, 4),
            frame.get_bits_val(52, 4),
            frame.get_bits_val(60, 4),
        ];
        let bgf = [frame.get_bit(43), frame.get_bit(58), frame.get_bit(59)];
        let parity_ok = frame.biphase_polarity_even();
        Ok((tc, user_bits, bgf, reverse, parity_ok))
    }
}

#[derive(Debug, Clone)]
pub struct BiphaseMarkEncoder {
    current_level: i8,
    phase_half_bits: f64,
}

impl Default for BiphaseMarkEncoder {
    fn default() -> Self {
        Self::new()
    }
}

impl BiphaseMarkEncoder {
    pub fn new() -> Self {
        Self {
            current_level: 1,
            phase_half_bits: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.current_level = 1;
        self.phase_half_bits = 0.0;
    }

    pub fn encode_half_bits(&mut self, frame: &LtcFrameBits) -> [i8; LTC_HALF_BITS] {
        let mut out = [0i8; LTC_HALF_BITS];
        for bit_idx in 0..LTC_FRAME_BITS {
            self.current_level = -self.current_level;
            out[bit_idx * 2] = self.current_level;
            if frame.get_bit(bit_idx) {
                self.current_level = -self.current_level;
            }
            out[bit_idx * 2 + 1] = self.current_level;
        }
        out
    }

    pub fn render_frame_samples(
        &mut self,
        frame: &LtcFrameBits,
        rate: SmpteFrameRate,
        sample_rate_hz: u32,
        amplitude: f32,
    ) -> Result<Vec<f32>, LtcError> {
        if !amplitude.is_finite() || amplitude <= 0.0 || amplitude > 1.0 {
            return Err(LtcError::InvalidAmplitude(format!(
                "幅度 {amplitude} 必须位于 (0.0, 1.0]"
            )));
        }
        let half_bit_samples = rate.biphase_half_bit_samples(sample_rate_hz)?;
        let half_bits = self.encode_half_bits(frame);
        let inc = 1.0 / half_bit_samples;
        let expected_len = (half_bit_samples * LTC_HALF_BITS as f64).ceil() as usize + 2;
        let mut samples = Vec::with_capacity(expected_len);
        while self.phase_half_bits < LTC_HALF_BITS as f64 {
            let idx = self.phase_half_bits.floor() as usize;
            let level = half_bits[idx.min(LTC_HALF_BITS - 1)] as f32 * amplitude;
            samples.push(level);
            self.phase_half_bits += inc;
        }
        self.phase_half_bits -= LTC_HALF_BITS as f64;
        Ok(samples)
    }
}

#[derive(Debug, Clone)]
pub struct BiphaseMarkDecoder {
    rate: SmpteFrameRate,
    sample_rate_hz: u32,
    last_sign: bool,
    samples_since_edge: usize,
    sample_cursor: u64,
    pending_half_bit: bool,
    shift_bytes: [u8; LTC_FRAME_BYTES],
    bits_collected: usize,
    last_edge_error_samples: f64,
}

impl BiphaseMarkDecoder {
    pub fn new(rate: SmpteFrameRate, sample_rate_hz: u32) -> Result<Self, LtcError> {
        let _ = rate.biphase_half_bit_samples(sample_rate_hz)?;
        Ok(Self {
            rate,
            sample_rate_hz,
            last_sign: true,
            samples_since_edge: 0,
            sample_cursor: 0,
            pending_half_bit: false,
            shift_bytes: [0u8; LTC_FRAME_BYTES],
            bits_collected: 0,
            last_edge_error_samples: 0.0,
        })
    }

    pub fn reset(&mut self) {
        self.last_sign = true;
        self.samples_since_edge = 0;
        self.sample_cursor = 0;
        self.pending_half_bit = false;
        self.shift_bytes = [0u8; LTC_FRAME_BYTES];
        self.bits_collected = 0;
        self.last_edge_error_samples = 0.0;
    }

    fn push_bit(&mut self, bit: bool) -> Option<DecodedLtcFrame> {
        let mut carry = if bit { 1u8 } else { 0u8 };
        for byte in self.shift_bytes.iter_mut().rev() {
            let next_carry = *byte & 1;
            *byte = (*byte >> 1) | (carry << 7);
            carry = next_carry;
        }
        self.bits_collected = self.bits_collected.saturating_add(1);
        if self.bits_collected < LTC_FRAME_BITS {
            return None;
        }
        let sync_fwd = u16::from_le_bytes([self.shift_bytes[8], self.shift_bytes[9]]);
        let sync_rev = u16::from_le_bytes([self.shift_bytes[0], self.shift_bytes[1]]);
        if sync_fwd != LTC_SYNC_WORD_FWD && sync_rev != LTC_SYNC_WORD_REV {
            return None;
        }
        let (timecode, user_bits, bgf, reverse, parity_ok) =
            LtcFrameBits::decode(self.rate, self.shift_bytes).ok()?;
        let jitter_us = (self.last_edge_error_samples * 1_000_000.0 / self.sample_rate_hz as f64)
            .round() as i64;
        Some(DecodedLtcFrame {
            timecode,
            user_bits,
            bgf,
            reverse,
            parity_ok,
            sample_offset: self.sample_cursor,
            jitter_us,
        })
    }

    pub fn decode_samples(&mut self, samples: &[f32]) -> Result<Vec<DecodedLtcFrame>, LtcError> {
        if samples.is_empty() {
            return Err(LtcError::DecodeBufferTooShort(0));
        }
        let half_len = self.rate.biphase_half_bit_samples(self.sample_rate_hz)?;
        let threshold = half_len * 1.45;
        let mut decoded = Vec::new();
        for &sample in samples {
            let sign = sample >= 0.0;
            self.samples_since_edge = self.samples_since_edge.saturating_add(1);
            if sign != self.last_sign {
                self.last_sign = sign;
                let interval = self.samples_since_edge as f64;
                self.samples_since_edge = 0;
                if interval >= half_len * 0.4 && interval <= half_len * 2.8 {
                    let is_short = interval < threshold;
                    let target = if is_short { half_len } else { half_len * 2.0 };
                    self.last_edge_error_samples = interval - target;
                    if is_short {
                        if self.pending_half_bit {
                            self.pending_half_bit = false;
                            if let Some(frame) = self.push_bit(true) {
                                decoded.push(frame);
                            }
                        } else {
                            self.pending_half_bit = true;
                        }
                    } else {
                        self.pending_half_bit = false;
                        if let Some(frame) = self.push_bit(false) {
                            decoded.push(frame);
                        }
                    }
                }
            }
            self.sample_cursor = self.sample_cursor.saturating_add(1);
        }
        Ok(decoded)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JamSyncState {
    Unlocked,
    Acquiring,
    Locked,
    FlywheelHold,
    Fault,
}

impl JamSyncState {
    pub fn label(self) -> &'static str {
        match self {
            Self::Unlocked => "未锁定",
            Self::Acquiring => "锁相捕获中",
            Self::Locked => "已锁定",
            Self::FlywheelHold => "飞轮保持中",
            Self::Fault => "故障",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlywheelPolicy {
    HoldThenUnlock,
    ContinuousJam,
    HoldLastFrame,
}

#[derive(Debug, Clone, PartialEq)]
pub struct JamSyncConfig {
    pub rate: SmpteFrameRate,
    pub lock_confirm_frames: u32,
    pub dropout_tolerance_frames: u32,
    pub max_flywheel_hold_frames: u32,
    pub flywheel_policy: FlywheelPolicy,
    pub max_jitter_us: f64,
    pub max_phase_error_us: f64,
    pub pll_kp: f64,
    pub pll_ki: f64,
    pub max_ppm_trim: f64,
    pub auto_reacquire: bool,
}

impl JamSyncConfig {
    pub fn standard(rate: SmpteFrameRate) -> Self {
        Self {
            rate,
            lock_confirm_frames: 8,
            dropout_tolerance_frames: 2,
            max_flywheel_hold_frames: 150,
            flywheel_policy: FlywheelPolicy::HoldThenUnlock,
            max_jitter_us: 250.0,
            max_phase_error_us: 1_500.0,
            pll_kp: 0.12,
            pll_ki: 0.01,
            max_ppm_trim: DEFAULT_MAX_PPM_TRIM,
            auto_reacquire: true,
        }
    }

    pub fn validate(&self) -> Result<(), LtcError> {
        if self.lock_confirm_frames == 0 {
            return Err(LtcError::InvalidConfig(
                "锁定确认帧数必须大于 0".to_string(),
            ));
        }
        if self.max_flywheel_hold_frames == 0 {
            return Err(LtcError::InvalidConfig(
                "飞轮最大保持帧数必须大于 0".to_string(),
            ));
        }
        if !self.max_jitter_us.is_finite() || self.max_jitter_us <= 0.0 {
            return Err(LtcError::InvalidConfig(
                "抖动门限必须为正有限数".to_string(),
            ));
        }
        if !self.max_phase_error_us.is_finite() || self.max_phase_error_us <= 0.0 {
            return Err(LtcError::InvalidConfig(
                "相位误差门限必须为正有限数".to_string(),
            ));
        }
        if !self.pll_kp.is_finite()
            || self.pll_kp < 0.0
            || !self.pll_ki.is_finite()
            || self.pll_ki < 0.0
        {
            return Err(LtcError::InvalidConfig(
                "锁相环增益必须为非负有限数".to_string(),
            ));
        }
        if !self.max_ppm_trim.is_finite() || self.max_ppm_trim <= 0.0 {
            return Err(LtcError::InvalidConfig(
                "频偏限幅必须为正有限数".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct JamSyncSnapshot {
    pub state: JamSyncState,
    pub output_timecode: SmpteTimecode,
    pub phase_error_us: f64,
    pub jitter_peak_us: f64,
    pub jitter_rms_us: f64,
    pub ppm_offset: f64,
    pub consecutive_valid_frames: u32,
    pub consecutive_dropout_frames: u32,
    pub flywheel_frames_held: u32,
    pub jitter_violation: bool,
    pub relock_count: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LtcDiagnosticReport {
    pub state: JamSyncState,
    pub event_counts: BTreeMap<String, u64>,
    pub active_faults: BTreeSet<String>,
    pub last_phase_error_us: f64,
    pub jitter_peak_us: f64,
    pub jitter_rms_us: f64,
    pub ppm_offset: f64,
}

#[derive(Debug, Clone)]
pub struct JamSyncController {
    config: JamSyncConfig,
    state: JamSyncState,
    internal_tc: SmpteTimecode,
    last_arrival_sample: Option<u64>,
    consecutive_valid_frames: u32,
    consecutive_dropout_frames: u32,
    flywheel_frames_held: u32,
    jitter_sq_sum: f64,
    jitter_count: u64,
    jitter_peak_us: f64,
    last_phase_error_us: f64,
    integrator: f64,
    ppm_offset: f64,
    relock_count: u32,
    event_counts: BTreeMap<String, u64>,
    active_faults: BTreeSet<String>,
}

impl JamSyncController {
    pub fn new(config: JamSyncConfig) -> Result<Self, LtcError> {
        config.validate()?;
        let initial_tc = SmpteTimecode::new(config.rate, 0, 0, 0, 0)?;
        Ok(Self {
            config,
            state: JamSyncState::Unlocked,
            internal_tc: initial_tc,
            last_arrival_sample: None,
            consecutive_valid_frames: 0,
            consecutive_dropout_frames: 0,
            flywheel_frames_held: 0,
            jitter_sq_sum: 0.0,
            jitter_count: 0,
            jitter_peak_us: 0.0,
            last_phase_error_us: 0.0,
            integrator: 0.0,
            ppm_offset: 0.0,
            relock_count: 0,
            event_counts: BTreeMap::new(),
            active_faults: BTreeSet::new(),
        })
    }

    fn record_event(&mut self, key: &str) {
        let entry = self.event_counts.entry(key.to_string()).or_insert(0);
        *entry = entry.saturating_add(1);
    }

    fn current_jitter_rms(&self) -> f64 {
        if self.jitter_count == 0 {
            0.0
        } else {
            (self.jitter_sq_sum / self.jitter_count as f64).sqrt()
        }
    }

    fn snapshot(&self, jitter_violation: bool) -> JamSyncSnapshot {
        JamSyncSnapshot {
            state: self.state,
            output_timecode: self.internal_tc,
            phase_error_us: self.last_phase_error_us,
            jitter_peak_us: self.jitter_peak_us,
            jitter_rms_us: self.current_jitter_rms(),
            ppm_offset: self.ppm_offset,
            consecutive_valid_frames: self.consecutive_valid_frames,
            consecutive_dropout_frames: self.consecutive_dropout_frames,
            flywheel_frames_held: self.flywheel_frames_held,
            jitter_violation,
            relock_count: self.relock_count,
        }
    }

    pub fn diagnostic_report(&self) -> LtcDiagnosticReport {
        LtcDiagnosticReport {
            state: self.state,
            event_counts: self.event_counts.clone(),
            active_faults: self.active_faults.clone(),
            last_phase_error_us: self.last_phase_error_us,
            jitter_peak_us: self.jitter_peak_us,
            jitter_rms_us: self.current_jitter_rms(),
            ppm_offset: self.ppm_offset,
        }
    }

    pub fn step_with_external(
        &mut self,
        incoming: SmpteTimecode,
        arrival_sample: u64,
        sample_rate_hz: u32,
    ) -> Result<JamSyncSnapshot, LtcError> {
        if incoming.rate != self.config.rate {
            return Err(LtcError::InvalidTimecode(
                "输入时间码帧率与控制器不匹配".to_string(),
            ));
        }
        incoming.validate()?;
        let expected_samples = self.config.rate.samples_per_frame_f64(sample_rate_hz)?;
        let phase_error_us = if let Some(prev) = self.last_arrival_sample {
            let delta = arrival_sample.saturating_sub(prev) as f64;
            (delta - expected_samples) * 1_000_000.0 / sample_rate_hz as f64
        } else {
            0.0
        };
        self.last_arrival_sample = Some(arrival_sample);
        self.last_phase_error_us = phase_error_us;

        let abs_jitter = phase_error_us.abs();
        self.jitter_sq_sum += abs_jitter * abs_jitter;
        self.jitter_count = self.jitter_count.saturating_add(1);
        if abs_jitter > self.jitter_peak_us {
            self.jitter_peak_us = abs_jitter;
        }

        let jitter_violation = abs_jitter > self.config.max_jitter_us;
        if jitter_violation {
            self.record_event("抖动超限");
            self.active_faults
                .insert("外部参考抖动超过门限".to_string());
        } else {
            self.active_faults.remove("外部参考抖动超过门限");
        }

        self.integrator += self.config.pll_ki * phase_error_us;
        let raw_ppm = self.config.pll_kp * phase_error_us + self.integrator;
        self.ppm_offset = raw_ppm.clamp(-self.config.max_ppm_trim, self.config.max_ppm_trim);

        let expected_next = self.internal_tc.advance_frames(1)?;
        let discontinuous = self.state != JamSyncState::Unlocked && incoming != expected_next;

        self.consecutive_dropout_frames = 0;
        self.internal_tc = incoming;

        if discontinuous {
            self.record_event("外部跳码重同步");
            self.consecutive_valid_frames = 1;
            self.flywheel_frames_held = 0;
            if self.config.auto_reacquire {
                self.state = JamSyncState::Acquiring;
                self.relock_count = self.relock_count.saturating_add(1);
            } else {
                self.state = JamSyncState::Fault;
                self.active_faults.insert("检测到非连续时间码".to_string());
            }
            return Ok(self.snapshot(jitter_violation));
        }

        self.active_faults.remove("检测到非连续时间码");
        self.active_faults.remove("外部参考信号丢失");

        if abs_jitter > self.config.max_phase_error_us && self.state == JamSyncState::Locked {
            self.record_event("相位误差失锁");
            self.state = JamSyncState::Acquiring;
            self.consecutive_valid_frames = 1;
            return Ok(self.snapshot(jitter_violation));
        }

        self.consecutive_valid_frames = self.consecutive_valid_frames.saturating_add(1);
        match self.state {
            JamSyncState::Unlocked | JamSyncState::Acquiring => {
                if self.consecutive_valid_frames >= self.config.lock_confirm_frames {
                    self.state = JamSyncState::Locked;
                    self.flywheel_frames_held = 0;
                    self.record_event("锁相完成");
                } else {
                    self.state = JamSyncState::Acquiring;
                }
            }
            JamSyncState::FlywheelHold => {
                if self.consecutive_valid_frames >= self.config.lock_confirm_frames {
                    self.state = JamSyncState::Locked;
                    self.flywheel_frames_held = 0;
                    self.relock_count = self.relock_count.saturating_add(1);
                    self.record_event("飞轮恢复锁定");
                } else {
                    self.state = JamSyncState::Acquiring;
                }
            }
            JamSyncState::Locked => {
                self.flywheel_frames_held = 0;
            }
            JamSyncState::Fault => {
                if self.config.auto_reacquire {
                    self.state = JamSyncState::Acquiring;
                    self.consecutive_valid_frames = 1;
                    self.relock_count = self.relock_count.saturating_add(1);
                }
            }
        }
        Ok(self.snapshot(jitter_violation))
    }

    pub fn step_dropout(
        &mut self,
        elapsed_samples: u64,
        sample_rate_hz: u32,
    ) -> Result<JamSyncSnapshot, LtcError> {
        let _ = self.config.rate.samples_per_frame_f64(sample_rate_hz)?;
        if let Some(prev) = self.last_arrival_sample {
            self.last_arrival_sample = Some(prev.saturating_add(elapsed_samples));
        }
        self.consecutive_dropout_frames = self.consecutive_dropout_frames.saturating_add(1);
        self.consecutive_valid_frames = 0;
        self.record_event("参考丢帧");

        match self.state {
            JamSyncState::Locked => {
                if self.consecutive_dropout_frames >= self.config.dropout_tolerance_frames {
                    self.state = JamSyncState::FlywheelHold;
                    self.active_faults.insert("外部参考信号丢失".to_string());
                    self.record_event("进入飞轮保持");
                }
                if !matches!(self.config.flywheel_policy, FlywheelPolicy::HoldLastFrame) {
                    self.internal_tc = self.internal_tc.advance_frames(1)?;
                }
                self.flywheel_frames_held = self.flywheel_frames_held.saturating_add(1);
            }
            JamSyncState::FlywheelHold => {
                self.flywheel_frames_held = self.flywheel_frames_held.saturating_add(1);
                match self.config.flywheel_policy {
                    FlywheelPolicy::HoldThenUnlock => {
                        if self.flywheel_frames_held >= self.config.max_flywheel_hold_frames {
                            self.state = JamSyncState::Unlocked;
                            self.record_event("飞轮超时解锁");
                        } else {
                            self.internal_tc = self.internal_tc.advance_frames(1)?;
                        }
                    }
                    FlywheelPolicy::ContinuousJam => {
                        self.internal_tc = self.internal_tc.advance_frames(1)?;
                    }
                    FlywheelPolicy::HoldLastFrame => {
                        if self.flywheel_frames_held >= self.config.max_flywheel_hold_frames {
                            self.state = JamSyncState::Unlocked;
                            self.record_event("末帧保持超时解锁");
                        }
                    }
                }
            }
            JamSyncState::Acquiring => {
                self.state = JamSyncState::Unlocked;
                self.active_faults.insert("外部参考信号丢失".to_string());
            }
            JamSyncState::Unlocked | JamSyncState::Fault => {}
        }
        Ok(self.snapshot(false))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AvOffsetConfig {
    pub audio_latency_ms: f64,
    pub video_latency_ms: f64,
    pub fixed_frame_offset: i32,
    pub subframe_offset_us: f64,
    pub sample_rate_hz: u32,
}

impl AvOffsetConfig {
    pub fn validate(&self) -> Result<(), LtcError> {
        if !self.audio_latency_ms.is_finite()
            || !self.video_latency_ms.is_finite()
            || !self.subframe_offset_us.is_finite()
        {
            return Err(LtcError::InvalidConfig(
                "音画偏移参数必须为有限数".to_string(),
            ));
        }
        if self.sample_rate_hz < 8_000 || self.sample_rate_hz > 384_000 {
            return Err(LtcError::InvalidSampleRate(self.sample_rate_hz));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AvOffsetCalibration {
    pub rate: SmpteFrameRate,
    pub net_av_offset_ms: f64,
    pub net_offset_samples: i64,
    pub net_offset_frames: f64,
    pub whole_frames_shift: i64,
    pub remainder_subframe_us: f64,
    pub within_itu_bt1359: bool,
}

impl AvOffsetCalibration {
    pub fn compute(rate: SmpteFrameRate, config: &AvOffsetConfig) -> Result<Self, LtcError> {
        config.validate()?;
        let frame_ms = rate.frame_duration_us() / 1_000.0;
        let net_av_offset_ms = (config.video_latency_ms - config.audio_latency_ms)
            + config.fixed_frame_offset as f64 * frame_ms
            + config.subframe_offset_us / 1_000.0;
        let net_offset_samples =
            (net_av_offset_ms * config.sample_rate_hz as f64 / 1_000.0).round() as i64;
        let net_offset_frames = net_av_offset_ms / frame_ms;
        let whole_frames_shift = net_offset_frames.trunc() as i64;
        let remainder_subframe_us =
            (net_offset_frames - whole_frames_shift as f64) * frame_ms * 1_000.0;
        let within_itu_bt1359 = net_av_offset_ms >= ITU_BT1359_AUDIO_LEAD_LIMIT_MS
            && net_av_offset_ms <= ITU_BT1359_AUDIO_LAG_LIMIT_MS;
        Ok(Self {
            rate,
            net_av_offset_ms,
            net_offset_samples,
            net_offset_frames,
            whole_frames_shift,
            remainder_subframe_us,
            within_itu_bt1359,
        })
    }

    pub fn apply_to_timecode(&self, tc: SmpteTimecode) -> Result<SmpteTimecode, LtcError> {
        if tc.rate != self.rate {
            return Err(LtcError::InvalidTimecode(
                "校准帧率与目标时间码不一致".to_string(),
            ));
        }
        tc.advance_frames(self.whole_frames_shift)
    }
}

#[cfg(test)]
mod tests;
