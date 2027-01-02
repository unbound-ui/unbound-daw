use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const RESOURCE_HEADER_LEN: usize = 16;
const RESOURCE_MAP_FIXED_LEN: usize = 28;
const TYPE_LIST_ENTRY_LEN: usize = 8;
const REF_LIST_ENTRY_LEN: usize = 12;
const DDRL_HEADER_MIN_LEN: usize = 14;
const DDRL_ENTRY_MIN_LEN: usize = 56;
const DDRL_NAME_FIELD_LEN: usize = 32;
const APPLE_DOUBLE_MAGIC: u32 = 0x0005_1607;
const APPLE_DOUBLE_VERSION: u32 = 0x0002_0000;
const APPLE_DOUBLE_HEADER_LEN: usize = 26;
const APPLE_DOUBLE_ENTRY_LEN: usize = 12;
const APPLE_DOUBLE_RESOURCE_FORK_ID: u32 = 2;
const FOURCC_STR: [u8; 4] = *b"STR ";
const FOURCC_DDRL: [u8; 4] = *b"ddRL";
const FOURCC_MARK: [u8; 4] = *b"MARK";
const STR_ID_SAMPLE_SIZE: i16 = 1000;
const STR_ID_SAMPLE_RATE: i16 = 1001;
const STR_ID_CHANNELS: i16 = 1002;
const DDRL_ID_DEFAULT: i16 = 1000;
const MARK_ID_DEFAULT: i16 = 1000;
const MARK_ENTRY_LEN: usize = 40;
const Q32_SCALE: u64 = 1_u64 << 32;
const Q32_SCALE_U128: u128 = 1_u128 << 32;
const Q16_SCALE: u64 = 1_u64 << 16;
const MAX_SAMPLE_RATE_HZ: u32 = 768_000;
const MAX_CHANNELS: u16 = 64;
const NANOS_PER_SEC: u128 = 1_000_000_000;
const FLAG_LOCKED: u32 = 1 << 0;
const FLAG_LOOPED: u32 = 1 << 1;
const FLAG_MUTED: u32 = 1 << 2;
const FLAG_STEREO_LINKED: u32 = 1 << 3;
const FLAG_PING_PONG: u32 = 1 << 4;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sd2Error {
    BufferTooShort {
        context: &'static str,
        needed: usize,
        actual: usize,
    },
    InvalidResourceForkHeader {
        reason: String,
    },
    InvalidResourceMap {
        reason: String,
    },
    InvalidAppleDouble {
        reason: String,
    },
    ResourceForkEntryMissing,
    MissingRequiredParameter {
        name: &'static str,
    },
    InvalidSampleSize {
        bytes_per_sample: u8,
    },
    InvalidChannelCount {
        channels: u16,
    },
    InvalidSampleRate {
        raw: String,
        reason: &'static str,
    },
    InvalidPascalString {
        context: &'static str,
    },
    InvalidRegionList {
        reason: String,
    },
    InvalidMarkerList {
        reason: String,
    },
    DuplicateRegionId {
        region_id: u32,
    },
    DuplicateMarkerId {
        marker_id: u32,
    },
    ArithmeticOverflow {
        context: &'static str,
    },
}

impl fmt::Display for Sd2Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BufferTooShort {
                context,
                needed,
                actual,
            } => write!(
                f,
                "缓冲区长度不足（{context}）：至少需要 {needed} 字节，实际仅有 {actual} 字节"
            ),
            Self::InvalidResourceForkHeader { reason } => {
                write!(f, "资源分支头无效：{reason}")
            }
            Self::InvalidResourceMap { reason } => {
                write!(f, "资源映射表无效：{reason}")
            }
            Self::InvalidAppleDouble { reason } => {
                write!(f, "AppleDouble 容器格式无效：{reason}")
            }
            Self::ResourceForkEntryMissing => {
                write!(f, "AppleDouble 容器中未找到资源分支条目（ID=2）")
            }
            Self::MissingRequiredParameter { name } => {
                write!(f, "缺少必需的 SD2 音频参数资源：{name}")
            }
            Self::InvalidSampleSize { bytes_per_sample } => {
                write!(
                    f,
                    "不支持的采样位宽字节数：{bytes_per_sample}，仅支持 1、2、3 或 4 字节"
                )
            }
            Self::InvalidChannelCount { channels } => {
                write!(
                    f,
                    "不支持的声道数：{channels}，允许范围为 1 至 {MAX_CHANNELS}"
                )
            }
            Self::InvalidSampleRate { raw, reason } => {
                write!(f, "采样率解析失败（原始值 '{raw}'）：{reason}")
            }
            Self::InvalidPascalString { context } => {
                write!(f, "Pascal 字符串格式无效：{context}")
            }
            Self::InvalidRegionList { reason } => {
                write!(f, "区域列表资源 ddRL 无效：{reason}")
            }
            Self::InvalidMarkerList { reason } => {
                write!(f, "标记列表资源 MARK 无效：{reason}")
            }
            Self::DuplicateRegionId { region_id } => {
                write!(f, "检测到重复的区域 ID：{region_id}")
            }
            Self::DuplicateMarkerId { marker_id } => {
                write!(f, "检测到重复的标记 ID：{marker_id}")
            }
            Self::ArithmeticOverflow { context } => {
                write!(f, "整数运算溢出：{context}")
            }
        }
    }
}

impl std::error::Error for Sd2Error {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FourCc(pub [u8; 4]);

impl FourCc {
    pub fn as_bytes(&self) -> &[u8; 4] {
        &self.0
    }

    pub fn display_ascii(&self) -> String {
        let mut out = String::with_capacity(4);
        for byte in self.0 {
            if byte.is_ascii_graphic() || byte == b' ' {
                out.push(char::from(byte));
            } else {
                out.push('?');
            }
        }
        out
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FixedSampleRate {
    raw_q32_32: u64,
}

impl FixedSampleRate {
    pub fn from_q32_32(raw_q32_32: u64) -> Result<Self, Sd2Error> {
        let integer_hz = raw_q32_32 >> 32;
        if raw_q32_32 == 0 || integer_hz > u64::from(MAX_SAMPLE_RATE_HZ) {
            return Err(Sd2Error::InvalidSampleRate {
                raw: raw_q32_32.to_string(),
                reason: "定点采样率必须大于 0 且不超过 768000 Hz",
            });
        }
        if integer_hz == u64::from(MAX_SAMPLE_RATE_HZ) && (raw_q32_32 & 0xFFFF_FFFF) != 0 {
            return Err(Sd2Error::InvalidSampleRate {
                raw: raw_q32_32.to_string(),
                reason: "定点采样率超出上限 768000 Hz",
            });
        }
        Ok(Self { raw_q32_32 })
    }

    pub fn from_integer_hz(hz: u32) -> Result<Self, Sd2Error> {
        if hz == 0 || hz > MAX_SAMPLE_RATE_HZ {
            return Err(Sd2Error::InvalidSampleRate {
                raw: hz.to_string(),
                reason: "采样率必须位于 1 Hz 至 768000 Hz 之间",
            });
        }
        Ok(Self {
            raw_q32_32: u64::from(hz) << 32,
        })
    }

    pub fn from_q16_16(raw_q16_16: u32) -> Result<Self, Sd2Error> {
        if raw_q16_16 == 0 {
            return Err(Sd2Error::InvalidSampleRate {
                raw: raw_q16_16.to_string(),
                reason: "Q16.16 采样率不能为 0",
            });
        }
        let raw_q32_32 = u64::from(raw_q16_16) << 16;
        Self::from_q32_32(raw_q32_32)
    }

    pub fn parse_decimal_ascii(input: &str) -> Result<Self, Sd2Error> {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return Err(Sd2Error::InvalidSampleRate {
                raw: input.to_string(),
                reason: "采样率字符串为空",
            });
        }
        if trimmed.starts_with('-') || trimmed.starts_with('+') {
            return Err(Sd2Error::InvalidSampleRate {
                raw: input.to_string(),
                reason: "采样率字符串不允许包含符号位",
            });
        }
        let mut parts = trimmed.split('.');
        let int_str = parts.next().unwrap_or("");
        let frac_str = parts.next();
        if parts.next().is_some() {
            return Err(Sd2Error::InvalidSampleRate {
                raw: input.to_string(),
                reason: "采样率字符串包含多个小数点",
            });
        }
        if int_str.is_empty() || !int_str.bytes().all(|b| b.is_ascii_digit()) {
            return Err(Sd2Error::InvalidSampleRate {
                raw: input.to_string(),
                reason: "采样率整数部分必须是纯 ASCII 数字",
            });
        }
        let integer_hz = int_str
            .parse::<u32>()
            .map_err(|_| Sd2Error::InvalidSampleRate {
                raw: input.to_string(),
                reason: "采样率整数部分超出范围",
            })?;
        let mut frac_q32: u64 = 0;
        if let Some(frac_digits) = frac_str {
            if frac_digits.is_empty() || !frac_digits.bytes().all(|b| b.is_ascii_digit()) {
                return Err(Sd2Error::InvalidSampleRate {
                    raw: input.to_string(),
                    reason: "采样率小数部分必须是纯 ASCII 数字",
                });
            }
            let capped_len = frac_digits.len().min(12);
            let mut numerator: u128 = 0;
            let mut denominator: u128 = 1;
            for byte in frac_digits.bytes().take(capped_len) {
                let digit = u128::from(byte - b'0');
                numerator = numerator
                    .checked_mul(10)
                    .and_then(|v| v.checked_add(digit))
                    .ok_or(Sd2Error::ArithmeticOverflow {
                        context: "采样率小数分子计算",
                    })?;
                denominator = denominator
                    .checked_mul(10)
                    .ok_or(Sd2Error::ArithmeticOverflow {
                        context: "采样率小数分母计算",
                    })?;
            }
            let scaled =
                numerator
                    .checked_mul(Q32_SCALE_U128)
                    .ok_or(Sd2Error::ArithmeticOverflow {
                        context: "采样率小数定标",
                    })?;
            let rounded = (scaled + denominator / 2) / denominator;
            if rounded >= Q32_SCALE_U128 {
                let carried_int =
                    integer_hz
                        .checked_add(1)
                        .ok_or(Sd2Error::ArithmeticOverflow {
                            context: "采样率小数进位",
                        })?;
                return Self::from_integer_hz(carried_int);
            }
            frac_q32 = rounded as u64;
        }
        let raw_q32_32 = (u64::from(integer_hz) << 32) | frac_q32;
        Self::from_q32_32(raw_q32_32)
    }

    pub fn raw_q32_32(self) -> u64 {
        self.raw_q32_32
    }

    pub fn integer_hz(self) -> u32 {
        (self.raw_q32_32 >> 32) as u32
    }

    pub fn fraction_q32(self) -> u32 {
        (self.raw_q32_32 & 0xFFFF_FFFF) as u32
    }

    pub fn to_q16_16_rounded(self) -> Option<u32> {
        let integer_hz = u64::from(self.integer_hz());
        if integer_hz > u64::from(u16::MAX) {
            return None;
        }
        let frac_rounded = (u64::from(self.fraction_q32()) + (Q16_SCALE / 2)) >> 16;
        let total = (integer_hz << 16).checked_add(frac_rounded)?;
        if total > u64::from(u32::MAX) {
            return None;
        }
        Some(total as u32)
    }

    pub fn to_f64(self) -> f64 {
        (self.raw_q32_32 as f64) / (Q32_SCALE as f64)
    }

    pub fn frames_to_duration_ns(self, frames: u64) -> Result<u64, Sd2Error> {
        let numerator = u128::from(frames)
            .checked_mul(NANOS_PER_SEC)
            .and_then(|v| v.checked_mul(Q32_SCALE_U128))
            .ok_or(Sd2Error::ArithmeticOverflow {
                context: "帧数转纳秒分子计算",
            })?;
        let denom = u128::from(self.raw_q32_32);
        let ns = (numerator + denom / 2) / denom;
        if ns > u128::from(u64::MAX) {
            return Err(Sd2Error::ArithmeticOverflow {
                context: "帧数转纳秒结果超出 u64",
            });
        }
        Ok(ns as u64)
    }

    pub fn format_decimal(self, precision: usize) -> String {
        let int_part = self.integer_hz();
        if precision == 0 {
            return int_part.to_string();
        }
        let clamped = precision.min(9);
        let mut frac = u128::from(self.fraction_q32());
        let mut digits = String::with_capacity(clamped);
        for _ in 0..clamped {
            frac *= 10;
            let digit = (frac >> 32) as u8;
            digits.push(char::from(b'0' + digit));
            frac &= 0xFFFF_FFFF;
        }
        format!("{int_part}.{digits}")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Sd2SampleFormat {
    pub bytes_per_sample: u8,
    pub channels: u16,
    pub sample_rate: FixedSampleRate,
}

impl Sd2SampleFormat {
    pub fn new(
        bytes_per_sample: u8,
        channels: u16,
        sample_rate: FixedSampleRate,
    ) -> Result<Self, Sd2Error> {
        if !matches!(bytes_per_sample, 1 | 2 | 3 | 4) {
            return Err(Sd2Error::InvalidSampleSize { bytes_per_sample });
        }
        if channels == 0 || channels > MAX_CHANNELS {
            return Err(Sd2Error::InvalidChannelCount { channels });
        }
        Ok(Self {
            bytes_per_sample,
            channels,
            sample_rate,
        })
    }

    pub fn bit_depth(self) -> u16 {
        u16::from(self.bytes_per_sample) * 8
    }

    pub fn frame_size_bytes(self) -> u32 {
        u32::from(self.bytes_per_sample) * u32::from(self.channels)
    }

    pub fn data_fork_geometry(self, data_fork_len: u64) -> (u64, u64) {
        let frame_size = u64::from(self.frame_size_bytes());
        (data_fork_len / frame_size, data_fork_len % frame_size)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Sd2LoopMode {
    OneShot,
    Forward,
    PingPong,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Sd2RegionFlags {
    pub raw: u32,
}

impl Sd2RegionFlags {
    pub fn from_raw(raw: u32) -> Self {
        Self { raw }
    }

    pub fn is_locked(self) -> bool {
        (self.raw & FLAG_LOCKED) != 0
    }

    pub fn is_looped(self) -> bool {
        (self.raw & FLAG_LOOPED) != 0
    }

    pub fn is_muted(self) -> bool {
        (self.raw & FLAG_MUTED) != 0
    }

    pub fn is_stereo_linked(self) -> bool {
        (self.raw & FLAG_STEREO_LINKED) != 0
    }

    pub fn loop_mode(self) -> Sd2LoopMode {
        if (self.raw & FLAG_PING_PONG) != 0 {
            Sd2LoopMode::PingPong
        } else if (self.raw & FLAG_LOOPED) != 0 {
            Sd2LoopMode::Forward
        } else {
            Sd2LoopMode::OneShot
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sd2Region {
    pub region_id: u32,
    pub start_frame: u32,
    pub stop_frame: u32,
    pub sync_frame: u32,
    pub timestamp: u32,
    pub flags: Sd2RegionFlags,
    pub name: String,
}

impl Sd2Region {
    pub fn frame_length(&self) -> u32 {
        self.stop_frame.saturating_sub(self.start_frame)
    }

    pub fn is_valid_bounds(&self) -> bool {
        self.start_frame <= self.stop_frame
            && self.sync_frame >= self.start_frame
            && self.sync_frame <= self.stop_frame
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sd2Marker {
    pub marker_id: u32,
    pub frame_position: u32,
    pub timestamp: u32,
    pub flags: u32,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sd2ResourceItem {
    pub res_type: FourCc,
    pub res_id: i16,
    pub name: Option<String>,
    pub attributes: u8,
    pub payload: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sd2ResourceFork {
    pub items: BTreeMap<(FourCc, i16), Sd2ResourceItem>,
    pub type_counts: BTreeMap<FourCc, usize>,
}

impl Sd2ResourceFork {
    pub fn get(&self, res_type: FourCc, res_id: i16) -> Option<&Sd2ResourceItem> {
        self.items.get(&(res_type, res_id))
    }

    pub fn find_str_by_id_or_name(
        &self,
        res_id: i16,
        fallback_name: &str,
    ) -> Option<&Sd2ResourceItem> {
        if let Some(item) = self.items.get(&(FourCc(FOURCC_STR), res_id)) {
            return Some(item);
        }
        self.items.values().find(|item| {
            item.res_type.0 == FOURCC_STR
                && item
                    .name
                    .as_deref()
                    .is_some_and(|n| n.eq_ignore_ascii_case(fallback_name))
        })
    }

    pub fn total_items(&self) -> usize {
        self.items.len()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sd2Warning {
    TrailingPartialFrame {
        trailing_bytes: u64,
        frame_size_bytes: u32,
    },
    RegionOutOfRange {
        region_id: u32,
        stop_frame: u32,
        total_frames: u64,
    },
    RegionInvertedBounds {
        region_id: u32,
        start_frame: u32,
        stop_frame: u32,
    },
    RegionSyncOutsideBounds {
        region_id: u32,
        sync_frame: u32,
    },
    MarkerOutOfRange {
        marker_id: u32,
        frame_position: u32,
        total_frames: u64,
    },
    OverlappingRegions {
        first_id: u32,
        second_id: u32,
    },
}

impl fmt::Display for Sd2Warning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TrailingPartialFrame {
                trailing_bytes,
                frame_size_bytes,
            } => write!(
                f,
                "数据分支末尾存在不完整帧：剩余 {trailing_bytes} 字节（单帧 {frame_size_bytes} 字节）"
            ),
            Self::RegionOutOfRange {
                region_id,
                stop_frame,
                total_frames,
            } => write!(
                f,
                "区域 {region_id} 结束帧 {stop_frame} 超出数据分支总帧数 {total_frames}"
            ),
            Self::RegionInvertedBounds {
                region_id,
                start_frame,
                stop_frame,
            } => write!(
                f,
                "区域 {region_id} 起止帧倒置（起始 {start_frame} > 结束 {stop_frame}）"
            ),
            Self::RegionSyncOutsideBounds {
                region_id,
                sync_frame,
            } => write!(f, "区域 {region_id} 同步帧 {sync_frame} 不在起止范围内"),
            Self::MarkerOutOfRange {
                marker_id,
                frame_position,
                total_frames,
            } => write!(
                f,
                "标记 {marker_id} 位置 {frame_position} 超出数据分支总帧数 {total_frames}"
            ),
            Self::OverlappingRegions {
                first_id,
                second_id,
            } => write!(f, "区域 {first_id} 与区域 {second_id} 存在帧区间重叠"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sd2ParseReport {
    pub format: Sd2SampleFormat,
    pub data_fork_len: u64,
    pub total_frames: u64,
    pub trailing_bytes: u64,
    pub duration_ns: u64,
    pub regions: BTreeMap<u32, Sd2Region>,
    pub markers: BTreeMap<u32, Sd2Marker>,
    pub resource_type_counts: BTreeMap<FourCc, usize>,
    pub warnings: Vec<Sd2Warning>,
}

impl Sd2ParseReport {
    pub fn canonical_summary(&self) -> String {
        format!(
            "SD2位宽={}bit 声道={} 采样率={}Hz 总帧数={} 时长={}ns 区域={} 标记={} 告警={}",
            self.format.bit_depth(),
            self.format.channels,
            self.format.sample_rate.format_decimal(6),
            self.total_frames,
            self.duration_ns,
            self.regions.len(),
            self.markers.len(),
            self.warnings.len()
        )
    }

    pub fn unique_flag_bits(&self) -> BTreeSet<u32> {
        self.regions.values().map(|r| r.flags.raw).collect()
    }
}

pub fn extract_apple_double_resource_fork(bytes: &[u8]) -> Result<&[u8], Sd2Error> {
    if bytes.len() < APPLE_DOUBLE_HEADER_LEN {
        return Err(Sd2Error::BufferTooShort {
            context: "AppleDouble 文件头",
            needed: APPLE_DOUBLE_HEADER_LEN,
            actual: bytes.len(),
        });
    }
    let magic = read_be_u32(bytes, 0)?;
    if magic != APPLE_DOUBLE_MAGIC {
        return Err(Sd2Error::InvalidAppleDouble {
            reason: format!("魔数不匹配，期望 0x{APPLE_DOUBLE_MAGIC:08X}，实际 0x{magic:08X}"),
        });
    }
    let version = read_be_u32(bytes, 4)?;
    if version != APPLE_DOUBLE_VERSION {
        return Err(Sd2Error::InvalidAppleDouble {
            reason: format!(
                "版本号不支持，期望 0x{APPLE_DOUBLE_VERSION:08X}，实际 0x{version:08X}"
            ),
        });
    }
    let entry_count = usize::from(read_be_u16(bytes, 24)?);
    let table_end = entry_count
        .checked_mul(APPLE_DOUBLE_ENTRY_LEN)
        .and_then(|v| APPLE_DOUBLE_HEADER_LEN.checked_add(v))
        .ok_or(Sd2Error::ArithmeticOverflow {
            context: "AppleDouble 条目表长度计算",
        })?;
    if bytes.len() < table_end {
        return Err(Sd2Error::BufferTooShort {
            context: "AppleDouble 条目表",
            needed: table_end,
            actual: bytes.len(),
        });
    }
    for idx in 0..entry_count {
        let base = APPLE_DOUBLE_HEADER_LEN + idx * APPLE_DOUBLE_ENTRY_LEN;
        let entry_id = read_be_u32(bytes, base)?;
        let offset = usize::try_from(read_be_u32(bytes, base + 4)?).map_err(|_| {
            Sd2Error::ArithmeticOverflow {
                context: "AppleDouble 条目偏移转换",
            }
        })?;
        let length = usize::try_from(read_be_u32(bytes, base + 8)?).map_err(|_| {
            Sd2Error::ArithmeticOverflow {
                context: "AppleDouble 条目长度转换",
            }
        })?;
        if entry_id == APPLE_DOUBLE_RESOURCE_FORK_ID {
            let end = offset
                .checked_add(length)
                .ok_or(Sd2Error::ArithmeticOverflow {
                    context: "AppleDouble 资源分支结束偏移",
                })?;
            if end > bytes.len() {
                return Err(Sd2Error::InvalidAppleDouble {
                    reason: format!(
                        "资源分支区间 [{offset}..{end}] 超出容器长度 {}",
                        bytes.len()
                    ),
                });
            }
            return Ok(&bytes[offset..end]);
        }
    }
    Err(Sd2Error::ResourceForkEntryMissing)
}

pub fn parse_resource_fork(bytes: &[u8]) -> Result<Sd2ResourceFork, Sd2Error> {
    if bytes.len() < RESOURCE_HEADER_LEN {
        return Err(Sd2Error::BufferTooShort {
            context: "资源分支头",
            needed: RESOURCE_HEADER_LEN,
            actual: bytes.len(),
        });
    }
    let data_offset =
        usize::try_from(read_be_u32(bytes, 0)?).map_err(|_| Sd2Error::ArithmeticOverflow {
            context: "data_offset 转换",
        })?;
    let map_offset =
        usize::try_from(read_be_u32(bytes, 4)?).map_err(|_| Sd2Error::ArithmeticOverflow {
            context: "map_offset 转换",
        })?;
    let data_length =
        usize::try_from(read_be_u32(bytes, 8)?).map_err(|_| Sd2Error::ArithmeticOverflow {
            context: "data_length 转换",
        })?;
    let map_length =
        usize::try_from(read_be_u32(bytes, 12)?).map_err(|_| Sd2Error::ArithmeticOverflow {
            context: "map_length 转换",
        })?;

    let data_end = data_offset
        .checked_add(data_length)
        .ok_or(Sd2Error::ArithmeticOverflow {
            context: "数据区结束偏移",
        })?;
    let map_end = map_offset
        .checked_add(map_length)
        .ok_or(Sd2Error::ArithmeticOverflow {
            context: "映射区结束偏移",
        })?;
    if data_end > bytes.len() {
        return Err(Sd2Error::InvalidResourceForkHeader {
            reason: format!(
                "数据区 [{data_offset}..{data_end}] 超出缓冲区长度 {}",
                bytes.len()
            ),
        });
    }
    if map_end > bytes.len() || map_length < RESOURCE_MAP_FIXED_LEN {
        return Err(Sd2Error::InvalidResourceForkHeader {
            reason: format!(
                "映射区 [{map_offset}..{map_end}] 无效（缓冲区长度 {}，最小长度 {RESOURCE_MAP_FIXED_LEN}）",
                bytes.len()
            ),
        });
    }

    let map = &bytes[map_offset..map_end];
    let data = &bytes[data_offset..data_end];
    let type_list_offset = usize::from(read_be_u16(map, 24)?);
    let name_list_offset = usize::from(read_be_u16(map, 26)?);
    if type_list_offset + 2 > map.len() {
        return Err(Sd2Error::InvalidResourceMap {
            reason: "类型列表偏移超出映射区范围".to_string(),
        });
    }
    if name_list_offset > map.len() {
        return Err(Sd2Error::InvalidResourceMap {
            reason: "名称列表偏移超出映射区范围".to_string(),
        });
    }

    let raw_type_count = read_be_u16(map, type_list_offset)?;
    let type_count = if raw_type_count == u16::MAX {
        0
    } else {
        usize::from(raw_type_count) + 1
    };
    let type_entries_start = type_list_offset + 2;
    let type_entries_end = type_count
        .checked_mul(TYPE_LIST_ENTRY_LEN)
        .and_then(|v| type_entries_start.checked_add(v))
        .ok_or(Sd2Error::ArithmeticOverflow {
            context: "类型列表结束偏移",
        })?;
    if type_entries_end > map.len() {
        return Err(Sd2Error::InvalidResourceMap {
            reason: "类型列表条目超出映射区边界".to_string(),
        });
    }

    let mut items = BTreeMap::new();
    let mut type_counts = BTreeMap::new();

    for t_idx in 0..type_count {
        let entry_pos = type_entries_start + t_idx * TYPE_LIST_ENTRY_LEN;
        let res_type = FourCc([
            map[entry_pos],
            map[entry_pos + 1],
            map[entry_pos + 2],
            map[entry_pos + 3],
        ]);
        let item_count = usize::from(read_be_u16(map, entry_pos + 4)?) + 1;
        let ref_rel_offset = usize::from(read_be_u16(map, entry_pos + 6)?);
        let ref_start =
            type_list_offset
                .checked_add(ref_rel_offset)
                .ok_or(Sd2Error::ArithmeticOverflow {
                    context: "引用列表起始偏移",
                })?;
        let ref_end = item_count
            .checked_mul(REF_LIST_ENTRY_LEN)
            .and_then(|v| ref_start.checked_add(v))
            .ok_or(Sd2Error::ArithmeticOverflow {
                context: "引用列表结束偏移",
            })?;
        if ref_end > map.len() {
            return Err(Sd2Error::InvalidResourceMap {
                reason: format!("类型 {} 的引用列表超出映射区边界", res_type.display_ascii()),
            });
        }

        for r_idx in 0..item_count {
            let ref_pos = ref_start + r_idx * REF_LIST_ENTRY_LEN;
            let res_id = read_be_i16(map, ref_pos)?;
            let name_rel = read_be_i16(map, ref_pos + 2)?;
            let attr_and_off = read_be_u32(map, ref_pos + 4)?;
            let attributes = (attr_and_off >> 24) as u8;
            let item_data_offset = (attr_and_off & 0x00FF_FFFF) as usize;

            let name = if name_rel < 0 {
                None
            } else {
                let name_pos = name_list_offset.checked_add(name_rel as usize).ok_or(
                    Sd2Error::ArithmeticOverflow {
                        context: "资源名称偏移",
                    },
                )?;
                Some(decode_pascal_string_at(map, name_pos, "资源名称")?)
            };

            if item_data_offset + 4 > data.len() {
                return Err(Sd2Error::InvalidResourceMap {
                    reason: format!(
                        "资源 {}({}) 数据偏移超出数据区边界",
                        res_type.display_ascii(),
                        res_id
                    ),
                });
            }
            let payload_len =
                usize::try_from(read_be_u32(data, item_data_offset)?).map_err(|_| {
                    Sd2Error::ArithmeticOverflow {
                        context: "资源载荷长度转换",
                    }
                })?;
            let payload_start = item_data_offset + 4;
            let payload_end =
                payload_start
                    .checked_add(payload_len)
                    .ok_or(Sd2Error::ArithmeticOverflow {
                        context: "资源载荷结束偏移",
                    })?;
            if payload_end > data.len() {
                return Err(Sd2Error::InvalidResourceMap {
                    reason: format!(
                        "资源 {}({}) 载荷长度 {} 超出数据区边界",
                        res_type.display_ascii(),
                        res_id,
                        payload_len
                    ),
                });
            }

            let entry = Sd2ResourceItem {
                res_type,
                res_id,
                name,
                attributes,
                payload: data[payload_start..payload_end].to_vec(),
            };
            items.insert((res_type, res_id), entry);
            let counter = type_counts.entry(res_type).or_insert(0);
            *counter += 1;
        }
    }

    Ok(Sd2ResourceFork { items, type_counts })
}

pub fn parse_sample_format(fork: &Sd2ResourceFork) -> Result<Sd2SampleFormat, Sd2Error> {
    let size_item = fork
        .find_str_by_id_or_name(STR_ID_SAMPLE_SIZE, "sample-size")
        .ok_or(Sd2Error::MissingRequiredParameter {
            name: "sample-size (STR #1000)",
        })?;
    let rate_item = fork
        .find_str_by_id_or_name(STR_ID_SAMPLE_RATE, "sample-rate")
        .ok_or(Sd2Error::MissingRequiredParameter {
            name: "sample-rate (STR #1001)",
        })?;
    let chan_item = fork
        .find_str_by_id_or_name(STR_ID_CHANNELS, "channels")
        .ok_or(Sd2Error::MissingRequiredParameter {
            name: "channels (STR #1002)",
        })?;

    let size_str = decode_pascal_string_exact(&size_item.payload, "sample-size")?;
    let rate_str = decode_pascal_string_exact(&rate_item.payload, "sample-rate")?;
    let chan_str = decode_pascal_string_exact(&chan_item.payload, "channels")?;

    let bytes_per_sample =
        size_str
            .trim()
            .parse::<u8>()
            .map_err(|_| Sd2Error::InvalidSampleSize {
                bytes_per_sample: 0,
            })?;
    let sample_rate = FixedSampleRate::parse_decimal_ascii(&rate_str)?;
    let channels = chan_str
        .trim()
        .parse::<u16>()
        .map_err(|_| Sd2Error::InvalidChannelCount { channels: 0 })?;

    Sd2SampleFormat::new(bytes_per_sample, channels, sample_rate)
}

pub fn parse_ddrl_regions(payload: &[u8]) -> Result<BTreeMap<u32, Sd2Region>, Sd2Error> {
    if payload.len() < DDRL_HEADER_MIN_LEN {
        return Err(Sd2Error::InvalidRegionList {
            reason: format!(
                "头部长度不足：需要至少 {DDRL_HEADER_MIN_LEN} 字节，实际 {} 字节",
                payload.len()
            ),
        });
    }
    let version = read_be_u16(payload, 0)?;
    if version != 1 {
        return Err(Sd2Error::InvalidRegionList {
            reason: format!("不支持的 ddRL 版本号：{version}，仅支持版本 1"),
        });
    }
    let header_size =
        usize::try_from(read_be_u32(payload, 2)?).map_err(|_| Sd2Error::ArithmeticOverflow {
            context: "ddRL header_size 转换",
        })?;
    let entry_size =
        usize::try_from(read_be_u32(payload, 6)?).map_err(|_| Sd2Error::ArithmeticOverflow {
            context: "ddRL entry_size 转换",
        })?;
    if header_size < DDRL_HEADER_MIN_LEN || header_size > payload.len() {
        return Err(Sd2Error::InvalidRegionList {
            reason: format!(
                "header_size 无效：{header_size}（总长度 {}）",
                payload.len()
            ),
        });
    }
    if entry_size < DDRL_ENTRY_MIN_LEN {
        return Err(Sd2Error::InvalidRegionList {
            reason: format!("entry_size 过小：{entry_size}，至少需要 {DDRL_ENTRY_MIN_LEN} 字节"),
        });
    }
    let body_len = payload.len() - header_size;
    if body_len % entry_size != 0 {
        return Err(Sd2Error::InvalidRegionList {
            reason: format!("区域表体长度 {body_len} 不能被单条长度 {entry_size} 整除"),
        });
    }
    let count = body_len / entry_size;
    let mut regions = BTreeMap::new();
    for idx in 0..count {
        let base = header_size + idx * entry_size;
        let region_id = read_be_u32(payload, base)?;
        let start_frame = read_be_u32(payload, base + 4)?;
        let stop_frame = read_be_u32(payload, base + 8)?;
        let sync_frame = read_be_u32(payload, base + 12)?;
        let timestamp = read_be_u32(payload, base + 16)?;
        let flags = Sd2RegionFlags::from_raw(read_be_u32(payload, base + 20)?);
        let name = decode_fixed_pascal_string(
            &payload[base + 24..base + 24 + DDRL_NAME_FIELD_LEN],
            "ddRL 区域名称",
        )?;
        let region = Sd2Region {
            region_id,
            start_frame,
            stop_frame,
            sync_frame,
            timestamp,
            flags,
            name,
        };
        if regions.insert(region_id, region).is_some() {
            return Err(Sd2Error::DuplicateRegionId { region_id });
        }
    }
    Ok(regions)
}

pub fn parse_mark_list(payload: &[u8]) -> Result<BTreeMap<u32, Sd2Marker>, Sd2Error> {
    if payload.len() < 4 {
        return Err(Sd2Error::InvalidMarkerList {
            reason: format!("头部长度不足：需要至少 4 字节，实际 {} 字节", payload.len()),
        });
    }
    let count =
        usize::try_from(read_be_u32(payload, 0)?).map_err(|_| Sd2Error::ArithmeticOverflow {
            context: "MARK 条目数转换",
        })?;
    let expected = count
        .checked_mul(MARK_ENTRY_LEN)
        .and_then(|v| v.checked_add(4))
        .ok_or(Sd2Error::ArithmeticOverflow {
            context: "MARK 总长度计算",
        })?;
    if payload.len() != expected {
        return Err(Sd2Error::InvalidMarkerList {
            reason: format!(
                "标记表长度不匹配：期望 {expected} 字节，实际 {} 字节",
                payload.len()
            ),
        });
    }
    let mut markers = BTreeMap::new();
    for idx in 0..count {
        let base = 4 + idx * MARK_ENTRY_LEN;
        let marker_id = read_be_u32(payload, base)?;
        let frame_position = read_be_u32(payload, base + 4)?;
        let timestamp = read_be_u32(payload, base + 8)?;
        let flags = read_be_u32(payload, base + 12)?;
        let name = decode_fixed_pascal_string(&payload[base + 16..base + 40], "MARK 标记名称")?;
        let marker = Sd2Marker {
            marker_id,
            frame_position,
            timestamp,
            flags,
            name,
        };
        if markers.insert(marker_id, marker).is_some() {
            return Err(Sd2Error::DuplicateMarkerId { marker_id });
        }
    }
    Ok(markers)
}

pub fn parse_sd2_document(
    resource_fork_bytes: &[u8],
    data_fork_len: u64,
) -> Result<Sd2ParseReport, Sd2Error> {
    let fork = parse_resource_fork(resource_fork_bytes)?;
    let format = parse_sample_format(&fork)?;
    let (total_frames, trailing_bytes) = format.data_fork_geometry(data_fork_len);
    let duration_ns = format.sample_rate.frames_to_duration_ns(total_frames)?;

    let regions = match fork.get(FourCc(FOURCC_DDRL), DDRL_ID_DEFAULT) {
        Some(item) => parse_ddrl_regions(&item.payload)?,
        None => BTreeMap::new(),
    };
    let markers = match fork.get(FourCc(FOURCC_MARK), MARK_ID_DEFAULT) {
        Some(item) => parse_mark_list(&item.payload)?,
        None => BTreeMap::new(),
    };

    let mut warnings = Vec::new();
    if trailing_bytes > 0 {
        warnings.push(Sd2Warning::TrailingPartialFrame {
            trailing_bytes,
            frame_size_bytes: format.frame_size_bytes(),
        });
    }

    for region in regions.values() {
        if region.start_frame > region.stop_frame {
            warnings.push(Sd2Warning::RegionInvertedBounds {
                region_id: region.region_id,
                start_frame: region.start_frame,
                stop_frame: region.stop_frame,
            });
        } else if region.sync_frame < region.start_frame || region.sync_frame > region.stop_frame {
            warnings.push(Sd2Warning::RegionSyncOutsideBounds {
                region_id: region.region_id,
                sync_frame: region.sync_frame,
            });
        }
        if u64::from(region.stop_frame) > total_frames {
            warnings.push(Sd2Warning::RegionOutOfRange {
                region_id: region.region_id,
                stop_frame: region.stop_frame,
                total_frames,
            });
        }
    }

    let mut sorted_valid: Vec<&Sd2Region> = regions
        .values()
        .filter(|r| r.start_frame <= r.stop_frame)
        .collect();
    sorted_valid.sort_by_key(|r| (r.start_frame, r.stop_frame, r.region_id));
    for pair in sorted_valid.windows(2) {
        if pair[0].stop_frame > pair[1].start_frame {
            warnings.push(Sd2Warning::OverlappingRegions {
                first_id: pair[0].region_id,
                second_id: pair[1].region_id,
            });
        }
    }

    for marker in markers.values() {
        if u64::from(marker.frame_position) > total_frames {
            warnings.push(Sd2Warning::MarkerOutOfRange {
                marker_id: marker.marker_id,
                frame_position: marker.frame_position,
                total_frames,
            });
        }
    }

    Ok(Sd2ParseReport {
        format,
        data_fork_len,
        total_frames,
        trailing_bytes,
        duration_ns,
        regions,
        markers,
        resource_type_counts: fork.type_counts,
        warnings,
    })
}

pub fn parse_sd2_from_apple_double(
    apple_double_bytes: &[u8],
    data_fork_len: u64,
) -> Result<Sd2ParseReport, Sd2Error> {
    let rf = extract_apple_double_resource_fork(apple_double_bytes)?;
    parse_sd2_document(rf, data_fork_len)
}

pub fn encode_pascal_string(text: &str) -> Result<Vec<u8>, Sd2Error> {
    let bytes = text.as_bytes();
    if bytes.len() > 255 {
        return Err(Sd2Error::InvalidPascalString {
            context: "编码文本长度超过 255 字节",
        });
    }
    let mut out = Vec::with_capacity(1 + bytes.len());
    out.push(bytes.len() as u8);
    out.extend_from_slice(bytes);
    Ok(out)
}

pub fn encode_ddrl_regions(
    regions: &[Sd2Region],
    timestamp_mac_epoch: u32,
) -> Result<Vec<u8>, Sd2Error> {
    let mut out = Vec::with_capacity(DDRL_HEADER_MIN_LEN + regions.len() * DDRL_ENTRY_MIN_LEN);
    out.extend_from_slice(&1_u16.to_be_bytes());
    out.extend_from_slice(&(DDRL_HEADER_MIN_LEN as u32).to_be_bytes());
    out.extend_from_slice(&(DDRL_ENTRY_MIN_LEN as u32).to_be_bytes());
    out.extend_from_slice(&timestamp_mac_epoch.to_be_bytes());
    for region in regions {
        out.extend_from_slice(&region.region_id.to_be_bytes());
        out.extend_from_slice(&region.start_frame.to_be_bytes());
        out.extend_from_slice(&region.stop_frame.to_be_bytes());
        out.extend_from_slice(&region.sync_frame.to_be_bytes());
        out.extend_from_slice(&region.timestamp.to_be_bytes());
        out.extend_from_slice(&region.flags.raw.to_be_bytes());
        let name_bytes = region.name.as_bytes();
        if name_bytes.len() >= DDRL_NAME_FIELD_LEN {
            return Err(Sd2Error::InvalidPascalString {
                context: "ddRL 区域名称长度超过 31 字节",
            });
        }
        let mut field = [0_u8; DDRL_NAME_FIELD_LEN];
        field[0] = name_bytes.len() as u8;
        field[1..1 + name_bytes.len()].copy_from_slice(name_bytes);
        out.extend_from_slice(&field);
    }
    Ok(out)
}

pub fn encode_mark_list(markers: &[Sd2Marker]) -> Result<Vec<u8>, Sd2Error> {
    let mut out = Vec::with_capacity(4 + markers.len() * MARK_ENTRY_LEN);
    out.extend_from_slice(&(markers.len() as u32).to_be_bytes());
    for marker in markers {
        out.extend_from_slice(&marker.marker_id.to_be_bytes());
        out.extend_from_slice(&marker.frame_position.to_be_bytes());
        out.extend_from_slice(&marker.timestamp.to_be_bytes());
        out.extend_from_slice(&marker.flags.to_be_bytes());
        let name_bytes = marker.name.as_bytes();
        if name_bytes.len() >= 24 {
            return Err(Sd2Error::InvalidPascalString {
                context: "MARK 标记名称长度超过 23 字节",
            });
        }
        let mut field = [0_u8; 24];
        field[0] = name_bytes.len() as u8;
        field[1..1 + name_bytes.len()].copy_from_slice(name_bytes);
        out.extend_from_slice(&field);
    }
    Ok(out)
}

pub fn build_resource_fork(items: &[Sd2ResourceItem]) -> Result<Vec<u8>, Sd2Error> {
    let mut grouped: BTreeMap<FourCc, Vec<&Sd2ResourceItem>> = BTreeMap::new();
    for item in items {
        grouped.entry(item.res_type).or_default().push(item);
    }
    if grouped.is_empty() {
        let mut out = vec![0_u8; RESOURCE_HEADER_LEN + RESOURCE_MAP_FIXED_LEN + 2];
        let map_offset = RESOURCE_HEADER_LEN as u32;
        let map_len = (RESOURCE_MAP_FIXED_LEN + 2) as u32;
        out[0..4].copy_from_slice(&map_offset.to_be_bytes());
        out[4..8].copy_from_slice(&map_offset.to_be_bytes());
        out[8..12].copy_from_slice(&0_u32.to_be_bytes());
        out[12..16].copy_from_slice(&map_len.to_be_bytes());
        let tl_off = RESOURCE_MAP_FIXED_LEN as u16;
        let nl_off = (RESOURCE_MAP_FIXED_LEN + 2) as u16;
        out[RESOURCE_HEADER_LEN + 24..RESOURCE_HEADER_LEN + 26]
            .copy_from_slice(&tl_off.to_be_bytes());
        out[RESOURCE_HEADER_LEN + 26..RESOURCE_HEADER_LEN + 28]
            .copy_from_slice(&nl_off.to_be_bytes());
        out[RESOURCE_HEADER_LEN + 28..RESOURCE_HEADER_LEN + 30]
            .copy_from_slice(&u16::MAX.to_be_bytes());
        return Ok(out);
    }

    let mut data_section = Vec::new();
    let mut name_list = Vec::new();
    let mut type_entries_bytes = Vec::new();
    let mut ref_entries_bytes = Vec::new();

    let type_count = grouped.len();
    let type_list_header_and_entries_len = 2 + type_count * TYPE_LIST_ENTRY_LEN;

    for (res_type, group) in &grouped {
        let ref_rel_offset = type_list_header_and_entries_len + ref_entries_bytes.len();
        type_entries_bytes.extend_from_slice(&res_type.0);
        type_entries_bytes.extend_from_slice(&((group.len() - 1) as u16).to_be_bytes());
        type_entries_bytes.extend_from_slice(&(ref_rel_offset as u16).to_be_bytes());

        for item in group {
            let data_rel_offset = data_section.len();
            if data_rel_offset > 0x00FF_FFFF {
                return Err(Sd2Error::ArithmeticOverflow {
                    context: "资源数据偏移超出 24 位上限",
                });
            }
            data_section.extend_from_slice(&(item.payload.len() as u32).to_be_bytes());
            data_section.extend_from_slice(&item.payload);

            let name_rel: i16 = match &item.name {
                Some(name) => {
                    let pos = name_list.len();
                    if pos > i16::MAX as usize {
                        return Err(Sd2Error::ArithmeticOverflow {
                            context: "资源名称列表偏移超出 i16",
                        });
                    }
                    let encoded = encode_pascal_string(name)?;
                    name_list.extend_from_slice(&encoded);
                    pos as i16
                }
                None => -1,
            };

            let attr_and_off =
                (u32::from(item.attributes) << 24) | ((data_rel_offset as u32) & 0x00FF_FFFF);
            ref_entries_bytes.extend_from_slice(&item.res_id.to_be_bytes());
            ref_entries_bytes.extend_from_slice(&name_rel.to_be_bytes());
            ref_entries_bytes.extend_from_slice(&attr_and_off.to_be_bytes());
            ref_entries_bytes.extend_from_slice(&0_u32.to_be_bytes());
        }
    }

    let type_list_offset = RESOURCE_MAP_FIXED_LEN;
    let name_list_offset =
        type_list_offset + type_list_header_and_entries_len + ref_entries_bytes.len();
    let mut map_section = Vec::with_capacity(name_list_offset + name_list.len());
    map_section.resize(RESOURCE_MAP_FIXED_LEN, 0);
    map_section[24..26].copy_from_slice(&(type_list_offset as u16).to_be_bytes());
    map_section[26..28].copy_from_slice(&(name_list_offset as u16).to_be_bytes());
    map_section.extend_from_slice(&((type_count - 1) as u16).to_be_bytes());
    map_section.extend_from_slice(&type_entries_bytes);
    map_section.extend_from_slice(&ref_entries_bytes);
    map_section.extend_from_slice(&name_list);

    let data_offset = RESOURCE_HEADER_LEN;
    let map_offset = data_offset + data_section.len();
    let mut out = Vec::with_capacity(map_offset + map_section.len());
    out.extend_from_slice(&(data_offset as u32).to_be_bytes());
    out.extend_from_slice(&(map_offset as u32).to_be_bytes());
    out.extend_from_slice(&(data_section.len() as u32).to_be_bytes());
    out.extend_from_slice(&(map_section.len() as u32).to_be_bytes());
    out.extend_from_slice(&data_section);
    out.extend_from_slice(&map_section);
    Ok(out)
}

pub fn wrap_in_apple_double(resource_fork: &[u8]) -> Vec<u8> {
    let rf_offset = (APPLE_DOUBLE_HEADER_LEN + APPLE_DOUBLE_ENTRY_LEN) as u32;
    let mut out = Vec::with_capacity(rf_offset as usize + resource_fork.len());
    out.extend_from_slice(&APPLE_DOUBLE_MAGIC.to_be_bytes());
    out.extend_from_slice(&APPLE_DOUBLE_VERSION.to_be_bytes());
    out.resize(24, 0);
    out.extend_from_slice(&1_u16.to_be_bytes());
    out.extend_from_slice(&APPLE_DOUBLE_RESOURCE_FORK_ID.to_be_bytes());
    out.extend_from_slice(&rf_offset.to_be_bytes());
    out.extend_from_slice(&(resource_fork.len() as u32).to_be_bytes());
    out.extend_from_slice(resource_fork);
    out
}

fn read_be_u16(bytes: &[u8], offset: usize) -> Result<u16, Sd2Error> {
    let end = offset.checked_add(2).ok_or(Sd2Error::ArithmeticOverflow {
        context: "读取 u16 偏移",
    })?;
    let slice = bytes.get(offset..end).ok_or(Sd2Error::BufferTooShort {
        context: "读取 u16",
        needed: end,
        actual: bytes.len(),
    })?;
    Ok(u16::from_be_bytes([slice[0], slice[1]]))
}

fn read_be_i16(bytes: &[u8], offset: usize) -> Result<i16, Sd2Error> {
    let end = offset.checked_add(2).ok_or(Sd2Error::ArithmeticOverflow {
        context: "读取 i16 偏移",
    })?;
    let slice = bytes.get(offset..end).ok_or(Sd2Error::BufferTooShort {
        context: "读取 i16",
        needed: end,
        actual: bytes.len(),
    })?;
    Ok(i16::from_be_bytes([slice[0], slice[1]]))
}

fn read_be_u32(bytes: &[u8], offset: usize) -> Result<u32, Sd2Error> {
    let end = offset.checked_add(4).ok_or(Sd2Error::ArithmeticOverflow {
        context: "读取 u32 偏移",
    })?;
    let slice = bytes.get(offset..end).ok_or(Sd2Error::BufferTooShort {
        context: "读取 u32",
        needed: end,
        actual: bytes.len(),
    })?;
    Ok(u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn decode_pascal_string_at(
    bytes: &[u8],
    offset: usize,
    context: &'static str,
) -> Result<String, Sd2Error> {
    let len = usize::from(
        *bytes
            .get(offset)
            .ok_or(Sd2Error::InvalidPascalString { context })?,
    );
    let start = offset + 1;
    let end = start
        .checked_add(len)
        .ok_or(Sd2Error::ArithmeticOverflow { context })?;
    let slice = bytes
        .get(start..end)
        .ok_or(Sd2Error::InvalidPascalString { context })?;
    std::str::from_utf8(slice)
        .map(|s| s.to_string())
        .map_err(|_| Sd2Error::InvalidPascalString { context })
}

fn decode_pascal_string_exact(bytes: &[u8], context: &'static str) -> Result<String, Sd2Error> {
    if bytes.is_empty() {
        return Err(Sd2Error::InvalidPascalString { context });
    }
    let len = usize::from(bytes[0]);
    if bytes.len() != 1 + len {
        return Err(Sd2Error::InvalidPascalString { context });
    }
    std::str::from_utf8(&bytes[1..])
        .map(|s| s.to_string())
        .map_err(|_| Sd2Error::InvalidPascalString { context })
}

fn decode_fixed_pascal_string(bytes: &[u8], context: &'static str) -> Result<String, Sd2Error> {
    if bytes.is_empty() {
        return Err(Sd2Error::InvalidPascalString { context });
    }
    let len = usize::from(bytes[0]);
    if 1 + len > bytes.len() {
        return Err(Sd2Error::InvalidPascalString { context });
    }
    std::str::from_utf8(&bytes[1..1 + len])
        .map(|s| s.to_string())
        .map_err(|_| Sd2Error::InvalidPascalString { context })
}

#[cfg(test)]
mod tests;
