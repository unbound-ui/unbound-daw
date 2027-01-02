use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const CHUNK_MAGIC: [u8; 4] = *b"UBDC";
const V1_HEADER_LEN: usize = 22;
const V2_HEADER_LEN: usize = 30;
const V3_HEADER_LEN: usize = 48;
const V3_TRAILER_LEN: usize = 4;
const COMMON_PREFIX_LEN: usize = 18;

const DEFAULT_MAX_RAW_BYTES: usize = 64 * 1024 * 1024;
const DEFAULT_MAX_COMPRESSED_BYTES: usize = 64 * 1024 * 1024;
const DEFAULT_MAX_EXPANSION_RATIO: usize = 128;
const DEFAULT_MAX_METADATA_ENTRIES: usize = 128;
const DEFAULT_MAX_KEY_LEN: usize = 128;
const DEFAULT_MAX_VALUE_LEN: usize = 2048;
const DEFAULT_MAX_PLUGIN_ID_LEN: usize = 256;
const DEFAULT_WRAP_WIDTH: usize = 76;

const LZ_WINDOW_SIZE: usize = 4096;
const LZ_MIN_MATCH: usize = 4;
const LZ_MAX_MATCH: usize = 130;
const LZ_MAX_LITERAL_RUN: usize = 128;
const LZ_HASH_BUCKETS: usize = 1024;

const RLE_MAX_LITERAL_RUN: usize = 128;
const RLE_MAX_REPEAT_RUN: usize = 130;

const CRC32_IEEE_POLY: u32 = 0xEDB8_8320;
const CRC32C_CASTAGNOLI_POLY: u32 = 0x82F6_3B78;

const BASE64_STANDARD_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const BASE64_URL_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

const ENVELOPE_BEGIN_TAG: &str = "-----BEGIN UNBOUND PLUGIN CHUNK-----";
const ENVELOPE_END_TAG: &str = "-----END UNBOUND PLUGIN CHUNK-----";

const FLAG_ENCRYPTED_HINT: u16 = 1 << 0;
const FLAG_BIG_ENDIAN_ORIGIN: u16 = 1 << 1;
const FLAG_PRESET_SNAPSHOT: u16 = 1 << 2;
const FLAG_FACTORY_DEFAULT: u16 = 1 << 3;
const FLAG_BYPASS_HINT: u16 = 1 << 4;
const FLAG_CONTAINS_METADATA: u16 = 1 << 5;
const FLAG_HAS_MIGRATION_TRAIL: u16 = 1 << 6;
const FLAG_STRICT_CANONICAL: u16 = 1 << 7;
const FLAG_KNOWN_MASK: u16 = FLAG_ENCRYPTED_HINT
    | FLAG_BIG_ENDIAN_ORIGIN
    | FLAG_PRESET_SNAPSHOT
    | FLAG_FACTORY_DEFAULT
    | FLAG_BYPASS_HINT
    | FLAG_CONTAINS_METADATA
    | FLAG_HAS_MIGRATION_TRAIL
    | FLAG_STRICT_CANONICAL;

const SCHEMA_MINOR_CURRENT: u16 = 1;

const fn build_crc_table(poly: u32) -> [u32; 256] {
    let mut table = [0u32; 256];
    let mut idx = 0usize;
    while idx < 256 {
        let mut crc = idx as u32;
        let mut bit = 0usize;
        while bit < 8 {
            if (crc & 1) != 0 {
                crc = (crc >> 1) ^ poly;
            } else {
                crc >>= 1;
            }
            bit += 1;
        }
        table[idx] = crc;
        idx += 1;
    }
    table
}

const CRC32_IEEE_TABLE: [u32; 256] = build_crc_table(CRC32_IEEE_POLY);
const CRC32C_TABLE: [u32; 256] = build_crc_table(CRC32C_CASTAGNOLI_POLY);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChunkSpecErrorKind {
    InvalidMagic,
    UnsupportedVersion,
    UnknownFormatCode,
    UnknownCompressionCode,
    UnknownIntegrityCode,
    UnknownFlags,
    TruncatedFrame,
    TrailingBytes,
    LengthMismatch,
    DecompressionLimitExceeded,
    CorruptRleStream,
    CorruptLzStream,
    InvalidBase64Char,
    InvalidBase64Length,
    InvalidBase64Padding,
    HeaderChecksumMismatch,
    PayloadChecksumMismatch,
    TotalFrameChecksumMismatch,
    InvalidEnvelope,
    InvalidMetadata,
    InvalidPluginId,
    Utf8DecodeFailed,
    PolicyViolation,
    IncompatibleMigration,
    DowngradeRejected,
    DuplicateEntry,
    EntryNotFound,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChunkSpecError {
    pub kind: ChunkSpecErrorKind,
    pub message: String,
    pub offset: Option<usize>,
}

impl ChunkSpecError {
    pub fn new(kind: ChunkSpecErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
            offset: None,
        }
    }

    pub fn with_offset(
        kind: ChunkSpecErrorKind,
        message: impl Into<String>,
        offset: usize,
    ) -> Self {
        Self {
            kind,
            message: message.into(),
            offset: Some(offset),
        }
    }

    pub fn kind(&self) -> ChunkSpecErrorKind {
        self.kind
    }

    pub fn message(&self) -> &str {
        &self.message
    }

    pub fn offset(&self) -> Option<usize> {
        self.offset
    }
}

impl fmt::Display for ChunkSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.offset {
            Some(pos) => write!(f, "{}（字节偏移 {}）", self.message, pos),
            None => write!(f, "{}", self.message),
        }
    }
}

impl std::error::Error for ChunkSpecError {}

pub type ChunkResult<T> = Result<T, ChunkSpecError>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChunkSchemaVersion {
    V1,
    V2,
    V3,
}

impl ChunkSchemaVersion {
    pub fn code(self) -> u8 {
        match self {
            Self::V1 => 1,
            Self::V2 => 2,
            Self::V3 => 3,
        }
    }

    pub fn from_code(code: u8) -> ChunkResult<Self> {
        match code {
            1 => Ok(Self::V1),
            2 => Ok(Self::V2),
            3 => Ok(Self::V3),
            other => Err(ChunkSpecError::new(
                ChunkSpecErrorKind::UnsupportedVersion,
                format!("不支持的状态块帧头版本号：{}", other),
            )),
        }
    }

    pub fn header_len(self) -> usize {
        match self {
            Self::V1 => V1_HEADER_LEN,
            Self::V2 => V2_HEADER_LEN,
            Self::V3 => V3_HEADER_LEN,
        }
    }

    pub fn trailer_len(self) -> usize {
        match self {
            Self::V3 => V3_TRAILER_LEN,
            Self::V1 | Self::V2 => 0,
        }
    }

    pub fn supports_metadata(self) -> bool {
        matches!(self, Self::V3)
    }

    pub fn supports_header_checksum(self) -> bool {
        matches!(self, Self::V2 | Self::V3)
    }

    pub fn supports_total_checksum(self) -> bool {
        matches!(self, Self::V3)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::V1 => "v1",
            Self::V2 => "v2",
            Self::V3 => "v3",
        }
    }

    pub fn parse_label(text: &str) -> ChunkResult<Self> {
        match text.trim().to_ascii_lowercase().as_str() {
            "v1" | "1" => Ok(Self::V1),
            "v2" | "2" => Ok(Self::V2),
            "v3" | "3" => Ok(Self::V3),
            other => Err(ChunkSpecError::new(
                ChunkSpecErrorKind::UnsupportedVersion,
                format!("无法识别的状态块版本标签：{}", other),
            )),
        }
    }

    pub fn rank(self) -> u8 {
        self.code()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PluginBinaryFormat {
    LegacyRaw,
    Vst3,
    Au,
    Clap,
    Lv2,
    NativeBinary,
}

impl PluginBinaryFormat {
    pub fn code(self) -> u8 {
        match self {
            Self::LegacyRaw => 0,
            Self::Vst3 => 1,
            Self::Au => 2,
            Self::Clap => 3,
            Self::Lv2 => 4,
            Self::NativeBinary => 5,
        }
    }

    pub fn from_code(code: u8) -> ChunkResult<Self> {
        match code {
            0 => Ok(Self::LegacyRaw),
            1 => Ok(Self::Vst3),
            2 => Ok(Self::Au),
            3 => Ok(Self::Clap),
            4 => Ok(Self::Lv2),
            5 => Ok(Self::NativeBinary),
            other => Err(ChunkSpecError::new(
                ChunkSpecErrorKind::UnknownFormatCode,
                format!("未知的插件二进制格式编码：{}", other),
            )),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::LegacyRaw => "legacy_raw",
            Self::Vst3 => "vst3",
            Self::Au => "au",
            Self::Clap => "clap",
            Self::Lv2 => "lv2",
            Self::NativeBinary => "native_binary",
        }
    }

    pub fn parse_label(text: &str) -> ChunkResult<Self> {
        match text.trim().to_ascii_lowercase().as_str() {
            "legacy_raw" | "legacy" | "raw" => Ok(Self::LegacyRaw),
            "vst3" => Ok(Self::Vst3),
            "au" | "audiounit" => Ok(Self::Au),
            "clap" => Ok(Self::Clap),
            "lv2" => Ok(Self::Lv2),
            "native_binary" | "native" => Ok(Self::NativeBinary),
            other => Err(ChunkSpecError::new(
                ChunkSpecErrorKind::UnknownFormatCode,
                format!("无法识别的插件格式名称：{}", other),
            )),
        }
    }

    pub fn requires_metadata_bridge(self, target: Self) -> bool {
        if self == target {
            return false;
        }
        matches!(
            (self, target),
            (Self::Vst3, Self::Au)
                | (Self::Au, Self::Vst3)
                | (Self::Lv2, Self::Vst3)
                | (Self::Vst3, Self::Lv2)
                | (Self::Lv2, Self::Au)
                | (Self::Au, Self::Lv2)
        )
    }

    pub fn all_formats() -> [Self; 6] {
        [
            Self::LegacyRaw,
            Self::Vst3,
            Self::Au,
            Self::Clap,
            Self::Lv2,
            Self::NativeBinary,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CompressionAlgorithm {
    None,
    Rle,
    Lz77Lite,
    Auto,
}

impl CompressionAlgorithm {
    pub fn code(self) -> ChunkResult<u8> {
        match self {
            Self::None => Ok(0),
            Self::Rle => Ok(1),
            Self::Lz77Lite => Ok(2),
            Self::Auto => Err(ChunkSpecError::new(
                ChunkSpecErrorKind::UnknownCompressionCode,
                "自动选择策略不能直接写入二进制帧头编码",
            )),
        }
    }

    pub fn from_code(code: u8) -> ChunkResult<Self> {
        match code {
            0 => Ok(Self::None),
            1 => Ok(Self::Rle),
            2 => Ok(Self::Lz77Lite),
            other => Err(ChunkSpecError::new(
                ChunkSpecErrorKind::UnknownCompressionCode,
                format!("未知的压缩算法编码：{}", other),
            )),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Rle => "rle",
            Self::Lz77Lite => "lz77_lite",
            Self::Auto => "auto",
        }
    }

    pub fn parse_label(text: &str) -> ChunkResult<Self> {
        match text.trim().to_ascii_lowercase().as_str() {
            "none" | "store" => Ok(Self::None),
            "rle" => Ok(Self::Rle),
            "lz77_lite" | "lz77" | "lz" => Ok(Self::Lz77Lite),
            "auto" => Ok(Self::Auto),
            other => Err(ChunkSpecError::new(
                ChunkSpecErrorKind::UnknownCompressionCode,
                format!("无法识别的压缩算法名称：{}", other),
            )),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Base64Variant {
    Standard,
    StandardNoPad,
    UrlSafe,
    UrlSafeNoPad,
}

impl Base64Variant {
    pub fn alphabet(self) -> &'static [u8; 64] {
        match self {
            Self::Standard | Self::StandardNoPad => BASE64_STANDARD_ALPHABET,
            Self::UrlSafe | Self::UrlSafeNoPad => BASE64_URL_ALPHABET,
        }
    }

    pub fn uses_padding(self) -> bool {
        matches!(self, Self::Standard | Self::UrlSafe)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::StandardNoPad => "standard_no_pad",
            Self::UrlSafe => "url_safe",
            Self::UrlSafeNoPad => "url_safe_no_pad",
        }
    }

    pub fn parse_label(text: &str) -> ChunkResult<Self> {
        match text.trim().to_ascii_lowercase().as_str() {
            "standard" | "std" => Ok(Self::Standard),
            "standard_no_pad" | "std_no_pad" => Ok(Self::StandardNoPad),
            "url_safe" | "url" => Ok(Self::UrlSafe),
            "url_safe_no_pad" | "url_no_pad" => Ok(Self::UrlSafeNoPad),
            other => Err(ChunkSpecError::new(
                ChunkSpecErrorKind::InvalidBase64Char,
                format!("无法识别的 Base64 变体名称：{}", other),
            )),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum IntegrityAlgorithm {
    Crc32Ieee,
    Crc32cCastagnoli,
}

impl IntegrityAlgorithm {
    pub fn code(self) -> u8 {
        match self {
            Self::Crc32Ieee => 0,
            Self::Crc32cCastagnoli => 1,
        }
    }

    pub fn from_code(code: u8) -> ChunkResult<Self> {
        match code {
            0 => Ok(Self::Crc32Ieee),
            1 => Ok(Self::Crc32cCastagnoli),
            other => Err(ChunkSpecError::new(
                ChunkSpecErrorKind::UnknownIntegrityCode,
                format!("未知的完整性校验算法编码：{}", other),
            )),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Crc32Ieee => "crc32_ieee",
            Self::Crc32cCastagnoli => "crc32c",
        }
    }

    pub fn parse_label(text: &str) -> ChunkResult<Self> {
        match text.trim().to_ascii_lowercase().as_str() {
            "crc32_ieee" | "crc32" | "ieee" => Ok(Self::Crc32Ieee),
            "crc32c" | "castagnoli" => Ok(Self::Crc32cCastagnoli),
            other => Err(ChunkSpecError::new(
                ChunkSpecErrorKind::UnknownIntegrityCode,
                format!("无法识别的完整性校验算法名称：{}", other),
            )),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ChunkFlags {
    bits: u16,
}

impl ChunkFlags {
    pub fn empty() -> Self {
        Self { bits: 0 }
    }

    pub fn from_bits(bits: u16) -> ChunkResult<Self> {
        if (bits & !FLAG_KNOWN_MASK) != 0 {
            return Err(ChunkSpecError::new(
                ChunkSpecErrorKind::UnknownFlags,
                format!(
                    "检测到未知的状态块标志位：0x{:04X}",
                    bits & !FLAG_KNOWN_MASK
                ),
            ));
        }
        Ok(Self { bits })
    }

    pub fn bits(self) -> u16 {
        self.bits
    }

    fn set_flag(&mut self, mask: u16, enabled: bool) {
        if enabled {
            self.bits |= mask;
        } else {
            self.bits &= !mask;
        }
    }

    pub fn encrypted_hint(self) -> bool {
        (self.bits & FLAG_ENCRYPTED_HINT) != 0
    }

    pub fn set_encrypted_hint(&mut self, enabled: bool) {
        self.set_flag(FLAG_ENCRYPTED_HINT, enabled);
    }

    pub fn big_endian_origin(self) -> bool {
        (self.bits & FLAG_BIG_ENDIAN_ORIGIN) != 0
    }

    pub fn set_big_endian_origin(&mut self, enabled: bool) {
        self.set_flag(FLAG_BIG_ENDIAN_ORIGIN, enabled);
    }

    pub fn preset_snapshot(self) -> bool {
        (self.bits & FLAG_PRESET_SNAPSHOT) != 0
    }

    pub fn set_preset_snapshot(&mut self, enabled: bool) {
        self.set_flag(FLAG_PRESET_SNAPSHOT, enabled);
    }

    pub fn factory_default(self) -> bool {
        (self.bits & FLAG_FACTORY_DEFAULT) != 0
    }

    pub fn set_factory_default(&mut self, enabled: bool) {
        self.set_flag(FLAG_FACTORY_DEFAULT, enabled);
    }

    pub fn bypass_hint(self) -> bool {
        (self.bits & FLAG_BYPASS_HINT) != 0
    }

    pub fn set_bypass_hint(&mut self, enabled: bool) {
        self.set_flag(FLAG_BYPASS_HINT, enabled);
    }

    pub fn contains_metadata(self) -> bool {
        (self.bits & FLAG_CONTAINS_METADATA) != 0
    }

    pub fn set_contains_metadata(&mut self, enabled: bool) {
        self.set_flag(FLAG_CONTAINS_METADATA, enabled);
    }

    pub fn has_migration_trail(self) -> bool {
        (self.bits & FLAG_HAS_MIGRATION_TRAIL) != 0
    }

    pub fn set_has_migration_trail(&mut self, enabled: bool) {
        self.set_flag(FLAG_HAS_MIGRATION_TRAIL, enabled);
    }

    pub fn strict_canonical(self) -> bool {
        (self.bits & FLAG_STRICT_CANONICAL) != 0
    }

    pub fn set_strict_canonical(&mut self, enabled: bool) {
        self.set_flag(FLAG_STRICT_CANONICAL, enabled);
    }

    pub fn active_labels(self) -> Vec<&'static str> {
        let pairs = [
            (FLAG_ENCRYPTED_HINT, "encrypted_hint"),
            (FLAG_BIG_ENDIAN_ORIGIN, "big_endian_origin"),
            (FLAG_PRESET_SNAPSHOT, "preset_snapshot"),
            (FLAG_FACTORY_DEFAULT, "factory_default"),
            (FLAG_BYPASS_HINT, "bypass_hint"),
            (FLAG_CONTAINS_METADATA, "contains_metadata"),
            (FLAG_HAS_MIGRATION_TRAIL, "has_migration_trail"),
            (FLAG_STRICT_CANONICAL, "strict_canonical"),
        ];
        pairs
            .iter()
            .filter_map(|(mask, label)| {
                if (self.bits & *mask) != 0 {
                    Some(*label)
                } else {
                    None
                }
            })
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpecPolicy {
    pub max_raw_bytes: usize,
    pub max_compressed_bytes: usize,
    pub max_expansion_ratio: usize,
    pub max_metadata_entries: usize,
    pub max_key_len: usize,
    pub max_value_len: usize,
    pub max_plugin_id_len: usize,
    pub default_wrap_width: usize,
    pub preferred_compression: CompressionAlgorithm,
    pub preferred_integrity: IntegrityAlgorithm,
    pub preferred_base64_variant: Base64Variant,
    pub allow_lossy_downgrade: bool,
    pub strict_base64_padding: bool,
    pub allowed_formats: BTreeSet<PluginBinaryFormat>,
}

impl Default for SpecPolicy {
    fn default() -> Self {
        let mut allowed_formats = BTreeSet::new();
        for item in PluginBinaryFormat::all_formats() {
            allowed_formats.insert(item);
        }
        Self {
            max_raw_bytes: DEFAULT_MAX_RAW_BYTES,
            max_compressed_bytes: DEFAULT_MAX_COMPRESSED_BYTES,
            max_expansion_ratio: DEFAULT_MAX_EXPANSION_RATIO,
            max_metadata_entries: DEFAULT_MAX_METADATA_ENTRIES,
            max_key_len: DEFAULT_MAX_KEY_LEN,
            max_value_len: DEFAULT_MAX_VALUE_LEN,
            max_plugin_id_len: DEFAULT_MAX_PLUGIN_ID_LEN,
            default_wrap_width: DEFAULT_WRAP_WIDTH,
            preferred_compression: CompressionAlgorithm::Auto,
            preferred_integrity: IntegrityAlgorithm::Crc32cCastagnoli,
            preferred_base64_variant: Base64Variant::Standard,
            allow_lossy_downgrade: false,
            strict_base64_padding: true,
            allowed_formats,
        }
    }
}

impl SpecPolicy {
    pub fn ensure_format_allowed(&self, format: PluginBinaryFormat) -> ChunkResult<()> {
        if self.allowed_formats.contains(&format) {
            Ok(())
        } else {
            Err(ChunkSpecError::new(
                ChunkSpecErrorKind::PolicyViolation,
                format!("当前规范策略不允许插件格式：{}", format.label()),
            ))
        }
    }

    pub fn check_raw_limit(&self, raw_len: usize) -> ChunkResult<()> {
        if raw_len > self.max_raw_bytes {
            return Err(ChunkSpecError::new(
                ChunkSpecErrorKind::DecompressionLimitExceeded,
                format!(
                    "原始状态块长度 {} 超过策略上限 {}",
                    raw_len, self.max_raw_bytes
                ),
            ));
        }
        Ok(())
    }

    pub fn check_compressed_limit(&self, compressed_len: usize) -> ChunkResult<()> {
        if compressed_len > self.max_compressed_bytes {
            return Err(ChunkSpecError::new(
                ChunkSpecErrorKind::LengthMismatch,
                format!(
                    "压缩后载荷长度 {} 超过策略上限 {}",
                    compressed_len, self.max_compressed_bytes
                ),
            ));
        }
        Ok(())
    }

    pub fn check_expansion_ratio(&self, raw_len: usize, compressed_len: usize) -> ChunkResult<()> {
        if compressed_len == 0 && raw_len > 0 {
            return Err(ChunkSpecError::new(
                ChunkSpecErrorKind::DecompressionLimitExceeded,
                "压缩载荷为空但声明的原始长度大于零",
            ));
        }
        if raw_len == 0 || self.max_expansion_ratio == 0 {
            return Ok(());
        }
        let max_allowed = compressed_len.saturating_mul(self.max_expansion_ratio);
        if raw_len > max_allowed {
            return Err(ChunkSpecError::new(
                ChunkSpecErrorKind::DecompressionLimitExceeded,
                format!(
                    "解压膨胀比例超出安全阈值：原始 {} 字节，压缩 {} 字节，上限倍数 {}",
                    raw_len, compressed_len, self.max_expansion_ratio
                ),
            ));
        }
        Ok(())
    }

    pub fn validate_plugin_id(&self, plugin_id: &str) -> ChunkResult<()> {
        let trimmed = plugin_id.trim();
        if trimmed.is_empty() {
            return Err(ChunkSpecError::new(
                ChunkSpecErrorKind::InvalidPluginId,
                "插件标识符不能为空",
            ));
        }
        if trimmed.len() > self.max_plugin_id_len {
            return Err(ChunkSpecError::new(
                ChunkSpecErrorKind::InvalidPluginId,
                format!(
                    "插件标识符长度 {} 超过上限 {}",
                    trimmed.len(),
                    self.max_plugin_id_len
                ),
            ));
        }
        if trimmed.bytes().any(|b| b < 0x20 || b == 0x7F) {
            return Err(ChunkSpecError::new(
                ChunkSpecErrorKind::InvalidPluginId,
                "插件标识符包含非法控制字符",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct Crc32Hasher {
    state: u32,
    table: &'static [u32; 256],
}

impl Crc32Hasher {
    pub fn new(algorithm: IntegrityAlgorithm) -> Self {
        let table = match algorithm {
            IntegrityAlgorithm::Crc32Ieee => &CRC32_IEEE_TABLE,
            IntegrityAlgorithm::Crc32cCastagnoli => &CRC32C_TABLE,
        };
        Self {
            state: 0xFFFF_FFFF,
            table,
        }
    }

    pub fn update(&mut self, data: &[u8]) {
        let mut crc = self.state;
        for &byte in data {
            let idx = ((crc ^ u32::from(byte)) & 0xFF) as usize;
            crc = (crc >> 8) ^ self.table[idx];
        }
        self.state = crc;
    }

    pub fn update_u32_be(&mut self, value: u32) {
        self.update(&value.to_be_bytes());
    }

    pub fn update_u64_be(&mut self, value: u64) {
        self.update(&value.to_be_bytes());
    }

    pub fn finalize(self) -> u32 {
        !self.state
    }
}

pub fn compute_checksum(algorithm: IntegrityAlgorithm, data: &[u8]) -> u32 {
    let mut hasher = Crc32Hasher::new(algorithm);
    hasher.update(data);
    hasher.finalize()
}

pub fn compute_plugin_id_hash(plugin_id: &str) -> u32 {
    compute_checksum(IntegrityAlgorithm::Crc32cCastagnoli, plugin_id.as_bytes())
}

pub fn verify_checksum(
    algorithm: IntegrityAlgorithm,
    data: &[u8],
    want: u32,
    err_kind: ChunkSpecErrorKind,
) -> ChunkResult<()> {
    let actual = compute_checksum(algorithm, data);
    if actual != want {
        return Err(ChunkSpecError::new(
            err_kind,
            format!(
                "{} 校验失败：目标值 0x{:08X}，实际值 0x{:08X}",
                algorithm.label(),
                want,
                actual
            ),
        ));
    }
    Ok(())
}

pub fn format_checksum_hex(value: u32) -> String {
    format!("{:08x}", value)
}

pub fn parse_checksum_hex(text: &str) -> ChunkResult<u32> {
    let cleaned = text
        .trim()
        .trim_start_matches("0x")
        .trim_start_matches("0X");
    if cleaned.len() != 8 {
        return Err(ChunkSpecError::new(
            ChunkSpecErrorKind::InvalidEnvelope,
            format!("校验和十六进制长度必须为 8 位，当前为 {}", cleaned.len()),
        ));
    }
    u32::from_str_radix(cleaned, 16).map_err(|_| {
        ChunkSpecError::new(
            ChunkSpecErrorKind::InvalidEnvelope,
            format!("校验和十六进制解析失败：{}", text),
        )
    })
}

pub fn rle_compress(input: &[u8]) -> Vec<u8> {
    if input.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(input.len() + input.len() / 16 + 2);
    let mut pos = 0usize;
    while pos < input.len() {
        let mut run_len = 1usize;
        while pos + run_len < input.len()
            && run_len < RLE_MAX_REPEAT_RUN
            && input[pos + run_len] == input[pos]
        {
            run_len += 1;
        }
        if run_len >= 3 {
            out.push(0x80u8 | ((run_len - 3) as u8));
            out.push(input[pos]);
            pos += run_len;
            continue;
        }
        let lit_start = pos;
        let mut lit_len = 0usize;
        while pos < input.len() && lit_len < RLE_MAX_LITERAL_RUN {
            let mut look = 1usize;
            while pos + look < input.len() && look < 3 && input[pos + look] == input[pos] {
                look += 1;
            }
            if look >= 3 {
                break;
            }
            pos += 1;
            lit_len += 1;
        }
        if lit_len > 0 {
            out.push((lit_len - 1) as u8);
            out.extend_from_slice(&input[lit_start..lit_start + lit_len]);
        }
    }
    out
}

pub fn rle_decompress(
    input: &[u8],
    want_len: usize,
    max_output_bytes: usize,
) -> ChunkResult<Vec<u8>> {
    if want_len > max_output_bytes {
        return Err(ChunkSpecError::new(
            ChunkSpecErrorKind::DecompressionLimitExceeded,
            format!(
                "RLE 目标长度 {} 超过最大允许值 {}",
                want_len, max_output_bytes
            ),
        ));
    }
    if input.is_empty() {
        if want_len == 0 {
            return Ok(Vec::new());
        }
        return Err(ChunkSpecError::new(
            ChunkSpecErrorKind::CorruptRleStream,
            "RLE 压缩流为空但目标输出长度大于零",
        ));
    }
    let mut out = Vec::with_capacity(want_len);
    let mut pos = 0usize;
    while pos < input.len() {
        let token = input[pos];
        pos += 1;
        if (token & 0x80) != 0 {
            let repeat_len = usize::from(token & 0x7F) + 3;
            if pos >= input.len() {
                return Err(ChunkSpecError::with_offset(
                    ChunkSpecErrorKind::CorruptRleStream,
                    "RLE 重复段缺少字节值",
                    pos,
                ));
            }
            let value = input[pos];
            pos += 1;
            if out.len().saturating_add(repeat_len) > max_output_bytes
                || out.len().saturating_add(repeat_len) > want_len
            {
                return Err(ChunkSpecError::with_offset(
                    ChunkSpecErrorKind::DecompressionLimitExceeded,
                    "RLE 解压重复段超出目标长度限制",
                    pos,
                ));
            }
            out.resize(out.len() + repeat_len, value);
        } else {
            let lit_len = usize::from(token) + 1;
            if pos.saturating_add(lit_len) > input.len() {
                return Err(ChunkSpecError::with_offset(
                    ChunkSpecErrorKind::CorruptRleStream,
                    "RLE 字面量段长度越界",
                    pos,
                ));
            }
            if out.len().saturating_add(lit_len) > max_output_bytes
                || out.len().saturating_add(lit_len) > want_len
            {
                return Err(ChunkSpecError::with_offset(
                    ChunkSpecErrorKind::DecompressionLimitExceeded,
                    "RLE 解压字面量段超出目标长度限制",
                    pos,
                ));
            }
            out.extend_from_slice(&input[pos..pos + lit_len]);
            pos += lit_len;
        }
    }
    if out.len() != want_len {
        return Err(ChunkSpecError::new(
            ChunkSpecErrorKind::LengthMismatch,
            format!(
                "RLE 解压长度不匹配：目标 {} 字节，实际 {} 字节",
                want_len,
                out.len()
            ),
        ));
    }
    Ok(out)
}

fn lz_hash4(data: &[u8], pos: usize) -> usize {
    let raw = u32::from_le_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]]);
    ((raw.wrapping_mul(0x9E37_79B1)) >> 22) as usize & (LZ_HASH_BUCKETS - 1)
}

fn flush_lz_literals(literals: &mut Vec<u8>, out: &mut Vec<u8>) {
    let mut offset = 0usize;
    while offset < literals.len() {
        let take = (literals.len() - offset).min(LZ_MAX_LITERAL_RUN);
        out.push((take - 1) as u8);
        out.extend_from_slice(&literals[offset..offset + take]);
        offset += take;
    }
    literals.clear();
}

pub fn lz77_compress(input: &[u8]) -> Vec<u8> {
    if input.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(input.len() + 8);
    let mut literals = Vec::with_capacity(LZ_MAX_LITERAL_RUN);
    let mut head = vec![u32::MAX; LZ_HASH_BUCKETS];
    let mut pos = 0usize;
    while pos < input.len() {
        let mut best_len = 0usize;
        let mut best_dist = 0usize;
        if pos + LZ_MIN_MATCH <= input.len() {
            let bucket = lz_hash4(input, pos);
            let candidate_raw = head[bucket];
            head[bucket] = pos as u32;
            if candidate_raw != u32::MAX {
                let candidate = candidate_raw as usize;
                let dist = pos - candidate;
                if (1..=LZ_WINDOW_SIZE).contains(&dist) {
                    let max_len = (input.len() - pos).min(LZ_MAX_MATCH);
                    let mut mlen = 0usize;
                    while mlen < max_len && input[candidate + mlen] == input[pos + mlen] {
                        mlen += 1;
                    }
                    if mlen >= LZ_MIN_MATCH {
                        best_len = mlen;
                        best_dist = dist;
                    }
                }
            }
        }
        if best_len >= LZ_MIN_MATCH {
            if !literals.is_empty() {
                flush_lz_literals(&mut literals, &mut out);
            }
            out.push(0x80u8 | ((best_len - LZ_MIN_MATCH) as u8));
            out.extend_from_slice(&((best_dist - 1) as u16).to_be_bytes());
            let limit = (pos + best_len).min(input.len().saturating_sub(LZ_MIN_MATCH - 1));
            for inner in (pos + 1)..limit {
                if inner + LZ_MIN_MATCH <= input.len() {
                    head[lz_hash4(input, inner)] = inner as u32;
                }
            }
            pos += best_len;
        } else {
            literals.push(input[pos]);
            if literals.len() == LZ_MAX_LITERAL_RUN {
                flush_lz_literals(&mut literals, &mut out);
            }
            pos += 1;
        }
    }
    if !literals.is_empty() {
        flush_lz_literals(&mut literals, &mut out);
    }
    out
}

pub fn lz77_decompress(
    input: &[u8],
    want_len: usize,
    max_output_bytes: usize,
) -> ChunkResult<Vec<u8>> {
    if want_len > max_output_bytes {
        return Err(ChunkSpecError::new(
            ChunkSpecErrorKind::DecompressionLimitExceeded,
            format!(
                "LZ77 目标长度 {} 超过最大允许值 {}",
                want_len, max_output_bytes
            ),
        ));
    }
    if input.is_empty() {
        if want_len == 0 {
            return Ok(Vec::new());
        }
        return Err(ChunkSpecError::new(
            ChunkSpecErrorKind::CorruptLzStream,
            "LZ77 压缩流为空但目标输出长度大于零",
        ));
    }
    let mut out = Vec::with_capacity(want_len);
    let mut pos = 0usize;
    while pos < input.len() {
        let token = input[pos];
        pos += 1;
        if (token & 0x80) != 0 {
            let match_len = usize::from(token & 0x7F) + LZ_MIN_MATCH;
            if pos + 2 > input.len() {
                return Err(ChunkSpecError::with_offset(
                    ChunkSpecErrorKind::CorruptLzStream,
                    "LZ77 回溯引用缺少距离字段",
                    pos,
                ));
            }
            let dist = usize::from(u16::from_be_bytes([input[pos], input[pos + 1]])) + 1;
            pos += 2;
            if dist > out.len() || dist > LZ_WINDOW_SIZE {
                return Err(ChunkSpecError::with_offset(
                    ChunkSpecErrorKind::CorruptLzStream,
                    format!(
                        "LZ77 回溯距离 {} 非法（当前已输出 {} 字节）",
                        dist,
                        out.len()
                    ),
                    pos,
                ));
            }
            if out.len().saturating_add(match_len) > max_output_bytes
                || out.len().saturating_add(match_len) > want_len
            {
                return Err(ChunkSpecError::with_offset(
                    ChunkSpecErrorKind::DecompressionLimitExceeded,
                    "LZ77 解压回溯段超出目标长度限制",
                    pos,
                ));
            }
            let start = out.len() - dist;
            for copied in 0..match_len {
                let byte = out[start + copied];
                out.push(byte);
            }
        } else {
            let lit_len = usize::from(token) + 1;
            if pos.saturating_add(lit_len) > input.len() {
                return Err(ChunkSpecError::with_offset(
                    ChunkSpecErrorKind::CorruptLzStream,
                    "LZ77 字面量段长度越界",
                    pos,
                ));
            }
            if out.len().saturating_add(lit_len) > max_output_bytes
                || out.len().saturating_add(lit_len) > want_len
            {
                return Err(ChunkSpecError::with_offset(
                    ChunkSpecErrorKind::DecompressionLimitExceeded,
                    "LZ77 解压字面量段超出目标长度限制",
                    pos,
                ));
            }
            out.extend_from_slice(&input[pos..pos + lit_len]);
            pos += lit_len;
        }
    }
    if out.len() != want_len {
        return Err(ChunkSpecError::new(
            ChunkSpecErrorKind::LengthMismatch,
            format!(
                "LZ77 解压长度不匹配：目标 {} 字节，实际 {} 字节",
                want_len,
                out.len()
            ),
        ));
    }
    Ok(out)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CompressionStats {
    pub algorithm: CompressionAlgorithm,
    pub raw_len: usize,
    pub compressed_len: usize,
}

impl CompressionStats {
    pub fn saved_bytes(&self) -> isize {
        (self.raw_len as isize).saturating_sub(self.compressed_len as isize)
    }

    pub fn ratio_permille(&self) -> u32 {
        if self.raw_len == 0 {
            return 1000;
        }
        let value = (self.compressed_len as u128).saturating_mul(1000) / (self.raw_len as u128);
        if value > u32::MAX as u128 {
            u32::MAX
        } else {
            value as u32
        }
    }
}

pub fn compress_payload(
    algorithm: CompressionAlgorithm,
    raw: &[u8],
) -> (CompressionAlgorithm, Vec<u8>, CompressionStats) {
    let (chosen, data) = match algorithm {
        CompressionAlgorithm::None => (CompressionAlgorithm::None, raw.to_vec()),
        CompressionAlgorithm::Rle => (CompressionAlgorithm::Rle, rle_compress(raw)),
        CompressionAlgorithm::Lz77Lite => (CompressionAlgorithm::Lz77Lite, lz77_compress(raw)),
        CompressionAlgorithm::Auto => {
            let rle_data = rle_compress(raw);
            let lz_data = lz77_compress(raw);
            let mut best = (CompressionAlgorithm::None, raw.to_vec());
            if rle_data.len() < best.1.len() {
                best = (CompressionAlgorithm::Rle, rle_data);
            }
            if lz_data.len() < best.1.len() {
                best = (CompressionAlgorithm::Lz77Lite, lz_data);
            }
            best
        }
    };
    let stats = CompressionStats {
        algorithm: chosen,
        raw_len: raw.len(),
        compressed_len: data.len(),
    };
    (chosen, data, stats)
}

pub fn decompress_payload(
    algorithm: CompressionAlgorithm,
    payload: &[u8],
    want_len: usize,
    policy: &SpecPolicy,
) -> ChunkResult<Vec<u8>> {
    policy.check_raw_limit(want_len)?;
    policy.check_compressed_limit(payload.len())?;
    policy.check_expansion_ratio(want_len, payload.len())?;
    match algorithm {
        CompressionAlgorithm::None => {
            if payload.len() != want_len {
                return Err(ChunkSpecError::new(
                    ChunkSpecErrorKind::LengthMismatch,
                    format!(
                        "未压缩载荷长度不匹配：目标 {} 字节，实际 {} 字节",
                        want_len,
                        payload.len()
                    ),
                ));
            }
            Ok(payload.to_vec())
        }
        CompressionAlgorithm::Rle => rle_decompress(payload, want_len, policy.max_raw_bytes),
        CompressionAlgorithm::Lz77Lite => lz77_decompress(payload, want_len, policy.max_raw_bytes),
        CompressionAlgorithm::Auto => Err(ChunkSpecError::new(
            ChunkSpecErrorKind::UnknownCompressionCode,
            "解压阶段必须指定具体压缩算法，不能使用自动策略",
        )),
    }
}

pub fn base64_encode(input: &[u8], variant: Base64Variant) -> String {
    if input.is_empty() {
        return String::new();
    }
    let alphabet = variant.alphabet();
    let padded = variant.uses_padding();
    let mut out = Vec::with_capacity(((input.len() + 2) / 3) * 4);
    let mut idx = 0usize;
    while idx + 3 <= input.len() {
        let n = (u32::from(input[idx]) << 16)
            | (u32::from(input[idx + 1]) << 8)
            | u32::from(input[idx + 2]);
        out.push(alphabet[((n >> 18) & 0x3F) as usize]);
        out.push(alphabet[((n >> 12) & 0x3F) as usize]);
        out.push(alphabet[((n >> 6) & 0x3F) as usize]);
        out.push(alphabet[(n & 0x3F) as usize]);
        idx += 3;
    }
    let rem = input.len() - idx;
    if rem == 1 {
        let n = u32::from(input[idx]) << 16;
        out.push(alphabet[((n >> 18) & 0x3F) as usize]);
        out.push(alphabet[((n >> 12) & 0x3F) as usize]);
        if padded {
            out.push(b'=');
            out.push(b'=');
        }
    } else if rem == 2 {
        let n = (u32::from(input[idx]) << 16) | (u32::from(input[idx + 1]) << 8);
        out.push(alphabet[((n >> 18) & 0x3F) as usize]);
        out.push(alphabet[((n >> 12) & 0x3F) as usize]);
        out.push(alphabet[((n >> 6) & 0x3F) as usize]);
        if padded {
            out.push(b'=');
        }
    }
    match String::from_utf8(out) {
        Ok(text) => text,
        Err(_) => String::new(),
    }
}

pub fn base64_encode_wrapped(input: &[u8], variant: Base64Variant, wrap_width: usize) -> String {
    let encoded = base64_encode(input, variant);
    if wrap_width == 0 || encoded.len() <= wrap_width {
        return encoded;
    }
    let mut wrapped = String::with_capacity(encoded.len() + encoded.len() / wrap_width + 2);
    let mut pos = 0usize;
    while pos < encoded.len() {
        if pos > 0 {
            wrapped.push('\n');
        }
        let end = (pos + wrap_width).min(encoded.len());
        wrapped.push_str(&encoded[pos..end]);
        pos = end;
    }
    wrapped
}

fn decode_b64_symbol(byte: u8, variant: Base64Variant, pos: usize) -> ChunkResult<u8> {
    if (b'A'..=b'Z').contains(&byte) {
        return Ok(byte - b'A');
    }
    if (b'a'..=b'z').contains(&byte) {
        return Ok(byte - b'a' + 26);
    }
    if (b'0'..=b'9').contains(&byte) {
        return Ok(byte - b'0' + 52);
    }
    match variant {
        Base64Variant::Standard | Base64Variant::StandardNoPad => {
            if byte == b'+' {
                return Ok(62);
            }
            if byte == b'/' {
                return Ok(63);
            }
        }
        Base64Variant::UrlSafe | Base64Variant::UrlSafeNoPad => {
            if byte == b'-' {
                return Ok(62);
            }
            if byte == b'_' {
                return Ok(63);
            }
        }
    }
    Err(ChunkSpecError::with_offset(
        ChunkSpecErrorKind::InvalidBase64Char,
        format!("检测到非法 Base64 字符：0x{:02X}", byte),
        pos,
    ))
}

pub fn base64_decode(
    input: &str,
    variant: Base64Variant,
    strict_padding: bool,
) -> ChunkResult<Vec<u8>> {
    let cleaned: Vec<u8> = input
        .bytes()
        .filter(|b| !matches!(*b, b' ' | b'\n' | b'\r' | b'\t'))
        .collect();
    if cleaned.is_empty() {
        return Ok(Vec::new());
    }
    let padded_variant = variant.uses_padding();
    if strict_padding && padded_variant && cleaned.len() % 4 != 0 {
        return Err(ChunkSpecError::new(
            ChunkSpecErrorKind::InvalidBase64Length,
            format!(
                "严格填充模式下 Base64 长度必须为 4 的倍数，当前为 {}",
                cleaned.len()
            ),
        ));
    }
    let mut pad_count = 0usize;
    while pad_count < cleaned.len() && cleaned[cleaned.len() - 1 - pad_count] == b'=' {
        pad_count += 1;
    }
    if pad_count > 2 {
        return Err(ChunkSpecError::new(
            ChunkSpecErrorKind::InvalidBase64Padding,
            format!("Base64 尾部填充等号数量非法：{}", pad_count),
        ));
    }
    if !padded_variant && pad_count > 0 && strict_padding {
        return Err(ChunkSpecError::new(
            ChunkSpecErrorKind::InvalidBase64Padding,
            "无填充 Base64 变体不允许出现等号填充",
        ));
    }
    let data_end = cleaned.len() - pad_count;
    for (idx, &b) in cleaned[..data_end].iter().enumerate() {
        if b == b'=' {
            return Err(ChunkSpecError::with_offset(
                ChunkSpecErrorKind::InvalidBase64Padding,
                "Base64 数据体内部不允许出现填充等号",
                idx,
            ));
        }
    }
    let rem = data_end % 4;
    if rem == 1 {
        return Err(ChunkSpecError::new(
            ChunkSpecErrorKind::InvalidBase64Length,
            "Base64 有效字符长度模 4 不能等于 1",
        ));
    }
    if strict_padding && padded_variant && pad_count > 0 {
        let needed = (4 - rem) % 4;
        if pad_count != needed {
            return Err(ChunkSpecError::new(
                ChunkSpecErrorKind::InvalidBase64Padding,
                format!(
                    "Base64 填充数量错误：需要 {} 个等号，实际 {} 个",
                    needed, pad_count
                ),
            ));
        }
    }
    let mut out = Vec::with_capacity((data_end * 3) / 4);
    let mut pos = 0usize;
    while pos + 4 <= data_end {
        let v0 = decode_b64_symbol(cleaned[pos], variant, pos)?;
        let v1 = decode_b64_symbol(cleaned[pos + 1], variant, pos + 1)?;
        let v2 = decode_b64_symbol(cleaned[pos + 2], variant, pos + 2)?;
        let v3 = decode_b64_symbol(cleaned[pos + 3], variant, pos + 3)?;
        let n =
            (u32::from(v0) << 18) | (u32::from(v1) << 12) | (u32::from(v2) << 6) | u32::from(v3);
        out.push(((n >> 16) & 0xFF) as u8);
        out.push(((n >> 8) & 0xFF) as u8);
        out.push((n & 0xFF) as u8);
        pos += 4;
    }
    if rem == 2 {
        let v0 = decode_b64_symbol(cleaned[pos], variant, pos)?;
        let v1 = decode_b64_symbol(cleaned[pos + 1], variant, pos + 1)?;
        if strict_padding && (v1 & 0x0F) != 0 {
            return Err(ChunkSpecError::with_offset(
                ChunkSpecErrorKind::InvalidBase64Padding,
                "Base64 尾部填充位非零",
                pos + 1,
            ));
        }
        let n = (u32::from(v0) << 18) | (u32::from(v1) << 12);
        out.push(((n >> 16) & 0xFF) as u8);
    } else if rem == 3 {
        let v0 = decode_b64_symbol(cleaned[pos], variant, pos)?;
        let v1 = decode_b64_symbol(cleaned[pos + 1], variant, pos + 1)?;
        let v2 = decode_b64_symbol(cleaned[pos + 2], variant, pos + 2)?;
        if strict_padding && (v2 & 0x03) != 0 {
            return Err(ChunkSpecError::with_offset(
                ChunkSpecErrorKind::InvalidBase64Padding,
                "Base64 尾部填充位非零",
                pos + 2,
            ));
        }
        let n = (u32::from(v0) << 18) | (u32::from(v1) << 12) | (u32::from(v2) << 6);
        out.push(((n >> 16) & 0xFF) as u8);
        out.push(((n >> 8) & 0xFF) as u8);
    }
    Ok(out)
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PluginChunkMetadata {
    entries: BTreeMap<String, String>,
}

impl PluginChunkMetadata {
    pub fn new() -> Self {
        Self {
            entries: BTreeMap::new(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.entries.get(key).map(String::as_str)
    }

    pub fn insert(
        &mut self,
        key: impl Into<String>,
        value: impl Into<String>,
        policy: &SpecPolicy,
    ) -> ChunkResult<()> {
        let k = key.into();
        let v = value.into();
        validate_metadata_pair(&k, &v, policy)?;
        if !self.entries.contains_key(&k) && self.entries.len() >= policy.max_metadata_entries {
            return Err(ChunkSpecError::new(
                ChunkSpecErrorKind::InvalidMetadata,
                format!("元数据条目数量已达上限 {}", policy.max_metadata_entries),
            ));
        }
        self.entries.insert(k, v);
        Ok(())
    }

    pub fn remove(&mut self, key: &str) -> Option<String> {
        self.entries.remove(key)
    }

    pub fn entries(&self) -> &BTreeMap<String, String> {
        &self.entries
    }

    pub fn encode_canonical(&self, policy: &SpecPolicy) -> ChunkResult<Vec<u8>> {
        if self.entries.len() > policy.max_metadata_entries {
            return Err(ChunkSpecError::new(
                ChunkSpecErrorKind::InvalidMetadata,
                format!(
                    "元数据条目数 {} 超过上限 {}",
                    self.entries.len(),
                    policy.max_metadata_entries
                ),
            ));
        }
        let mut out = Vec::new();
        out.extend_from_slice(&(self.entries.len() as u16).to_be_bytes());
        for (k, v) in &self.entries {
            validate_metadata_pair(k, v, policy)?;
            out.extend_from_slice(&(k.len() as u16).to_be_bytes());
            out.extend_from_slice(k.as_bytes());
            out.extend_from_slice(&(v.len() as u16).to_be_bytes());
            out.extend_from_slice(v.as_bytes());
        }
        Ok(out)
    }

    pub fn decode_canonical(data: &[u8], policy: &SpecPolicy) -> ChunkResult<Self> {
        if data.is_empty() {
            return Ok(Self::new());
        }
        if data.len() < 2 {
            return Err(ChunkSpecError::new(
                ChunkSpecErrorKind::InvalidMetadata,
                "元数据块长度不足 2 字节",
            ));
        }
        let count = usize::from(u16::from_be_bytes([data[0], data[1]]));
        if count > policy.max_metadata_entries {
            return Err(ChunkSpecError::new(
                ChunkSpecErrorKind::InvalidMetadata,
                format!(
                    "元数据声明条目数 {} 超过上限 {}",
                    count, policy.max_metadata_entries
                ),
            ));
        }
        let mut pos = 2usize;
        let mut meta = Self::new();
        for _ in 0..count {
            let key_bytes = read_len_prefixed_slice(data, &mut pos, "键")?;
            let key = std::str::from_utf8(key_bytes).map_err(|_| {
                ChunkSpecError::with_offset(
                    ChunkSpecErrorKind::Utf8DecodeFailed,
                    "元数据键不是有效 UTF-8 文本",
                    pos,
                )
            })?;
            let val_bytes = read_len_prefixed_slice(data, &mut pos, "值")?;
            let value = std::str::from_utf8(val_bytes).map_err(|_| {
                ChunkSpecError::with_offset(
                    ChunkSpecErrorKind::Utf8DecodeFailed,
                    "元数据值不是有效 UTF-8 文本",
                    pos,
                )
            })?;
            if meta.entries.contains_key(key) {
                return Err(ChunkSpecError::new(
                    ChunkSpecErrorKind::DuplicateEntry,
                    format!("元数据块中存在重复键：{}", key),
                ));
            }
            meta.insert(key, value, policy)?;
        }
        if pos != data.len() {
            return Err(ChunkSpecError::with_offset(
                ChunkSpecErrorKind::TrailingBytes,
                "元数据块尾部存在未解析字节",
                pos,
            ));
        }
        Ok(meta)
    }
}

fn read_len_prefixed_slice<'a>(
    data: &'a [u8],
    pos: &mut usize,
    label: &str,
) -> ChunkResult<&'a [u8]> {
    if *pos + 2 > data.len() {
        return Err(ChunkSpecError::with_offset(
            ChunkSpecErrorKind::InvalidMetadata,
            format!("元数据{}长度字段被截断", label),
            *pos,
        ));
    }
    let len = usize::from(u16::from_be_bytes([data[*pos], data[*pos + 1]]));
    *pos += 2;
    if *pos + len > data.len() {
        return Err(ChunkSpecError::with_offset(
            ChunkSpecErrorKind::InvalidMetadata,
            format!("元数据{}内容被截断", label),
            *pos,
        ));
    }
    let slice = &data[*pos..*pos + len];
    *pos += len;
    Ok(slice)
}

fn validate_metadata_pair(key: &str, value: &str, policy: &SpecPolicy) -> ChunkResult<()> {
    if key.is_empty() {
        return Err(ChunkSpecError::new(
            ChunkSpecErrorKind::InvalidMetadata,
            "元数据键不能为空",
        ));
    }
    if key.len() > policy.max_key_len {
        return Err(ChunkSpecError::new(
            ChunkSpecErrorKind::InvalidMetadata,
            format!("元数据键长度 {} 超过上限 {}", key.len(), policy.max_key_len),
        ));
    }
    if value.len() > policy.max_value_len {
        return Err(ChunkSpecError::new(
            ChunkSpecErrorKind::InvalidMetadata,
            format!(
                "元数据值长度 {} 超过上限 {}",
                value.len(),
                policy.max_value_len
            ),
        ));
    }
    if key
        .bytes()
        .any(|b| !(b.is_ascii_alphanumeric() || b == b'_' || b == b'-' || b == b'.'))
    {
        return Err(ChunkSpecError::new(
            ChunkSpecErrorKind::InvalidMetadata,
            format!("元数据键包含非法字符：{}", key),
        ));
    }
    if value.bytes().any(|b| b == 0) {
        return Err(ChunkSpecError::new(
            ChunkSpecErrorKind::InvalidMetadata,
            "元数据值不允许包含空字节",
        ));
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginChunkHeader {
    pub version: ChunkSchemaVersion,
    pub schema_minor: u16,
    pub format: PluginBinaryFormat,
    pub compression: CompressionAlgorithm,
    pub integrity: IntegrityAlgorithm,
    pub flags: ChunkFlags,
    pub plugin_id_hash: u32,
    pub revision: u32,
    pub timestamp_secs: u64,
    pub raw_len: u32,
    pub payload_len: u32,
    pub metadata_len: u32,
    pub payload_checksum: u32,
    pub header_checksum: u32,
}

impl PluginChunkHeader {
    pub fn encode_bytes(&self) -> ChunkResult<Vec<u8>> {
        let compression_code = self.compression.code()?;
        let mut buf = Vec::with_capacity(self.version.header_len());
        buf.extend_from_slice(&CHUNK_MAGIC);
        buf.push(self.version.code());
        buf.push(self.format.code());
        buf.push(compression_code);
        buf.push(self.integrity.code());
        buf.extend_from_slice(&self.flags.bits().to_be_bytes());
        buf.extend_from_slice(&self.raw_len.to_be_bytes());
        buf.extend_from_slice(&self.payload_len.to_be_bytes());

        match self.version {
            ChunkSchemaVersion::V1 => {
                buf.extend_from_slice(&self.payload_checksum.to_be_bytes());
            }
            ChunkSchemaVersion::V2 => {
                buf.extend_from_slice(&self.plugin_id_hash.to_be_bytes());
                buf.extend_from_slice(&self.payload_checksum.to_be_bytes());
                let h_crc = compute_checksum(self.integrity, &buf);
                buf.extend_from_slice(&h_crc.to_be_bytes());
            }
            ChunkSchemaVersion::V3 => {
                buf.extend_from_slice(&self.schema_minor.to_be_bytes());
                buf.extend_from_slice(&self.plugin_id_hash.to_be_bytes());
                buf.extend_from_slice(&self.revision.to_be_bytes());
                buf.extend_from_slice(&self.timestamp_secs.to_be_bytes());
                buf.extend_from_slice(&self.metadata_len.to_be_bytes());
                buf.extend_from_slice(&self.payload_checksum.to_be_bytes());
                let h_crc = compute_checksum(self.integrity, &buf);
                buf.extend_from_slice(&h_crc.to_be_bytes());
            }
        }
        Ok(buf)
    }

    pub fn decode_bytes(bytes: &[u8]) -> ChunkResult<Self> {
        if bytes.len() < COMMON_PREFIX_LEN {
            return Err(ChunkSpecError::new(
                ChunkSpecErrorKind::TruncatedFrame,
                "状态块帧头过短，无法读取公共前缀",
            ));
        }
        if bytes[0..4] != CHUNK_MAGIC {
            return Err(ChunkSpecError::new(
                ChunkSpecErrorKind::InvalidMagic,
                "状态块魔数校验失败，预期 UBDC",
            ));
        }
        let version = ChunkSchemaVersion::from_code(bytes[4])?;
        let needed = version.header_len();
        if bytes.len() < needed {
            return Err(ChunkSpecError::new(
                ChunkSpecErrorKind::TruncatedFrame,
                format!(
                    "状态块 {} 帧头被截断：需要 {} 字节，实际 {} 字节",
                    version.label(),
                    needed,
                    bytes.len()
                ),
            ));
        }
        let format = PluginBinaryFormat::from_code(bytes[5])?;
        let compression = CompressionAlgorithm::from_code(bytes[6])?;
        let integrity = IntegrityAlgorithm::from_code(bytes[7])?;
        let flags = ChunkFlags::from_bits(u16::from_be_bytes([bytes[8], bytes[9]]))?;
        let raw_len = u32::from_be_bytes([bytes[10], bytes[11], bytes[12], bytes[13]]);
        let payload_len = u32::from_be_bytes([bytes[14], bytes[15], bytes[16], bytes[17]]);

        match version {
            ChunkSchemaVersion::V1 => Ok(Self {
                version,
                schema_minor: 0,
                format,
                compression,
                integrity,
                flags,
                plugin_id_hash: 0,
                revision: 0,
                timestamp_secs: 0,
                raw_len,
                payload_len,
                metadata_len: 0,
                payload_checksum: u32::from_be_bytes([bytes[18], bytes[19], bytes[20], bytes[21]]),
                header_checksum: 0,
            }),
            ChunkSchemaVersion::V2 => {
                let plugin_id_hash =
                    u32::from_be_bytes([bytes[18], bytes[19], bytes[20], bytes[21]]);
                let payload_checksum =
                    u32::from_be_bytes([bytes[22], bytes[23], bytes[24], bytes[25]]);
                let header_checksum =
                    u32::from_be_bytes([bytes[26], bytes[27], bytes[28], bytes[29]]);
                verify_checksum(
                    integrity,
                    &bytes[0..26],
                    header_checksum,
                    ChunkSpecErrorKind::HeaderChecksumMismatch,
                )?;
                Ok(Self {
                    version,
                    schema_minor: 0,
                    format,
                    compression,
                    integrity,
                    flags,
                    plugin_id_hash,
                    revision: 0,
                    timestamp_secs: 0,
                    raw_len,
                    payload_len,
                    metadata_len: 0,
                    payload_checksum,
                    header_checksum,
                })
            }
            ChunkSchemaVersion::V3 => {
                let schema_minor = u16::from_be_bytes([bytes[18], bytes[19]]);
                let plugin_id_hash =
                    u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
                let revision = u32::from_be_bytes([bytes[24], bytes[25], bytes[26], bytes[27]]);
                let timestamp_secs = u64::from_be_bytes([
                    bytes[28], bytes[29], bytes[30], bytes[31], bytes[32], bytes[33], bytes[34],
                    bytes[35],
                ]);
                let metadata_len = u32::from_be_bytes([bytes[36], bytes[37], bytes[38], bytes[39]]);
                let payload_checksum =
                    u32::from_be_bytes([bytes[40], bytes[41], bytes[42], bytes[43]]);
                let header_checksum =
                    u32::from_be_bytes([bytes[44], bytes[45], bytes[46], bytes[47]]);
                verify_checksum(
                    integrity,
                    &bytes[0..44],
                    header_checksum,
                    ChunkSpecErrorKind::HeaderChecksumMismatch,
                )?;
                Ok(Self {
                    version,
                    schema_minor,
                    format,
                    compression,
                    integrity,
                    flags,
                    plugin_id_hash,
                    revision,
                    timestamp_secs,
                    raw_len,
                    payload_len,
                    metadata_len,
                    payload_checksum,
                    header_checksum,
                })
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginStateChunkFrame {
    pub version: ChunkSchemaVersion,
    pub format: PluginBinaryFormat,
    pub plugin_id: String,
    pub compression: CompressionAlgorithm,
    pub integrity: IntegrityAlgorithm,
    pub flags: ChunkFlags,
    pub revision: u32,
    pub timestamp_secs: u64,
    pub metadata: PluginChunkMetadata,
    pub raw_state: Vec<u8>,
}

impl PluginStateChunkFrame {
    pub fn new(
        format: PluginBinaryFormat,
        plugin_id: impl Into<String>,
        raw_state: Vec<u8>,
    ) -> Self {
        let mut flags = ChunkFlags::empty();
        flags.set_strict_canonical(true);
        Self {
            version: ChunkSchemaVersion::V3,
            format,
            plugin_id: plugin_id.into(),
            compression: CompressionAlgorithm::Auto,
            integrity: IntegrityAlgorithm::Crc32cCastagnoli,
            flags,
            revision: 1,
            timestamp_secs: 0,
            metadata: PluginChunkMetadata::new(),
            raw_state,
        }
    }

    pub fn validate(&self, policy: &SpecPolicy) -> ChunkResult<()> {
        policy.ensure_format_allowed(self.format)?;
        policy.validate_plugin_id(&self.plugin_id)?;
        policy.check_raw_limit(self.raw_state.len())?;
        if self.version != ChunkSchemaVersion::V3 && !self.metadata.is_empty() {
            return Err(ChunkSpecError::new(
                ChunkSpecErrorKind::InvalidMetadata,
                format!("状态块版本 {} 不支持内嵌元数据块", self.version.label()),
            ));
        }
        Ok(())
    }

    pub fn raw_checksum(&self) -> u32 {
        compute_checksum(self.integrity, &self.raw_state)
    }

    pub fn encode_binary(&self, policy: &SpecPolicy) -> ChunkResult<(Vec<u8>, CompressionStats)> {
        self.validate(policy)?;
        let (chosen_algo, compressed, stats) = compress_payload(self.compression, &self.raw_state);
        policy.check_compressed_limit(compressed.len())?;
        let meta_bytes = if self.version.supports_metadata() {
            self.metadata.encode_canonical(policy)?
        } else {
            Vec::new()
        };
        let mut flags = self.flags;
        flags.set_contains_metadata(!meta_bytes.is_empty());
        let header = PluginChunkHeader {
            version: self.version,
            schema_minor: if self.version == ChunkSchemaVersion::V3 {
                SCHEMA_MINOR_CURRENT
            } else {
                0
            },
            format: self.format,
            compression: chosen_algo,
            integrity: self.integrity,
            flags,
            plugin_id_hash: compute_plugin_id_hash(&self.plugin_id),
            revision: self.revision,
            timestamp_secs: self.timestamp_secs,
            raw_len: self.raw_state.len() as u32,
            payload_len: compressed.len() as u32,
            metadata_len: meta_bytes.len() as u32,
            payload_checksum: compute_checksum(self.integrity, &compressed),
            header_checksum: 0,
        };
        let header_bytes = header.encode_bytes()?;
        let mut frame = Vec::with_capacity(
            header_bytes.len() + meta_bytes.len() + compressed.len() + self.version.trailer_len(),
        );
        frame.extend_from_slice(&header_bytes);
        frame.extend_from_slice(&meta_bytes);
        frame.extend_from_slice(&compressed);
        if self.version.supports_total_checksum() {
            let total_crc = compute_checksum(self.integrity, &frame);
            frame.extend_from_slice(&total_crc.to_be_bytes());
        }
        Ok((frame, stats))
    }

    pub fn decode_binary(
        bytes: &[u8],
        plugin_id: impl Into<String>,
        policy: &SpecPolicy,
    ) -> ChunkResult<(Self, CompressionStats)> {
        let plugin_id_str = plugin_id.into();
        policy.validate_plugin_id(&plugin_id_str)?;
        let header = PluginChunkHeader::decode_bytes(bytes)?;
        policy.ensure_format_allowed(header.format)?;
        let raw_len = header.raw_len as usize;
        let payload_len = header.payload_len as usize;
        let meta_len = header.metadata_len as usize;
        policy.check_raw_limit(raw_len)?;
        policy.check_compressed_limit(payload_len)?;
        policy.check_expansion_ratio(raw_len, payload_len)?;

        let header_end = header.version.header_len();
        let body_end = header_end
            .saturating_add(meta_len)
            .saturating_add(payload_len);
        let total_need = body_end.saturating_add(header.version.trailer_len());
        if bytes.len() < total_need {
            return Err(ChunkSpecError::new(
                ChunkSpecErrorKind::TruncatedFrame,
                format!(
                    "状态块总长度不足：需要 {} 字节，实际 {} 字节",
                    total_need,
                    bytes.len()
                ),
            ));
        }
        if bytes.len() > total_need {
            return Err(ChunkSpecError::with_offset(
                ChunkSpecErrorKind::TrailingBytes,
                "状态块尾部存在多余字节",
                total_need,
            ));
        }
        if header.version.supports_total_checksum() {
            let total_crc = u32::from_be_bytes([
                bytes[body_end],
                bytes[body_end + 1],
                bytes[body_end + 2],
                bytes[body_end + 3],
            ]);
            verify_checksum(
                header.integrity,
                &bytes[0..body_end],
                total_crc,
                ChunkSpecErrorKind::TotalFrameChecksumMismatch,
            )?;
        }
        let metadata = if header.version.supports_metadata() {
            PluginChunkMetadata::decode_canonical(
                &bytes[header_end..header_end + meta_len],
                policy,
            )?
        } else {
            PluginChunkMetadata::new()
        };
        let payload = &bytes[header_end + meta_len..body_end];
        verify_checksum(
            header.integrity,
            payload,
            header.payload_checksum,
            ChunkSpecErrorKind::PayloadChecksumMismatch,
        )?;
        let raw_state = decompress_payload(header.compression, payload, raw_len, policy)?;
        let stats = CompressionStats {
            algorithm: header.compression,
            raw_len,
            compressed_len: payload_len,
        };
        Ok((
            Self {
                version: header.version,
                format: header.format,
                plugin_id: plugin_id_str,
                compression: header.compression,
                integrity: header.integrity,
                flags: header.flags,
                revision: header.revision,
                timestamp_secs: header.timestamp_secs,
                metadata,
                raw_state,
            },
            stats,
        ))
    }

    pub fn encode_base64(
        &self,
        variant: Base64Variant,
        wrap_width: usize,
        policy: &SpecPolicy,
    ) -> ChunkResult<(String, CompressionStats)> {
        let (binary, stats) = self.encode_binary(policy)?;
        Ok((base64_encode_wrapped(&binary, variant, wrap_width), stats))
    }

    pub fn decode_base64(
        text: &str,
        variant: Base64Variant,
        plugin_id: impl Into<String>,
        policy: &SpecPolicy,
    ) -> ChunkResult<(Self, CompressionStats)> {
        let binary = base64_decode(text, variant, policy.strict_base64_padding)?;
        Self::decode_binary(&binary, plugin_id, policy)
    }

    pub fn encode_envelope(&self, policy: &SpecPolicy) -> ChunkResult<Base64Envelope> {
        let (binary, stats) = self.encode_binary(policy)?;
        let body = base64_encode_wrapped(
            &binary,
            policy.preferred_base64_variant,
            policy.default_wrap_width,
        );
        let mut headers = BTreeMap::new();
        headers.insert("version".to_string(), self.version.label().to_string());
        headers.insert("format".to_string(), self.format.label().to_string());
        headers.insert("plugin_id".to_string(), self.plugin_id.clone());
        headers.insert(
            "compression".to_string(),
            stats.algorithm.label().to_string(),
        );
        headers.insert("integrity".to_string(), self.integrity.label().to_string());
        headers.insert(
            "variant".to_string(),
            policy.preferred_base64_variant.label().to_string(),
        );
        headers.insert("raw_len".to_string(), self.raw_state.len().to_string());
        headers.insert("frame_len".to_string(), binary.len().to_string());
        headers.insert(
            "frame_checksum".to_string(),
            format_checksum_hex(compute_checksum(self.integrity, &binary)),
        );
        Ok(Base64Envelope { headers, body })
    }

    pub fn decode_envelope(
        envelope: &Base64Envelope,
        policy: &SpecPolicy,
    ) -> ChunkResult<(Self, CompressionStats)> {
        let plugin_id = envelope.required_header("plugin_id")?;
        let variant = Base64Variant::parse_label(envelope.required_header("variant")?)?;
        let integrity = IntegrityAlgorithm::parse_label(envelope.required_header("integrity")?)?;
        let want_checksum = parse_checksum_hex(envelope.required_header("frame_checksum")?)?;
        let binary = base64_decode(&envelope.body, variant, policy.strict_base64_padding)?;
        verify_checksum(
            integrity,
            &binary,
            want_checksum,
            ChunkSpecErrorKind::TotalFrameChecksumMismatch,
        )?;
        let want_frame_len = envelope
            .required_header("frame_len")?
            .parse::<usize>()
            .map_err(|_| {
                ChunkSpecError::new(
                    ChunkSpecErrorKind::InvalidEnvelope,
                    "信封头 frame_len 字段不是有效整数",
                )
            })?;
        if binary.len() != want_frame_len {
            return Err(ChunkSpecError::new(
                ChunkSpecErrorKind::LengthMismatch,
                format!(
                    "信封帧长度不匹配：声明 {} 字节，实际 {} 字节",
                    want_frame_len,
                    binary.len()
                ),
            ));
        }
        Self::decode_binary(&binary, plugin_id, policy)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Base64Envelope {
    pub headers: BTreeMap<String, String>,
    pub body: String,
}

impl Base64Envelope {
    pub fn required_header(&self, key: &str) -> ChunkResult<&str> {
        match self.headers.get(key) {
            Some(val) => Ok(val.as_str()),
            None => Err(ChunkSpecError::new(
                ChunkSpecErrorKind::InvalidEnvelope,
                format!("信封文本缺少必填字段：{}", key),
            )),
        }
    }

    pub fn to_armored_text(&self) -> String {
        let mut lines = Vec::new();
        lines.push(ENVELOPE_BEGIN_TAG.to_string());
        for (k, v) in &self.headers {
            lines.push(format!("{}: {}", k, v));
        }
        lines.push(String::new());
        lines.push(self.body.clone());
        lines.push(ENVELOPE_END_TAG.to_string());
        lines.join("\n")
    }

    pub fn parse_armored_text(text: &str) -> ChunkResult<Self> {
        let raw_lines: Vec<&str> = text.lines().map(str::trim_end).collect();
        let begin_idx = raw_lines
            .iter()
            .position(|line| *line == ENVELOPE_BEGIN_TAG)
            .ok_or_else(|| {
                ChunkSpecError::new(ChunkSpecErrorKind::InvalidEnvelope, "信封文本缺少起始标记")
            })?;
        let end_idx = raw_lines
            .iter()
            .position(|line| *line == ENVELOPE_END_TAG)
            .ok_or_else(|| {
                ChunkSpecError::new(ChunkSpecErrorKind::InvalidEnvelope, "信封文本缺少结束标记")
            })?;
        if end_idx <= begin_idx {
            return Err(ChunkSpecError::new(
                ChunkSpecErrorKind::InvalidEnvelope,
                "信封文本起止标记顺序非法",
            ));
        }
        let mut headers = BTreeMap::new();
        let mut body_start = begin_idx + 1;
        while body_start < end_idx {
            let line = raw_lines[body_start].trim();
            if line.is_empty() {
                body_start += 1;
                break;
            }
            let sep = line.find(':').ok_or_else(|| {
                ChunkSpecError::new(
                    ChunkSpecErrorKind::InvalidEnvelope,
                    format!("信封头字段缺少冒号分隔符：{}", line),
                )
            })?;
            let key = line[..sep].trim();
            let value = line[sep + 1..].trim();
            if key.is_empty() {
                return Err(ChunkSpecError::new(
                    ChunkSpecErrorKind::InvalidEnvelope,
                    "信封头字段键不能为空",
                ));
            }
            headers.insert(key.to_string(), value.to_string());
            body_start += 1;
        }
        let body_lines: Vec<&str> = raw_lines[body_start..end_idx]
            .iter()
            .map(|line| line.trim())
            .filter(|line| !line.is_empty())
            .collect();
        Ok(Self {
            headers,
            body: body_lines.join("\n"),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrationStepRecord {
    pub from_version: ChunkSchemaVersion,
    pub to_version: ChunkSchemaVersion,
    pub from_format: PluginBinaryFormat,
    pub to_format: PluginBinaryFormat,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrationPlan {
    pub source_version: ChunkSchemaVersion,
    pub target_version: ChunkSchemaVersion,
    pub source_format: PluginBinaryFormat,
    pub target_format: PluginBinaryFormat,
    pub steps: Vec<MigrationStepRecord>,
    pub requires_bridge: bool,
    pub is_downgrade: bool,
}

impl MigrationPlan {
    pub fn is_noop(&self) -> bool {
        self.steps.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrationReport {
    pub plan: MigrationPlan,
    pub source_raw_len: usize,
    pub target_raw_len: usize,
    pub source_checksum: u32,
    pub target_checksum: u32,
    pub preserved_metadata_keys: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChunkMigrator {
    allowed_pairs: BTreeSet<(PluginBinaryFormat, PluginBinaryFormat)>,
}

impl Default for ChunkMigrator {
    fn default() -> Self {
        Self::new()
    }
}

impl ChunkMigrator {
    pub fn new() -> Self {
        let mut allowed_pairs = BTreeSet::new();
        for src in PluginBinaryFormat::all_formats() {
            for dst in PluginBinaryFormat::all_formats() {
                if src != dst && !matches!(dst, PluginBinaryFormat::LegacyRaw) {
                    allowed_pairs.insert((src, dst));
                }
            }
        }
        Self { allowed_pairs }
    }

    pub fn plan_migration(
        &self,
        source: &PluginStateChunkFrame,
        target_version: ChunkSchemaVersion,
        target_format: PluginBinaryFormat,
        policy: &SpecPolicy,
    ) -> ChunkResult<MigrationPlan> {
        policy.ensure_format_allowed(source.format)?;
        policy.ensure_format_allowed(target_format)?;
        let is_downgrade = target_version.rank() < source.version.rank();
        if is_downgrade && !policy.allow_lossy_downgrade {
            return Err(ChunkSpecError::new(
                ChunkSpecErrorKind::DowngradeRejected,
                format!(
                    "策略禁止从 {} 降级至 {}",
                    source.version.label(),
                    target_version.label()
                ),
            ));
        }
        if source.format != target_format
            && !self.allowed_pairs.contains(&(source.format, target_format))
        {
            return Err(ChunkSpecError::new(
                ChunkSpecErrorKind::IncompatibleMigration,
                format!(
                    "不支持从插件格式 {} 迁移至 {}",
                    source.format.label(),
                    target_format.label()
                ),
            ));
        }
        let mut steps = Vec::new();
        let mut current_ver = source.version;
        while current_ver.rank() < target_version.rank() {
            let next_ver = match current_ver {
                ChunkSchemaVersion::V1 => ChunkSchemaVersion::V2,
                ChunkSchemaVersion::V2 => ChunkSchemaVersion::V3,
                ChunkSchemaVersion::V3 => ChunkSchemaVersion::V3,
            };
            steps.push(MigrationStepRecord {
                from_version: current_ver,
                to_version: next_ver,
                from_format: source.format,
                to_format: source.format,
                note: format!(
                    "帧头协议从 {} 升级至 {}",
                    current_ver.label(),
                    next_ver.label()
                ),
            });
            current_ver = next_ver;
        }
        if is_downgrade {
            steps.push(MigrationStepRecord {
                from_version: source.version,
                to_version: target_version,
                from_format: source.format,
                to_format: source.format,
                note: format!(
                    "显式允许降级：{} -> {}",
                    source.version.label(),
                    target_version.label()
                ),
            });
        }
        let requires_bridge = source.format.requires_metadata_bridge(target_format);
        if source.format != target_format {
            let note = if requires_bridge {
                format!(
                    "经由规范信封桥接迁移格式：{} -> {}",
                    source.format.label(),
                    target_format.label()
                )
            } else {
                format!(
                    "直接迁移插件格式：{} -> {}",
                    source.format.label(),
                    target_format.label()
                )
            };
            steps.push(MigrationStepRecord {
                from_version: target_version,
                to_version: target_version,
                from_format: source.format,
                to_format: target_format,
                note,
            });
        }
        Ok(MigrationPlan {
            source_version: source.version,
            target_version,
            source_format: source.format,
            target_format,
            steps,
            requires_bridge,
            is_downgrade,
        })
    }

    pub fn migrate_frame(
        &self,
        source: &PluginStateChunkFrame,
        target_version: ChunkSchemaVersion,
        target_format: PluginBinaryFormat,
        policy: &SpecPolicy,
    ) -> ChunkResult<(PluginStateChunkFrame, MigrationReport)> {
        let plan = self.plan_migration(source, target_version, target_format, policy)?;
        let source_checksum = source.raw_checksum();
        let mut target = source.clone();
        target.version = target_version;
        target.format = target_format;
        target.revision = source.revision.saturating_add(1);
        if target_version.supports_metadata() {
            target
                .metadata
                .insert("migrated.from_version", source.version.label(), policy)?;
            target
                .metadata
                .insert("migrated.from_format", source.format.label(), policy)?;
            target
                .metadata
                .insert("migrated.to_format", target_format.label(), policy)?;
            if plan.requires_bridge {
                target
                    .metadata
                    .insert("migrated.bridge", "canonical_envelope", policy)?;
            }
            target.flags.set_has_migration_trail(!plan.is_noop());
            target
                .flags
                .set_contains_metadata(!target.metadata.is_empty());
        } else {
            target.metadata = PluginChunkMetadata::new();
            target.flags.set_contains_metadata(false);
            target.flags.set_has_migration_trail(false);
        }
        let target_checksum = target.raw_checksum();
        let report = MigrationReport {
            plan,
            source_raw_len: source.raw_state.len(),
            target_raw_len: target.raw_state.len(),
            source_checksum,
            target_checksum,
            preserved_metadata_keys: target.metadata.len(),
        };
        Ok((target, report))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChunkAuditEntry {
    pub plugin_id: String,
    pub format: PluginBinaryFormat,
    pub version: ChunkSchemaVersion,
    pub algorithm: CompressionAlgorithm,
    pub raw_len: usize,
    pub frame_len: usize,
    pub payload_checksum: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChunkAuditReport {
    pub total_chunks: usize,
    pub unique_checksums: usize,
    pub duplicate_checksums: BTreeSet<u32>,
    pub total_raw_bytes: usize,
    pub total_frame_bytes: usize,
    pub format_counts: BTreeMap<PluginBinaryFormat, usize>,
    pub algorithm_counts: BTreeMap<CompressionAlgorithm, usize>,
}

#[derive(Debug, Clone, Default)]
pub struct ChunkSpecRegistry {
    entries: BTreeMap<String, PluginStateChunkFrame>,
}

impl ChunkSpecRegistry {
    pub fn new() -> Self {
        Self {
            entries: BTreeMap::new(),
        }
    }

    pub fn insert_frame(
        &mut self,
        frame: PluginStateChunkFrame,
        policy: &SpecPolicy,
    ) -> ChunkResult<()> {
        frame.validate(policy)?;
        if self.entries.contains_key(&frame.plugin_id) {
            return Err(ChunkSpecError::new(
                ChunkSpecErrorKind::DuplicateEntry,
                format!("注册表中已存在插件状态块：{}", frame.plugin_id),
            ));
        }
        self.entries.insert(frame.plugin_id.clone(), frame);
        Ok(())
    }

    pub fn upsert_frame(
        &mut self,
        frame: PluginStateChunkFrame,
        policy: &SpecPolicy,
    ) -> ChunkResult<()> {
        frame.validate(policy)?;
        self.entries.insert(frame.plugin_id.clone(), frame);
        Ok(())
    }

    pub fn get(&self, plugin_id: &str) -> Option<&PluginStateChunkFrame> {
        self.entries.get(plugin_id)
    }

    pub fn remove(&mut self, plugin_id: &str) -> ChunkResult<PluginStateChunkFrame> {
        self.entries.remove(plugin_id).ok_or_else(|| {
            ChunkSpecError::new(
                ChunkSpecErrorKind::EntryNotFound,
                format!("注册表中未找到插件状态块：{}", plugin_id),
            )
        })
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn plugin_ids(&self) -> Vec<String> {
        self.entries.keys().cloned().collect()
    }

    pub fn audit_all(&self, policy: &SpecPolicy) -> ChunkResult<ChunkAuditReport> {
        let mut seen_checksums = BTreeSet::new();
        let mut duplicate_checksums = BTreeSet::new();
        let mut format_counts = BTreeMap::new();
        let mut algorithm_counts = BTreeMap::new();
        let mut total_raw_bytes = 0usize;
        let mut total_frame_bytes = 0usize;

        for frame in self.entries.values() {
            let (binary, stats) = frame.encode_binary(policy)?;
            let crc = frame.raw_checksum();
            if !seen_checksums.insert(crc) {
                duplicate_checksums.insert(crc);
            }
            total_raw_bytes = total_raw_bytes.saturating_add(frame.raw_state.len());
            total_frame_bytes = total_frame_bytes.saturating_add(binary.len());
            *format_counts.entry(frame.format).or_insert(0) += 1;
            *algorithm_counts.entry(stats.algorithm).or_insert(0) += 1;
        }
        Ok(ChunkAuditReport {
            total_chunks: self.entries.len(),
            unique_checksums: seen_checksums.len(),
            duplicate_checksums,
            total_raw_bytes,
            total_frame_bytes,
            format_counts,
            algorithm_counts,
        })
    }

    pub fn export_entries(&self, policy: &SpecPolicy) -> ChunkResult<Vec<ChunkAuditEntry>> {
        let mut items = Vec::with_capacity(self.entries.len());
        for frame in self.entries.values() {
            let (binary, stats) = frame.encode_binary(policy)?;
            items.push(ChunkAuditEntry {
                plugin_id: frame.plugin_id.clone(),
                format: frame.format,
                version: frame.version,
                algorithm: stats.algorithm,
                raw_len: frame.raw_state.len(),
                frame_len: binary.len(),
                payload_checksum: frame.raw_checksum(),
            });
        }
        Ok(items)
    }
}

#[cfg(test)]
mod tests;
