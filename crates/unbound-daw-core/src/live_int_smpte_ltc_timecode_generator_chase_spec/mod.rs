use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const LTC_BITS_PER_FRAME: usize = 80;
const LTC_BYTES_PER_FRAME: usize = 10;
const LTC_SYNC_WORD_FORWARD: u16 = 0x3FFD;
const LTC_SYNC_WORD_REVERSE: u16 = 0xBFFC;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MAX_FREEWHEEL_FRAMES: u32 = 250;
const MAX_AUDIT_RECORDS: usize = 128;
const USER_BIT_OFFSETS: [usize; 8] = [4, 12, 20, 28, 36, 44, 52, 60];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LtcSpecError {
    InvalidTimecodeComponent(&'static str, u32, u32),
    InvalidDropFrameTimecode(u8, u8, u8, u8),
    InvalidTimecodeFormat(String),
    InvalidSampleRate(u32),
    InvalidLength(&'static str, usize, usize),
    InvalidSyncWord(u16),
    InvalidConfig(String),
    FrameRateMismatch(SmpteFrameRate, SmpteFrameRate),
    TotalFramesOutOfRange(u64, u64),
}

impl fmt::Display for LtcSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTimecodeComponent(field, v, max) => {
                write!(f, "时间码字段「{field}」取值 {v} 超出上限 {max}")
            }
            Self::InvalidDropFrameTimecode(h, m, s, fr) => {
                write!(f, "丢帧时间码 {h:02}:{m:02}:{s:02};{fr:02} 属于跳过帧")
            }
            Self::InvalidTimecodeFormat(s) => {
                write!(f, "时间码格式非法「{s}」，应为 HH:MM:SS:FF 或 HH:MM:SS;FF")
            }
            Self::InvalidSampleRate(sr) => write!(f, "采样率 {sr} Hz 超出有效范围"),
            Self::InvalidLength(k, req, act) => write!(f, "{k}长度非法：实际 {act}，要求 {req}"),
            Self::InvalidSyncWord(obs) => write!(f, "LTC 同步字校验失败：观测值 0x{obs:04X}"),
            Self::InvalidConfig(d) => write!(f, "LTC 配置参数无效：{d}"),
            Self::FrameRateMismatch(l, o) => {
                write!(f, "帧率冲突：锁定 {}，输入 {}", l.label_zh(), o.label_zh())
            }
            Self::TotalFramesOutOfRange(t, max) => write!(f, "总帧数 {t} 超出 24 小时上限 {max}"),
        }
    }
}
impl std::error::Error for LtcSpecError {}

fn check_sr(sr: u32) -> Result<(), LtcSpecError> {
    if (MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sr) {
        Ok(())
    } else {
        Err(LtcSpecError::InvalidSampleRate(sr))
    }
}

fn check_f64(name: &str, v: f64, lo: f64, hi: f64) -> Result<(), LtcSpecError> {
    if v.is_finite() && (lo..=hi).contains(&v) {
        Ok(())
    } else {
        Err(LtcSpecError::InvalidConfig(format!(
            "{name} {v:.4} 超出 {lo}..={hi}"
        )))
    }
}

fn check_u32(name: &str, v: u32, lo: u32, hi: u32) -> Result<(), LtcSpecError> {
    if (lo..=hi).contains(&v) {
        Ok(())
    } else {
        Err(LtcSpecError::InvalidConfig(format!(
            "{name} {v} 超出 {lo}..={hi}"
        )))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SmpteFrameRate {
    Fps23976,
    Fps24,
    Fps25,
    Fps2997NonDrop,
    Fps2997Drop,
    Fps30,
}

impl SmpteFrameRate {
    pub fn all_rates() -> [Self; 6] {
        [
            Self::Fps23976,
            Self::Fps24,
            Self::Fps25,
            Self::Fps2997NonDrop,
            Self::Fps2997Drop,
            Self::Fps30,
        ]
    }

    fn rational(self) -> (u64, u64) {
        match self {
            Self::Fps23976 => (24_000, 1_001),
            Self::Fps24 => (24, 1),
            Self::Fps25 => (25, 1),
            Self::Fps2997NonDrop | Self::Fps2997Drop => (30_000, 1_001),
            Self::Fps30 => (30, 1),
        }
    }

    pub fn nominal_fps(self) -> u8 {
        match self {
            Self::Fps23976 | Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps2997NonDrop | Self::Fps2997Drop | Self::Fps30 => 30,
        }
    }

    pub fn is_drop_frame(self) -> bool {
        matches!(self, Self::Fps2997Drop)
    }

    pub fn is_ntsc_pulldown(self) -> bool {
        matches!(
            self,
            Self::Fps23976 | Self::Fps2997NonDrop | Self::Fps2997Drop
        )
    }

    pub fn exact_fps(self) -> f64 {
        let (n, d) = self.rational();
        n as f64 / d as f64
    }

    pub fn bit_rate_hz(self) -> f64 {
        self.exact_fps() * LTC_BITS_PER_FRAME as f64
    }

    pub fn frame_duration_us(self) -> f64 {
        let (n, d) = self.rational();
        1_000_000.0 * d as f64 / n as f64
    }

    pub fn samples_per_frame(self, sr: u32) -> Result<f64, LtcSpecError> {
        check_sr(sr)?;
        let (n, d) = self.rational();
        Ok(sr as f64 * d as f64 / n as f64)
    }

    pub fn half_bit_samples(self, sr: u32) -> Result<f64, LtcSpecError> {
        Ok(self.samples_per_frame(sr)? / (LTC_BITS_PER_FRAME as f64 * 2.0))
    }

    pub fn max_frames_per_day(self) -> u64 {
        if self.is_drop_frame() {
            2_589_408
        } else {
            86_400 * u64::from(self.nominal_fps())
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Fps23976 => "23.976 帧/秒（NTSC 下拉）",
            Self::Fps24 => "24 帧/秒（电影）",
            Self::Fps25 => "25 帧/秒（EBU PAL）",
            Self::Fps2997NonDrop => "29.97 帧/秒（非丢帧）",
            Self::Fps2997Drop => "29.97 帧/秒（丢帧 DF）",
            Self::Fps30 => "30 帧/秒（非丢帧）",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SmpteTimecode {
    pub hours: u8,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
    pub rate: SmpteFrameRate,
}

impl SmpteTimecode {
    pub fn new(h: u8, m: u8, s: u8, f: u8, rate: SmpteFrameRate) -> Result<Self, LtcSpecError> {
        let max_f = rate.nominal_fps().saturating_sub(1);
        for (field, val, max) in [
            ("小时", h, 23),
            ("分钟", m, 59),
            ("秒", s, 59),
            ("帧", f, max_f),
        ] {
            if val > max {
                return Err(LtcSpecError::InvalidTimecodeComponent(
                    field,
                    u32::from(val),
                    u32::from(max),
                ));
            }
        }
        if rate.is_drop_frame() && s == 0 && m % 10 != 0 && f < 2 {
            return Err(LtcSpecError::InvalidDropFrameTimecode(h, m, s, f));
        }
        Ok(Self {
            hours: h,
            minutes: m,
            seconds: s,
            frames: f,
            rate,
        })
    }

    pub fn zero(rate: SmpteFrameRate) -> Self {
        Self {
            hours: 0,
            minutes: 0,
            seconds: 0,
            frames: 0,
            rate,
        }
    }

    pub fn to_total_frames(self) -> u64 {
        let nom = u64::from(self.rate.nominal_fps());
        let mins = u64::from(self.hours) * 60 + u64::from(self.minutes);
        let base = (mins * 60 + u64::from(self.seconds)) * nom + u64::from(self.frames);
        if self.rate.is_drop_frame() {
            base.saturating_sub(2 * (mins - mins / 10))
        } else {
            base
        }
    }

    pub fn from_total_frames(total: u64, rate: SmpteFrameRate) -> Result<Self, LtcSpecError> {
        let cap = rate.max_frames_per_day();
        if total >= cap {
            return Err(LtcSpecError::TotalFramesOutOfRange(
                total,
                cap.saturating_sub(1),
            ));
        }
        let adj = if rate.is_drop_frame() {
            let (d, m) = (total / 17_982, total % 17_982);
            if m < 2 {
                total + 18 * d
            } else {
                total + 18 * d + 2 * ((m - 2) / 1_798)
            }
        } else {
            total
        };
        let nom = u64::from(rate.nominal_fps());
        let secs = adj / nom;
        let mins = secs / 60;
        Self::new(
            ((mins / 60) % 24) as u8,
            (mins % 60) as u8,
            (secs % 60) as u8,
            (adj % nom) as u8,
            rate,
        )
    }

    pub fn advance_frames(self, delta: i64) -> Result<Self, LtcSpecError> {
        let cap = self.rate.max_frames_per_day() as i128;
        let shifted = (self.to_total_frames() as i128 + i128::from(delta)).rem_euclid(cap);
        Self::from_total_frames(shifted as u64, self.rate)
    }

    pub fn diff_frames(self, other: Self) -> Result<i64, LtcSpecError> {
        if self.rate != other.rate {
            return Err(LtcSpecError::FrameRateMismatch(self.rate, other.rate));
        }
        let cap = self.rate.max_frames_per_day() as i64;
        let half = cap / 2;
        let raw = self.to_total_frames() as i64 - other.to_total_frames() as i64;
        Ok(if raw > half {
            raw - cap
        } else if raw < -half {
            raw + cap
        } else {
            raw
        })
    }

    pub fn to_microseconds(self) -> u64 {
        (self.to_total_frames() as f64 * self.rate.frame_duration_us()).round() as u64
    }

    pub fn from_microseconds(us: u64, rate: SmpteFrameRate) -> Result<Self, LtcSpecError> {
        let raw = (us as f64 / rate.frame_duration_us()).round() as u64;
        Self::from_total_frames(raw % rate.max_frames_per_day(), rate)
    }

    pub fn format_standard(self) -> String {
        let sep = if self.rate.is_drop_frame() { ';' } else { ':' };
        format!(
            "{:02}:{:02}:{:02}{}{:02}",
            self.hours, self.minutes, self.seconds, sep, self.frames
        )
    }

    pub fn parse_standard(text: &str, rate: SmpteFrameRate) -> Result<Self, LtcSpecError> {
        let t = text.trim();
        let b = t.as_bytes();
        if b.len() != 11 || b[2] != b':' || b[5] != b':' || (b[8] != b':' && b[8] != b';') {
            return Err(LtcSpecError::InvalidTimecodeFormat(t.to_string()));
        }
        let p = |s: &str| {
            s.parse::<u8>()
                .map_err(|_| LtcSpecError::InvalidTimecodeFormat(t.to_string()))
        };
        Self::new(
            p(&t[0..2])?,
            p(&t[3..5])?,
            p(&t[6..8])?,
            p(&t[9..11])?,
            rate,
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LtcUserBits {
    pub bytes: [u8; 4],
}

impl LtcUserBits {
    pub fn zero() -> Self {
        Self { bytes: [0; 4] }
    }

    pub fn from_slice(data: &[u8]) -> Result<Self, LtcSpecError> {
        if data.len() != 4 {
            return Err(LtcSpecError::InvalidLength("用户位字节", 4, data.len()));
        }
        Ok(Self {
            bytes: [data[0], data[1], data[2], data[3]],
        })
    }

    pub fn from_ascii_tag(tag: &str) -> Result<Self, LtcSpecError> {
        Self::from_slice(tag.as_bytes())
    }

    pub fn nibble(self, group: usize) -> u8 {
        if group >= 8 {
            return 0;
        }
        let b = self.bytes[group / 2];
        if group % 2 == 0 {
            b & 0x0F
        } else {
            (b >> 4) & 0x0F
        }
    }

    pub fn from_nibbles(nibbles: [u8; 8]) -> Self {
        let mut bytes = [0u8; 4];
        for i in 0..4 {
            bytes[i] = (nibbles[i * 2] & 0x0F) | ((nibbles[i * 2 + 1] & 0x0F) << 4);
        }
        Self { bytes }
    }

    pub fn to_metadata_map(self) -> BTreeMap<String, u8> {
        (0..8)
            .map(|i| (format!("BG{}", i + 1), self.nibble(i)))
            .collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LtcFrameFlags {
    pub drop_frame: bool,
    pub color_frame: bool,
    pub bgf0: bool,
    pub bgf1: bool,
    pub bgf2: bool,
}

impl LtcFrameFlags {
    pub fn for_rate(rate: SmpteFrameRate) -> Self {
        Self {
            drop_frame: rate.is_drop_frame(),
            color_frame: false,
            bgf0: false,
            bgf1: false,
            bgf2: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaybackDirection {
    Forward,
    Reverse,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DecodedLtcFrame {
    pub timecode: SmpteTimecode,
    pub user_bits: LtcUserBits,
    pub flags: LtcFrameFlags,
    pub direction: PlaybackDirection,
    pub bpc_bit: bool,
    pub parity_valid: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LtcBinaryFrame {
    bytes: [u8; LTC_BYTES_PER_FRAME],
}

impl LtcBinaryFrame {
    pub fn from_bits(bits: &[bool]) -> Result<Self, LtcSpecError> {
        if bits.len() != LTC_BITS_PER_FRAME {
            return Err(LtcSpecError::InvalidLength(
                "LTC 帧比特",
                LTC_BITS_PER_FRAME,
                bits.len(),
            ));
        }
        let mut frame = Self {
            bytes: [0u8; LTC_BYTES_PER_FRAME],
        };
        for (i, &bit) in bits.iter().enumerate() {
            frame.set_bit(i, bit);
        }
        Ok(frame)
    }

    pub fn from_bytes(bytes: [u8; LTC_BYTES_PER_FRAME]) -> Self {
        Self { bytes }
    }

    pub fn bit_at(&self, index: usize) -> bool {
        index < LTC_BITS_PER_FRAME && ((self.bytes[index / 8] >> (index % 8)) & 1) != 0
    }

    fn set_bit(&mut self, index: usize, value: bool) {
        if index < LTC_BITS_PER_FRAME {
            let mask = 1u8 << (index % 8);
            if value {
                self.bytes[index / 8] |= mask;
            } else {
                self.bytes[index / 8] &= !mask;
            }
        }
    }

    fn write_bcd(&mut self, start: usize, count: usize, val: u8) {
        for off in 0..count {
            self.set_bit(start + off, ((val >> off) & 1) != 0);
        }
    }

    fn read_bcd(&self, start: usize, count: usize) -> u8 {
        (0..count).fold(0u8, |acc, off| {
            if self.bit_at(start + off) {
                acc | (1u8 << off)
            } else {
                acc
            }
        })
    }

    pub fn verify_even_parity(&self) -> bool {
        self.bytes.iter().map(|b| b.count_ones()).sum::<u32>() % 2 == 0
    }

    pub fn sync_word_u16(&self) -> u16 {
        u16::from_le_bytes([self.bytes[8], self.bytes[9]])
    }

    pub fn reversed(&self) -> Self {
        let mut out = Self {
            bytes: [0u8; LTC_BYTES_PER_FRAME],
        };
        for i in 0..LTC_BITS_PER_FRAME {
            out.set_bit(i, self.bit_at(LTC_BITS_PER_FRAME - 1 - i));
        }
        out
    }

    pub fn encode(
        tc: SmpteTimecode,
        ub: LtcUserBits,
        mut flags: LtcFrameFlags,
    ) -> Result<Self, LtcSpecError> {
        let v = SmpteTimecode::new(tc.hours, tc.minutes, tc.seconds, tc.frames, tc.rate)?;
        flags.drop_frame = v.rate.is_drop_frame();
        let mut f = Self {
            bytes: [0u8; LTC_BYTES_PER_FRAME],
        };
        for (start, count, val) in [
            (0, 4, v.frames % 10),
            (8, 2, v.frames / 10),
            (16, 4, v.seconds % 10),
            (24, 3, v.seconds / 10),
            (32, 4, v.minutes % 10),
            (40, 3, v.minutes / 10),
            (48, 4, v.hours % 10),
            (56, 2, v.hours / 10),
        ] {
            f.write_bcd(start, count, val);
        }
        for (g, &off) in USER_BIT_OFFSETS.iter().enumerate() {
            f.write_bcd(off, 4, ub.nibble(g));
        }
        let (bgf0_b, bgf2_b, bpc_b) = if matches!(v.rate, SmpteFrameRate::Fps25) {
            (27, 43, 59)
        } else {
            (43, 59, 27)
        };
        for (idx, bit) in [
            (10, flags.drop_frame),
            (11, flags.color_frame),
            (58, flags.bgf1),
            (bgf0_b, flags.bgf0),
            (bgf2_b, flags.bgf2),
        ] {
            f.set_bit(idx, bit);
        }
        let sync = LTC_SYNC_WORD_FORWARD.to_le_bytes();
        f.bytes[8] = sync[0];
        f.bytes[9] = sync[1];
        f.set_bit(bpc_b, false);
        if !f.verify_even_parity() {
            f.set_bit(bpc_b, true);
        }
        Ok(f)
    }

    pub fn decode(&self, rate: SmpteFrameRate) -> Result<DecodedLtcFrame, LtcSpecError> {
        let raw_sync = self.sync_word_u16();
        let (c, direction) = if raw_sync == LTC_SYNC_WORD_FORWARD {
            (*self, PlaybackDirection::Forward)
        } else {
            let rev = self.reversed();
            if rev.sync_word_u16() == LTC_SYNC_WORD_FORWARD {
                (rev, PlaybackDirection::Reverse)
            } else {
                return Err(LtcSpecError::InvalidSyncWord(raw_sync));
            }
        };
        let frames = c.read_bcd(0, 4) + c.read_bcd(8, 2) * 10;
        let seconds = c.read_bcd(16, 4) + c.read_bcd(24, 3) * 10;
        let minutes = c.read_bcd(32, 4) + c.read_bcd(40, 3) * 10;
        let hours = c.read_bcd(48, 4) + c.read_bcd(56, 2) * 10;
        let mut nibbles = [0u8; 8];
        for (g, &off) in USER_BIT_OFFSETS.iter().enumerate() {
            nibbles[g] = c.read_bcd(off, 4);
        }
        let drop_frame = c.bit_at(10);
        let (bgf0_b, bgf2_b, bpc_b) = if matches!(rate, SmpteFrameRate::Fps25) {
            (27, 43, 59)
        } else {
            (43, 59, 27)
        };
        let eff_rate = if drop_frame
            && matches!(rate, SmpteFrameRate::Fps2997NonDrop | SmpteFrameRate::Fps30)
        {
            SmpteFrameRate::Fps2997Drop
        } else {
            rate
        };
        Ok(DecodedLtcFrame {
            timecode: SmpteTimecode::new(hours, minutes, seconds, frames, eff_rate)?,
            user_bits: LtcUserBits::from_nibbles(nibbles),
            flags: LtcFrameFlags {
                drop_frame,
                color_frame: c.bit_at(11),
                bgf0: c.bit_at(bgf0_b),
                bgf1: c.bit_at(58),
                bgf2: c.bit_at(bgf2_b),
            },
            direction,
            bpc_bit: c.bit_at(bpc_b),
            parity_valid: c.verify_even_parity(),
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct LtcGeneratorConfig {
    pub sample_rate_hz: u32,
    pub frame_rate: SmpteFrameRate,
    pub output_level_dbfs: f64,
    pub rise_time_us: f64,
    pub freewheel_on_stop: bool,
    pub default_user_bits: LtcUserBits,
}

impl LtcGeneratorConfig {
    pub fn standard(sr: u32, rate: SmpteFrameRate) -> Self {
        Self {
            sample_rate_hz: sr,
            frame_rate: rate,
            output_level_dbfs: -12.0,
            rise_time_us: 40.0,
            freewheel_on_stop: false,
            default_user_bits: LtcUserBits::zero(),
        }
    }

    pub fn validate(&self) -> Result<(), LtcSpecError> {
        check_sr(self.sample_rate_hz)?;
        check_f64("输出电平 dBFS", self.output_level_dbfs, -40.0, -1.0)?;
        check_f64("边缘上升时间 us", self.rise_time_us, 10.0, 100.0)
    }

    pub fn linear_amplitude(&self) -> f64 {
        10.0_f64.powf(self.output_level_dbfs / 20.0)
    }

    pub fn compliance_summary_zh(&self, chase: &ChaseConfig) -> Result<String, LtcSpecError> {
        self.validate()?;
        chase.validate()?;
        if self.frame_rate != chase.initial_rate {
            return Err(LtcSpecError::FrameRateMismatch(
                self.frame_rate,
                chase.initial_rate,
            ));
        }
        let spf = self.frame_rate.samples_per_frame(self.sample_rate_hz)?;
        let fw_ms =
            f64::from(chase.freewheel_max_frames) * self.frame_rate.frame_duration_us() / 1_000.0;
        Ok(format!(
            "SMPTE LTC 就绪：{} @ {} Hz，每帧 {:.2} 样本，飞轮 {:.1} ms",
            self.frame_rate.label_zh(),
            self.sample_rate_hz,
            spf,
            fw_ms
        ))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GeneratorRunState {
    Stopped,
    Running,
    PausedHold,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GeneratorRenderReport {
    pub samples_rendered: usize,
    pub frames_completed: u64,
    pub peak_amplitude: f32,
    pub dc_offset: f64,
    pub end_timecode: SmpteTimecode,
}

#[derive(Clone, Debug)]
pub struct LtcAudioGenerator {
    config: LtcGeneratorConfig,
    state: GeneratorRunState,
    current_tc: SmpteTimecode,
    user_bits: LtcUserBits,
    active_frame: LtcBinaryFrame,
    bit_index: usize,
    half_bit_phase: f64,
    in_second_half: bool,
    target_polarity: f64,
    current_level: f64,
    total_frames_emitted: u64,
}

impl LtcAudioGenerator {
    pub fn new(config: LtcGeneratorConfig) -> Result<Self, LtcSpecError> {
        config.validate()?;
        let tc = SmpteTimecode::zero(config.frame_rate);
        let active_frame = LtcBinaryFrame::encode(
            tc,
            config.default_user_bits,
            LtcFrameFlags::for_rate(config.frame_rate),
        )?;
        Ok(Self {
            user_bits: config.default_user_bits,
            config,
            state: GeneratorRunState::Stopped,
            current_tc: tc,
            active_frame,
            bit_index: 0,
            half_bit_phase: 0.0,
            in_second_half: false,
            target_polarity: 1.0,
            current_level: 1.0,
            total_frames_emitted: 0,
        })
    }

    fn reload_frame(&mut self) -> Result<(), LtcSpecError> {
        self.active_frame = LtcBinaryFrame::encode(
            self.current_tc,
            self.user_bits,
            LtcFrameFlags::for_rate(self.config.frame_rate),
        )?;
        Ok(())
    }

    pub fn start_at(&mut self, start_tc: SmpteTimecode) -> Result<(), LtcSpecError> {
        if start_tc.rate != self.config.frame_rate {
            return Err(LtcSpecError::FrameRateMismatch(
                self.config.frame_rate,
                start_tc.rate,
            ));
        }
        self.current_tc = start_tc;
        self.reload_frame()?;
        self.bit_index = 0;
        self.half_bit_phase = 0.0;
        self.in_second_half = false;
        self.target_polarity = 1.0;
        self.current_level = 1.0;
        self.state = GeneratorRunState::Running;
        Ok(())
    }

    pub fn stop(&mut self) {
        self.state = if self.config.freewheel_on_stop {
            GeneratorRunState::PausedHold
        } else {
            GeneratorRunState::Stopped
        };
    }

    pub fn set_user_bits(&mut self, ub: LtcUserBits) -> Result<(), LtcSpecError> {
        self.user_bits = ub;
        self.reload_frame()
    }

    pub fn state(&self) -> GeneratorRunState {
        self.state
    }

    pub fn current_timecode(&self) -> SmpteTimecode {
        self.current_tc
    }

    pub fn total_frames_emitted(&self) -> u64 {
        self.total_frames_emitted
    }

    pub fn render_samples(
        &mut self,
        out: &mut [f32],
    ) -> Result<GeneratorRenderReport, LtcSpecError> {
        if out.is_empty() {
            return Err(LtcSpecError::InvalidLength("音频输出缓冲区", 1, 0));
        }
        if matches!(self.state, GeneratorRunState::Stopped) {
            out.fill(0.0);
            return Ok(GeneratorRenderReport {
                samples_rendered: out.len(),
                frames_completed: 0,
                peak_amplitude: 0.0,
                dc_offset: 0.0,
                end_timecode: self.current_tc,
            });
        }
        let half_len = self
            .config
            .frame_rate
            .half_bit_samples(self.config.sample_rate_hz)?;
        let amp = self.config.linear_amplitude();
        let slew =
            2.0 / (self.config.rise_time_us * 1e-6 * self.config.sample_rate_hz as f64).max(1.0);
        let (mut completed, mut peak, mut sum) = (0u64, 0.0_f32, 0.0_f64);

        for sample in out.iter_mut() {
            let diff = self.target_polarity - self.current_level;
            self.current_level = if diff.abs() <= slew {
                self.target_polarity
            } else {
                self.current_level + slew * diff.signum()
            };
            let val = (self.current_level * amp) as f32;
            *sample = val;
            peak = peak.max(val.abs());
            sum += f64::from(val);
            self.half_bit_phase += 1.0;
            if self.half_bit_phase >= half_len {
                self.half_bit_phase -= half_len;
                if !self.in_second_half {
                    self.in_second_half = true;
                    if self.active_frame.bit_at(self.bit_index) {
                        self.target_polarity = -self.target_polarity;
                    }
                } else {
                    self.in_second_half = false;
                    self.target_polarity = -self.target_polarity;
                    self.bit_index += 1;
                    if self.bit_index >= LTC_BITS_PER_FRAME {
                        self.bit_index = 0;
                        completed += 1;
                        self.total_frames_emitted += 1;
                        if matches!(self.state, GeneratorRunState::Running) {
                            self.current_tc = self.current_tc.advance_frames(1)?;
                        }
                        self.reload_frame()?;
                    }
                }
            }
        }
        Ok(GeneratorRenderReport {
            samples_rendered: out.len(),
            frames_completed: completed,
            peak_amplitude: peak,
            dc_offset: sum / out.len() as f64,
            end_timecode: self.current_tc,
        })
    }

    pub fn render_frames(&mut self, count: usize) -> Result<Vec<f32>, LtcSpecError> {
        let spf = self
            .config
            .frame_rate
            .samples_per_frame(self.config.sample_rate_hz)?;
        let mut buf = vec![0.0_f32; (spf * count as f64).ceil() as usize];
        self.render_samples(&mut buf)?;
        Ok(buf)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DecoderConfig {
    pub sample_rate_hz: u32,
    pub hysteresis_threshold: f32,
    pub min_signal_rms_dbfs: f64,
    pub speed_tolerance_ratio: f64,
    pub fallback_rate: SmpteFrameRate,
}

impl DecoderConfig {
    pub fn standard(sr: u32, fallback_rate: SmpteFrameRate) -> Self {
        Self {
            sample_rate_hz: sr,
            hysteresis_threshold: 0.025,
            min_signal_rms_dbfs: -48.0,
            speed_tolerance_ratio: 0.25,
            fallback_rate,
        }
    }

    pub fn validate(&self) -> Result<(), LtcSpecError> {
        check_sr(self.sample_rate_hz)?;
        check_f64(
            "施密特滞回阈值",
            f64::from(self.hysteresis_threshold),
            0.001,
            0.499,
        )?;
        check_f64("静音门限 dBFS", self.min_signal_rms_dbfs, -90.0, -6.0)?;
        check_f64("变速容差", self.speed_tolerance_ratio, 0.02, 0.50)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DecodedFrameEvent {
    pub frame: DecodedLtcFrame,
    pub frame_end_sample: u64,
    pub frame_duration_samples: f64,
    pub observed_speed_ratio: f64,
    pub signal_rms_dbfs: f64,
}

#[derive(Clone, Debug)]
pub struct LtcAudioDecoder {
    config: DecoderConfig,
    schmitt_state: Option<bool>,
    last_edge_sample: Option<u64>,
    half_bit_estimate: f64,
    pending_first_half: bool,
    bit_window: Vec<bool>,
    last_sync_sample: Option<u64>,
    signal_present: bool,
}

impl LtcAudioDecoder {
    pub fn new(config: DecoderConfig) -> Result<Self, LtcSpecError> {
        config.validate()?;
        let half_bit = config
            .fallback_rate
            .half_bit_samples(config.sample_rate_hz)?;
        Ok(Self {
            config,
            schmitt_state: None,
            last_edge_sample: None,
            half_bit_estimate: half_bit,
            pending_first_half: false,
            bit_window: Vec::with_capacity(LTC_BITS_PER_FRAME),
            last_sync_sample: None,
            signal_present: false,
        })
    }

    pub fn signal_present(&self) -> bool {
        self.signal_present
    }

    pub fn reset(&mut self) {
        self.schmitt_state = None;
        self.last_edge_sample = None;
        self.pending_first_half = false;
        self.bit_window.clear();
        self.last_sync_sample = None;
        self.signal_present = false;
    }

    pub fn feed_samples(
        &mut self,
        samples: &[f32],
        block_start: u64,
    ) -> Result<Vec<DecodedFrameEvent>, LtcSpecError> {
        if samples.is_empty() {
            return Ok(Vec::new());
        }
        let energy: f64 = samples
            .iter()
            .filter(|s| s.is_finite())
            .map(|&s| f64::from(s) * f64::from(s))
            .sum();
        let rms = (energy / samples.len() as f64).sqrt();
        let rms_dbfs = if rms <= 1e-6 {
            -120.0
        } else {
            20.0 * rms.log10()
        };
        self.signal_present = rms_dbfs >= self.config.min_signal_rms_dbfs;
        if !self.signal_present {
            self.pending_first_half = false;
            return Ok(Vec::new());
        }

        let mut events = Vec::new();
        let th = self.config.hysteresis_threshold;
        let nom = self
            .config
            .fallback_rate
            .half_bit_samples(self.config.sample_rate_hz)?;
        let (lo, hi) = (
            nom * (1.0 - self.config.speed_tolerance_ratio),
            nom * (1.0 + self.config.speed_tolerance_ratio),
        );

        for (i, &raw) in samples.iter().enumerate() {
            let s = if raw.is_finite() { raw } else { 0.0 };
            let pos = block_start + i as u64;
            match self.schmitt_state {
                None => {
                    if s.abs() >= th {
                        self.schmitt_state = Some(s >= th);
                        self.last_edge_sample = Some(pos);
                    }
                    continue;
                }
                Some(high) if (high && s <= -th) || (!high && s >= th) => {
                    self.schmitt_state = Some(!high);
                }
                Some(_) => continue,
            }
            if let Some(prev) = self.last_edge_sample {
                let dt = (pos.saturating_sub(prev)) as f64;
                if dt < lo * 0.5 || dt > hi * 2.6 {
                    self.pending_first_half = false;
                } else if dt < self.half_bit_estimate * 1.48 {
                    self.half_bit_estimate = self.half_bit_estimate * 0.9 + dt.clamp(lo, hi) * 0.1;
                    if self.pending_first_half {
                        self.pending_first_half = false;
                        self.push_bit(true, pos, rms_dbfs, &mut events)?;
                    } else {
                        self.pending_first_half = true;
                    }
                } else {
                    self.half_bit_estimate =
                        self.half_bit_estimate * 0.9 + (dt * 0.5).clamp(lo, hi) * 0.1;
                    self.pending_first_half = false;
                    self.push_bit(false, pos, rms_dbfs, &mut events)?;
                }
            }
            self.last_edge_sample = Some(pos);
        }
        Ok(events)
    }

    fn push_bit(
        &mut self,
        bit: bool,
        pos: u64,
        rms_dbfs: f64,
        events: &mut Vec<DecodedFrameEvent>,
    ) -> Result<(), LtcSpecError> {
        if self.bit_window.len() == LTC_BITS_PER_FRAME {
            self.bit_window.remove(0);
        }
        self.bit_window.push(bit);
        if self.bit_window.len() < LTC_BITS_PER_FRAME {
            return Ok(());
        }
        let tail = (0..16).fold(0u16, |acc, i| {
            if self.bit_window[64 + i] {
                acc | (1u16 << i)
            } else {
                acc
            }
        });
        if tail != LTC_SYNC_WORD_FORWARD && tail != LTC_SYNC_WORD_REVERSE {
            return Ok(());
        }
        let binary = LtcBinaryFrame::from_bits(&self.bit_window)?;
        if let Ok(decoded) = binary.decode(self.config.fallback_rate) {
            let nom_spf = decoded
                .timecode
                .rate
                .samples_per_frame(self.config.sample_rate_hz)?;
            let dur = match self.last_sync_sample {
                Some(prev) if pos > prev => (pos - prev) as f64,
                _ => nom_spf,
            };
            self.last_sync_sample = Some(pos);
            events.push(DecodedFrameEvent {
                frame: decoded,
                frame_end_sample: pos,
                frame_duration_samples: dur,
                observed_speed_ratio: if dur > 0.0 { nom_spf / dur } else { 1.0 },
                signal_rms_dbfs: rms_dbfs,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct FrameRateLockConfig {
    pub sample_rate_hz: u32,
    pub confirm_frames: u32,
    pub strict_lock: bool,
}

impl FrameRateLockConfig {
    pub fn standard(sr: u32) -> Self {
        Self {
            sample_rate_hz: sr,
            confirm_frames: 4,
            strict_lock: true,
        }
    }

    pub fn validate(&self) -> Result<(), LtcSpecError> {
        check_sr(self.sample_rate_hz)?;
        check_u32("帧率确认帧数", self.confirm_frames, 1, 30)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameRateLockState {
    Unlocked,
    Detecting {
        candidate: SmpteFrameRate,
        consecutive_matches: u32,
    },
    Locked {
        rate: SmpteFrameRate,
        locked_at_sample: u64,
    },
    Conflict {
        locked_rate: SmpteFrameRate,
        observed_rate: SmpteFrameRate,
        mismatch_count: u32,
    },
}

#[derive(Clone, Debug)]
pub struct FrameRateLocker {
    config: FrameRateLockConfig,
    state: FrameRateLockState,
    max_frame_num: u8,
    observed_rates_history: BTreeSet<SmpteFrameRate>,
}

impl FrameRateLocker {
    pub fn new(config: FrameRateLockConfig) -> Result<Self, LtcSpecError> {
        config.validate()?;
        Ok(Self {
            config,
            state: FrameRateLockState::Unlocked,
            max_frame_num: 0,
            observed_rates_history: BTreeSet::new(),
        })
    }

    pub fn state(&self) -> FrameRateLockState {
        self.state
    }

    pub fn observed_rates(&self) -> &BTreeSet<SmpteFrameRate> {
        &self.observed_rates_history
    }

    pub fn locked_rate(&self) -> Option<SmpteFrameRate> {
        match self.state {
            FrameRateLockState::Locked { rate, .. } => Some(rate),
            FrameRateLockState::Conflict { locked_rate, .. } => Some(locked_rate),
            _ => None,
        }
    }

    pub fn force_rate(&mut self, rate: SmpteFrameRate, at: u64) {
        self.observed_rates_history.insert(rate);
        self.state = FrameRateLockState::Locked {
            rate,
            locked_at_sample: at,
        };
    }

    pub fn unlock(&mut self) {
        self.state = FrameRateLockState::Unlocked;
        self.max_frame_num = 0;
    }

    pub fn infer_candidate(
        &self,
        frame_dur: f64,
        drop_flag: bool,
        frame_num: u8,
    ) -> Result<SmpteFrameRate, LtcSpecError> {
        if drop_flag {
            return Ok(SmpteFrameRate::Fps2997Drop);
        }
        let mut best = (SmpteFrameRate::Fps30, f64::INFINITY);
        for c in SmpteFrameRate::all_rates() {
            if c.is_drop_frame() || frame_num >= c.nominal_fps() {
                continue;
            }
            let spf = c.samples_per_frame(self.config.sample_rate_hz)?;
            let err = ((frame_dur - spf) / spf).abs();
            if err < best.1 {
                best = (c, err);
            }
        }
        Ok(best.0)
    }

    pub fn observe_frame(
        &mut self,
        ev: &DecodedFrameEvent,
    ) -> Result<FrameRateLockState, LtcSpecError> {
        self.max_frame_num = self.max_frame_num.max(ev.frame.timecode.frames);
        let inf = self.infer_candidate(
            ev.frame_duration_samples,
            ev.frame.flags.drop_frame,
            self.max_frame_num,
        )?;
        self.observed_rates_history.insert(inf);
        let at = ev.frame_end_sample;
        let detect = |n| FrameRateLockState::Detecting {
            candidate: inf,
            consecutive_matches: n,
        };
        let lock = |r| FrameRateLockState::Locked {
            rate: r,
            locked_at_sample: at,
        };
        self.state = match self.state {
            FrameRateLockState::Unlocked => {
                if self.config.confirm_frames <= 1 {
                    lock(inf)
                } else {
                    detect(1)
                }
            }
            FrameRateLockState::Detecting {
                candidate,
                consecutive_matches,
            } if candidate == inf => {
                if consecutive_matches + 1 >= self.config.confirm_frames {
                    lock(inf)
                } else {
                    detect(consecutive_matches + 1)
                }
            }
            FrameRateLockState::Detecting { .. } => detect(1),
            FrameRateLockState::Locked { rate, .. } if inf == rate => self.state,
            FrameRateLockState::Locked { rate, .. } if self.config.strict_lock => {
                FrameRateLockState::Conflict {
                    locked_rate: rate,
                    observed_rate: inf,
                    mismatch_count: 1,
                }
            }
            FrameRateLockState::Locked { .. } => detect(1),
            FrameRateLockState::Conflict { locked_rate, .. } if inf == locked_rate => {
                lock(locked_rate)
            }
            FrameRateLockState::Conflict {
                locked_rate,
                mismatch_count,
                ..
            } => FrameRateLockState::Conflict {
                locked_rate,
                observed_rate: inf,
                mismatch_count: mismatch_count.saturating_add(1),
            },
        };
        Ok(self.state)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ChaseConfig {
    pub sample_rate_hz: u32,
    pub initial_rate: SmpteFrameRate,
    pub acquire_consecutive_frames: u32,
    pub freewheel_max_frames: u32,
    pub jam_sync_permanent_freewheel: bool,
    pub pll_proportional_gain: f64,
    pub pll_integral_gain: f64,
    pub max_varispeed_ppm: f64,
    pub hard_relock_jump_frames: u32,
    pub offset_frames: i64,
}

impl ChaseConfig {
    pub fn standard(sr: u32, initial_rate: SmpteFrameRate) -> Self {
        Self {
            sample_rate_hz: sr,
            initial_rate,
            acquire_consecutive_frames: 3,
            freewheel_max_frames: 16,
            jam_sync_permanent_freewheel: false,
            pll_proportional_gain: 0.08,
            pll_integral_gain: 0.005,
            max_varispeed_ppm: 5_000.0,
            hard_relock_jump_frames: 2,
            offset_frames: 0,
        }
    }

    pub fn validate(&self) -> Result<(), LtcSpecError> {
        check_sr(self.sample_rate_hz)?;
        check_u32("起锁连续帧数", self.acquire_consecutive_frames, 1, 30)?;
        check_u32(
            "飞轮最大帧数",
            self.freewheel_max_frames,
            1,
            MAX_FREEWHEEL_FRAMES,
        )?;
        check_f64("锁相环比例增益", self.pll_proportional_gain, 0.001, 1.0)?;
        check_f64("锁相环积分增益", self.pll_integral_gain, 0.0, 0.5)?;
        check_f64("最大变速牵引 ppm", self.max_varispeed_ppm, 50.0, 100_000.0)?;
        check_u32("硬重定位跳变门限", self.hard_relock_jump_frames, 1, 600)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChaseState {
    Idle,
    Acquiring {
        matched_frames: u32,
    },
    Locked,
    Freewheeling {
        lost_frames: u32,
        remaining_budget: u32,
    },
    DropoutHold,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChaseTransition {
    NoChange,
    AcquiredLock,
    HardJumpRelock,
    EnteredFreewheel,
    RecoveredFromFreewheel,
    FreewheelExhausted,
    RateConflictIgnored,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ChaseAuditRecord {
    pub sample_position: u64,
    pub transition: ChaseTransition,
    pub output_timecode: SmpteTimecode,
    pub message_zh: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ChaseStepOutput {
    pub state: ChaseState,
    pub transition: ChaseTransition,
    pub output_timecode: SmpteTimecode,
    pub varispeed_ppm: f64,
    pub freewheel_active: bool,
    pub total_dropouts: u64,
}

#[derive(Clone, Debug)]
pub struct LtcChaseEngine {
    config: ChaseConfig,
    state: ChaseState,
    output_tc: SmpteTimecode,
    last_input_tc: Option<SmpteTimecode>,
    last_update_sample: Option<u64>,
    pll_integrator_ppm: f64,
    current_varispeed_ppm: f64,
    total_dropouts: u64,
    transition_counts: BTreeMap<ChaseTransition, u64>,
    audit_log: Vec<ChaseAuditRecord>,
}

impl LtcChaseEngine {
    pub fn new(config: ChaseConfig) -> Result<Self, LtcSpecError> {
        config.validate()?;
        let tc = SmpteTimecode::zero(config.initial_rate);
        Ok(Self {
            config,
            state: ChaseState::Idle,
            output_tc: tc,
            last_input_tc: None,
            last_update_sample: None,
            pll_integrator_ppm: 0.0,
            current_varispeed_ppm: 0.0,
            total_dropouts: 0,
            transition_counts: BTreeMap::new(),
            audit_log: Vec::new(),
        })
    }

    pub fn state(&self) -> ChaseState {
        self.state
    }

    pub fn current_varispeed_ppm(&self) -> f64 {
        self.current_varispeed_ppm
    }

    pub fn total_dropouts(&self) -> u64 {
        self.total_dropouts
    }

    pub fn transition_counts(&self) -> &BTreeMap<ChaseTransition, u64> {
        &self.transition_counts
    }

    pub fn audit_log(&self) -> &[ChaseAuditRecord] {
        &self.audit_log
    }

    fn step_output(&self, transition: ChaseTransition) -> ChaseStepOutput {
        ChaseStepOutput {
            state: self.state,
            transition,
            output_timecode: self.output_tc,
            varispeed_ppm: self.current_varispeed_ppm,
            freewheel_active: matches!(self.state, ChaseState::Freewheeling { .. }),
            total_dropouts: self.total_dropouts,
        }
    }

    fn record(&mut self, pos: u64, transition: ChaseTransition, msg: String) {
        *self.transition_counts.entry(transition).or_insert(0) += 1;
        if self.audit_log.len() >= MAX_AUDIT_RECORDS {
            self.audit_log.remove(0);
        }
        self.audit_log.push(ChaseAuditRecord {
            sample_position: pos,
            transition,
            output_timecode: self.output_tc,
            message_zh: msg,
        });
    }

    fn reset_pll(&mut self, tc: SmpteTimecode) {
        self.output_tc = tc;
        self.pll_integrator_ppm = 0.0;
        self.current_varispeed_ppm = 0.0;
    }

    pub fn on_decoded_frame(
        &mut self,
        ev: &DecodedFrameEvent,
    ) -> Result<ChaseStepOutput, LtcSpecError> {
        let incoming = ev.frame.timecode;
        let pos = ev.frame_end_sample;
        if incoming.rate != self.config.initial_rate {
            self.record(
                pos,
                ChaseTransition::RateConflictIgnored,
                format!("忽略帧率冲突：{}", incoming.rate.label_zh()),
            );
            return Ok(self.step_output(ChaseTransition::RateConflictIgnored));
        }
        let target = if self.config.offset_frames == 0 {
            incoming
        } else {
            incoming.advance_frames(self.config.offset_frames)?
        };
        let spf = incoming
            .rate
            .samples_per_frame(self.config.sample_rate_hz)?;
        let mut tr = ChaseTransition::NoChange;

        match self.state {
            ChaseState::Idle | ChaseState::DropoutHold => {
                self.reset_pll(target);
                if self.config.acquire_consecutive_frames <= 1 {
                    self.state = ChaseState::Locked;
                    tr = ChaseTransition::AcquiredLock;
                    self.record(pos, tr, format!("单帧起锁 {}", target.format_standard()));
                } else {
                    self.state = ChaseState::Acquiring { matched_frames: 1 };
                }
            }
            ChaseState::Acquiring { matched_frames } => {
                let seq = matches!(self.last_input_tc, Some(p) if incoming.diff_frames(p)? == 1);
                self.output_tc = target;
                let next = if seq { matched_frames + 1 } else { 1 };
                if seq && next >= self.config.acquire_consecutive_frames {
                    self.state = ChaseState::Locked;
                    tr = ChaseTransition::AcquiredLock;
                    self.record(pos, tr, format!("连续起锁 {}", target.format_standard()));
                } else {
                    self.state = ChaseState::Acquiring {
                        matched_frames: next,
                    };
                }
            }
            ChaseState::Locked | ChaseState::Freewheeling { .. } => {
                let was_fw = matches!(self.state, ChaseState::Freewheeling { .. });
                let jump = target.diff_frames(self.output_tc.advance_frames(1)?)?;
                if jump.unsigned_abs() > u64::from(self.config.hard_relock_jump_frames) {
                    self.reset_pll(target);
                    self.state = ChaseState::Locked;
                    tr = ChaseTransition::HardJumpRelock;
                    self.record(pos, tr, format!("硬重定位 {}", target.format_standard()));
                } else {
                    let elapsed = match self.last_update_sample {
                        Some(p) if pos > p => (pos - p) as f64,
                        _ => spf,
                    };
                    let err_ppm = (((spf - elapsed) + jump as f64 * spf) / spf) * 1_000_000.0;
                    let cap = self.config.max_varispeed_ppm;
                    self.pll_integrator_ppm = (self.pll_integrator_ppm
                        + err_ppm * self.config.pll_integral_gain)
                        .clamp(-cap, cap);
                    self.current_varispeed_ppm = (err_ppm * self.config.pll_proportional_gain
                        + self.pll_integrator_ppm)
                        .clamp(-cap, cap);
                    self.output_tc = target;
                    self.state = ChaseState::Locked;
                    if was_fw {
                        tr = ChaseTransition::RecoveredFromFreewheel;
                        self.record(
                            pos,
                            tr,
                            format!("飞轮回归锁定 {}", target.format_standard()),
                        );
                    }
                }
            }
        }
        self.last_input_tc = Some(incoming);
        self.last_update_sample = Some(pos);
        Ok(self.step_output(tr))
    }

    pub fn on_frame_missed(&mut self, pos: u64) -> Result<ChaseStepOutput, LtcSpecError> {
        let tr = match self.state {
            ChaseState::Idle | ChaseState::DropoutHold => ChaseTransition::NoChange,
            ChaseState::Acquiring { .. } => {
                self.state = ChaseState::Idle;
                self.last_input_tc = None;
                ChaseTransition::NoChange
            }
            ChaseState::Locked => {
                self.total_dropouts += 1;
                self.step_freewheel(pos, 1, self.config.freewheel_max_frames)?
            }
            ChaseState::Freewheeling {
                lost_frames,
                remaining_budget,
            } => self.step_freewheel(pos, lost_frames.saturating_add(1), remaining_budget)?,
        };
        Ok(self.step_output(tr))
    }

    fn step_freewheel(
        &mut self,
        pos: u64,
        lost: u32,
        budget_before: u32,
    ) -> Result<ChaseTransition, LtcSpecError> {
        self.output_tc = self.output_tc.advance_frames(1)?;
        self.last_update_sample = Some(pos);
        let rem = if self.config.jam_sync_permanent_freewheel {
            self.config.freewheel_max_frames
        } else {
            budget_before.saturating_sub(1)
        };
        if !self.config.jam_sync_permanent_freewheel && rem == 0 {
            self.state = ChaseState::DropoutHold;
            self.record(
                pos,
                ChaseTransition::FreewheelExhausted,
                format!("丢包 {lost} 帧，飞轮耗尽"),
            );
            return Ok(ChaseTransition::FreewheelExhausted);
        }
        self.state = ChaseState::Freewheeling {
            lost_frames: lost,
            remaining_budget: rem,
        };
        if lost == 1 {
            self.record(
                pos,
                ChaseTransition::EnteredFreewheel,
                "检测到丢包，启动飞轮滑行".to_string(),
            );
            Ok(ChaseTransition::EnteredFreewheel)
        } else {
            Ok(ChaseTransition::NoChange)
        }
    }
}

#[cfg(test)]
mod tests;
