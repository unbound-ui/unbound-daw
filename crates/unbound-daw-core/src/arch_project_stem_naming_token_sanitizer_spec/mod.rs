use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NamingSanitizerError {
    EmptyTemplate,
    UnclosedBrace {
        position: usize,
    },
    StrayClosingBrace {
        position: usize,
    },
    EmptyTokenName {
        position: usize,
    },
    InvalidTokenName {
        name: String,
        position: usize,
    },
    InvalidModifier {
        modifier: String,
        position: usize,
    },
    DuplicateTokenDefinition {
        name: String,
    },
    UnknownToken {
        name: String,
    },
    MissingRequiredToken {
        name: String,
    },
    EmptyExtension,
    InvalidExtension {
        extension: String,
    },
    InvalidReplacementChar {
        ch: char,
    },
    InvalidMaxLength {
        max_length: usize,
        minimum: usize,
    },
    InvalidCounterStep,
    InvalidFallbackStem,
    EmptyEntryId,
    DuplicateEntryId {
        entry_id: String,
    },
    CollisionDetected {
        file_name: String,
        entry_id: String,
    },
    BudgetExhausted {
        entry_id: String,
        required: usize,
        max_length: usize,
    },
    ManifestFingerprintMismatch {
        expected: u64,
        actual: u64,
    },
}

impl NamingSanitizerError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::EmptyTemplate => "命名模板不能为空".to_string(),
            Self::UnclosedBrace { position } => {
                format!("命名模板第 {} 个字符处存在未闭合的左花括号", position)
            }
            Self::StrayClosingBrace { position } => {
                format!("命名模板第 {} 个字符处存在多余的右花括号", position)
            }
            Self::EmptyTokenName { position } => {
                format!("命名模板第 {} 个字符处的令牌名称为空", position)
            }
            Self::InvalidTokenName { name, position } => {
                format!(
                    "命名模板第 {} 个字符处的令牌名称「{}」包含非法字符",
                    position, name
                )
            }
            Self::InvalidModifier { modifier, position } => {
                format!(
                    "命名模板第 {} 个字符处的令牌修饰符「{}」无效",
                    position, modifier
                )
            }
            Self::DuplicateTokenDefinition { name } => {
                format!("令牌「{}」已存在，不能重复注册", name)
            }
            Self::UnknownToken { name } => {
                format!("未注册的命名令牌「{}」", name)
            }
            Self::MissingRequiredToken { name } => {
                format!("缺少必填命名令牌「{}」的取值", name)
            }
            Self::EmptyExtension => "导出文件扩展名不能为空".to_string(),
            Self::InvalidExtension { extension } => {
                format!("导出文件扩展名「{}」包含非法路径字符", extension)
            }
            Self::InvalidReplacementChar { ch } => {
                format!("净化替换字符「{}」本身属于非法或控制字符", ch)
            }
            Self::InvalidMaxLength {
                max_length,
                minimum,
            } => {
                format!("最大文件名长度 {} 小于最小安全长度 {}", max_length, minimum)
            }
            Self::InvalidCounterStep => "重名编号步长必须大于 0".to_string(),
            Self::InvalidFallbackStem => "空名称回退基名不能为空或全为非法字符".to_string(),
            Self::EmptyEntryId => "分轨条目标识不能为空".to_string(),
            Self::DuplicateEntryId { entry_id } => {
                format!("分轨条目标识「{}」重复", entry_id)
            }
            Self::CollisionDetected {
                file_name,
                entry_id,
            } => {
                format!(
                    "分轨条目「{}」解析后的文件名「{}」发生重名冲突",
                    entry_id, file_name
                )
            }
            Self::BudgetExhausted {
                entry_id,
                required,
                max_length,
            } => {
                format!(
                    "分轨条目「{}」的扩展名与编号预算需要 {} 单位，超过上限 {}",
                    entry_id, required, max_length
                )
            }
            Self::ManifestFingerprintMismatch { expected, actual } => {
                format!(
                    "导出清单指纹校验失败，期望 0x{:016x}，实际 0x{:016x}",
                    expected, actual
                )
            }
        }
    }
}

impl fmt::Display for NamingSanitizerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl std::error::Error for NamingSanitizerError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TargetPlatform {
    Windows,
    MacOs,
    Linux,
    CrossPlatform,
}

impl TargetPlatform {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Windows => "Windows",
            Self::MacOs => "macOS",
            Self::Linux => "Linux",
            Self::CrossPlatform => "跨平台通用",
        }
    }

    pub fn checks_windows_reserved(self) -> bool {
        matches!(self, Self::Windows | Self::CrossPlatform)
    }

    pub fn trims_trailing_dot_and_space(self) -> bool {
        matches!(self, Self::Windows | Self::CrossPlatform)
    }

    pub fn is_case_insensitive_fs(self) -> bool {
        matches!(self, Self::Windows | Self::MacOs | Self::CrossPlatform)
    }

    pub fn default_length_unit(self) -> LengthLimitUnit {
        match self {
            Self::Windows | Self::CrossPlatform => LengthLimitUnit::Utf16CodeUnits,
            Self::MacOs | Self::Linux => LengthLimitUnit::Utf8Bytes,
        }
    }

    pub fn is_illegal_char(self, ch: char) -> bool {
        if ch == '\0' {
            return true;
        }
        match self {
            Self::Windows | Self::CrossPlatform => {
                let code = ch as u32;
                code < 0x20
                    || code == 0x7f
                    || matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
            }
            Self::MacOs => {
                let code = ch as u32;
                code < 0x20 || code == 0x7f || matches!(ch, ':' | '/')
            }
            Self::Linux => ch == '/',
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LengthLimitUnit {
    Utf8Bytes,
    Utf16CodeUnits,
    Chars,
}

impl LengthLimitUnit {
    pub fn measure(self, text: &str) -> usize {
        match self {
            Self::Utf8Bytes => text.len(),
            Self::Utf16CodeUnits => text.encode_utf16().count(),
            Self::Chars => text.chars().count(),
        }
    }

    pub fn char_cost(self, ch: char) -> usize {
        match self {
            Self::Utf8Bytes => ch.len_utf8(),
            Self::Utf16CodeUnits => ch.len_utf16(),
            Self::Chars => 1,
        }
    }

    pub fn truncate_to(self, text: &str, max_units: usize) -> String {
        let mut out = String::new();
        let mut used = 0usize;
        for ch in text.chars() {
            let cost = self.char_cost(ch);
            if used.saturating_add(cost) > max_units {
                break;
            }
            out.push(ch);
            used = used.saturating_add(cost);
        }
        out
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum TokenModifier {
    None,
    Upper,
    Lower,
    Slug,
    Trim,
    PadZero { width: usize },
    DefaultValue { fallback: String },
}

impl TokenModifier {
    pub fn parse(raw: &str, position: usize) -> Result<Self, NamingSanitizerError> {
        if raw.is_empty() {
            return Err(NamingSanitizerError::InvalidModifier {
                modifier: raw.to_string(),
                position,
            });
        }
        if raw == "upper" {
            return Ok(Self::Upper);
        }
        if raw == "lower" {
            return Ok(Self::Lower);
        }
        if raw == "slug" {
            return Ok(Self::Slug);
        }
        if raw == "trim" {
            return Ok(Self::Trim);
        }
        if let Some(rest) = raw.strip_prefix("pad") {
            let width =
                rest.parse::<usize>()
                    .map_err(|_| NamingSanitizerError::InvalidModifier {
                        modifier: raw.to_string(),
                        position,
                    })?;
            if width == 0 || width > 12 {
                return Err(NamingSanitizerError::InvalidModifier {
                    modifier: raw.to_string(),
                    position,
                });
            }
            return Ok(Self::PadZero { width });
        }
        if let Some(fallback) = raw.strip_prefix("default=") {
            return Ok(Self::DefaultValue {
                fallback: fallback.to_string(),
            });
        }
        Err(NamingSanitizerError::InvalidModifier {
            modifier: raw.to_string(),
            position,
        })
    }

    pub fn apply(&self, input: &str) -> String {
        match self {
            Self::None => input.to_string(),
            Self::Upper => input.to_uppercase(),
            Self::Lower => input.to_lowercase(),
            Self::Trim => input.trim().to_string(),
            Self::Slug => slugify(input),
            Self::PadZero { width } => {
                let trimmed = input.trim();
                let is_digits = !trimmed.is_empty() && trimmed.chars().all(|c| c.is_ascii_digit());
                if is_digits && trimmed.len() < *width {
                    let mut padded = String::with_capacity(*width);
                    for _ in 0..(*width - trimmed.len()) {
                        padded.push('0');
                    }
                    padded.push_str(trimmed);
                    padded
                } else {
                    trimmed.to_string()
                }
            }
            Self::DefaultValue { fallback } => {
                if input.trim().is_empty() {
                    fallback.clone()
                } else {
                    input.to_string()
                }
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TemplateSegment {
    Literal(String),
    Token {
        name: String,
        modifier: TokenModifier,
        position: usize,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamingTemplate {
    raw: String,
    segments: Vec<TemplateSegment>,
}

impl NamingTemplate {
    pub fn parse(raw: &str) -> Result<Self, NamingSanitizerError> {
        if raw.trim().is_empty() {
            return Err(NamingSanitizerError::EmptyTemplate);
        }
        let chars: Vec<(usize, char)> = raw.char_indices().collect();
        let mut idx = 0usize;
        let mut segments = Vec::new();
        let mut literal = String::new();

        while idx < chars.len() {
            let (pos, ch) = chars[idx];
            if ch == '{' {
                if idx + 1 < chars.len() && chars[idx + 1].1 == '{' {
                    literal.push('{');
                    idx += 2;
                    continue;
                }
                if !literal.is_empty() {
                    segments.push(TemplateSegment::Literal(std::mem::take(&mut literal)));
                }
                let start = idx + 1;
                let mut cursor = start;
                let mut found_close = false;
                while cursor < chars.len() {
                    if chars[cursor].1 == '}' {
                        found_close = true;
                        break;
                    }
                    if chars[cursor].1 == '{' {
                        return Err(NamingSanitizerError::UnclosedBrace { position: pos });
                    }
                    cursor += 1;
                }
                if !found_close {
                    return Err(NamingSanitizerError::UnclosedBrace { position: pos });
                }
                let inner_start = chars[start].0;
                let inner_end = chars[cursor].0;
                let inner = &raw[inner_start..inner_end];
                if inner.is_empty() {
                    return Err(NamingSanitizerError::EmptyTokenName { position: pos });
                }
                let (name_raw, modifier) = if let Some((left, right)) = inner.split_once(':') {
                    (left, TokenModifier::parse(right, pos)?)
                } else {
                    (inner, TokenModifier::None)
                };
                if name_raw.is_empty() {
                    return Err(NamingSanitizerError::EmptyTokenName { position: pos });
                }
                if !is_valid_token_name(name_raw) {
                    return Err(NamingSanitizerError::InvalidTokenName {
                        name: name_raw.to_string(),
                        position: pos,
                    });
                }
                segments.push(TemplateSegment::Token {
                    name: name_raw.to_string(),
                    modifier,
                    position: pos,
                });
                idx = cursor + 1;
                continue;
            }
            if ch == '}' {
                if idx + 1 < chars.len() && chars[idx + 1].1 == '}' {
                    literal.push('}');
                    idx += 2;
                    continue;
                }
                return Err(NamingSanitizerError::StrayClosingBrace { position: pos });
            }
            literal.push(ch);
            idx += 1;
        }

        if !literal.is_empty() {
            segments.push(TemplateSegment::Literal(literal));
        }
        Ok(Self {
            raw: raw.to_string(),
            segments,
        })
    }

    pub fn raw(&self) -> &str {
        &self.raw
    }

    pub fn segments(&self) -> &[TemplateSegment] {
        &self.segments
    }

    pub fn referenced_tokens(&self) -> BTreeSet<String> {
        let mut set = BTreeSet::new();
        for seg in &self.segments {
            if let TemplateSegment::Token { name, .. } = seg {
                set.insert(name.clone());
            }
        }
        set
    }

    pub fn validate_against(&self, registry: &TokenRegistry) -> Result<(), NamingSanitizerError> {
        for seg in &self.segments {
            if let TemplateSegment::Token { name, .. } = seg
                && !registry.contains(name)
            {
                return Err(NamingSanitizerError::UnknownToken { name: name.clone() });
            }
        }
        Ok(())
    }

    pub fn expand(
        &self,
        registry: &TokenRegistry,
        context: &StemTokenContext,
    ) -> Result<String, NamingSanitizerError> {
        self.validate_against(registry)?;
        let mut output = String::new();
        for seg in &self.segments {
            match seg {
                TemplateSegment::Literal(text) => output.push_str(text),
                TemplateSegment::Token { name, modifier, .. } => {
                    let spec = registry
                        .get(name)
                        .ok_or_else(|| NamingSanitizerError::UnknownToken { name: name.clone() })?;
                    let raw_val = match context.get(name) {
                        Some(val) => val,
                        None => match modifier {
                            TokenModifier::DefaultValue { fallback } => fallback.as_str(),
                            _ if spec.required => {
                                return Err(NamingSanitizerError::MissingRequiredToken {
                                    name: name.clone(),
                                });
                            }
                            _ => spec.default_value.as_str(),
                        },
                    };
                    let formatted = modifier.apply(raw_val);
                    output.push_str(&formatted);
                }
            }
        }
        Ok(output)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenSpec {
    pub name: String,
    pub description_zh: String,
    pub required: bool,
    pub default_value: String,
}

impl TokenSpec {
    pub fn new(
        name: impl Into<String>,
        description_zh: impl Into<String>,
        required: bool,
        default_value: impl Into<String>,
    ) -> Self {
        Self {
            name: name.into(),
            description_zh: description_zh.into(),
            required,
            default_value: default_value.into(),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct TokenRegistry {
    specs: BTreeMap<String, TokenSpec>,
}

impl TokenRegistry {
    pub fn new() -> Self {
        Self {
            specs: BTreeMap::new(),
        }
    }

    pub fn daw_default() -> Self {
        let mut reg = Self::new();
        let builtins = [
            ("project", "工程名称", true, ""),
            ("stem", "分轨名称", true, ""),
            ("track", "轨道名称", false, ""),
            ("bus", "总线名称", false, ""),
            ("index", "轨道序号", false, "1"),
            ("bpm", "工程速度", false, "120"),
            ("key", "工程调性", false, ""),
            ("sample_rate", "采样率", false, "48000"),
            ("bit_depth", "位深度", false, "24"),
            ("channels", "声道布局", false, "stereo"),
            ("date", "导出日期", false, ""),
            ("version", "版本号", false, "v1"),
            ("take", "录制遍次", false, ""),
            ("format", "文件格式", false, "wav"),
            ("region", "选区名称", false, ""),
        ];
        for (name, desc, required, default_value) in builtins {
            reg.specs.insert(
                name.to_string(),
                TokenSpec::new(name, desc, required, default_value),
            );
        }
        reg
    }

    pub fn register(&mut self, spec: TokenSpec) -> Result<(), NamingSanitizerError> {
        if spec.name.is_empty() || !is_valid_token_name(&spec.name) {
            return Err(NamingSanitizerError::InvalidTokenName {
                name: spec.name,
                position: 0,
            });
        }
        if self.specs.contains_key(&spec.name) {
            return Err(NamingSanitizerError::DuplicateTokenDefinition { name: spec.name });
        }
        self.specs.insert(spec.name.clone(), spec);
        Ok(())
    }

    pub fn contains(&self, name: &str) -> bool {
        self.specs.contains_key(name)
    }

    pub fn get(&self, name: &str) -> Option<&TokenSpec> {
        self.specs.get(name)
    }

    pub fn names(&self) -> Vec<String> {
        self.specs.keys().cloned().collect()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StemTokenContext {
    values: BTreeMap<String, String>,
}

impl StemTokenContext {
    pub fn new() -> Self {
        Self {
            values: BTreeMap::new(),
        }
    }

    pub fn insert(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.values.insert(key.into(), value.into());
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.values.get(key).map(String::as_str)
    }

    pub fn values(&self) -> &BTreeMap<String, String> {
        &self.values
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SanitizationAction {
    ReplacedIllegalChar,
    RemovedControlChar,
    NormalizedWhitespace,
    CollapsedSeparator,
    TrimmedEdgeDotOrSpace,
    TrimmedEdgeSeparator,
    EscapedReservedDeviceName,
    NeutralizedDotSegment,
    FallbackApplied,
    TruncatedToLimit,
}

impl SanitizationAction {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ReplacedIllegalChar => "替换非法路径字符",
            Self::RemovedControlChar => "移除控制字符",
            Self::NormalizedWhitespace => "规范化空白字符",
            Self::CollapsedSeparator => "折叠连续分隔符",
            Self::TrimmedEdgeDotOrSpace => "去除首尾点号与空格",
            Self::TrimmedEdgeSeparator => "去除首尾分隔符",
            Self::EscapedReservedDeviceName => "规避Windows保留设备名",
            Self::NeutralizedDotSegment => "中和相对路径点段",
            Self::FallbackApplied => "应用空名称回退基名",
            Self::TruncatedToLimit => "按长度预算截断",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SanitizationPolicy {
    pub platform: TargetPlatform,
    pub replacement_char: char,
    pub collapse_separators: bool,
    pub trim_edge_separators: bool,
    pub normalize_whitespace: bool,
    pub space_to_separator: bool,
    pub reserved_prefix: String,
    pub fallback_stem: String,
    pub max_filename_length: usize,
    pub length_unit: LengthLimitUnit,
}

impl SanitizationPolicy {
    pub fn cross_platform_default() -> Self {
        Self {
            platform: TargetPlatform::CrossPlatform,
            replacement_char: '_',
            collapse_separators: true,
            trim_edge_separators: true,
            normalize_whitespace: true,
            space_to_separator: false,
            reserved_prefix: "_".to_string(),
            fallback_stem: "stem".to_string(),
            max_filename_length: 255,
            length_unit: LengthLimitUnit::Utf16CodeUnits,
        }
    }

    pub fn for_platform(platform: TargetPlatform) -> Self {
        Self {
            platform,
            length_unit: platform.default_length_unit(),
            ..Self::cross_platform_default()
        }
    }

    pub fn validate(&self) -> Result<(), NamingSanitizerError> {
        if self.platform.is_illegal_char(self.replacement_char)
            || self.replacement_char.is_control()
        {
            return Err(NamingSanitizerError::InvalidReplacementChar {
                ch: self.replacement_char,
            });
        }
        if self.max_filename_length < 8 {
            return Err(NamingSanitizerError::InvalidMaxLength {
                max_length: self.max_filename_length,
                minimum: 8,
            });
        }
        let fallback_trimmed = self.fallback_stem.trim();
        if fallback_trimmed.is_empty()
            || fallback_trimmed
                .chars()
                .any(|c| self.platform.is_illegal_char(c))
            || is_dot_segment(fallback_trimmed)
        {
            return Err(NamingSanitizerError::InvalidFallbackStem);
        }
        Ok(())
    }

    pub fn sanitize_stem(&self, raw: &str) -> Result<SanitizedStemResult, NamingSanitizerError> {
        self.validate()?;
        let mut actions = BTreeSet::new();
        let mut buf = String::with_capacity(raw.len());

        for ch in raw.chars() {
            if ch == '\0' || ch.is_control() {
                if self.platform.is_illegal_char(ch) {
                    actions.insert(SanitizationAction::RemovedControlChar);
                } else {
                    actions.insert(SanitizationAction::RemovedControlChar);
                }
                continue;
            }
            if self.platform.is_illegal_char(ch) {
                buf.push(self.replacement_char);
                actions.insert(SanitizationAction::ReplacedIllegalChar);
                continue;
            }
            if ch.is_whitespace() {
                if self.space_to_separator {
                    buf.push(self.replacement_char);
                    actions.insert(SanitizationAction::NormalizedWhitespace);
                } else if self.normalize_whitespace {
                    if ch != ' ' {
                        actions.insert(SanitizationAction::NormalizedWhitespace);
                    }
                    buf.push(' ');
                } else {
                    buf.push(ch);
                }
                continue;
            }
            buf.push(ch);
        }

        if self.normalize_whitespace && !self.space_to_separator {
            let collapsed = collapse_char(&buf, ' ');
            if collapsed != buf {
                actions.insert(SanitizationAction::NormalizedWhitespace);
                buf = collapsed;
            }
        }

        if self.collapse_separators {
            let collapsed = collapse_char(&buf, self.replacement_char);
            if collapsed != buf {
                actions.insert(SanitizationAction::CollapsedSeparator);
                buf = collapsed;
            }
        }

        if self.platform.trims_trailing_dot_and_space() {
            let trimmed = buf
                .trim_matches(|c: char| c == ' ')
                .trim_end_matches(|c: char| c == '.' || c == ' ')
                .to_string();
            if trimmed != buf {
                actions.insert(SanitizationAction::TrimmedEdgeDotOrSpace);
                buf = trimmed;
            }
        } else {
            let trimmed = buf.trim_matches(' ').to_string();
            if trimmed != buf {
                actions.insert(SanitizationAction::TrimmedEdgeDotOrSpace);
                buf = trimmed;
            }
        }

        if self.trim_edge_separators {
            let trimmed = buf.trim_matches(self.replacement_char).to_string();
            if trimmed != buf {
                actions.insert(SanitizationAction::TrimmedEdgeSeparator);
                buf = trimmed;
            }
        }

        if is_dot_segment(&buf) {
            buf = format!("{}{}", self.replacement_char, self.fallback_stem);
            actions.insert(SanitizationAction::NeutralizedDotSegment);
        }

        if buf.is_empty() {
            buf = self.fallback_stem.clone();
            actions.insert(SanitizationAction::FallbackApplied);
        }

        if self.platform.checks_windows_reserved() && is_windows_reserved_name(&buf) {
            let prefix = if self.reserved_prefix.is_empty() {
                "_"
            } else {
                self.reserved_prefix.as_str()
            };
            buf = format!("{}{}", prefix, buf);
            actions.insert(SanitizationAction::EscapedReservedDeviceName);
        }

        Ok(SanitizedStemResult {
            value: buf,
            actions: actions.into_iter().collect(),
        })
    }

    pub fn normalize_extension(&self, raw_ext: &str) -> Result<String, NamingSanitizerError> {
        let trimmed = raw_ext.trim().trim_start_matches('.');
        if trimmed.is_empty() {
            return Err(NamingSanitizerError::EmptyExtension);
        }
        if trimmed
            .chars()
            .any(|c| c.is_control() || c.is_whitespace() || self.platform.is_illegal_char(c))
        {
            return Err(NamingSanitizerError::InvalidExtension {
                extension: raw_ext.to_string(),
            });
        }
        Ok(trimmed.to_ascii_lowercase())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SanitizedStemResult {
    pub value: String,
    pub actions: Vec<SanitizationAction>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CollisionStrategy {
    SuffixUnderscore,
    SuffixHyphen,
    SuffixParens,
    PrefixNumber,
    Reject,
}

impl CollisionStrategy {
    pub fn format_with_number(self, stem: &str, number: usize, min_digits: usize) -> String {
        let num_str = format_padded_number(number, min_digits);
        match self {
            Self::SuffixUnderscore => format!("{}_{}", stem, num_str),
            Self::SuffixHyphen => format!("{}-{}", stem, num_str),
            Self::SuffixParens => format!("{} ({})", stem, num_str),
            Self::PrefixNumber => format!("{}_{}", num_str, stem),
            Self::Reject => stem.to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollisionPolicy {
    pub strategy: CollisionStrategy,
    pub start_index: usize,
    pub step: usize,
    pub min_digits: usize,
    pub always_number: bool,
    pub number_first_on_collision: bool,
    pub case_insensitive: bool,
}

impl CollisionPolicy {
    pub fn default_numbered() -> Self {
        Self {
            strategy: CollisionStrategy::SuffixUnderscore,
            start_index: 1,
            step: 1,
            min_digits: 2,
            always_number: false,
            number_first_on_collision: false,
            case_insensitive: true,
        }
    }

    pub fn validate(&self) -> Result<(), NamingSanitizerError> {
        if self.step == 0 {
            return Err(NamingSanitizerError::InvalidCounterStep);
        }
        Ok(())
    }

    pub fn normalization_key(&self, file_name: &str) -> String {
        if self.case_insensitive {
            file_name.to_lowercase()
        } else {
            file_name.to_string()
        }
    }

    pub fn max_number_affix_units(&self, unit: LengthLimitUnit) -> usize {
        let sample = self
            .strategy
            .format_with_number("", 9999, self.min_digits.max(4));
        unit.measure(&sample)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StemExportRequest {
    pub entry_id: String,
    pub extension: String,
    pub context: StemTokenContext,
}

impl StemExportRequest {
    pub fn new(
        entry_id: impl Into<String>,
        extension: impl Into<String>,
        context: StemTokenContext,
    ) -> Self {
        Self {
            entry_id: entry_id.into(),
            extension: extension.into(),
            context,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportManifestEntry {
    pub entry_id: String,
    pub raw_expanded: String,
    pub sanitized_stem: String,
    pub final_stem: String,
    pub extension: String,
    pub file_name: String,
    pub measured_length: usize,
    pub collision_number: Option<usize>,
    pub actions: Vec<SanitizationAction>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportManifest {
    pub platform: TargetPlatform,
    pub template_raw: String,
    pub length_unit: LengthLimitUnit,
    pub entries: Vec<ExportManifestEntry>,
    pub fingerprint: u64,
}

impl ExportManifest {
    pub fn compute_fingerprint(&self) -> u64 {
        let mut hash = 0xcbf29ce484222325u64;
        fn_hash_str(&mut hash, self.platform.label_zh());
        fn_hash_byte(&mut hash, b'|');
        fn_hash_str(&mut hash, &self.template_raw);
        fn_hash_byte(&mut hash, b'|');
        fn_hash_byte(
            &mut hash,
            match self.length_unit {
                LengthLimitUnit::Utf8Bytes => 1,
                LengthLimitUnit::Utf16CodeUnits => 2,
                LengthLimitUnit::Chars => 3,
            },
        );
        for entry in &self.entries {
            fn_hash_byte(&mut hash, b'\n');
            fn_hash_str(&mut hash, &entry.entry_id);
            fn_hash_byte(&mut hash, b':');
            fn_hash_str(&mut hash, &entry.file_name);
            fn_hash_byte(&mut hash, b':');
            fn_hash_str(&mut hash, &entry.measured_length.to_string());
            fn_hash_byte(&mut hash, b':');
            if let Some(num) = entry.collision_number {
                fn_hash_str(&mut hash, &num.to_string());
            } else {
                fn_hash_byte(&mut hash, b'-');
            }
            for action in &entry.actions {
                fn_hash_byte(&mut hash, b',');
                fn_hash_str(&mut hash, action.label_zh());
            }
        }
        hash
    }

    pub fn verify_integrity(&self) -> Result<(), NamingSanitizerError> {
        let actual = self.compute_fingerprint();
        if actual != self.fingerprint {
            return Err(NamingSanitizerError::ManifestFingerprintMismatch {
                expected: self.fingerprint,
                actual,
            });
        }
        Ok(())
    }

    pub fn summarize_zh(&self) -> String {
        let total = self.entries.len();
        let renamed_count = self
            .entries
            .iter()
            .filter(|e| e.collision_number.is_some())
            .count();
        let sanitized_count = self
            .entries
            .iter()
            .filter(|e| !e.actions.is_empty())
            .count();
        format!(
            "平台: {} | 模板: {} | 总条目: {} | 触发净化: {} | 触发重名编号: {} | 指纹: 0x{:016x}",
            self.platform.label_zh(),
            self.template_raw,
            total,
            sanitized_count,
            renamed_count,
            self.fingerprint
        )
    }
}

pub fn plan_stem_exports(
    template: &NamingTemplate,
    registry: &TokenRegistry,
    sanitization: &SanitizationPolicy,
    collision: &CollisionPolicy,
    requests: &[StemExportRequest],
    existing_file_names: &BTreeSet<String>,
) -> Result<ExportManifest, NamingSanitizerError> {
    sanitization.validate()?;
    collision.validate()?;
    template.validate_against(registry)?;

    let mut seen_ids = BTreeSet::new();
    let mut base_counts: BTreeMap<String, usize> = BTreeMap::new();
    struct Prepared {
        entry_id: String,
        raw_expanded: String,
        sanitized_stem: String,
        extension: String,
        actions: Vec<SanitizationAction>,
    }

    let mut prepared_list = Vec::with_capacity(requests.len());
    for req in requests {
        if req.entry_id.trim().is_empty() {
            return Err(NamingSanitizerError::EmptyEntryId);
        }
        if !seen_ids.insert(req.entry_id.clone()) {
            return Err(NamingSanitizerError::DuplicateEntryId {
                entry_id: req.entry_id.clone(),
            });
        }
        let ext = sanitization.normalize_extension(&req.extension)?;
        let raw_expanded = template.expand(registry, &req.context)?;
        let sanitized = sanitization.sanitize_stem(&raw_expanded)?;
        let base_full = format!("{}.{}", sanitized.value, ext);
        let key = collision.normalization_key(&base_full);
        *base_counts.entry(key).or_insert(0) += 1;
        prepared_list.push(Prepared {
            entry_id: req.entry_id.clone(),
            raw_expanded,
            sanitized_stem: sanitized.value,
            extension: ext,
            actions: sanitized.actions,
        });
    }

    let mut occupied = BTreeSet::new();
    for existing in existing_file_names {
        occupied.insert(collision.normalization_key(existing));
    }

    let mut entries = Vec::with_capacity(prepared_list.len());
    for prep in prepared_list {
        let ext_part = format!(".{}", prep.extension);
        let ext_units = sanitization.length_unit.measure(&ext_part);
        let reserve_for_number = if collision.strategy == CollisionStrategy::Reject {
            0
        } else {
            collision.max_number_affix_units(sanitization.length_unit)
        };
        if ext_units >= sanitization.max_filename_length {
            return Err(NamingSanitizerError::BudgetExhausted {
                entry_id: prep.entry_id,
                required: ext_units.saturating_add(1),
                max_length: sanitization.max_filename_length,
            });
        }

        let base_full = format!("{}{}", prep.sanitized_stem, ext_part);
        let base_key = collision.normalization_key(&base_full);
        let group_size = base_counts.get(&base_key).copied().unwrap_or(1);
        let force_number = collision.always_number
            || (collision.number_first_on_collision
                && (group_size > 1 || occupied.contains(&base_key)));

        let mut action_set: BTreeSet<SanitizationAction> = prep.actions.into_iter().collect();
        let unnumbered_stem_budget = sanitization.max_filename_length.saturating_sub(ext_units);
        let numbered_stem_budget = sanitization
            .max_filename_length
            .saturating_sub(ext_units)
            .saturating_sub(reserve_for_number);

        let (final_stem, collision_number) = if !force_number {
            let truncated = trim_stem_after_truncate(
                sanitization,
                &prep.sanitized_stem,
                unnumbered_stem_budget,
                &mut action_set,
            );
            let candidate = format!("{}{}", truncated, ext_part);
            let candidate_key = collision.normalization_key(&candidate);
            if !occupied.contains(&candidate_key) {
                occupied.insert(candidate_key);
                (truncated, None)
            } else {
                if collision.strategy == CollisionStrategy::Reject {
                    return Err(NamingSanitizerError::CollisionDetected {
                        file_name: candidate,
                        entry_id: prep.entry_id,
                    });
                }
                if numbered_stem_budget == 0 {
                    return Err(NamingSanitizerError::BudgetExhausted {
                        entry_id: prep.entry_id,
                        required: ext_units
                            .saturating_add(reserve_for_number)
                            .saturating_add(1),
                        max_length: sanitization.max_filename_length,
                    });
                }
                allocate_numbered(
                    sanitization,
                    collision,
                    &prep.entry_id,
                    &prep.sanitized_stem,
                    &ext_part,
                    numbered_stem_budget,
                    &mut occupied,
                    &mut action_set,
                )?
            }
        } else {
            if collision.strategy == CollisionStrategy::Reject && occupied.contains(&base_key) {
                return Err(NamingSanitizerError::CollisionDetected {
                    file_name: base_full,
                    entry_id: prep.entry_id,
                });
            }
            if numbered_stem_budget == 0 {
                return Err(NamingSanitizerError::BudgetExhausted {
                    entry_id: prep.entry_id,
                    required: ext_units
                        .saturating_add(reserve_for_number)
                        .saturating_add(1),
                    max_length: sanitization.max_filename_length,
                });
            }
            allocate_numbered(
                sanitization,
                collision,
                &prep.entry_id,
                &prep.sanitized_stem,
                &ext_part,
                numbered_stem_budget,
                &mut occupied,
                &mut action_set,
            )?
        };

        let file_name = format!("{}{}", final_stem, ext_part);
        let measured_length = sanitization.length_unit.measure(&file_name);
        entries.push(ExportManifestEntry {
            entry_id: prep.entry_id,
            raw_expanded: prep.raw_expanded,
            sanitized_stem: prep.sanitized_stem,
            final_stem,
            extension: prep.extension,
            file_name,
            measured_length,
            collision_number,
            actions: action_set.into_iter().collect(),
        });
    }

    let mut manifest = ExportManifest {
        platform: sanitization.platform,
        template_raw: template.raw().to_string(),
        length_unit: sanitization.length_unit,
        entries,
        fingerprint: 0,
    };
    manifest.fingerprint = manifest.compute_fingerprint();
    Ok(manifest)
}

#[allow(clippy::too_many_arguments)]
fn allocate_numbered(
    sanitization: &SanitizationPolicy,
    collision: &CollisionPolicy,
    entry_id: &str,
    sanitized_stem: &str,
    ext_part: &str,
    stem_budget: usize,
    occupied: &mut BTreeSet<String>,
    action_set: &mut BTreeSet<SanitizationAction>,
) -> Result<(String, Option<usize>), NamingSanitizerError> {
    let base_stem = trim_stem_after_truncate(sanitization, sanitized_stem, stem_budget, action_set);
    let mut current = collision.start_index;
    loop {
        let candidate_stem =
            collision
                .strategy
                .format_with_number(&base_stem, current, collision.min_digits);
        let candidate_file = format!("{}{}", candidate_stem, ext_part);
        let key = collision.normalization_key(&candidate_file);
        if !occupied.contains(&key) {
            occupied.insert(key);
            return Ok((candidate_stem, Some(current)));
        }
        current = current.checked_add(collision.step).ok_or_else(|| {
            NamingSanitizerError::CollisionDetected {
                file_name: candidate_file,
                entry_id: entry_id.to_string(),
            }
        })?;
    }
}

fn trim_stem_after_truncate(
    sanitization: &SanitizationPolicy,
    stem: &str,
    max_units: usize,
    action_set: &mut BTreeSet<SanitizationAction>,
) -> String {
    if sanitization.length_unit.measure(stem) <= max_units {
        return stem.to_string();
    }
    action_set.insert(SanitizationAction::TruncatedToLimit);
    let mut cut = sanitization.length_unit.truncate_to(stem, max_units);
    if sanitization.platform.trims_trailing_dot_and_space() {
        cut = cut.trim_end_matches(['.', ' ']).to_string();
    } else {
        cut = cut.trim_end_matches(' ').to_string();
    }
    if sanitization.trim_edge_separators {
        cut = cut
            .trim_end_matches(sanitization.replacement_char)
            .to_string();
    }
    if cut.is_empty() {
        action_set.insert(SanitizationAction::FallbackApplied);
        sanitization
            .length_unit
            .truncate_to(&sanitization.fallback_stem, max_units)
    } else {
        cut
    }
}

pub fn is_windows_reserved_name(name: &str) -> bool {
    let base = name.split('.').next().unwrap_or(name).trim_end();
    if base.is_empty() {
        return false;
    }
    let upper = base.to_ascii_uppercase();
    if matches!(
        upper.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$" | "CLOCK$"
    ) {
        return true;
    }
    if let Some(num) = upper.strip_prefix("COM") {
        return matches!(num, "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9");
    }
    if let Some(num) = upper.strip_prefix("LPT") {
        return matches!(num, "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9");
    }
    false
}

fn is_dot_segment(name: &str) -> bool {
    name == "." || name == ".."
}

fn is_valid_token_name(name: &str) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !(first.is_ascii_alphabetic() || first == '_') {
        return false;
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.')
}

fn collapse_char(input: &str, target: char) -> String {
    let mut out = String::with_capacity(input.len());
    let mut prev_is_target = false;
    for ch in input.chars() {
        if ch == target {
            if !prev_is_target {
                out.push(ch);
            }
            prev_is_target = true;
        } else {
            out.push(ch);
            prev_is_target = false;
        }
    }
    out
}

fn slugify(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut prev_dash = true;
    for ch in input.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash {
            out.push('-');
            prev_dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    out
}

fn format_padded_number(number: usize, min_digits: usize) -> String {
    let s = number.to_string();
    if s.len() >= min_digits {
        s
    } else {
        let mut out = String::with_capacity(min_digits);
        for _ in 0..(min_digits - s.len()) {
            out.push('0');
        }
        out.push_str(&s);
        out
    }
}

fn fn_hash_byte(hash: &mut u64, byte: u8) {
    *hash ^= u64::from(byte);
    *hash = hash.wrapping_mul(0x100000001b3u64);
}

fn fn_hash_str(hash: &mut u64, s: &str) {
    for b in s.as_bytes() {
        fn_hash_byte(hash, *b);
    }
}

#[cfg(test)]
mod tests;
