use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MAX_TAG_LEN: usize = 48;
const MAX_NAME_LEN: usize = 96;
const MAX_CATEGORY_DEPTH: usize = 5;
const MAX_CATEGORY_SEGMENT_LEN: usize = 32;
const MAX_FXP_HEADER_BYTES: usize = 56;
const MAX_FXB_HEADER_BYTES: usize = 156;
const MAX_BANK_SLOTS: u16 = 512;
const MAX_PRESET_BYTES: usize = 64 * 1024 * 1024;
const MAX_PAGE_LIMIT: usize = 500;
const FNV1A_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CatalogError {
    InvalidMagic([u8; 4]),
    InvalidContainerKind([u8; 4]),
    TruncatedHeader {
        required: usize,
        actual: usize,
    },
    InvalidPluginKey(String),
    InvalidBankId(String),
    InvalidPresetId(String),
    InvalidName(String),
    InvalidTag(String),
    InvalidCategory(String),
    InvalidStarRating(u8),
    InvalidSlotIndex {
        slot: u16,
        total_slots: u16,
    },
    InvalidBankSlotCount(u16),
    PresetSizeExceeded {
        size: usize,
        limit: usize,
    },
    InvalidProgramCount {
        count: u32,
        limit: u32,
    },
    DuplicateBank(String),
    DuplicatePreset(String),
    DuplicateSlot {
        bank_id: String,
        slot: u16,
    },
    BankNotFound(String),
    PresetNotFound(String),
    PluginMismatch {
        required: String,
        actual: String,
    },
    BankNotEmpty {
        bank_id: String,
        count: usize,
    },
    InvalidPageLimit(usize),
    InvalidTextQuery(String),
    IndexIntegrityViolation(String),
    FormatMismatch {
        required: PresetFormat,
        actual: PresetFormat,
    },
    InvalidUtf8Field(&'static str),
}

impl fmt::Display for CatalogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMagic(m) => {
                write!(
                    f,
                    "预设文件头魔数无效: {:02X}{:02X}{:02X}{:02X}",
                    m[0], m[1], m[2], m[3]
                )
            }
            Self::InvalidContainerKind(k) => {
                write!(
                    f,
                    "不支持的容器类型标识: {:02X}{:02X}{:02X}{:02X}",
                    k[0], k[1], k[2], k[3]
                )
            }
            Self::TruncatedHeader { required, actual } => {
                write!(
                    f,
                    "预设文件头长度不足: 需要 {} 字节，实际 {} 字节",
                    required, actual
                )
            }
            Self::InvalidPluginKey(v) => write!(f, "插件标识无效: {}", v),
            Self::InvalidBankId(v) => write!(f, "预设库标识无效: {}", v),
            Self::InvalidPresetId(v) => write!(f, "预设标识无效: {}", v),
            Self::InvalidName(v) => write!(f, "名称无效: {}", v),
            Self::InvalidTag(v) => write!(f, "标签无效: {}", v),
            Self::InvalidCategory(v) => write!(f, "分类路径无效: {}", v),
            Self::InvalidStarRating(r) => write!(f, "星标评分超出范围(0..=5): {}", r),
            Self::InvalidSlotIndex { slot, total_slots } => {
                write!(f, "槽位索引越界: {} >= {}", slot, total_slots)
            }
            Self::InvalidBankSlotCount(c) => {
                write!(f, "预设库槽位数量无效(1..={}): {}", MAX_BANK_SLOTS, c)
            }
            Self::PresetSizeExceeded { size, limit } => {
                write!(f, "预设体积超出上限: {} 字节 > {} 字节", size, limit)
            }
            Self::InvalidProgramCount { count, limit } => {
                write!(f, "预设库程序数量无效: {} (上限 {})", count, limit)
            }
            Self::DuplicateBank(id) => write!(f, "预设库已存在: {}", id),
            Self::DuplicatePreset(id) => write!(f, "预设已存在: {}", id),
            Self::DuplicateSlot { bank_id, slot } => {
                write!(f, "预设库 {} 的槽位 {} 已被占用", bank_id, slot)
            }
            Self::BankNotFound(id) => write!(f, "未找到预设库: {}", id),
            Self::PresetNotFound(id) => write!(f, "未找到预设: {}", id),
            Self::PluginMismatch { required, actual } => {
                write!(f, "插件标识不匹配: 预期 {}，实际 {}", required, actual)
            }
            Self::BankNotEmpty { bank_id, count } => {
                write!(
                    f,
                    "预设库 {} 仍包含 {} 个预设，无法直接移除",
                    bank_id, count
                )
            }
            Self::InvalidPageLimit(l) => {
                write!(f, "分页大小无效(1..={}): {}", MAX_PAGE_LIMIT, l)
            }
            Self::InvalidTextQuery(q) => write!(f, "检索关键词无效: {}", q),
            Self::IndexIntegrityViolation(msg) => write!(f, "目录索引一致性异常: {}", msg),
            Self::FormatMismatch { required, actual } => {
                write!(f, "预设格式不匹配: 预期 {:?}，实际 {:?}", required, actual)
            }
            Self::InvalidUtf8Field(field) => write!(f, "字段包含非法文本编码: {}", field),
        }
    }
}

impl std::error::Error for CatalogError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PresetFormat {
    FxpRegular,
    FxpOpaque,
    FxbRegular,
    FxbOpaque,
}

impl PresetFormat {
    pub fn is_bank(self) -> bool {
        matches!(self, Self::FxbRegular | Self::FxbOpaque)
    }

    pub fn is_program(self) -> bool {
        matches!(self, Self::FxpRegular | Self::FxpOpaque)
    }

    pub fn fourcc(self) -> [u8; 4] {
        match self {
            Self::FxpRegular => *b"FxCk",
            Self::FxpOpaque => *b"FPCh",
            Self::FxbRegular => *b"FxBk",
            Self::FxbOpaque => *b"FBCh",
        }
    }

    pub fn from_fourcc(bytes: [u8; 4]) -> Result<Self, CatalogError> {
        match &bytes {
            b"FxCk" => Ok(Self::FxpRegular),
            b"FPCh" => Ok(Self::FxpOpaque),
            b"FxBk" => Ok(Self::FxbRegular),
            b"FBCh" => Ok(Self::FxbOpaque),
            _ => Err(CatalogError::InvalidContainerKind(bytes)),
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::FxpRegular => "FXP 参数预设",
            Self::FxpOpaque => "FXP 数据块预设",
            Self::FxbRegular => "FXB 参数预设库",
            Self::FxbOpaque => "FXB 数据块预设库",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PresetOrigin {
    Factory,
    User,
    ThirdParty,
    ImportedFxb,
    ImportedFxp,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresetHeader {
    pub format: PresetFormat,
    pub byte_size: u32,
    pub version: u32,
    pub plugin_unique_id: u32,
    pub plugin_version: u32,
    pub item_count: u32,
    pub name: String,
}

fn read_be_u32(data: &[u8], offset: usize) -> Result<u32, CatalogError> {
    let end = offset.checked_add(4).ok_or(CatalogError::TruncatedHeader {
        required: offset.saturating_add(4),
        actual: data.len(),
    })?;
    let slice = data.get(offset..end).ok_or(CatalogError::TruncatedHeader {
        required: end,
        actual: data.len(),
    })?;
    Ok(u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_fourcc(data: &[u8], offset: usize) -> Result<[u8; 4], CatalogError> {
    let end = offset.checked_add(4).ok_or(CatalogError::TruncatedHeader {
        required: offset.saturating_add(4),
        actual: data.len(),
    })?;
    let slice = data.get(offset..end).ok_or(CatalogError::TruncatedHeader {
        required: end,
        actual: data.len(),
    })?;
    Ok([slice[0], slice[1], slice[2], slice[3]])
}

fn decode_c_field(bytes: &[u8], field: &'static str) -> Result<String, CatalogError> {
    let nul_pos = match bytes.iter().position(|b| *b == 0) {
        Some(i) => i,
        None => bytes.len(),
    };
    let trimmed = &bytes[..nul_pos];
    let text = core::str::from_utf8(trimmed).map_err(|_| CatalogError::InvalidUtf8Field(field))?;
    Ok(text.trim().to_string())
}

pub fn parse_preset_header(data: &[u8]) -> Result<PresetHeader, CatalogError> {
    if data.len() < 28 {
        return Err(CatalogError::TruncatedHeader {
            required: 28,
            actual: data.len(),
        });
    }
    let magic = read_fourcc(data, 0)?;
    if &magic != b"CcnK" {
        return Err(CatalogError::InvalidMagic(magic));
    }
    let byte_size = read_be_u32(data, 4)?;
    if (byte_size as usize) > MAX_PRESET_BYTES {
        return Err(CatalogError::PresetSizeExceeded {
            size: byte_size as usize,
            limit: MAX_PRESET_BYTES,
        });
    }
    let kind_bytes = read_fourcc(data, 8)?;
    let format = PresetFormat::from_fourcc(kind_bytes)?;
    let version = read_be_u32(data, 12)?;
    let plugin_unique_id = read_be_u32(data, 16)?;
    let plugin_version = read_be_u32(data, 20)?;
    let item_count = read_be_u32(data, 24)?;

    if format.is_program() {
        if data.len() < MAX_FXP_HEADER_BYTES {
            return Err(CatalogError::TruncatedHeader {
                required: MAX_FXP_HEADER_BYTES,
                actual: data.len(),
            });
        }
        let name = decode_c_field(&data[28..56], "program_name")?;
        Ok(PresetHeader {
            format,
            byte_size,
            version,
            plugin_unique_id,
            plugin_version,
            item_count,
            name,
        })
    } else {
        if data.len() < MAX_FXB_HEADER_BYTES {
            return Err(CatalogError::TruncatedHeader {
                required: MAX_FXB_HEADER_BYTES,
                actual: data.len(),
            });
        }
        if item_count == 0 || item_count > u32::from(MAX_BANK_SLOTS) {
            return Err(CatalogError::InvalidProgramCount {
                count: item_count,
                limit: u32::from(MAX_BANK_SLOTS),
            });
        }
        Ok(PresetHeader {
            format,
            byte_size,
            version,
            plugin_unique_id,
            plugin_version,
            item_count,
            name: String::new(),
        })
    }
}

pub fn encode_preset_header(header: &PresetHeader) -> Result<Vec<u8>, CatalogError> {
    if (header.byte_size as usize) > MAX_PRESET_BYTES {
        return Err(CatalogError::PresetSizeExceeded {
            size: header.byte_size as usize,
            limit: MAX_PRESET_BYTES,
        });
    }
    let capacity = if header.format.is_program() {
        MAX_FXP_HEADER_BYTES
    } else {
        if header.item_count == 0 || header.item_count > u32::from(MAX_BANK_SLOTS) {
            return Err(CatalogError::InvalidProgramCount {
                count: header.item_count,
                limit: u32::from(MAX_BANK_SLOTS),
            });
        }
        MAX_FXB_HEADER_BYTES
    };
    let mut out = Vec::with_capacity(capacity);
    out.extend_from_slice(b"CcnK");
    out.extend_from_slice(&header.byte_size.to_be_bytes());
    out.extend_from_slice(&header.format.fourcc());
    out.extend_from_slice(&header.version.to_be_bytes());
    out.extend_from_slice(&header.plugin_unique_id.to_be_bytes());
    out.extend_from_slice(&header.plugin_version.to_be_bytes());
    out.extend_from_slice(&header.item_count.to_be_bytes());

    if header.format.is_program() {
        let mut name_buf = [0u8; 28];
        let raw = header.name.as_bytes();
        let copy_len = raw.len().min(27);
        name_buf[..copy_len].copy_from_slice(&raw[..copy_len]);
        out.extend_from_slice(&name_buf);
    } else {
        out.resize(MAX_FXB_HEADER_BYTES, 0u8);
    }
    Ok(out)
}

pub fn compute_fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_OFFSET;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

fn validate_identifier(raw: &str) -> Result<String, ()> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > MAX_NAME_LEN {
        return Err(());
    }
    let valid = trimmed
        .chars()
        .all(|c| !c.is_control() && !c.is_whitespace() && c != ',' && c != ';');
    if !valid {
        return Err(());
    }
    Ok(trimmed.to_string())
}

fn validate_display_name(raw: &str) -> Result<String, CatalogError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().count() > MAX_NAME_LEN {
        return Err(CatalogError::InvalidName(raw.to_string()));
    }
    if trimmed.chars().any(char::is_control) {
        return Err(CatalogError::InvalidName(raw.to_string()));
    }
    Ok(trimmed.to_string())
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct PluginKey(String);

impl PluginKey {
    pub fn parse(raw: &str) -> Result<Self, CatalogError> {
        let v = validate_identifier(raw)
            .map_err(|()| CatalogError::InvalidPluginKey(raw.to_string()))?;
        Ok(Self(v))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct BankId(String);

impl BankId {
    pub fn parse(raw: &str) -> Result<Self, CatalogError> {
        let v =
            validate_identifier(raw).map_err(|()| CatalogError::InvalidBankId(raw.to_string()))?;
        Ok(Self(v))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct PresetId(String);

impl PresetId {
    pub fn parse(raw: &str) -> Result<Self, CatalogError> {
        let v = validate_identifier(raw)
            .map_err(|()| CatalogError::InvalidPresetId(raw.to_string()))?;
        Ok(Self(v))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct TagName(String);

impl TagName {
    pub fn parse(raw: &str) -> Result<Self, CatalogError> {
        let normalized = raw.trim().to_lowercase();
        let len = normalized.chars().count();
        if len == 0 || len > MAX_TAG_LEN {
            return Err(CatalogError::InvalidTag(raw.to_string()));
        }
        let valid = normalized
            .chars()
            .all(|c| !c.is_control() && c != ',' && c != ';' && c != ':' && c != '/');
        if !valid {
            return Err(CatalogError::InvalidTag(raw.to_string()));
        }
        Ok(Self(normalized))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct CategoryPath(String);

impl CategoryPath {
    pub fn parse(raw: &str) -> Result<Self, CatalogError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(CatalogError::InvalidCategory(raw.to_string()));
        }
        let segments: Vec<&str> = trimmed.split('/').collect();
        if segments.len() > MAX_CATEGORY_DEPTH {
            return Err(CatalogError::InvalidCategory(raw.to_string()));
        }
        let mut normalized_parts = Vec::with_capacity(segments.len());
        for seg in segments {
            let part = seg.trim();
            let count = part.chars().count();
            if count == 0 || count > MAX_CATEGORY_SEGMENT_LEN {
                return Err(CatalogError::InvalidCategory(raw.to_string()));
            }
            if part.chars().any(|c| c.is_control() || c == ',' || c == ';') {
                return Err(CatalogError::InvalidCategory(raw.to_string()));
            }
            normalized_parts.push(part);
        }
        Ok(Self(normalized_parts.join("/")))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn starts_with_category(&self, prefix: &CategoryPath) -> bool {
        if self.0 == prefix.0 {
            return true;
        }
        self.0
            .strip_prefix(prefix.0.as_str())
            .is_some_and(|rest| rest.starts_with('/'))
    }

    pub fn depth(&self) -> usize {
        self.0.split('/').count()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct StarRating(u8);

impl StarRating {
    pub fn new(value: u8) -> Result<Self, CatalogError> {
        if value > 5 {
            return Err(CatalogError::InvalidStarRating(value));
        }
        Ok(Self(value))
    }

    pub fn value(self) -> u8 {
        self.0
    }

    pub fn none() -> Self {
        Self(0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresetBank {
    pub bank_id: BankId,
    pub plugin_key: PluginKey,
    pub title: String,
    pub format: PresetFormat,
    pub version: u32,
    pub total_slots: u16,
    pub tags: BTreeSet<TagName>,
}

impl PresetBank {
    pub fn new(
        bank_id: BankId,
        plugin_key: PluginKey,
        title: &str,
        format: PresetFormat,
        version: u32,
        total_slots: u16,
    ) -> Result<Self, CatalogError> {
        if !format.is_bank() {
            return Err(CatalogError::FormatMismatch {
                required: PresetFormat::FxbOpaque,
                actual: format,
            });
        }
        if total_slots == 0 || total_slots > MAX_BANK_SLOTS {
            return Err(CatalogError::InvalidBankSlotCount(total_slots));
        }
        let clean_title = validate_display_name(title)?;
        Ok(Self {
            bank_id,
            plugin_key,
            title: clean_title,
            format,
            version,
            total_slots,
            tags: BTreeSet::new(),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresetEntry {
    pub preset_id: PresetId,
    pub bank_id: BankId,
    pub plugin_key: PluginKey,
    pub slot_index: u16,
    pub name: String,
    pub format: PresetFormat,
    pub origin: PresetOrigin,
    pub category: CategoryPath,
    pub tags: BTreeSet<TagName>,
    pub star_rating: StarRating,
    pub favorite: bool,
    pub author: String,
    pub byte_size: usize,
    pub checksum_fnv1a: u64,
    pub modified_epoch_secs: u64,
}

#[derive(Debug, Clone)]
pub struct NewPresetInput {
    pub preset_id: PresetId,
    pub bank_id: BankId,
    pub plugin_key: PluginKey,
    pub slot_index: u16,
    pub name: String,
    pub format: PresetFormat,
    pub origin: PresetOrigin,
    pub category: CategoryPath,
    pub tags: BTreeSet<TagName>,
    pub star_rating: StarRating,
    pub favorite: bool,
    pub author: String,
    pub byte_size: usize,
    pub checksum_fnv1a: u64,
    pub modified_epoch_secs: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortOrder {
    NameAsc,
    NameDesc,
    StarsDesc,
    ModifiedDesc,
    SlotAsc,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogQuery {
    pub plugin_key: Option<PluginKey>,
    pub bank_id: Option<BankId>,
    pub category_prefix: Option<CategoryPath>,
    pub required_tags: BTreeSet<TagName>,
    pub any_tags: BTreeSet<TagName>,
    pub excluded_tags: BTreeSet<TagName>,
    pub min_stars: Option<StarRating>,
    pub favorites_only: bool,
    pub origin: Option<PresetOrigin>,
    pub format: Option<PresetFormat>,
    pub text_query: Option<String>,
    pub sort_order: SortOrder,
    pub offset: usize,
    pub limit: usize,
}

impl Default for CatalogQuery {
    fn default() -> Self {
        Self {
            plugin_key: None,
            bank_id: None,
            category_prefix: None,
            required_tags: BTreeSet::new(),
            any_tags: BTreeSet::new(),
            excluded_tags: BTreeSet::new(),
            min_stars: None,
            favorites_only: false,
            origin: None,
            format: None,
            text_query: None,
            sort_order: SortOrder::NameAsc,
            offset: 0,
            limit: 50,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogPage {
    pub total_matched: usize,
    pub offset: usize,
    pub limit: usize,
    pub has_more: bool,
    pub items: Vec<PresetEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BankManifestSlot {
    pub slot_index: u16,
    pub preset_id: PresetId,
    pub name: String,
    pub category: CategoryPath,
    pub star_rating: StarRating,
    pub favorite: bool,
    pub checksum_fnv1a: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BankManifest {
    pub bank_id: BankId,
    pub plugin_key: PluginKey,
    pub title: String,
    pub format: PresetFormat,
    pub total_slots: u16,
    pub occupied_slots: usize,
    pub slots: Vec<BankManifestSlot>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogSummary {
    pub bank_count: usize,
    pub preset_count: usize,
    pub favorite_count: usize,
    pub unique_tag_count: usize,
    pub unique_category_count: usize,
    pub total_bytes: usize,
}

#[derive(Debug, Default, Clone)]
pub struct TagCatalog {
    banks: BTreeMap<BankId, PresetBank>,
    presets: BTreeMap<PresetId, PresetEntry>,
    by_plugin: BTreeMap<PluginKey, BTreeSet<PresetId>>,
    by_bank: BTreeMap<BankId, BTreeSet<PresetId>>,
    by_tag: BTreeMap<TagName, BTreeSet<PresetId>>,
    by_category: BTreeMap<CategoryPath, BTreeSet<PresetId>>,
    favorites: BTreeSet<PresetId>,
}

impl TagCatalog {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn summary(&self) -> CatalogSummary {
        let total_bytes = self
            .presets
            .values()
            .fold(0usize, |acc, p| acc.saturating_add(p.byte_size));
        CatalogSummary {
            bank_count: self.banks.len(),
            preset_count: self.presets.len(),
            favorite_count: self.favorites.len(),
            unique_tag_count: self.by_tag.len(),
            unique_category_count: self.by_category.len(),
            total_bytes,
        }
    }

    pub fn register_bank(&mut self, bank: PresetBank) -> Result<(), CatalogError> {
        if self.banks.contains_key(&bank.bank_id) {
            return Err(CatalogError::DuplicateBank(
                bank.bank_id.as_str().to_string(),
            ));
        }
        let bank_id = bank.bank_id.clone();
        self.banks.insert(bank_id.clone(), bank);
        self.by_bank.entry(bank_id).or_default();
        Ok(())
    }

    pub fn get_bank(&self, bank_id: &BankId) -> Option<&PresetBank> {
        self.banks.get(bank_id)
    }

    pub fn remove_bank(&mut self, bank_id: &BankId) -> Result<PresetBank, CatalogError> {
        if !self.banks.contains_key(bank_id) {
            return Err(CatalogError::BankNotFound(bank_id.as_str().to_string()));
        }
        let count = self.by_bank.get(bank_id).map_or(0, BTreeSet::len);
        if count > 0 {
            return Err(CatalogError::BankNotEmpty {
                bank_id: bank_id.as_str().to_string(),
                count,
            });
        }
        self.by_bank.remove(bank_id);
        self.banks
            .remove(bank_id)
            .ok_or_else(|| CatalogError::BankNotFound(bank_id.as_str().to_string()))
    }

    pub fn insert_preset(&mut self, input: NewPresetInput) -> Result<(), CatalogError> {
        if self.presets.contains_key(&input.preset_id) {
            return Err(CatalogError::DuplicatePreset(
                input.preset_id.as_str().to_string(),
            ));
        }
        let bank = self
            .banks
            .get(&input.bank_id)
            .ok_or_else(|| CatalogError::BankNotFound(input.bank_id.as_str().to_string()))?;
        if bank.plugin_key != input.plugin_key {
            return Err(CatalogError::PluginMismatch {
                required: bank.plugin_key.as_str().to_string(),
                actual: input.plugin_key.as_str().to_string(),
            });
        }
        if !input.format.is_program() {
            return Err(CatalogError::FormatMismatch {
                required: PresetFormat::FxpOpaque,
                actual: input.format,
            });
        }
        if input.slot_index >= bank.total_slots {
            return Err(CatalogError::InvalidSlotIndex {
                slot: input.slot_index,
                total_slots: bank.total_slots,
            });
        }
        if input.byte_size > MAX_PRESET_BYTES {
            return Err(CatalogError::PresetSizeExceeded {
                size: input.byte_size,
                limit: MAX_PRESET_BYTES,
            });
        }
        let clean_name = validate_display_name(&input.name)?;
        let clean_author = input.author.trim().to_string();
        if clean_author.chars().any(char::is_control) {
            return Err(CatalogError::InvalidName(input.author));
        }

        if let Some(ids) = self.by_bank.get(&input.bank_id) {
            for existing_id in ids {
                if let Some(existing) = self.presets.get(existing_id)
                    && existing.slot_index == input.slot_index
                {
                    return Err(CatalogError::DuplicateSlot {
                        bank_id: input.bank_id.as_str().to_string(),
                        slot: input.slot_index,
                    });
                }
            }
        }

        let entry = PresetEntry {
            preset_id: input.preset_id,
            bank_id: input.bank_id,
            plugin_key: input.plugin_key,
            slot_index: input.slot_index,
            name: clean_name,
            format: input.format,
            origin: input.origin,
            category: input.category,
            tags: input.tags,
            star_rating: input.star_rating,
            favorite: input.favorite,
            author: clean_author,
            byte_size: input.byte_size,
            checksum_fnv1a: input.checksum_fnv1a,
            modified_epoch_secs: input.modified_epoch_secs,
        };

        self.index_entry(&entry);
        self.presets.insert(entry.preset_id.clone(), entry);
        Ok(())
    }

    pub fn get_preset(&self, preset_id: &PresetId) -> Option<&PresetEntry> {
        self.presets.get(preset_id)
    }

    pub fn remove_preset(&mut self, preset_id: &PresetId) -> Result<PresetEntry, CatalogError> {
        let entry = self
            .presets
            .remove(preset_id)
            .ok_or_else(|| CatalogError::PresetNotFound(preset_id.as_str().to_string()))?;
        self.deindex_entry(&entry);
        Ok(entry)
    }

    pub fn update_preset_name(
        &mut self,
        preset_id: &PresetId,
        new_name: &str,
        modified_epoch_secs: u64,
    ) -> Result<(), CatalogError> {
        let clean = validate_display_name(new_name)?;
        let entry = self
            .presets
            .get_mut(preset_id)
            .ok_or_else(|| CatalogError::PresetNotFound(preset_id.as_str().to_string()))?;
        entry.name = clean;
        entry.modified_epoch_secs = modified_epoch_secs;
        Ok(())
    }

    pub fn move_preset_to_bank(
        &mut self,
        preset_id: &PresetId,
        target_bank_id: &BankId,
        target_slot: u16,
        modified_epoch_secs: u64,
    ) -> Result<(), CatalogError> {
        let (plugin_key, old_bank_id) = {
            let entry = self
                .presets
                .get(preset_id)
                .ok_or_else(|| CatalogError::PresetNotFound(preset_id.as_str().to_string()))?;
            (entry.plugin_key.clone(), entry.bank_id.clone())
        };
        let target_bank = self
            .banks
            .get(target_bank_id)
            .ok_or_else(|| CatalogError::BankNotFound(target_bank_id.as_str().to_string()))?;
        if target_bank.plugin_key != plugin_key {
            return Err(CatalogError::PluginMismatch {
                required: target_bank.plugin_key.as_str().to_string(),
                actual: plugin_key.as_str().to_string(),
            });
        }
        if target_slot >= target_bank.total_slots {
            return Err(CatalogError::InvalidSlotIndex {
                slot: target_slot,
                total_slots: target_bank.total_slots,
            });
        }
        if let Some(ids) = self.by_bank.get(target_bank_id) {
            for existing_id in ids {
                if existing_id != preset_id
                    && let Some(existing) = self.presets.get(existing_id)
                    && existing.slot_index == target_slot
                {
                    return Err(CatalogError::DuplicateSlot {
                        bank_id: target_bank_id.as_str().to_string(),
                        slot: target_slot,
                    });
                }
            }
        }
        if old_bank_id != *target_bank_id {
            if let Some(set) = self.by_bank.get_mut(&old_bank_id) {
                set.remove(preset_id);
            }
            self.by_bank
                .entry(target_bank_id.clone())
                .or_default()
                .insert(preset_id.clone());
        }
        if let Some(entry) = self.presets.get_mut(preset_id) {
            entry.bank_id = target_bank_id.clone();
            entry.slot_index = target_slot;
            entry.modified_epoch_secs = modified_epoch_secs;
        }
        Ok(())
    }

    pub fn add_tag(&mut self, preset_id: &PresetId, tag: TagName) -> Result<bool, CatalogError> {
        let entry = self
            .presets
            .get_mut(preset_id)
            .ok_or_else(|| CatalogError::PresetNotFound(preset_id.as_str().to_string()))?;
        let inserted = entry.tags.insert(tag.clone());
        if inserted {
            self.by_tag
                .entry(tag)
                .or_default()
                .insert(preset_id.clone());
        }
        Ok(inserted)
    }

    pub fn remove_tag(
        &mut self,
        preset_id: &PresetId,
        tag: &TagName,
    ) -> Result<bool, CatalogError> {
        let entry = self
            .presets
            .get_mut(preset_id)
            .ok_or_else(|| CatalogError::PresetNotFound(preset_id.as_str().to_string()))?;
        let removed = entry.tags.remove(tag);
        if removed {
            Self::remove_from_index(&mut self.by_tag, tag, preset_id);
        }
        Ok(removed)
    }

    pub fn replace_tags(
        &mut self,
        preset_id: &PresetId,
        new_tags: BTreeSet<TagName>,
    ) -> Result<(), CatalogError> {
        let old_tags = {
            let entry = self
                .presets
                .get_mut(preset_id)
                .ok_or_else(|| CatalogError::PresetNotFound(preset_id.as_str().to_string()))?;
            core::mem::replace(&mut entry.tags, new_tags.clone())
        };
        for tag in &old_tags {
            if !new_tags.contains(tag) {
                Self::remove_from_index(&mut self.by_tag, tag, preset_id);
            }
        }
        for tag in new_tags {
            if !old_tags.contains(&tag) {
                self.by_tag
                    .entry(tag)
                    .or_default()
                    .insert(preset_id.clone());
            }
        }
        Ok(())
    }

    pub fn bulk_add_tag(
        &mut self,
        preset_ids: &[PresetId],
        tag: &TagName,
    ) -> Result<usize, CatalogError> {
        for id in preset_ids {
            if !self.presets.contains_key(id) {
                return Err(CatalogError::PresetNotFound(id.as_str().to_string()));
            }
        }
        let mut updated = 0usize;
        for id in preset_ids {
            if self.add_tag(id, tag.clone())? {
                updated = updated.saturating_add(1);
            }
        }
        Ok(updated)
    }

    pub fn rename_tag_globally(
        &mut self,
        old_tag: &TagName,
        new_tag: TagName,
    ) -> Result<usize, CatalogError> {
        if old_tag == &new_tag {
            return Ok(0);
        }
        let Some(affected) = self.by_tag.remove(old_tag) else {
            return Ok(0);
        };
        let count = affected.len();
        let target_set = self.by_tag.entry(new_tag.clone()).or_default();
        for id in affected {
            if let Some(entry) = self.presets.get_mut(&id) {
                entry.tags.remove(old_tag);
                entry.tags.insert(new_tag.clone());
            }
            target_set.insert(id);
        }
        Ok(count)
    }

    pub fn delete_tag_globally(&mut self, tag: &TagName) -> usize {
        let Some(affected) = self.by_tag.remove(tag) else {
            return 0;
        };
        let count = affected.len();
        for id in affected {
            if let Some(entry) = self.presets.get_mut(&id) {
                entry.tags.remove(tag);
            }
        }
        count
    }

    pub fn set_category(
        &mut self,
        preset_id: &PresetId,
        new_category: CategoryPath,
    ) -> Result<(), CatalogError> {
        let old_category = {
            let entry = self
                .presets
                .get_mut(preset_id)
                .ok_or_else(|| CatalogError::PresetNotFound(preset_id.as_str().to_string()))?;
            core::mem::replace(&mut entry.category, new_category.clone())
        };
        if old_category != new_category {
            Self::remove_from_index(&mut self.by_category, &old_category, preset_id);
            self.by_category
                .entry(new_category)
                .or_default()
                .insert(preset_id.clone());
        }
        Ok(())
    }

    pub fn set_favorite(
        &mut self,
        preset_id: &PresetId,
        favorite: bool,
    ) -> Result<(), CatalogError> {
        let entry = self
            .presets
            .get_mut(preset_id)
            .ok_or_else(|| CatalogError::PresetNotFound(preset_id.as_str().to_string()))?;
        entry.favorite = favorite;
        if favorite {
            self.favorites.insert(preset_id.clone());
        } else {
            self.favorites.remove(preset_id);
        }
        Ok(())
    }

    pub fn toggle_favorite(&mut self, preset_id: &PresetId) -> Result<bool, CatalogError> {
        let entry = self
            .presets
            .get_mut(preset_id)
            .ok_or_else(|| CatalogError::PresetNotFound(preset_id.as_str().to_string()))?;
        entry.favorite = !entry.favorite;
        let state = entry.favorite;
        if state {
            self.favorites.insert(preset_id.clone());
        } else {
            self.favorites.remove(preset_id);
        }
        Ok(state)
    }

    pub fn set_star_rating(
        &mut self,
        preset_id: &PresetId,
        rating: StarRating,
    ) -> Result<(), CatalogError> {
        let entry = self
            .presets
            .get_mut(preset_id)
            .ok_or_else(|| CatalogError::PresetNotFound(preset_id.as_str().to_string()))?;
        entry.star_rating = rating;
        Ok(())
    }

    pub fn tag_facets(&self) -> BTreeMap<TagName, usize> {
        let mut out = BTreeMap::new();
        for (tag, ids) in &self.by_tag {
            out.insert(tag.clone(), ids.len());
        }
        out
    }

    pub fn category_facets(&self) -> BTreeMap<CategoryPath, usize> {
        let mut out = BTreeMap::new();
        for (cat, ids) in &self.by_category {
            out.insert(cat.clone(), ids.len());
        }
        out
    }

    pub fn search(&self, query: &CatalogQuery) -> Result<CatalogPage, CatalogError> {
        if query.limit == 0 || query.limit > MAX_PAGE_LIMIT {
            return Err(CatalogError::InvalidPageLimit(query.limit));
        }
        let text_needle = match &query.text_query {
            Some(raw) => {
                let lowered = raw.trim().to_lowercase();
                if lowered.chars().any(char::is_control) {
                    return Err(CatalogError::InvalidTextQuery(raw.clone()));
                }
                if lowered.is_empty() {
                    None
                } else {
                    Some(lowered)
                }
            }
            None => None,
        };

        let mut candidates: Option<BTreeSet<PresetId>> = None;

        if query.favorites_only {
            candidates = Some(self.favorites.clone());
        }
        if let Some(bank_id) = &query.bank_id {
            let set = match self.by_bank.get(bank_id) {
                Some(v) => v.clone(),
                None => BTreeSet::new(),
            };
            Self::intersect_into(&mut candidates, &set);
        }
        if let Some(plugin_key) = &query.plugin_key {
            let set = match self.by_plugin.get(plugin_key) {
                Some(v) => v.clone(),
                None => BTreeSet::new(),
            };
            Self::intersect_into(&mut candidates, &set);
        }
        for req_tag in &query.required_tags {
            let set = match self.by_tag.get(req_tag) {
                Some(v) => v.clone(),
                None => BTreeSet::new(),
            };
            Self::intersect_into(&mut candidates, &set);
        }
        if !query.any_tags.is_empty() {
            let mut union = BTreeSet::new();
            for any_tag in &query.any_tags {
                if let Some(ids) = self.by_tag.get(any_tag) {
                    for id in ids {
                        union.insert(id.clone());
                    }
                }
            }
            Self::intersect_into(&mut candidates, &union);
        }

        let mut matched: Vec<PresetEntry> = Vec::new();
        let iter_ids: Vec<PresetId> = match candidates {
            Some(set) => set.into_iter().collect(),
            None => self.presets.keys().cloned().collect(),
        };

        for id in iter_ids {
            let Some(entry) = self.presets.get(&id) else {
                continue;
            };
            if query.favorites_only && !entry.favorite {
                continue;
            }
            if let Some(min_stars) = query.min_stars
                && entry.star_rating.value() < min_stars.value()
            {
                continue;
            }
            if let Some(origin) = query.origin
                && entry.origin != origin
            {
                continue;
            }
            if let Some(format) = query.format
                && entry.format != format
            {
                continue;
            }
            if let Some(prefix) = &query.category_prefix
                && !entry.category.starts_with_category(prefix)
            {
                continue;
            }
            if query.excluded_tags.iter().any(|t| entry.tags.contains(t)) {
                continue;
            }
            if let Some(needle) = &text_needle
                && !Self::matches_text(entry, needle)
            {
                continue;
            }
            matched.push(entry.clone());
        }

        matched.sort_by(|a, b| match query.sort_order {
            SortOrder::NameAsc => a
                .name
                .to_lowercase()
                .cmp(&b.name.to_lowercase())
                .then_with(|| a.preset_id.cmp(&b.preset_id)),
            SortOrder::NameDesc => b
                .name
                .to_lowercase()
                .cmp(&a.name.to_lowercase())
                .then_with(|| a.preset_id.cmp(&b.preset_id)),
            SortOrder::StarsDesc => b
                .star_rating
                .cmp(&a.star_rating)
                .then_with(|| b.favorite.cmp(&a.favorite))
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
                .then_with(|| a.preset_id.cmp(&b.preset_id)),
            SortOrder::ModifiedDesc => b
                .modified_epoch_secs
                .cmp(&a.modified_epoch_secs)
                .then_with(|| a.preset_id.cmp(&b.preset_id)),
            SortOrder::SlotAsc => a
                .bank_id
                .cmp(&b.bank_id)
                .then_with(|| a.slot_index.cmp(&b.slot_index))
                .then_with(|| a.preset_id.cmp(&b.preset_id)),
        });

        let total_matched = matched.len();
        let start = query.offset.min(total_matched);
        let end = start.saturating_add(query.limit).min(total_matched);
        let items = matched[start..end].to_vec();
        let has_more = end < total_matched;

        Ok(CatalogPage {
            total_matched,
            offset: query.offset,
            limit: query.limit,
            has_more,
            items,
        })
    }

    pub fn export_bank_manifest(&self, bank_id: &BankId) -> Result<BankManifest, CatalogError> {
        let bank = self
            .banks
            .get(bank_id)
            .ok_or_else(|| CatalogError::BankNotFound(bank_id.as_str().to_string()))?;
        let mut slots = Vec::new();
        if let Some(ids) = self.by_bank.get(bank_id) {
            for id in ids {
                if let Some(entry) = self.presets.get(id) {
                    slots.push(BankManifestSlot {
                        slot_index: entry.slot_index,
                        preset_id: entry.preset_id.clone(),
                        name: entry.name.clone(),
                        category: entry.category.clone(),
                        star_rating: entry.star_rating,
                        favorite: entry.favorite,
                        checksum_fnv1a: entry.checksum_fnv1a,
                    });
                }
            }
        }
        slots.sort_by_key(|s| s.slot_index);
        Ok(BankManifest {
            bank_id: bank.bank_id.clone(),
            plugin_key: bank.plugin_key.clone(),
            title: bank.title.clone(),
            format: bank.format,
            total_slots: bank.total_slots,
            occupied_slots: slots.len(),
            slots,
        })
    }

    pub fn verify_index_integrity(&self) -> Result<(), CatalogError> {
        let mut rebuilt_plugin: BTreeMap<PluginKey, BTreeSet<PresetId>> = BTreeMap::new();
        let mut rebuilt_bank: BTreeMap<BankId, BTreeSet<PresetId>> = BTreeMap::new();
        for bank_id in self.banks.keys() {
            rebuilt_bank.entry(bank_id.clone()).or_default();
        }
        let mut rebuilt_tag: BTreeMap<TagName, BTreeSet<PresetId>> = BTreeMap::new();
        let mut rebuilt_category: BTreeMap<CategoryPath, BTreeSet<PresetId>> = BTreeMap::new();
        let mut rebuilt_favorites: BTreeSet<PresetId> = BTreeSet::new();

        for (id, entry) in &self.presets {
            if !self.banks.contains_key(&entry.bank_id) {
                return Err(CatalogError::IndexIntegrityViolation(format!(
                    "预设 {} 引用了不存在的预设库 {}",
                    id.as_str(),
                    entry.bank_id.as_str()
                )));
            }
            rebuilt_plugin
                .entry(entry.plugin_key.clone())
                .or_default()
                .insert(id.clone());
            rebuilt_bank
                .entry(entry.bank_id.clone())
                .or_default()
                .insert(id.clone());
            for tag in &entry.tags {
                rebuilt_tag
                    .entry(tag.clone())
                    .or_default()
                    .insert(id.clone());
            }
            rebuilt_category
                .entry(entry.category.clone())
                .or_default()
                .insert(id.clone());
            if entry.favorite {
                rebuilt_favorites.insert(id.clone());
            }
        }

        if self.by_plugin != rebuilt_plugin {
            return Err(CatalogError::IndexIntegrityViolation(
                "插件索引与主表不一致".to_string(),
            ));
        }
        if self.by_bank != rebuilt_bank {
            return Err(CatalogError::IndexIntegrityViolation(
                "预设库索引与主表不一致".to_string(),
            ));
        }
        if self.by_tag != rebuilt_tag {
            return Err(CatalogError::IndexIntegrityViolation(
                "标签倒排索引与主表不一致".to_string(),
            ));
        }
        if self.by_category != rebuilt_category {
            return Err(CatalogError::IndexIntegrityViolation(
                "分类倒排索引与主表不一致".to_string(),
            ));
        }
        if self.favorites != rebuilt_favorites {
            return Err(CatalogError::IndexIntegrityViolation(
                "星标收藏索引与主表不一致".to_string(),
            ));
        }
        Ok(())
    }

    fn index_entry(&mut self, entry: &PresetEntry) {
        self.by_plugin
            .entry(entry.plugin_key.clone())
            .or_default()
            .insert(entry.preset_id.clone());
        self.by_bank
            .entry(entry.bank_id.clone())
            .or_default()
            .insert(entry.preset_id.clone());
        for tag in &entry.tags {
            self.by_tag
                .entry(tag.clone())
                .or_default()
                .insert(entry.preset_id.clone());
        }
        self.by_category
            .entry(entry.category.clone())
            .or_default()
            .insert(entry.preset_id.clone());
        if entry.favorite {
            self.favorites.insert(entry.preset_id.clone());
        }
    }

    fn deindex_entry(&mut self, entry: &PresetEntry) {
        Self::remove_from_index(&mut self.by_plugin, &entry.plugin_key, &entry.preset_id);
        if let Some(set) = self.by_bank.get_mut(&entry.bank_id) {
            set.remove(&entry.preset_id);
        }
        for tag in &entry.tags {
            Self::remove_from_index(&mut self.by_tag, tag, &entry.preset_id);
        }
        Self::remove_from_index(&mut self.by_category, &entry.category, &entry.preset_id);
        self.favorites.remove(&entry.preset_id);
    }

    fn remove_from_index<K: Ord>(
        index: &mut BTreeMap<K, BTreeSet<PresetId>>,
        key: &K,
        preset_id: &PresetId,
    ) {
        let should_drop = if let Some(set) = index.get_mut(key) {
            set.remove(preset_id);
            set.is_empty()
        } else {
            false
        };
        if should_drop {
            index.remove(key);
        }
    }

    fn intersect_into(acc: &mut Option<BTreeSet<PresetId>>, next: &BTreeSet<PresetId>) {
        match acc {
            Some(current) => {
                current.retain(|id| next.contains(id));
            }
            None => {
                *acc = Some(next.clone());
            }
        }
    }

    fn matches_text(entry: &PresetEntry, needle: &str) -> bool {
        if entry.name.to_lowercase().contains(needle) {
            return true;
        }
        if entry.author.to_lowercase().contains(needle) {
            return true;
        }
        if entry.category.as_str().to_lowercase().contains(needle) {
            return true;
        }
        entry.tags.iter().any(|t| t.as_str().contains(needle))
    }
}

#[cfg(test)]
mod tests;
