use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const BEXT_FIXED_LEN: usize = 602;
const DESCRIPTION_OFFSET: usize = 0;
const DESCRIPTION_LEN: usize = 256;
const ORIGINATOR_OFFSET: usize = 256;
const ORIGINATOR_LEN: usize = 32;
const ORIGINATOR_REF_OFFSET: usize = 288;
const ORIGINATOR_REF_LEN: usize = 32;
const ORIGINATION_DATE_OFFSET: usize = 320;
const ORIGINATION_DATE_LEN: usize = 10;
const ORIGINATION_TIME_OFFSET: usize = 330;
const ORIGINATION_TIME_LEN: usize = 8;
const TIME_REF_OFFSET: usize = 338;
const VERSION_OFFSET: usize = 346;
const UMID_OFFSET: usize = 348;
const UMID_LEN: usize = 64;
const LOUDNESS_OFFSET: usize = 412;
const LOUDNESS_LEN: usize = 10;
const RESERVED_OFFSET: usize = 422;
const RESERVED_LEN: usize = 180;

const LOUDNESS_UNDEFINED_SENTINEL: i16 = 0x7FFF;
const MIN_LOUDNESS_CENTI: i16 = -9999;
const MAX_LOUDNESS_CENTI: i16 = 2000;
const MIN_LRA_CENTI: i16 = 0;
const MAX_LRA_CENTI: i16 = 9999;
const MIN_TRUE_PEAK_CENTI: i16 = -9999;
const MAX_TRUE_PEAK_CENTI: i16 = 2000;
const HISTORY_LOUDNESS_PREFIX: &str = "A=BEXT_V2_LOUDNESS,";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BextVersion {
    V0,
    V1,
    V2,
    Future(u16),
}

impl BextVersion {
    pub fn from_raw_u16(raw: u16) -> Self {
        match raw {
            0 => Self::V0,
            1 => Self::V1,
            2 => Self::V2,
            other => Self::Future(other),
        }
    }

    pub fn to_raw_u16(self) -> u16 {
        match self {
            Self::V0 => 0,
            Self::V1 => 1,
            Self::V2 => 2,
            Self::Future(other) => other,
        }
    }

    pub fn supports_umid(self) -> bool {
        !matches!(self, Self::V0)
    }

    pub fn supports_loudness_fields(self) -> bool {
        matches!(self, Self::V2 | Self::Future(_))
    }

    pub fn label(self) -> String {
        match self {
            Self::V0 => String::from("bext v0"),
            Self::V1 => String::from("bext v1"),
            Self::V2 => String::from("bext v2"),
            Self::Future(v) => format!("bext v{v}"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct FixedPointCenti(i16);

impl FixedPointCenti {
    pub fn from_raw_i16(raw: i16) -> Option<Self> {
        if raw == LOUDNESS_UNDEFINED_SENTINEL {
            None
        } else {
            Some(Self(raw))
        }
    }

    pub fn from_parts(whole: i16, frac: i8) -> Result<Self, BextSpecError> {
        if !(-99..=99).contains(&frac) {
            return Err(BextSpecError::InvalidFixedPointParts {
                detail: format!("百分位小数部分越界: {frac}"),
            });
        }
        if (whole > 0 && frac < 0) || (whole < 0 && frac > 0) {
            return Err(BextSpecError::InvalidFixedPointParts {
                detail: format!("整数部分 {whole} 与小数部分 {frac} 符号不一致"),
            });
        }
        let scaled = whole
            .checked_mul(100)
            .and_then(|v| v.checked_add(i16::from(frac)))
            .ok_or_else(|| BextSpecError::InvalidFixedPointParts {
                detail: format!("定点编码溢出: whole={whole}, frac={frac}"),
            })?;
        if scaled == LOUDNESS_UNDEFINED_SENTINEL {
            return Err(BextSpecError::InvalidFixedPointParts {
                detail: String::from("编码结果与未定义哨兵值 0x7FFF 冲突"),
            });
        }
        Ok(Self(scaled))
    }

    pub fn to_raw_i16(self) -> i16 {
        self.0
    }

    pub fn format_decimal(self) -> String {
        let sign = if self.0 < 0 { "-" } else { "" };
        let abs_val = self.0.unsigned_abs();
        let whole = abs_val / 100;
        let frac = abs_val % 100;
        format!("{sign}{whole}.{frac:02}")
    }

    pub fn parse_decimal(input: &str) -> Result<Self, BextSpecError> {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return Err(BextSpecError::InvalidFixedPointParts {
                detail: String::from("定点数文本为空"),
            });
        }
        let (negative, rest) = if let Some(s) = trimmed.strip_prefix('-') {
            (true, s)
        } else if let Some(s) = trimmed.strip_prefix('+') {
            (false, s)
        } else {
            (false, trimmed)
        };
        let (whole_str, frac_str) = match rest.split_once('.') {
            Some((w, f)) => (w, f),
            None => (rest, "00"),
        };
        if whole_str.is_empty() || !whole_str.bytes().all(|b| b.is_ascii_digit()) {
            return Err(BextSpecError::InvalidFixedPointParts {
                detail: format!("整数部分格式非法: {trimmed}"),
            });
        }
        if frac_str.is_empty()
            || frac_str.len() > 2
            || !frac_str.bytes().all(|b| b.is_ascii_digit())
        {
            return Err(BextSpecError::InvalidFixedPointParts {
                detail: format!("小数部分必须为 1 至 2 位数字: {trimmed}"),
            });
        }
        let whole_u: i16 =
            whole_str
                .parse::<i16>()
                .map_err(|_| BextSpecError::InvalidFixedPointParts {
                    detail: format!("整数部分解析溢出: {trimmed}"),
                })?;
        let frac_u: i8 =
            frac_str
                .parse::<i8>()
                .map_err(|_| BextSpecError::InvalidFixedPointParts {
                    detail: format!("小数部分解析失败: {trimmed}"),
                })?;
        let frac_scaled = if frac_str.len() == 1 {
            frac_u * 10
        } else {
            frac_u
        };
        if negative {
            Self::from_parts(-whole_u, -frac_scaled)
        } else {
            Self::from_parts(whole_u, frac_scaled)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LoudnessFieldKind {
    IntegratedLoudness,
    LoudnessRange,
    MaxTruePeak,
    MaxMomentary,
    MaxShortTerm,
}

impl LoudnessFieldKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::IntegratedLoudness => "整体响度(LUFS)",
            Self::LoudnessRange => "响度范围(LRA)",
            Self::MaxTruePeak => "最大真峰值(dBTP)",
            Self::MaxMomentary => "最大瞬时响度(LUFS)",
            Self::MaxShortTerm => "最大短时响度(LUFS)",
        }
    }

    pub fn short_key(self) -> &'static str {
        match self {
            Self::IntegratedLoudness => "I",
            Self::LoudnessRange => "LRA",
            Self::MaxTruePeak => "TP",
            Self::MaxMomentary => "M",
            Self::MaxShortTerm => "S",
        }
    }

    pub fn all_ordered() -> [Self; 5] {
        [
            Self::IntegratedLoudness,
            Self::LoudnessRange,
            Self::MaxTruePeak,
            Self::MaxMomentary,
            Self::MaxShortTerm,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BextLoudnessFields {
    pub integrated_loudness: Option<FixedPointCenti>,
    pub loudness_range: Option<FixedPointCenti>,
    pub max_true_peak: Option<FixedPointCenti>,
    pub max_momentary: Option<FixedPointCenti>,
    pub max_short_term: Option<FixedPointCenti>,
}

impl BextLoudnessFields {
    pub fn all_undefined() -> Self {
        Self::default()
    }

    pub fn get(&self, kind: LoudnessFieldKind) -> Option<FixedPointCenti> {
        match kind {
            LoudnessFieldKind::IntegratedLoudness => self.integrated_loudness,
            LoudnessFieldKind::LoudnessRange => self.loudness_range,
            LoudnessFieldKind::MaxTruePeak => self.max_true_peak,
            LoudnessFieldKind::MaxMomentary => self.max_momentary,
            LoudnessFieldKind::MaxShortTerm => self.max_short_term,
        }
    }

    pub fn set(&mut self, kind: LoudnessFieldKind, value: Option<FixedPointCenti>) {
        match kind {
            LoudnessFieldKind::IntegratedLoudness => self.integrated_loudness = value,
            LoudnessFieldKind::LoudnessRange => self.loudness_range = value,
            LoudnessFieldKind::MaxTruePeak => self.max_true_peak = value,
            LoudnessFieldKind::MaxMomentary => self.max_momentary = value,
            LoudnessFieldKind::MaxShortTerm => self.max_short_term = value,
        }
    }

    pub fn defined_fields(&self) -> BTreeSet<LoudnessFieldKind> {
        let mut set = BTreeSet::new();
        for kind in LoudnessFieldKind::all_ordered() {
            if self.get(kind).is_some() {
                set.insert(kind);
            }
        }
        set
    }

    pub fn defined_count(&self) -> usize {
        self.defined_fields().len()
    }

    pub fn is_all_undefined(&self) -> bool {
        self.defined_count() == 0
    }

    pub fn validate(&self) -> Result<(), BextSpecError> {
        if let Some(v) = self.integrated_loudness {
            let raw = v.to_raw_i16();
            if !(MIN_LOUDNESS_CENTI..=MAX_LOUDNESS_CENTI).contains(&raw) {
                return Err(BextSpecError::LoudnessOutOfRange {
                    field: LoudnessFieldKind::IntegratedLoudness,
                    value: v.format_decimal(),
                });
            }
        }
        if let Some(v) = self.loudness_range {
            let raw = v.to_raw_i16();
            if raw < MIN_LRA_CENTI {
                return Err(BextSpecError::LoudnessRangeNegative {
                    value: v.format_decimal(),
                });
            }
            if raw > MAX_LRA_CENTI {
                return Err(BextSpecError::LoudnessOutOfRange {
                    field: LoudnessFieldKind::LoudnessRange,
                    value: v.format_decimal(),
                });
            }
        }
        if let Some(v) = self.max_true_peak {
            let raw = v.to_raw_i16();
            if !(MIN_TRUE_PEAK_CENTI..=MAX_TRUE_PEAK_CENTI).contains(&raw) {
                return Err(BextSpecError::LoudnessOutOfRange {
                    field: LoudnessFieldKind::MaxTruePeak,
                    value: v.format_decimal(),
                });
            }
        }
        if let Some(v) = self.max_momentary {
            let raw = v.to_raw_i16();
            if !(MIN_LOUDNESS_CENTI..=MAX_LOUDNESS_CENTI).contains(&raw) {
                return Err(BextSpecError::LoudnessOutOfRange {
                    field: LoudnessFieldKind::MaxMomentary,
                    value: v.format_decimal(),
                });
            }
        }
        if let Some(v) = self.max_short_term {
            let raw = v.to_raw_i16();
            if !(MIN_LOUDNESS_CENTI..=MAX_LOUDNESS_CENTI).contains(&raw) {
                return Err(BextSpecError::LoudnessOutOfRange {
                    field: LoudnessFieldKind::MaxShortTerm,
                    value: v.format_decimal(),
                });
            }
        }
        Ok(())
    }

    pub fn encode_le_bytes(&self) -> [u8; LOUDNESS_LEN] {
        let mut out = [0u8; LOUDNESS_LEN];
        for (idx, kind) in LoudnessFieldKind::all_ordered().into_iter().enumerate() {
            let raw = self
                .get(kind)
                .map_or(LOUDNESS_UNDEFINED_SENTINEL, FixedPointCenti::to_raw_i16);
            let pair = raw.to_le_bytes();
            let pos = idx * 2;
            out[pos] = pair[0];
            out[pos + 1] = pair[1];
        }
        out
    }

    pub fn decode_le_bytes(bytes: &[u8]) -> Result<Self, BextSpecError> {
        if bytes.len() != LOUDNESS_LEN {
            return Err(BextSpecError::ChunkTooShort {
                actual: bytes.len(),
                expected: LOUDNESS_LEN,
            });
        }
        let mut result = Self::all_undefined();
        for (idx, kind) in LoudnessFieldKind::all_ordered().into_iter().enumerate() {
            let pos = idx * 2;
            let raw = i16::from_le_bytes([bytes[pos], bytes[pos + 1]]);
            result.set(kind, FixedPointCenti::from_raw_i16(raw));
        }
        Ok(result)
    }

    pub fn diff(&self, other: &Self) -> BTreeMap<LoudnessFieldKind, (Option<i16>, Option<i16>)> {
        let mut diffs = BTreeMap::new();
        for kind in LoudnessFieldKind::all_ordered() {
            let lhs = self.get(kind).map(FixedPointCenti::to_raw_i16);
            let rhs = other.get(kind).map(FixedPointCenti::to_raw_i16);
            if lhs != rhs {
                diffs.insert(kind, (lhs, rhs));
            }
        }
        diffs
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BextHeaderFields {
    pub description: String,
    pub originator: String,
    pub originator_reference: String,
    pub origination_date: String,
    pub origination_time: String,
    pub time_reference: u64,
    pub umid: [u8; UMID_LEN],
    pub coding_history: String,
}

impl Default for BextHeaderFields {
    fn default() -> Self {
        Self {
            description: String::new(),
            originator: String::new(),
            originator_reference: String::new(),
            origination_date: String::from("2027-01-01"),
            origination_time: String::from("00:00:00"),
            time_reference: 0,
            umid: [0u8; UMID_LEN],
            coding_history: String::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BextRecord {
    pub version: BextVersion,
    pub header: BextHeaderFields,
    pub loudness: BextLoudnessFields,
    pub reserved_nonzero_count: usize,
}

impl BextRecord {
    pub fn new_v2(
        header: BextHeaderFields,
        loudness: BextLoudnessFields,
    ) -> Result<Self, BextSpecError> {
        let record = Self {
            version: BextVersion::V2,
            header,
            loudness,
            reserved_nonzero_count: 0,
        };
        validate_record(&record)?;
        Ok(record)
    }

    pub fn has_nonzero_umid(&self) -> bool {
        self.header.umid.iter().any(|&b| b != 0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadPolicy {
    Strict,
    CompatLenient,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DowngradeMode {
    DropLoudnessFields,
    PreserveInCodingHistory,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompatWarning {
    ReservedBytesNonZero { count: usize },
    LoudnessPresentInLegacyVersion { version: BextVersion },
    UmidPresentInV0,
    UnknownFutureVersion { raw_version: u16 },
    SentinelMixedWithPartialMetrics { defined_count: usize },
}

impl fmt::Display for CompatWarning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ReservedBytesNonZero { count } => {
                write!(f, "保留区存在 {count} 个非零字节，已按兼容模式忽略")
            }
            Self::LoudnessPresentInLegacyVersion { version } => {
                write!(
                    f,
                    "检测到低版本 {} 包含非零响度字节，已按兼容模式清空",
                    version.label()
                )
            }
            Self::UmidPresentInV0 => {
                write!(f, "检测到 bext v0 包含非零 UMID 字段，已按兼容模式忽略")
            }
            Self::UnknownFutureVersion { raw_version } => {
                write!(
                    f,
                    "检测到未定义的高版本 bext v{raw_version}，按 v2 布局解析"
                )
            }
            Self::SentinelMixedWithPartialMetrics { defined_count } => {
                write!(
                    f,
                    "响度字段为部分定义状态（已定义 {defined_count}/5 项，其余为 0x7FFF 哨兵值）"
                )
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BextSpecError {
    ChunkTooShort {
        actual: usize,
        expected: usize,
    },
    InvalidDateFormat {
        value: String,
    },
    InvalidTimeFormat {
        value: String,
    },
    InvalidFixedPointParts {
        detail: String,
    },
    LoudnessOutOfRange {
        field: LoudnessFieldKind,
        value: String,
    },
    LoudnessRangeNegative {
        value: String,
    },
    ReservedNotZero {
        count: usize,
    },
    UnexpectedLoudnessInLegacyVersion {
        version: BextVersion,
    },
    UnexpectedUmidInV0,
    UnknownVersionStrict {
        raw_version: u16,
    },
    AsciiFieldOverflow {
        field: &'static str,
        actual: usize,
        max_len: usize,
    },
    InvalidAsciiByte {
        field: &'static str,
    },
    InvalidDowngradeTarget {
        source: BextVersion,
        target: BextVersion,
    },
    TargetVersionLowerThanV2 {
        version: BextVersion,
    },
    EmptyClipId,
    DuplicateClipId {
        clip_id: String,
    },
    MissingClipId {
        clip_id: String,
    },
}

impl fmt::Display for BextSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ChunkTooShort { actual, expected } => {
                write!(
                    f,
                    "bext 数据块长度不足: 实际 {actual} 字节，至少需要 {expected} 字节"
                )
            }
            Self::InvalidDateFormat { value } => {
                write!(f, "创建日期格式非法（须为 YYYY-MM-DD）: {value}")
            }
            Self::InvalidTimeFormat { value } => {
                write!(f, "创建时间格式非法（须为 HH:MM:SS）: {value}")
            }
            Self::InvalidFixedPointParts { detail } => {
                write!(f, "响度定点编码非法: {detail}")
            }
            Self::LoudnessOutOfRange { field, value } => {
                write!(f, "{} 超出规范允许范围: {value}", field.label())
            }
            Self::LoudnessRangeNegative { value } => {
                write!(f, "响度范围(LRA)不得为负数: {value}")
            }
            Self::ReservedNotZero { count } => {
                write!(f, "bext 保留区必须全零，发现 {count} 个非零字节")
            }
            Self::UnexpectedLoudnessInLegacyVersion { version } => {
                write!(f, "严格模式下禁止 {} 携带非零响度扩展字节", version.label())
            }
            Self::UnexpectedUmidInV0 => {
                write!(f, "严格模式下禁止 bext v0 携带非零 UMID 字段")
            }
            Self::UnknownVersionStrict { raw_version } => {
                write!(f, "严格模式下拒绝未知版本 bext v{raw_version}")
            }
            Self::AsciiFieldOverflow {
                field,
                actual,
                max_len,
            } => {
                write!(
                    f,
                    "ASCII 字段 {field} 超长: 实际 {actual} 字节，上限 {max_len} 字节"
                )
            }
            Self::InvalidAsciiByte { field } => {
                write!(f, "字段 {field} 包含非 ASCII 字节")
            }
            Self::InvalidDowngradeTarget { source, target } => {
                write!(
                    f,
                    "降级目标版本 {} 不低于或等于当前版本 {} 的合法降级路径",
                    target.label(),
                    source.label()
                )
            }
            Self::TargetVersionLowerThanV2 { version } => {
                write!(f, "升级目标必须为 bext v2，当前收到 {}", version.label())
            }
            Self::EmptyClipId => {
                write!(f, "音频片段标识不能为空")
            }
            Self::DuplicateClipId { clip_id } => {
                write!(f, "音频片段标识重复: {clip_id}")
            }
            Self::MissingClipId { clip_id } => {
                write!(f, "账本中不存在音频片段标识: {clip_id}")
            }
        }
    }
}

impl Error for BextSpecError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodeOutcome {
    pub record: BextRecord,
    pub warnings: Vec<CompatWarning>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DowngradeReport {
    pub source_version: BextVersion,
    pub target_version: BextVersion,
    pub record: BextRecord,
    pub dropped_fields: BTreeSet<LoudnessFieldKind>,
    pub preserved_in_history: bool,
    pub warnings: Vec<CompatWarning>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LedgerSummary {
    pub total_clips: usize,
    pub v0_count: usize,
    pub v1_count: usize,
    pub v2_count: usize,
    pub future_count: usize,
    pub clips_with_loudness: usize,
    pub clips_with_full_loudness: usize,
    pub clips_missing_loudness: usize,
}

#[derive(Debug, Clone, Default)]
pub struct BextLoudnessLedger {
    entries: BTreeMap<String, BextRecord>,
}

impl BextLoudnessLedger {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, clip_id: &str, record: BextRecord) -> Result<(), BextSpecError> {
        let trimmed = clip_id.trim();
        if trimmed.is_empty() {
            return Err(BextSpecError::EmptyClipId);
        }
        if self.entries.contains_key(trimmed) {
            return Err(BextSpecError::DuplicateClipId {
                clip_id: String::from(trimmed),
            });
        }
        validate_record(&record)?;
        self.entries.insert(String::from(trimmed), record);
        Ok(())
    }

    pub fn get(&self, clip_id: &str) -> Option<&BextRecord> {
        self.entries.get(clip_id.trim())
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn clip_ids(&self) -> BTreeSet<String> {
        self.entries.keys().cloned().collect()
    }

    pub fn summary(&self) -> LedgerSummary {
        let mut s = LedgerSummary {
            total_clips: self.entries.len(),
            v0_count: 0,
            v1_count: 0,
            v2_count: 0,
            future_count: 0,
            clips_with_loudness: 0,
            clips_with_full_loudness: 0,
            clips_missing_loudness: 0,
        };
        for record in self.entries.values() {
            match record.version {
                BextVersion::V0 => s.v0_count += 1,
                BextVersion::V1 => s.v1_count += 1,
                BextVersion::V2 => s.v2_count += 1,
                BextVersion::Future(_) => s.future_count += 1,
            }
            let count = record.loudness.defined_count();
            if count == 0 {
                s.clips_missing_loudness += 1;
            } else {
                s.clips_with_loudness += 1;
                if count == 5 {
                    s.clips_with_full_loudness += 1;
                }
            }
        }
        s
    }

    pub fn downgrade_all(
        &self,
        target: BextVersion,
        mode: DowngradeMode,
    ) -> Result<BTreeMap<String, DowngradeReport>, BextSpecError> {
        let mut reports = BTreeMap::new();
        for (clip_id, record) in &self.entries {
            let report = downgrade_bext_record(record, target, mode)?;
            reports.insert(clip_id.clone(), report);
        }
        Ok(reports)
    }

    pub fn diff_loudness(
        &self,
        left_id: &str,
        right_id: &str,
    ) -> Result<BTreeMap<LoudnessFieldKind, (Option<i16>, Option<i16>)>, BextSpecError> {
        let left =
            self.entries
                .get(left_id.trim())
                .ok_or_else(|| BextSpecError::MissingClipId {
                    clip_id: String::from(left_id.trim()),
                })?;
        let right =
            self.entries
                .get(right_id.trim())
                .ok_or_else(|| BextSpecError::MissingClipId {
                    clip_id: String::from(right_id.trim()),
                })?;
        Ok(left.loudness.diff(&right.loudness))
    }
}

pub fn decode_bext_chunk(bytes: &[u8], policy: ReadPolicy) -> Result<DecodeOutcome, BextSpecError> {
    if bytes.len() < BEXT_FIXED_LEN {
        return Err(BextSpecError::ChunkTooShort {
            actual: bytes.len(),
            expected: BEXT_FIXED_LEN,
        });
    }

    let mut warnings = Vec::new();
    let raw_version = u16::from_le_bytes([bytes[VERSION_OFFSET], bytes[VERSION_OFFSET + 1]]);
    let version = BextVersion::from_raw_u16(raw_version);
    if let BextVersion::Future(v) = version {
        match policy {
            ReadPolicy::Strict => {
                return Err(BextSpecError::UnknownVersionStrict { raw_version: v });
            }
            ReadPolicy::CompatLenient => {
                warnings.push(CompatWarning::UnknownFutureVersion { raw_version: v });
            }
        }
    }

    let description = read_padded_ascii(
        &bytes[DESCRIPTION_OFFSET..DESCRIPTION_OFFSET + DESCRIPTION_LEN],
        "Description",
    )?;
    let originator = read_padded_ascii(
        &bytes[ORIGINATOR_OFFSET..ORIGINATOR_OFFSET + ORIGINATOR_LEN],
        "Originator",
    )?;
    let originator_reference = read_padded_ascii(
        &bytes[ORIGINATOR_REF_OFFSET..ORIGINATOR_REF_OFFSET + ORIGINATOR_REF_LEN],
        "OriginatorReference",
    )?;
    let origination_date = read_padded_ascii(
        &bytes[ORIGINATION_DATE_OFFSET..ORIGINATION_DATE_OFFSET + ORIGINATION_DATE_LEN],
        "OriginationDate",
    )?;
    let origination_time = read_padded_ascii(
        &bytes[ORIGINATION_TIME_OFFSET..ORIGINATION_TIME_OFFSET + ORIGINATION_TIME_LEN],
        "OriginationTime",
    )?;

    validate_date_format(&origination_date)?;
    validate_time_format(&origination_time)?;

    let time_ref_slice = &bytes[TIME_REF_OFFSET..TIME_REF_OFFSET + 8];
    let time_reference = u64::from_le_bytes([
        time_ref_slice[0],
        time_ref_slice[1],
        time_ref_slice[2],
        time_ref_slice[3],
        time_ref_slice[4],
        time_ref_slice[5],
        time_ref_slice[6],
        time_ref_slice[7],
    ]);

    let mut umid = [0u8; UMID_LEN];
    umid.copy_from_slice(&bytes[UMID_OFFSET..UMID_OFFSET + UMID_LEN]);
    let has_umid = umid.iter().any(|&b| b != 0);
    if !version.supports_umid() && has_umid {
        match policy {
            ReadPolicy::Strict => return Err(BextSpecError::UnexpectedUmidInV0),
            ReadPolicy::CompatLenient => warnings.push(CompatWarning::UmidPresentInV0),
        }
    }

    let loudness_slice = &bytes[LOUDNESS_OFFSET..LOUDNESS_OFFSET + LOUDNESS_LEN];
    let loudness = if version.supports_loudness_fields() {
        let decoded = BextLoudnessFields::decode_le_bytes(loudness_slice)?;
        decoded.validate()?;
        let defined = decoded.defined_count();
        if defined > 0 && defined < 5 {
            warnings.push(CompatWarning::SentinelMixedWithPartialMetrics {
                defined_count: defined,
            });
        }
        decoded
    } else {
        if loudness_slice.iter().any(|&b| b != 0) {
            match policy {
                ReadPolicy::Strict => {
                    return Err(BextSpecError::UnexpectedLoudnessInLegacyVersion { version });
                }
                ReadPolicy::CompatLenient => {
                    warnings.push(CompatWarning::LoudnessPresentInLegacyVersion { version });
                }
            }
        }
        BextLoudnessFields::all_undefined()
    };

    let reserved_slice = &bytes[RESERVED_OFFSET..RESERVED_OFFSET + RESERVED_LEN];
    let reserved_nonzero_count = reserved_slice.iter().filter(|&&b| b != 0).count();
    if reserved_nonzero_count > 0 {
        match policy {
            ReadPolicy::Strict => {
                return Err(BextSpecError::ReservedNotZero {
                    count: reserved_nonzero_count,
                });
            }
            ReadPolicy::CompatLenient => {
                warnings.push(CompatWarning::ReservedBytesNonZero {
                    count: reserved_nonzero_count,
                });
            }
        }
    }

    let coding_history = read_coding_history(&bytes[BEXT_FIXED_LEN..])?;

    Ok(DecodeOutcome {
        record: BextRecord {
            version,
            header: BextHeaderFields {
                description,
                originator,
                originator_reference,
                origination_date,
                origination_time,
                time_reference,
                umid,
                coding_history,
            },
            loudness,
            reserved_nonzero_count,
        },
        warnings,
    })
}

pub fn encode_bext_chunk(record: &BextRecord) -> Result<Vec<u8>, BextSpecError> {
    validate_record(record)?;
    let history_bytes = record.header.coding_history.as_bytes();
    let mut out = vec![0u8; BEXT_FIXED_LEN + history_bytes.len()];

    write_padded_ascii(
        &mut out[DESCRIPTION_OFFSET..DESCRIPTION_OFFSET + DESCRIPTION_LEN],
        &record.header.description,
        "Description",
    )?;
    write_padded_ascii(
        &mut out[ORIGINATOR_OFFSET..ORIGINATOR_OFFSET + ORIGINATOR_LEN],
        &record.header.originator,
        "Originator",
    )?;
    write_padded_ascii(
        &mut out[ORIGINATOR_REF_OFFSET..ORIGINATOR_REF_OFFSET + ORIGINATOR_REF_LEN],
        &record.header.originator_reference,
        "OriginatorReference",
    )?;
    write_padded_ascii(
        &mut out[ORIGINATION_DATE_OFFSET..ORIGINATION_DATE_OFFSET + ORIGINATION_DATE_LEN],
        &record.header.origination_date,
        "OriginationDate",
    )?;
    write_padded_ascii(
        &mut out[ORIGINATION_TIME_OFFSET..ORIGINATION_TIME_OFFSET + ORIGINATION_TIME_LEN],
        &record.header.origination_time,
        "OriginationTime",
    )?;

    let time_bytes = record.header.time_reference.to_le_bytes();
    out[TIME_REF_OFFSET..TIME_REF_OFFSET + 8].copy_from_slice(&time_bytes);

    let version_bytes = record.version.to_raw_u16().to_le_bytes();
    out[VERSION_OFFSET..VERSION_OFFSET + 2].copy_from_slice(&version_bytes);

    if record.version.supports_umid() {
        out[UMID_OFFSET..UMID_OFFSET + UMID_LEN].copy_from_slice(&record.header.umid);
    }

    if record.version.supports_loudness_fields() {
        let loud_bytes = record.loudness.encode_le_bytes();
        out[LOUDNESS_OFFSET..LOUDNESS_OFFSET + LOUDNESS_LEN].copy_from_slice(&loud_bytes);
    }

    if !history_bytes.is_empty() {
        out[BEXT_FIXED_LEN..BEXT_FIXED_LEN + history_bytes.len()].copy_from_slice(history_bytes);
    }

    Ok(out)
}

pub fn downgrade_bext_record(
    record: &BextRecord,
    target: BextVersion,
    mode: DowngradeMode,
) -> Result<DowngradeReport, BextSpecError> {
    if matches!(target, BextVersion::Future(_))
        || target.to_raw_u16() >= record.version.to_raw_u16()
    {
        return Err(BextSpecError::InvalidDowngradeTarget {
            source: record.version,
            target,
        });
    }

    let mut downgraded = record.clone();
    let mut warnings = Vec::new();
    let dropped_fields = record.loudness.defined_fields();
    let mut preserved_in_history = false;

    if !target.supports_loudness_fields() && !dropped_fields.is_empty() {
        if matches!(mode, DowngradeMode::PreserveInCodingHistory) {
            let tag = format_coding_history_loudness_tag(&record.loudness);
            if !downgraded.header.coding_history.is_empty()
                && !downgraded.header.coding_history.ends_with("\r\n")
            {
                downgraded.header.coding_history.push_str("\r\n");
            }
            downgraded.header.coding_history.push_str(&tag);
            downgraded.header.coding_history.push_str("\r\n");
            preserved_in_history = true;
        }
        downgraded.loudness = BextLoudnessFields::all_undefined();
    }

    if !target.supports_umid() && downgraded.has_nonzero_umid() {
        downgraded.header.umid = [0u8; UMID_LEN];
        warnings.push(CompatWarning::UmidPresentInV0);
    }

    downgraded.version = target;
    downgraded.reserved_nonzero_count = 0;

    Ok(DowngradeReport {
        source_version: record.version,
        target_version: target,
        record: downgraded,
        dropped_fields,
        preserved_in_history,
        warnings,
    })
}

pub fn upgrade_bext_to_v2(
    record: &BextRecord,
    loudness: BextLoudnessFields,
) -> Result<BextRecord, BextSpecError> {
    if !matches!(
        record.version,
        BextVersion::V0 | BextVersion::V1 | BextVersion::V2
    ) {
        return Err(BextSpecError::TargetVersionLowerThanV2 {
            version: record.version,
        });
    }
    loudness.validate()?;
    let upgraded = BextRecord {
        version: BextVersion::V2,
        header: record.header.clone(),
        loudness,
        reserved_nonzero_count: 0,
    };
    validate_record(&upgraded)?;
    Ok(upgraded)
}

pub fn format_coding_history_loudness_tag(loudness: &BextLoudnessFields) -> String {
    let mut parts = Vec::new();
    for kind in LoudnessFieldKind::all_ordered() {
        if let Some(val) = loudness.get(kind) {
            parts.push(format!("{}={}", kind.short_key(), val.format_decimal()));
        }
    }
    format!("{HISTORY_LOUDNESS_PREFIX}{}", parts.join(","))
}

pub fn extract_loudness_from_coding_history(history: &str) -> Option<BextLoudnessFields> {
    for raw_line in history.lines() {
        let line = raw_line.trim();
        let Some(payload) = line.strip_prefix(HISTORY_LOUDNESS_PREFIX) else {
            continue;
        };
        let mut loudness = BextLoudnessFields::all_undefined();
        let mut parsed_any = false;
        for token in payload.split(',') {
            let Some((key, val_str)) = token.split_once('=') else {
                continue;
            };
            let Ok(parsed) = FixedPointCenti::parse_decimal(val_str) else {
                continue;
            };
            match key.trim() {
                "I" => {
                    loudness.integrated_loudness = Some(parsed);
                    parsed_any = true;
                }
                "LRA" => {
                    loudness.loudness_range = Some(parsed);
                    parsed_any = true;
                }
                "TP" => {
                    loudness.max_true_peak = Some(parsed);
                    parsed_any = true;
                }
                "M" => {
                    loudness.max_momentary = Some(parsed);
                    parsed_any = true;
                }
                "S" => {
                    loudness.max_short_term = Some(parsed);
                    parsed_any = true;
                }
                _ => {}
            }
        }
        if parsed_any && loudness.validate().is_ok() {
            return Some(loudness);
        }
    }
    None
}

fn validate_record(record: &BextRecord) -> Result<(), BextSpecError> {
    validate_ascii_field(&record.header.description, DESCRIPTION_LEN, "Description")?;
    validate_ascii_field(&record.header.originator, ORIGINATOR_LEN, "Originator")?;
    validate_ascii_field(
        &record.header.originator_reference,
        ORIGINATOR_REF_LEN,
        "OriginatorReference",
    )?;
    validate_ascii_field(
        &record.header.origination_date,
        ORIGINATION_DATE_LEN,
        "OriginationDate",
    )?;
    validate_ascii_field(
        &record.header.origination_time,
        ORIGINATION_TIME_LEN,
        "OriginationTime",
    )?;
    validate_date_format(&record.header.origination_date)?;
    validate_time_format(&record.header.origination_time)?;
    if !record.header.coding_history.is_ascii() {
        return Err(BextSpecError::InvalidAsciiByte {
            field: "CodingHistory",
        });
    }
    if record.version.supports_loudness_fields() {
        record.loudness.validate()?;
    }
    Ok(())
}

fn validate_ascii_field(
    value: &str,
    max_len: usize,
    field: &'static str,
) -> Result<(), BextSpecError> {
    if !value.is_ascii() {
        return Err(BextSpecError::InvalidAsciiByte { field });
    }
    if value.len() > max_len {
        return Err(BextSpecError::AsciiFieldOverflow {
            field,
            actual: value.len(),
            max_len,
        });
    }
    Ok(())
}

fn read_padded_ascii(slice: &[u8], field: &'static str) -> Result<String, BextSpecError> {
    let end = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
    let content = &slice[..end];
    if !content.is_ascii() {
        return Err(BextSpecError::InvalidAsciiByte { field });
    }
    let text =
        std::str::from_utf8(content).map_err(|_| BextSpecError::InvalidAsciiByte { field })?;
    Ok(String::from(text))
}

fn write_padded_ascii(
    dest: &mut [u8],
    value: &str,
    field: &'static str,
) -> Result<(), BextSpecError> {
    validate_ascii_field(value, dest.len(), field)?;
    dest.fill(0);
    let raw = value.as_bytes();
    dest[..raw.len()].copy_from_slice(raw);
    Ok(())
}

fn read_coding_history(slice: &[u8]) -> Result<String, BextSpecError> {
    let end = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
    let content = &slice[..end];
    if !content.is_ascii() {
        return Err(BextSpecError::InvalidAsciiByte {
            field: "CodingHistory",
        });
    }
    let text = std::str::from_utf8(content).map_err(|_| BextSpecError::InvalidAsciiByte {
        field: "CodingHistory",
    })?;
    Ok(String::from(text))
}

fn validate_date_format(value: &str) -> Result<(), BextSpecError> {
    let bytes = value.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return Err(BextSpecError::InvalidDateFormat {
            value: String::from(value),
        });
    }
    let digit_ok = bytes
        .iter()
        .enumerate()
        .all(|(i, &b)| i == 4 || i == 7 || b.is_ascii_digit());
    if !digit_ok {
        return Err(BextSpecError::InvalidDateFormat {
            value: String::from(value),
        });
    }
    let month = parse_two_digits(bytes[5], bytes[6]);
    let day = parse_two_digits(bytes[8], bytes[9]);
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return Err(BextSpecError::InvalidDateFormat {
            value: String::from(value),
        });
    }
    Ok(())
}

fn validate_time_format(value: &str) -> Result<(), BextSpecError> {
    let bytes = value.as_bytes();
    if bytes.len() != 8 || bytes[2] != b':' || bytes[5] != b':' {
        return Err(BextSpecError::InvalidTimeFormat {
            value: String::from(value),
        });
    }
    let digit_ok = bytes
        .iter()
        .enumerate()
        .all(|(i, &b)| i == 2 || i == 5 || b.is_ascii_digit());
    if !digit_ok {
        return Err(BextSpecError::InvalidTimeFormat {
            value: String::from(value),
        });
    }
    let hour = parse_two_digits(bytes[0], bytes[1]);
    let min = parse_two_digits(bytes[3], bytes[4]);
    let sec = parse_two_digits(bytes[6], bytes[7]);
    if hour > 23 || min > 59 || sec > 59 {
        return Err(BextSpecError::InvalidTimeFormat {
            value: String::from(value),
        });
    }
    Ok(())
}

fn parse_two_digits(tens: u8, ones: u8) -> u8 {
    (tens - b'0') * 10 + (ones - b'0')
}

#[cfg(test)]
mod tests;
