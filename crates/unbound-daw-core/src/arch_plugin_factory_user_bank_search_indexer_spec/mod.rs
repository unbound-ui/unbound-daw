use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PresetOrigin {
    Factory,
    User,
    Expansion,
    Imported,
    CloudSynced,
}

impl PresetOrigin {
    pub fn as_str_zh(self) -> &'static str {
        match self {
            Self::Factory => "出厂预设",
            Self::User => "用户预设",
            Self::Expansion => "扩展包预设",
            Self::Imported => "导入预设",
            Self::CloudSynced => "云同步预设",
        }
    }

    pub fn canonical_key(self) -> &'static str {
        match self {
            Self::Factory => "factory",
            Self::User => "user",
            Self::Expansion => "expansion",
            Self::Imported => "imported",
            Self::CloudSynced => "cloud_synced",
        }
    }

    pub fn is_read_only_default(self) -> bool {
        matches!(self, Self::Factory | Self::Expansion)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PluginCategory {
    Synth,
    Sampler,
    DrumMachine,
    Equalizer,
    Compressor,
    Reverb,
    Delay,
    Modulation,
    Distortion,
    Utility,
    Other,
}

impl PluginCategory {
    pub fn as_str_zh(self) -> &'static str {
        match self {
            Self::Synth => "合成器",
            Self::Sampler => "采样器",
            Self::DrumMachine => "鼓机",
            Self::Equalizer => "均衡器",
            Self::Compressor => "压缩器",
            Self::Reverb => "混响",
            Self::Delay => "延迟",
            Self::Modulation => "调制",
            Self::Distortion => "失真",
            Self::Utility => "工具",
            Self::Other => "其他",
        }
    }

    pub fn canonical_key(self) -> &'static str {
        match self {
            Self::Synth => "synth",
            Self::Sampler => "sampler",
            Self::DrumMachine => "drum_machine",
            Self::Equalizer => "equalizer",
            Self::Compressor => "compressor",
            Self::Reverb => "reverb",
            Self::Delay => "delay",
            Self::Modulation => "modulation",
            Self::Distortion => "distortion",
            Self::Utility => "utility",
            Self::Other => "other",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FieldKind {
    Name,
    Author,
    Bank,
    Category,
    Tag,
    Description,
    Character,
}

impl FieldKind {
    pub fn as_str_zh(self) -> &'static str {
        match self {
            Self::Name => "名称",
            Self::Author => "作者",
            Self::Bank => "音色库",
            Self::Category => "分类",
            Self::Tag => "标签",
            Self::Description => "描述",
            Self::Character => "音色特征",
        }
    }

    pub fn canonical_key(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Author => "author",
            Self::Bank => "bank",
            Self::Category => "category",
            Self::Tag => "tag",
            Self::Description => "description",
            Self::Character => "character",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SortOrder {
    Relevance,
    NameAsc,
    NameDesc,
    RatingDesc,
    LastUsedDesc,
    FavoriteFirst,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FavoriteFilter {
    All,
    OnlyFavorites,
    ExcludeFavorites,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MatchMode {
    AllTerms,
    AnyTerm,
    ExactPhrase,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IndexerError {
    EmptyPresetId,
    EmptyPluginId,
    EmptyPresetName,
    EmptyBankName,
    EmptyCollectionName,
    InvalidRating(u8),
    InvalidConfig(String),
    PresetNotFound(String),
    FactoryPresetProtected(String),
    CollectionNotFound(String),
    CollectionAlreadyExists(String),
    LimitExceeded(String),
    AuditMismatch(String),
}

impl fmt::Display for IndexerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyPresetId => write!(f, "预设标识不能为空"),
            Self::EmptyPluginId => write!(f, "插件标识不能为空"),
            Self::EmptyPresetName => write!(f, "预设名称不能为空"),
            Self::EmptyBankName => write!(f, "预设库名称不能为空"),
            Self::EmptyCollectionName => write!(f, "收藏夹名称不能为空"),
            Self::InvalidRating(r) => write!(f, "评分超出有效范围 0..=5：{}", r),
            Self::InvalidConfig(msg) => write!(f, "索引配置非法：{}", msg),
            Self::PresetNotFound(id) => write!(f, "未找到预设标识：{}", id),
            Self::FactoryPresetProtected(id) => {
                write!(f, "出厂预设受写保护，禁止覆盖或删除：{}", id)
            }
            Self::CollectionNotFound(name) => write!(f, "未找到收藏夹：{}", name),
            Self::CollectionAlreadyExists(name) => write!(f, "收藏夹已存在：{}", name),
            Self::LimitExceeded(msg) => write!(f, "超出上限限制：{}", msg),
            Self::AuditMismatch(msg) => write!(f, "索引一致性校验失败：{}", msg),
        }
    }
}

impl Error for IndexerError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PresetRecord {
    pub preset_id: String,
    pub plugin_id: String,
    pub name: String,
    pub bank_name: String,
    pub origin: PresetOrigin,
    pub category: PluginCategory,
    pub author: String,
    pub tags: BTreeSet<String>,
    pub characters: BTreeSet<String>,
    pub description: String,
    pub rating: u8,
    pub favorite: bool,
    pub use_count: u64,
    pub last_used_epoch_ms: u64,
    pub version: u32,
    pub missing_plugin: bool,
}

impl PresetRecord {
    pub fn validate(&self) -> Result<(), IndexerError> {
        if self.preset_id.trim().is_empty() {
            return Err(IndexerError::EmptyPresetId);
        }
        if self.plugin_id.trim().is_empty() {
            return Err(IndexerError::EmptyPluginId);
        }
        if self.name.trim().is_empty() {
            return Err(IndexerError::EmptyPresetName);
        }
        if self.bank_name.trim().is_empty() {
            return Err(IndexerError::EmptyBankName);
        }
        if self.rating > 5 {
            return Err(IndexerError::InvalidRating(self.rating));
        }
        Ok(())
    }

    pub fn normalized_tags(&self) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        for tag in &self.tags {
            let trimmed = tag.trim().to_ascii_lowercase();
            if !trimmed.is_empty() {
                out.insert(trimmed);
            }
        }
        out
    }

    pub fn normalized_characters(&self) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        for ch in &self.characters {
            let trimmed = ch.trim().to_ascii_lowercase();
            if !trimmed.is_empty() {
                out.insert(trimmed);
            }
        }
        out
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IndexConfig {
    pub field_weights: BTreeMap<FieldKind, u32>,
    pub origin_boosts: BTreeMap<PresetOrigin, u32>,
    pub min_token_len: usize,
    pub max_token_len: usize,
    pub enable_prefix_index: bool,
    pub prefix_min_len: usize,
    pub max_prefix_len: usize,
    pub enable_cjk_bigrams: bool,
    pub favorite_bonus_score: u64,
    pub rating_bonus_per_star: u64,
    pub usage_score_cap: u64,
    pub exact_phrase_bonus: u64,
    pub max_results_limit: usize,
    pub stop_words: BTreeSet<String>,
}

impl Default for IndexConfig {
    fn default() -> Self {
        let mut field_weights = BTreeMap::new();
        field_weights.insert(FieldKind::Name, 120);
        field_weights.insert(FieldKind::Tag, 80);
        field_weights.insert(FieldKind::Character, 60);
        field_weights.insert(FieldKind::Category, 50);
        field_weights.insert(FieldKind::Bank, 45);
        field_weights.insert(FieldKind::Author, 35);
        field_weights.insert(FieldKind::Description, 20);

        let mut origin_boosts = BTreeMap::new();
        origin_boosts.insert(PresetOrigin::User, 18);
        origin_boosts.insert(PresetOrigin::Factory, 10);
        origin_boosts.insert(PresetOrigin::Expansion, 8);
        origin_boosts.insert(PresetOrigin::CloudSynced, 12);
        origin_boosts.insert(PresetOrigin::Imported, 6);

        let mut stop_words = BTreeSet::new();
        for w in [
            "the", "and", "for", "with", "of", "in", "on", "to", "a", "an",
        ] {
            stop_words.insert(w.to_string());
        }

        Self {
            field_weights,
            origin_boosts,
            min_token_len: 1,
            max_token_len: 64,
            enable_prefix_index: true,
            prefix_min_len: 2,
            max_prefix_len: 16,
            enable_cjk_bigrams: true,
            favorite_bonus_score: 45,
            rating_bonus_per_star: 12,
            usage_score_cap: 50,
            exact_phrase_bonus: 90,
            max_results_limit: 500,
            stop_words,
        }
    }
}

impl IndexConfig {
    pub fn validate(&self) -> Result<(), IndexerError> {
        if self.min_token_len == 0 {
            return Err(IndexerError::InvalidConfig(
                "最小词元长度必须大于零".to_string(),
            ));
        }
        if self.max_token_len < self.min_token_len {
            return Err(IndexerError::InvalidConfig(
                "最大词元长度不能小于最小词元长度".to_string(),
            ));
        }
        if self.enable_prefix_index
            && (self.prefix_min_len == 0 || self.max_prefix_len < self.prefix_min_len)
        {
            return Err(IndexerError::InvalidConfig(
                "前缀索引长度区间非法".to_string(),
            ));
        }
        if self.max_results_limit == 0 {
            return Err(IndexerError::InvalidConfig(
                "单次查询最大返回条数必须大于零".to_string(),
            ));
        }
        Ok(())
    }

    pub fn field_weight(&self, field: FieldKind) -> u32 {
        self.field_weights.get(&field).copied().unwrap_or(10)
    }

    pub fn origin_boost(&self, origin: PresetOrigin) -> u32 {
        self.origin_boosts.get(&origin).copied().unwrap_or(0)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PostingEntry {
    pub field: FieldKind,
    pub term_freq: u32,
    pub positions: Vec<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchQuery {
    pub query_text: String,
    pub match_mode: MatchMode,
    pub origin_filter: BTreeSet<PresetOrigin>,
    pub plugin_filter: BTreeSet<String>,
    pub bank_filter: BTreeSet<String>,
    pub category_filter: BTreeSet<PluginCategory>,
    pub required_tags: BTreeSet<String>,
    pub excluded_tags: BTreeSet<String>,
    pub required_characters: BTreeSet<String>,
    pub favorite_filter: FavoriteFilter,
    pub collection_filter: Option<String>,
    pub min_rating: u8,
    pub include_missing_plugin: bool,
    pub use_prefix_match: bool,
    pub sort_order: SortOrder,
    pub offset: usize,
    pub limit: usize,
}

impl Default for SearchQuery {
    fn default() -> Self {
        Self {
            query_text: String::new(),
            match_mode: MatchMode::AllTerms,
            origin_filter: BTreeSet::new(),
            plugin_filter: BTreeSet::new(),
            bank_filter: BTreeSet::new(),
            category_filter: BTreeSet::new(),
            required_tags: BTreeSet::new(),
            excluded_tags: BTreeSet::new(),
            required_characters: BTreeSet::new(),
            favorite_filter: FavoriteFilter::All,
            collection_filter: None,
            min_rating: 0,
            include_missing_plugin: true,
            use_prefix_match: true,
            sort_order: SortOrder::Relevance,
            offset: 0,
            limit: 50,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchHit {
    pub preset_id: String,
    pub name: String,
    pub plugin_id: String,
    pub bank_name: String,
    pub origin: PresetOrigin,
    pub category: PluginCategory,
    pub score: u64,
    pub rating: u8,
    pub favorite: bool,
    pub use_count: u64,
    pub last_used_epoch_ms: u64,
    pub matched_terms: BTreeSet<String>,
    pub matched_fields: BTreeSet<FieldKind>,
    pub exact_phrase_matched: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FacetCounts {
    pub total_matching: usize,
    pub favorites_count: usize,
    pub by_origin: BTreeMap<PresetOrigin, usize>,
    pub by_category: BTreeMap<PluginCategory, usize>,
    pub by_plugin: BTreeMap<String, usize>,
    pub by_bank: BTreeMap<String, usize>,
    pub by_tag: BTreeMap<String, usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchResponse {
    pub hits: Vec<SearchHit>,
    pub total_hits: usize,
    pub offset: usize,
    pub limit: usize,
    pub facets: FacetCounts,
    pub query_tokens: Vec<String>,
    pub revision: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct IndexStats {
    pub preset_count: usize,
    pub factory_count: usize,
    pub user_count: usize,
    pub expansion_count: usize,
    pub imported_count: usize,
    pub cloud_synced_count: usize,
    pub favorite_count: usize,
    pub missing_plugin_count: usize,
    pub collection_count: usize,
    pub term_count: usize,
    pub prefix_count: usize,
    pub total_postings: usize,
    pub revision: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuditIssue {
    pub code: String,
    pub message_zh: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuditReport {
    pub ok: bool,
    pub stats: IndexStats,
    pub issues: Vec<AuditIssue>,
    pub checksum_fnv1a64: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IndexSnapshot {
    pub revision: u64,
    pub preset_ids: BTreeSet<String>,
    pub favorite_ids: BTreeSet<String>,
    pub collection_names: BTreeSet<String>,
    pub term_count: usize,
    pub checksum_fnv1a64: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SnapshotDiff {
    pub revision_from: u64,
    pub revision_to: u64,
    pub added_presets: BTreeSet<String>,
    pub removed_presets: BTreeSet<String>,
    pub added_favorites: BTreeSet<String>,
    pub removed_favorites: BTreeSet<String>,
    pub added_collections: BTreeSet<String>,
    pub removed_collections: BTreeSet<String>,
    pub term_count_delta: i64,
    pub checksum_changed: bool,
}

fn is_cjk_char(ch: char) -> bool {
    let code = ch as u32;
    (0x4E00..=0x9FFF).contains(&code)
        || (0x3400..=0x4DBF).contains(&code)
        || (0x3040..=0x30FF).contains(&code)
        || (0xAC00..=0xD7AF).contains(&code)
}

fn is_token_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_' || is_cjk_char(ch)
}

fn fold_lower(text: &str) -> String {
    text.chars().map(|c| c.to_ascii_lowercase()).collect()
}

pub fn tokenize_with_positions(text: &str, config: &IndexConfig) -> Vec<(String, u32)> {
    let lowered = fold_lower(text);
    let mut out = Vec::new();
    let mut pos: u32 = 0;
    let mut current = String::new();
    let mut cjk_run: Vec<char> = Vec::new();

    let flush_ascii = |buf: &mut String, p: &mut u32, target: &mut Vec<(String, u32)>| {
        if !buf.is_empty() {
            let token = buf.clone();
            buf.clear();
            let len = token.chars().count();
            if len >= config.min_token_len
                && len <= config.max_token_len
                && !config.stop_words.contains(&token)
            {
                target.push((token, *p));
                *p = p.saturating_add(1);
            }
        }
    };

    let flush_cjk = |run: &mut Vec<char>, p: &mut u32, target: &mut Vec<(String, u32)>| {
        if run.is_empty() {
            return;
        }
        for &c in run.iter() {
            let s = c.to_string();
            if !config.stop_words.contains(&s) {
                target.push((s, *p));
                *p = p.saturating_add(1);
            }
        }
        if config.enable_cjk_bigrams && run.len() >= 2 {
            for idx in 0..(run.len() - 1) {
                let mut bg = String::new();
                bg.push(run[idx]);
                bg.push(run[idx + 1]);
                target.push((bg, *p));
                *p = p.saturating_add(1);
            }
        }
        run.clear();
    };

    for ch in lowered.chars() {
        if is_cjk_char(ch) {
            flush_ascii(&mut current, &mut pos, &mut out);
            cjk_run.push(ch);
        } else if is_token_char(ch) {
            flush_cjk(&mut cjk_run, &mut pos, &mut out);
            current.push(ch);
        } else {
            flush_ascii(&mut current, &mut pos, &mut out);
            flush_cjk(&mut cjk_run, &mut pos, &mut out);
        }
    }
    flush_ascii(&mut current, &mut pos, &mut out);
    flush_cjk(&mut cjk_run, &mut pos, &mut out);
    out
}

pub fn tokenize_query_terms(text: &str, config: &IndexConfig) -> Vec<String> {
    let lowered = fold_lower(text);
    let mut terms = Vec::new();
    let mut current = String::new();
    let mut cjk_run: Vec<char> = Vec::new();

    let flush_ascii = |buf: &mut String, target: &mut Vec<String>| {
        if !buf.is_empty() {
            let token = buf.clone();
            buf.clear();
            let len = token.chars().count();
            if len >= config.min_token_len
                && len <= config.max_token_len
                && !config.stop_words.contains(&token)
            {
                target.push(token);
            }
        }
    };

    let flush_cjk = |run: &mut Vec<char>, target: &mut Vec<String>| {
        if run.is_empty() {
            return;
        }
        if config.enable_cjk_bigrams && run.len() >= 2 {
            for idx in 0..(run.len() - 1) {
                let mut bg = String::new();
                bg.push(run[idx]);
                bg.push(run[idx + 1]);
                target.push(bg);
            }
        } else {
            for &c in run.iter() {
                target.push(c.to_string());
            }
        }
        run.clear();
    };

    for ch in lowered.chars() {
        if is_cjk_char(ch) {
            flush_ascii(&mut current, &mut terms);
            cjk_run.push(ch);
        } else if is_token_char(ch) {
            flush_cjk(&mut cjk_run, &mut terms);
            current.push(ch);
        } else {
            flush_ascii(&mut current, &mut terms);
            flush_cjk(&mut cjk_run, &mut terms);
        }
    }
    flush_ascii(&mut current, &mut terms);
    flush_cjk(&mut cjk_run, &mut terms);
    terms
}

fn build_prefixes(term: &str, config: &IndexConfig) -> Vec<String> {
    if !config.enable_prefix_index {
        return Vec::new();
    }
    let chars: Vec<char> = term.chars().collect();
    if chars.len() < config.prefix_min_len {
        return Vec::new();
    }
    let upper = chars.len().min(config.max_prefix_len);
    let mut prefixes = Vec::new();
    for end in config.prefix_min_len..=upper {
        let p: String = chars[..end].iter().collect();
        prefixes.push(p);
    }
    prefixes
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    let prime: u64 = 0x100000001b3;
    for &b in bytes {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(prime);
    }
}

fn compute_idf_scale(total_docs: usize, doc_freq: usize) -> u64 {
    if total_docs == 0 || doc_freq == 0 {
        return 100;
    }
    let n = total_docs as u64;
    let df = doc_freq as u64;
    let ratio_scaled = ((n.saturating_add(1)) * 100) / (df.saturating_add(1));
    ratio_scaled.clamp(100, 600)
}

fn check_exact_phrase_in_field(
    query_terms: &[String],
    inverted: &BTreeMap<String, BTreeMap<String, Vec<PostingEntry>>>,
    preset_id: &str,
    field: FieldKind,
) -> bool {
    if query_terms.len() <= 1 {
        return !query_terms.is_empty();
    }
    let mut first_positions: Vec<u32> = Vec::new();
    if let Some(doc_map) = inverted.get(&query_terms[0]) {
        if let Some(postings) = doc_map.get(preset_id) {
            for p in postings {
                if p.field == field {
                    first_positions.extend_from_slice(&p.positions);
                }
            }
        }
    }
    if first_positions.is_empty() {
        return false;
    }
    for start in first_positions {
        let mut all_ok = true;
        for (offset, qt) in query_terms.iter().enumerate().skip(1) {
            let expected = start.saturating_add(offset as u32);
            let mut found = false;
            if let Some(doc_map) = inverted.get(qt) {
                if let Some(postings) = doc_map.get(preset_id) {
                    for p in postings {
                        if p.field == field && p.positions.contains(&expected) {
                            found = true;
                            break;
                        }
                    }
                }
            }
            if !found {
                all_ok = false;
                break;
            }
        }
        if all_ok {
            return true;
        }
    }
    false
}

pub struct BankSearchIndexer {
    config: IndexConfig,
    presets: BTreeMap<String, PresetRecord>,
    inverted: BTreeMap<String, BTreeMap<String, Vec<PostingEntry>>>,
    prefix_index: BTreeMap<String, BTreeSet<String>>,
    preset_terms: BTreeMap<String, BTreeSet<String>>,
    by_origin: BTreeMap<PresetOrigin, BTreeSet<String>>,
    by_plugin: BTreeMap<String, BTreeSet<String>>,
    by_bank: BTreeMap<String, BTreeSet<String>>,
    by_category: BTreeMap<PluginCategory, BTreeSet<String>>,
    by_tag: BTreeMap<String, BTreeSet<String>>,
    favorites: BTreeSet<String>,
    collections: BTreeMap<String, BTreeSet<String>>,
    revision: u64,
}

impl BankSearchIndexer {
    pub fn new(config: IndexConfig) -> Result<Self, IndexerError> {
        config.validate()?;
        Ok(Self {
            config,
            presets: BTreeMap::new(),
            inverted: BTreeMap::new(),
            prefix_index: BTreeMap::new(),
            preset_terms: BTreeMap::new(),
            by_origin: BTreeMap::new(),
            by_plugin: BTreeMap::new(),
            by_bank: BTreeMap::new(),
            by_category: BTreeMap::new(),
            by_tag: BTreeMap::new(),
            favorites: BTreeSet::new(),
            collections: BTreeMap::new(),
            revision: 0,
        })
    }

    pub fn with_default_config() -> Self {
        Self {
            config: IndexConfig::default(),
            presets: BTreeMap::new(),
            inverted: BTreeMap::new(),
            prefix_index: BTreeMap::new(),
            preset_terms: BTreeMap::new(),
            by_origin: BTreeMap::new(),
            by_plugin: BTreeMap::new(),
            by_bank: BTreeMap::new(),
            by_category: BTreeMap::new(),
            by_tag: BTreeMap::new(),
            favorites: BTreeSet::new(),
            collections: BTreeMap::new(),
            revision: 0,
        }
    }

    pub fn config(&self) -> &IndexConfig {
        &self.config
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn get_preset(&self, preset_id: &str) -> Option<&PresetRecord> {
        self.presets.get(preset_id)
    }

    pub fn list_collections(&self) -> BTreeSet<String> {
        self.collections.keys().cloned().collect()
    }

    pub fn collection_members(&self, name: &str) -> Option<&BTreeSet<String>> {
        self.collections.get(name)
    }

    pub fn insert_or_replace(
        &mut self,
        record: PresetRecord,
        allow_overwrite_factory: bool,
    ) -> Result<bool, IndexerError> {
        record.validate()?;
        let id = record.preset_id.clone();
        let replaced = if let Some(existing) = self.presets.get(&id) {
            if existing.origin.is_read_only_default() && !allow_overwrite_factory {
                return Err(IndexerError::FactoryPresetProtected(id));
            }
            self.deindex_preset_internal(&id);
            true
        } else {
            false
        };
        self.index_preset_internal(&record);
        self.presets.insert(id, record);
        self.revision = self.revision.saturating_add(1);
        Ok(replaced)
    }

    pub fn merge_bank_batch(
        &mut self,
        records: Vec<PresetRecord>,
        allow_overwrite_factory: bool,
    ) -> Result<(usize, usize), IndexerError> {
        let mut inserted = 0usize;
        let mut replaced = 0usize;
        for rec in &records {
            rec.validate()?;
        }
        for rec in records {
            if self.insert_or_replace(rec, allow_overwrite_factory)? {
                replaced = replaced.saturating_add(1);
            } else {
                inserted = inserted.saturating_add(1);
            }
        }
        Ok((inserted, replaced))
    }

    pub fn remove_preset(
        &mut self,
        preset_id: &str,
        allow_remove_factory: bool,
    ) -> Result<PresetRecord, IndexerError> {
        let existing = self
            .presets
            .get(preset_id)
            .ok_or_else(|| IndexerError::PresetNotFound(preset_id.to_string()))?;
        if existing.origin.is_read_only_default() && !allow_remove_factory {
            return Err(IndexerError::FactoryPresetProtected(preset_id.to_string()));
        }
        self.deindex_preset_internal(preset_id);
        for members in self.collections.values_mut() {
            members.remove(preset_id);
        }
        let removed = self
            .presets
            .remove(preset_id)
            .ok_or_else(|| IndexerError::PresetNotFound(preset_id.to_string()))?;
        self.revision = self.revision.saturating_add(1);
        Ok(removed)
    }

    pub fn set_favorite(&mut self, preset_id: &str, favorite: bool) -> Result<(), IndexerError> {
        let rec = self
            .presets
            .get_mut(preset_id)
            .ok_or_else(|| IndexerError::PresetNotFound(preset_id.to_string()))?;
        if rec.favorite == favorite {
            return Ok(());
        }
        rec.favorite = favorite;
        if favorite {
            self.favorites.insert(preset_id.to_string());
        } else {
            self.favorites.remove(preset_id);
        }
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn toggle_favorite(&mut self, preset_id: &str) -> Result<bool, IndexerError> {
        let next = !self
            .presets
            .get(preset_id)
            .ok_or_else(|| IndexerError::PresetNotFound(preset_id.to_string()))?
            .favorite;
        self.set_favorite(preset_id, next)?;
        Ok(next)
    }

    pub fn set_rating(&mut self, preset_id: &str, rating: u8) -> Result<(), IndexerError> {
        if rating > 5 {
            return Err(IndexerError::InvalidRating(rating));
        }
        let rec = self
            .presets
            .get_mut(preset_id)
            .ok_or_else(|| IndexerError::PresetNotFound(preset_id.to_string()))?;
        rec.rating = rating;
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn record_usage(&mut self, preset_id: &str, epoch_ms: u64) -> Result<(), IndexerError> {
        let rec = self
            .presets
            .get_mut(preset_id)
            .ok_or_else(|| IndexerError::PresetNotFound(preset_id.to_string()))?;
        rec.use_count = rec.use_count.saturating_add(1);
        if epoch_ms >= rec.last_used_epoch_ms {
            rec.last_used_epoch_ms = epoch_ms;
        }
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn create_collection(&mut self, name: &str) -> Result<(), IndexerError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(IndexerError::EmptyCollectionName);
        }
        if self.collections.contains_key(trimmed) {
            return Err(IndexerError::CollectionAlreadyExists(trimmed.to_string()));
        }
        self.collections
            .insert(trimmed.to_string(), BTreeSet::new());
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn delete_collection(&mut self, name: &str) -> Result<(), IndexerError> {
        if self.collections.remove(name).is_none() {
            return Err(IndexerError::CollectionNotFound(name.to_string()));
        }
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn add_to_collection(
        &mut self,
        collection_name: &str,
        preset_id: &str,
    ) -> Result<(), IndexerError> {
        if !self.presets.contains_key(preset_id) {
            return Err(IndexerError::PresetNotFound(preset_id.to_string()));
        }
        let members = self
            .collections
            .get_mut(collection_name)
            .ok_or_else(|| IndexerError::CollectionNotFound(collection_name.to_string()))?;
        members.insert(preset_id.to_string());
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn remove_from_collection(
        &mut self,
        collection_name: &str,
        preset_id: &str,
    ) -> Result<bool, IndexerError> {
        let members = self
            .collections
            .get_mut(collection_name)
            .ok_or_else(|| IndexerError::CollectionNotFound(collection_name.to_string()))?;
        let removed = members.remove(preset_id);
        if removed {
            self.revision = self.revision.saturating_add(1);
        }
        Ok(removed)
    }

    pub fn rebuild_index(&mut self) {
        self.inverted.clear();
        self.prefix_index.clear();
        self.preset_terms.clear();
        self.by_origin.clear();
        self.by_plugin.clear();
        self.by_bank.clear();
        self.by_category.clear();
        self.by_tag.clear();
        self.favorites.clear();

        let snapshot: Vec<PresetRecord> = self.presets.values().cloned().collect();
        for rec in &snapshot {
            self.index_preset_internal(rec);
        }
        self.revision = self.revision.saturating_add(1);
    }

    fn index_preset_internal(&mut self, rec: &PresetRecord) {
        let id = rec.preset_id.clone();
        self.by_origin
            .entry(rec.origin)
            .or_default()
            .insert(id.clone());
        self.by_plugin
            .entry(rec.plugin_id.clone())
            .or_default()
            .insert(id.clone());
        self.by_bank
            .entry(rec.bank_name.clone())
            .or_default()
            .insert(id.clone());
        self.by_category
            .entry(rec.category)
            .or_default()
            .insert(id.clone());

        if rec.favorite {
            self.favorites.insert(id.clone());
        }

        let norm_tags = rec.normalized_tags();
        for tag in &norm_tags {
            self.by_tag
                .entry(tag.clone())
                .or_default()
                .insert(id.clone());
        }

        let tags_joined = norm_tags.iter().cloned().collect::<Vec<_>>().join(" ");
        let chars_joined = rec
            .normalized_characters()
            .iter()
            .cloned()
            .collect::<Vec<_>>()
            .join(" ");
        let category_text = format!(
            "{} {}",
            rec.category.canonical_key(),
            rec.category.as_str_zh()
        );

        let fields = [
            (FieldKind::Name, rec.name.as_str()),
            (FieldKind::Author, rec.author.as_str()),
            (FieldKind::Bank, rec.bank_name.as_str()),
            (FieldKind::Category, category_text.as_str()),
            (FieldKind::Tag, tags_joined.as_str()),
            (FieldKind::Character, chars_joined.as_str()),
            (FieldKind::Description, rec.description.as_str()),
        ];

        let mut terms_for_preset = BTreeSet::new();
        for (field, content) in fields {
            let tokens = tokenize_with_positions(content, &self.config);
            let mut per_term_positions: BTreeMap<String, Vec<u32>> = BTreeMap::new();
            for (term, pos) in tokens {
                per_term_positions.entry(term).or_default().push(pos);
            }
            for (term, positions) in per_term_positions {
                let is_new_term = !self.inverted.contains_key(&term);
                let doc_map = self.inverted.entry(term.clone()).or_default();
                let postings = doc_map.entry(id.clone()).or_default();
                postings.push(PostingEntry {
                    field,
                    term_freq: positions.len() as u32,
                    positions,
                });
                if is_new_term {
                    for prefix in build_prefixes(&term, &self.config) {
                        self.prefix_index
                            .entry(prefix)
                            .or_default()
                            .insert(term.clone());
                    }
                }
                terms_for_preset.insert(term);
            }
        }
        self.preset_terms.insert(id, terms_for_preset);
    }

    fn deindex_preset_internal(&mut self, preset_id: &str) {
        if let Some(rec) = self.presets.get(preset_id) {
            if let Some(set) = self.by_origin.get_mut(&rec.origin) {
                set.remove(preset_id);
                if set.is_empty() {
                    self.by_origin.remove(&rec.origin);
                }
            }
            if let Some(set) = self.by_plugin.get_mut(&rec.plugin_id) {
                set.remove(preset_id);
                if set.is_empty() {
                    self.by_plugin.remove(&rec.plugin_id);
                }
            }
            if let Some(set) = self.by_bank.get_mut(&rec.bank_name) {
                set.remove(preset_id);
                if set.is_empty() {
                    self.by_bank.remove(&rec.bank_name);
                }
            }
            if let Some(set) = self.by_category.get_mut(&rec.category) {
                set.remove(preset_id);
                if set.is_empty() {
                    self.by_category.remove(&rec.category);
                }
            }
            for tag in rec.normalized_tags() {
                if let Some(set) = self.by_tag.get_mut(&tag) {
                    set.remove(preset_id);
                    if set.is_empty() {
                        self.by_tag.remove(&tag);
                    }
                }
            }
        }
        self.favorites.remove(preset_id);

        if let Some(terms) = self.preset_terms.remove(preset_id) {
            for term in terms {
                let mut remove_term = false;
                if let Some(doc_map) = self.inverted.get_mut(&term) {
                    doc_map.remove(preset_id);
                    if doc_map.is_empty() {
                        remove_term = true;
                    }
                }
                if remove_term {
                    self.inverted.remove(&term);
                    for prefix in build_prefixes(&term, &self.config) {
                        if let Some(tset) = self.prefix_index.get_mut(&prefix) {
                            tset.remove(&term);
                            if tset.is_empty() {
                                self.prefix_index.remove(&prefix);
                            }
                        }
                    }
                }
            }
        }
    }

    fn expand_query_term(&self, term: &str, use_prefix: bool) -> BTreeSet<String> {
        let mut expanded = BTreeSet::new();
        if self.inverted.contains_key(term) {
            expanded.insert(term.to_string());
        }
        if use_prefix
            && self.config.enable_prefix_index
            && term.chars().count() >= self.config.prefix_min_len
        {
            if let Some(pref_terms) = self.prefix_index.get(term) {
                for pt in pref_terms {
                    expanded.insert(pt.clone());
                }
            }
        }
        expanded
    }

    pub fn suggest_terms(&self, prefix: &str, limit: usize) -> Vec<String> {
        let norm = fold_lower(prefix.trim());
        if norm.is_empty() || limit == 0 {
            return Vec::new();
        }
        if let Some(terms) = self.prefix_index.get(&norm) {
            return terms.iter().take(limit).cloned().collect();
        }
        let mut out = Vec::new();
        for term in self.inverted.keys() {
            if term.starts_with(&norm) {
                out.push(term.clone());
                if out.len() >= limit {
                    break;
                }
            }
        }
        out
    }

    fn matches_filters(&self, rec: &PresetRecord, query: &SearchQuery) -> bool {
        if !query.origin_filter.is_empty() && !query.origin_filter.contains(&rec.origin) {
            return false;
        }
        if !query.plugin_filter.is_empty() && !query.plugin_filter.contains(&rec.plugin_id) {
            return false;
        }
        if !query.bank_filter.is_empty() && !query.bank_filter.contains(&rec.bank_name) {
            return false;
        }
        if !query.category_filter.is_empty() && !query.category_filter.contains(&rec.category) {
            return false;
        }
        match query.favorite_filter {
            FavoriteFilter::All => {}
            FavoriteFilter::OnlyFavorites => {
                if !rec.favorite {
                    return false;
                }
            }
            FavoriteFilter::ExcludeFavorites => {
                if rec.favorite {
                    return false;
                }
            }
        }
        if let Some(col_name) = &query.collection_filter {
            match self.collections.get(col_name) {
                Some(members) => {
                    if !members.contains(&rec.preset_id) {
                        return false;
                    }
                }
                None => return false,
            }
        }
        if rec.rating < query.min_rating {
            return false;
        }
        if !query.include_missing_plugin && rec.missing_plugin {
            return false;
        }
        if !query.required_tags.is_empty() || !query.excluded_tags.is_empty() {
            let norm_tags = rec.normalized_tags();
            for req in &query.required_tags {
                let req_norm = req.trim().to_ascii_lowercase();
                if !req_norm.is_empty() && !norm_tags.contains(&req_norm) {
                    return false;
                }
            }
            for exc in &query.excluded_tags {
                let exc_norm = exc.trim().to_ascii_lowercase();
                if !exc_norm.is_empty() && norm_tags.contains(&exc_norm) {
                    return false;
                }
            }
        }
        if !query.required_characters.is_empty() {
            let norm_chars = rec.normalized_characters();
            for req in &query.required_characters {
                let req_norm = req.trim().to_ascii_lowercase();
                if !req_norm.is_empty() && !norm_chars.contains(&req_norm) {
                    return false;
                }
            }
        }
        true
    }

    pub fn search(&self, query: &SearchQuery) -> Result<SearchResponse, IndexerError> {
        if query.limit == 0 {
            return Err(IndexerError::InvalidConfig(
                "查询 limit 必须大于零".to_string(),
            ));
        }
        if query.limit > self.config.max_results_limit {
            return Err(IndexerError::LimitExceeded(format!(
                "请求返回 {} 条超过上限 {}",
                query.limit, self.config.max_results_limit
            )));
        }

        let query_tokens = tokenize_query_terms(&query.query_text, &self.config);
        let total_docs = self.presets.len();
        let mut hits: Vec<SearchHit> = Vec::new();
        let mut facets = FacetCounts::default();

        if query_tokens.is_empty() {
            for rec in self.presets.values() {
                if !self.matches_filters(rec, query) {
                    continue;
                }
                let score = self.metadata_bonus(rec);
                self.record_facet(&mut facets, rec);
                hits.push(SearchHit {
                    preset_id: rec.preset_id.clone(),
                    name: rec.name.clone(),
                    plugin_id: rec.plugin_id.clone(),
                    bank_name: rec.bank_name.clone(),
                    origin: rec.origin,
                    category: rec.category,
                    score,
                    rating: rec.rating,
                    favorite: rec.favorite,
                    use_count: rec.use_count,
                    last_used_epoch_ms: rec.last_used_epoch_ms,
                    matched_terms: BTreeSet::new(),
                    matched_fields: BTreeSet::new(),
                    exact_phrase_matched: false,
                });
            }
        } else {
            let expanded_groups: Vec<(String, BTreeSet<String>)> = query_tokens
                .iter()
                .map(|qt| {
                    let use_pref =
                        query.use_prefix_match && query.match_mode != MatchMode::ExactPhrase;
                    (qt.clone(), self.expand_query_term(qt, use_pref))
                })
                .collect();

            let mut candidate_ids: BTreeSet<String> = BTreeSet::new();
            match query.match_mode {
                MatchMode::AnyTerm => {
                    for (_, expanded) in &expanded_groups {
                        for t in expanded {
                            if let Some(doc_map) = self.inverted.get(t) {
                                for doc_id in doc_map.keys() {
                                    candidate_ids.insert(doc_id.clone());
                                }
                            }
                        }
                    }
                }
                MatchMode::AllTerms | MatchMode::ExactPhrase => {
                    let mut first = true;
                    for (_, expanded) in &expanded_groups {
                        let mut group_docs = BTreeSet::new();
                        for t in expanded {
                            if let Some(doc_map) = self.inverted.get(t) {
                                for doc_id in doc_map.keys() {
                                    group_docs.insert(doc_id.clone());
                                }
                            }
                        }
                        if first {
                            candidate_ids = group_docs;
                            first = false;
                        } else {
                            candidate_ids =
                                candidate_ids.intersection(&group_docs).cloned().collect();
                        }
                        if candidate_ids.is_empty() {
                            break;
                        }
                    }
                }
            }

            for doc_id in candidate_ids {
                let rec = match self.presets.get(&doc_id) {
                    Some(r) => r,
                    None => continue,
                };
                if !self.matches_filters(rec, query) {
                    continue;
                }

                let mut matched_terms = BTreeSet::new();
                let mut matched_fields = BTreeSet::new();
                let mut text_score: u64 = 0;

                for (orig_qt, expanded) in &expanded_groups {
                    let mut best_term_score: u64 = 0;
                    for t in expanded {
                        let doc_map = match self.inverted.get(t) {
                            Some(m) => m,
                            None => continue,
                        };
                        let postings = match doc_map.get(&doc_id) {
                            Some(p) => p,
                            None => continue,
                        };
                        let idf = compute_idf_scale(total_docs, doc_map.len());
                        let exact_match_factor: u64 = if t == orig_qt { 100 } else { 75 };
                        let mut local_score: u64 = 0;
                        for p in postings {
                            let fw = u64::from(self.config.field_weight(p.field));
                            let tf_saturated = u64::from(p.term_freq.min(5));
                            local_score = local_score.saturating_add(
                                (fw * tf_saturated * idf * exact_match_factor) / 10_000,
                            );
                            matched_fields.insert(p.field);
                        }
                        matched_terms.insert(t.clone());
                        if local_score > best_term_score {
                            best_term_score = local_score;
                        }
                    }
                    text_score = text_score.saturating_add(best_term_score);
                }

                let mut phrase_ok = false;
                if query.match_mode == MatchMode::ExactPhrase {
                    for field in [
                        FieldKind::Name,
                        FieldKind::Description,
                        FieldKind::Bank,
                        FieldKind::Tag,
                        FieldKind::Character,
                        FieldKind::Author,
                    ] {
                        if check_exact_phrase_in_field(
                            &query_tokens,
                            &self.inverted,
                            &doc_id,
                            field,
                        ) {
                            phrase_ok = true;
                            break;
                        }
                    }
                    if !phrase_ok {
                        continue;
                    }
                    text_score = text_score.saturating_add(self.config.exact_phrase_bonus);
                }

                let total_score = text_score.saturating_add(self.metadata_bonus(rec));
                self.record_facet(&mut facets, rec);
                hits.push(SearchHit {
                    preset_id: rec.preset_id.clone(),
                    name: rec.name.clone(),
                    plugin_id: rec.plugin_id.clone(),
                    bank_name: rec.bank_name.clone(),
                    origin: rec.origin,
                    category: rec.category,
                    score: total_score,
                    rating: rec.rating,
                    favorite: rec.favorite,
                    use_count: rec.use_count,
                    last_used_epoch_ms: rec.last_used_epoch_ms,
                    matched_terms,
                    matched_fields,
                    exact_phrase_matched: phrase_ok,
                });
            }
        }

        sort_hits(&mut hits, query.sort_order);
        let total_hits = hits.len();
        facets.total_matching = total_hits;

        let paged = if query.offset >= total_hits {
            Vec::new()
        } else {
            hits.into_iter()
                .skip(query.offset)
                .take(query.limit)
                .collect()
        };

        Ok(SearchResponse {
            hits: paged,
            total_hits,
            offset: query.offset,
            limit: query.limit,
            facets,
            query_tokens,
            revision: self.revision,
        })
    }

    fn metadata_bonus(&self, rec: &PresetRecord) -> u64 {
        let origin_b = u64::from(self.config.origin_boost(rec.origin));
        let fav_b = if rec.favorite {
            self.config.favorite_bonus_score
        } else {
            0
        };
        let rating_b = u64::from(rec.rating).saturating_mul(self.config.rating_bonus_per_star);
        let usage_b = rec.use_count.min(self.config.usage_score_cap);
        origin_b
            .saturating_add(fav_b)
            .saturating_add(rating_b)
            .saturating_add(usage_b)
    }

    fn record_facet(&self, facets: &mut FacetCounts, rec: &PresetRecord) {
        if rec.favorite {
            facets.favorites_count = facets.favorites_count.saturating_add(1);
        }
        *facets.by_origin.entry(rec.origin).or_insert(0) += 1;
        *facets.by_category.entry(rec.category).or_insert(0) += 1;
        *facets.by_plugin.entry(rec.plugin_id.clone()).or_insert(0) += 1;
        *facets.by_bank.entry(rec.bank_name.clone()).or_insert(0) += 1;
        for tag in rec.normalized_tags() {
            *facets.by_tag.entry(tag).or_insert(0) += 1;
        }
    }

    pub fn stats(&self) -> IndexStats {
        let mut s = IndexStats {
            preset_count: self.presets.len(),
            favorite_count: self.favorites.len(),
            collection_count: self.collections.len(),
            term_count: self.inverted.len(),
            prefix_count: self.prefix_index.len(),
            revision: self.revision,
            ..IndexStats::default()
        };
        for rec in self.presets.values() {
            match rec.origin {
                PresetOrigin::Factory => s.factory_count += 1,
                PresetOrigin::User => s.user_count += 1,
                PresetOrigin::Expansion => s.expansion_count += 1,
                PresetOrigin::Imported => s.imported_count += 1,
                PresetOrigin::CloudSynced => s.cloud_synced_count += 1,
            }
            if rec.missing_plugin {
                s.missing_plugin_count += 1;
            }
        }
        for doc_map in self.inverted.values() {
            for postings in doc_map.values() {
                s.total_postings = s.total_postings.saturating_add(postings.len());
            }
        }
        s
    }

    pub fn checksum_fnv1a64(&self) -> u64 {
        let mut hash: u64 = 0xcbf29ce484222325;
        fnv1a_update(&mut hash, &self.revision.to_le_bytes());
        for (id, rec) in &self.presets {
            fnv1a_update(&mut hash, id.as_bytes());
            fnv1a_update(&mut hash, rec.plugin_id.as_bytes());
            fnv1a_update(&mut hash, rec.name.as_bytes());
            fnv1a_update(&mut hash, rec.bank_name.as_bytes());
            fnv1a_update(&mut hash, rec.origin.canonical_key().as_bytes());
            fnv1a_update(&mut hash, rec.category.canonical_key().as_bytes());
            fnv1a_update(
                &mut hash,
                &[
                    rec.rating,
                    u8::from(rec.favorite),
                    u8::from(rec.missing_plugin),
                ],
            );
            fnv1a_update(&mut hash, &rec.use_count.to_le_bytes());
            fnv1a_update(&mut hash, &rec.last_used_epoch_ms.to_le_bytes());
            fnv1a_update(&mut hash, &rec.version.to_le_bytes());
            for tag in rec.normalized_tags() {
                fnv1a_update(&mut hash, tag.as_bytes());
            }
        }
        for (col, members) in &self.collections {
            fnv1a_update(&mut hash, col.as_bytes());
            for m in members {
                fnv1a_update(&mut hash, m.as_bytes());
            }
        }
        hash
    }

    pub fn audit(&self) -> AuditReport {
        let mut issues = Vec::new();
        let expected_favs: BTreeSet<String> = self
            .presets
            .iter()
            .filter(|(_, r)| r.favorite)
            .map(|(k, _)| k.clone())
            .collect();
        if expected_favs != self.favorites {
            issues.push(AuditIssue {
                code: "FAVORITE_SET_MISMATCH".to_string(),
                message_zh: "收藏集合与预设记录中的收藏标记不一致".to_string(),
            });
        }

        for (term, doc_map) in &self.inverted {
            if doc_map.is_empty() {
                issues.push(AuditIssue {
                    code: "EMPTY_TERM_BUCKET".to_string(),
                    message_zh: format!("倒排词项桶为空：{}", term),
                });
            }
            for doc_id in doc_map.keys() {
                if !self.presets.contains_key(doc_id) {
                    issues.push(AuditIssue {
                        code: "DANGLING_POSTING".to_string(),
                        message_zh: format!("倒排索引引用了不存在的预设：{}", doc_id),
                    });
                }
            }
        }

        for (col, members) in &self.collections {
            for m in members {
                if !self.presets.contains_key(m) {
                    issues.push(AuditIssue {
                        code: "DANGLING_COLLECTION_MEMBER".to_string(),
                        message_zh: format!("收藏夹 {} 引用了不存在的预设：{}", col, m),
                    });
                }
            }
        }

        let origin_sum: usize = self.by_origin.values().map(BTreeSet::len).sum();
        if origin_sum != self.presets.len() {
            issues.push(AuditIssue {
                code: "ORIGIN_FACET_COUNT_MISMATCH".to_string(),
                message_zh: "来源分面索引总数与预设总数不一致".to_string(),
            });
        }

        let stats = self.stats();
        let checksum_fnv1a64 = self.checksum_fnv1a64();
        AuditReport {
            ok: issues.is_empty(),
            stats,
            issues,
            checksum_fnv1a64,
        }
    }

    pub fn snapshot(&self) -> IndexSnapshot {
        IndexSnapshot {
            revision: self.revision,
            preset_ids: self.presets.keys().cloned().collect(),
            favorite_ids: self.favorites.clone(),
            collection_names: self.collections.keys().cloned().collect(),
            term_count: self.inverted.len(),
            checksum_fnv1a64: self.checksum_fnv1a64(),
        }
    }

    pub fn render_report_zh(&self) -> String {
        let audit = self.audit();
        let s = &audit.stats;
        let mut lines = Vec::new();
        lines.push("插件预设库全文倒排索引审计报告".to_string());
        lines.push(format!("修订号：{}", s.revision));
        lines.push(format!(
            "预设总数：{}（出厂 {} / 用户 {} / 扩展 {} / 导入 {} / 云同步 {}）",
            s.preset_count,
            s.factory_count,
            s.user_count,
            s.expansion_count,
            s.imported_count,
            s.cloud_synced_count
        ));
        lines.push(format!(
            "收藏总数：{}，自定义收藏夹：{}，缺失插件预设：{}",
            s.favorite_count, s.collection_count, s.missing_plugin_count
        ));
        lines.push(format!(
            "倒排词项：{}，前缀词项：{}，倒排记录数：{}",
            s.term_count, s.prefix_count, s.total_postings
        ));
        lines.push(format!("确定性校验和：{:016x}", audit.checksum_fnv1a64));
        if audit.ok {
            lines.push("一致性状态：正常".to_string());
        } else {
            lines.push(format!("一致性状态：发现 {} 项异常", audit.issues.len()));
            for issue in &audit.issues {
                lines.push(format!("- [{}] {}", issue.code, issue.message_zh));
            }
        }
        lines.join("\n")
    }
}

pub fn diff_index_snapshots(before: &IndexSnapshot, after: &IndexSnapshot) -> SnapshotDiff {
    SnapshotDiff {
        revision_from: before.revision,
        revision_to: after.revision,
        added_presets: after
            .preset_ids
            .difference(&before.preset_ids)
            .cloned()
            .collect(),
        removed_presets: before
            .preset_ids
            .difference(&after.preset_ids)
            .cloned()
            .collect(),
        added_favorites: after
            .favorite_ids
            .difference(&before.favorite_ids)
            .cloned()
            .collect(),
        removed_favorites: before
            .favorite_ids
            .difference(&after.favorite_ids)
            .cloned()
            .collect(),
        added_collections: after
            .collection_names
            .difference(&before.collection_names)
            .cloned()
            .collect(),
        removed_collections: before
            .collection_names
            .difference(&after.collection_names)
            .cloned()
            .collect(),
        term_count_delta: (after.term_count as i64) - (before.term_count as i64),
        checksum_changed: before.checksum_fnv1a64 != after.checksum_fnv1a64,
    }
}

fn sort_hits(hits: &mut [SearchHit], order: SortOrder) {
    match order {
        SortOrder::Relevance => {
            hits.sort_by(|a, b| {
                b.score
                    .cmp(&a.score)
                    .then_with(|| a.name.cmp(&b.name))
                    .then_with(|| a.preset_id.cmp(&b.preset_id))
            });
        }
        SortOrder::NameAsc => {
            hits.sort_by(|a, b| {
                a.name
                    .cmp(&b.name)
                    .then_with(|| a.preset_id.cmp(&b.preset_id))
            });
        }
        SortOrder::NameDesc => {
            hits.sort_by(|a, b| {
                b.name
                    .cmp(&a.name)
                    .then_with(|| a.preset_id.cmp(&b.preset_id))
            });
        }
        SortOrder::RatingDesc => {
            hits.sort_by(|a, b| {
                b.rating
                    .cmp(&a.rating)
                    .then_with(|| b.score.cmp(&a.score))
                    .then_with(|| a.preset_id.cmp(&b.preset_id))
            });
        }
        SortOrder::LastUsedDesc => {
            hits.sort_by(|a, b| {
                b.last_used_epoch_ms
                    .cmp(&a.last_used_epoch_ms)
                    .then_with(|| b.use_count.cmp(&a.use_count))
                    .then_with(|| a.preset_id.cmp(&b.preset_id))
            });
        }
        SortOrder::FavoriteFirst => {
            hits.sort_by(|a, b| {
                b.favorite
                    .cmp(&a.favorite)
                    .then_with(|| b.score.cmp(&a.score))
                    .then_with(|| a.name.cmp(&b.name))
                    .then_with(|| a.preset_id.cmp(&b.preset_id))
            });
        }
    }
}

#[cfg(test)]
mod tests;
