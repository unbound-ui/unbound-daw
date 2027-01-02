use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

pub type IndexResult<T> = Result<T, TaxonomyIndexError>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TaxonomyIndexError {
    EmptyIdentifier {
        field: &'static str,
    },
    IdentifierTooLong {
        field: &'static str,
        max_len: usize,
        actual_len: usize,
    },
    InvalidSlugCharacter {
        slug: String,
    },
    DuplicateFacetId {
        facet_id: u16,
    },
    DuplicateFacetDimension {
        dimension: String,
    },
    FacetNotFound {
        facet_id: u16,
    },
    DuplicateTagId {
        tag_id: u32,
    },
    DuplicateTagSlug {
        slug: String,
    },
    TagNotFound {
        tag_id: u32,
    },
    ParentTagNotFound {
        parent_id: u32,
    },
    ParentFacetMismatch {
        tag_id: u32,
        expected_facet: u16,
        actual_facet: u16,
    },
    HierarchyNotAllowed {
        facet_id: u16,
    },
    HierarchyCycleDetected {
        tag_id: u32,
    },
    HierarchyDepthExceeded {
        tag_id: u32,
        max_depth: usize,
    },
    AliasConflict {
        alias: String,
        existing_tag_id: u32,
    },
    DeprecationCycleDetected {
        tag_id: u32,
    },
    DeprecationTargetNotFound {
        tag_id: u32,
        target_id: u32,
    },
    SelfDeprecationNotAllowed {
        tag_id: u32,
    },
    SampleNotFound {
        sample_id: u64,
    },
    DuplicateSampleId {
        sample_id: u64,
    },
    InvalidSampleMetadata {
        reason: String,
    },
    MissingRequiredFacet {
        sample_id: u64,
        facet_id: u16,
    },
    TooManyTagsForFacet {
        sample_id: u64,
        facet_id: u16,
        max_allowed: usize,
        actual: usize,
    },
    UnknownSampleTag {
        sample_id: u64,
        tag_id: u32,
    },
    InvalidTempoRange {
        min_bpm: u16,
        max_bpm: u16,
    },
    InvalidDurationRange {
        min_ms: u32,
        max_ms: u32,
    },
    InvalidMusicalKey {
        raw: String,
    },
    InvalidPageSize {
        page_size: usize,
        max_page_size: usize,
    },
    BudgetExceeded {
        resource: &'static str,
        limit: usize,
        actual: usize,
    },
    InvalidSnapshotFormat {
        line_number: usize,
        reason: String,
    },
    DuplicateCollectionId {
        collection_id: u32,
    },
    CollectionNotFound {
        collection_id: u32,
    },
}

impl fmt::Display for TaxonomyIndexError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field } => write!(f, "字段 {} 不能为空", field),
            Self::IdentifierTooLong {
                field,
                max_len,
                actual_len,
            } => write!(
                f,
                "字段 {} 长度超出上限：当前 {}，最大允许 {}",
                field, actual_len, max_len
            ),
            Self::InvalidSlugCharacter { slug } => {
                write!(f, "标识符包含非法字符：{}", slug)
            }
            Self::DuplicateFacetId { facet_id } => {
                write!(f, "分面编号重复：{}", facet_id)
            }
            Self::DuplicateFacetDimension { dimension } => {
                write!(f, "分面维度已存在：{}", dimension)
            }
            Self::FacetNotFound { facet_id } => {
                write!(f, "未找到分面编号：{}", facet_id)
            }
            Self::DuplicateTagId { tag_id } => {
                write!(f, "标签编号重复：{}", tag_id)
            }
            Self::DuplicateTagSlug { slug } => {
                write!(f, "标签短名已存在：{}", slug)
            }
            Self::TagNotFound { tag_id } => {
                write!(f, "未找到标签编号：{}", tag_id)
            }
            Self::ParentTagNotFound { parent_id } => {
                write!(f, "未找到父级标签编号：{}", parent_id)
            }
            Self::ParentFacetMismatch {
                tag_id,
                expected_facet,
                actual_facet,
            } => write!(
                f,
                "标签 {} 的父级分面不一致：期望 {}，实际 {}",
                tag_id, expected_facet, actual_facet
            ),
            Self::HierarchyNotAllowed { facet_id } => {
                write!(f, "分面 {} 不允许层级嵌套", facet_id)
            }
            Self::HierarchyCycleDetected { tag_id } => {
                write!(f, "检测到标签层级循环引用，涉及标签 {}", tag_id)
            }
            Self::HierarchyDepthExceeded { tag_id, max_depth } => {
                write!(f, "标签 {} 层级深度超过上限 {}", tag_id, max_depth)
            }
            Self::AliasConflict {
                alias,
                existing_tag_id,
            } => write!(
                f,
                "标签别名 '{}' 冲突，已指向标签 {}",
                alias, existing_tag_id
            ),
            Self::DeprecationCycleDetected { tag_id } => {
                write!(f, "检测到标签废弃重定向循环，涉及标签 {}", tag_id)
            }
            Self::DeprecationTargetNotFound { tag_id, target_id } => {
                write!(f, "标签 {} 的废弃重定向目标 {} 不存在", tag_id, target_id)
            }
            Self::SelfDeprecationNotAllowed { tag_id } => {
                write!(f, "标签 {} 不能将自身设为废弃重定向目标", tag_id)
            }
            Self::SampleNotFound { sample_id } => {
                write!(f, "未找到采样素材编号：{}", sample_id)
            }
            Self::DuplicateSampleId { sample_id } => {
                write!(f, "采样素材编号重复：{}", sample_id)
            }
            Self::InvalidSampleMetadata { reason } => {
                write!(f, "采样素材元数据无效：{}", reason)
            }
            Self::MissingRequiredFacet {
                sample_id,
                facet_id,
            } => write!(f, "采样素材 {} 缺少必填分面 {} 的标签", sample_id, facet_id),
            Self::TooManyTagsForFacet {
                sample_id,
                facet_id,
                max_allowed,
                actual,
            } => write!(
                f,
                "采样素材 {} 在分面 {} 的标签数量超限：当前 {}，最大允许 {}",
                sample_id, facet_id, actual, max_allowed
            ),
            Self::UnknownSampleTag { sample_id, tag_id } => {
                write!(f, "采样素材 {} 引用了未知标签 {}", sample_id, tag_id)
            }
            Self::InvalidTempoRange { min_bpm, max_bpm } => {
                write!(f, "无效的速度范围：{}-{} BPM", min_bpm, max_bpm)
            }
            Self::InvalidDurationRange { min_ms, max_ms } => {
                write!(f, "无效的时长范围：{}-{} 毫秒", min_ms, max_ms)
            }
            Self::InvalidMusicalKey { raw } => {
                write!(f, "无法解析调性字符串：{}", raw)
            }
            Self::InvalidPageSize {
                page_size,
                max_page_size,
            } => write!(
                f,
                "分页大小 {} 无效，允许范围为 1 至 {}",
                page_size, max_page_size
            ),
            Self::BudgetExceeded {
                resource,
                limit,
                actual,
            } => write!(
                f,
                "资源 {} 超出预算限制：当前 {}，上限 {}",
                resource, actual, limit
            ),
            Self::InvalidSnapshotFormat {
                line_number,
                reason,
            } => write!(f, "快照格式错误（第 {} 行）：{}", line_number, reason),
            Self::DuplicateCollectionId { collection_id } => {
                write!(f, "智能集合编号重复：{}", collection_id)
            }
            Self::CollectionNotFound { collection_id } => {
                write!(f, "未找到智能集合编号：{}", collection_id)
            }
        }
    }
}

impl Error for TaxonomyIndexError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SampleId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TagId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PackId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FacetId(pub u16);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexBudgetConfig {
    pub max_facets: usize,
    pub max_tags: usize,
    pub max_aliases_per_tag: usize,
    pub max_hierarchy_depth: usize,
    pub max_samples: usize,
    pub max_slug_len: usize,
    pub max_page_size: usize,
    pub max_query_tokens: usize,
    pub max_collections: usize,
}

impl Default for IndexBudgetConfig {
    fn default() -> Self {
        Self {
            max_facets: 32,
            max_tags: 4096,
            max_aliases_per_tag: 16,
            max_hierarchy_depth: 6,
            max_samples: 250_000,
            max_slug_len: 64,
            max_page_size: 200,
            max_query_tokens: 16,
            max_collections: 256,
        }
    }
}

pub fn normalize_slug(raw: &str, max_len: usize) -> IndexResult<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(TaxonomyIndexError::EmptyIdentifier { field: "slug" });
    }
    let mut out = String::with_capacity(trimmed.len());
    let mut prev_dash = false;
    for ch in trimmed.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if ch == '-' || ch == '_' || ch == ' ' || ch == '/' {
            if !out.is_empty() && !prev_dash {
                out.push('-');
                prev_dash = true;
            }
        } else {
            return Err(TaxonomyIndexError::InvalidSlugCharacter {
                slug: raw.to_string(),
            });
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    if out.is_empty() {
        return Err(TaxonomyIndexError::EmptyIdentifier { field: "slug" });
    }
    if out.len() > max_len {
        return Err(TaxonomyIndexError::IdentifierTooLong {
            field: "slug",
            max_len,
            actual_len: out.len(),
        });
    }
    Ok(out)
}

pub fn tokenize_query_text(text: &str, max_tokens: usize) -> Vec<String> {
    let mut result = Vec::new();
    let mut seen = BTreeSet::new();
    let mut current = String::new();
    for ch in text.chars() {
        if ch.is_alphanumeric() {
            for lower in ch.to_lowercase() {
                current.push(lower);
            }
        } else if !current.is_empty() {
            if seen.insert(current.clone()) {
                result.push(current.clone());
                if result.len() >= max_tokens {
                    return result;
                }
            }
            current.clear();
        }
    }
    if !current.is_empty() && seen.insert(current.clone()) && result.len() < max_tokens {
        result.push(current);
    }
    result
}

pub fn fnv1a_64_update(mut state: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        state ^= u64::from(*byte);
        state = state.wrapping_mul(0x0000_0100_0000_01b3);
    }
    state
}

pub fn fnv1a_64_init() -> u64 {
    0xcbf2_9ce4_8422_2325
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FacetDimension {
    Instrument,
    Genre,
    Mood,
    Timbre,
    KeySignature,
    TempoBand,
    TimeSignature,
    SampleFormat,
    MicPosition,
    LicenseTier,
    Articulation,
    Custom,
}

impl FacetDimension {
    pub fn as_key(self) -> &'static str {
        match self {
            Self::Instrument => "instrument",
            Self::Genre => "genre",
            Self::Mood => "mood",
            Self::Timbre => "timbre",
            Self::KeySignature => "key-signature",
            Self::TempoBand => "tempo-band",
            Self::TimeSignature => "time-signature",
            Self::SampleFormat => "sample-format",
            Self::MicPosition => "mic-position",
            Self::LicenseTier => "license-tier",
            Self::Articulation => "articulation",
            Self::Custom => "custom",
        }
    }

    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::Instrument => "乐器分类",
            Self::Genre => "音乐流派",
            Self::Mood => "情绪氛围",
            Self::Timbre => "音色质地",
            Self::KeySignature => "调性",
            Self::TempoBand => "速度区间",
            Self::TimeSignature => "拍号",
            Self::SampleFormat => "素材形态",
            Self::MicPosition => "拾音位置",
            Self::LicenseTier => "授权级别",
            Self::Articulation => "演奏技法",
            Self::Custom => "自定义维度",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "instrument" => Some(Self::Instrument),
            "genre" => Some(Self::Genre),
            "mood" => Some(Self::Mood),
            "timbre" => Some(Self::Timbre),
            "key-signature" => Some(Self::KeySignature),
            "tempo-band" => Some(Self::TempoBand),
            "time-signature" => Some(Self::TimeSignature),
            "sample-format" => Some(Self::SampleFormat),
            "mic-position" => Some(Self::MicPosition),
            "license-tier" => Some(Self::LicenseTier),
            "articulation" => Some(Self::Articulation),
            "custom" => Some(Self::Custom),
            _ => None,
        }
    }

    pub fn default_hierarchical(self) -> bool {
        matches!(
            self,
            Self::Instrument | Self::Genre | Self::Timbre | Self::Articulation
        )
    }

    pub fn default_multi_select(self) -> bool {
        !matches!(self, Self::LicenseTier | Self::SampleFormat)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FacetSpec {
    pub id: FacetId,
    pub dimension: FacetDimension,
    pub display_name: String,
    pub max_tags_per_sample: usize,
    pub multi_select: bool,
    pub hierarchical: bool,
    pub required_for_publish: bool,
    pub sort_weight: u16,
}

impl FacetSpec {
    pub fn new(id: FacetId, dimension: FacetDimension, display_name: String) -> IndexResult<Self> {
        if display_name.trim().is_empty() {
            return Err(TaxonomyIndexError::EmptyIdentifier {
                field: "facet.display_name",
            });
        }
        Ok(Self {
            id,
            dimension,
            display_name: display_name.trim().to_string(),
            max_tags_per_sample: if dimension.default_multi_select() {
                8
            } else {
                1
            },
            multi_select: dimension.default_multi_select(),
            hierarchical: dimension.default_hierarchical(),
            required_for_publish: false,
            sort_weight: 100,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagNode {
    pub id: TagId,
    pub facet_id: FacetId,
    pub slug: String,
    pub label_zh: String,
    pub label_en: String,
    pub parent_id: Option<TagId>,
    pub aliases: BTreeSet<String>,
    pub deprecated_into: Option<TagId>,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaxonomyStats {
    pub facet_count: usize,
    pub tag_count: usize,
    pub alias_count: usize,
    pub deprecated_count: usize,
    pub max_observed_depth: usize,
    pub root_tag_count: usize,
}

#[derive(Debug, Clone)]
pub struct TagTaxonomy {
    budget: IndexBudgetConfig,
    facets: BTreeMap<FacetId, FacetSpec>,
    dimension_index: BTreeMap<FacetDimension, FacetId>,
    tags: BTreeMap<TagId, TagNode>,
    slug_to_tag: BTreeMap<String, TagId>,
    alias_to_tag: BTreeMap<String, TagId>,
    children_map: BTreeMap<TagId, BTreeSet<TagId>>,
}

impl TagTaxonomy {
    pub fn new(budget: IndexBudgetConfig) -> Self {
        Self {
            budget,
            facets: BTreeMap::new(),
            dimension_index: BTreeMap::new(),
            tags: BTreeMap::new(),
            slug_to_tag: BTreeMap::new(),
            alias_to_tag: BTreeMap::new(),
            children_map: BTreeMap::new(),
        }
    }

    pub fn with_default_facets(budget: IndexBudgetConfig) -> IndexResult<Self> {
        let mut taxonomy = Self::new(budget);
        let defaults = [
            (1, FacetDimension::Instrument, 10, true),
            (2, FacetDimension::Genre, 20, false),
            (3, FacetDimension::Mood, 30, false),
            (4, FacetDimension::Timbre, 40, false),
            (5, FacetDimension::KeySignature, 50, false),
            (6, FacetDimension::TempoBand, 60, false),
            (7, FacetDimension::Articulation, 70, false),
            (8, FacetDimension::SampleFormat, 80, true),
            (9, FacetDimension::MicPosition, 90, false),
            (10, FacetDimension::LicenseTier, 100, false),
        ];
        for (raw_id, dim, weight, required) in defaults {
            let mut spec = FacetSpec::new(FacetId(raw_id), dim, dim.display_name_zh().to_string())?;
            spec.sort_weight = weight;
            spec.required_for_publish = required;
            taxonomy.register_facet(spec)?;
        }
        Ok(taxonomy)
    }

    pub fn budget(&self) -> &IndexBudgetConfig {
        &self.budget
    }

    pub fn register_facet(&mut self, spec: FacetSpec) -> IndexResult<()> {
        if self.facets.len() >= self.budget.max_facets {
            return Err(TaxonomyIndexError::BudgetExceeded {
                resource: "facets",
                limit: self.budget.max_facets,
                actual: self.facets.len() + 1,
            });
        }
        if self.facets.contains_key(&spec.id) {
            return Err(TaxonomyIndexError::DuplicateFacetId {
                facet_id: spec.id.0,
            });
        }
        if spec.dimension != FacetDimension::Custom
            && self.dimension_index.contains_key(&spec.dimension)
        {
            return Err(TaxonomyIndexError::DuplicateFacetDimension {
                dimension: spec.dimension.as_key().to_string(),
            });
        }
        if spec.dimension != FacetDimension::Custom {
            self.dimension_index.insert(spec.dimension, spec.id);
        }
        self.facets.insert(spec.id, spec);
        Ok(())
    }

    pub fn get_facet(&self, facet_id: FacetId) -> Option<&FacetSpec> {
        self.facets.get(&facet_id)
    }

    pub fn facet_by_dimension(&self, dimension: FacetDimension) -> Option<&FacetSpec> {
        self.dimension_index
            .get(&dimension)
            .and_then(|id| self.facets.get(id))
    }

    pub fn facets_sorted(&self) -> Vec<&FacetSpec> {
        let mut items: Vec<&FacetSpec> = self.facets.values().collect();
        items.sort_by_key(|spec| (spec.sort_weight, spec.id.0));
        items
    }

    pub fn register_tag(&mut self, mut node: TagNode) -> IndexResult<TagId> {
        if self.tags.len() >= self.budget.max_tags {
            return Err(TaxonomyIndexError::BudgetExceeded {
                resource: "tags",
                limit: self.budget.max_tags,
                actual: self.tags.len() + 1,
            });
        }
        if self.tags.contains_key(&node.id) {
            return Err(TaxonomyIndexError::DuplicateTagId { tag_id: node.id.0 });
        }
        let facet = self
            .facets
            .get(&node.facet_id)
            .ok_or(TaxonomyIndexError::FacetNotFound {
                facet_id: node.facet_id.0,
            })?;
        let normalized_slug = normalize_slug(&node.slug, self.budget.max_slug_len)?;
        if self.slug_to_tag.contains_key(&normalized_slug) {
            return Err(TaxonomyIndexError::DuplicateTagSlug {
                slug: normalized_slug,
            });
        }
        if let Some(existing_id) = self.alias_to_tag.get(&normalized_slug) {
            return Err(TaxonomyIndexError::AliasConflict {
                alias: normalized_slug,
                existing_tag_id: existing_id.0,
            });
        }
        if node.label_zh.trim().is_empty() {
            return Err(TaxonomyIndexError::EmptyIdentifier {
                field: "tag.label_zh",
            });
        }
        if node.label_en.trim().is_empty() {
            return Err(TaxonomyIndexError::EmptyIdentifier {
                field: "tag.label_en",
            });
        }
        if let Some(parent_id) = node.parent_id {
            if !facet.hierarchical {
                return Err(TaxonomyIndexError::HierarchyNotAllowed {
                    facet_id: facet.id.0,
                });
            }
            if parent_id == node.id {
                return Err(TaxonomyIndexError::HierarchyCycleDetected { tag_id: node.id.0 });
            }
            let parent =
                self.tags
                    .get(&parent_id)
                    .ok_or(TaxonomyIndexError::ParentTagNotFound {
                        parent_id: parent_id.0,
                    })?;
            if parent.facet_id != node.facet_id {
                return Err(TaxonomyIndexError::ParentFacetMismatch {
                    tag_id: node.id.0,
                    expected_facet: node.facet_id.0,
                    actual_facet: parent.facet_id.0,
                });
            }
            let depth = self.compute_depth(parent_id)? + 1;
            if depth > self.budget.max_hierarchy_depth {
                return Err(TaxonomyIndexError::HierarchyDepthExceeded {
                    tag_id: node.id.0,
                    max_depth: self.budget.max_hierarchy_depth,
                });
            }
        }
        if node.aliases.len() > self.budget.max_aliases_per_tag {
            return Err(TaxonomyIndexError::BudgetExceeded {
                resource: "tag_aliases",
                limit: self.budget.max_aliases_per_tag,
                actual: node.aliases.len(),
            });
        }
        let mut normalized_aliases = BTreeSet::new();
        for raw_alias in &node.aliases {
            let alias = normalize_slug(raw_alias, self.budget.max_slug_len)?;
            if alias == normalized_slug {
                continue;
            }
            if let Some(owner) = self.slug_to_tag.get(&alias) {
                return Err(TaxonomyIndexError::AliasConflict {
                    alias,
                    existing_tag_id: owner.0,
                });
            }
            if let Some(owner) = self.alias_to_tag.get(&alias) {
                return Err(TaxonomyIndexError::AliasConflict {
                    alias,
                    existing_tag_id: owner.0,
                });
            }
            normalized_aliases.insert(alias);
        }
        if let Some(target_id) = node.deprecated_into {
            if target_id == node.id {
                return Err(TaxonomyIndexError::SelfDeprecationNotAllowed { tag_id: node.id.0 });
            }
            if !self.tags.contains_key(&target_id) {
                return Err(TaxonomyIndexError::DeprecationTargetNotFound {
                    tag_id: node.id.0,
                    target_id: target_id.0,
                });
            }
        }
        let tag_id = node.id;
        node.slug = normalized_slug.clone();
        node.label_zh = node.label_zh.trim().to_string();
        node.label_en = node.label_en.trim().to_string();
        node.aliases = normalized_aliases.clone();
        self.slug_to_tag.insert(normalized_slug, tag_id);
        for alias in normalized_aliases {
            self.alias_to_tag.insert(alias, tag_id);
        }
        if let Some(parent_id) = node.parent_id {
            self.children_map
                .entry(parent_id)
                .or_default()
                .insert(tag_id);
        }
        self.tags.insert(tag_id, node);
        Ok(tag_id)
    }

    pub fn add_alias(&mut self, tag_id: TagId, raw_alias: &str) -> IndexResult<String> {
        let alias = normalize_slug(raw_alias, self.budget.max_slug_len)?;
        if let Some(owner) = self.slug_to_tag.get(&alias) {
            return Err(TaxonomyIndexError::AliasConflict {
                alias,
                existing_tag_id: owner.0,
            });
        }
        if let Some(owner) = self.alias_to_tag.get(&alias) {
            return Err(TaxonomyIndexError::AliasConflict {
                alias,
                existing_tag_id: owner.0,
            });
        }
        let node = self
            .tags
            .get_mut(&tag_id)
            .ok_or(TaxonomyIndexError::TagNotFound { tag_id: tag_id.0 })?;
        if node.aliases.len() >= self.budget.max_aliases_per_tag {
            return Err(TaxonomyIndexError::BudgetExceeded {
                resource: "tag_aliases",
                limit: self.budget.max_aliases_per_tag,
                actual: node.aliases.len() + 1,
            });
        }
        node.aliases.insert(alias.clone());
        self.alias_to_tag.insert(alias.clone(), tag_id);
        Ok(alias)
    }

    pub fn deprecate_tag(&mut self, tag_id: TagId, target_id: TagId) -> IndexResult<()> {
        if tag_id == target_id {
            return Err(TaxonomyIndexError::SelfDeprecationNotAllowed { tag_id: tag_id.0 });
        }
        if !self.tags.contains_key(&tag_id) {
            return Err(TaxonomyIndexError::TagNotFound { tag_id: tag_id.0 });
        }
        if !self.tags.contains_key(&target_id) {
            return Err(TaxonomyIndexError::DeprecationTargetNotFound {
                tag_id: tag_id.0,
                target_id: target_id.0,
            });
        }
        let mut current = Some(target_id);
        let mut visited = BTreeSet::new();
        visited.insert(tag_id);
        while let Some(cur) = current {
            if !visited.insert(cur) {
                return Err(TaxonomyIndexError::DeprecationCycleDetected { tag_id: tag_id.0 });
            }
            current = self.tags.get(&cur).and_then(|node| node.deprecated_into);
        }
        if let Some(node) = self.tags.get_mut(&tag_id) {
            node.deprecated_into = Some(target_id);
        }
        Ok(())
    }

    pub fn resolve_canonical(&self, tag_id: TagId) -> IndexResult<TagId> {
        let mut current = tag_id;
        let mut visited = BTreeSet::new();
        loop {
            if !visited.insert(current) {
                return Err(TaxonomyIndexError::DeprecationCycleDetected { tag_id: tag_id.0 });
            }
            let node = self
                .tags
                .get(&current)
                .ok_or(TaxonomyIndexError::TagNotFound { tag_id: current.0 })?;
            match node.deprecated_into {
                Some(next) => current = next,
                None => return Ok(current),
            }
        }
    }

    pub fn lookup_by_slug_or_alias(&self, raw: &str) -> Option<TagId> {
        let normalized = normalize_slug(raw, self.budget.max_slug_len).ok()?;
        self.slug_to_tag
            .get(&normalized)
            .copied()
            .or_else(|| self.alias_to_tag.get(&normalized).copied())
    }

    pub fn get_tag(&self, tag_id: TagId) -> Option<&TagNode> {
        self.tags.get(&tag_id)
    }

    pub fn all_tags(&self) -> &BTreeMap<TagId, TagNode> {
        &self.tags
    }

    pub fn ancestors(&self, tag_id: TagId) -> IndexResult<Vec<TagId>> {
        let mut result = Vec::new();
        let mut visited = BTreeSet::new();
        let mut current = self
            .tags
            .get(&tag_id)
            .ok_or(TaxonomyIndexError::TagNotFound { tag_id: tag_id.0 })?
            .parent_id;
        visited.insert(tag_id);
        while let Some(pid) = current {
            if !visited.insert(pid) {
                return Err(TaxonomyIndexError::HierarchyCycleDetected { tag_id: pid.0 });
            }
            result.push(pid);
            current = self.tags.get(&pid).and_then(|node| node.parent_id);
        }
        Ok(result)
    }

    pub fn descendants(&self, tag_id: TagId) -> IndexResult<BTreeSet<TagId>> {
        if !self.tags.contains_key(&tag_id) {
            return Err(TaxonomyIndexError::TagNotFound { tag_id: tag_id.0 });
        }
        let mut result = BTreeSet::new();
        let mut stack = vec![tag_id];
        while let Some(cur) = stack.pop() {
            if let Some(children) = self.children_map.get(&cur) {
                for child in children {
                    if result.insert(*child) {
                        stack.push(*child);
                    }
                }
            }
        }
        Ok(result)
    }

    pub fn compute_depth(&self, tag_id: TagId) -> IndexResult<usize> {
        let anc = self.ancestors(tag_id)?;
        Ok(anc.len())
    }

    pub fn stats(&self) -> TaxonomyStats {
        let mut alias_count = 0usize;
        let mut deprecated_count = 0usize;
        let mut max_observed_depth = 0usize;
        let mut root_tag_count = 0usize;
        for (id, node) in &self.tags {
            alias_count += node.aliases.len();
            if node.deprecated_into.is_some() {
                deprecated_count += 1;
            }
            if node.parent_id.is_none() {
                root_tag_count += 1;
            }
            if let Ok(depth) = self.compute_depth(*id)
                && depth > max_observed_depth
            {
                max_observed_depth = depth;
            }
        }
        TaxonomyStats {
            facet_count: self.facets.len(),
            tag_count: self.tags.len(),
            alias_count,
            deprecated_count,
            max_observed_depth,
            root_tag_count,
        }
    }

    pub fn compute_digest(&self) -> u64 {
        let mut state = fnv1a_64_init();
        for (id, spec) in &self.facets {
            state = fnv1a_64_update(state, &id.0.to_le_bytes());
            state = fnv1a_64_update(state, spec.dimension.as_key().as_bytes());
            state = fnv1a_64_update(state, spec.display_name.as_bytes());
            state = fnv1a_64_update(state, &[u8::from(spec.multi_select)]);
            state = fnv1a_64_update(state, &[u8::from(spec.hierarchical)]);
        }
        for (id, node) in &self.tags {
            state = fnv1a_64_update(state, &id.0.to_le_bytes());
            state = fnv1a_64_update(state, &node.facet_id.0.to_le_bytes());
            state = fnv1a_64_update(state, node.slug.as_bytes());
            state = fnv1a_64_update(state, node.label_zh.as_bytes());
            state = fnv1a_64_update(state, node.label_en.as_bytes());
            if let Some(pid) = node.parent_id {
                state = fnv1a_64_update(state, &pid.0.to_le_bytes());
            }
            if let Some(dep) = node.deprecated_into {
                state = fnv1a_64_update(state, &dep.0.to_le_bytes());
            }
            for alias in &node.aliases {
                state = fnv1a_64_update(state, alias.as_bytes());
            }
        }
        state
    }

    pub fn export_snapshot(&self) -> String {
        let mut lines = Vec::new();
        lines.push("TAXONOMY_SNAPSHOT_V1".to_string());
        for spec in self.facets.values() {
            lines.push(format!(
                "FACET|{}|{}|{}|{}|{}|{}|{}|{}",
                spec.id.0,
                spec.dimension.as_key(),
                escape_pipe(&spec.display_name),
                spec.max_tags_per_sample,
                u8::from(spec.multi_select),
                u8::from(spec.hierarchical),
                u8::from(spec.required_for_publish),
                spec.sort_weight
            ));
        }
        for node in self.tags.values() {
            let parent_str = node.parent_id.map_or(String::new(), |p| p.0.to_string());
            let dep_str = node
                .deprecated_into
                .map_or(String::new(), |d| d.0.to_string());
            let aliases_str = node
                .aliases
                .iter()
                .cloned()
                .collect::<Vec<String>>()
                .join(",");
            lines.push(format!(
                "TAG|{}|{}|{}|{}|{}|{}|{}|{}|{}",
                node.id.0,
                node.facet_id.0,
                node.slug,
                escape_pipe(&node.label_zh),
                escape_pipe(&node.label_en),
                parent_str,
                dep_str,
                aliases_str,
                escape_pipe(&node.description)
            ));
        }
        lines.join("\n")
    }

    pub fn import_snapshot(text: &str, budget: IndexBudgetConfig) -> IndexResult<Self> {
        let mut taxonomy = Self::new(budget);
        let mut pending_deprecations = Vec::new();
        let mut pending_parents = Vec::new();
        let mut header_seen = false;
        for (idx, line) in text.lines().enumerate() {
            let line_no = idx + 1;
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if !header_seen {
                if trimmed != "TAXONOMY_SNAPSHOT_V1" {
                    return Err(TaxonomyIndexError::InvalidSnapshotFormat {
                        line_number: line_no,
                        reason: "缺少或无法识别的快照头标识".to_string(),
                    });
                }
                header_seen = true;
                continue;
            }
            let parts: Vec<&str> = trimmed.split('|').collect();
            match parts.first().copied() {
                Some("FACET") => {
                    if parts.len() != 9 {
                        return Err(TaxonomyIndexError::InvalidSnapshotFormat {
                            line_number: line_no,
                            reason: "FACET 记录字段数量不正确".to_string(),
                        });
                    }
                    let id = parts[1].parse::<u16>().map_err(|_| {
                        TaxonomyIndexError::InvalidSnapshotFormat {
                            line_number: line_no,
                            reason: "无效的分面编号".to_string(),
                        }
                    })?;
                    let dimension = FacetDimension::from_key(parts[2]).ok_or_else(|| {
                        TaxonomyIndexError::InvalidSnapshotFormat {
                            line_number: line_no,
                            reason: "未知的分面维度".to_string(),
                        }
                    })?;
                    let max_tags = parts[4].parse::<usize>().map_err(|_| {
                        TaxonomyIndexError::InvalidSnapshotFormat {
                            line_number: line_no,
                            reason: "无效的分面标签上限".to_string(),
                        }
                    })?;
                    let sort_weight = parts[8].parse::<u16>().map_err(|_| {
                        TaxonomyIndexError::InvalidSnapshotFormat {
                            line_number: line_no,
                            reason: "无效的排序权重".to_string(),
                        }
                    })?;
                    let mut spec = FacetSpec::new(FacetId(id), dimension, unescape_pipe(parts[3]))?;
                    spec.max_tags_per_sample = max_tags;
                    spec.multi_select = parts[5] == "1";
                    spec.hierarchical = parts[6] == "1";
                    spec.required_for_publish = parts[7] == "1";
                    spec.sort_weight = sort_weight;
                    taxonomy.register_facet(spec)?;
                }
                Some("TAG") => {
                    if parts.len() != 10 {
                        return Err(TaxonomyIndexError::InvalidSnapshotFormat {
                            line_number: line_no,
                            reason: "TAG 记录字段数量不正确".to_string(),
                        });
                    }
                    let id = parts[1].parse::<u32>().map_err(|_| {
                        TaxonomyIndexError::InvalidSnapshotFormat {
                            line_number: line_no,
                            reason: "无效的标签编号".to_string(),
                        }
                    })?;
                    let facet_id = parts[2].parse::<u16>().map_err(|_| {
                        TaxonomyIndexError::InvalidSnapshotFormat {
                            line_number: line_no,
                            reason: "无效的所属分面编号".to_string(),
                        }
                    })?;
                    let parent_id = if parts[6].is_empty() {
                        None
                    } else {
                        Some(TagId(parts[6].parse::<u32>().map_err(|_| {
                            TaxonomyIndexError::InvalidSnapshotFormat {
                                line_number: line_no,
                                reason: "无效的父级标签编号".to_string(),
                            }
                        })?))
                    };
                    let dep_id = if parts[7].is_empty() {
                        None
                    } else {
                        Some(TagId(parts[7].parse::<u32>().map_err(|_| {
                            TaxonomyIndexError::InvalidSnapshotFormat {
                                line_number: line_no,
                                reason: "无效的废弃重定向编号".to_string(),
                            }
                        })?))
                    };
                    let mut aliases = BTreeSet::new();
                    if !parts[8].is_empty() {
                        for item in parts[8].split(',') {
                            if !item.trim().is_empty() {
                                aliases.insert(item.trim().to_string());
                            }
                        }
                    }
                    if let Some(pid) = parent_id {
                        pending_parents.push((TagId(id), pid));
                    }
                    if let Some(did) = dep_id {
                        pending_deprecations.push((TagId(id), did));
                    }
                    let node = TagNode {
                        id: TagId(id),
                        facet_id: FacetId(facet_id),
                        slug: parts[3].to_string(),
                        label_zh: unescape_pipe(parts[4]),
                        label_en: unescape_pipe(parts[5]),
                        parent_id: None,
                        aliases,
                        deprecated_into: None,
                        description: unescape_pipe(parts[9]),
                    };
                    taxonomy.register_tag(node)?;
                }
                _ => {
                    return Err(TaxonomyIndexError::InvalidSnapshotFormat {
                        line_number: line_no,
                        reason: "未知的记录类型".to_string(),
                    });
                }
            }
        }
        if !header_seen {
            return Err(TaxonomyIndexError::InvalidSnapshotFormat {
                line_number: 1,
                reason: "快照内容为空".to_string(),
            });
        }
        for (tag_id, parent_id) in pending_parents {
            taxonomy.reparent_tag(tag_id, Some(parent_id))?;
        }
        for (tag_id, target_id) in pending_deprecations {
            taxonomy.deprecate_tag(tag_id, target_id)?;
        }
        Ok(taxonomy)
    }

    pub fn reparent_tag(&mut self, tag_id: TagId, new_parent: Option<TagId>) -> IndexResult<()> {
        let node_facet = self
            .tags
            .get(&tag_id)
            .ok_or(TaxonomyIndexError::TagNotFound { tag_id: tag_id.0 })?
            .facet_id;
        let old_parent = self.tags.get(&tag_id).and_then(|n| n.parent_id);
        if let Some(pid) = new_parent {
            let facet = self
                .facets
                .get(&node_facet)
                .ok_or(TaxonomyIndexError::FacetNotFound {
                    facet_id: node_facet.0,
                })?;
            if !facet.hierarchical {
                return Err(TaxonomyIndexError::HierarchyNotAllowed {
                    facet_id: facet.id.0,
                });
            }
            if pid == tag_id {
                return Err(TaxonomyIndexError::HierarchyCycleDetected { tag_id: tag_id.0 });
            }
            let parent_facet = self
                .tags
                .get(&pid)
                .ok_or(TaxonomyIndexError::ParentTagNotFound { parent_id: pid.0 })?
                .facet_id;
            if parent_facet != node_facet {
                return Err(TaxonomyIndexError::ParentFacetMismatch {
                    tag_id: tag_id.0,
                    expected_facet: node_facet.0,
                    actual_facet: parent_facet.0,
                });
            }
            let descendants = self.descendants(tag_id)?;
            if descendants.contains(&pid) {
                return Err(TaxonomyIndexError::HierarchyCycleDetected { tag_id: tag_id.0 });
            }
            let new_depth = self.compute_depth(pid)? + 1;
            if new_depth > self.budget.max_hierarchy_depth {
                return Err(TaxonomyIndexError::HierarchyDepthExceeded {
                    tag_id: tag_id.0,
                    max_depth: self.budget.max_hierarchy_depth,
                });
            }
        }
        if let Some(old_pid) = old_parent
            && let Some(children) = self.children_map.get_mut(&old_pid)
        {
            children.remove(&tag_id);
            if children.is_empty() {
                self.children_map.remove(&old_pid);
            }
        }
        if let Some(pid) = new_parent {
            self.children_map.entry(pid).or_default().insert(tag_id);
        }
        if let Some(node) = self.tags.get_mut(&tag_id) {
            node.parent_id = new_parent;
        }
        Ok(())
    }
}

fn escape_pipe(raw: &str) -> String {
    raw.replace('\\', "\\\\").replace('|', "\\p")
}

fn unescape_pipe(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('p') => out.push('|'),
                Some('\\') => out.push('\\'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(ch);
        }
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PitchClass {
    C,
    CSharp,
    D,
    DSharp,
    E,
    F,
    FSharp,
    G,
    GSharp,
    A,
    ASharp,
    B,
}

impl PitchClass {
    pub fn from_semitone(semitone: u8) -> Self {
        match semitone % 12 {
            0 => Self::C,
            1 => Self::CSharp,
            2 => Self::D,
            3 => Self::DSharp,
            4 => Self::E,
            5 => Self::F,
            6 => Self::FSharp,
            7 => Self::G,
            8 => Self::GSharp,
            9 => Self::A,
            10 => Self::ASharp,
            _ => Self::B,
        }
    }

    pub fn semitone(self) -> u8 {
        match self {
            Self::C => 0,
            Self::CSharp => 1,
            Self::D => 2,
            Self::DSharp => 3,
            Self::E => 4,
            Self::F => 5,
            Self::FSharp => 6,
            Self::G => 7,
            Self::GSharp => 8,
            Self::A => 9,
            Self::ASharp => 10,
            Self::B => 11,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::C => "C",
            Self::CSharp => "C#",
            Self::D => "D",
            Self::DSharp => "D#",
            Self::E => "E",
            Self::F => "F",
            Self::FSharp => "F#",
            Self::G => "G",
            Self::GSharp => "G#",
            Self::A => "A",
            Self::ASharp => "A#",
            Self::B => "B",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MusicalKey {
    pub root: PitchClass,
    pub is_minor: bool,
}

impl MusicalKey {
    pub fn new(root: PitchClass, is_minor: bool) -> Self {
        Self { root, is_minor }
    }

    pub fn parse(raw: &str) -> IndexResult<Self> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(TaxonomyIndexError::InvalidMusicalKey {
                raw: raw.to_string(),
            });
        }
        let mut chars = trimmed.chars();
        let first = chars
            .next()
            .ok_or_else(|| TaxonomyIndexError::InvalidMusicalKey {
                raw: raw.to_string(),
            })?
            .to_ascii_uppercase();
        let base_semitone = match first {
            'C' => 0i8,
            'D' => 2,
            'E' => 4,
            'F' => 5,
            'G' => 7,
            'A' => 9,
            'B' => 11,
            _ => {
                return Err(TaxonomyIndexError::InvalidMusicalKey {
                    raw: raw.to_string(),
                });
            }
        };
        let rest: String = chars.collect();
        let (offset, mode_part) = if let Some(stripped) = rest.strip_prefix('#') {
            (1i8, stripped)
        } else if let Some(stripped) = rest.strip_prefix('b') {
            (-1i8, stripped)
        } else {
            (0i8, rest.as_str())
        };
        let mode_lower = mode_part.trim().to_ascii_lowercase();
        let is_minor = match mode_lower.as_str() {
            "" | "maj" | "major" => false,
            "m" | "min" | "minor" => true,
            _ => {
                return Err(TaxonomyIndexError::InvalidMusicalKey {
                    raw: raw.to_string(),
                });
            }
        };
        let semitone = (base_semitone + offset).rem_euclid(12) as u8;
        Ok(Self {
            root: PitchClass::from_semitone(semitone),
            is_minor,
        })
    }

    pub fn camelot_number(self) -> u8 {
        let semitone = self.root.semitone();
        if self.is_minor {
            match semitone {
                8 => 1,
                3 => 2,
                10 => 3,
                5 => 4,
                0 => 5,
                7 => 6,
                2 => 7,
                9 => 8,
                4 => 9,
                11 => 10,
                6 => 11,
                _ => 12,
            }
        } else {
            match semitone {
                11 => 1,
                6 => 2,
                1 => 3,
                8 => 4,
                3 => 5,
                10 => 6,
                5 => 7,
                0 => 8,
                7 => 9,
                2 => 10,
                9 => 11,
                _ => 12,
            }
        }
    }

    pub fn camelot_code(self) -> String {
        let letter = if self.is_minor { 'A' } else { 'B' };
        format!("{}{}", self.camelot_number(), letter)
    }

    pub fn is_compatible_with(self, other: Self) -> bool {
        if self == other {
            return true;
        }
        let n1 = self.camelot_number() as i8;
        let n2 = other.camelot_number() as i8;
        if self.is_minor == other.is_minor {
            let diff = (n1 - n2).abs();
            diff == 1 || diff == 11
        } else {
            n1 == n2
        }
    }

    pub fn relative_key(self) -> Self {
        let target_semitone = if self.is_minor {
            (self.root.semitone() + 3) % 12
        } else {
            (self.root.semitone() + 9) % 12
        };
        Self {
            root: PitchClass::from_semitone(target_semitone),
            is_minor: !self.is_minor,
        }
    }
}

impl fmt::Display for MusicalKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_minor {
            write!(f, "{}m", self.root.as_str())
        } else {
            write!(f, "{}", self.root.as_str())
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BpmMatchMode {
    None,
    ExactRange,
    HalfTime,
    DoubleTime,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TempoRange {
    pub min_bpm: u16,
    pub max_bpm: u16,
}

impl TempoRange {
    pub fn new(min_bpm: u16, max_bpm: u16) -> IndexResult<Self> {
        if min_bpm == 0 || max_bpm == 0 || min_bpm > max_bpm || max_bpm > 400 {
            return Err(TaxonomyIndexError::InvalidTempoRange { min_bpm, max_bpm });
        }
        Ok(Self { min_bpm, max_bpm })
    }

    pub fn match_bpm(self, bpm: u16, allow_half_double: bool) -> BpmMatchMode {
        if bpm >= self.min_bpm && bpm <= self.max_bpm {
            return BpmMatchMode::ExactRange;
        }
        if allow_half_double {
            let doubled = bpm.saturating_mul(2);
            if doubled >= self.min_bpm && doubled <= self.max_bpm {
                return BpmMatchMode::HalfTime;
            }
            let half = bpm / 2;
            if half >= self.min_bpm && half <= self.max_bpm {
                return BpmMatchMode::DoubleTime;
            }
        }
        BpmMatchMode::None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SampleKind {
    OneShot,
    Loop,
    Stem,
    ImpulseResponse,
    PresetPatch,
    Foley,
}

impl SampleKind {
    pub fn as_key(self) -> &'static str {
        match self {
            Self::OneShot => "one-shot",
            Self::Loop => "loop",
            Self::Stem => "stem",
            Self::ImpulseResponse => "ir",
            Self::PresetPatch => "preset",
            Self::Foley => "foley",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SampleMetadata {
    pub id: SampleId,
    pub pack_id: PackId,
    pub title: String,
    pub relative_path: String,
    pub kind: SampleKind,
    pub duration_ms: u32,
    pub sample_rate_hz: u32,
    pub bit_depth: u16,
    pub channels: u8,
    pub bpm: Option<u16>,
    pub key: Option<MusicalKey>,
    pub loudness_lufs_tenths: Option<i16>,
    pub peak_dbfs_tenths: Option<i16>,
    pub tags: BTreeSet<TagId>,
    pub custom_keywords: BTreeSet<String>,
    pub favorite: bool,
    pub rating_stars: u8,
    pub fingerprint_hex: String,
    pub created_epoch_sec: u64,
}

impl SampleMetadata {
    pub fn validate(&self, taxonomy: &TagTaxonomy) -> IndexResult<()> {
        if self.title.trim().is_empty() {
            return Err(TaxonomyIndexError::InvalidSampleMetadata {
                reason: "标题不能为空".to_string(),
            });
        }
        if self.relative_path.trim().is_empty() {
            return Err(TaxonomyIndexError::InvalidSampleMetadata {
                reason: "相对路径不能为空".to_string(),
            });
        }
        if self.duration_ms == 0 {
            return Err(TaxonomyIndexError::InvalidSampleMetadata {
                reason: "时长必须大于 0 毫秒".to_string(),
            });
        }
        if self.sample_rate_hz < 8_000 || self.sample_rate_hz > 384_000 {
            return Err(TaxonomyIndexError::InvalidSampleMetadata {
                reason: format!("采样率 {} Hz 超出允许范围", self.sample_rate_hz),
            });
        }
        if !matches!(self.bit_depth, 8 | 16 | 24 | 32 | 64) {
            return Err(TaxonomyIndexError::InvalidSampleMetadata {
                reason: format!("不支持的位深：{}", self.bit_depth),
            });
        }
        if self.channels == 0 || self.channels > 32 {
            return Err(TaxonomyIndexError::InvalidSampleMetadata {
                reason: format!("声道数 {} 无效", self.channels),
            });
        }
        if let Some(bpm) = self.bpm
            && (bpm == 0 || bpm > 400)
        {
            return Err(TaxonomyIndexError::InvalidSampleMetadata {
                reason: format!("BPM 数值 {} 超出允许范围", bpm),
            });
        }
        if self.rating_stars > 5 {
            return Err(TaxonomyIndexError::InvalidSampleMetadata {
                reason: format!("评分星级 {} 超出 0-5 范围", self.rating_stars),
            });
        }
        let mut counts_by_facet: BTreeMap<FacetId, usize> = BTreeMap::new();
        for tag_id in &self.tags {
            let tag = taxonomy
                .get_tag(*tag_id)
                .ok_or(TaxonomyIndexError::UnknownSampleTag {
                    sample_id: self.id.0,
                    tag_id: tag_id.0,
                })?;
            *counts_by_facet.entry(tag.facet_id).or_insert(0) += 1;
        }
        for spec in taxonomy.facets_sorted() {
            let count = counts_by_facet.get(&spec.id).copied().unwrap_or(0);
            if spec.required_for_publish && count == 0 {
                return Err(TaxonomyIndexError::MissingRequiredFacet {
                    sample_id: self.id.0,
                    facet_id: spec.id.0,
                });
            }
            if count > spec.max_tags_per_sample {
                return Err(TaxonomyIndexError::TooManyTagsForFacet {
                    sample_id: self.id.0,
                    facet_id: spec.id.0,
                    max_allowed: spec.max_tags_per_sample,
                    actual: count,
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterLogic {
    And,
    Or,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FacetFilter {
    pub facet_id: FacetId,
    pub selected_tags: BTreeSet<TagId>,
    pub excluded_tags: BTreeSet<TagId>,
    pub logic: FilterLogic,
    pub include_descendants: bool,
}

impl FacetFilter {
    pub fn any_of(facet_id: FacetId, tags: Vec<TagId>) -> Self {
        Self {
            facet_id,
            selected_tags: tags.into_iter().collect(),
            excluded_tags: BTreeSet::new(),
            logic: FilterLogic::Or,
            include_descendants: true,
        }
    }

    pub fn all_of(facet_id: FacetId, tags: Vec<TagId>) -> Self {
        Self {
            facet_id,
            selected_tags: tags.into_iter().collect(),
            excluded_tags: BTreeSet::new(),
            logic: FilterLogic::And,
            include_descendants: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortOrder {
    Relevance,
    TitleAsc,
    TitleDesc,
    BpmAsc,
    BpmDesc,
    DurationAsc,
    DurationDesc,
    RatingDesc,
    RecentlyAdded,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchQuery {
    pub text: String,
    pub facet_filters: Vec<FacetFilter>,
    pub kinds: BTreeSet<SampleKind>,
    pub packs: BTreeSet<PackId>,
    pub tempo_range: Option<TempoRange>,
    pub allow_half_double_bpm: bool,
    pub key_filter: Option<MusicalKey>,
    pub include_compatible_keys: bool,
    pub min_rating: u8,
    pub favorites_only: bool,
    pub duration_range_ms: Option<(u32, u32)>,
    pub sort_by: SortOrder,
    pub page_size: usize,
    pub cursor_offset: usize,
}

impl Default for SearchQuery {
    fn default() -> Self {
        Self {
            text: String::new(),
            facet_filters: Vec::new(),
            kinds: BTreeSet::new(),
            packs: BTreeSet::new(),
            tempo_range: None,
            allow_half_double_bpm: false,
            key_filter: None,
            include_compatible_keys: false,
            min_rating: 0,
            favorites_only: false,
            duration_range_ms: None,
            sort_by: SortOrder::Relevance,
            page_size: 50,
            cursor_offset: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FacetBucketCount {
    pub tag_id: TagId,
    pub slug: String,
    pub label_zh: String,
    pub count: usize,
    pub is_selected: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FacetDrilldownGroup {
    pub facet_id: FacetId,
    pub dimension: FacetDimension,
    pub display_name: String,
    pub buckets: Vec<FacetBucketCount>,
    pub total_matching: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryPlan {
    pub estimated_candidates: usize,
    pub steps: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchHit {
    pub sample_id: SampleId,
    pub score: u32,
    pub matched_tags: Vec<TagId>,
    pub matched_tokens: Vec<String>,
    pub key_compatibility_bonus: u16,
    pub bpm_match_mode: BpmMatchMode,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchResponse {
    pub hits: Vec<SearchHit>,
    pub total_hits: usize,
    pub offset: usize,
    pub next_offset: Option<usize>,
    pub facets: Vec<FacetDrilldownGroup>,
    pub plan: QueryPlan,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexAuditReport {
    pub sample_count: usize,
    pub unique_tags_indexed: usize,
    pub unique_tokens_indexed: usize,
    pub orphaned_posting_entries: usize,
    pub missing_posting_entries: usize,
    pub healthy: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchImportSummary {
    pub succeeded: usize,
    pub failed: Vec<(SampleId, TaxonomyIndexError)>,
}

#[derive(Debug, Clone)]
pub struct FacetedIndex {
    taxonomy: TagTaxonomy,
    samples: BTreeMap<SampleId, SampleMetadata>,
    tag_postings: BTreeMap<TagId, BTreeSet<SampleId>>,
    expanded_tag_postings: BTreeMap<TagId, BTreeSet<SampleId>>,
    token_postings: BTreeMap<String, BTreeSet<SampleId>>,
    pack_postings: BTreeMap<PackId, BTreeSet<SampleId>>,
    kind_postings: BTreeMap<SampleKind, BTreeSet<SampleId>>,
    key_postings: BTreeMap<MusicalKey, BTreeSet<SampleId>>,
    bpm_bucket_postings: BTreeMap<u16, BTreeSet<SampleId>>,
    sample_tokens: BTreeMap<SampleId, BTreeSet<String>>,
}

impl FacetedIndex {
    pub fn new(taxonomy: TagTaxonomy) -> Self {
        Self {
            taxonomy,
            samples: BTreeMap::new(),
            tag_postings: BTreeMap::new(),
            expanded_tag_postings: BTreeMap::new(),
            token_postings: BTreeMap::new(),
            pack_postings: BTreeMap::new(),
            kind_postings: BTreeMap::new(),
            key_postings: BTreeMap::new(),
            bpm_bucket_postings: BTreeMap::new(),
            sample_tokens: BTreeMap::new(),
        }
    }

    pub fn taxonomy(&self) -> &TagTaxonomy {
        &self.taxonomy
    }

    pub fn taxonomy_mut(&mut self) -> &mut TagTaxonomy {
        &mut self.taxonomy
    }

    pub fn sample_count(&self) -> usize {
        self.samples.len()
    }

    pub fn get_sample(&self, sample_id: SampleId) -> Option<&SampleMetadata> {
        self.samples.get(&sample_id)
    }

    pub fn index_sample(&mut self, mut metadata: SampleMetadata) -> IndexResult<()> {
        let budget = self.taxonomy.budget();
        if self.samples.len() >= budget.max_samples {
            return Err(TaxonomyIndexError::BudgetExceeded {
                resource: "samples",
                limit: budget.max_samples,
                actual: self.samples.len() + 1,
            });
        }
        if self.samples.contains_key(&metadata.id) {
            return Err(TaxonomyIndexError::DuplicateSampleId {
                sample_id: metadata.id.0,
            });
        }
        let mut canonical_tags = BTreeSet::new();
        for tag_id in &metadata.tags {
            let resolved = self.taxonomy.resolve_canonical(*tag_id)?;
            canonical_tags.insert(resolved);
        }
        metadata.tags = canonical_tags;
        metadata.validate(&self.taxonomy)?;
        self.insert_postings(&metadata);
        self.samples.insert(metadata.id, metadata);
        Ok(())
    }

    pub fn batch_index(&mut self, items: Vec<SampleMetadata>) -> BatchImportSummary {
        let mut succeeded = 0usize;
        let mut failed = Vec::new();
        for item in items {
            let sid = item.id;
            match self.index_sample(item) {
                Ok(()) => succeeded += 1,
                Err(err) => failed.push((sid, err)),
            }
        }
        BatchImportSummary { succeeded, failed }
    }

    pub fn remove_sample(&mut self, sample_id: SampleId) -> IndexResult<SampleMetadata> {
        let metadata =
            self.samples
                .remove(&sample_id)
                .ok_or(TaxonomyIndexError::SampleNotFound {
                    sample_id: sample_id.0,
                })?;
        self.remove_postings(&metadata);
        Ok(metadata)
    }

    pub fn update_sample(&mut self, metadata: SampleMetadata) -> IndexResult<()> {
        let old = self.remove_sample(metadata.id)?;
        match self.index_sample(metadata) {
            Ok(()) => Ok(()),
            Err(err) => {
                self.insert_postings(&old);
                self.samples.insert(old.id, old);
                Err(err)
            }
        }
    }

    pub fn rebuild_all_postings(&mut self) {
        self.tag_postings.clear();
        self.expanded_tag_postings.clear();
        self.token_postings.clear();
        self.pack_postings.clear();
        self.kind_postings.clear();
        self.key_postings.clear();
        self.bpm_bucket_postings.clear();
        self.sample_tokens.clear();
        let all_samples: Vec<SampleMetadata> = self.samples.values().cloned().collect();
        for metadata in &all_samples {
            self.insert_postings(metadata);
        }
    }

    pub fn verify_consistency(&self) -> IndexAuditReport {
        let mut orphaned = 0usize;
        let mut missing = 0usize;
        for (tag_id, posting) in &self.tag_postings {
            for sid in posting {
                match self.samples.get(sid) {
                    Some(sample) if sample.tags.contains(tag_id) => {}
                    _ => orphaned += 1,
                }
            }
        }
        for (sid, sample) in &self.samples {
            for tag_id in &sample.tags {
                let present = self
                    .tag_postings
                    .get(tag_id)
                    .is_some_and(|posting| posting.contains(sid));
                if !present {
                    missing += 1;
                }
            }
        }
        IndexAuditReport {
            sample_count: self.samples.len(),
            unique_tags_indexed: self.tag_postings.len(),
            unique_tokens_indexed: self.token_postings.len(),
            orphaned_posting_entries: orphaned,
            missing_posting_entries: missing,
            healthy: orphaned == 0 && missing == 0,
        }
    }

    pub fn compute_index_digest(&self) -> u64 {
        let mut state = self.taxonomy.compute_digest();
        for (sid, sample) in &self.samples {
            state = fnv1a_64_update(state, &sid.0.to_le_bytes());
            state = fnv1a_64_update(state, sample.title.as_bytes());
            state = fnv1a_64_update(state, sample.kind.as_key().as_bytes());
            state = fnv1a_64_update(state, &sample.duration_ms.to_le_bytes());
            if let Some(bpm) = sample.bpm {
                state = fnv1a_64_update(state, &bpm.to_le_bytes());
            }
            for tag_id in &sample.tags {
                state = fnv1a_64_update(state, &tag_id.0.to_le_bytes());
            }
        }
        state
    }

    pub fn search(&self, query: &SearchQuery) -> IndexResult<SearchResponse> {
        let max_page = self.taxonomy.budget().max_page_size;
        if query.page_size == 0 || query.page_size > max_page {
            return Err(TaxonomyIndexError::InvalidPageSize {
                page_size: query.page_size,
                max_page_size: max_page,
            });
        }
        if let Some((min_ms, max_ms)) = query.duration_range_ms
            && min_ms > max_ms
        {
            return Err(TaxonomyIndexError::InvalidDurationRange { min_ms, max_ms });
        }
        let query_tokens =
            tokenize_query_text(&query.text, self.taxonomy.budget().max_query_tokens);
        let mut plan_steps = Vec::new();
        let base_candidates = self.collect_base_candidates(query, &query_tokens, &mut plan_steps);
        let estimated_candidates = base_candidates.len();
        let matching_all = self.apply_facet_filters(&base_candidates, &query.facet_filters, None);
        plan_steps.push(format!("应用分面过滤后命中 {} 条", matching_all.len()));

        let mut hits = Vec::with_capacity(matching_all.len());
        for sid in &matching_all {
            if let Some(sample) = self.samples.get(sid) {
                hits.push(self.score_sample(sample, query, &query_tokens));
            }
        }
        self.sort_hits(&mut hits, query.sort_by);

        let total_hits = hits.len();
        let offset = query.cursor_offset.min(total_hits);
        let end = offset.saturating_add(query.page_size).min(total_hits);
        let page_hits = hits[offset..end].to_vec();
        let next_offset = if end < total_hits { Some(end) } else { None };

        let facets = self.compute_disjunctive_facets(&base_candidates, &query.facet_filters);

        Ok(SearchResponse {
            hits: page_hits,
            total_hits,
            offset,
            next_offset,
            facets,
            plan: QueryPlan {
                estimated_candidates,
                steps: plan_steps,
            },
        })
    }

    fn insert_postings(&mut self, metadata: &SampleMetadata) {
        let sid = metadata.id;
        self.pack_postings
            .entry(metadata.pack_id)
            .or_default()
            .insert(sid);
        self.kind_postings
            .entry(metadata.kind)
            .or_default()
            .insert(sid);
        if let Some(key) = metadata.key {
            self.key_postings.entry(key).or_default().insert(sid);
        }
        if let Some(bpm) = metadata.bpm {
            self.bpm_bucket_postings
                .entry(bpm / 10)
                .or_default()
                .insert(sid);
        }
        let mut tokens = BTreeSet::new();
        for tok in tokenize_query_text(&metadata.title, 64) {
            tokens.insert(tok);
        }
        for tok in tokenize_query_text(&metadata.relative_path, 64) {
            tokens.insert(tok);
        }
        for kw in &metadata.custom_keywords {
            for tok in tokenize_query_text(kw, 32) {
                tokens.insert(tok);
            }
        }
        for tag_id in &metadata.tags {
            self.tag_postings.entry(*tag_id).or_default().insert(sid);
            self.expanded_tag_postings
                .entry(*tag_id)
                .or_default()
                .insert(sid);
            if let Ok(ancestors) = self.taxonomy.ancestors(*tag_id) {
                for anc_id in ancestors {
                    self.expanded_tag_postings
                        .entry(anc_id)
                        .or_default()
                        .insert(sid);
                }
            }
            if let Some(tag) = self.taxonomy.get_tag(*tag_id) {
                for tok in tokenize_query_text(&tag.slug, 16) {
                    tokens.insert(tok);
                }
                for tok in tokenize_query_text(&tag.label_zh, 16) {
                    tokens.insert(tok);
                }
                for tok in tokenize_query_text(&tag.label_en, 16) {
                    tokens.insert(tok);
                }
                for alias in &tag.aliases {
                    for tok in tokenize_query_text(alias, 16) {
                        tokens.insert(tok);
                    }
                }
            }
        }
        for tok in &tokens {
            self.token_postings
                .entry(tok.clone())
                .or_default()
                .insert(sid);
        }
        self.sample_tokens.insert(sid, tokens);
    }

    fn remove_postings(&mut self, metadata: &SampleMetadata) {
        let sid = metadata.id;
        remove_from_bucket(&mut self.pack_postings, &metadata.pack_id, sid);
        remove_from_bucket(&mut self.kind_postings, &metadata.kind, sid);
        if let Some(key) = metadata.key {
            remove_from_bucket(&mut self.key_postings, &key, sid);
        }
        if let Some(bpm) = metadata.bpm {
            remove_from_bucket(&mut self.bpm_bucket_postings, &(bpm / 10), sid);
        }
        for tag_id in &metadata.tags {
            remove_from_bucket(&mut self.tag_postings, tag_id, sid);
            remove_from_bucket(&mut self.expanded_tag_postings, tag_id, sid);
            if let Ok(ancestors) = self.taxonomy.ancestors(*tag_id) {
                for anc_id in ancestors {
                    remove_from_bucket(&mut self.expanded_tag_postings, &anc_id, sid);
                }
            }
        }
        if let Some(tokens) = self.sample_tokens.remove(&sid) {
            for tok in tokens {
                remove_from_bucket(&mut self.token_postings, &tok, sid);
            }
        }
    }

    fn collect_base_candidates(
        &self,
        query: &SearchQuery,
        query_tokens: &[String],
        plan_steps: &mut Vec<String>,
    ) -> BTreeSet<SampleId> {
        let mut seed_sets: Vec<BTreeSet<SampleId>> = Vec::new();
        if !query.packs.is_empty() {
            let set = union_postings(&self.pack_postings, query.packs.iter());
            plan_steps.push(format!("素材包倒排初筛：{} 条", set.len()));
            seed_sets.push(set);
        }
        if !query.kinds.is_empty() {
            let set = union_postings(&self.kind_postings, query.kinds.iter());
            plan_steps.push(format!("素材形态倒排初筛：{} 条", set.len()));
            seed_sets.push(set);
        }
        if let Some(key_filter) = query.key_filter {
            let mut keys = BTreeSet::new();
            keys.insert(key_filter);
            if query.include_compatible_keys {
                for candidate_key in self.key_postings.keys() {
                    if key_filter.is_compatible_with(*candidate_key) {
                        keys.insert(*candidate_key);
                    }
                }
            }
            let set = union_postings(&self.key_postings, keys.iter());
            plan_steps.push(format!("调性倒排初筛：{} 条", set.len()));
            seed_sets.push(set);
        }
        if !query_tokens.is_empty() {
            for tok in query_tokens {
                let mut matched = BTreeSet::new();
                for (indexed_tok, posting) in &self.token_postings {
                    if indexed_tok.starts_with(tok) {
                        matched.extend(posting.iter().copied());
                    }
                }
                plan_steps.push(format!("词元 '{}' 前缀匹配：{} 条", tok, matched.len()));
                seed_sets.push(matched);
            }
        }
        let mut candidates = if seed_sets.is_empty() {
            plan_steps.push(format!("全量候选集：{} 条", self.samples.len()));
            self.samples.keys().copied().collect()
        } else {
            seed_sets.sort_by_key(|s| s.len());
            let mut acc = seed_sets.remove(0);
            for set in seed_sets {
                acc = acc.intersection(&set).copied().collect();
                if acc.is_empty() {
                    break;
                }
            }
            acc
        };
        candidates.retain(|sid| {
            let Some(sample) = self.samples.get(sid) else {
                return false;
            };
            if query.favorites_only && !sample.favorite {
                return false;
            }
            if sample.rating_stars < query.min_rating {
                return false;
            }
            if let Some((min_ms, max_ms)) = query.duration_range_ms
                && (sample.duration_ms < min_ms || sample.duration_ms > max_ms)
            {
                return false;
            }
            if let Some(tempo_range) = query.tempo_range {
                match sample.bpm {
                    Some(bpm) => {
                        if tempo_range.match_bpm(bpm, query.allow_half_double_bpm)
                            == BpmMatchMode::None
                        {
                            return false;
                        }
                    }
                    None => return false,
                }
            }
            true
        });
        candidates
    }

    fn apply_facet_filters(
        &self,
        base: &BTreeSet<SampleId>,
        filters: &[FacetFilter],
        skip_facet: Option<FacetId>,
    ) -> BTreeSet<SampleId> {
        let mut current = base.clone();
        for filter in filters {
            if skip_facet == Some(filter.facet_id) {
                continue;
            }
            let posting_map = if filter.include_descendants {
                &self.expanded_tag_postings
            } else {
                &self.tag_postings
            };
            if !filter.selected_tags.is_empty() {
                match filter.logic {
                    FilterLogic::Or => {
                        let mut matched = BTreeSet::new();
                        for tag_id in &filter.selected_tags {
                            let canonical =
                                self.taxonomy.resolve_canonical(*tag_id).unwrap_or(*tag_id);
                            if let Some(posting) = posting_map.get(&canonical) {
                                matched.extend(posting.iter().copied());
                            }
                        }
                        current = current.intersection(&matched).copied().collect();
                    }
                    FilterLogic::And => {
                        for tag_id in &filter.selected_tags {
                            let canonical =
                                self.taxonomy.resolve_canonical(*tag_id).unwrap_or(*tag_id);
                            match posting_map.get(&canonical) {
                                Some(posting) => {
                                    current = current.intersection(posting).copied().collect();
                                }
                                None => {
                                    current.clear();
                                    return current;
                                }
                            }
                        }
                    }
                }
            }
            for excluded_id in &filter.excluded_tags {
                let canonical = self
                    .taxonomy
                    .resolve_canonical(*excluded_id)
                    .unwrap_or(*excluded_id);
                if let Some(posting) = posting_map.get(&canonical) {
                    current.retain(|sid| !posting.contains(sid));
                }
            }
            if current.is_empty() {
                break;
            }
        }
        current
    }

    fn compute_disjunctive_facets(
        &self,
        base: &BTreeSet<SampleId>,
        filters: &[FacetFilter],
    ) -> Vec<FacetDrilldownGroup> {
        let mut selected_lookup: BTreeMap<FacetId, BTreeSet<TagId>> = BTreeMap::new();
        for filter in filters {
            let entry = selected_lookup.entry(filter.facet_id).or_default();
            for tag_id in &filter.selected_tags {
                let canonical = self.taxonomy.resolve_canonical(*tag_id).unwrap_or(*tag_id);
                entry.insert(canonical);
            }
        }
        let mut groups = Vec::new();
        for spec in self.taxonomy.facets_sorted() {
            let skip = if spec.multi_select {
                Some(spec.id)
            } else {
                None
            };
            let facet_candidates = self.apply_facet_filters(base, filters, skip);
            let mut counts: BTreeMap<TagId, usize> = BTreeMap::new();
            for sid in &facet_candidates {
                if let Some(sample) = self.samples.get(sid) {
                    let mut counted_for_sample = BTreeSet::new();
                    for tag_id in &sample.tags {
                        if let Some(node) = self.taxonomy.get_tag(*tag_id)
                            && node.facet_id == spec.id
                        {
                            counted_for_sample.insert(*tag_id);
                            if spec.hierarchical
                                && let Ok(ancestors) = self.taxonomy.ancestors(*tag_id)
                            {
                                for anc_id in ancestors {
                                    counted_for_sample.insert(anc_id);
                                }
                            }
                        }
                    }
                    for tag_id in counted_for_sample {
                        *counts.entry(tag_id).or_insert(0) += 1;
                    }
                }
            }
            let selected_set = selected_lookup.get(&spec.id);
            let mut buckets = Vec::new();
            for (tag_id, count) in counts {
                if let Some(node) = self.taxonomy.get_tag(tag_id) {
                    buckets.push(FacetBucketCount {
                        tag_id,
                        slug: node.slug.clone(),
                        label_zh: node.label_zh.clone(),
                        count,
                        is_selected: selected_set.is_some_and(|s| s.contains(&tag_id)),
                    });
                }
            }
            buckets.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.slug.cmp(&b.slug)));
            if !buckets.is_empty() {
                groups.push(FacetDrilldownGroup {
                    facet_id: spec.id,
                    dimension: spec.dimension,
                    display_name: spec.display_name.clone(),
                    buckets,
                    total_matching: facet_candidates.len(),
                });
            }
        }
        groups
    }

    fn score_sample(
        &self,
        sample: &SampleMetadata,
        query: &SearchQuery,
        query_tokens: &[String],
    ) -> SearchHit {
        let mut score = 0u32;
        let mut matched_tokens = Vec::new();
        let title_lower = sample.title.to_lowercase();
        for tok in query_tokens {
            let mut hit = false;
            if title_lower.contains(tok) {
                score += if title_lower == *tok { 40 } else { 22 };
                hit = true;
            } else if self
                .sample_tokens
                .get(&sample.id)
                .is_some_and(|set| set.iter().any(|t| t.starts_with(tok)))
            {
                score += 12;
                hit = true;
            }
            if hit {
                matched_tokens.push(tok.clone());
            }
        }
        let mut matched_tags = Vec::new();
        for filter in &query.facet_filters {
            for tag_id in &filter.selected_tags {
                let canonical = self.taxonomy.resolve_canonical(*tag_id).unwrap_or(*tag_id);
                if sample.tags.contains(&canonical) {
                    score += 18;
                    matched_tags.push(canonical);
                } else if filter.include_descendants
                    && let Ok(desc) = self.taxonomy.descendants(canonical)
                    && sample.tags.iter().any(|t| desc.contains(t))
                {
                    score += 10;
                    matched_tags.push(canonical);
                }
            }
        }
        let mut key_compatibility_bonus = 0u16;
        if let (Some(filter_key), Some(sample_key)) = (query.key_filter, sample.key) {
            if filter_key == sample_key {
                key_compatibility_bonus = 20;
            } else if query.include_compatible_keys && filter_key.is_compatible_with(sample_key) {
                key_compatibility_bonus = 10;
            }
            score += u32::from(key_compatibility_bonus);
        }
        let bpm_match_mode = match (query.tempo_range, sample.bpm) {
            (Some(range), Some(bpm)) => {
                let mode = range.match_bpm(bpm, query.allow_half_double_bpm);
                match mode {
                    BpmMatchMode::ExactRange => score += 15,
                    BpmMatchMode::HalfTime | BpmMatchMode::DoubleTime => score += 8,
                    BpmMatchMode::None => {}
                }
                mode
            }
            _ => BpmMatchMode::None,
        };
        if sample.favorite {
            score += 5;
        }
        score += u32::from(sample.rating_stars) * 2;
        SearchHit {
            sample_id: sample.id,
            score,
            matched_tags,
            matched_tokens,
            key_compatibility_bonus,
            bpm_match_mode,
        }
    }

    fn sort_hits(&self, hits: &mut [SearchHit], sort_by: SortOrder) {
        hits.sort_by(|a, b| {
            let sa = self.samples.get(&a.sample_id);
            let sb = self.samples.get(&b.sample_id);
            let primary = match sort_by {
                SortOrder::Relevance => b.score.cmp(&a.score),
                SortOrder::TitleAsc => match (sa, sb) {
                    (Some(x), Some(y)) => x.title.to_lowercase().cmp(&y.title.to_lowercase()),
                    _ => std::cmp::Ordering::Equal,
                },
                SortOrder::TitleDesc => match (sa, sb) {
                    (Some(x), Some(y)) => y.title.to_lowercase().cmp(&x.title.to_lowercase()),
                    _ => std::cmp::Ordering::Equal,
                },
                SortOrder::BpmAsc => match (sa, sb) {
                    (Some(x), Some(y)) => x.bpm.unwrap_or(u16::MAX).cmp(&y.bpm.unwrap_or(u16::MAX)),
                    _ => std::cmp::Ordering::Equal,
                },
                SortOrder::BpmDesc => match (sa, sb) {
                    (Some(x), Some(y)) => y.bpm.unwrap_or(0).cmp(&x.bpm.unwrap_or(0)),
                    _ => std::cmp::Ordering::Equal,
                },
                SortOrder::DurationAsc => match (sa, sb) {
                    (Some(x), Some(y)) => x.duration_ms.cmp(&y.duration_ms),
                    _ => std::cmp::Ordering::Equal,
                },
                SortOrder::DurationDesc => match (sa, sb) {
                    (Some(x), Some(y)) => y.duration_ms.cmp(&x.duration_ms),
                    _ => std::cmp::Ordering::Equal,
                },
                SortOrder::RatingDesc => match (sa, sb) {
                    (Some(x), Some(y)) => y.rating_stars.cmp(&x.rating_stars),
                    _ => std::cmp::Ordering::Equal,
                },
                SortOrder::RecentlyAdded => match (sa, sb) {
                    (Some(x), Some(y)) => y.created_epoch_sec.cmp(&x.created_epoch_sec),
                    _ => std::cmp::Ordering::Equal,
                },
            };
            primary.then_with(|| a.sample_id.0.cmp(&b.sample_id.0))
        });
    }
}

fn remove_from_bucket<K: Ord>(
    map: &mut BTreeMap<K, BTreeSet<SampleId>>,
    key: &K,
    sample_id: SampleId,
) {
    if let Some(bucket) = map.get_mut(key) {
        bucket.remove(&sample_id);
        if bucket.is_empty() {
            map.remove(key);
        }
    }
}

fn union_postings<'a, K: Ord + 'a>(
    map: &BTreeMap<K, BTreeSet<SampleId>>,
    keys: impl Iterator<Item = &'a K>,
) -> BTreeSet<SampleId> {
    let mut acc = BTreeSet::new();
    for key in keys {
        if let Some(posting) = map.get(key) {
            acc.extend(posting.iter().copied());
        }
    }
    acc
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmartCollection {
    pub id: u32,
    pub name: String,
    pub query: SearchQuery,
    pub pinned: bool,
    pub max_preview_items: usize,
}

#[derive(Debug, Clone)]
pub struct SmartCollectionRegistry {
    max_collections: usize,
    collections: BTreeMap<u32, SmartCollection>,
}

impl SmartCollectionRegistry {
    pub fn new(max_collections: usize) -> Self {
        Self {
            max_collections,
            collections: BTreeMap::new(),
        }
    }

    pub fn register(&mut self, collection: SmartCollection) -> IndexResult<()> {
        if self.collections.len() >= self.max_collections {
            return Err(TaxonomyIndexError::BudgetExceeded {
                resource: "smart_collections",
                limit: self.max_collections,
                actual: self.collections.len() + 1,
            });
        }
        if collection.name.trim().is_empty() {
            return Err(TaxonomyIndexError::EmptyIdentifier {
                field: "collection.name",
            });
        }
        if self.collections.contains_key(&collection.id) {
            return Err(TaxonomyIndexError::DuplicateCollectionId {
                collection_id: collection.id,
            });
        }
        self.collections.insert(collection.id, collection);
        Ok(())
    }

    pub fn get(&self, id: u32) -> Option<&SmartCollection> {
        self.collections.get(&id)
    }

    pub fn remove(&mut self, id: u32) -> IndexResult<SmartCollection> {
        self.collections
            .remove(&id)
            .ok_or(TaxonomyIndexError::CollectionNotFound { collection_id: id })
    }

    pub fn list_ordered(&self) -> Vec<&SmartCollection> {
        let mut items: Vec<&SmartCollection> = self.collections.values().collect();
        items.sort_by(|a, b| b.pinned.cmp(&a.pinned).then_with(|| a.name.cmp(&b.name)));
        items
    }

    pub fn evaluate(&self, id: u32, index: &FacetedIndex) -> IndexResult<SearchResponse> {
        let collection = self
            .collections
            .get(&id)
            .ok_or(TaxonomyIndexError::CollectionNotFound { collection_id: id })?;
        let mut query = collection.query.clone();
        if collection.max_preview_items > 0 {
            query.page_size = collection
                .max_preview_items
                .min(index.taxonomy().budget().max_page_size);
        }
        index.search(&query)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MigrationAction {
    RedirectTag {
        from_tag: TagId,
        to_tag: TagId,
    },
    AddAlias {
        tag_id: TagId,
        alias: String,
    },
    ReparentTag {
        tag_id: TagId,
        new_parent: Option<TagId>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrationReport {
    pub actions_applied: usize,
    pub samples_rewritten: usize,
    pub warnings: Vec<String>,
}

pub fn apply_taxonomy_migration(
    index: &mut FacetedIndex,
    actions: &[MigrationAction],
) -> IndexResult<MigrationReport> {
    let mut actions_applied = 0usize;
    let mut redirect_map: BTreeMap<TagId, TagId> = BTreeMap::new();
    let mut warnings = Vec::new();
    for action in actions {
        match action {
            MigrationAction::RedirectTag { from_tag, to_tag } => {
                index.taxonomy.deprecate_tag(*from_tag, *to_tag)?;
                redirect_map.insert(*from_tag, *to_tag);
                actions_applied += 1;
            }
            MigrationAction::AddAlias { tag_id, alias } => {
                index.taxonomy.add_alias(*tag_id, alias)?;
                actions_applied += 1;
            }
            MigrationAction::ReparentTag { tag_id, new_parent } => {
                index.taxonomy.reparent_tag(*tag_id, *new_parent)?;
                actions_applied += 1;
            }
        }
    }
    let mut samples_rewritten = 0usize;
    if !redirect_map.is_empty() {
        let sample_ids: Vec<SampleId> = index.samples.keys().copied().collect();
        for sid in sample_ids {
            if let Some(sample) = index.samples.get_mut(&sid) {
                let mut changed = false;
                let mut updated_tags = BTreeSet::new();
                for tag_id in &sample.tags {
                    if let Ok(resolved) = index.taxonomy.resolve_canonical(*tag_id) {
                        if resolved != *tag_id {
                            changed = true;
                        }
                        updated_tags.insert(resolved);
                    } else {
                        warnings.push(format!(
                            "采样素材 {} 保留了无法解析的标签 {}",
                            sid.0, tag_id.0
                        ));
                        updated_tags.insert(*tag_id);
                    }
                }
                if changed {
                    sample.tags = updated_tags;
                    samples_rewritten += 1;
                }
            }
        }
    }
    index.rebuild_all_postings();
    Ok(MigrationReport {
        actions_applied,
        samples_rewritten,
        warnings,
    })
}

#[cfg(test)]
mod tests;
