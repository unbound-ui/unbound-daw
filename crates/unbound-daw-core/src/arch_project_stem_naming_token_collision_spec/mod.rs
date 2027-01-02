use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StemNamingError {
    EmptyTemplate,
    UnclosedToken {
        position: usize,
    },
    UnexpectedCloseBrace {
        position: usize,
    },
    EmptyTokenName {
        position: usize,
    },
    InvalidTokenName {
        name: String,
    },
    UnknownToken {
        name: String,
    },
    DuplicateTokenDefinition {
        name: String,
    },
    MissingRequiredTokenValue {
        name: String,
    },
    EmptyExtension,
    InvalidExtension {
        extension: String,
    },
    InvalidCounterConfig,
    InvalidSeparator {
        separator: String,
    },
    InvalidMaxLength {
        max_length: usize,
    },
    EmptyBatch,
    DuplicateStemId {
        stem_id: String,
    },
    EmptyResolvedStem {
        stem_id: String,
    },
    LengthBudgetExceeded {
        stem_id: String,
        min_required: usize,
        max_length: usize,
    },
    CollisionRejected {
        stem_id: String,
        filename: String,
    },
    CannotResolveCollision {
        stem_id: String,
        attempts: usize,
    },
}

impl fmt::Display for StemNamingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyTemplate => write!(f, "命名模板不能为空"),
            Self::UnclosedToken { position } => {
                write!(f, "命名模板在位置 {position} 存在未闭合的令牌占位符")
            }
            Self::UnexpectedCloseBrace { position } => {
                write!(f, "命名模板在位置 {position} 存在多余的右花括号")
            }
            Self::EmptyTokenName { position } => {
                write!(f, "命名模板在位置 {position} 存在空令牌名")
            }
            Self::InvalidTokenName { name } => {
                write!(f, "令牌名包含非法字符：{name}")
            }
            Self::UnknownToken { name } => {
                write!(f, "未知的命名令牌：{name}")
            }
            Self::DuplicateTokenDefinition { name } => {
                write!(f, "令牌定义重复：{name}")
            }
            Self::MissingRequiredTokenValue { name } => {
                write!(f, "缺少必填令牌值：{name}")
            }
            Self::EmptyExtension => write!(f, "文件扩展名不能为空"),
            Self::InvalidExtension { extension } => {
                write!(f, "文件扩展名非法：{extension}")
            }
            Self::InvalidCounterConfig => {
                write!(
                    f,
                    "自动编号配置非法：起始值与步长必须大于等于 1，位宽范围为 1 到 8"
                )
            }
            Self::InvalidSeparator { separator } => {
                write!(f, "编号分隔符非法或包含路径字符：{separator}")
            }
            Self::InvalidMaxLength { max_length } => {
                write!(f, "文件名最大长度非法：{max_length}，至少需要 8 个字符")
            }
            Self::EmptyBatch => write!(f, "分轨导出批次不能为空"),
            Self::DuplicateStemId { stem_id } => {
                write!(f, "存在重复的分轨标识：{stem_id}")
            }
            Self::EmptyResolvedStem { stem_id } => {
                write!(f, "分轨 {stem_id} 渲染后的文件主干名为空")
            }
            Self::LengthBudgetExceeded {
                stem_id,
                min_required,
                max_length,
            } => {
                write!(
                    f,
                    "分轨 {stem_id} 所需最小长度 {min_required} 超出最大限制 {max_length}"
                )
            }
            Self::CollisionRejected { stem_id, filename } => {
                write!(f, "分轨 {stem_id} 发生重名冲突：{filename}")
            }
            Self::CannotResolveCollision { stem_id, attempts } => {
                write!(f, "分轨 {stem_id} 在尝试 {attempts} 次后仍无法消除重名冲突")
            }
        }
    }
}

impl std::error::Error for StemNamingError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OsTarget {
    Windows,
    Posix,
    CrossPlatform,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CaseSensitivity {
    Sensitive,
    Insensitive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CollisionStrategy {
    AppendNumber,
    AppendNumberInParens,
    AppendIndexPrefix,
    FailOnCollision,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TokenCategory {
    Project,
    Stem,
    Timing,
    Format,
    Custom,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenDefinition {
    pub name: String,
    pub category: TokenCategory,
    pub required: bool,
    pub default_fallback: Option<String>,
    pub description: String,
}

impl TokenDefinition {
    pub fn new(
        name: impl Into<String>,
        category: TokenCategory,
        required: bool,
        default_fallback: Option<String>,
        description: impl Into<String>,
    ) -> Result<Self, StemNamingError> {
        let name = name.into();
        validate_token_name(&name)?;
        Ok(Self {
            name,
            category,
            required,
            default_fallback,
            description: description.into(),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenRegistry {
    definitions: BTreeMap<String, TokenDefinition>,
}

impl Default for TokenRegistry {
    fn default() -> Self {
        Self::default_daw_registry()
    }
}

impl TokenRegistry {
    pub fn empty() -> Self {
        Self {
            definitions: BTreeMap::new(),
        }
    }

    pub fn default_daw_registry() -> Self {
        let mut registry = Self::empty();
        let builtins = [
            ("project", TokenCategory::Project, true, None, "工程名称"),
            ("stem", TokenCategory::Stem, true, None, "分轨名称"),
            (
                "track",
                TokenCategory::Stem,
                false,
                Some(String::new()),
                "轨道名称",
            ),
            (
                "bus",
                TokenCategory::Stem,
                false,
                Some(String::new()),
                "总线名称",
            ),
            (
                "index",
                TokenCategory::Stem,
                false,
                Some(String::new()),
                "轨道序号",
            ),
            (
                "bpm",
                TokenCategory::Timing,
                false,
                Some(String::new()),
                "工程速度",
            ),
            (
                "key",
                TokenCategory::Timing,
                false,
                Some(String::new()),
                "工程调号",
            ),
            (
                "sample_rate",
                TokenCategory::Format,
                false,
                Some(String::from("48000")),
                "采样率",
            ),
            (
                "bit_depth",
                TokenCategory::Format,
                false,
                Some(String::from("24bit")),
                "位深",
            ),
            (
                "channels",
                TokenCategory::Format,
                false,
                Some(String::from("stereo")),
                "声道布局",
            ),
            (
                "date",
                TokenCategory::Timing,
                false,
                Some(String::new()),
                "导出日期",
            ),
            (
                "version",
                TokenCategory::Project,
                false,
                Some(String::new()),
                "版本标记",
            ),
        ];
        for (name, category, required, fallback, desc) in builtins {
            let def = TokenDefinition {
                name: String::from(name),
                category,
                required,
                default_fallback: fallback,
                description: String::from(desc),
            };
            registry.definitions.insert(def.name.clone(), def);
        }
        registry
    }

    pub fn register(&mut self, definition: TokenDefinition) -> Result<(), StemNamingError> {
        validate_token_name(&definition.name)?;
        if self.definitions.contains_key(&definition.name) {
            return Err(StemNamingError::DuplicateTokenDefinition {
                name: definition.name,
            });
        }
        self.definitions.insert(definition.name.clone(), definition);
        Ok(())
    }

    pub fn contains(&self, name: &str) -> bool {
        self.definitions.contains_key(name)
    }

    pub fn get(&self, name: &str) -> Option<&TokenDefinition> {
        self.definitions.get(name)
    }

    pub fn names(&self) -> BTreeSet<String> {
        self.definitions.keys().cloned().collect()
    }

    pub fn len(&self) -> usize {
        self.definitions.len()
    }

    pub fn is_empty(&self) -> bool {
        self.definitions.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenSegment {
    Literal(String),
    Token(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamingTemplate {
    raw: String,
    segments: Vec<TokenSegment>,
}

impl NamingTemplate {
    pub fn parse(raw: impl Into<String>) -> Result<Self, StemNamingError> {
        let raw = raw.into();
        if raw.trim().is_empty() {
            return Err(StemNamingError::EmptyTemplate);
        }
        let mut segments = Vec::new();
        let mut literal_buf = String::new();
        let mut chars = raw.char_indices().peekable();

        while let Some((idx, ch)) = chars.next() {
            match ch {
                '{' => {
                    if let Some(&(_, '{')) = chars.peek() {
                        chars.next();
                        literal_buf.push('{');
                        continue;
                    }
                    if !literal_buf.is_empty() {
                        segments.push(TokenSegment::Literal(core::mem::take(&mut literal_buf)));
                    }
                    let mut token_buf = String::new();
                    let mut closed = false;
                    for (_, inner) in chars.by_ref() {
                        if inner == '}' {
                            closed = true;
                            break;
                        }
                        if inner == '{' {
                            return Err(StemNamingError::UnclosedToken { position: idx });
                        }
                        token_buf.push(inner);
                    }
                    if !closed {
                        return Err(StemNamingError::UnclosedToken { position: idx });
                    }
                    let trimmed = token_buf.trim();
                    if trimmed.is_empty() {
                        return Err(StemNamingError::EmptyTokenName { position: idx });
                    }
                    validate_token_name(trimmed)?;
                    segments.push(TokenSegment::Token(String::from(trimmed)));
                }
                '}' => {
                    if let Some(&(_, '}')) = chars.peek() {
                        chars.next();
                        literal_buf.push('}');
                        continue;
                    }
                    return Err(StemNamingError::UnexpectedCloseBrace { position: idx });
                }
                other => literal_buf.push(other),
            }
        }

        if !literal_buf.is_empty() {
            segments.push(TokenSegment::Literal(literal_buf));
        }

        Ok(Self { raw, segments })
    }

    pub fn raw(&self) -> &str {
        &self.raw
    }

    pub fn segments(&self) -> &[TokenSegment] {
        &self.segments
    }

    pub fn referenced_tokens(&self) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        for seg in &self.segments {
            if let TokenSegment::Token(name) = seg {
                out.insert(name.clone());
            }
        }
        out
    }

    pub fn validate(&self, registry: &TokenRegistry) -> Result<(), StemNamingError> {
        for seg in &self.segments {
            if let TokenSegment::Token(name) = seg
                && !registry.contains(name)
            {
                return Err(StemNamingError::UnknownToken { name: name.clone() });
            }
        }
        Ok(())
    }

    pub fn render(
        &self,
        registry: &TokenRegistry,
        values: &BTreeMap<String, String>,
    ) -> Result<String, StemNamingError> {
        self.validate(registry)?;
        let mut rendered = String::new();
        for seg in &self.segments {
            match seg {
                TokenSegment::Literal(text) => rendered.push_str(text),
                TokenSegment::Token(name) => {
                    let def = registry.get(name);
                    if let Some(val) = values.get(name) {
                        if def.is_some_and(|d| d.required) && val.trim().is_empty() {
                            return Err(StemNamingError::MissingRequiredTokenValue {
                                name: name.clone(),
                            });
                        }
                        rendered.push_str(val);
                    } else if let Some(fallback) = def.and_then(|d| d.default_fallback.as_deref()) {
                        rendered.push_str(fallback);
                    } else {
                        return Err(StemNamingError::MissingRequiredTokenValue {
                            name: name.clone(),
                        });
                    }
                }
            }
        }
        Ok(rendered)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CounterConfig {
    pub start_index: u32,
    pub step: u32,
    pub pad_width: usize,
    pub separator: String,
    pub always_number_all: bool,
    pub number_first_collision: bool,
}

impl Default for CounterConfig {
    fn default() -> Self {
        Self {
            start_index: 1,
            step: 1,
            pad_width: 2,
            separator: String::from("_"),
            always_number_all: false,
            number_first_collision: false,
        }
    }
}

impl CounterConfig {
    pub fn validate(&self) -> Result<(), StemNamingError> {
        if self.start_index < 1 || self.step < 1 || self.pad_width < 1 || self.pad_width > 8 {
            return Err(StemNamingError::InvalidCounterConfig);
        }
        if self.separator.chars().any(is_forbidden_separator_char) {
            return Err(StemNamingError::InvalidSeparator {
                separator: self.separator.clone(),
            });
        }
        Ok(())
    }

    pub fn format_counter(&self, number: u32) -> String {
        format!("{number:0width$}", width = self.pad_width)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SanitizationPolicy {
    pub target_os: OsTarget,
    pub replacement_char: char,
    pub collapse_repeated_separators: bool,
    pub trim_trailing_dots_and_spaces: bool,
    pub avoid_windows_reserved: bool,
    pub max_filename_chars: usize,
    pub replace_whitespace_with: Option<char>,
}

impl Default for SanitizationPolicy {
    fn default() -> Self {
        Self {
            target_os: OsTarget::CrossPlatform,
            replacement_char: '_',
            collapse_repeated_separators: true,
            trim_trailing_dots_and_spaces: true,
            avoid_windows_reserved: true,
            max_filename_chars: 128,
            replace_whitespace_with: None,
        }
    }
}

impl SanitizationPolicy {
    pub fn validate(&self) -> Result<(), StemNamingError> {
        if self.max_filename_chars < 8 {
            return Err(StemNamingError::InvalidMaxLength {
                max_length: self.max_filename_chars,
            });
        }
        Ok(())
    }

    pub fn sanitize_base_name(&self, input: &str) -> String {
        let mut out = String::with_capacity(input.len());
        let mut prev_replaced = false;

        for ch in input.chars() {
            let mapped = if ch.is_whitespace() {
                self.replace_whitespace_with.unwrap_or(ch)
            } else if self.is_forbidden_char(ch) {
                self.replacement_char
            } else {
                ch
            };

            let is_sep = mapped == self.replacement_char || mapped == '-' || mapped == ' ';
            if self.collapse_repeated_separators && prev_replaced && mapped == self.replacement_char
            {
                continue;
            }
            if mapped == self.replacement_char && is_sep {
                prev_replaced = true;
            } else {
                prev_replaced = false;
            }
            out.push(mapped);
        }

        if self.trim_trailing_dots_and_spaces {
            while out.ends_with('.') || out.ends_with(' ') {
                out.pop();
            }
            let trimmed_start = out.trim_start_matches(' ');
            if trimmed_start.len() != out.len() {
                out = String::from(trimmed_start);
            }
        }

        if self.collapse_repeated_separators {
            let mut collapsed = String::with_capacity(out.len());
            let mut last_was_rep = false;
            for ch in out.chars() {
                if ch == self.replacement_char {
                    if !last_was_rep {
                        collapsed.push(ch);
                    }
                    last_was_rep = true;
                } else {
                    collapsed.push(ch);
                    last_was_rep = false;
                }
            }
            out = collapsed;
        }

        loop {
            let before = out.len();
            while out.starts_with(self.replacement_char) && out.len() > 1 {
                out.remove(0);
            }
            while out.ends_with(self.replacement_char) && out.len() > 1 {
                out.pop();
            }
            if self.trim_trailing_dots_and_spaces {
                while out.ends_with('.') || out.ends_with(' ') {
                    out.pop();
                }
            }
            if out.len() == before {
                break;
            }
        }

        if self.avoid_windows_reserved
            && matches!(self.target_os, OsTarget::Windows | OsTarget::CrossPlatform)
            && is_windows_reserved_name(&out)
        {
            out.insert(0, self.replacement_char);
        }

        out
    }

    fn is_forbidden_char(&self, ch: char) -> bool {
        if ch.is_control() {
            return true;
        }
        match self.target_os {
            OsTarget::Posix => ch == '/' || ch == '\0',
            OsTarget::Windows | OsTarget::CrossPlatform => {
                matches!(
                    ch,
                    '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\0'
                )
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StemExportRequest {
    pub stem_id: String,
    pub values: BTreeMap<String, String>,
    pub extension: String,
}

impl StemExportRequest {
    pub fn new(
        stem_id: impl Into<String>,
        values: BTreeMap<String, String>,
        extension: impl Into<String>,
    ) -> Self {
        Self {
            stem_id: stem_id.into(),
            values,
            extension: extension.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollisionRecord {
    pub canonical_key: String,
    pub original_filename: String,
    pub resolved_filename: String,
    pub stem_id: String,
    pub assigned_number: Option<u32>,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedStemExport {
    pub stem_id: String,
    pub raw_base_name: String,
    pub sanitized_base_name: String,
    pub extension: String,
    pub final_filename: String,
    pub was_truncated: bool,
    pub was_disambiguated: bool,
    pub assigned_counter: Option<u32>,
    pub collision_group_size: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StemBatchPlan {
    pub exports: Vec<ResolvedStemExport>,
    pub collisions: Vec<CollisionRecord>,
    pub used_canonical_names: BTreeSet<String>,
}

impl StemBatchPlan {
    pub fn has_collisions(&self) -> bool {
        !self.collisions.is_empty()
    }

    pub fn collision_count(&self) -> usize {
        self.collisions.len()
    }

    pub fn len(&self) -> usize {
        self.exports.len()
    }

    pub fn is_empty(&self) -> bool {
        self.exports.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StemNamingPolicy {
    pub registry: TokenRegistry,
    pub template: NamingTemplate,
    pub sanitization: SanitizationPolicy,
    pub counter: CounterConfig,
    pub strategy: CollisionStrategy,
    pub case_sensitivity: CaseSensitivity,
}

impl StemNamingPolicy {
    pub fn new(template: NamingTemplate) -> Result<Self, StemNamingError> {
        let registry = TokenRegistry::default_daw_registry();
        template.validate(&registry)?;
        let sanitization = SanitizationPolicy::default();
        sanitization.validate()?;
        let counter = CounterConfig::default();
        counter.validate()?;
        Ok(Self {
            registry,
            template,
            sanitization,
            counter,
            strategy: CollisionStrategy::AppendNumber,
            case_sensitivity: CaseSensitivity::Insensitive,
        })
    }

    pub fn validate(&self) -> Result<(), StemNamingError> {
        self.template.validate(&self.registry)?;
        self.sanitization.validate()?;
        self.counter.validate()?;
        Ok(())
    }

    pub fn canonicalize(&self, filename: &str) -> String {
        match self.case_sensitivity {
            CaseSensitivity::Sensitive => String::from(filename),
            CaseSensitivity::Insensitive => filename.to_lowercase(),
        }
    }

    pub fn resolve_batch(
        &self,
        requests: &[StemExportRequest],
    ) -> Result<StemBatchPlan, StemNamingError> {
        self.validate()?;
        if requests.is_empty() {
            return Err(StemNamingError::EmptyBatch);
        }

        let mut seen_ids = BTreeSet::new();
        let mut prepared = Vec::with_capacity(requests.len());
        let mut base_key_counts: BTreeMap<String, usize> = BTreeMap::new();

        for req in requests {
            if !seen_ids.insert(req.stem_id.clone()) {
                return Err(StemNamingError::DuplicateStemId {
                    stem_id: req.stem_id.clone(),
                });
            }
            let ext = normalize_extension(&req.extension)?;
            let raw_base = self.template.render(&self.registry, &req.values)?;
            let sanitized_base = self.sanitization.sanitize_base_name(&raw_base);
            if sanitized_base.is_empty() {
                return Err(StemNamingError::EmptyResolvedStem {
                    stem_id: req.stem_id.clone(),
                });
            }
            let (base_filename, _) = build_filename(
                &req.stem_id,
                &sanitized_base,
                "",
                "",
                &ext,
                self.sanitization.max_filename_chars,
            )?;
            let key = self.canonicalize(&base_filename);
            let entry = base_key_counts.entry(key.clone()).or_insert(0);
            *entry += 1;
            prepared.push((req, raw_base, sanitized_base, ext, base_filename, key));
        }

        let mut used_canonical = BTreeSet::new();
        let mut exports = Vec::with_capacity(prepared.len());
        let mut collisions = Vec::new();
        let mut next_group_counter: BTreeMap<String, u32> = BTreeMap::new();

        for (req, raw_base, sanitized_base, ext, original_filename, base_key) in prepared {
            let group_size = base_key_counts.get(&base_key).copied().unwrap_or(1);
            let must_number = self.counter.always_number_all
                || (group_size > 1 && self.counter.number_first_collision);

            if !must_number && !used_canonical.contains(&base_key) {
                let (final_filename, was_truncated) = build_filename(
                    &req.stem_id,
                    &sanitized_base,
                    "",
                    "",
                    &ext,
                    self.sanitization.max_filename_chars,
                )?;
                let canon = self.canonicalize(&final_filename);
                if used_canonical.insert(canon) {
                    exports.push(ResolvedStemExport {
                        stem_id: req.stem_id.clone(),
                        raw_base_name: raw_base,
                        sanitized_base_name: sanitized_base,
                        extension: ext,
                        final_filename,
                        was_truncated,
                        was_disambiguated: false,
                        assigned_counter: None,
                        collision_group_size: group_size,
                    });
                    continue;
                }
            }

            if self.strategy == CollisionStrategy::FailOnCollision && group_size > 1 {
                return Err(StemNamingError::CollisionRejected {
                    stem_id: req.stem_id.clone(),
                    filename: original_filename,
                });
            }
            if self.strategy == CollisionStrategy::FailOnCollision
                && used_canonical.contains(&base_key)
            {
                return Err(StemNamingError::CollisionRejected {
                    stem_id: req.stem_id.clone(),
                    filename: original_filename,
                });
            }

            let mut candidate_num = next_group_counter
                .get(&base_key)
                .copied()
                .unwrap_or(self.counter.start_index);
            let mut resolved = None;
            let mut attempts = 0usize;

            while attempts < 10_000 {
                attempts += 1;
                let (prefix, suffix) = self.format_affix(candidate_num);
                let (candidate_filename, was_truncated) = build_filename(
                    &req.stem_id,
                    &sanitized_base,
                    &prefix,
                    &suffix,
                    &ext,
                    self.sanitization.max_filename_chars,
                )?;
                let canon = self.canonicalize(&candidate_filename);
                if !used_canonical.contains(&canon) {
                    used_canonical.insert(canon.clone());
                    next_group_counter.insert(
                        base_key.clone(),
                        candidate_num.saturating_add(self.counter.step),
                    );
                    resolved = Some((candidate_filename, was_truncated, candidate_num, canon));
                    break;
                }
                candidate_num = candidate_num.saturating_add(self.counter.step);
            }

            let Some((final_filename, was_truncated, assigned_num, resolved_canon)) = resolved
            else {
                return Err(StemNamingError::CannotResolveCollision {
                    stem_id: req.stem_id.clone(),
                    attempts,
                });
            };

            let reason = if group_size > 1 {
                String::from("同名分轨自动编号消歧")
            } else if self.counter.always_number_all {
                String::from("策略要求全部编号")
            } else {
                String::from("与既有已占用文件名冲突后自动顺延编号")
            };

            let was_disambiguated = !self.counter.always_number_all || group_size > 1;
            if was_disambiguated {
                collisions.push(CollisionRecord {
                    canonical_key: resolved_canon,
                    original_filename,
                    resolved_filename: final_filename.clone(),
                    stem_id: req.stem_id.clone(),
                    assigned_number: Some(assigned_num),
                    reason,
                });
            }

            exports.push(ResolvedStemExport {
                stem_id: req.stem_id.clone(),
                raw_base_name: raw_base,
                sanitized_base_name: sanitized_base,
                extension: ext,
                final_filename,
                was_truncated,
                was_disambiguated,
                assigned_counter: Some(assigned_num),
                collision_group_size: group_size,
            });
        }

        Ok(StemBatchPlan {
            exports,
            collisions,
            used_canonical_names: used_canonical,
        })
    }

    pub fn resolve_single(
        &self,
        request: &StemExportRequest,
        existing_canonical: &BTreeSet<String>,
    ) -> Result<ResolvedStemExport, StemNamingError> {
        self.validate()?;
        let ext = normalize_extension(&request.extension)?;
        let raw_base = self.template.render(&self.registry, &request.values)?;
        let sanitized_base = self.sanitization.sanitize_base_name(&raw_base);
        if sanitized_base.is_empty() {
            return Err(StemNamingError::EmptyResolvedStem {
                stem_id: request.stem_id.clone(),
            });
        }

        let (base_filename, base_truncated) = build_filename(
            &request.stem_id,
            &sanitized_base,
            "",
            "",
            &ext,
            self.sanitization.max_filename_chars,
        )?;
        let base_canon = self.canonicalize(&base_filename);

        if !self.counter.always_number_all && !existing_canonical.contains(&base_canon) {
            return Ok(ResolvedStemExport {
                stem_id: request.stem_id.clone(),
                raw_base_name: raw_base,
                sanitized_base_name: sanitized_base,
                extension: ext,
                final_filename: base_filename,
                was_truncated: base_truncated,
                was_disambiguated: false,
                assigned_counter: None,
                collision_group_size: 1,
            });
        }

        if self.strategy == CollisionStrategy::FailOnCollision
            && existing_canonical.contains(&base_canon)
        {
            return Err(StemNamingError::CollisionRejected {
                stem_id: request.stem_id.clone(),
                filename: base_filename,
            });
        }

        let mut candidate_num = self.counter.start_index;
        let mut attempts = 0usize;
        while attempts < 10_000 {
            attempts += 1;
            let (prefix, suffix) = self.format_affix(candidate_num);
            let (candidate_filename, was_truncated) = build_filename(
                &request.stem_id,
                &sanitized_base,
                &prefix,
                &suffix,
                &ext,
                self.sanitization.max_filename_chars,
            )?;
            let canon = self.canonicalize(&candidate_filename);
            if !existing_canonical.contains(&canon) {
                return Ok(ResolvedStemExport {
                    stem_id: request.stem_id.clone(),
                    raw_base_name: raw_base,
                    sanitized_base_name: sanitized_base,
                    extension: ext,
                    final_filename: candidate_filename,
                    was_truncated,
                    was_disambiguated: existing_canonical.contains(&base_canon),
                    assigned_counter: Some(candidate_num),
                    collision_group_size: if existing_canonical.contains(&base_canon) {
                        2
                    } else {
                        1
                    },
                });
            }
            candidate_num = candidate_num.saturating_add(self.counter.step);
        }

        Err(StemNamingError::CannotResolveCollision {
            stem_id: request.stem_id.clone(),
            attempts,
        })
    }

    fn format_affix(&self, number: u32) -> (String, String) {
        let formatted = self.counter.format_counter(number);
        match self.strategy {
            CollisionStrategy::AppendNumber | CollisionStrategy::FailOnCollision => (
                String::new(),
                format!("{}{}", self.counter.separator, formatted),
            ),
            CollisionStrategy::AppendNumberInParens => (String::new(), format!(" ({number})")),
            CollisionStrategy::AppendIndexPrefix => (
                format!("{}{}", formatted, self.counter.separator),
                String::new(),
            ),
        }
    }
}

fn validate_token_name(name: &str) -> Result<(), StemNamingError> {
    if name.is_empty() {
        return Err(StemNamingError::InvalidTokenName {
            name: String::from(name),
        });
    }
    let valid = name
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' || ch == '.');
    if !valid {
        return Err(StemNamingError::InvalidTokenName {
            name: String::from(name),
        });
    }
    Ok(())
}

fn normalize_extension(ext: &str) -> Result<String, StemNamingError> {
    let trimmed = ext.trim().trim_start_matches('.');
    if trimmed.is_empty() {
        return Err(StemNamingError::EmptyExtension);
    }
    if !trimmed.chars().all(|ch| ch.is_ascii_alphanumeric()) {
        return Err(StemNamingError::InvalidExtension {
            extension: String::from(ext),
        });
    }
    Ok(trimmed.to_ascii_lowercase())
}

fn is_forbidden_separator_char(ch: char) -> bool {
    ch.is_control()
        || matches!(
            ch,
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\0'
        )
}

fn is_windows_reserved_name(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or("");
    let upper = stem.to_ascii_uppercase();
    matches!(
        upper.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    )
}

fn build_filename(
    stem_id: &str,
    sanitized_base: &str,
    prefix: &str,
    suffix: &str,
    extension: &str,
    max_chars: usize,
) -> Result<(String, bool), StemNamingError> {
    let ext_len = extension.chars().count() + 1;
    let affix_len = prefix.chars().count() + suffix.chars().count();
    let min_required = ext_len + affix_len + 1;
    if min_required > max_chars {
        return Err(StemNamingError::LengthBudgetExceeded {
            stem_id: String::from(stem_id),
            min_required,
            max_length: max_chars,
        });
    }

    let allowed_base_len = max_chars - ext_len - affix_len;
    let current_base_len = sanitized_base.chars().count();
    let was_truncated = current_base_len > allowed_base_len;
    let final_base: String = if was_truncated {
        sanitized_base.chars().take(allowed_base_len).collect()
    } else {
        String::from(sanitized_base)
    };

    Ok((
        format!("{prefix}{final_base}{suffix}.{extension}"),
        was_truncated,
    ))
}

#[cfg(test)]
mod tests;
