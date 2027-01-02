use core::cmp::Ordering;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const PALETTE_LEN: usize = 12;
const MAX_STAR_RATING: u8 = 5;
const MAX_LABEL_LEN: usize = 128;
const MAX_TAG_LEN: usize = 48;
const MAX_TAGS_PER_TAKE: usize = 32;
const MAX_UNDO_HISTORY: usize = 64;
const DEFAULT_MIN_CONTRAST_MILLI: u32 = 3000;
const DEFAULT_MIN_COLOR_DIST: u32 = 95;
const SPEC_VERSION: u32 = 1;

fn fnv1a_update_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn fnv1a_update_u64(hash: u64, value: u64) -> u64 {
    fnv1a_update_bytes(hash, &value.to_le_bytes())
}

fn fnv1a_update_u32(hash: u64, value: u32) -> u64 {
    fnv1a_update_bytes(hash, &value.to_le_bytes())
}

fn fnv1a_update_i32(hash: u64, value: i32) -> u64 {
    fnv1a_update_bytes(hash, &value.to_le_bytes())
}

fn fnv1a_update_str(hash: u64, text: &str) -> u64 {
    let h = fnv1a_update_u64(hash, text.len() as u64);
    fnv1a_update_bytes(h, text.as_bytes())
}

fn fnv1a_hash_str(text: &str) -> u64 {
    fnv1a_update_str(FNV_OFFSET_BASIS, text)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TakeLaneSpecError {
    InvalidIdentifier {
        field: &'static str,
        value: u64,
    },
    EmptyText {
        field: &'static str,
    },
    TextTooLong {
        field: &'static str,
        actual: usize,
        limit: usize,
    },
    TooManyTags {
        actual: usize,
        limit: usize,
    },
    InvalidStarRating {
        value: u8,
    },
    InvalidPaletteIndex {
        index: u8,
        limit: usize,
    },
    InvalidRatingRange {
        min_rating: u8,
        max_rating: u8,
    },
    InvalidHexColor {
        raw: String,
    },
    InvalidMetrics {
        reason: String,
    },
    InvalidWeights {
        reason: String,
    },
    DuplicateTakeLane {
        take_id: u64,
    },
    TakeLaneNotFound {
        take_id: u64,
    },
    GroupNotFound {
        group_id: u64,
    },
    TakeLaneLocked {
        take_id: u64,
    },
    ManualColorMissing {
        take_id: u64,
    },
    RevisionConflict {
        expected: u64,
        actual: u64,
    },
    SnapshotVersionMismatch {
        expected: u32,
        actual: u32,
    },
    SnapshotChecksumMismatch {
        expected: u64,
        actual: u64,
    },
    EmptyUndoStack,
    EmptyRedoStack,
    DuplicateTakeNumberInGroup {
        group_id: u64,
        take_number: u32,
    },
}

impl TakeLaneSpecError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidIdentifier { field, value } => {
                format!("字段“{field}”的标识符无效：{value}，必须为大于零的正整数。")
            }
            Self::EmptyText { field } => {
                format!("字段“{field}”不能为空或仅包含空白字符。")
            }
            Self::TextTooLong {
                field,
                actual,
                limit,
            } => {
                format!("字段“{field}”长度超出上限：当前 {actual} 字节，最大允许 {limit} 字节。")
            }
            Self::TooManyTags { actual, limit } => {
                format!("录制通道标签数量超出上限：当前 {actual} 个，最大允许 {limit} 个。")
            }
            Self::InvalidStarRating { value } => {
                format!("星级评分超出合法范围：{value}，仅允许 0 到 {MAX_STAR_RATING}。")
            }
            Self::InvalidPaletteIndex { index, limit } => {
                format!(
                    "调色板索引越界：{index}，合法范围为 0 到 {}。",
                    limit.saturating_sub(1)
                )
            }
            Self::InvalidRatingRange {
                min_rating,
                max_rating,
            } => {
                format!("评分筛选区间非法：最小值 {min_rating} 大于最大值 {max_rating}。")
            }
            Self::InvalidHexColor { raw } => {
                format!("十六进制色彩格式无效：“{raw}”，应为 #RRGGBB 或 RRGGBB。")
            }
            Self::InvalidMetrics { reason } => {
                format!("录制通道质量指标无效：{reason}")
            }
            Self::InvalidWeights { reason } => {
                format!("排序权重配置无效：{reason}")
            }
            Self::DuplicateTakeLane { take_id } => {
                format!("录制通道编号 {take_id} 已存在，不能重复注册。")
            }
            Self::TakeLaneNotFound { take_id } => {
                format!("未找到录制通道：{take_id}。")
            }
            Self::GroupNotFound { group_id } => {
                format!("未找到录制分组：{group_id}。")
            }
            Self::TakeLaneLocked { take_id } => {
                format!("录制通道 {take_id} 已处于锁定状态，请先解锁后再修改或删除。")
            }
            Self::ManualColorMissing { take_id } => {
                format!("手动色彩策略要求录制通道 {take_id} 已显式指定色彩。")
            }
            Self::RevisionConflict { expected, actual } => {
                format!("乐观锁修订号冲突：期望 {expected}，实际 {actual}。")
            }
            Self::SnapshotVersionMismatch { expected, actual } => {
                format!("快照规范版本不兼容：期望 v{expected}，实际 v{actual}。")
            }
            Self::SnapshotChecksumMismatch { expected, actual } => {
                format!("快照完整性校验失败：期望 {expected:#018x}，实际 {actual:#018x}。")
            }
            Self::EmptyUndoStack => "当前没有可撤销的操作记录。".to_string(),
            Self::EmptyRedoStack => "当前没有可重做的操作记录。".to_string(),
            Self::DuplicateTakeNumberInGroup {
                group_id,
                take_number,
            } => {
                format!("分组 {group_id} 内已存在录制序号 {take_number}。")
            }
        }
    }
}

impl fmt::Display for TakeLaneSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for TakeLaneSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TakeLaneId(u64);

impl TakeLaneId {
    pub fn try_new(value: u64) -> Result<Self, TakeLaneSpecError> {
        if value == 0 {
            return Err(TakeLaneSpecError::InvalidIdentifier {
                field: "take_id",
                value,
            });
        }
        Ok(Self(value))
    }

    pub fn get(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TakeGroupId(u64);

impl TakeGroupId {
    pub fn try_new(value: u64) -> Result<Self, TakeLaneSpecError> {
        if value == 0 {
            return Err(TakeLaneSpecError::InvalidIdentifier {
                field: "group_id",
                value,
            });
        }
        Ok(Self(value))
    }

    pub fn get(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(u64);

impl TrackId {
    pub fn try_new(value: u64) -> Result<Self, TakeLaneSpecError> {
        if value == 0 {
            return Err(TakeLaneSpecError::InvalidIdentifier {
                field: "track_id",
                value,
            });
        }
        Ok(Self(value))
    }

    pub fn get(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ColorRgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl ColorRgb {
    pub fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub fn to_hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    pub fn parse_hex(raw: &str) -> Result<Self, TakeLaneSpecError> {
        let trimmed = raw.trim();
        let hex = trimmed.strip_prefix('#').unwrap_or(trimmed);
        if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(TakeLaneSpecError::InvalidHexColor {
                raw: raw.to_string(),
            });
        }
        let r =
            u8::from_str_radix(&hex[0..2], 16).map_err(|_| TakeLaneSpecError::InvalidHexColor {
                raw: raw.to_string(),
            })?;
        let g =
            u8::from_str_radix(&hex[2..4], 16).map_err(|_| TakeLaneSpecError::InvalidHexColor {
                raw: raw.to_string(),
            })?;
        let b =
            u8::from_str_radix(&hex[4..6], 16).map_err(|_| TakeLaneSpecError::InvalidHexColor {
                raw: raw.to_string(),
            })?;
        Ok(Self { r, g, b })
    }

    pub fn relative_luminance(self) -> f64 {
        let lr = srgb_channel_to_linear(self.r);
        let lg = srgb_channel_to_linear(self.g);
        let lb = srgb_channel_to_linear(self.b);
        0.2126 * lr + 0.7152 * lg + 0.0722 * lb
    }

    pub fn contrast_ratio_milli(self, other: Self) -> u32 {
        let l1 = self.relative_luminance();
        let l2 = other.relative_luminance();
        let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
        let ratio = (hi + 0.05) / (lo + 0.05);
        (ratio * 1000.0).round() as u32
    }

    pub fn redmean_distance(self, other: Self) -> u32 {
        let r_mean = (i64::from(self.r) + i64::from(other.r)) / 2;
        let dr = i64::from(self.r) - i64::from(other.r);
        let dg = i64::from(self.g) - i64::from(other.g);
        let db = i64::from(self.b) - i64::from(other.b);
        let w_r = 512 + r_mean;
        let w_b = 767 - r_mean;
        let sq = ((w_r * dr * dr) >> 8) + (4 * dg * dg) + ((w_b * db * db) >> 8);
        integer_sqrt_u64(sq.max(0) as u64) as u32
    }
}

fn srgb_channel_to_linear(channel: u8) -> f64 {
    let s = f64::from(channel) / 255.0;
    if s <= 0.04045 {
        s / 12.92
    } else {
        ((s + 0.055) / 1.055).powf(2.4)
    }
}

fn integer_sqrt_u64(value: u64) -> u64 {
    if value <= 1 {
        return value;
    }
    let mut x = value;
    let mut y = (x + 1) / 2;
    while y < x {
        x = y;
        y = (x + value / x) / 2;
    }
    x
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PaletteTheme {
    DarkStudio,
    LightStudio,
    WarmAnalog,
    HighContrast,
}

impl PaletteTheme {
    pub fn all() -> [Self; 4] {
        [
            Self::DarkStudio,
            Self::LightStudio,
            Self::WarmAnalog,
            Self::HighContrast,
        ]
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::DarkStudio => "深色工作室",
            Self::LightStudio => "浅色工作室",
            Self::WarmAnalog => "暖色模拟",
            Self::HighContrast => "高对比度",
        }
    }

    pub fn canvas_background(self) -> ColorRgb {
        match self {
            Self::DarkStudio => ColorRgb::new(15, 23, 42),
            Self::LightStudio => ColorRgb::new(241, 245, 249),
            Self::WarmAnalog => ColorRgb::new(36, 28, 24),
            Self::HighContrast => ColorRgb::new(0, 0, 0),
        }
    }

    pub fn swatches(self) -> [ColorRgb; PALETTE_LEN] {
        match self {
            Self::DarkStudio => [
                ColorRgb::new(56, 189, 248),
                ColorRgb::new(52, 211, 153),
                ColorRgb::new(251, 191, 36),
                ColorRgb::new(192, 132, 252),
                ColorRgb::new(251, 113, 133),
                ColorRgb::new(45, 212, 191),
                ColorRgb::new(251, 146, 60),
                ColorRgb::new(129, 140, 248),
                ColorRgb::new(163, 230, 53),
                ColorRgb::new(244, 114, 182),
                ColorRgb::new(96, 165, 250),
                ColorRgb::new(232, 121, 249),
            ],
            Self::LightStudio => [
                ColorRgb::new(2, 105, 161),
                ColorRgb::new(4, 120, 87),
                ColorRgb::new(161, 82, 4),
                ColorRgb::new(109, 40, 217),
                ColorRgb::new(190, 18, 60),
                ColorRgb::new(15, 118, 110),
                ColorRgb::new(194, 65, 12),
                ColorRgb::new(67, 56, 202),
                ColorRgb::new(77, 124, 15),
                ColorRgb::new(190, 24, 93),
                ColorRgb::new(29, 78, 216),
                ColorRgb::new(162, 28, 175),
            ],
            Self::WarmAnalog => [
                ColorRgb::new(245, 158, 11),
                ColorRgb::new(239, 108, 72),
                ColorRgb::new(116, 198, 157),
                ColorRgb::new(114, 176, 224),
                ColorRgb::new(226, 180, 120),
                ColorRgb::new(209, 118, 170),
                ColorRgb::new(148, 210, 189),
                ColorRgb::new(244, 162, 97),
                ColorRgb::new(186, 148, 218),
                ColorRgb::new(169, 209, 114),
                ColorRgb::new(234, 122, 122),
                ColorRgb::new(138, 196, 214),
            ],
            Self::HighContrast => [
                ColorRgb::new(0, 229, 255),
                ColorRgb::new(0, 255, 136),
                ColorRgb::new(255, 234, 0),
                ColorRgb::new(255, 82, 255),
                ColorRgb::new(255, 92, 92),
                ColorRgb::new(255, 165, 0),
                ColorRgb::new(130, 180, 255),
                ColorRgb::new(180, 255, 0),
                ColorRgb::new(255, 140, 210),
                ColorRgb::new(120, 255, 240),
                ColorRgb::new(255, 215, 130),
                ColorRgb::new(210, 150, 255),
            ],
        }
    }

    pub fn swatch(self, index: u8) -> Result<ColorRgb, TakeLaneSpecError> {
        let table = self.swatches();
        let idx = usize::from(index);
        table
            .get(idx)
            .copied()
            .ok_or(TakeLaneSpecError::InvalidPaletteIndex {
                index,
                limit: PALETTE_LEN,
            })
    }

    pub fn rating_swatch(self, rating: StarRating) -> ColorRgb {
        let idx = match rating {
            StarRating::Unrated => 10,
            StarRating::One => 4,
            StarRating::Two => 6,
            StarRating::Three => 2,
            StarRating::Four => 1,
            StarRating::Five => 0,
        };
        let table = self.swatches();
        table[idx]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ColorAssignmentPolicy {
    SequentialCycle,
    HashStable,
    ContrastOptimized,
    RatingHeatMapped,
    ManualOnly,
}

impl ColorAssignmentPolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::SequentialCycle => "顺序轮换",
            Self::HashStable => "哈希稳定",
            Self::ContrastOptimized => "对比度优先",
            Self::RatingHeatMapped => "评分热度映射",
            Self::ManualOnly => "仅手动指定",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TakeColorToken {
    SemanticIndex(u8),
    CustomRgb(ColorRgb),
    AutoAssigned {
        palette_index: u8,
        rgb: ColorRgb,
        theme: PaletteTheme,
    },
}

impl TakeColorToken {
    pub fn resolve_rgb(self, theme: PaletteTheme) -> ColorRgb {
        match self {
            Self::SemanticIndex(idx) => {
                let wrapped = usize::from(idx) % PALETTE_LEN;
                theme.swatches()[wrapped]
            }
            Self::CustomRgb(rgb) => rgb,
            Self::AutoAssigned { rgb, .. } => rgb,
        }
    }

    pub fn sort_index(self) -> u16 {
        match self {
            Self::SemanticIndex(idx) => u16::from(idx),
            Self::AutoAssigned { palette_index, .. } => u16::from(palette_index),
            Self::CustomRgb(rgb) => {
                let bucket = ((u16::from(rgb.r) + u16::from(rgb.g) + u16::from(rgb.b)) / 3) + 256;
                bucket
            }
        }
    }

    pub fn is_manual_override(self) -> bool {
        matches!(self, Self::CustomRgb(_))
    }

    fn hash_into(self, hash: u64) -> u64 {
        match self {
            Self::SemanticIndex(idx) => fnv1a_update_bytes(hash, &[1, idx]),
            Self::CustomRgb(rgb) => fnv1a_update_bytes(hash, &[2, rgb.r, rgb.g, rgb.b]),
            Self::AutoAssigned {
                palette_index,
                rgb,
                theme,
            } => {
                let t = match theme {
                    PaletteTheme::DarkStudio => 0,
                    PaletteTheme::LightStudio => 1,
                    PaletteTheme::WarmAnalog => 2,
                    PaletteTheme::HighContrast => 3,
                };
                fnv1a_update_bytes(hash, &[3, t, palette_index, rgb.r, rgb.g, rgb.b])
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StarRating {
    Unrated,
    One,
    Two,
    Three,
    Four,
    Five,
}

impl StarRating {
    pub fn try_from_u8(value: u8) -> Result<Self, TakeLaneSpecError> {
        match value {
            0 => Ok(Self::Unrated),
            1 => Ok(Self::One),
            2 => Ok(Self::Two),
            3 => Ok(Self::Three),
            4 => Ok(Self::Four),
            5 => Ok(Self::Five),
            _ => Err(TakeLaneSpecError::InvalidStarRating { value }),
        }
    }

    pub fn as_u8(self) -> u8 {
        match self {
            Self::Unrated => 0,
            Self::One => 1,
            Self::Two => 2,
            Self::Three => 3,
            Self::Four => 4,
            Self::Five => 5,
        }
    }

    pub fn score_bps(self) -> i64 {
        match self {
            Self::Unrated => 0,
            Self::One => 2000,
            Self::Two => 4000,
            Self::Three => 6000,
            Self::Four => 8000,
            Self::Five => 10_000,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Unrated => "未评分",
            Self::One => "一星",
            Self::Two => "二星",
            Self::Three => "三星",
            Self::Four => "四星",
            Self::Five => "五星",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum QualityFlag {
    Favorite,
    Pinned,
    CompleteTake,
    BestCandidate,
    Locked,
    Archived,
    Muted,
    HasClipping,
    HasTimingDrift,
    NeedsCompReview,
    ReferenceTake,
}

impl QualityFlag {
    fn code(self) -> u8 {
        match self {
            Self::Favorite => 1,
            Self::Pinned => 2,
            Self::CompleteTake => 3,
            Self::BestCandidate => 4,
            Self::Locked => 5,
            Self::Archived => 6,
            Self::Muted => 7,
            Self::HasClipping => 8,
            Self::HasTimingDrift => 9,
            Self::NeedsCompReview => 10,
            Self::ReferenceTake => 11,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Favorite => "收藏",
            Self::Pinned => "置顶",
            Self::CompleteTake => "完整录制",
            Self::BestCandidate => "最佳候选",
            Self::Locked => "已锁定",
            Self::Archived => "已归档",
            Self::Muted => "静音",
            Self::HasClipping => "存在削波",
            Self::HasTimingDrift => "存在时值偏移",
            Self::NeedsCompReview => "待选轨复核",
            Self::ReferenceTake => "参考轨",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TakeMetrics {
    pub duration_frames: u64,
    pub expected_frames: u64,
    pub peak_dbfs_milli: i32,
    pub rms_dbfs_milli: i32,
    pub clip_count: u32,
    pub noise_floor_dbfs_milli: i32,
    pub timing_offset_ms: i32,
    pub pitch_deviation_cents: i32,
}

impl TakeMetrics {
    pub fn validate(&self) -> Result<(), TakeLaneSpecError> {
        if self.peak_dbfs_milli < -144_000 || self.peak_dbfs_milli > 24_000 {
            return Err(TakeLaneSpecError::InvalidMetrics {
                reason: format!(
                    "峰值电平超出范围：{} mdBFS（允许 -144000..=24000）",
                    self.peak_dbfs_milli
                ),
            });
        }
        if self.rms_dbfs_milli < -144_000 || self.rms_dbfs_milli > 24_000 {
            return Err(TakeLaneSpecError::InvalidMetrics {
                reason: format!(
                    "均方根电平超出范围：{} mdBFS（允许 -144000..=24000）",
                    self.rms_dbfs_milli
                ),
            });
        }
        if self.noise_floor_dbfs_milli < -144_000 || self.noise_floor_dbfs_milli > 0 {
            return Err(TakeLaneSpecError::InvalidMetrics {
                reason: format!(
                    "底噪电平超出范围：{} mdBFS（允许 -144000..=0）",
                    self.noise_floor_dbfs_milli
                ),
            });
        }
        if self.rms_dbfs_milli > self.peak_dbfs_milli {
            return Err(TakeLaneSpecError::InvalidMetrics {
                reason: "均方根电平不能高于峰值电平。".to_string(),
            });
        }
        if self.timing_offset_ms.abs() > 10_000 {
            return Err(TakeLaneSpecError::InvalidMetrics {
                reason: format!(
                    "时值偏移超出范围：{} 毫秒（允许 -10000..=10000）",
                    self.timing_offset_ms
                ),
            });
        }
        if self.pitch_deviation_cents.abs() > 1200 {
            return Err(TakeLaneSpecError::InvalidMetrics {
                reason: format!(
                    "音高偏差超出范围：{} 音分（允许 -1200..=1200）",
                    self.pitch_deviation_cents
                ),
            });
        }
        Ok(())
    }

    pub fn completeness_bps(&self) -> u32 {
        if self.expected_frames == 0 {
            return if self.duration_frames > 0 { 10_000 } else { 0 };
        }
        let ratio = (u128::from(self.duration_frames) * 10_000) / u128::from(self.expected_frames);
        ratio.min(10_000) as u32
    }

    pub fn peak_headroom_milli(&self) -> i32 {
        -self.peak_dbfs_milli
    }

    pub fn dynamic_range_milli(&self) -> i32 {
        self.peak_dbfs_milli - self.rms_dbfs_milli
    }

    pub fn neutral_default() -> Self {
        Self {
            duration_frames: 48_000,
            expected_frames: 48_000,
            peak_dbfs_milli: -6_000,
            rms_dbfs_milli: -18_000,
            clip_count: 0,
            noise_floor_dbfs_milli: -72_000,
            timing_offset_ms: 0,
            pitch_deviation_cents: 0,
        }
    }

    fn hash_into(&self, mut hash: u64) -> u64 {
        hash = fnv1a_update_u64(hash, self.duration_frames);
        hash = fnv1a_update_u64(hash, self.expected_frames);
        hash = fnv1a_update_i32(hash, self.peak_dbfs_milli);
        hash = fnv1a_update_i32(hash, self.rms_dbfs_milli);
        hash = fnv1a_update_u32(hash, self.clip_count);
        hash = fnv1a_update_i32(hash, self.noise_floor_dbfs_milli);
        hash = fnv1a_update_i32(hash, self.timing_offset_ms);
        fnv1a_update_i32(hash, self.pitch_deviation_cents)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TakeLaneRecord {
    pub id: TakeLaneId,
    pub group_id: TakeGroupId,
    pub track_id: TrackId,
    pub take_number: u32,
    pub label: String,
    pub recorded_order: u64,
    pub updated_at_epoch_ms: u64,
    pub rating: StarRating,
    pub flags: BTreeSet<QualityFlag>,
    pub color: TakeColorToken,
    pub metrics: TakeMetrics,
    pub tags: BTreeSet<String>,
    pub revision: u64,
}

impl TakeLaneRecord {
    pub fn validate(&self) -> Result<(), TakeLaneSpecError> {
        let trimmed = self.label.trim();
        if trimmed.is_empty() {
            return Err(TakeLaneSpecError::EmptyText { field: "label" });
        }
        if self.label.len() > MAX_LABEL_LEN {
            return Err(TakeLaneSpecError::TextTooLong {
                field: "label",
                actual: self.label.len(),
                limit: MAX_LABEL_LEN,
            });
        }
        if self.tags.len() > MAX_TAGS_PER_TAKE {
            return Err(TakeLaneSpecError::TooManyTags {
                actual: self.tags.len(),
                limit: MAX_TAGS_PER_TAKE,
            });
        }
        for tag in &self.tags {
            if tag.trim().is_empty() {
                return Err(TakeLaneSpecError::EmptyText { field: "tag" });
            }
            if tag.len() > MAX_TAG_LEN {
                return Err(TakeLaneSpecError::TextTooLong {
                    field: "tag",
                    actual: tag.len(),
                    limit: MAX_TAG_LEN,
                });
            }
        }
        self.metrics.validate()?;
        Ok(())
    }

    pub fn is_locked(&self) -> bool {
        self.flags.contains(&QualityFlag::Locked)
    }

    pub fn is_favorite(&self) -> bool {
        self.flags.contains(&QualityFlag::Favorite)
    }

    pub fn is_pinned(&self) -> bool {
        self.flags.contains(&QualityFlag::Pinned)
    }

    pub fn is_archived(&self) -> bool {
        self.flags.contains(&QualityFlag::Archived)
    }

    pub fn is_muted(&self) -> bool {
        self.flags.contains(&QualityFlag::Muted)
    }

    fn hash_into(&self, mut hash: u64) -> u64 {
        hash = fnv1a_update_u64(hash, self.id.get());
        hash = fnv1a_update_u64(hash, self.group_id.get());
        hash = fnv1a_update_u64(hash, self.track_id.get());
        hash = fnv1a_update_u32(hash, self.take_number);
        hash = fnv1a_update_str(hash, &self.label);
        hash = fnv1a_update_u64(hash, self.recorded_order);
        hash = fnv1a_update_u64(hash, self.updated_at_epoch_ms);
        hash = fnv1a_update_bytes(hash, &[self.rating.as_u8()]);
        hash = fnv1a_update_u64(hash, self.flags.len() as u64);
        for flag in &self.flags {
            hash = fnv1a_update_bytes(hash, &[flag.code()]);
        }
        hash = self.color.hash_into(hash);
        hash = self.metrics.hash_into(hash);
        hash = fnv1a_update_u64(hash, self.tags.len() as u64);
        for tag in &self.tags {
            hash = fnv1a_update_str(hash, tag);
        }
        fnv1a_update_u64(hash, self.revision)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RankWeights {
    pub star_weight_bps: i64,
    pub favorite_bonus: i64,
    pub pinned_bonus: i64,
    pub best_candidate_bonus: i64,
    pub completeness_weight_bps: i64,
    pub clipping_penalty_per_event: i64,
    pub clipping_penalty_cap: i64,
    pub timing_drift_penalty_per_ms: i64,
    pub pitch_deviation_penalty_per_cent: i64,
    pub archived_penalty: i64,
    pub muted_penalty: i64,
    pub review_needed_penalty: i64,
}

impl RankWeights {
    pub fn studio_default() -> Self {
        Self {
            star_weight_bps: 1000,
            favorite_bonus: 1800,
            pinned_bonus: 1200,
            best_candidate_bonus: 2200,
            completeness_weight_bps: 200,
            clipping_penalty_per_event: 600,
            clipping_penalty_cap: 3600,
            timing_drift_penalty_per_ms: 25,
            pitch_deviation_penalty_per_cent: 15,
            archived_penalty: 5000,
            muted_penalty: 1500,
            review_needed_penalty: 400,
        }
    }

    pub fn validate(&self) -> Result<(), TakeLaneSpecError> {
        if self.star_weight_bps < 0 || self.star_weight_bps > 10_000 {
            return Err(TakeLaneSpecError::InvalidWeights {
                reason: "星级权重必须位于 0..=10000 之间。".to_string(),
            });
        }
        if self.completeness_weight_bps < 0 || self.completeness_weight_bps > 10_000 {
            return Err(TakeLaneSpecError::InvalidWeights {
                reason: "完整度权重必须位于 0..=10000 之间。".to_string(),
            });
        }
        if self.clipping_penalty_per_event < 0 || self.clipping_penalty_cap < 0 {
            return Err(TakeLaneSpecError::InvalidWeights {
                reason: "削波惩罚与上限不能为负数。".to_string(),
            });
        }
        if self.timing_drift_penalty_per_ms < 0 || self.pitch_deviation_penalty_per_cent < 0 {
            return Err(TakeLaneSpecError::InvalidWeights {
                reason: "时值与音高偏差惩罚系数不能为负数。".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RankTier {
    S,
    A,
    B,
    C,
    D,
}

impl RankTier {
    pub fn from_score(score: i64, archived: bool) -> Self {
        if archived {
            return Self::D;
        }
        if score >= 12_000 {
            Self::S
        } else if score >= 8_500 {
            Self::A
        } else if score >= 5_000 {
            Self::B
        } else if score >= 2_000 {
            Self::C
        } else {
            Self::D
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::S => "S级（母带首选）",
            Self::A => "A级（主候选）",
            Self::B => "B级（备选）",
            Self::C => "C级（需修剪）",
            Self::D => "D级（归档或淘汰）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TakeScoreBreakdown {
    pub total_score: i64,
    pub star_component: i64,
    pub flag_bonus: i64,
    pub completeness_component: i64,
    pub technical_penalty: i64,
    pub tier: RankTier,
}

pub fn evaluate_take_score(
    record: &TakeLaneRecord,
    weights: &RankWeights,
) -> Result<TakeScoreBreakdown, TakeLaneSpecError> {
    weights.validate()?;
    record.metrics.validate()?;

    let star_component = (record.rating.score_bps() * weights.star_weight_bps) / 1000;
    let mut flag_bonus: i64 = 0;
    if record.flags.contains(&QualityFlag::Favorite) {
        flag_bonus = flag_bonus.saturating_add(weights.favorite_bonus);
    }
    if record.flags.contains(&QualityFlag::Pinned) {
        flag_bonus = flag_bonus.saturating_add(weights.pinned_bonus);
    }
    if record.flags.contains(&QualityFlag::BestCandidate) {
        flag_bonus = flag_bonus.saturating_add(weights.best_candidate_bonus);
    }

    let completeness_bps = i64::from(record.metrics.completeness_bps());
    let completeness_base = (completeness_bps * weights.completeness_weight_bps) / 1000;
    let complete_flag_bonus = if record.flags.contains(&QualityFlag::CompleteTake) {
        300
    } else {
        0
    };
    let completeness_component = completeness_base.saturating_add(complete_flag_bonus);

    let clip_penalty = (i64::from(record.metrics.clip_count)
        .saturating_mul(weights.clipping_penalty_per_event))
    .min(weights.clipping_penalty_cap);
    let flag_clip_penalty =
        if record.flags.contains(&QualityFlag::HasClipping) && record.metrics.clip_count == 0 {
            weights.clipping_penalty_per_event
        } else {
            0
        };
    let timing_penalty = i64::from(record.metrics.timing_offset_ms.abs())
        .saturating_mul(weights.timing_drift_penalty_per_ms);
    let flag_timing_penalty = if record.flags.contains(&QualityFlag::HasTimingDrift)
        && record.metrics.timing_offset_ms == 0
    {
        300
    } else {
        0
    };
    let pitch_penalty = i64::from(record.metrics.pitch_deviation_cents.abs())
        .saturating_mul(weights.pitch_deviation_penalty_per_cent);
    let archived_penalty = if record.flags.contains(&QualityFlag::Archived) {
        weights.archived_penalty
    } else {
        0
    };
    let muted_penalty = if record.flags.contains(&QualityFlag::Muted) {
        weights.muted_penalty
    } else {
        0
    };
    let review_penalty = if record.flags.contains(&QualityFlag::NeedsCompReview) {
        weights.review_needed_penalty
    } else {
        0
    };

    let technical_penalty = clip_penalty
        .saturating_add(flag_clip_penalty)
        .saturating_add(timing_penalty)
        .saturating_add(flag_timing_penalty)
        .saturating_add(pitch_penalty)
        .saturating_add(archived_penalty)
        .saturating_add(muted_penalty)
        .saturating_add(review_penalty);

    let total_score = star_component
        .saturating_add(flag_bonus)
        .saturating_add(completeness_component)
        .saturating_sub(technical_penalty);

    let tier = RankTier::from_score(total_score, record.is_archived());
    Ok(TakeScoreBreakdown {
        total_score,
        star_component,
        flag_bonus,
        completeness_component,
        technical_penalty,
        tier,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SortKey {
    CompositeScoreDesc,
    StarRatingDesc,
    StarRatingAsc,
    TakeNumberAsc,
    TakeNumberDesc,
    RecordedOrderAsc,
    RecordedOrderDesc,
    LabelAsc,
    LabelDesc,
    FavoriteFirst,
    CompletenessDesc,
    PeakSafetyDesc,
    ColorIndexAsc,
    LastModifiedDesc,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TieBreaker {
    TakeNumberAsc,
    TakeIdAsc,
    RecordedOrderAsc,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SortSpecification {
    pub primary: SortKey,
    pub secondary: Option<SortKey>,
    pub tertiary: Option<SortKey>,
    pub pinned_first: bool,
    pub archived_last: bool,
    pub tie_breaker: TieBreaker,
}

impl SortSpecification {
    pub fn recommended_comping() -> Self {
        Self {
            primary: SortKey::CompositeScoreDesc,
            secondary: Some(SortKey::StarRatingDesc),
            tertiary: Some(SortKey::TakeNumberAsc),
            pinned_first: true,
            archived_last: true,
            tie_breaker: TieBreaker::TakeIdAsc,
        }
    }

    pub fn by_star_rating() -> Self {
        Self {
            primary: SortKey::StarRatingDesc,
            secondary: Some(SortKey::FavoriteFirst),
            tertiary: Some(SortKey::RecordedOrderAsc),
            pinned_first: true,
            archived_last: true,
            tie_breaker: TieBreaker::TakeNumberAsc,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TakeFilterCriteria {
    pub min_rating: StarRating,
    pub max_rating: StarRating,
    pub required_flags: BTreeSet<QualityFlag>,
    pub excluded_flags: BTreeSet<QualityFlag>,
    pub required_tags: BTreeSet<String>,
    pub excluded_tags: BTreeSet<String>,
    pub max_clip_count: Option<u32>,
    pub require_complete: bool,
    pub include_muted: bool,
    pub include_archived: bool,
}

impl TakeFilterCriteria {
    pub fn allow_all() -> Self {
        Self {
            min_rating: StarRating::Unrated,
            max_rating: StarRating::Five,
            required_flags: BTreeSet::new(),
            excluded_flags: BTreeSet::new(),
            required_tags: BTreeSet::new(),
            excluded_tags: BTreeSet::new(),
            max_clip_count: None,
            require_complete: false,
            include_muted: true,
            include_archived: true,
        }
    }

    pub fn validate(&self) -> Result<(), TakeLaneSpecError> {
        if self.min_rating.as_u8() > self.max_rating.as_u8() {
            return Err(TakeLaneSpecError::InvalidRatingRange {
                min_rating: self.min_rating.as_u8(),
                max_rating: self.max_rating.as_u8(),
            });
        }
        Ok(())
    }

    pub fn matches(&self, record: &TakeLaneRecord) -> bool {
        let r = record.rating.as_u8();
        if r < self.min_rating.as_u8() || r > self.max_rating.as_u8() {
            return false;
        }
        if !self.include_muted && record.is_muted() {
            return false;
        }
        if !self.include_archived && record.is_archived() {
            return false;
        }
        if self.require_complete
            && (!record.flags.contains(&QualityFlag::CompleteTake)
                && record.metrics.completeness_bps() < 10_000)
        {
            return false;
        }
        if let Some(max_clips) = self.max_clip_count
            && record.metrics.clip_count > max_clips
        {
            return false;
        }
        if !self.required_flags.is_subset(&record.flags) {
            return false;
        }
        if !self.excluded_flags.is_disjoint(&record.flags) {
            return false;
        }
        if !self.required_tags.is_subset(&record.tags) {
            return false;
        }
        if !self.excluded_tags.is_disjoint(&record.tags) {
            return false;
        }
        true
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RankedTakeEntry {
    pub rank_position: usize,
    pub record: TakeLaneRecord,
    pub score: TakeScoreBreakdown,
    pub resolved_rgb: ColorRgb,
    pub contrast_milli: u32,
}

fn compare_by_key(
    key: SortKey,
    a: &TakeLaneRecord,
    sa: &TakeScoreBreakdown,
    b: &TakeLaneRecord,
    sb: &TakeScoreBreakdown,
) -> Ordering {
    match key {
        SortKey::CompositeScoreDesc => sb.total_score.cmp(&sa.total_score),
        SortKey::StarRatingDesc => b.rating.as_u8().cmp(&a.rating.as_u8()),
        SortKey::StarRatingAsc => a.rating.as_u8().cmp(&b.rating.as_u8()),
        SortKey::TakeNumberAsc => a.take_number.cmp(&b.take_number),
        SortKey::TakeNumberDesc => b.take_number.cmp(&a.take_number),
        SortKey::RecordedOrderAsc => a.recorded_order.cmp(&b.recorded_order),
        SortKey::RecordedOrderDesc => b.recorded_order.cmp(&a.recorded_order),
        SortKey::LabelAsc => a.label.cmp(&b.label),
        SortKey::LabelDesc => b.label.cmp(&a.label),
        SortKey::FavoriteFirst => b.is_favorite().cmp(&a.is_favorite()),
        SortKey::CompletenessDesc => b
            .metrics
            .completeness_bps()
            .cmp(&a.metrics.completeness_bps()),
        SortKey::PeakSafetyDesc => b
            .metrics
            .peak_headroom_milli()
            .cmp(&a.metrics.peak_headroom_milli()),
        SortKey::ColorIndexAsc => a.color.sort_index().cmp(&b.color.sort_index()),
        SortKey::LastModifiedDesc => b.updated_at_epoch_ms.cmp(&a.updated_at_epoch_ms),
    }
}

fn compare_entries(
    spec: &SortSpecification,
    a: &(TakeLaneRecord, TakeScoreBreakdown),
    b: &(TakeLaneRecord, TakeScoreBreakdown),
) -> Ordering {
    if spec.pinned_first {
        let ord = b.0.is_pinned().cmp(&a.0.is_pinned());
        if ord != Ordering::Equal {
            return ord;
        }
    }
    if spec.archived_last {
        let ord = a.0.is_archived().cmp(&b.0.is_archived());
        if ord != Ordering::Equal {
            return ord;
        }
    }

    let primary_ord = compare_by_key(spec.primary, &a.0, &a.1, &b.0, &b.1);
    if primary_ord != Ordering::Equal {
        return primary_ord;
    }
    if let Some(sec) = spec.secondary {
        let ord = compare_by_key(sec, &a.0, &a.1, &b.0, &b.1);
        if ord != Ordering::Equal {
            return ord;
        }
    }
    if let Some(ter) = spec.tertiary {
        let ord = compare_by_key(ter, &a.0, &a.1, &b.0, &b.1);
        if ord != Ordering::Equal {
            return ord;
        }
    }
    match spec.tie_breaker {
        TieBreaker::TakeNumberAsc => {
            a.0.take_number
                .cmp(&b.0.take_number)
                .then_with(|| a.0.id.cmp(&b.0.id))
        }
        TieBreaker::TakeIdAsc => a.0.id.cmp(&b.0.id),
        TieBreaker::RecordedOrderAsc => {
            a.0.recorded_order
                .cmp(&b.0.recorded_order)
                .then_with(|| a.0.id.cmp(&b.0.id))
        }
    }
}

pub fn assign_lane_color(
    record: &TakeLaneRecord,
    theme: PaletteTheme,
    policy: ColorAssignmentPolicy,
    neighbor_colors: &[ColorRgb],
    sequence_slot: usize,
) -> Result<TakeColorToken, TakeLaneSpecError> {
    let swatches = theme.swatches();
    match policy {
        ColorAssignmentPolicy::SequentialCycle => {
            let idx = sequence_slot % PALETTE_LEN;
            Ok(TakeColorToken::AutoAssigned {
                palette_index: idx as u8,
                rgb: swatches[idx],
                theme,
            })
        }
        ColorAssignmentPolicy::HashStable => {
            let seed = format!(
                "{}:{}:{}",
                record.group_id.get(),
                record.id.get(),
                record.label
            );
            let idx = (fnv1a_hash_str(&seed) as usize) % PALETTE_LEN;
            Ok(TakeColorToken::AutoAssigned {
                palette_index: idx as u8,
                rgb: swatches[idx],
                theme,
            })
        }
        ColorAssignmentPolicy::ContrastOptimized => {
            let bg = theme.canvas_background();
            let mut best_idx = sequence_slot % PALETTE_LEN;
            let mut best_score: i64 = i64::MIN;
            for (idx, swatch) in swatches.iter().enumerate() {
                let min_neighbor_dist = if neighbor_colors.is_empty() {
                    512
                } else {
                    neighbor_colors
                        .iter()
                        .map(|other| swatch.redmean_distance(*other))
                        .min()
                        .unwrap_or(512)
                };
                let contrast = swatch.contrast_ratio_milli(bg);
                let combined = i64::from(min_neighbor_dist) * 4 + i64::from(contrast) / 10;
                if combined > best_score {
                    best_score = combined;
                    best_idx = idx;
                }
            }
            Ok(TakeColorToken::AutoAssigned {
                palette_index: best_idx as u8,
                rgb: swatches[best_idx],
                theme,
            })
        }
        ColorAssignmentPolicy::RatingHeatMapped => {
            let rgb = theme.rating_swatch(record.rating);
            let idx = swatches.iter().position(|c| *c == rgb).unwrap_or(0) as u8;
            Ok(TakeColorToken::AutoAssigned {
                palette_index: idx,
                rgb,
                theme,
            })
        }
        ColorAssignmentPolicy::ManualOnly => {
            if record.color.is_manual_override() {
                Ok(record.color)
            } else {
                Err(TakeLaneSpecError::ManualColorMissing {
                    take_id: record.id.get(),
                })
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColorAuditIssue {
    pub take_id: TakeLaneId,
    pub peer_take_id: Option<TakeLaneId>,
    pub detail_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColorAuditReport {
    pub theme: PaletteTheme,
    pub checked_lanes: usize,
    pub min_contrast_milli: u32,
    pub min_adjacent_distance: u32,
    pub low_contrast_count: usize,
    pub adjacent_collision_count: usize,
    pub issues: Vec<ColorAuditIssue>,
}

pub fn audit_group_colors(
    lanes: &[TakeLaneRecord],
    theme: PaletteTheme,
    min_contrast_milli: u32,
    min_adjacent_distance: u32,
) -> ColorAuditReport {
    let bg = theme.canvas_background();
    let mut issues = Vec::new();
    let mut low_contrast_count = 0usize;
    let mut adjacent_collision_count = 0usize;
    let mut observed_min_contrast = u32::MAX;
    let mut observed_min_distance = u32::MAX;

    for (idx, lane) in lanes.iter().enumerate() {
        let rgb = lane.color.resolve_rgb(theme);
        let contrast = rgb.contrast_ratio_milli(bg);
        if contrast < observed_min_contrast {
            observed_min_contrast = contrast;
        }
        if contrast < min_contrast_milli {
            low_contrast_count += 1;
            issues.push(ColorAuditIssue {
                take_id: lane.id,
                peer_take_id: None,
                detail_zh: format!(
                    "通道 {}（{}）与“{}”背景对比度偏低：{} / 1000（阈值 {}）。",
                    lane.id.get(),
                    rgb.to_hex(),
                    theme.label_zh(),
                    contrast,
                    min_contrast_milli
                ),
            });
        }
        if idx > 0 {
            let prev = &lanes[idx - 1];
            let prev_rgb = prev.color.resolve_rgb(theme);
            let dist = rgb.redmean_distance(prev_rgb);
            if dist < observed_min_distance {
                observed_min_distance = dist;
            }
            if dist < min_adjacent_distance {
                adjacent_collision_count += 1;
                issues.push(ColorAuditIssue {
                    take_id: lane.id,
                    peer_take_id: Some(prev.id),
                    detail_zh: format!(
                        "相邻通道 {} 与 {} 色彩过于接近：距离 {}（阈值 {}）。",
                        prev.id.get(),
                        lane.id.get(),
                        dist,
                        min_adjacent_distance
                    ),
                });
            }
        }
    }

    ColorAuditReport {
        theme,
        checked_lanes: lanes.len(),
        min_contrast_milli: if lanes.is_empty() {
            0
        } else {
            observed_min_contrast
        },
        min_adjacent_distance: if lanes.len() < 2 {
            0
        } else {
            observed_min_distance
        },
        low_contrast_count,
        adjacent_collision_count,
        issues,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupStatistics {
    pub group_id: TakeGroupId,
    pub total_takes: usize,
    pub active_takes: usize,
    pub archived_takes: usize,
    pub favorite_takes: usize,
    pub pinned_takes: usize,
    pub rating_histogram: BTreeMap<u8, usize>,
    pub tier_histogram: BTreeMap<RankTier, usize>,
    pub average_rating_milli: u32,
    pub highest_score: Option<i64>,
    pub best_take_id: Option<TakeLaneId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistrySnapshot {
    pub spec_version: u32,
    pub revision: u64,
    pub records: BTreeMap<TakeLaneId, TakeLaneRecord>,
    pub checksum: u64,
}

impl RegistrySnapshot {
    pub fn compute_checksum(
        spec_version: u32,
        revision: u64,
        records: &BTreeMap<TakeLaneId, TakeLaneRecord>,
    ) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        hash = fnv1a_update_u32(hash, spec_version);
        hash = fnv1a_update_u64(hash, revision);
        hash = fnv1a_update_u64(hash, records.len() as u64);
        for (id, rec) in records {
            hash = fnv1a_update_u64(hash, id.get());
            hash = rec.hash_into(hash);
        }
        hash
    }

    pub fn verify(&self) -> Result<(), TakeLaneSpecError> {
        if self.spec_version != SPEC_VERSION {
            return Err(TakeLaneSpecError::SnapshotVersionMismatch {
                expected: SPEC_VERSION,
                actual: self.spec_version,
            });
        }
        let actual = Self::compute_checksum(self.spec_version, self.revision, &self.records);
        if actual != self.checksum {
            return Err(TakeLaneSpecError::SnapshotChecksumMismatch {
                expected: self.checksum,
                actual,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotDiff {
    pub added_ids: BTreeSet<TakeLaneId>,
    pub removed_ids: BTreeSet<TakeLaneId>,
    pub rating_changed_ids: BTreeSet<TakeLaneId>,
    pub color_changed_ids: BTreeSet<TakeLaneId>,
    pub flags_changed_ids: BTreeSet<TakeLaneId>,
    pub metadata_changed_ids: BTreeSet<TakeLaneId>,
}

pub fn diff_snapshots(before: &RegistrySnapshot, after: &RegistrySnapshot) -> SnapshotDiff {
    let mut added_ids = BTreeSet::new();
    let mut removed_ids = BTreeSet::new();
    let mut rating_changed_ids = BTreeSet::new();
    let mut color_changed_ids = BTreeSet::new();
    let mut flags_changed_ids = BTreeSet::new();
    let mut metadata_changed_ids = BTreeSet::new();

    for id in after.records.keys() {
        if !before.records.contains_key(id) {
            added_ids.insert(*id);
        }
    }
    for id in before.records.keys() {
        if !after.records.contains_key(id) {
            removed_ids.insert(*id);
        }
    }
    for (id, old_rec) in &before.records {
        if let Some(new_rec) = after.records.get(id) {
            if old_rec.rating != new_rec.rating {
                rating_changed_ids.insert(*id);
            }
            if old_rec.color != new_rec.color {
                color_changed_ids.insert(*id);
            }
            if old_rec.flags != new_rec.flags {
                flags_changed_ids.insert(*id);
            }
            if old_rec.label != new_rec.label
                || old_rec.tags != new_rec.tags
                || old_rec.metrics != new_rec.metrics
            {
                metadata_changed_ids.insert(*id);
            }
        }
    }

    SnapshotDiff {
        added_ids,
        removed_ids,
        rating_changed_ids,
        color_changed_ids,
        flags_changed_ids,
        metadata_changed_ids,
    }
}

#[derive(Debug, Clone)]
pub struct TakeLaneRankRegistry {
    records: BTreeMap<TakeLaneId, TakeLaneRecord>,
    theme: PaletteTheme,
    color_policy: ColorAssignmentPolicy,
    weights: RankWeights,
    revision: u64,
    undo_stack: Vec<RegistrySnapshot>,
    redo_stack: Vec<RegistrySnapshot>,
}

impl TakeLaneRankRegistry {
    pub fn new(
        theme: PaletteTheme,
        color_policy: ColorAssignmentPolicy,
        weights: RankWeights,
    ) -> Result<Self, TakeLaneSpecError> {
        weights.validate()?;
        Ok(Self {
            records: BTreeMap::new(),
            theme,
            color_policy,
            weights,
            revision: 0,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        })
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn theme(&self) -> PaletteTheme {
        self.theme
    }

    pub fn color_policy(&self) -> ColorAssignmentPolicy {
        self.color_policy
    }

    pub fn weights(&self) -> RankWeights {
        self.weights
    }

    pub fn len(&self) -> usize {
        self.records.len()
    }

    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    pub fn get(&self, id: TakeLaneId) -> Option<&TakeLaneRecord> {
        self.records.get(&id)
    }

    pub fn snapshot(&self) -> RegistrySnapshot {
        let checksum =
            RegistrySnapshot::compute_checksum(SPEC_VERSION, self.revision, &self.records);
        RegistrySnapshot {
            spec_version: SPEC_VERSION,
            revision: self.revision,
            records: self.records.clone(),
            checksum,
        }
    }

    pub fn restore_snapshot(
        &mut self,
        snapshot: RegistrySnapshot,
    ) -> Result<(), TakeLaneSpecError> {
        snapshot.verify()?;
        self.push_undo_checkpoint();
        self.records = snapshot.records;
        self.revision = snapshot.revision.max(self.revision.saturating_add(1));
        self.redo_stack.clear();
        Ok(())
    }

    fn push_undo_checkpoint(&mut self) {
        let snap = self.snapshot();
        if self.undo_stack.len() >= MAX_UNDO_HISTORY {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(snap);
    }

    fn bump_revision(&mut self) {
        self.revision = self.revision.saturating_add(1);
        self.redo_stack.clear();
    }

    pub fn undo(&mut self) -> Result<(), TakeLaneSpecError> {
        let Some(prev) = self.undo_stack.pop() else {
            return Err(TakeLaneSpecError::EmptyUndoStack);
        };
        let current = self.snapshot();
        self.redo_stack.push(current);
        self.records = prev.records;
        self.revision = prev.revision;
        Ok(())
    }

    pub fn redo(&mut self) -> Result<(), TakeLaneSpecError> {
        let Some(next) = self.redo_stack.pop() else {
            return Err(TakeLaneSpecError::EmptyRedoStack);
        };
        let current = self.snapshot();
        self.undo_stack.push(current);
        self.records = next.records;
        self.revision = next.revision;
        Ok(())
    }

    pub fn set_theme(&mut self, theme: PaletteTheme) {
        if self.theme != theme {
            self.push_undo_checkpoint();
            self.theme = theme;
            self.bump_revision();
        }
    }

    pub fn set_color_policy(&mut self, policy: ColorAssignmentPolicy) {
        if self.color_policy != policy {
            self.push_undo_checkpoint();
            self.color_policy = policy;
            self.bump_revision();
        }
    }

    pub fn register_take(&mut self, mut record: TakeLaneRecord) -> Result<(), TakeLaneSpecError> {
        record.validate()?;
        if self.records.contains_key(&record.id) {
            return Err(TakeLaneSpecError::DuplicateTakeLane {
                take_id: record.id.get(),
            });
        }
        let duplicate_num = self
            .records
            .values()
            .any(|r| r.group_id == record.group_id && r.take_number == record.take_number);
        if duplicate_num {
            return Err(TakeLaneSpecError::DuplicateTakeNumberInGroup {
                group_id: record.group_id.get(),
                take_number: record.take_number,
            });
        }
        let existing_colors: Vec<ColorRgb> = self
            .records
            .values()
            .filter(|r| r.group_id == record.group_id)
            .map(|r| r.color.resolve_rgb(self.theme))
            .collect();
        if !record.color.is_manual_override() {
            record.color = assign_lane_color(
                &record,
                self.theme,
                self.color_policy,
                &existing_colors,
                existing_colors.len(),
            )?;
        }
        self.push_undo_checkpoint();
        record.revision = self.revision.saturating_add(1);
        self.records.insert(record.id, record);
        self.bump_revision();
        Ok(())
    }

    pub fn remove_take(&mut self, id: TakeLaneId) -> Result<TakeLaneRecord, TakeLaneSpecError> {
        let Some(existing) = self.records.get(&id) else {
            return Err(TakeLaneSpecError::TakeLaneNotFound { take_id: id.get() });
        };
        if existing.is_locked() {
            return Err(TakeLaneSpecError::TakeLaneLocked { take_id: id.get() });
        }
        self.push_undo_checkpoint();
        let removed = self
            .records
            .remove(&id)
            .ok_or(TakeLaneSpecError::TakeLaneNotFound { take_id: id.get() })?;
        self.bump_revision();
        Ok(removed)
    }

    pub fn set_rating(
        &mut self,
        id: TakeLaneId,
        rating: StarRating,
        expected_revision: Option<u64>,
        updated_at_epoch_ms: u64,
    ) -> Result<(), TakeLaneSpecError> {
        if let Some(expected) = expected_revision
            && self.revision != expected
        {
            return Err(TakeLaneSpecError::RevisionConflict {
                expected,
                actual: self.revision,
            });
        }
        let Some(current) = self.records.get(&id) else {
            return Err(TakeLaneSpecError::TakeLaneNotFound { take_id: id.get() });
        };
        if current.is_locked() {
            return Err(TakeLaneSpecError::TakeLaneLocked { take_id: id.get() });
        }
        self.push_undo_checkpoint();
        let next_rev = self.revision.saturating_add(1);
        if let Some(rec) = self.records.get_mut(&id) {
            rec.rating = rating;
            rec.updated_at_epoch_ms = updated_at_epoch_ms;
            rec.revision = next_rev;
            if self.color_policy == ColorAssignmentPolicy::RatingHeatMapped
                && !rec.color.is_manual_override()
            {
                rec.color = assign_lane_color(rec, self.theme, self.color_policy, &[], 0)?;
            }
        }
        self.bump_revision();
        Ok(())
    }

    pub fn batch_set_rating(
        &mut self,
        updates: &BTreeMap<TakeLaneId, StarRating>,
        updated_at_epoch_ms: u64,
    ) -> Result<usize, TakeLaneSpecError> {
        for id in updates.keys() {
            let Some(rec) = self.records.get(id) else {
                return Err(TakeLaneSpecError::TakeLaneNotFound { take_id: id.get() });
            };
            if rec.is_locked() {
                return Err(TakeLaneSpecError::TakeLaneLocked { take_id: id.get() });
            }
        }
        if updates.is_empty() {
            return Ok(0);
        }
        self.push_undo_checkpoint();
        let next_rev = self.revision.saturating_add(1);
        let mut count = 0usize;
        for (id, rating) in updates {
            if let Some(rec) = self.records.get_mut(id) {
                rec.rating = *rating;
                rec.updated_at_epoch_ms = updated_at_epoch_ms;
                rec.revision = next_rev;
                if self.color_policy == ColorAssignmentPolicy::RatingHeatMapped
                    && !rec.color.is_manual_override()
                {
                    rec.color = assign_lane_color(rec, self.theme, self.color_policy, &[], 0)?;
                }
                count += 1;
            }
        }
        self.bump_revision();
        Ok(count)
    }

    pub fn set_flag(
        &mut self,
        id: TakeLaneId,
        flag: QualityFlag,
        enabled: bool,
        updated_at_epoch_ms: u64,
    ) -> Result<(), TakeLaneSpecError> {
        let Some(current) = self.records.get(&id) else {
            return Err(TakeLaneSpecError::TakeLaneNotFound { take_id: id.get() });
        };
        if current.is_locked() && flag != QualityFlag::Locked {
            return Err(TakeLaneSpecError::TakeLaneLocked { take_id: id.get() });
        }
        self.push_undo_checkpoint();
        let next_rev = self.revision.saturating_add(1);
        if let Some(rec) = self.records.get_mut(&id) {
            if enabled {
                rec.flags.insert(flag);
            } else {
                rec.flags.remove(&flag);
            }
            rec.updated_at_epoch_ms = updated_at_epoch_ms;
            rec.revision = next_rev;
        }
        self.bump_revision();
        Ok(())
    }

    pub fn set_manual_color(
        &mut self,
        id: TakeLaneId,
        rgb: ColorRgb,
        updated_at_epoch_ms: u64,
    ) -> Result<(), TakeLaneSpecError> {
        let Some(current) = self.records.get(&id) else {
            return Err(TakeLaneSpecError::TakeLaneNotFound { take_id: id.get() });
        };
        if current.is_locked() {
            return Err(TakeLaneSpecError::TakeLaneLocked { take_id: id.get() });
        }
        self.push_undo_checkpoint();
        let next_rev = self.revision.saturating_add(1);
        if let Some(rec) = self.records.get_mut(&id) {
            rec.color = TakeColorToken::CustomRgb(rgb);
            rec.updated_at_epoch_ms = updated_at_epoch_ms;
            rec.revision = next_rev;
        }
        self.bump_revision();
        Ok(())
    }

    pub fn reassign_group_colors(
        &mut self,
        group_id: TakeGroupId,
        policy: ColorAssignmentPolicy,
        preserve_manual: bool,
    ) -> Result<usize, TakeLaneSpecError> {
        let mut group_ids: Vec<(u32, TakeLaneId)> = self
            .records
            .values()
            .filter(|r| r.group_id == group_id)
            .map(|r| (r.take_number, r.id))
            .collect();
        if group_ids.is_empty() {
            return Err(TakeLaneSpecError::GroupNotFound {
                group_id: group_id.get(),
            });
        }
        group_ids.sort();

        self.push_undo_checkpoint();
        let next_rev = self.revision.saturating_add(1);
        let mut neighbor_colors: Vec<ColorRgb> = Vec::new();
        let mut updated = 0usize;

        for (slot, (_, id)) in group_ids.into_iter().enumerate() {
            let Some(rec) = self.records.get(&id).cloned() else {
                continue;
            };
            if preserve_manual && rec.color.is_manual_override() {
                neighbor_colors.push(rec.color.resolve_rgb(self.theme));
                continue;
            }
            if rec.is_locked() {
                neighbor_colors.push(rec.color.resolve_rgb(self.theme));
                continue;
            }
            let assigned = assign_lane_color(&rec, self.theme, policy, &neighbor_colors, slot)?;
            neighbor_colors.push(assigned.resolve_rgb(self.theme));
            if let Some(target) = self.records.get_mut(&id) {
                target.color = assigned;
                target.revision = next_rev;
                updated += 1;
            }
        }
        self.bump_revision();
        Ok(updated)
    }

    pub fn rank_and_sort_group(
        &self,
        group_id: TakeGroupId,
        filter: &TakeFilterCriteria,
        sort: &SortSpecification,
    ) -> Result<Vec<RankedTakeEntry>, TakeLaneSpecError> {
        filter.validate()?;
        let mut candidates: Vec<(TakeLaneRecord, TakeScoreBreakdown)> = Vec::new();
        for rec in self.records.values() {
            if rec.group_id == group_id && filter.matches(rec) {
                let score = evaluate_take_score(rec, &self.weights)?;
                candidates.push((rec.clone(), score));
            }
        }
        candidates.sort_by(|a, b| compare_entries(sort, a, b));

        let bg = self.theme.canvas_background();
        let mut entries = Vec::with_capacity(candidates.len());
        for (idx, (record, score)) in candidates.into_iter().enumerate() {
            let resolved_rgb = record.color.resolve_rgb(self.theme);
            let contrast_milli = resolved_rgb.contrast_ratio_milli(bg);
            entries.push(RankedTakeEntry {
                rank_position: idx + 1,
                record,
                score,
                resolved_rgb,
                contrast_milli,
            });
        }
        Ok(entries)
    }

    pub fn suggest_comp_primary_take(
        &self,
        group_id: TakeGroupId,
    ) -> Result<Option<RankedTakeEntry>, TakeLaneSpecError> {
        let mut filter = TakeFilterCriteria::allow_all();
        filter.include_archived = false;
        filter.include_muted = false;
        let sort = SortSpecification::recommended_comping();
        let ranked = self.rank_and_sort_group(group_id, &filter, &sort)?;
        Ok(ranked.into_iter().next())
    }

    pub fn compute_group_statistics(
        &self,
        group_id: TakeGroupId,
    ) -> Result<GroupStatistics, TakeLaneSpecError> {
        let filter = TakeFilterCriteria::allow_all();
        let sort = SortSpecification::recommended_comping();
        let ranked = self.rank_and_sort_group(group_id, &filter, &sort)?;
        if ranked.is_empty() {
            return Err(TakeLaneSpecError::GroupNotFound {
                group_id: group_id.get(),
            });
        }

        let mut rating_histogram: BTreeMap<u8, usize> = BTreeMap::new();
        let mut tier_histogram: BTreeMap<RankTier, usize> = BTreeMap::new();
        let mut active_takes = 0usize;
        let mut archived_takes = 0usize;
        let mut favorite_takes = 0usize;
        let mut pinned_takes = 0usize;
        let mut rating_sum: u64 = 0;

        for entry in &ranked {
            *rating_histogram
                .entry(entry.record.rating.as_u8())
                .or_insert(0) += 1;
            *tier_histogram.entry(entry.score.tier).or_insert(0) += 1;
            rating_sum += u64::from(entry.record.rating.as_u8());
            if entry.record.is_archived() {
                archived_takes += 1;
            } else {
                active_takes += 1;
            }
            if entry.record.is_favorite() {
                favorite_takes += 1;
            }
            if entry.record.is_pinned() {
                pinned_takes += 1;
            }
        }

        let average_rating_milli = ((rating_sum * 1000) / (ranked.len() as u64)) as u32;
        let best = ranked.first();

        Ok(GroupStatistics {
            group_id,
            total_takes: ranked.len(),
            active_takes,
            archived_takes,
            favorite_takes,
            pinned_takes,
            rating_histogram,
            tier_histogram,
            average_rating_milli,
            highest_score: best.map(|e| e.score.total_score),
            best_take_id: best.map(|e| e.record.id),
        })
    }

    pub fn audit_group_color_harmony(
        &self,
        group_id: TakeGroupId,
    ) -> Result<ColorAuditReport, TakeLaneSpecError> {
        let mut lanes: Vec<TakeLaneRecord> = self
            .records
            .values()
            .filter(|r| r.group_id == group_id)
            .cloned()
            .collect();
        if lanes.is_empty() {
            return Err(TakeLaneSpecError::GroupNotFound {
                group_id: group_id.get(),
            });
        }
        lanes.sort_by_key(|r| (r.take_number, r.id));
        Ok(audit_group_colors(
            &lanes,
            self.theme,
            DEFAULT_MIN_CONTRAST_MILLI,
            DEFAULT_MIN_COLOR_DIST,
        ))
    }

    pub fn render_summary_zh(&self, group_id: TakeGroupId) -> Result<String, TakeLaneSpecError> {
        let stats = self.compute_group_statistics(group_id)?;
        let harmony = self.audit_group_color_harmony(group_id)?;
        let snap = self.snapshot();
        let best_text = match stats.best_take_id {
            Some(id) => format!("{}", id.get()),
            None => "无".to_string(),
        };
        let high_score_text = match stats.highest_score {
            Some(s) => format!("{s}"),
            None => "无".to_string(),
        };
        Ok(format!(
            "分组 {} 统计：共 {} 条录制通道（活跃 {} / 归档 {} / 收藏 {} / 置顶 {}），平均星级 {}.{:03}，最佳候选通道 {}（评分 {}），主题“{}”，策略“{}”，低对比告警 {} 项，相邻撞色 {} 项，校验指纹 {:#018x}。",
            group_id.get(),
            stats.total_takes,
            stats.active_takes,
            stats.archived_takes,
            stats.favorite_takes,
            stats.pinned_takes,
            stats.average_rating_milli / 1000,
            stats.average_rating_milli % 1000,
            best_text,
            high_score_text,
            self.theme.label_zh(),
            self.color_policy.label_zh(),
            harmony.low_contrast_count,
            harmony.adjacent_collision_count,
            snap.checksum
        ))
    }
}

#[cfg(test)]
mod tests;
