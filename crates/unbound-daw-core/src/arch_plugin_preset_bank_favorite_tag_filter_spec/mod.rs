use core::cmp::Ordering;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MAX_TAG_EXPR_DEPTH: usize = 16;
const MAX_PREFIX_LEN: usize = 12;
const MAX_PAGE_SIZE: usize = 500;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PresetBankError {
    EmptyPluginId,
    EmptyBankId,
    EmptyPresetId,
    EmptyPresetName,
    EmptyTagKey,
    EmptyTagValue,
    DuplicateBankId(String),
    UnknownBank(String),
    DuplicatePresetId(String),
    UnknownPreset(String),
    ReadOnlyBank(String),
    CannotRestoreFactoryPreset(String),
    InvalidRating(u8),
    InvalidPageSize(usize),
    InvalidCursor(String),
    InvalidQueryExpression(String),
    TagNestingLimitExceeded(usize),
    InvalidFuzzyThreshold(u32),
    InvalidAliasTarget(String),
    BankLimitExceeded(usize),
    PresetLimitExceeded(usize),
}

impl fmt::Display for PresetBankError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyPluginId => write!(f, "插件标识符不能为空"),
            Self::EmptyBankId => write!(f, "预置库标识符不能为空"),
            Self::EmptyPresetId => write!(f, "预置标识符不能为空"),
            Self::EmptyPresetName => write!(f, "预置显示名称不能为空"),
            Self::EmptyTagKey => write!(f, "标签维度键不能为空"),
            Self::EmptyTagValue => write!(f, "标签值不能为空"),
            Self::DuplicateBankId(id) => write!(f, "预置库标识符重复：{}", id),
            Self::UnknownBank(id) => write!(f, "未找到指定预置库：{}", id),
            Self::DuplicatePresetId(id) => write!(f, "预置标识符重复：{}", id),
            Self::UnknownPreset(id) => write!(f, "未找到指定预置：{}", id),
            Self::ReadOnlyBank(id) => write!(f, "预置库为只读状态，不允许写入：{}", id),
            Self::CannotRestoreFactoryPreset(id) => {
                write!(f, "该预置没有可恢复的厂牌基线版本：{}", id)
            }
            Self::InvalidRating(score) => {
                write!(f, "星级评分超出有效范围（0 至 10 半星单位）：{}", score)
            }
            Self::InvalidPageSize(size) => {
                write!(f, "分页大小无效（需在 1 至 500 之间）：{}", size)
            }
            Self::InvalidCursor(cursor) => write!(f, "分页游标格式无效：{}", cursor),
            Self::InvalidQueryExpression(reason) => write!(f, "查询表达式无效：{}", reason),
            Self::TagNestingLimitExceeded(depth) => {
                write!(f, "标签过滤表达式嵌套深度超出上限：{}", depth)
            }
            Self::InvalidFuzzyThreshold(threshold) => {
                write!(f, "模糊检索阈值无效（需在 0 至 10000 之间）：{}", threshold)
            }
            Self::InvalidAliasTarget(msg) => write!(f, "标签别名映射无效：{}", msg),
            Self::BankLimitExceeded(limit) => write!(f, "预置库数量超出索引上限：{}", limit),
            Self::PresetLimitExceeded(limit) => write!(f, "预置条目数量超出索引上限：{}", limit),
        }
    }
}

impl std::error::Error for PresetBankError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PresetTier {
    Factory,
    Expansion,
    CloudCache,
    Imported,
    User,
}

impl PresetTier {
    pub fn default_precedence(self) -> u16 {
        match self {
            Self::Factory => 100,
            Self::Expansion => 200,
            Self::CloudCache => 300,
            Self::Imported => 400,
            Self::User => 500,
        }
    }

    pub fn is_user_writable(self) -> bool {
        matches!(self, Self::User | Self::Imported)
    }

    pub fn as_key(self) -> &'static str {
        match self {
            Self::Factory => "factory",
            Self::Expansion => "expansion",
            Self::CloudCache => "cloud_cache",
            Self::Imported => "imported",
            Self::User => "user",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PresetKey {
    pub plugin_id: String,
    pub bank_id: String,
    pub preset_id: String,
}

impl PresetKey {
    pub fn new(
        plugin_id: impl Into<String>,
        bank_id: impl Into<String>,
        preset_id: impl Into<String>,
    ) -> Self {
        Self {
            plugin_id: plugin_id.into(),
            bank_id: bank_id.into(),
            preset_id: preset_id.into(),
        }
    }

    pub fn logical_id(&self) -> LogicalPresetId {
        LogicalPresetId {
            plugin_id: self.plugin_id.clone(),
            preset_id: self.preset_id.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LogicalPresetId {
    pub plugin_id: String,
    pub preset_id: String,
}

impl LogicalPresetId {
    pub fn new(plugin_id: impl Into<String>, preset_id: impl Into<String>) -> Self {
        Self {
            plugin_id: plugin_id.into(),
            preset_id: preset_id.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BankDescriptor {
    pub plugin_id: String,
    pub bank_id: String,
    pub display_name: String,
    pub tier: PresetTier,
    pub vendor: String,
    pub schema_version: u32,
    pub read_only: bool,
    pub priority_override: Option<u16>,
    pub created_at_ms: u64,
    pub updated_at_ms: u64,
}

impl BankDescriptor {
    pub fn new(
        plugin_id: impl Into<String>,
        bank_id: impl Into<String>,
        display_name: impl Into<String>,
        tier: PresetTier,
    ) -> Self {
        let read_only = !tier.is_user_writable();
        Self {
            plugin_id: plugin_id.into(),
            bank_id: bank_id.into(),
            display_name: display_name.into(),
            tier,
            vendor: String::new(),
            schema_version: 1,
            read_only,
            priority_override: None,
            created_at_ms: 0,
            updated_at_ms: 0,
        }
    }

    pub fn effective_precedence(&self) -> u16 {
        self.priority_override
            .unwrap_or_else(|| self.tier.default_precedence())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RatingScore(u8);

impl RatingScore {
    pub fn new(half_stars: u8) -> Result<Self, PresetBankError> {
        if half_stars > 10 {
            return Err(PresetBankError::InvalidRating(half_stars));
        }
        Ok(Self(half_stars))
    }

    pub fn unrated() -> Self {
        Self(0)
    }

    pub fn from_whole_stars(stars: u8) -> Result<Self, PresetBankError> {
        if stars > 5 {
            return Err(PresetBankError::InvalidRating(stars.saturating_mul(2)));
        }
        Ok(Self(stars * 2))
    }

    pub fn half_stars(self) -> u8 {
        self.0
    }

    pub fn whole_stars_floor(self) -> u8 {
        self.0 / 2
    }

    pub fn is_rated(self) -> bool {
        self.0 > 0
    }
}

impl Default for RatingScore {
    fn default() -> Self {
        Self::unrated()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FavoriteRecord {
    pub is_favorite: bool,
    pub rating: RatingScore,
    pub usage_count: u64,
    pub last_used_at_ms: u64,
    pub pinned_rank: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TagDimension {
    Instrument,
    Genre,
    Character,
    Articulation,
    Mood,
    Author,
    TempoBand,
    KeySignature,
    Custom(String),
}

impl TagDimension {
    pub fn as_key(&self) -> String {
        match self {
            Self::Instrument => "instrument".to_string(),
            Self::Genre => "genre".to_string(),
            Self::Character => "character".to_string(),
            Self::Articulation => "articulation".to_string(),
            Self::Mood => "mood".to_string(),
            Self::Author => "author".to_string(),
            Self::TempoBand => "tempo_band".to_string(),
            Self::KeySignature => "key_signature".to_string(),
            Self::Custom(name) => normalize_token(name),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresetRecord {
    pub key: PresetKey,
    pub display_name: String,
    pub author: String,
    pub description: String,
    pub tier: PresetTier,
    pub tags: BTreeMap<String, BTreeSet<String>>,
    pub created_at_ms: u64,
    pub updated_at_ms: u64,
    pub shadows_bank_id: Option<String>,
    pub content_hash: u64,
}

impl PresetRecord {
    pub fn new(
        plugin_id: impl Into<String>,
        bank_id: impl Into<String>,
        preset_id: impl Into<String>,
        display_name: impl Into<String>,
        tier: PresetTier,
    ) -> Self {
        let key = PresetKey::new(plugin_id, bank_id, preset_id);
        let name = display_name.into();
        let content_hash = compute_record_hash(&key, &name, "", "", &BTreeMap::new());
        Self {
            key,
            display_name: name,
            author: String::new(),
            description: String::new(),
            tier,
            tags: BTreeMap::new(),
            created_at_ms: 0,
            updated_at_ms: 0,
            shadows_bank_id: None,
            content_hash,
        }
    }

    pub fn add_tag(
        &mut self,
        dimension: &TagDimension,
        value: impl AsRef<str>,
    ) -> Result<(), PresetBankError> {
        let dim_key = dimension.as_key();
        if dim_key.is_empty() {
            return Err(PresetBankError::EmptyTagKey);
        }
        let val_norm = normalize_token(value.as_ref());
        if val_norm.is_empty() {
            return Err(PresetBankError::EmptyTagValue);
        }
        self.tags.entry(dim_key).or_default().insert(val_norm);
        self.refresh_content_hash();
        Ok(())
    }

    pub fn refresh_content_hash(&mut self) {
        self.content_hash = compute_record_hash(
            &self.key,
            &self.display_name,
            &self.author,
            &self.description,
            &self.tags,
        );
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedPresetView {
    pub logical_id: LogicalPresetId,
    pub active_key: PresetKey,
    pub display_name: String,
    pub author: String,
    pub description: String,
    pub origin_tier: PresetTier,
    pub overridden_bank_ids: Vec<String>,
    pub is_user_override: bool,
    pub is_shadowed: bool,
    pub tags: BTreeMap<String, BTreeSet<String>>,
    pub favorite: FavoriteRecord,
    pub created_at_ms: u64,
    pub updated_at_ms: u64,
    pub match_score_bps: u32,
    pub match_kind: Option<TextMatchKind>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TextMatchKind {
    Exact,
    Prefix,
    WordBoundaryPrefix,
    Substring,
    Subsequence,
    EditDistance,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FuzzyConfig {
    pub enable_prefix: bool,
    pub enable_substring: bool,
    pub enable_subsequence: bool,
    pub max_edit_distance: usize,
    pub min_score_bps: u32,
}

impl Default for FuzzyConfig {
    fn default() -> Self {
        Self {
            enable_prefix: true,
            enable_substring: true,
            enable_subsequence: true,
            max_edit_distance: 2,
            min_score_bps: 3000,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextMatchResult {
    pub score_bps: u32,
    pub kind: TextMatchKind,
    pub matched_field: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TagFilterExpr {
    MatchAll,
    MatchTag {
        dimension: TagDimension,
        value: String,
    },
    MatchAnyValue {
        dimension: TagDimension,
        values: Vec<String>,
    },
    MatchDimensionPresent {
        dimension: TagDimension,
    },
    And(Vec<TagFilterExpr>),
    Or(Vec<TagFilterExpr>),
    Not(Box<TagFilterExpr>),
}

impl TagFilterExpr {
    pub fn validate(&self, depth: usize) -> Result<(), PresetBankError> {
        if depth > MAX_TAG_EXPR_DEPTH {
            return Err(PresetBankError::TagNestingLimitExceeded(depth));
        }
        match self {
            Self::MatchAll => Ok(()),
            Self::MatchTag { dimension, value } => {
                if dimension.as_key().is_empty() {
                    return Err(PresetBankError::EmptyTagKey);
                }
                if normalize_token(value).is_empty() {
                    return Err(PresetBankError::EmptyTagValue);
                }
                Ok(())
            }
            Self::MatchAnyValue { dimension, values } => {
                if dimension.as_key().is_empty() {
                    return Err(PresetBankError::EmptyTagKey);
                }
                if values.is_empty() {
                    return Err(PresetBankError::InvalidQueryExpression(
                        "多值标签过滤列表不能为空".to_string(),
                    ));
                }
                for val in values {
                    if normalize_token(val).is_empty() {
                        return Err(PresetBankError::EmptyTagValue);
                    }
                }
                Ok(())
            }
            Self::MatchDimensionPresent { dimension } => {
                if dimension.as_key().is_empty() {
                    return Err(PresetBankError::EmptyTagKey);
                }
                Ok(())
            }
            Self::And(items) | Self::Or(items) => {
                for item in items {
                    item.validate(depth + 1)?;
                }
                Ok(())
            }
            Self::Not(inner) => inner.validate(depth + 1),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct TagAliasRegistry {
    aliases: BTreeMap<(String, String), String>,
}

impl TagAliasRegistry {
    pub fn new() -> Self {
        Self {
            aliases: BTreeMap::new(),
        }
    }

    pub fn register(
        &mut self,
        dimension: &TagDimension,
        alias: impl AsRef<str>,
        canonical: impl AsRef<str>,
    ) -> Result<(), PresetBankError> {
        let dim_key = dimension.as_key();
        if dim_key.is_empty() {
            return Err(PresetBankError::EmptyTagKey);
        }
        let alias_norm = normalize_token(alias.as_ref());
        let canonical_norm = normalize_token(canonical.as_ref());
        if alias_norm.is_empty() || canonical_norm.is_empty() {
            return Err(PresetBankError::EmptyTagValue);
        }
        if alias_norm == canonical_norm {
            return Err(PresetBankError::InvalidAliasTarget(
                "别名与规范值不能相同".to_string(),
            ));
        }
        if let Some(target) = self.aliases.get(&(dim_key.clone(), canonical_norm.clone()))
            && target == &alias_norm
        {
            return Err(PresetBankError::InvalidAliasTarget(
                "检测到循环标签别名映射".to_string(),
            ));
        }
        self.aliases.insert((dim_key, alias_norm), canonical_norm);
        Ok(())
    }

    pub fn resolve(&self, dim_key: &str, value: &str) -> String {
        let mut current = normalize_token(value);
        let mut visited = BTreeSet::new();
        while visited.insert(current.clone()) {
            let key = (dim_key.to_string(), current.clone());
            match self.aliases.get(&key) {
                Some(next) => current = next.clone(),
                None => break,
            }
        }
        current
    }

    pub fn len(&self) -> usize {
        self.aliases.len()
    }

    pub fn is_empty(&self) -> bool {
        self.aliases.is_empty()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortField {
    FavoriteFirst,
    PinnedRank,
    Rating,
    UsageCount,
    LastUsed,
    DisplayName,
    TierPrecedence,
    CreatedAt,
    UpdatedAt,
    RelevanceScore,
    PresetId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortDirection {
    Asc,
    Desc,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SortKey {
    pub field: SortField,
    pub direction: SortDirection,
}

impl SortKey {
    pub fn asc(field: SortField) -> Self {
        Self {
            field,
            direction: SortDirection::Asc,
        }
    }

    pub fn desc(field: SortField) -> Self {
        Self {
            field,
            direction: SortDirection::Desc,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SortPolicy {
    pub keys: Vec<SortKey>,
}

impl Default for SortPolicy {
    fn default() -> Self {
        Self {
            keys: vec![
                SortKey::desc(SortField::FavoriteFirst),
                SortKey::asc(SortField::PinnedRank),
                SortKey::desc(SortField::Rating),
                SortKey::desc(SortField::UsageCount),
                SortKey::asc(SortField::DisplayName),
            ],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageRequest {
    pub page_size: usize,
    pub offset: usize,
    pub cursor: Option<String>,
}

impl Default for PageRequest {
    fn default() -> Self {
        Self {
            page_size: 50,
            offset: 0,
            cursor: None,
        }
    }
}

impl PageRequest {
    pub fn validate(&self) -> Result<usize, PresetBankError> {
        if self.page_size == 0 || self.page_size > MAX_PAGE_SIZE {
            return Err(PresetBankError::InvalidPageSize(self.page_size));
        }
        if let Some(cursor) = &self.cursor {
            let trimmed = cursor.trim();
            let stripped = trimmed
                .strip_prefix("off:")
                .ok_or_else(|| PresetBankError::InvalidCursor(cursor.clone()))?;
            stripped
                .parse::<usize>()
                .map_err(|_| PresetBankError::InvalidCursor(cursor.clone()))
        } else {
            Ok(self.offset)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageResult {
    pub items: Vec<ResolvedPresetView>,
    pub total_matched: usize,
    pub offset: usize,
    pub page_size: usize,
    pub next_cursor: Option<String>,
    pub plan: QueryPlan,
    pub facets: Option<FacetReport>,
    pub cache_signature: QueryCacheSignature,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FacetReport {
    pub by_tier: BTreeMap<String, usize>,
    pub by_bank: BTreeMap<String, usize>,
    pub by_dimension: BTreeMap<String, BTreeMap<String, usize>>,
    pub favorite_count: usize,
    pub rated_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlannerStepKind {
    PluginScopeFilter,
    TierScopeFilter,
    BankScopeFilter,
    FavoriteSetIntersection,
    MinRatingFilter,
    TagIndexIntersection,
    TagExprPostFilter,
    PrefixIndexScan,
    FuzzyTextScore,
    LayerShadowResolve,
    SortAndPaginate,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannerStep {
    pub kind: PlannerStepKind,
    pub detail: String,
    pub estimated_before: usize,
    pub estimated_after: usize,
    pub selectivity_bps: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryPlan {
    pub steps: Vec<PlannerStep>,
    pub estimated_final_count: usize,
    pub used_prefix_index: bool,
    pub used_tag_index: bool,
    pub used_favorite_index: bool,
    pub cache_signature: QueryCacheSignature,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct QueryCacheSignature {
    pub hash: u64,
    pub index_epoch: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PresetQuery {
    pub plugin_id: Option<String>,
    pub tiers: BTreeSet<PresetTier>,
    pub bank_ids: BTreeSet<String>,
    pub favorites_only: bool,
    pub min_rating: Option<RatingScore>,
    pub tag_filter: Option<TagFilterExpr>,
    pub text_query: Option<String>,
    pub fuzzy_config: FuzzyConfig,
    pub sort_policy: SortPolicy,
    pub page: PageRequest,
    pub include_shadowed: bool,
    pub include_facets: bool,
}

impl PresetQuery {
    pub fn validate(&self) -> Result<usize, PresetBankError> {
        if self.fuzzy_config.min_score_bps > 10000 {
            return Err(PresetBankError::InvalidFuzzyThreshold(
                self.fuzzy_config.min_score_bps,
            ));
        }
        if let Some(expr) = &self.tag_filter {
            expr.validate(0)?;
        }
        self.page.validate()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexStats {
    pub bank_count: usize,
    pub raw_preset_count: usize,
    pub effective_preset_count: usize,
    pub shadowed_preset_count: usize,
    pub favorite_count: usize,
    pub rated_count: usize,
    pub prefix_token_count: usize,
    pub tag_posting_count: usize,
    pub alias_count: usize,
    pub index_epoch: u64,
}

#[derive(Debug, Clone)]
pub struct IndexLimits {
    pub max_banks: usize,
    pub max_presets: usize,
}

impl Default for IndexLimits {
    fn default() -> Self {
        Self {
            max_banks: 4096,
            max_presets: 200_000,
        }
    }
}

#[derive(Debug, Clone)]
pub struct PresetBankFavoriteIndex {
    limits: IndexLimits,
    banks: BTreeMap<(String, String), BankDescriptor>,
    presets: BTreeMap<PresetKey, PresetRecord>,
    favorites: BTreeMap<LogicalPresetId, FavoriteRecord>,
    aliases: TagAliasRegistry,
    by_plugin: BTreeMap<String, BTreeSet<PresetKey>>,
    by_tier: BTreeMap<PresetTier, BTreeSet<PresetKey>>,
    by_bank: BTreeMap<(String, String), BTreeSet<PresetKey>>,
    by_tag: BTreeMap<(String, String), BTreeSet<PresetKey>>,
    by_prefix: BTreeMap<String, BTreeSet<PresetKey>>,
    favorite_set: BTreeSet<LogicalPresetId>,
    by_logical: BTreeMap<LogicalPresetId, BTreeSet<PresetKey>>,
    index_epoch: u64,
}

impl Default for PresetBankFavoriteIndex {
    fn default() -> Self {
        Self::new()
    }
}

impl PresetBankFavoriteIndex {
    pub fn new() -> Self {
        Self::with_limits(IndexLimits::default())
    }

    pub fn with_limits(limits: IndexLimits) -> Self {
        Self {
            limits,
            banks: BTreeMap::new(),
            presets: BTreeMap::new(),
            favorites: BTreeMap::new(),
            aliases: TagAliasRegistry::new(),
            by_plugin: BTreeMap::new(),
            by_tier: BTreeMap::new(),
            by_bank: BTreeMap::new(),
            by_tag: BTreeMap::new(),
            by_prefix: BTreeMap::new(),
            favorite_set: BTreeSet::new(),
            by_logical: BTreeMap::new(),
            index_epoch: 1,
        }
    }

    pub fn index_epoch(&self) -> u64 {
        self.index_epoch
    }

    pub fn register_bank(&mut self, descriptor: BankDescriptor) -> Result<(), PresetBankError> {
        if descriptor.plugin_id.trim().is_empty() {
            return Err(PresetBankError::EmptyPluginId);
        }
        if descriptor.bank_id.trim().is_empty() {
            return Err(PresetBankError::EmptyBankId);
        }
        let key = (descriptor.plugin_id.clone(), descriptor.bank_id.clone());
        if self.banks.contains_key(&key) {
            return Err(PresetBankError::DuplicateBankId(descriptor.bank_id));
        }
        if self.banks.len() >= self.limits.max_banks {
            return Err(PresetBankError::BankLimitExceeded(self.limits.max_banks));
        }
        self.banks.insert(key, descriptor);
        self.bump_epoch();
        Ok(())
    }

    pub fn remove_bank(
        &mut self,
        plugin_id: &str,
        bank_id: &str,
    ) -> Result<usize, PresetBankError> {
        let bank_key = (plugin_id.to_string(), bank_id.to_string());
        if !self.banks.contains_key(&bank_key) {
            return Err(PresetBankError::UnknownBank(bank_id.to_string()));
        }
        let removed_keys: Vec<PresetKey> = self
            .by_bank
            .remove(&bank_key)
            .map(|set| set.into_iter().collect())
            .unwrap_or_default();
        for key in &removed_keys {
            self.remove_preset_from_secondary(key);
            self.presets.remove(key);
        }
        self.banks.remove(&bank_key);
        self.bump_epoch();
        Ok(removed_keys.len())
    }

    pub fn get_bank(&self, plugin_id: &str, bank_id: &str) -> Option<&BankDescriptor> {
        self.banks
            .get(&(plugin_id.to_string(), bank_id.to_string()))
    }

    pub fn register_tag_alias(
        &mut self,
        dimension: &TagDimension,
        alias: impl AsRef<str>,
        canonical: impl AsRef<str>,
    ) -> Result<(), PresetBankError> {
        self.aliases.register(dimension, alias, canonical)?;
        self.rebuild_derived_indexes();
        Ok(())
    }

    pub fn insert_preset(&mut self, mut record: PresetRecord) -> Result<(), PresetBankError> {
        self.validate_preset_write(&record)?;
        if self.presets.contains_key(&record.key) {
            return Err(PresetBankError::DuplicatePresetId(
                record.key.preset_id.clone(),
            ));
        }
        if self.presets.len() >= self.limits.max_presets {
            return Err(PresetBankError::PresetLimitExceeded(
                self.limits.max_presets,
            ));
        }
        let bank = self
            .banks
            .get(&(record.key.plugin_id.clone(), record.key.bank_id.clone()))
            .ok_or_else(|| PresetBankError::UnknownBank(record.key.bank_id.clone()))?;
        record.tier = bank.tier;
        record.tags = self.canonicalize_tag_map(&record.tags);
        record.refresh_content_hash();
        self.add_preset_to_secondary(&record);
        self.presets.insert(record.key.clone(), record);
        self.bump_epoch();
        Ok(())
    }

    pub fn upsert_preset(&mut self, mut record: PresetRecord) -> Result<(), PresetBankError> {
        self.validate_preset_write(&record)?;
        let bank_tier = self
            .banks
            .get(&(record.key.plugin_id.clone(), record.key.bank_id.clone()))
            .ok_or_else(|| PresetBankError::UnknownBank(record.key.bank_id.clone()))?
            .tier;
        let is_existing = self.presets.contains_key(&record.key);
        if !is_existing && self.presets.len() >= self.limits.max_presets {
            return Err(PresetBankError::PresetLimitExceeded(
                self.limits.max_presets,
            ));
        }
        if is_existing {
            self.remove_preset_from_secondary(&record.key);
        }
        record.tier = bank_tier;
        record.tags = self.canonicalize_tag_map(&record.tags);
        record.refresh_content_hash();
        self.add_preset_to_secondary(&record);
        self.presets.insert(record.key.clone(), record);
        self.bump_epoch();
        Ok(())
    }

    pub fn remove_preset(&mut self, key: &PresetKey) -> Result<PresetRecord, PresetBankError> {
        let bank = self
            .banks
            .get(&(key.plugin_id.clone(), key.bank_id.clone()))
            .ok_or_else(|| PresetBankError::UnknownBank(key.bank_id.clone()))?;
        if bank.read_only {
            return Err(PresetBankError::ReadOnlyBank(key.bank_id.clone()));
        }
        let record = self
            .presets
            .remove(key)
            .ok_or_else(|| PresetBankError::UnknownPreset(key.preset_id.clone()))?;
        self.remove_preset_from_secondary(key);
        self.bump_epoch();
        Ok(record)
    }

    pub fn override_factory_preset(
        &mut self,
        user_bank_id: &str,
        mut override_record: PresetRecord,
    ) -> Result<(), PresetBankError> {
        let plugin_id = override_record.key.plugin_id.clone();
        let logical_id = LogicalPresetId::new(&plugin_id, &override_record.key.preset_id);
        let baseline_bank_id = self
            .resolve_active_key(&logical_id)
            .map(|k| k.bank_id.clone())
            .ok_or_else(|| PresetBankError::UnknownPreset(logical_id.preset_id.clone()))?;
        override_record.key.bank_id = user_bank_id.to_string();
        override_record.shadows_bank_id = Some(baseline_bank_id);
        self.upsert_preset(override_record)
    }

    pub fn restore_factory_preset(
        &mut self,
        plugin_id: &str,
        preset_id: &str,
    ) -> Result<PresetKey, PresetBankError> {
        let logical_id = LogicalPresetId::new(plugin_id, preset_id);
        let keys: Vec<PresetKey> = self
            .by_logical
            .get(&logical_id)
            .map(|set| set.iter().cloned().collect())
            .unwrap_or_default();
        if keys.is_empty() {
            return Err(PresetBankError::UnknownPreset(preset_id.to_string()));
        }
        let has_factory_baseline = keys.iter().any(|k| {
            self.presets
                .get(k)
                .is_some_and(|p| matches!(p.tier, PresetTier::Factory | PresetTier::Expansion))
        });
        if !has_factory_baseline {
            return Err(PresetBankError::CannotRestoreFactoryPreset(
                preset_id.to_string(),
            ));
        }
        let removable: Vec<PresetKey> = keys
            .into_iter()
            .filter(|k| {
                self.banks
                    .get(&(k.plugin_id.clone(), k.bank_id.clone()))
                    .is_some_and(|b| !b.read_only && b.tier.is_user_writable())
            })
            .collect();
        if removable.is_empty() {
            return Err(PresetBankError::CannotRestoreFactoryPreset(
                preset_id.to_string(),
            ));
        }
        for key in removable {
            self.presets.remove(&key);
            self.remove_preset_from_secondary(&key);
        }
        self.bump_epoch();
        self.resolve_active_key(&logical_id)
            .cloned()
            .ok_or_else(|| PresetBankError::UnknownPreset(preset_id.to_string()))
    }

    pub fn set_favorite(
        &mut self,
        logical_id: &LogicalPresetId,
        is_favorite: bool,
    ) -> Result<(), PresetBankError> {
        self.ensure_logical_exists(logical_id)?;
        let entry = self.favorites.entry(logical_id.clone()).or_default();
        entry.is_favorite = is_favorite;
        if is_favorite {
            self.favorite_set.insert(logical_id.clone());
        } else {
            self.favorite_set.remove(logical_id);
        }
        self.bump_epoch();
        Ok(())
    }

    pub fn toggle_favorite(
        &mut self,
        logical_id: &LogicalPresetId,
    ) -> Result<bool, PresetBankError> {
        self.ensure_logical_exists(logical_id)?;
        let next = !self
            .favorites
            .get(logical_id)
            .is_some_and(|fav| fav.is_favorite);
        self.set_favorite(logical_id, next)?;
        Ok(next)
    }

    pub fn set_rating(
        &mut self,
        logical_id: &LogicalPresetId,
        rating: RatingScore,
    ) -> Result<(), PresetBankError> {
        self.ensure_logical_exists(logical_id)?;
        let entry = self.favorites.entry(logical_id.clone()).or_default();
        entry.rating = rating;
        self.bump_epoch();
        Ok(())
    }

    pub fn set_pinned_rank(
        &mut self,
        logical_id: &LogicalPresetId,
        pinned_rank: Option<u32>,
    ) -> Result<(), PresetBankError> {
        self.ensure_logical_exists(logical_id)?;
        let entry = self.favorites.entry(logical_id.clone()).or_default();
        entry.pinned_rank = pinned_rank;
        self.bump_epoch();
        Ok(())
    }

    pub fn record_usage(
        &mut self,
        logical_id: &LogicalPresetId,
        timestamp_ms: u64,
    ) -> Result<u64, PresetBankError> {
        self.ensure_logical_exists(logical_id)?;
        let entry = self.favorites.entry(logical_id.clone()).or_default();
        entry.usage_count = entry.usage_count.saturating_add(1);
        if timestamp_ms > entry.last_used_at_ms {
            entry.last_used_at_ms = timestamp_ms;
        }
        let count = entry.usage_count;
        self.bump_epoch();
        Ok(count)
    }

    pub fn resolve_preset(&self, logical_id: &LogicalPresetId) -> Option<ResolvedPresetView> {
        let keys = self.by_logical.get(logical_id)?;
        let ordered = self.order_keys_by_precedence(keys);
        let active_key = ordered.first()?;
        let active = self.presets.get(active_key)?;
        let overridden_bank_ids: Vec<String> =
            ordered.iter().skip(1).map(|k| k.bank_id.clone()).collect();
        let is_user_override = active.tier.is_user_writable() && !overridden_bank_ids.is_empty();
        let favorite = self.favorites.get(logical_id).cloned().unwrap_or_default();
        Some(ResolvedPresetView {
            logical_id: logical_id.clone(),
            active_key: active.key.clone(),
            display_name: active.display_name.clone(),
            author: active.author.clone(),
            description: active.description.clone(),
            origin_tier: active.tier,
            overridden_bank_ids,
            is_user_override,
            is_shadowed: false,
            tags: active.tags.clone(),
            favorite,
            created_at_ms: active.created_at_ms,
            updated_at_ms: active.updated_at_ms,
            match_score_bps: 0,
            match_kind: None,
        })
    }

    pub fn rebuild_derived_indexes(&mut self) {
        self.by_plugin.clear();
        self.by_tier.clear();
        self.by_bank.clear();
        self.by_tag.clear();
        self.by_prefix.clear();
        self.by_logical.clear();
        let records: Vec<PresetRecord> = self.presets.values().cloned().collect();
        for mut record in records {
            record.tags = self.canonicalize_tag_map(&record.tags);
            record.refresh_content_hash();
            self.add_preset_to_secondary(&record);
            self.presets.insert(record.key.clone(), record);
        }
        self.bump_epoch();
    }

    pub fn stats(&self) -> IndexStats {
        let effective = self.by_logical.len();
        let raw = self.presets.len();
        let rated_count = self
            .favorites
            .values()
            .filter(|f| f.rating.is_rated())
            .count();
        IndexStats {
            bank_count: self.banks.len(),
            raw_preset_count: raw,
            effective_preset_count: effective,
            shadowed_preset_count: raw.saturating_sub(effective),
            favorite_count: self.favorite_set.len(),
            rated_count,
            prefix_token_count: self.by_prefix.len(),
            tag_posting_count: self.by_tag.len(),
            alias_count: self.aliases.len(),
            index_epoch: self.index_epoch,
        }
    }

    pub fn deterministic_fingerprint(&self) -> u64 {
        let mut h = FNV_OFFSET_BASIS;
        h = hash_u64(h, self.index_epoch);
        for (plugin, bank) in self.banks.keys() {
            h = hash_str(h, plugin);
            h = hash_str(h, bank);
        }
        for record in self.presets.values() {
            h = hash_u64(h, record.content_hash);
        }
        for (logical, fav) in &self.favorites {
            h = hash_str(h, &logical.plugin_id);
            h = hash_str(h, &logical.preset_id);
            h = hash_u64(h, u64::from(fav.is_favorite));
            h = hash_u64(h, u64::from(fav.rating.half_stars()));
            h = hash_u64(h, fav.usage_count);
            h = hash_u64(h, fav.last_used_at_ms);
        }
        h
    }

    pub fn plan_query(&self, query: &PresetQuery) -> Result<QueryPlan, PresetBankError> {
        query.validate()?;
        let total = self.presets.len();
        let mut est = total;
        let mut steps = Vec::new();
        let mut used_prefix_index = false;
        let mut used_tag_index = false;
        let mut used_favorite_index = false;

        if let Some(plugin_id) = &query.plugin_id {
            let count = self.by_plugin.get(plugin_id).map_or(0, BTreeSet::len);
            let next = est.min(count);
            steps.push(make_step(
                PlannerStepKind::PluginScopeFilter,
                format!("按插件作用域限定：{}", plugin_id),
                est,
                next,
            ));
            est = next;
        }

        if !query.tiers.is_empty() {
            let count: usize = query
                .tiers
                .iter()
                .map(|tier| self.by_tier.get(tier).map_or(0, BTreeSet::len))
                .sum();
            let next = est.min(count);
            steps.push(make_step(
                PlannerStepKind::TierScopeFilter,
                format!("按预置库层级限定：{} 项", query.tiers.len()),
                est,
                next,
            ));
            est = next;
        }

        if !query.bank_ids.is_empty() {
            let count: usize = self
                .by_bank
                .iter()
                .filter(|((_, bank_id), _)| query.bank_ids.contains(bank_id))
                .map(|(_, set)| set.len())
                .sum();
            let next = est.min(count);
            steps.push(make_step(
                PlannerStepKind::BankScopeFilter,
                format!("按指定预置库限定：{} 项", query.bank_ids.len()),
                est,
                next,
            ));
            est = next;
        }

        if query.favorites_only {
            used_favorite_index = true;
            let count = self.favorite_set.len();
            let next = est.min(count);
            steps.push(make_step(
                PlannerStepKind::FavoriteSetIntersection,
                "星标收藏集合求交".to_string(),
                est,
                next,
            ));
            est = next;
        }

        if let Some(min_rating) = query.min_rating
            && min_rating.is_rated()
        {
            let count = self
                .favorites
                .values()
                .filter(|fav| fav.rating >= min_rating)
                .count();
            let next = est.min(count);
            steps.push(make_step(
                PlannerStepKind::MinRatingFilter,
                format!("最低星级过滤：{}", min_rating.half_stars()),
                est,
                next,
            ));
            est = next;
        }

        if let Some(expr) = &query.tag_filter {
            let positive_terms = collect_top_level_and_tags(expr, &self.aliases);
            if !positive_terms.is_empty() {
                used_tag_index = true;
                let min_posting = positive_terms
                    .iter()
                    .map(|term| self.by_tag.get(term).map_or(0, BTreeSet::len))
                    .min()
                    .unwrap_or(0);
                let next = est.min(min_posting);
                steps.push(make_step(
                    PlannerStepKind::TagIndexIntersection,
                    format!("多维标签倒排索引求交：{} 项条件", positive_terms.len()),
                    est,
                    next,
                ));
                est = next;
            }
            if !matches!(expr, TagFilterExpr::MatchAll) {
                let next = est;
                steps.push(make_step(
                    PlannerStepKind::TagExprPostFilter,
                    "标签布尔表达式精筛".to_string(),
                    est,
                    next,
                ));
            }
        }

        if let Some(text) = &query.text_query {
            let norm = normalize_token(text);
            if !norm.is_empty() {
                if query.fuzzy_config.enable_prefix {
                    used_prefix_index = true;
                    let prefix_key = truncate_prefix(&norm);
                    let count = self.by_prefix.get(&prefix_key).map_or(0, BTreeSet::len);
                    let next = if query.fuzzy_config.max_edit_distance > 0
                        || query.fuzzy_config.enable_subsequence
                        || query.fuzzy_config.enable_substring
                    {
                        est.min(count.max(est / 4))
                    } else {
                        est.min(count)
                    };
                    steps.push(make_step(
                        PlannerStepKind::PrefixIndexScan,
                        format!("前缀倒排扫描：{}", prefix_key),
                        est,
                        next,
                    ));
                    est = next;
                }
                let next = est;
                steps.push(make_step(
                    PlannerStepKind::FuzzyTextScore,
                    format!("文本模糊匹配评分：{}", norm),
                    est,
                    next,
                ));
            }
        }

        if !query.include_shadowed {
            let next = est.min(self.by_logical.len());
            steps.push(make_step(
                PlannerStepKind::LayerShadowResolve,
                "分层覆盖消解（隐藏被遮蔽条目）".to_string(),
                est,
                next,
            ));
            est = next;
        }

        steps.push(make_step(
            PlannerStepKind::SortAndPaginate,
            format!("多因子排序与分页（页大小 {}）", query.page.page_size),
            est,
            est.min(query.page.page_size),
        ));

        let cache_signature = self.compute_cache_signature(query);
        Ok(QueryPlan {
            steps,
            estimated_final_count: est,
            used_prefix_index,
            used_tag_index,
            used_favorite_index,
            cache_signature,
        })
    }

    pub fn execute_query(&self, query: &PresetQuery) -> Result<PageResult, PresetBankError> {
        let offset = query.validate()?;
        let plan = self.plan_query(query)?;
        let candidates = self.gather_initial_candidates(query);

        let normalized_text = query
            .text_query
            .as_deref()
            .map(normalize_token)
            .filter(|s| !s.is_empty());

        let mut matched_records: Vec<(&PresetRecord, u32, Option<TextMatchKind>)> = Vec::new();
        for key in candidates {
            let Some(record) = self.presets.get(&key) else {
                continue;
            };
            if let Some(plugin_id) = &query.plugin_id
                && &record.key.plugin_id != plugin_id
            {
                continue;
            }
            if !query.tiers.is_empty() && !query.tiers.contains(&record.tier) {
                continue;
            }
            if !query.bank_ids.is_empty() && !query.bank_ids.contains(&record.key.bank_id) {
                continue;
            }
            let logical_id = record.key.logical_id();
            if query.favorites_only && !self.favorite_set.contains(&logical_id) {
                continue;
            }
            if let Some(min_rating) = query.min_rating {
                let current_rating = self
                    .favorites
                    .get(&logical_id)
                    .map(|f| f.rating)
                    .unwrap_or_default();
                if current_rating < min_rating {
                    continue;
                }
            }
            if let Some(expr) = &query.tag_filter
                && !self.eval_tag_expr(record, expr)
            {
                continue;
            }
            let (score_bps, match_kind) = match &normalized_text {
                Some(q_text) => {
                    match score_record_text(record, q_text, &query.fuzzy_config, &self.banks) {
                        Some(res) => (res.score_bps, Some(res.kind)),
                        None => continue,
                    }
                }
                None => (0, None),
            };
            matched_records.push((record, score_bps, match_kind));
        }

        let mut views = self.materialize_views(matched_records, query.include_shadowed);
        self.sort_views(&mut views, &query.sort_policy);

        let facets = if query.include_facets {
            Some(build_facets(&views))
        } else {
            None
        };

        let total_matched = views.len();
        let page_size = query.page.page_size;
        let end = offset.saturating_add(page_size).min(total_matched);
        let items = if offset < total_matched {
            views[offset..end].to_vec()
        } else {
            Vec::new()
        };
        let next_cursor = if end < total_matched {
            Some(format!("off:{}", end))
        } else {
            None
        };

        Ok(PageResult {
            items,
            total_matched,
            offset,
            page_size,
            next_cursor,
            cache_signature: plan.cache_signature,
            plan,
            facets,
        })
    }

    fn gather_initial_candidates(&self, query: &PresetQuery) -> BTreeSet<PresetKey> {
        let mut current: Option<BTreeSet<PresetKey>> = None;

        if let Some(plugin_id) = &query.plugin_id {
            let set = self.by_plugin.get(plugin_id).cloned().unwrap_or_default();
            current = Some(intersect_opt(current, set));
        }

        if !query.tiers.is_empty() {
            let mut union = BTreeSet::new();
            for tier in &query.tiers {
                if let Some(set) = self.by_tier.get(tier) {
                    union.extend(set.iter().cloned());
                }
            }
            current = Some(intersect_opt(current, union));
        }

        if !query.bank_ids.is_empty() {
            let mut union = BTreeSet::new();
            for ((_, bank_id), set) in &self.by_bank {
                if query.bank_ids.contains(bank_id) {
                    union.extend(set.iter().cloned());
                }
            }
            current = Some(intersect_opt(current, union));
        }

        if query.favorites_only {
            let mut fav_keys = BTreeSet::new();
            for logical_id in &self.favorite_set {
                if let Some(keys) = self.by_logical.get(logical_id) {
                    fav_keys.extend(keys.iter().cloned());
                }
            }
            current = Some(intersect_opt(current, fav_keys));
        }

        if let Some(expr) = &query.tag_filter {
            let positive_terms = collect_top_level_and_tags(expr, &self.aliases);
            for term in positive_terms {
                let set = self.by_tag.get(&term).cloned().unwrap_or_default();
                current = Some(intersect_opt(current, set));
            }
        }

        if let Some(text) = &query.text_query {
            let norm = normalize_token(text);
            let strict_prefix = !norm.is_empty()
                && query.fuzzy_config.enable_prefix
                && !query.fuzzy_config.enable_substring
                && !query.fuzzy_config.enable_subsequence
                && query.fuzzy_config.max_edit_distance == 0;
            if strict_prefix {
                let prefix_key = truncate_prefix(&norm);
                let set = self.by_prefix.get(&prefix_key).cloned().unwrap_or_default();
                current = Some(intersect_opt(current, set));
            }
        }

        current.unwrap_or_else(|| self.presets.keys().cloned().collect())
    }

    fn materialize_views(
        &self,
        matched: Vec<(&PresetRecord, u32, Option<TextMatchKind>)>,
        include_shadowed: bool,
    ) -> Vec<ResolvedPresetView> {
        if include_shadowed {
            return matched
                .into_iter()
                .map(|(record, score, kind)| {
                    let logical_id = record.key.logical_id();
                    let active_key = self.resolve_active_key(&logical_id);
                    let is_shadowed = active_key.is_some_and(|k| k != &record.key);
                    let favorite = self.favorites.get(&logical_id).cloned().unwrap_or_default();
                    let overridden_bank_ids: Vec<String> = self
                        .by_logical
                        .get(&logical_id)
                        .map(|keys| {
                            self.order_keys_by_precedence(keys)
                                .into_iter()
                                .filter(|k| *k != &record.key)
                                .map(|k| k.bank_id.clone())
                                .collect()
                        })
                        .unwrap_or_default();
                    let is_user_override = record.tier.is_user_writable()
                        && !is_shadowed
                        && !overridden_bank_ids.is_empty();
                    ResolvedPresetView {
                        logical_id,
                        active_key: record.key.clone(),
                        display_name: record.display_name.clone(),
                        author: record.author.clone(),
                        description: record.description.clone(),
                        origin_tier: record.tier,
                        overridden_bank_ids,
                        is_user_override,
                        is_shadowed,
                        tags: record.tags.clone(),
                        favorite,
                        created_at_ms: record.created_at_ms,
                        updated_at_ms: record.updated_at_ms,
                        match_score_bps: score,
                        match_kind: kind,
                    }
                })
                .collect();
        }

        let mut best_by_logical: BTreeMap<
            LogicalPresetId,
            (&PresetRecord, u32, Option<TextMatchKind>),
        > = BTreeMap::new();
        for (record, score, kind) in matched {
            let logical_id = record.key.logical_id();
            let replace = match best_by_logical.get(&logical_id) {
                None => true,
                Some((existing, _, _)) => {
                    self.compare_key_precedence(&record.key, &existing.key) == Ordering::Less
                }
            };
            if replace {
                best_by_logical.insert(logical_id, (record, score, kind));
            }
        }

        best_by_logical
            .into_iter()
            .map(|(logical_id, (record, score, kind))| {
                let ordered = self
                    .by_logical
                    .get(&logical_id)
                    .map(|keys| self.order_keys_by_precedence(keys))
                    .unwrap_or_default();
                let overridden_bank_ids: Vec<String> = ordered
                    .into_iter()
                    .filter(|k| *k != &record.key)
                    .map(|k| k.bank_id.clone())
                    .collect();
                let is_user_override =
                    record.tier.is_user_writable() && !overridden_bank_ids.is_empty();
                let favorite = self.favorites.get(&logical_id).cloned().unwrap_or_default();
                ResolvedPresetView {
                    logical_id,
                    active_key: record.key.clone(),
                    display_name: record.display_name.clone(),
                    author: record.author.clone(),
                    description: record.description.clone(),
                    origin_tier: record.tier,
                    overridden_bank_ids,
                    is_user_override,
                    is_shadowed: false,
                    tags: record.tags.clone(),
                    favorite,
                    created_at_ms: record.created_at_ms,
                    updated_at_ms: record.updated_at_ms,
                    match_score_bps: score,
                    match_kind: kind,
                }
            })
            .collect()
    }

    fn sort_views(&self, views: &mut [ResolvedPresetView], policy: &SortPolicy) {
        views.sort_by(|a, b| {
            for sort_key in &policy.keys {
                let raw = match sort_key.field {
                    SortField::FavoriteFirst => a.favorite.is_favorite.cmp(&b.favorite.is_favorite),
                    SortField::PinnedRank => compare_optional_rank(
                        a.favorite.pinned_rank,
                        b.favorite.pinned_rank,
                        sort_key.direction,
                    ),
                    SortField::Rating => a.favorite.rating.cmp(&b.favorite.rating),
                    SortField::UsageCount => a.favorite.usage_count.cmp(&b.favorite.usage_count),
                    SortField::LastUsed => {
                        a.favorite.last_used_at_ms.cmp(&b.favorite.last_used_at_ms)
                    }
                    SortField::DisplayName => a
                        .display_name
                        .to_lowercase()
                        .cmp(&b.display_name.to_lowercase()),
                    SortField::TierPrecedence => {
                        let pa =
                            self.bank_precedence(&a.active_key.plugin_id, &a.active_key.bank_id);
                        let pb =
                            self.bank_precedence(&b.active_key.plugin_id, &b.active_key.bank_id);
                        pa.cmp(&pb)
                    }
                    SortField::CreatedAt => a.created_at_ms.cmp(&b.created_at_ms),
                    SortField::UpdatedAt => a.updated_at_ms.cmp(&b.updated_at_ms),
                    SortField::RelevanceScore => a.match_score_bps.cmp(&b.match_score_bps),
                    SortField::PresetId => a.logical_id.preset_id.cmp(&b.logical_id.preset_id),
                };
                if raw != Ordering::Equal {
                    return match sort_key.field {
                        SortField::PinnedRank => raw,
                        _ => match sort_key.direction {
                            SortDirection::Asc => raw,
                            SortDirection::Desc => raw.reverse(),
                        },
                    };
                }
            }
            a.active_key.cmp(&b.active_key)
        });
    }

    fn eval_tag_expr(&self, record: &PresetRecord, expr: &TagFilterExpr) -> bool {
        match expr {
            TagFilterExpr::MatchAll => true,
            TagFilterExpr::MatchTag { dimension, value } => {
                let dim_key = dimension.as_key();
                let canonical = self.aliases.resolve(&dim_key, value);
                record
                    .tags
                    .get(&dim_key)
                    .is_some_and(|set| set.contains(&canonical))
            }
            TagFilterExpr::MatchAnyValue { dimension, values } => {
                let dim_key = dimension.as_key();
                let Some(set) = record.tags.get(&dim_key) else {
                    return false;
                };
                values.iter().any(|val| {
                    let canonical = self.aliases.resolve(&dim_key, val);
                    set.contains(&canonical)
                })
            }
            TagFilterExpr::MatchDimensionPresent { dimension } => {
                let dim_key = dimension.as_key();
                record.tags.get(&dim_key).is_some_and(|set| !set.is_empty())
            }
            TagFilterExpr::And(items) => items.iter().all(|item| self.eval_tag_expr(record, item)),
            TagFilterExpr::Or(items) => {
                if items.is_empty() {
                    return false;
                }
                items.iter().any(|item| self.eval_tag_expr(record, item))
            }
            TagFilterExpr::Not(inner) => !self.eval_tag_expr(record, inner),
        }
    }

    fn validate_preset_write(&self, record: &PresetRecord) -> Result<(), PresetBankError> {
        if record.key.plugin_id.trim().is_empty() {
            return Err(PresetBankError::EmptyPluginId);
        }
        if record.key.bank_id.trim().is_empty() {
            return Err(PresetBankError::EmptyBankId);
        }
        if record.key.preset_id.trim().is_empty() {
            return Err(PresetBankError::EmptyPresetId);
        }
        if record.display_name.trim().is_empty() {
            return Err(PresetBankError::EmptyPresetName);
        }
        let bank = self
            .banks
            .get(&(record.key.plugin_id.clone(), record.key.bank_id.clone()))
            .ok_or_else(|| PresetBankError::UnknownBank(record.key.bank_id.clone()))?;
        if bank.read_only {
            return Err(PresetBankError::ReadOnlyBank(record.key.bank_id.clone()));
        }
        for (dim_key, values) in &record.tags {
            if dim_key.trim().is_empty() {
                return Err(PresetBankError::EmptyTagKey);
            }
            for val in values {
                if normalize_token(val).is_empty() {
                    return Err(PresetBankError::EmptyTagValue);
                }
            }
        }
        Ok(())
    }

    fn canonicalize_tag_map(
        &self,
        tags: &BTreeMap<String, BTreeSet<String>>,
    ) -> BTreeMap<String, BTreeSet<String>> {
        let mut out = BTreeMap::new();
        for (dim, values) in tags {
            let dim_key = normalize_token(dim);
            let entry = out.entry(dim_key.clone()).or_insert_with(BTreeSet::new);
            for val in values {
                entry.insert(self.aliases.resolve(&dim_key, val));
            }
        }
        out
    }

    fn add_preset_to_secondary(&mut self, record: &PresetRecord) {
        let key = &record.key;
        self.by_plugin
            .entry(key.plugin_id.clone())
            .or_default()
            .insert(key.clone());
        self.by_tier
            .entry(record.tier)
            .or_default()
            .insert(key.clone());
        self.by_bank
            .entry((key.plugin_id.clone(), key.bank_id.clone()))
            .or_default()
            .insert(key.clone());
        self.by_logical
            .entry(key.logical_id())
            .or_default()
            .insert(key.clone());
        for (dim, values) in &record.tags {
            for val in values {
                self.by_tag
                    .entry((dim.clone(), val.clone()))
                    .or_default()
                    .insert(key.clone());
                self.index_prefixes_for_text(val, key);
            }
        }
        self.index_prefixes_for_text(&record.display_name, key);
        if !record.author.trim().is_empty() {
            self.index_prefixes_for_text(&record.author, key);
        }
        if let Some(bank_name) = self
            .banks
            .get(&(key.plugin_id.clone(), key.bank_id.clone()))
            .map(|bank| bank.display_name.clone())
        {
            self.index_prefixes_for_text(&bank_name, key);
        }
    }

    fn index_prefixes_for_text(&mut self, text: &str, key: &PresetKey) {
        for word in tokenize_words(text) {
            let mut prefix = String::new();
            for ch in word.chars().take(MAX_PREFIX_LEN) {
                prefix.push(ch);
                self.by_prefix
                    .entry(prefix.clone())
                    .or_default()
                    .insert(key.clone());
            }
        }
    }

    fn remove_preset_from_secondary(&mut self, key: &PresetKey) {
        if let Some(set) = self.by_plugin.get_mut(&key.plugin_id) {
            set.remove(key);
            if set.is_empty() {
                self.by_plugin.remove(&key.plugin_id);
            }
        }
        for set in self.by_tier.values_mut() {
            set.remove(key);
        }
        self.by_tier.retain(|_, set| !set.is_empty());
        let bank_key = (key.plugin_id.clone(), key.bank_id.clone());
        if let Some(set) = self.by_bank.get_mut(&bank_key) {
            set.remove(key);
            if set.is_empty() {
                self.by_bank.remove(&bank_key);
            }
        }
        for set in self.by_tag.values_mut() {
            set.remove(key);
        }
        self.by_tag.retain(|_, set| !set.is_empty());
        for set in self.by_prefix.values_mut() {
            set.remove(key);
        }
        self.by_prefix.retain(|_, set| !set.is_empty());
        let logical_id = key.logical_id();
        if let Some(set) = self.by_logical.get_mut(&logical_id) {
            set.remove(key);
            if set.is_empty() {
                self.by_logical.remove(&logical_id);
            }
        }
    }

    fn ensure_logical_exists(&self, logical_id: &LogicalPresetId) -> Result<(), PresetBankError> {
        if self.by_logical.contains_key(logical_id) {
            Ok(())
        } else {
            Err(PresetBankError::UnknownPreset(logical_id.preset_id.clone()))
        }
    }

    fn resolve_active_key(&self, logical_id: &LogicalPresetId) -> Option<&PresetKey> {
        let keys = self.by_logical.get(logical_id)?;
        keys.iter().min_by(|a, b| self.compare_key_precedence(a, b))
    }

    fn order_keys_by_precedence<'a>(&self, keys: &'a BTreeSet<PresetKey>) -> Vec<&'a PresetKey> {
        let mut out: Vec<&'a PresetKey> = keys.iter().collect();
        out.sort_by(|a, b| self.compare_key_precedence(a, b));
        out
    }

    fn compare_key_precedence(&self, a: &PresetKey, b: &PresetKey) -> Ordering {
        let pa = self.bank_precedence(&a.plugin_id, &a.bank_id);
        let pb = self.bank_precedence(&b.plugin_id, &b.bank_id);
        pb.cmp(&pa)
            .then_with(|| a.bank_id.cmp(&b.bank_id))
            .then_with(|| a.preset_id.cmp(&b.preset_id))
    }

    fn bank_precedence(&self, plugin_id: &str, bank_id: &str) -> u16 {
        self.banks
            .get(&(plugin_id.to_string(), bank_id.to_string()))
            .map_or(0, BankDescriptor::effective_precedence)
    }

    fn compute_cache_signature(&self, query: &PresetQuery) -> QueryCacheSignature {
        let mut h = FNV_OFFSET_BASIS;
        h = hash_u64(h, self.index_epoch);
        if let Some(plugin_id) = &query.plugin_id {
            h = hash_str(h, plugin_id);
        }
        for tier in &query.tiers {
            h = hash_str(h, tier.as_key());
        }
        for bank_id in &query.bank_ids {
            h = hash_str(h, bank_id);
        }
        h = hash_u64(h, u64::from(query.favorites_only));
        h = hash_u64(
            h,
            u64::from(query.min_rating.map_or(0, RatingScore::half_stars)),
        );
        if let Some(text) = &query.text_query {
            h = hash_str(h, &normalize_token(text));
        }
        h = hash_u64(h, u64::from(query.include_shadowed));
        h = hash_u64(h, u64::from(query.include_facets));
        h = hash_u64(h, query.page.page_size as u64);
        h = hash_u64(h, query.page.offset as u64);
        if let Some(cursor) = &query.page.cursor {
            h = hash_str(h, cursor);
        }
        QueryCacheSignature {
            hash: h,
            index_epoch: self.index_epoch,
        }
    }

    fn bump_epoch(&mut self) {
        self.index_epoch = self.index_epoch.saturating_add(1);
    }
}

fn compare_optional_rank(a: Option<u32>, b: Option<u32>, direction: SortDirection) -> Ordering {
    match (a, b) {
        (Some(x), Some(y)) => match direction {
            SortDirection::Asc => x.cmp(&y),
            SortDirection::Desc => y.cmp(&x),
        },
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}

fn intersect_opt(
    existing: Option<BTreeSet<PresetKey>>,
    next: BTreeSet<PresetKey>,
) -> BTreeSet<PresetKey> {
    match existing {
        None => next,
        Some(prev) => prev.intersection(&next).cloned().collect(),
    }
}

fn collect_top_level_and_tags(
    expr: &TagFilterExpr,
    aliases: &TagAliasRegistry,
) -> Vec<(String, String)> {
    let mut out = Vec::new();
    match expr {
        TagFilterExpr::MatchTag { dimension, value } => {
            let dim_key = dimension.as_key();
            out.push((dim_key.clone(), aliases.resolve(&dim_key, value)));
        }
        TagFilterExpr::And(items) => {
            for item in items {
                out.extend(collect_top_level_and_tags(item, aliases));
            }
        }
        TagFilterExpr::MatchAll
        | TagFilterExpr::MatchAnyValue { .. }
        | TagFilterExpr::MatchDimensionPresent { .. }
        | TagFilterExpr::Or(_)
        | TagFilterExpr::Not(_) => {}
    }
    out
}

fn make_step(kind: PlannerStepKind, detail: String, before: usize, after: usize) -> PlannerStep {
    let selectivity_bps = if before == 0 {
        0
    } else {
        ((after as u64).saturating_mul(10000) / before as u64) as u32
    };
    PlannerStep {
        kind,
        detail,
        estimated_before: before,
        estimated_after: after,
        selectivity_bps,
    }
}

fn build_facets(views: &[ResolvedPresetView]) -> FacetReport {
    let mut by_tier = BTreeMap::new();
    let mut by_bank = BTreeMap::new();
    let mut by_dimension: BTreeMap<String, BTreeMap<String, usize>> = BTreeMap::new();
    let mut favorite_count = 0usize;
    let mut rated_count = 0usize;
    for view in views {
        *by_tier
            .entry(view.origin_tier.as_key().to_string())
            .or_insert(0) += 1;
        *by_bank.entry(view.active_key.bank_id.clone()).or_insert(0) += 1;
        if view.favorite.is_favorite {
            favorite_count += 1;
        }
        if view.favorite.rating.is_rated() {
            rated_count += 1;
        }
        for (dim, values) in &view.tags {
            let dim_map = by_dimension.entry(dim.clone()).or_default();
            for val in values {
                *dim_map.entry(val.clone()).or_insert(0) += 1;
            }
        }
    }
    FacetReport {
        by_tier,
        by_bank,
        by_dimension,
        favorite_count,
        rated_count,
    }
}

fn score_record_text(
    record: &PresetRecord,
    query: &str,
    config: &FuzzyConfig,
    banks: &BTreeMap<(String, String), BankDescriptor>,
) -> Option<TextMatchResult> {
    let mut best: Option<TextMatchResult> = None;
    let mut consider = |field: &str, candidate: &str, field_bonus: u32| {
        if let Some((mut score, kind)) = match_single_text(candidate, query, config) {
            score = score.saturating_add(field_bonus).min(10000);
            if score >= config.min_score_bps {
                let replace = best.as_ref().is_none_or(|prev| score > prev.score_bps);
                if replace {
                    best = Some(TextMatchResult {
                        score_bps: score,
                        kind,
                        matched_field: field.to_string(),
                    });
                }
            }
        }
    };

    consider("display_name", &record.display_name, 0);
    if !record.author.is_empty() {
        consider("author", &record.author, 0);
    }
    if let Some(bank) = banks.get(&(record.key.plugin_id.clone(), record.key.bank_id.clone())) {
        consider("bank", &bank.display_name, 0);
    }
    for values in record.tags.values() {
        for val in values {
            consider("tag", val, 0);
        }
    }
    best
}

fn match_single_text(
    candidate: &str,
    query: &str,
    config: &FuzzyConfig,
) -> Option<(u32, TextMatchKind)> {
    let cand_norm = normalize_token(candidate);
    if cand_norm.is_empty() || query.is_empty() {
        return None;
    }
    if cand_norm == query {
        return Some((10000, TextMatchKind::Exact));
    }
    if config.enable_prefix && cand_norm.starts_with(query) {
        return Some((9200, TextMatchKind::Prefix));
    }
    if config.enable_prefix {
        for word in tokenize_words(candidate) {
            if word.starts_with(query) {
                return Some((8600, TextMatchKind::WordBoundaryPrefix));
            }
        }
    }
    if config.enable_substring && cand_norm.contains(query) {
        return Some((7600, TextMatchKind::Substring));
    }
    if config.enable_subsequence && is_subsequence(&cand_norm, query) {
        let len_ratio =
            (query.chars().count() as u64 * 1000) / (cand_norm.chars().count().max(1) as u64);
        let score = 5200u32.saturating_add((len_ratio as u32).min(1500));
        return Some((score, TextMatchKind::Subsequence));
    }
    if config.max_edit_distance > 0 {
        for word in tokenize_words(candidate) {
            let dist = levenshtein_distance(&word, query);
            if dist <= config.max_edit_distance {
                let max_len = word.chars().count().max(query.chars().count()).max(1);
                let penalty = ((dist as u64 * 4500) / max_len as u64) as u32;
                let score = 7000u32.saturating_sub(penalty);
                return Some((score, TextMatchKind::EditDistance));
            }
        }
        let dist = levenshtein_distance(&cand_norm, query);
        if dist <= config.max_edit_distance {
            let max_len = cand_norm.chars().count().max(query.chars().count()).max(1);
            let penalty = ((dist as u64 * 4500) / max_len as u64) as u32;
            let score = 6800u32.saturating_sub(penalty);
            return Some((score, TextMatchKind::EditDistance));
        }
    }
    None
}

fn is_subsequence(haystack: &str, needle: &str) -> bool {
    let mut h_iter = haystack.chars();
    for nc in needle.chars() {
        let mut found = false;
        for hc in h_iter.by_ref() {
            if hc == nc {
                found = true;
                break;
            }
        }
        if !found {
            return false;
        }
    }
    true
}

fn levenshtein_distance(a: &str, b: &str) -> usize {
    let a_chars: Vec<char> = a.chars().collect();
    let b_chars: Vec<char> = b.chars().collect();
    let b_len = b_chars.len();
    if a_chars.is_empty() {
        return b_len;
    }
    if b_len == 0 {
        return a_chars.len();
    }
    let mut prev: Vec<usize> = (0..=b_len).collect();
    let mut curr = vec![0usize; b_len + 1];
    for (i, &ac) in a_chars.iter().enumerate() {
        curr[0] = i + 1;
        for (j, &bc) in b_chars.iter().enumerate() {
            let cost = usize::from(ac != bc);
            let del = prev[j + 1] + 1;
            let ins = curr[j] + 1;
            let sub = prev[j] + cost;
            curr[j + 1] = del.min(ins).min(sub);
        }
        prev.copy_from_slice(&curr);
    }
    prev[b_len]
}

pub fn normalize_token(input: &str) -> String {
    let mut out = String::new();
    let mut prev_space = false;
    for ch in input.trim().chars() {
        if ch.is_whitespace() || ch == '-' || ch == '_' {
            if !prev_space && !out.is_empty() {
                out.push('_');
                prev_space = true;
            }
        } else {
            for lower in ch.to_lowercase() {
                out.push(lower);
            }
            prev_space = false;
        }
    }
    while out.ends_with('_') {
        out.pop();
    }
    out
}

fn tokenize_words(input: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut current = String::new();
    for ch in input.chars() {
        if ch.is_alphanumeric() {
            for lower in ch.to_lowercase() {
                current.push(lower);
            }
        } else if !current.is_empty() {
            words.push(core::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        words.push(current);
    }
    words
}

fn truncate_prefix(token: &str) -> String {
    token.chars().take(MAX_PREFIX_LEN).collect()
}

fn compute_record_hash(
    key: &PresetKey,
    display_name: &str,
    author: &str,
    description: &str,
    tags: &BTreeMap<String, BTreeSet<String>>,
) -> u64 {
    let mut h = FNV_OFFSET_BASIS;
    h = hash_str(h, &key.plugin_id);
    h = hash_str(h, &key.bank_id);
    h = hash_str(h, &key.preset_id);
    h = hash_str(h, display_name);
    h = hash_str(h, author);
    h = hash_str(h, description);
    for (dim, vals) in tags {
        h = hash_str(h, dim);
        for v in vals {
            h = hash_str(h, v);
        }
    }
    h
}

fn hash_u64(mut hash: u64, value: u64) -> u64 {
    for byte in value.to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn hash_str(mut hash: u64, s: &str) -> u64 {
    for byte in s.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash = hash_u64(hash, 0xff);
    hash
}

#[cfg(test)]
mod tests;
