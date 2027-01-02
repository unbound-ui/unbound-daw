use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

fn fnv1a_offset() -> u64 {
    0xcbf2_9ce4_8422_2325
}

fn fnv1a_prime() -> u64 {
    0x0100_0000_01b3
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    let prime = fnv1a_prime();
    for b in bytes {
        hash ^= u64::from(*b);
        hash = hash.wrapping_mul(prime);
    }
    hash
}

fn fnv1a_update_u64(hash: u64, value: u64) -> u64 {
    fnv1a_update(hash, &value.to_le_bytes())
}

fn fnv1a_update_u32(hash: u64, value: u32) -> u64 {
    fnv1a_update(hash, &value.to_le_bytes())
}

fn fnv1a_update_str(hash: u64, text: &str) -> u64 {
    let h = fnv1a_update_u64(hash, text.len() as u64);
    fnv1a_update(h, text.as_bytes())
}

fn fnv1a_update_bool(hash: u64, flag: bool) -> u64 {
    let byte = if flag { 1u8 } else { 0u8 };
    fnv1a_update(hash, &[byte])
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TemplateWizardError {
    EmptyIdentifier(String),
    InvalidIdentifier(String),
    DuplicateTag(String),
    TagNotFound(String),
    DuplicateAlias(String),
    TagHierarchyCycle(String),
    DeprecatedTagTargetInvalid(String),
    DuplicateTemplate(String),
    TemplateNotFound(String),
    ReadOnlyTemplate(String),
    InvalidProjectDefaults(String),
    InvalidPreviewAsset(String),
    PreviewNotFound(String),
    InvalidFilterRange(String),
    InvalidPagination(String),
    SnapshotChecksumMismatch { expected: u64, actual: u64 },
    SnapshotVersionMismatch { expected: u32, actual: u32 },
    IndexIntegrityFailure(String),
}

impl TemplateWizardError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::EmptyIdentifier(field) => format!("标识字段不能为空：{}", field),
            Self::InvalidIdentifier(detail) => format!("标识格式无效：{}", detail),
            Self::DuplicateTag(tag) => format!("标签已存在，禁止重复注册：{}", tag),
            Self::TagNotFound(tag) => format!("未找到指定标签：{}", tag),
            Self::DuplicateAlias(alias) => format!("标签别名已被占用：{}", alias),
            Self::TagHierarchyCycle(tag) => format!("标签层级存在循环引用：{}", tag),
            Self::DeprecatedTagTargetInvalid(detail) => {
                format!("已弃用标签的替换目标无效：{}", detail)
            }
            Self::DuplicateTemplate(id) => format!("工程模板已存在，禁止重复注册：{}", id),
            Self::TemplateNotFound(id) => format!("未找到指定工程模板：{}", id),
            Self::ReadOnlyTemplate(id) => format!("只读工程模板不允许修改或删除：{}", id),
            Self::InvalidProjectDefaults(detail) => format!("工程默认参数无效：{}", detail),
            Self::InvalidPreviewAsset(detail) => format!("预览资源校验失败：{}", detail),
            Self::PreviewNotFound(detail) => format!("未找到指定预览资源：{}", detail),
            Self::InvalidFilterRange(detail) => format!("过滤范围无效：{}", detail),
            Self::InvalidPagination(detail) => format!("分页参数无效：{}", detail),
            Self::SnapshotChecksumMismatch { expected, actual } => format!(
                "索引快照校验和不匹配：期望 {:#018x}，实际 {:#018x}",
                expected, actual
            ),
            Self::SnapshotVersionMismatch { expected, actual } => {
                format!("索引快照架构版本不匹配：期望 {}，实际 {}", expected, actual)
            }
            Self::IndexIntegrityFailure(detail) => format!("索引完整性校验失败：{}", detail),
        }
    }
}

impl fmt::Display for TemplateWizardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for TemplateWizardError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TemplateOrigin {
    Factory,
    User,
    Community,
    Enterprise,
    Imported,
}

impl TemplateOrigin {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Factory => "出厂内置",
            Self::User => "用户自建",
            Self::Community => "社区共享",
            Self::Enterprise => "企业规范",
            Self::Imported => "外部导入",
        }
    }

    fn code(self) -> u8 {
        match self {
            Self::Factory => 1,
            Self::User => 2,
            Self::Community => 3,
            Self::Enterprise => 4,
            Self::Imported => 5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TemplateCategory {
    Empty,
    Pop,
    Rock,
    Electronic,
    HipHop,
    Jazz,
    Orchestral,
    Podcast,
    FilmScoring,
    Mastering,
    LiveRecording,
    SoundDesign,
}

impl TemplateCategory {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Empty => "空白工程",
            Self::Pop => "流行音乐",
            Self::Rock => "摇滚音乐",
            Self::Electronic => "电子音乐",
            Self::HipHop => "说唱嘻哈",
            Self::Jazz => "爵士音乐",
            Self::Orchestral => "管弦乐",
            Self::Podcast => "播客对谈",
            Self::FilmScoring => "影视配乐",
            Self::Mastering => "母带处理",
            Self::LiveRecording => "现场录音",
            Self::SoundDesign => "声音设计",
        }
    }

    fn code(self) -> u8 {
        match self {
            Self::Empty => 1,
            Self::Pop => 2,
            Self::Rock => 3,
            Self::Electronic => 4,
            Self::HipHop => 5,
            Self::Jazz => 6,
            Self::Orchestral => 7,
            Self::Podcast => 8,
            Self::FilmScoring => 9,
            Self::Mastering => 10,
            Self::LiveRecording => 11,
            Self::SoundDesign => 12,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DifficultyLevel {
    Beginner,
    Intermediate,
    Advanced,
    Expert,
}

impl DifficultyLevel {
    pub fn rank(self) -> u8 {
        match self {
            Self::Beginner => 1,
            Self::Intermediate => 2,
            Self::Advanced => 3,
            Self::Expert => 4,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Beginner => "入门",
            Self::Intermediate => "进阶",
            Self::Advanced => "专业",
            Self::Expert => "专家",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TagNamespace {
    Genre,
    Mood,
    Instrumentation,
    Workflow,
    Format,
    TempoFeel,
    Custom,
}

impl TagNamespace {
    pub fn prefix(self) -> &'static str {
        match self {
            Self::Genre => "genre",
            Self::Mood => "mood",
            Self::Instrumentation => "inst",
            Self::Workflow => "workflow",
            Self::Format => "format",
            Self::TempoFeel => "feel",
            Self::Custom => "custom",
        }
    }

    fn code(self) -> u8 {
        match self {
            Self::Genre => 1,
            Self::Mood => 2,
            Self::Instrumentation => 3,
            Self::Workflow => 4,
            Self::Format => 5,
            Self::TempoFeel => 6,
            Self::Custom => 7,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagDefinition {
    pub key: String,
    pub namespace: TagNamespace,
    pub display_name: String,
    pub aliases: BTreeSet<String>,
    pub parent_key: Option<String>,
    pub deprecated: bool,
    pub replacement_key: Option<String>,
}

impl TagDefinition {
    pub fn new(
        namespace: TagNamespace,
        slug: &str,
        display_name: &str,
    ) -> Result<Self, TemplateWizardError> {
        let normalized_slug = normalize_slug(slug);
        if normalized_slug.is_empty() {
            return Err(TemplateWizardError::EmptyIdentifier(
                "标签短标识".to_string(),
            ));
        }
        let title = display_name.trim();
        if title.is_empty() {
            return Err(TemplateWizardError::EmptyIdentifier(
                "标签显示名称".to_string(),
            ));
        }
        let key = format!("{}:{}", namespace.prefix(), normalized_slug);
        Ok(Self {
            key,
            namespace,
            display_name: title.to_string(),
            aliases: BTreeSet::new(),
            parent_key: None,
            deprecated: false,
            replacement_key: None,
        })
    }

    pub fn with_alias(mut self, alias: &str) -> Result<Self, TemplateWizardError> {
        let normalized = normalize_slug(alias);
        if normalized.is_empty() {
            return Err(TemplateWizardError::EmptyIdentifier("标签别名".to_string()));
        }
        self.aliases.insert(normalized);
        Ok(self)
    }

    pub fn with_parent(mut self, parent_key: &str) -> Result<Self, TemplateWizardError> {
        let normalized = normalize_tag_key(parent_key)?;
        self.parent_key = Some(normalized);
        Ok(self)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProjectDefaults {
    pub sample_rate_hz: u32,
    pub bit_depth: u16,
    pub tempo_bpm_x100: u32,
    pub time_sig_num: u8,
    pub time_sig_den: u8,
    pub audio_track_count: u32,
    pub midi_track_count: u32,
    pub bus_count: u32,
    pub estimated_memory_mb: u32,
    pub duration_seconds_hint: u32,
}

impl ProjectDefaults {
    pub fn total_track_count(&self) -> u32 {
        self.audio_track_count
            .saturating_add(self.midi_track_count)
            .saturating_add(self.bus_count)
    }

    pub fn validate(&self) -> Result<(), TemplateWizardError> {
        let valid_sr = matches!(
            self.sample_rate_hz,
            44_100 | 48_000 | 88_200 | 96_000 | 176_400 | 192_000
        );
        if !valid_sr {
            return Err(TemplateWizardError::InvalidProjectDefaults(format!(
                "不支持的采样率 {} Hz",
                self.sample_rate_hz
            )));
        }
        if !matches!(self.bit_depth, 16 | 24 | 32) {
            return Err(TemplateWizardError::InvalidProjectDefaults(format!(
                "不支持的位深度 {} bit",
                self.bit_depth
            )));
        }
        if self.tempo_bpm_x100 < 2_000 || self.tempo_bpm_x100 > 99_900 {
            return Err(TemplateWizardError::InvalidProjectDefaults(format!(
                "速度超出允许范围（20.00 至 999.00 BPM）：{}",
                self.tempo_bpm_x100
            )));
        }
        if self.time_sig_num == 0 || self.time_sig_num > 32 {
            return Err(TemplateWizardError::InvalidProjectDefaults(format!(
                "拍号分子无效：{}",
                self.time_sig_num
            )));
        }
        if !matches!(self.time_sig_den, 1 | 2 | 4 | 8 | 16 | 32) {
            return Err(TemplateWizardError::InvalidProjectDefaults(format!(
                "拍号分母必须为 2 的幂（1 至 32）：{}",
                self.time_sig_den
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PreviewAssetKind {
    AudioLoop,
    WaveformPeaks,
    ThumbnailImage,
    TrackLayoutSummary,
    MixerSnapshot,
}

impl PreviewAssetKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AudioLoop => "试听音频片段",
            Self::WaveformPeaks => "波形峰值预览",
            Self::ThumbnailImage => "工程缩略图",
            Self::TrackLayoutSummary => "轨道布局摘要",
            Self::MixerSnapshot => "调音台快照",
        }
    }

    fn code(self) -> u8 {
        match self {
            Self::AudioLoop => 1,
            Self::WaveformPeaks => 2,
            Self::ThumbnailImage => 3,
            Self::TrackLayoutSummary => 4,
            Self::MixerSnapshot => 5,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewAsset {
    pub asset_id: String,
    pub kind: PreviewAssetKind,
    pub relative_path: String,
    pub duration_ms: u32,
    pub byte_size: u64,
    pub fnv1a_checksum: u64,
    pub peak_bins: Vec<u16>,
    pub available: bool,
}

impl PreviewAsset {
    pub fn validate(&self) -> Result<(), TemplateWizardError> {
        if self.asset_id.trim().is_empty() {
            return Err(TemplateWizardError::InvalidPreviewAsset(
                "预览资源编号不能为空".to_string(),
            ));
        }
        let path = self.relative_path.trim();
        if path.is_empty() {
            return Err(TemplateWizardError::InvalidPreviewAsset(
                "预览资源相对路径不能为空".to_string(),
            ));
        }
        if path.starts_with('/') || path.starts_with('\\') || path.contains("..") {
            return Err(TemplateWizardError::InvalidPreviewAsset(format!(
                "预览资源路径必须为安全的相对路径：{}",
                path
            )));
        }
        if self.byte_size == 0 {
            return Err(TemplateWizardError::InvalidPreviewAsset(format!(
                "预览资源字节数必须大于 0：{}",
                self.asset_id
            )));
        }
        if self.kind == PreviewAssetKind::AudioLoop && self.duration_ms == 0 {
            return Err(TemplateWizardError::InvalidPreviewAsset(format!(
                "试听音频时长必须大于 0 毫秒：{}",
                self.asset_id
            )));
        }
        if self.kind == PreviewAssetKind::WaveformPeaks && self.peak_bins.is_empty() {
            return Err(TemplateWizardError::InvalidPreviewAsset(format!(
                "波形峰值预览必须包含至少一个采样桶：{}",
                self.asset_id
            )));
        }
        for bin in &self.peak_bins {
            if *bin > 10_000 {
                return Err(TemplateWizardError::InvalidPreviewAsset(format!(
                    "波形峰值桶超出归一化范围（0 至 10000）：{}",
                    bin
                )));
            }
        }
        Ok(())
    }

    pub fn compute_fingerprint(&self) -> u64 {
        let mut h = fnv1a_offset();
        h = fnv1a_update_str(h, &self.asset_id);
        h = fnv1a_update(h, &[self.kind.code()]);
        h = fnv1a_update_str(h, &self.relative_path);
        h = fnv1a_update_u32(h, self.duration_ms);
        h = fnv1a_update_u64(h, self.byte_size);
        h = fnv1a_update_u64(h, self.fnv1a_checksum);
        h = fnv1a_update_u64(h, self.peak_bins.len() as u64);
        for bin in &self.peak_bins {
            h = fnv1a_update(h, &bin.to_le_bytes());
        }
        fnv1a_update_bool(h, self.available)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateRecord {
    pub template_id: String,
    pub title: String,
    pub subtitle: String,
    pub description: String,
    pub origin: TemplateOrigin,
    pub category: TemplateCategory,
    pub difficulty: DifficultyLevel,
    pub author: String,
    pub schema_version: u32,
    pub created_ts_ms: u64,
    pub updated_ts_ms: u64,
    pub defaults: ProjectDefaults,
    pub tags: BTreeSet<String>,
    pub required_plugins: BTreeSet<String>,
    pub previews: BTreeMap<String, PreviewAsset>,
    pub usage_count: u64,
    pub last_used_ts_ms: u64,
    pub favorite: bool,
    pub pinned: bool,
    pub read_only: bool,
    pub missing_dependencies: BTreeSet<String>,
}

impl TemplateRecord {
    pub fn validate(&self) -> Result<(), TemplateWizardError> {
        validate_template_id(&self.template_id)?;
        if self.title.trim().is_empty() {
            return Err(TemplateWizardError::EmptyIdentifier("模板标题".to_string()));
        }
        if self.schema_version == 0 {
            return Err(TemplateWizardError::InvalidIdentifier(
                "模板架构版本必须大于 0".to_string(),
            ));
        }
        self.defaults.validate()?;
        for asset in self.previews.values() {
            asset.validate()?;
        }
        Ok(())
    }

    pub fn has_preview_kind(&self, kind: PreviewAssetKind) -> bool {
        self.previews
            .values()
            .any(|asset| asset.kind == kind && asset.available)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FavoriteFilter {
    All,
    OnlyFavorites,
    ExcludeFavorites,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortOrder {
    Relevance,
    MostUsed,
    RecentlyUsed,
    RecentlyUpdated,
    TitleAsc,
    TrackCountAsc,
    TrackCountDesc,
    TempoAsc,
    TempoDesc,
    DifficultyAsc,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NumericRange<T> {
    pub min: Option<T>,
    pub max: Option<T>,
}

impl<T: Copy + Ord> NumericRange<T> {
    pub fn unbounded() -> Self {
        Self {
            min: None,
            max: None,
        }
    }

    pub fn new(min: Option<T>, max: Option<T>) -> Self {
        Self { min, max }
    }

    pub fn validate(&self, field_zh: &str) -> Result<(), TemplateWizardError> {
        if let (Some(lo), Some(hi)) = (self.min, self.max)
            && lo > hi
        {
            return Err(TemplateWizardError::InvalidFilterRange(format!(
                "{}下限不能大于上限",
                field_zh
            )));
        }
        Ok(())
    }

    pub fn contains(&self, value: T) -> bool {
        if let Some(lo) = self.min
            && value < lo
        {
            return false;
        }
        if let Some(hi) = self.max
            && value > hi
        {
            return false;
        }
        true
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateFilterQuery {
    pub text_query: Option<String>,
    pub required_tags: BTreeSet<String>,
    pub any_tags: BTreeSet<String>,
    pub excluded_tags: BTreeSet<String>,
    pub expand_hierarchy: bool,
    pub categories: BTreeSet<TemplateCategory>,
    pub origins: BTreeSet<TemplateOrigin>,
    pub difficulties: BTreeSet<DifficultyLevel>,
    pub tempo_bpm_x100_range: NumericRange<u32>,
    pub track_count_range: NumericRange<u32>,
    pub sample_rates: BTreeSet<u32>,
    pub favorite_filter: FavoriteFilter,
    pub only_pinned: bool,
    pub require_preview_kind: Option<PreviewAssetKind>,
    pub hide_missing_dependencies: bool,
    pub sort_order: SortOrder,
    pub offset: usize,
    pub limit: usize,
}

impl Default for TemplateFilterQuery {
    fn default() -> Self {
        Self {
            text_query: None,
            required_tags: BTreeSet::new(),
            any_tags: BTreeSet::new(),
            excluded_tags: BTreeSet::new(),
            expand_hierarchy: true,
            categories: BTreeSet::new(),
            origins: BTreeSet::new(),
            difficulties: BTreeSet::new(),
            tempo_bpm_x100_range: NumericRange::unbounded(),
            track_count_range: NumericRange::unbounded(),
            sample_rates: BTreeSet::new(),
            favorite_filter: FavoriteFilter::All,
            only_pinned: false,
            require_preview_kind: None,
            hide_missing_dependencies: false,
            sort_order: SortOrder::Relevance,
            offset: 0,
            limit: 50,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchMatchItem {
    pub template_id: String,
    pub score: u64,
    pub matched_tags: BTreeSet<String>,
    pub matched_tokens: BTreeSet<String>,
    pub has_audio_preview: bool,
    pub has_waveform_preview: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FacetCounts {
    pub by_tag: BTreeMap<String, usize>,
    pub by_category: BTreeMap<TemplateCategory, usize>,
    pub by_origin: BTreeMap<TemplateOrigin, usize>,
    pub by_difficulty: BTreeMap<DifficultyLevel, usize>,
    pub by_sample_rate: BTreeMap<u32, usize>,
    pub favorites_count: usize,
    pub pinned_count: usize,
    pub with_audio_preview_count: usize,
    pub with_missing_deps_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilterResult {
    pub total_matched: usize,
    pub items: Vec<SearchMatchItem>,
    pub facets: FacetCounts,
    pub resolved_required_tags: BTreeSet<String>,
    pub resolved_any_tags: BTreeSet<String>,
    pub resolved_excluded_tags: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewIndexEntry {
    pub template_id: String,
    pub asset_id: String,
    pub kind: PreviewAssetKind,
    pub relative_path: String,
    pub duration_ms: u32,
    pub byte_size: u64,
    pub fnv1a_checksum: u64,
    pub available: bool,
    pub waveform_bin_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewQuery {
    pub kind: Option<PreviewAssetKind>,
    pub only_available: bool,
    pub max_duration_ms: Option<u32>,
    pub max_byte_size: Option<u64>,
}

impl Default for PreviewQuery {
    fn default() -> Self {
        Self {
            kind: None,
            only_available: true,
            max_duration_ms: None,
            max_byte_size: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewIndexSummary {
    pub templates_with_preview: usize,
    pub total_assets: usize,
    pub available_assets: usize,
    pub unavailable_assets: usize,
    pub total_bytes: u64,
    pub fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditReport {
    pub total_tags: usize,
    pub total_templates: usize,
    pub total_preview_entries: usize,
    pub dangling_tag_refs: Vec<(String, String)>,
    pub deprecated_tag_refs: Vec<(String, String)>,
    pub templates_without_preview: Vec<String>,
    pub unavailable_previews: Vec<(String, String)>,
    pub index_mismatches: Vec<String>,
    pub health_score_bps: u32,
    pub state_checksum: u64,
}

impl AuditReport {
    pub fn is_healthy(&self) -> bool {
        self.dangling_tag_refs.is_empty()
            && self.deprecated_tag_refs.is_empty()
            && self.index_mismatches.is_empty()
            && self.unavailable_previews.is_empty()
    }

    pub fn render_summary_zh(&self) -> String {
        format!(
            "模板向导索引审计：标签 {} 个，模板 {} 个，预览条目 {} 个，悬空标签引用 {} 项，已弃用标签引用 {} 项，缺失预览模板 {} 个，不可用预览 {} 项，索引不一致 {} 项，健康评分 {} bps，校验和 {:#018x}",
            self.total_tags,
            self.total_templates,
            self.total_preview_entries,
            self.dangling_tag_refs.len(),
            self.deprecated_tag_refs.len(),
            self.templates_without_preview.len(),
            self.unavailable_previews.len(),
            self.index_mismatches.len(),
            self.health_score_bps,
            self.state_checksum
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexSnapshot {
    pub schema_version: u32,
    pub revision: u64,
    pub tags: BTreeMap<String, TagDefinition>,
    pub templates: BTreeMap<String, TemplateRecord>,
    pub recent_history: Vec<(String, u64)>,
    pub checksum: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotDiff {
    pub added_tags: BTreeSet<String>,
    pub removed_tags: BTreeSet<String>,
    pub added_templates: BTreeSet<String>,
    pub removed_templates: BTreeSet<String>,
    pub modified_templates: BTreeSet<String>,
}

impl SnapshotDiff {
    pub fn is_empty(&self) -> bool {
        self.added_tags.is_empty()
            && self.removed_tags.is_empty()
            && self.added_templates.is_empty()
            && self.removed_templates.is_empty()
            && self.modified_templates.is_empty()
    }
}

pub fn normalize_slug(input: &str) -> String {
    let mut out = String::new();
    let mut last_dash = false;
    for ch in input.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            last_dash = false;
        } else if ch == '-' || ch == '_' || ch.is_whitespace() {
            if !out.is_empty() && !last_dash {
                out.push('-');
                last_dash = true;
            }
        } else if is_cjk(ch) {
            out.push(ch);
            last_dash = false;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    out
}

pub fn normalize_tag_key(input: &str) -> Result<String, TemplateWizardError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(TemplateWizardError::EmptyIdentifier("标签键".to_string()));
    }
    if let Some((ns, slug)) = trimmed.split_once(':') {
        let norm_ns = normalize_slug(ns);
        let norm_slug = normalize_slug(slug);
        if norm_ns.is_empty() || norm_slug.is_empty() {
            return Err(TemplateWizardError::InvalidIdentifier(format!(
                "标签键格式非法：{}",
                input
            )));
        }
        Ok(format!("{}:{}", norm_ns, norm_slug))
    } else {
        let norm_slug = normalize_slug(trimmed);
        if norm_slug.is_empty() {
            return Err(TemplateWizardError::InvalidIdentifier(format!(
                "标签键格式非法：{}",
                input
            )));
        }
        Ok(norm_slug)
    }
}

fn validate_template_id(id: &str) -> Result<(), TemplateWizardError> {
    let trimmed = id.trim();
    if trimmed.is_empty() {
        return Err(TemplateWizardError::EmptyIdentifier("模板编号".to_string()));
    }
    if trimmed.len() > 128 {
        return Err(TemplateWizardError::InvalidIdentifier(format!(
            "模板编号长度超过 128 字符：{}",
            trimmed
        )));
    }
    for ch in trimmed.chars() {
        if !(ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' || ch == '.') {
            return Err(TemplateWizardError::InvalidIdentifier(format!(
                "模板编号包含非法字符：{}",
                trimmed
            )));
        }
    }
    Ok(())
}

fn is_cjk(ch: char) -> bool {
    matches!(
        ch as u32,
        0x4E00..=0x9FFF | 0x3400..=0x4DBF | 0x3040..=0x30FF | 0xAC00..=0xD7AF
    )
}

fn tokenize_text(text: &str) -> BTreeSet<String> {
    let mut tokens = BTreeSet::new();
    let mut ascii_buf = String::new();
    let mut cjk_chars: Vec<char> = Vec::new();
    for ch in text.chars() {
        if ch.is_ascii_alphanumeric() {
            if !cjk_chars.is_empty() {
                push_cjk_tokens(&cjk_chars, &mut tokens);
                cjk_chars.clear();
            }
            ascii_buf.push(ch.to_ascii_lowercase());
        } else if is_cjk(ch) {
            if !ascii_buf.is_empty() {
                if ascii_buf.len() >= 2 {
                    tokens.insert(ascii_buf.clone());
                }
                ascii_buf.clear();
            }
            cjk_chars.push(ch);
        } else {
            if !ascii_buf.is_empty() {
                if ascii_buf.len() >= 2 {
                    tokens.insert(ascii_buf.clone());
                }
                ascii_buf.clear();
            }
            if !cjk_chars.is_empty() {
                push_cjk_tokens(&cjk_chars, &mut tokens);
                cjk_chars.clear();
            }
        }
    }
    if !ascii_buf.is_empty() && ascii_buf.len() >= 2 {
        tokens.insert(ascii_buf);
    }
    if !cjk_chars.is_empty() {
        push_cjk_tokens(&cjk_chars, &mut tokens);
    }
    tokens
}

fn push_cjk_tokens(chars: &[char], out: &mut BTreeSet<String>) {
    for ch in chars {
        let mut s = String::new();
        s.push(*ch);
        out.insert(s);
    }
    for pair in chars.windows(2) {
        let mut bigram = String::new();
        bigram.push(pair[0]);
        bigram.push(pair[1]);
        out.insert(bigram);
    }
}

fn current_snapshot_schema_version() -> u32 {
    1
}

fn compute_snapshot_checksum(
    schema_version: u32,
    revision: u64,
    tags: &BTreeMap<String, TagDefinition>,
    templates: &BTreeMap<String, TemplateRecord>,
    recent_history: &[(String, u64)],
) -> u64 {
    let mut h = fnv1a_offset();
    h = fnv1a_update_u32(h, schema_version);
    h = fnv1a_update_u64(h, revision);
    h = fnv1a_update_u64(h, tags.len() as u64);
    for (key, def) in tags {
        h = fnv1a_update_str(h, key);
        h = fnv1a_update(h, &[def.namespace.code()]);
        h = fnv1a_update_str(h, &def.display_name);
        h = fnv1a_update_u64(h, def.aliases.len() as u64);
        for alias in &def.aliases {
            h = fnv1a_update_str(h, alias);
        }
        h = fnv1a_update_str(h, def.parent_key.as_deref().unwrap_or(""));
        h = fnv1a_update_bool(h, def.deprecated);
        h = fnv1a_update_str(h, def.replacement_key.as_deref().unwrap_or(""));
    }
    h = fnv1a_update_u64(h, templates.len() as u64);
    for (id, rec) in templates {
        h = fnv1a_update_str(h, id);
        h = fnv1a_update_str(h, &rec.title);
        h = fnv1a_update_str(h, &rec.subtitle);
        h = fnv1a_update_str(h, &rec.description);
        h = fnv1a_update(h, &[rec.origin.code()]);
        h = fnv1a_update(h, &[rec.category.code()]);
        h = fnv1a_update(h, &[rec.difficulty.rank()]);
        h = fnv1a_update_str(h, &rec.author);
        h = fnv1a_update_u32(h, rec.schema_version);
        h = fnv1a_update_u64(h, rec.created_ts_ms);
        h = fnv1a_update_u64(h, rec.updated_ts_ms);
        h = fnv1a_update_u32(h, rec.defaults.sample_rate_hz);
        h = fnv1a_update(h, &rec.defaults.bit_depth.to_le_bytes());
        h = fnv1a_update_u32(h, rec.defaults.tempo_bpm_x100);
        h = fnv1a_update(h, &[rec.defaults.time_sig_num, rec.defaults.time_sig_den]);
        h = fnv1a_update_u32(h, rec.defaults.audio_track_count);
        h = fnv1a_update_u32(h, rec.defaults.midi_track_count);
        h = fnv1a_update_u32(h, rec.defaults.bus_count);
        h = fnv1a_update_u32(h, rec.defaults.estimated_memory_mb);
        h = fnv1a_update_u32(h, rec.defaults.duration_seconds_hint);
        h = fnv1a_update_u64(h, rec.tags.len() as u64);
        for t in &rec.tags {
            h = fnv1a_update_str(h, t);
        }
        h = fnv1a_update_u64(h, rec.required_plugins.len() as u64);
        for p in &rec.required_plugins {
            h = fnv1a_update_str(h, p);
        }
        h = fnv1a_update_u64(h, rec.previews.len() as u64);
        for (aid, asset) in &rec.previews {
            h = fnv1a_update_str(h, aid);
            h = fnv1a_update_u64(h, asset.compute_fingerprint());
        }
        h = fnv1a_update_u64(h, rec.usage_count);
        h = fnv1a_update_u64(h, rec.last_used_ts_ms);
        h = fnv1a_update_bool(h, rec.favorite);
        h = fnv1a_update_bool(h, rec.pinned);
        h = fnv1a_update_bool(h, rec.read_only);
        h = fnv1a_update_u64(h, rec.missing_dependencies.len() as u64);
        for dep in &rec.missing_dependencies {
            h = fnv1a_update_str(h, dep);
        }
    }
    h = fnv1a_update_u64(h, recent_history.len() as u64);
    for (id, ts) in recent_history {
        h = fnv1a_update_str(h, id);
        h = fnv1a_update_u64(h, *ts);
    }
    h
}

pub fn diff_snapshots(before: &IndexSnapshot, after: &IndexSnapshot) -> SnapshotDiff {
    let mut added_tags = BTreeSet::new();
    let mut removed_tags = BTreeSet::new();
    let mut added_templates = BTreeSet::new();
    let mut removed_templates = BTreeSet::new();
    let mut modified_templates = BTreeSet::new();

    for key in after.tags.keys() {
        if !before.tags.contains_key(key) {
            added_tags.insert(key.clone());
        }
    }
    for key in before.tags.keys() {
        if !after.tags.contains_key(key) {
            removed_tags.insert(key.clone());
        }
    }
    for (id, rec) in &after.templates {
        match before.templates.get(id) {
            None => {
                added_templates.insert(id.clone());
            }
            Some(old) => {
                if old != rec {
                    modified_templates.insert(id.clone());
                }
            }
        }
    }
    for id in before.templates.keys() {
        if !after.templates.contains_key(id) {
            removed_templates.insert(id.clone());
        }
    }

    SnapshotDiff {
        added_tags,
        removed_tags,
        added_templates,
        removed_templates,
        modified_templates,
    }
}

#[derive(Debug, Clone, Default)]
pub struct TemplateWizardIndex {
    tags: BTreeMap<String, TagDefinition>,
    alias_to_tag: BTreeMap<String, String>,
    tag_children: BTreeMap<String, BTreeSet<String>>,
    templates: BTreeMap<String, TemplateRecord>,
    tag_inverted: BTreeMap<String, BTreeSet<String>>,
    token_inverted: BTreeMap<String, BTreeSet<String>>,
    category_index: BTreeMap<TemplateCategory, BTreeSet<String>>,
    origin_index: BTreeMap<TemplateOrigin, BTreeSet<String>>,
    difficulty_index: BTreeMap<DifficultyLevel, BTreeSet<String>>,
    preview_index: BTreeMap<(String, String), PreviewIndexEntry>,
    preview_by_kind: BTreeMap<PreviewAssetKind, BTreeSet<(String, String)>>,
    recent_history: Vec<(String, u64)>,
    revision: u64,
}

impl TemplateWizardIndex {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn tag_count(&self) -> usize {
        self.tags.len()
    }

    pub fn template_count(&self) -> usize {
        self.templates.len()
    }

    pub fn get_tag(&self, key: &str) -> Option<&TagDefinition> {
        self.tags.get(key)
    }

    pub fn get_template(&self, template_id: &str) -> Option<&TemplateRecord> {
        self.templates.get(template_id)
    }

    pub fn register_tag(&mut self, def: TagDefinition) -> Result<(), TemplateWizardError> {
        let key = normalize_tag_key(&def.key)?;
        if self.tags.contains_key(&key) {
            return Err(TemplateWizardError::DuplicateTag(key));
        }
        if let Some(parent) = &def.parent_key {
            if parent == &key {
                return Err(TemplateWizardError::TagHierarchyCycle(key));
            }
            if !self.tags.contains_key(parent) {
                return Err(TemplateWizardError::TagNotFound(parent.clone()));
            }
            self.check_no_cycle(&key, parent)?;
        }
        for alias in &def.aliases {
            if let Some(existing) = self.alias_to_tag.get(alias) {
                return Err(TemplateWizardError::DuplicateAlias(format!(
                    "{} -> {}",
                    alias, existing
                )));
            }
            if self.tags.contains_key(alias) {
                return Err(TemplateWizardError::DuplicateAlias(alias.clone()));
            }
        }
        for alias in &def.aliases {
            self.alias_to_tag.insert(alias.clone(), key.clone());
        }
        if let Some(parent) = &def.parent_key {
            self.tag_children
                .entry(parent.clone())
                .or_default()
                .insert(key.clone());
        }
        self.tags.insert(key, def);
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn deprecate_tag(
        &mut self,
        tag_key: &str,
        replacement_key: Option<&str>,
    ) -> Result<(), TemplateWizardError> {
        let key = self.resolve_raw_tag_key(tag_key)?;
        let replacement = match replacement_key {
            Some(raw) => {
                let target = self.resolve_raw_tag_key(raw)?;
                if target == key {
                    return Err(TemplateWizardError::DeprecatedTagTargetInvalid(
                        "不能将标签替换为其自身".to_string(),
                    ));
                }
                if self.tags.get(&target).is_some_and(|t| t.deprecated) {
                    return Err(TemplateWizardError::DeprecatedTagTargetInvalid(format!(
                        "目标标签已弃用：{}",
                        target
                    )));
                }
                Some(target)
            }
            None => None,
        };
        let entry = self
            .tags
            .get_mut(&key)
            .ok_or_else(|| TemplateWizardError::TagNotFound(key.clone()))?;
        entry.deprecated = true;
        entry.replacement_key = replacement;
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn register_template(
        &mut self,
        mut rec: TemplateRecord,
    ) -> Result<(), TemplateWizardError> {
        rec.validate()?;
        if self.templates.contains_key(&rec.template_id) {
            return Err(TemplateWizardError::DuplicateTemplate(rec.template_id));
        }
        let mut canonical_tags = BTreeSet::new();
        for raw_tag in &rec.tags {
            let resolved = self.resolve_canonical_tag(raw_tag)?;
            canonical_tags.insert(resolved);
        }
        rec.tags = canonical_tags;
        let id = rec.template_id.clone();
        self.templates.insert(id.clone(), rec);
        self.index_template(&id);
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn update_template(&mut self, mut rec: TemplateRecord) -> Result<(), TemplateWizardError> {
        rec.validate()?;
        let existing = self
            .templates
            .get(&rec.template_id)
            .ok_or_else(|| TemplateWizardError::TemplateNotFound(rec.template_id.clone()))?;
        if existing.read_only {
            return Err(TemplateWizardError::ReadOnlyTemplate(rec.template_id));
        }
        let mut canonical_tags = BTreeSet::new();
        for raw_tag in &rec.tags {
            let resolved = self.resolve_canonical_tag(raw_tag)?;
            canonical_tags.insert(resolved);
        }
        rec.tags = canonical_tags;
        let id = rec.template_id.clone();
        self.deindex_template(&id);
        self.templates.insert(id.clone(), rec);
        self.index_template(&id);
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn remove_template(
        &mut self,
        template_id: &str,
        force: bool,
    ) -> Result<TemplateRecord, TemplateWizardError> {
        let existing = self
            .templates
            .get(template_id)
            .ok_or_else(|| TemplateWizardError::TemplateNotFound(template_id.to_string()))?;
        if existing.read_only && !force {
            return Err(TemplateWizardError::ReadOnlyTemplate(
                template_id.to_string(),
            ));
        }
        self.deindex_template(template_id);
        let removed = self
            .templates
            .remove(template_id)
            .ok_or_else(|| TemplateWizardError::TemplateNotFound(template_id.to_string()))?;
        self.recent_history.retain(|(id, _)| id != template_id);
        self.revision = self.revision.saturating_add(1);
        Ok(removed)
    }

    pub fn set_favorite(
        &mut self,
        template_id: &str,
        favorite: bool,
    ) -> Result<(), TemplateWizardError> {
        let rec = self
            .templates
            .get_mut(template_id)
            .ok_or_else(|| TemplateWizardError::TemplateNotFound(template_id.to_string()))?;
        rec.favorite = favorite;
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn set_pinned(
        &mut self,
        template_id: &str,
        pinned: bool,
    ) -> Result<(), TemplateWizardError> {
        let rec = self
            .templates
            .get_mut(template_id)
            .ok_or_else(|| TemplateWizardError::TemplateNotFound(template_id.to_string()))?;
        rec.pinned = pinned;
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn record_usage(
        &mut self,
        template_id: &str,
        timestamp_ms: u64,
    ) -> Result<(), TemplateWizardError> {
        let rec = self
            .templates
            .get_mut(template_id)
            .ok_or_else(|| TemplateWizardError::TemplateNotFound(template_id.to_string()))?;
        rec.usage_count = rec.usage_count.saturating_add(1);
        rec.last_used_ts_ms = rec.last_used_ts_ms.max(timestamp_ms);
        self.recent_history.retain(|(id, _)| id != template_id);
        self.recent_history
            .insert(0, (template_id.to_string(), timestamp_ms));
        if self.recent_history.len() > 64 {
            self.recent_history.truncate(64);
        }
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn attach_preview(
        &mut self,
        template_id: &str,
        asset: PreviewAsset,
    ) -> Result<(), TemplateWizardError> {
        asset.validate()?;
        let rec = self
            .templates
            .get_mut(template_id)
            .ok_or_else(|| TemplateWizardError::TemplateNotFound(template_id.to_string()))?;
        let key = (template_id.to_string(), asset.asset_id.clone());
        if let Some(old_entry) = self.preview_index.remove(&key)
            && let Some(set) = self.preview_by_kind.get_mut(&old_entry.kind)
        {
            set.remove(&key);
            if set.is_empty() {
                self.preview_by_kind.remove(&old_entry.kind);
            }
        }
        let entry = make_preview_entry(template_id, &asset);
        self.preview_by_kind
            .entry(entry.kind)
            .or_default()
            .insert(key.clone());
        self.preview_index.insert(key, entry);
        rec.previews.insert(asset.asset_id.clone(), asset);
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn set_preview_availability(
        &mut self,
        template_id: &str,
        asset_id: &str,
        available: bool,
    ) -> Result<(), TemplateWizardError> {
        let rec = self
            .templates
            .get_mut(template_id)
            .ok_or_else(|| TemplateWizardError::TemplateNotFound(template_id.to_string()))?;
        let asset = rec.previews.get_mut(asset_id).ok_or_else(|| {
            TemplateWizardError::PreviewNotFound(format!("{}:{}", template_id, asset_id))
        })?;
        asset.available = available;
        let key = (template_id.to_string(), asset_id.to_string());
        if let Some(entry) = self.preview_index.get_mut(&key) {
            entry.available = available;
        }
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn remove_preview(
        &mut self,
        template_id: &str,
        asset_id: &str,
    ) -> Result<PreviewAsset, TemplateWizardError> {
        let rec = self
            .templates
            .get_mut(template_id)
            .ok_or_else(|| TemplateWizardError::TemplateNotFound(template_id.to_string()))?;
        let removed = rec.previews.remove(asset_id).ok_or_else(|| {
            TemplateWizardError::PreviewNotFound(format!("{}:{}", template_id, asset_id))
        })?;
        let key = (template_id.to_string(), asset_id.to_string());
        if let Some(entry) = self.preview_index.remove(&key)
            && let Some(set) = self.preview_by_kind.get_mut(&entry.kind)
        {
            set.remove(&key);
            if set.is_empty() {
                self.preview_by_kind.remove(&entry.kind);
            }
        }
        self.revision = self.revision.saturating_add(1);
        Ok(removed)
    }

    pub fn resolve_canonical_tag(&self, raw: &str) -> Result<String, TemplateWizardError> {
        let mut current = self.resolve_raw_tag_key(raw)?;
        let mut visited = BTreeSet::new();
        while let Some(def) = self.tags.get(&current) {
            if !def.deprecated {
                return Ok(current);
            }
            if !visited.insert(current.clone()) {
                return Err(TemplateWizardError::TagHierarchyCycle(current));
            }
            match &def.replacement_key {
                Some(next) => current = next.clone(),
                None => return Ok(current),
            }
        }
        Err(TemplateWizardError::TagNotFound(current))
    }

    pub fn expand_tag_descendants(
        &self,
        tag_key: &str,
    ) -> Result<BTreeSet<String>, TemplateWizardError> {
        let root = self.resolve_canonical_tag(tag_key)?;
        let mut expanded = BTreeSet::new();
        let mut stack = vec![root];
        while let Some(cur) = stack.pop() {
            if expanded.insert(cur.clone())
                && let Some(children) = self.tag_children.get(&cur)
            {
                for child in children {
                    stack.push(child.clone());
                }
            }
        }
        Ok(expanded)
    }

    pub fn suggest_tags(&self, prefix: &str, limit: usize) -> Vec<String> {
        let norm = normalize_slug(prefix);
        if limit == 0 {
            return Vec::new();
        }
        let mut hits = BTreeSet::new();
        for (key, def) in &self.tags {
            if def.deprecated {
                continue;
            }
            let slug = key.split_once(':').map(|(_, s)| s).unwrap_or(key);
            let name_lower = def.display_name.to_lowercase();
            let matches_prefix = norm.is_empty()
                || key.starts_with(&norm)
                || slug.starts_with(&norm)
                || name_lower.contains(&norm)
                || def.aliases.iter().any(|a| a.starts_with(&norm));
            if matches_prefix {
                hits.insert(key.clone());
            }
        }
        hits.into_iter().take(limit).collect()
    }

    pub fn search(&self, query: &TemplateFilterQuery) -> Result<FilterResult, TemplateWizardError> {
        query.tempo_bpm_x100_range.validate("速度范围")?;
        query.track_count_range.validate("轨道数量范围")?;
        if query.limit == 0 {
            return Err(TemplateWizardError::InvalidPagination(
                "每页返回数量 limit 必须大于 0".to_string(),
            ));
        }

        let mut resolved_required_tags = BTreeSet::new();
        let mut required_groups: Vec<BTreeSet<String>> = Vec::new();
        for raw in &query.required_tags {
            let canonical = self.resolve_canonical_tag(raw)?;
            resolved_required_tags.insert(canonical.clone());
            if query.expand_hierarchy {
                required_groups.push(self.expand_tag_descendants(&canonical)?);
            } else {
                let mut single = BTreeSet::new();
                single.insert(canonical);
                required_groups.push(single);
            }
        }

        let mut resolved_any_tags = BTreeSet::new();
        let mut expanded_any = BTreeSet::new();
        for raw in &query.any_tags {
            let canonical = self.resolve_canonical_tag(raw)?;
            resolved_any_tags.insert(canonical.clone());
            if query.expand_hierarchy {
                expanded_any.extend(self.expand_tag_descendants(&canonical)?);
            } else {
                expanded_any.insert(canonical);
            }
        }

        let mut resolved_excluded_tags = BTreeSet::new();
        let mut expanded_excluded = BTreeSet::new();
        for raw in &query.excluded_tags {
            let canonical = self.resolve_canonical_tag(raw)?;
            resolved_excluded_tags.insert(canonical.clone());
            if query.expand_hierarchy {
                expanded_excluded.extend(self.expand_tag_descendants(&canonical)?);
            } else {
                expanded_excluded.insert(canonical);
            }
        }

        let query_tokens = match &query.text_query {
            Some(text) if !text.trim().is_empty() => tokenize_text(text),
            _ => BTreeSet::new(),
        };

        let mut candidates = self.collect_base_candidates(query, &required_groups);
        if !expanded_any.is_empty() {
            let mut any_set = BTreeSet::new();
            for tag in &expanded_any {
                if let Some(ids) = self.tag_inverted.get(tag) {
                    any_set.extend(ids.iter().cloned());
                }
            }
            candidates.retain(|id| any_set.contains(id));
        }

        let mut matched_items = Vec::new();
        let mut facets = FacetCounts::default();

        for id in candidates {
            let Some(rec) = self.templates.get(&id) else {
                continue;
            };
            if rec.tags.iter().any(|t| expanded_excluded.contains(t)) {
                continue;
            }
            if !query
                .tempo_bpm_x100_range
                .contains(rec.defaults.tempo_bpm_x100)
            {
                continue;
            }
            if !query
                .track_count_range
                .contains(rec.defaults.total_track_count())
            {
                continue;
            }
            if !query.sample_rates.is_empty()
                && !query.sample_rates.contains(&rec.defaults.sample_rate_hz)
            {
                continue;
            }
            match query.favorite_filter {
                FavoriteFilter::All => {}
                FavoriteFilter::OnlyFavorites if !rec.favorite => continue,
                FavoriteFilter::ExcludeFavorites if rec.favorite => continue,
                _ => {}
            }
            if query.only_pinned && !rec.pinned {
                continue;
            }
            if let Some(kind) = query.require_preview_kind
                && !rec.has_preview_kind(kind)
            {
                continue;
            }
            if query.hide_missing_dependencies && !rec.missing_dependencies.is_empty() {
                continue;
            }

            let mut matched_tokens = BTreeSet::new();
            let mut text_score = 0u64;
            if !query_tokens.is_empty() {
                let title_lower = rec.title.to_lowercase();
                let subtitle_lower = rec.subtitle.to_lowercase();
                let desc_lower = rec.description.to_lowercase();
                let author_lower = rec.author.to_lowercase();
                for token in &query_tokens {
                    let mut hit = false;
                    if title_lower.contains(token) {
                        text_score = text_score.saturating_add(120);
                        hit = true;
                    }
                    if subtitle_lower.contains(token) {
                        text_score = text_score.saturating_add(60);
                        hit = true;
                    }
                    if desc_lower.contains(token) {
                        text_score = text_score.saturating_add(30);
                        hit = true;
                    }
                    if author_lower.contains(token) {
                        text_score = text_score.saturating_add(40);
                        hit = true;
                    }
                    if rec.tags.iter().any(|t| t.contains(token)) {
                        text_score = text_score.saturating_add(80);
                        hit = true;
                    }
                    if hit {
                        matched_tokens.insert(token.clone());
                    }
                }
                if matched_tokens.len() < query_tokens.len() {
                    continue;
                }
            }

            let mut matched_tags = BTreeSet::new();
            for group in &required_groups {
                for tag in group {
                    if rec.tags.contains(tag) {
                        matched_tags.insert(tag.clone());
                    }
                }
            }
            for tag in &expanded_any {
                if rec.tags.contains(tag) {
                    matched_tags.insert(tag.clone());
                }
            }

            let mut score = text_score;
            score = score.saturating_add((matched_tags.len() as u64).saturating_mul(50));
            if rec.pinned {
                score = score.saturating_add(200);
            }
            if rec.favorite {
                score = score.saturating_add(80);
            }
            let has_audio_preview = rec.has_preview_kind(PreviewAssetKind::AudioLoop);
            let has_waveform_preview = rec.has_preview_kind(PreviewAssetKind::WaveformPeaks);
            if has_audio_preview {
                score = score.saturating_add(25);
            }
            if has_waveform_preview {
                score = score.saturating_add(15);
            }
            score = score.saturating_add(rec.usage_count.min(100));

            for tag in &rec.tags {
                *facets.by_tag.entry(tag.clone()).or_insert(0) += 1;
            }
            *facets.by_category.entry(rec.category).or_insert(0) += 1;
            *facets.by_origin.entry(rec.origin).or_insert(0) += 1;
            *facets.by_difficulty.entry(rec.difficulty).or_insert(0) += 1;
            *facets
                .by_sample_rate
                .entry(rec.defaults.sample_rate_hz)
                .or_insert(0) += 1;
            if rec.favorite {
                facets.favorites_count += 1;
            }
            if rec.pinned {
                facets.pinned_count += 1;
            }
            if has_audio_preview {
                facets.with_audio_preview_count += 1;
            }
            if !rec.missing_dependencies.is_empty() {
                facets.with_missing_deps_count += 1;
            }

            matched_items.push(SearchMatchItem {
                template_id: rec.template_id.clone(),
                score,
                matched_tags,
                matched_tokens,
                has_audio_preview,
                has_waveform_preview,
            });
        }

        matched_items.sort_by(|a, b| self.compare_items(a, b, query.sort_order));
        let total_matched = matched_items.len();
        let page_items = matched_items
            .into_iter()
            .skip(query.offset)
            .take(query.limit)
            .collect();

        Ok(FilterResult {
            total_matched,
            items: page_items,
            facets,
            resolved_required_tags,
            resolved_any_tags,
            resolved_excluded_tags,
        })
    }

    pub fn list_related_templates(
        &self,
        template_id: &str,
        limit: usize,
    ) -> Result<Vec<(String, u64)>, TemplateWizardError> {
        let base = self
            .templates
            .get(template_id)
            .ok_or_else(|| TemplateWizardError::TemplateNotFound(template_id.to_string()))?;
        if limit == 0 {
            return Ok(Vec::new());
        }
        let mut scored = Vec::new();
        for (other_id, other) in &self.templates {
            if other_id == template_id {
                continue;
            }
            let intersection = base.tags.intersection(&other.tags).count() as u64;
            let union = base.tags.union(&other.tags).count() as u64;
            let jaccard_bps = if union > 0 {
                intersection.saturating_mul(10_000) / union
            } else {
                0
            };
            let cat_bonus = if other.category == base.category {
                1_500u64
            } else {
                0
            };
            let total = jaccard_bps.saturating_add(cat_bonus);
            if total > 0 {
                scored.push((other_id.clone(), total));
            }
        }
        scored.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        scored.truncate(limit);
        Ok(scored)
    }

    pub fn query_previews(&self, query: &PreviewQuery) -> Vec<PreviewIndexEntry> {
        let keys: Vec<(String, String)> = match query.kind {
            Some(kind) => self
                .preview_by_kind
                .get(&kind)
                .map(|s| s.iter().cloned().collect())
                .unwrap_or_default(),
            None => self.preview_index.keys().cloned().collect(),
        };
        let mut out = Vec::new();
        for key in keys {
            let Some(entry) = self.preview_index.get(&key) else {
                continue;
            };
            if query.only_available && !entry.available {
                continue;
            }
            if let Some(max_dur) = query.max_duration_ms
                && entry.duration_ms > max_dur
            {
                continue;
            }
            if let Some(max_bytes) = query.max_byte_size
                && entry.byte_size > max_bytes
            {
                continue;
            }
            out.push(entry.clone());
        }
        out
    }

    pub fn preview_summary(&self) -> PreviewIndexSummary {
        let mut templates_with_preview = BTreeSet::new();
        let mut available_assets = 0usize;
        let mut unavailable_assets = 0usize;
        let mut total_bytes = 0u64;
        let mut h = fnv1a_offset();
        for ((tid, aid), entry) in &self.preview_index {
            templates_with_preview.insert(tid.clone());
            if entry.available {
                available_assets += 1;
            } else {
                unavailable_assets += 1;
            }
            total_bytes = total_bytes.saturating_add(entry.byte_size);
            h = fnv1a_update_str(h, tid);
            h = fnv1a_update_str(h, aid);
            h = fnv1a_update(h, &[entry.kind.code()]);
            h = fnv1a_update_u64(h, entry.byte_size);
            h = fnv1a_update_u64(h, entry.fnv1a_checksum);
            h = fnv1a_update_bool(h, entry.available);
        }
        PreviewIndexSummary {
            templates_with_preview: templates_with_preview.len(),
            total_assets: self.preview_index.len(),
            available_assets,
            unavailable_assets,
            total_bytes,
            fingerprint: h,
        }
    }

    pub fn rebuild_indexes(&mut self) {
        self.alias_to_tag.clear();
        self.tag_children.clear();
        self.tag_inverted.clear();
        self.token_inverted.clear();
        self.category_index.clear();
        self.origin_index.clear();
        self.difficulty_index.clear();
        self.preview_index.clear();
        self.preview_by_kind.clear();

        let tag_defs: Vec<(String, BTreeSet<String>, Option<String>)> = self
            .tags
            .iter()
            .map(|(k, v)| (k.clone(), v.aliases.clone(), v.parent_key.clone()))
            .collect();
        for (key, aliases, parent_key) in tag_defs {
            for alias in aliases {
                self.alias_to_tag.insert(alias, key.clone());
            }
            if let Some(parent) = parent_key {
                self.tag_children
                    .entry(parent)
                    .or_default()
                    .insert(key.clone());
            }
        }

        let ids: Vec<String> = self.templates.keys().cloned().collect();
        for id in ids {
            self.index_template(&id);
        }
        self.revision = self.revision.saturating_add(1);
    }

    pub fn audit(&self) -> AuditReport {
        let mut dangling_tag_refs = Vec::new();
        let mut deprecated_tag_refs = Vec::new();
        let mut templates_without_preview = Vec::new();
        let mut unavailable_previews = Vec::new();
        let mut index_mismatches = Vec::new();

        for (id, rec) in &self.templates {
            if rec.previews.is_empty() {
                templates_without_preview.push(id.clone());
            }
            for tag in &rec.tags {
                match self.tags.get(tag) {
                    None => dangling_tag_refs.push((id.clone(), tag.clone())),
                    Some(def) if def.deprecated => {
                        deprecated_tag_refs.push((id.clone(), tag.clone()))
                    }
                    _ => {}
                }
                if !self
                    .tag_inverted
                    .get(tag)
                    .is_some_and(|set| set.contains(id))
                {
                    index_mismatches.push(format!("标签倒排缺失：{} -> {}", tag, id));
                }
            }
            if !self
                .category_index
                .get(&rec.category)
                .is_some_and(|set| set.contains(id))
            {
                index_mismatches.push(format!("分类索引缺失：{:?} -> {}", rec.category, id));
            }
            if !self
                .origin_index
                .get(&rec.origin)
                .is_some_and(|set| set.contains(id))
            {
                index_mismatches.push(format!("来源索引缺失：{:?} -> {}", rec.origin, id));
            }
            if !self
                .difficulty_index
                .get(&rec.difficulty)
                .is_some_and(|set| set.contains(id))
            {
                index_mismatches.push(format!("难度索引缺失：{:?} -> {}", rec.difficulty, id));
            }
            for (aid, asset) in &rec.previews {
                if !asset.available {
                    unavailable_previews.push((id.clone(), aid.clone()));
                }
                if !self.preview_index.contains_key(&(id.clone(), aid.clone())) {
                    index_mismatches.push(format!("预览索引缺失：{} -> {}", id, aid));
                }
            }
        }

        for (tag, ids) in &self.tag_inverted {
            for id in ids {
                if !self
                    .templates
                    .get(id)
                    .is_some_and(|rec| rec.tags.contains(tag))
                {
                    index_mismatches.push(format!("标签倒排残留：{} -> {}", tag, id));
                }
            }
        }

        let penalty = (dangling_tag_refs.len() as u32)
            .saturating_mul(1_000)
            .saturating_add((deprecated_tag_refs.len() as u32).saturating_mul(300))
            .saturating_add((unavailable_previews.len() as u32).saturating_mul(500))
            .saturating_add((index_mismatches.len() as u32).saturating_mul(1_500));
        let health_score_bps = 10_000u32.saturating_sub(penalty);
        let state_checksum = compute_snapshot_checksum(
            current_snapshot_schema_version(),
            self.revision,
            &self.tags,
            &self.templates,
            &self.recent_history,
        );

        AuditReport {
            total_tags: self.tags.len(),
            total_templates: self.templates.len(),
            total_preview_entries: self.preview_index.len(),
            dangling_tag_refs,
            deprecated_tag_refs,
            templates_without_preview,
            unavailable_previews,
            index_mismatches,
            health_score_bps,
            state_checksum,
        }
    }

    pub fn snapshot(&self) -> IndexSnapshot {
        let schema_version = current_snapshot_schema_version();
        let checksum = compute_snapshot_checksum(
            schema_version,
            self.revision,
            &self.tags,
            &self.templates,
            &self.recent_history,
        );
        IndexSnapshot {
            schema_version,
            revision: self.revision,
            tags: self.tags.clone(),
            templates: self.templates.clone(),
            recent_history: self.recent_history.clone(),
            checksum,
        }
    }

    pub fn restore_from_snapshot(snapshot: &IndexSnapshot) -> Result<Self, TemplateWizardError> {
        let expected_ver = current_snapshot_schema_version();
        if snapshot.schema_version != expected_ver {
            return Err(TemplateWizardError::SnapshotVersionMismatch {
                expected: expected_ver,
                actual: snapshot.schema_version,
            });
        }
        let actual_checksum = compute_snapshot_checksum(
            snapshot.schema_version,
            snapshot.revision,
            &snapshot.tags,
            &snapshot.templates,
            &snapshot.recent_history,
        );
        if actual_checksum != snapshot.checksum {
            return Err(TemplateWizardError::SnapshotChecksumMismatch {
                expected: snapshot.checksum,
                actual: actual_checksum,
            });
        }
        for rec in snapshot.templates.values() {
            rec.validate()?;
            for tag in &rec.tags {
                if !snapshot.tags.contains_key(tag) {
                    return Err(TemplateWizardError::IndexIntegrityFailure(format!(
                        "快照模板 {} 引用了不存在的标签 {}",
                        rec.template_id, tag
                    )));
                }
            }
        }
        let mut idx = Self {
            tags: snapshot.tags.clone(),
            templates: snapshot.templates.clone(),
            recent_history: snapshot.recent_history.clone(),
            revision: snapshot.revision,
            ..Self::default()
        };
        idx.rebuild_indexes();
        idx.revision = snapshot.revision;
        Ok(idx)
    }

    fn resolve_raw_tag_key(&self, raw: &str) -> Result<String, TemplateWizardError> {
        let norm_key = normalize_tag_key(raw)?;
        if self.tags.contains_key(&norm_key) {
            return Ok(norm_key);
        }
        let norm_slug = normalize_slug(raw);
        if let Some(target) = self.alias_to_tag.get(&norm_slug) {
            return Ok(target.clone());
        }
        if let Some((_, slug)) = norm_key.split_once(':')
            && let Some(target) = self.alias_to_tag.get(slug)
        {
            return Ok(target.clone());
        }
        Err(TemplateWizardError::TagNotFound(raw.to_string()))
    }

    fn check_no_cycle(&self, new_key: &str, parent_key: &str) -> Result<(), TemplateWizardError> {
        let mut cursor = Some(parent_key.to_string());
        let mut visited = BTreeSet::new();
        while let Some(cur) = cursor {
            if cur == new_key || !visited.insert(cur.clone()) {
                return Err(TemplateWizardError::TagHierarchyCycle(new_key.to_string()));
            }
            cursor = self.tags.get(&cur).and_then(|d| d.parent_key.clone());
        }
        Ok(())
    }

    fn index_template(&mut self, id: &str) {
        let Some(rec) = self.templates.get(id).cloned() else {
            return;
        };
        for tag in &rec.tags {
            self.tag_inverted
                .entry(tag.clone())
                .or_default()
                .insert(id.to_string());
        }
        let tokens = collect_template_tokens(&rec);
        for token in tokens {
            self.token_inverted
                .entry(token)
                .or_default()
                .insert(id.to_string());
        }
        self.category_index
            .entry(rec.category)
            .or_default()
            .insert(id.to_string());
        self.origin_index
            .entry(rec.origin)
            .or_default()
            .insert(id.to_string());
        self.difficulty_index
            .entry(rec.difficulty)
            .or_default()
            .insert(id.to_string());
        for (aid, asset) in &rec.previews {
            let key = (id.to_string(), aid.clone());
            let entry = make_preview_entry(id, asset);
            self.preview_by_kind
                .entry(entry.kind)
                .or_default()
                .insert(key.clone());
            self.preview_index.insert(key, entry);
        }
    }

    fn deindex_template(&mut self, id: &str) {
        let Some(rec) = self.templates.get(id).cloned() else {
            return;
        };
        for tag in &rec.tags {
            remove_from_set_map(&mut self.tag_inverted, tag, id);
        }
        let tokens = collect_template_tokens(&rec);
        for token in tokens {
            remove_from_set_map(&mut self.token_inverted, &token, id);
        }
        remove_from_set_map(&mut self.category_index, &rec.category, id);
        remove_from_set_map(&mut self.origin_index, &rec.origin, id);
        remove_from_set_map(&mut self.difficulty_index, &rec.difficulty, id);
        for (aid, asset) in &rec.previews {
            let key = (id.to_string(), aid.clone());
            self.preview_index.remove(&key);
            if let Some(set) = self.preview_by_kind.get_mut(&asset.kind) {
                set.remove(&key);
                if set.is_empty() {
                    self.preview_by_kind.remove(&asset.kind);
                }
            }
        }
    }

    fn collect_base_candidates(
        &self,
        query: &TemplateFilterQuery,
        required_groups: &[BTreeSet<String>],
    ) -> BTreeSet<String> {
        let mut pool: Option<BTreeSet<String>> = None;

        for group in required_groups {
            let mut group_ids = BTreeSet::new();
            for tag in group {
                if let Some(ids) = self.tag_inverted.get(tag) {
                    group_ids.extend(ids.iter().cloned());
                }
            }
            pool = Some(intersect_pool(pool, group_ids));
        }

        if !query.categories.is_empty() {
            let mut cat_ids = BTreeSet::new();
            for cat in &query.categories {
                if let Some(ids) = self.category_index.get(cat) {
                    cat_ids.extend(ids.iter().cloned());
                }
            }
            pool = Some(intersect_pool(pool, cat_ids));
        }

        if !query.origins.is_empty() {
            let mut origin_ids = BTreeSet::new();
            for origin in &query.origins {
                if let Some(ids) = self.origin_index.get(origin) {
                    origin_ids.extend(ids.iter().cloned());
                }
            }
            pool = Some(intersect_pool(pool, origin_ids));
        }

        if !query.difficulties.is_empty() {
            let mut diff_ids = BTreeSet::new();
            for diff in &query.difficulties {
                if let Some(ids) = self.difficulty_index.get(diff) {
                    diff_ids.extend(ids.iter().cloned());
                }
            }
            pool = Some(intersect_pool(pool, diff_ids));
        }

        pool.unwrap_or_else(|| self.templates.keys().cloned().collect())
    }

    fn compare_items(
        &self,
        a: &SearchMatchItem,
        b: &SearchMatchItem,
        order: SortOrder,
    ) -> std::cmp::Ordering {
        let Some(ra) = self.templates.get(&a.template_id) else {
            return a.template_id.cmp(&b.template_id);
        };
        let Some(rb) = self.templates.get(&b.template_id) else {
            return a.template_id.cmp(&b.template_id);
        };
        let ord = match order {
            SortOrder::Relevance => b.score.cmp(&a.score),
            SortOrder::MostUsed => rb.usage_count.cmp(&ra.usage_count),
            SortOrder::RecentlyUsed => rb.last_used_ts_ms.cmp(&ra.last_used_ts_ms),
            SortOrder::RecentlyUpdated => rb.updated_ts_ms.cmp(&ra.updated_ts_ms),
            SortOrder::TitleAsc => ra.title.cmp(&rb.title),
            SortOrder::TrackCountAsc => ra
                .defaults
                .total_track_count()
                .cmp(&rb.defaults.total_track_count()),
            SortOrder::TrackCountDesc => rb
                .defaults
                .total_track_count()
                .cmp(&ra.defaults.total_track_count()),
            SortOrder::TempoAsc => ra.defaults.tempo_bpm_x100.cmp(&rb.defaults.tempo_bpm_x100),
            SortOrder::TempoDesc => rb.defaults.tempo_bpm_x100.cmp(&ra.defaults.tempo_bpm_x100),
            SortOrder::DifficultyAsc => ra.difficulty.rank().cmp(&rb.difficulty.rank()),
        };
        ord.then_with(|| a.template_id.cmp(&b.template_id))
    }
}

fn collect_template_tokens(rec: &TemplateRecord) -> BTreeSet<String> {
    let mut tokens = tokenize_text(&rec.title);
    tokens.extend(tokenize_text(&rec.subtitle));
    tokens.extend(tokenize_text(&rec.description));
    tokens.extend(tokenize_text(&rec.author));
    for tag in &rec.tags {
        tokens.extend(tokenize_text(tag));
    }
    tokens
}

fn make_preview_entry(template_id: &str, asset: &PreviewAsset) -> PreviewIndexEntry {
    PreviewIndexEntry {
        template_id: template_id.to_string(),
        asset_id: asset.asset_id.clone(),
        kind: asset.kind,
        relative_path: asset.relative_path.clone(),
        duration_ms: asset.duration_ms,
        byte_size: asset.byte_size,
        fnv1a_checksum: asset.fnv1a_checksum,
        available: asset.available,
        waveform_bin_count: asset.peak_bins.len(),
    }
}

fn intersect_pool(current: Option<BTreeSet<String>>, next: BTreeSet<String>) -> BTreeSet<String> {
    match current {
        None => next,
        Some(existing) => existing.intersection(&next).cloned().collect(),
    }
}

fn remove_from_set_map<K: Ord>(map: &mut BTreeMap<K, BTreeSet<String>>, key: &K, value: &str) {
    if let Some(set) = map.get_mut(key) {
        set.remove(value);
        if set.is_empty() {
            map.remove(key);
        }
    }
}

#[cfg(test)]
mod tests;
