use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PluralCategory {
    Zero,
    One,
    Two,
    Few,
    Many,
    Other,
}

impl PluralCategory {
    pub fn as_keyword(self) -> &'static str {
        match self {
            Self::Zero => "zero",
            Self::One => "one",
            Self::Two => "two",
            Self::Few => "few",
            Self::Many => "many",
            Self::Other => "other",
        }
    }

    pub fn parse_keyword(raw: &str) -> Option<Self> {
        match raw.trim() {
            "zero" => Some(Self::Zero),
            "one" => Some(Self::One),
            "two" => Some(Self::Two),
            "few" => Some(Self::Few),
            "many" => Some(Self::Many),
            "other" => Some(Self::Other),
            _ => None,
        }
    }

    pub fn all() -> [Self; 6] {
        [
            Self::Zero,
            Self::One,
            Self::Two,
            Self::Few,
            Self::Many,
            Self::Other,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PluralRuleKind {
    Cardinal,
    Ordinal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PlaceholderPolicy {
    KeepMissing,
    RejectMissing,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PluralSelector {
    Exact(u64),
    Category(PluralCategory),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MessageToken {
    Literal(String),
    Placeholder(String),
    Pound,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PluralCatalogError {
    InvalidLocaleTag(String),
    InvalidNumber(String),
    EmptyMessageId,
    EmptyPattern(String),
    InvalidPatternSyntax {
        message_id: String,
        detail: String,
    },
    DuplicateSelector {
        message_id: String,
        selector: String,
    },
    MissingOtherBranch {
        message_id: String,
    },
    InvalidOffset {
        message_id: String,
        raw: String,
    },
    NestingLimitExceeded {
        message_id: String,
        limit: usize,
    },
    DuplicateLocale(String),
    DuplicateMessageId {
        locale: String,
        message_id: String,
    },
    LocaleNotFound(String),
    MessageNotFound {
        locale: String,
        message_id: String,
    },
    MissingPlaceholder {
        message_id: String,
        placeholder: String,
    },
    EmptyCatalog,
}

impl fmt::Display for PluralCatalogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidLocaleTag(tag) => write!(f, "无效的语言区域标签：{tag}"),
            Self::InvalidNumber(raw) => write!(f, "无效的复数数值：{raw}"),
            Self::EmptyMessageId => write!(f, "消息标识符不能为空"),
            Self::EmptyPattern(id) => write!(f, "消息“{id}”的复数模式不能为空"),
            Self::InvalidPatternSyntax { message_id, detail } => {
                write!(f, "消息“{message_id}”的复数语法错误：{detail}")
            }
            Self::DuplicateSelector {
                message_id,
                selector,
            } => write!(f, "消息“{message_id}”存在重复选择器：{selector}"),
            Self::MissingOtherBranch { message_id } => {
                write!(f, "消息“{message_id}”缺少必需的 other 分支")
            }
            Self::InvalidOffset { message_id, raw } => {
                write!(f, "消息“{message_id}”的偏移量无效：{raw}")
            }
            Self::NestingLimitExceeded { message_id, limit } => {
                write!(f, "消息“{message_id}”超出最大嵌套深度限制：{limit}")
            }
            Self::DuplicateLocale(locale) => write!(f, "目录中存在重复语言区域：{locale}"),
            Self::DuplicateMessageId { locale, message_id } => {
                write!(f, "语言区域“{locale}”存在重复消息标识符：{message_id}")
            }
            Self::LocaleNotFound(locale) => write!(f, "未找到语言区域：{locale}"),
            Self::MessageNotFound { locale, message_id } => {
                write!(
                    f,
                    "语言区域“{locale}”及其回退链中均未找到消息：{message_id}"
                )
            }
            Self::MissingPlaceholder {
                message_id,
                placeholder,
            } => write!(f, "消息“{message_id}”缺少占位符参数：{placeholder}"),
            Self::EmptyCatalog => write!(f, "复数目录不能为空"),
        }
    }
}

impl std::error::Error for PluralCatalogError {}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LocaleTag {
    language: String,
    script: Option<String>,
    region: Option<String>,
    variants: Vec<String>,
}

impl LocaleTag {
    pub fn parse(raw: &str) -> Result<Self, PluralCatalogError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(PluralCatalogError::InvalidLocaleTag(raw.to_string()));
        }
        let normalized = trimmed.replace('_', "-");
        let mut parts = normalized.split('-');
        let lang_raw = match parts.next() {
            Some(part) if !part.is_empty() => part,
            _ => return Err(PluralCatalogError::InvalidLocaleTag(raw.to_string())),
        };
        if !(2..=3).contains(&lang_raw.len()) || !lang_raw.bytes().all(|b| b.is_ascii_alphabetic())
        {
            return Err(PluralCatalogError::InvalidLocaleTag(raw.to_string()));
        }
        let language = lang_raw.to_ascii_lowercase();
        let mut script: Option<String> = None;
        let mut region: Option<String> = None;
        let mut variants = Vec::new();
        let mut saw_region = false;
        let mut saw_variant = false;

        for part in parts {
            if part.is_empty() || !part.bytes().all(|b| b.is_ascii_alphanumeric()) {
                return Err(PluralCatalogError::InvalidLocaleTag(raw.to_string()));
            }
            if part.len() == 4
                && part.bytes().all(|b| b.is_ascii_alphabetic())
                && script.is_none()
                && !saw_region
                && !saw_variant
            {
                let mut chars = part.chars();
                let mut titled = String::with_capacity(4);
                if let Some(first) = chars.next() {
                    titled.push(first.to_ascii_uppercase());
                    for ch in chars {
                        titled.push(ch.to_ascii_lowercase());
                    }
                }
                script = Some(titled);
            } else if ((part.len() == 2 && part.bytes().all(|b| b.is_ascii_alphabetic()))
                || (part.len() == 3 && part.bytes().all(|b| b.is_ascii_digit())))
                && !saw_region
                && !saw_variant
            {
                region = Some(part.to_ascii_uppercase());
                saw_region = true;
            } else if (5..=8).contains(&part.len())
                || (part.len() == 4 && part.bytes().next().is_some_and(|b| b.is_ascii_digit()))
            {
                variants.push(part.to_ascii_lowercase());
                saw_variant = true;
            } else {
                return Err(PluralCatalogError::InvalidLocaleTag(raw.to_string()));
            }
        }

        Ok(Self {
            language,
            script,
            region,
            variants,
        })
    }

    pub fn language(&self) -> &str {
        &self.language
    }

    pub fn script(&self) -> Option<&str> {
        self.script.as_deref()
    }

    pub fn region(&self) -> Option<&str> {
        self.region.as_deref()
    }

    pub fn variants(&self) -> &[String] {
        &self.variants
    }

    pub fn canonical(&self) -> String {
        let mut out = self.language.clone();
        if let Some(script) = &self.script {
            out.push('-');
            out.push_str(script);
        }
        if let Some(region) = &self.region {
            out.push('-');
            out.push_str(region);
        }
        for variant in &self.variants {
            out.push('-');
            out.push_str(variant);
        }
        out
    }

    pub fn fallback_chain(&self, default_locale: Option<&LocaleTag>) -> Vec<String> {
        let mut chain = Vec::new();
        let mut push_unique = |tag: String| {
            if !chain.iter().any(|existing| existing == &tag) {
                chain.push(tag);
            }
        };

        push_unique(self.canonical());
        if !self.variants.is_empty() {
            let mut count = self.variants.len();
            while count > 0 {
                count -= 1;
                let parent = Self {
                    language: self.language.clone(),
                    script: self.script.clone(),
                    region: self.region.clone(),
                    variants: self.variants[..count].to_vec(),
                };
                push_unique(parent.canonical());
            }
        }
        if self.script.is_some() && self.region.is_some() {
            let without_region = Self {
                language: self.language.clone(),
                script: self.script.clone(),
                region: None,
                variants: Vec::new(),
            };
            push_unique(without_region.canonical());
        }
        push_unique(self.language.clone());
        if let Some(default_tag) = default_locale {
            push_unique(default_tag.canonical());
            push_unique(default_tag.language.clone());
        }
        chain
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluralOperands {
    is_negative: bool,
    integer_part: u64,
    v_fraction_digits: usize,
    w_fraction_digits_no_trailing: usize,
    f_fraction_int: u64,
    t_fraction_int_no_trailing: u64,
    formatted: String,
}

impl PluralOperands {
    pub fn from_unsigned(value: u64) -> Self {
        Self {
            is_negative: false,
            integer_part: value,
            v_fraction_digits: 0,
            w_fraction_digits_no_trailing: 0,
            f_fraction_int: 0,
            t_fraction_int_no_trailing: 0,
            formatted: value.to_string(),
        }
    }

    pub fn from_integer(value: i64) -> Self {
        let is_negative = value < 0;
        let abs = value.unsigned_abs();
        Self {
            is_negative,
            integer_part: abs,
            v_fraction_digits: 0,
            w_fraction_digits_no_trailing: 0,
            f_fraction_int: 0,
            t_fraction_int_no_trailing: 0,
            formatted: value.to_string(),
        }
    }

    pub fn parse_decimal(raw: &str) -> Result<Self, PluralCatalogError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(PluralCatalogError::InvalidNumber(raw.to_string()));
        }
        let (is_negative, rest) = if let Some(stripped) = trimmed.strip_prefix('-') {
            (true, stripped)
        } else if let Some(stripped) = trimmed.strip_prefix('+') {
            (false, stripped)
        } else {
            (false, trimmed)
        };
        if rest.is_empty() {
            return Err(PluralCatalogError::InvalidNumber(raw.to_string()));
        }
        let mut split = rest.split('.');
        let int_raw = match split.next() {
            Some(part) if !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()) => part,
            _ => return Err(PluralCatalogError::InvalidNumber(raw.to_string())),
        };
        let frac_raw = match split.next() {
            Some(part) => {
                if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
                    return Err(PluralCatalogError::InvalidNumber(raw.to_string()));
                }
                Some(part)
            }
            None => None,
        };
        if split.next().is_some() {
            return Err(PluralCatalogError::InvalidNumber(raw.to_string()));
        }
        let integer_part = int_raw
            .parse::<u64>()
            .map_err(|_| PluralCatalogError::InvalidNumber(raw.to_string()))?;

        let (v, w, f, t) = if let Some(frac) = frac_raw {
            let v_count = frac.len();
            let f_val = frac
                .parse::<u64>()
                .map_err(|_| PluralCatalogError::InvalidNumber(raw.to_string()))?;
            let frac_trimmed = frac.trim_end_matches('0');
            let w_count = frac_trimmed.len();
            let t_val = if frac_trimmed.is_empty() {
                0
            } else {
                frac_trimmed
                    .parse::<u64>()
                    .map_err(|_| PluralCatalogError::InvalidNumber(raw.to_string()))?
            };
            (v_count, w_count, f_val, t_val)
        } else {
            (0, 0, 0, 0)
        };

        let mut formatted = String::new();
        if is_negative && (integer_part != 0 || f != 0) {
            formatted.push('-');
        }
        formatted.push_str(&integer_part.to_string());
        if let Some(frac) = frac_raw {
            formatted.push('.');
            formatted.push_str(frac);
        }

        Ok(Self {
            is_negative: is_negative && (integer_part != 0 || f != 0),
            integer_part,
            v_fraction_digits: v,
            w_fraction_digits_no_trailing: w,
            f_fraction_int: f,
            t_fraction_int_no_trailing: t,
            formatted,
        })
    }

    pub fn is_negative(&self) -> bool {
        self.is_negative
    }

    pub fn integer_part(&self) -> u64 {
        self.integer_part
    }

    pub fn v_fraction_digits(&self) -> usize {
        self.v_fraction_digits
    }

    pub fn w_fraction_digits_no_trailing(&self) -> usize {
        self.w_fraction_digits_no_trailing
    }

    pub fn f_fraction_int(&self) -> u64 {
        self.f_fraction_int
    }

    pub fn t_fraction_int_no_trailing(&self) -> u64 {
        self.t_fraction_int_no_trailing
    }

    pub fn exact_unsigned(&self) -> Option<u64> {
        if !self.is_negative && self.f_fraction_int == 0 {
            Some(self.integer_part)
        } else {
            None
        }
    }

    pub fn is_exact_int(&self, target: u64) -> bool {
        self.exact_unsigned() == Some(target)
    }

    pub fn formatted(&self) -> &str {
        &self.formatted
    }

    pub fn apply_offset(&self, offset: u64) -> Self {
        if offset == 0 {
            return self.clone();
        }
        let (is_negative, integer_part) = if self.is_negative {
            (true, self.integer_part.saturating_add(offset))
        } else if self.integer_part >= offset {
            (false, self.integer_part - offset)
        } else if self.f_fraction_int == 0 {
            (true, offset - self.integer_part)
        } else {
            (true, offset - self.integer_part - 1)
        };
        let mut formatted = String::new();
        if is_negative && (integer_part != 0 || self.f_fraction_int != 0) {
            formatted.push('-');
        }
        formatted.push_str(&integer_part.to_string());
        if self.v_fraction_digits > 0 {
            formatted.push('.');
            let frac_text = self.f_fraction_int.to_string();
            for _ in 0..self.v_fraction_digits.saturating_sub(frac_text.len()) {
                formatted.push('0');
            }
            formatted.push_str(&frac_text);
        }
        Self {
            is_negative: is_negative && (integer_part != 0 || self.f_fraction_int != 0),
            integer_part,
            v_fraction_digits: self.v_fraction_digits,
            w_fraction_digits_no_trailing: self.w_fraction_digits_no_trailing,
            f_fraction_int: self.f_fraction_int,
            t_fraction_int_no_trailing: self.t_fraction_int_no_trailing,
            formatted,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluralRuleOverride {
    language: String,
    kind: PluralRuleKind,
    exact_map: BTreeMap<u64, PluralCategory>,
    fallback: PluralCategory,
}

impl PluralRuleOverride {
    pub fn new(
        language: &str,
        kind: PluralRuleKind,
        fallback: PluralCategory,
    ) -> Result<Self, PluralCatalogError> {
        let tag = LocaleTag::parse(language)?;
        Ok(Self {
            language: tag.language,
            kind,
            exact_map: BTreeMap::new(),
            fallback,
        })
    }

    pub fn with_exact(mut self, value: u64, category: PluralCategory) -> Self {
        self.exact_map.insert(value, category);
        self
    }

    pub fn language(&self) -> &str {
        &self.language
    }

    pub fn kind(&self) -> PluralRuleKind {
        self.kind
    }

    pub fn select(&self, operands: &PluralOperands) -> PluralCategory {
        if let Some(exact) = operands.exact_unsigned()
            && let Some(cat) = self.exact_map.get(&exact)
        {
            return *cat;
        }
        self.fallback
    }
}

pub fn select_builtin_category(
    locale: &LocaleTag,
    kind: PluralRuleKind,
    operands: &PluralOperands,
) -> PluralCategory {
    let i = operands.integer_part;
    let v = operands.v_fraction_digits;
    let f = operands.f_fraction_int;
    let mod10 = i % 10;
    let mod100 = i % 100;

    match kind {
        PluralRuleKind::Ordinal => match locale.language.as_str() {
            "en" => {
                if v == 0 {
                    if mod10 == 1 && mod100 != 11 {
                        PluralCategory::One
                    } else if mod10 == 2 && mod100 != 12 {
                        PluralCategory::Two
                    } else if mod10 == 3 && mod100 != 13 {
                        PluralCategory::Few
                    } else {
                        PluralCategory::Other
                    }
                } else {
                    PluralCategory::Other
                }
            }
            "fr" => {
                if i == 1 && f == 0 {
                    PluralCategory::One
                } else {
                    PluralCategory::Other
                }
            }
            _ => PluralCategory::Other,
        },
        PluralRuleKind::Cardinal => match locale.language.as_str() {
            "zh" | "ja" | "ko" | "vi" | "th" | "id" | "ms" => PluralCategory::Other,
            "en" | "de" | "nl" | "it" | "es" | "pt" | "sv" | "da" | "nb" | "no" => {
                if i == 1 && v == 0 {
                    PluralCategory::One
                } else {
                    PluralCategory::Other
                }
            }
            "fr" => {
                if i == 0 || i == 1 {
                    PluralCategory::One
                } else {
                    PluralCategory::Other
                }
            }
            "ru" | "uk" => {
                if v == 0 && mod10 == 1 && mod100 != 11 {
                    PluralCategory::One
                } else if v == 0 && (2..=4).contains(&mod10) && !(12..=14).contains(&mod100) {
                    PluralCategory::Few
                } else if (v == 0 && mod10 == 0)
                    || (v == 0 && (5..=9).contains(&mod10))
                    || (v == 0 && (11..=14).contains(&mod100))
                {
                    PluralCategory::Many
                } else {
                    PluralCategory::Other
                }
            }
            "pl" => {
                if i == 1 && v == 0 {
                    PluralCategory::One
                } else if v == 0 && (2..=4).contains(&mod10) && !(12..=14).contains(&mod100) {
                    PluralCategory::Few
                } else if (v == 0 && i != 1 && (0..=1).contains(&mod10))
                    || (v == 0 && (5..=9).contains(&mod10))
                    || (v == 0 && (12..=14).contains(&mod100))
                {
                    PluralCategory::Many
                } else {
                    PluralCategory::Other
                }
            }
            "ar" => {
                if operands.is_exact_int(0) {
                    PluralCategory::Zero
                } else if operands.is_exact_int(1) {
                    PluralCategory::One
                } else if operands.is_exact_int(2) {
                    PluralCategory::Two
                } else if v == 0 && (3..=10).contains(&mod100) {
                    PluralCategory::Few
                } else if v == 0 && (11..=99).contains(&mod100) {
                    PluralCategory::Many
                } else {
                    PluralCategory::Other
                }
            }
            _ => PluralCategory::Other,
        },
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluralPattern {
    message_id: String,
    kind: PluralRuleKind,
    offset: u64,
    exact_branches: BTreeMap<u64, Vec<MessageToken>>,
    category_branches: BTreeMap<PluralCategory, Vec<MessageToken>>,
    placeholders: BTreeSet<String>,
}

impl PluralPattern {
    pub fn parse(
        message_id: &str,
        kind: PluralRuleKind,
        raw: &str,
        max_depth: usize,
    ) -> Result<Self, PluralCatalogError> {
        let id = message_id.trim();
        if id.is_empty() {
            return Err(PluralCatalogError::EmptyMessageId);
        }
        let body = raw.trim();
        if body.is_empty() {
            return Err(PluralCatalogError::EmptyPattern(id.to_string()));
        }

        let chars: Vec<char> = body.chars().collect();
        let mut cursor = 0usize;
        skip_ws(&chars, &mut cursor);

        let mut offset = 0u64;
        if starts_with_chars(&chars, cursor, "offset:") {
            cursor += 7;
            let start = cursor;
            while cursor < chars.len() && chars[cursor].is_ascii_digit() {
                cursor += 1;
            }
            if cursor == start {
                return Err(PluralCatalogError::InvalidOffset {
                    message_id: id.to_string(),
                    raw: body[start..].to_string(),
                });
            }
            let num_str: String = chars[start..cursor].iter().collect();
            offset = num_str
                .parse::<u64>()
                .map_err(|_| PluralCatalogError::InvalidOffset {
                    message_id: id.to_string(),
                    raw: num_str,
                })?;
            skip_ws(&chars, &mut cursor);
        }

        let mut exact_branches = BTreeMap::new();
        let mut category_branches = BTreeMap::new();
        let mut placeholders = BTreeSet::new();

        while cursor < chars.len() {
            skip_ws(&chars, &mut cursor);
            if cursor >= chars.len() {
                break;
            }
            let sel_start = cursor;
            while cursor < chars.len()
                && !chars[cursor].is_whitespace()
                && chars[cursor] != '{'
                && chars[cursor] != '}'
            {
                cursor += 1;
            }
            if cursor == sel_start {
                return Err(PluralCatalogError::InvalidPatternSyntax {
                    message_id: id.to_string(),
                    detail: "缺少选择器标识符".to_string(),
                });
            }
            let selector_raw: String = chars[sel_start..cursor].iter().collect();
            let selector = parse_selector(id, &selector_raw)?;
            skip_ws(&chars, &mut cursor);
            if cursor >= chars.len() || chars[cursor] != '{' {
                return Err(PluralCatalogError::InvalidPatternSyntax {
                    message_id: id.to_string(),
                    detail: format!("选择器“{selector_raw}”后缺少左花括号"),
                });
            }
            cursor += 1;
            let (tokens, branch_placeholders) =
                parse_branch_tokens(id, &chars, &mut cursor, max_depth)?;
            for name in branch_placeholders {
                placeholders.insert(name);
            }
            match selector {
                PluralSelector::Exact(val) => {
                    if exact_branches.contains_key(&val) {
                        return Err(PluralCatalogError::DuplicateSelector {
                            message_id: id.to_string(),
                            selector: selector_raw,
                        });
                    }
                    exact_branches.insert(val, tokens);
                }
                PluralSelector::Category(cat) => {
                    if category_branches.contains_key(&cat) {
                        return Err(PluralCatalogError::DuplicateSelector {
                            message_id: id.to_string(),
                            selector: selector_raw,
                        });
                    }
                    category_branches.insert(cat, tokens);
                }
            }
        }

        if !category_branches.contains_key(&PluralCategory::Other) {
            return Err(PluralCatalogError::MissingOtherBranch {
                message_id: id.to_string(),
            });
        }

        Ok(Self {
            message_id: id.to_string(),
            kind,
            offset,
            exact_branches,
            category_branches,
            placeholders,
        })
    }

    pub fn message_id(&self) -> &str {
        &self.message_id
    }

    pub fn kind(&self) -> PluralRuleKind {
        self.kind
    }

    pub fn offset(&self) -> u64 {
        self.offset
    }

    pub fn placeholders(&self) -> &BTreeSet<String> {
        &self.placeholders
    }

    pub fn exact_selectors(&self) -> BTreeSet<u64> {
        self.exact_branches.keys().copied().collect()
    }

    pub fn categories(&self) -> BTreeSet<PluralCategory> {
        self.category_branches.keys().copied().collect()
    }

    pub fn render(
        &self,
        locale: &LocaleTag,
        operands: &PluralOperands,
        args: &BTreeMap<String, String>,
        placeholder_policy: PlaceholderPolicy,
        override_rule: Option<&PluralRuleOverride>,
    ) -> Result<
        (
            PluralSelector,
            bool,
            String,
            BTreeSet<String>,
            BTreeSet<String>,
        ),
        PluralCatalogError,
    > {
        let adjusted = operands.apply_offset(self.offset);
        let (selector, used_other_fallback, tokens) = if let Some(exact) = operands.exact_unsigned()
            && let Some(branch) = self.exact_branches.get(&exact)
        {
            (PluralSelector::Exact(exact), false, branch)
        } else {
            let category = match override_rule {
                Some(rule) => rule.select(&adjusted),
                None => select_builtin_category(locale, self.kind, &adjusted),
            };
            if let Some(branch) = self.category_branches.get(&category) {
                (PluralSelector::Category(category), false, branch)
            } else if let Some(other_branch) = self.category_branches.get(&PluralCategory::Other) {
                (
                    PluralSelector::Category(PluralCategory::Other),
                    category != PluralCategory::Other,
                    other_branch,
                )
            } else {
                return Err(PluralCatalogError::MissingOtherBranch {
                    message_id: self.message_id.clone(),
                });
            }
        };

        let mut rendered = String::new();
        let mut substituted = BTreeSet::new();
        let mut missing = BTreeSet::new();
        for token in tokens {
            match token {
                MessageToken::Literal(text) => rendered.push_str(text),
                MessageToken::Pound => rendered.push_str(adjusted.formatted()),
                MessageToken::Placeholder(name) => {
                    if let Some(value) = args.get(name) {
                        rendered.push_str(value);
                        substituted.insert(name.clone());
                    } else {
                        match placeholder_policy {
                            PlaceholderPolicy::KeepMissing => {
                                rendered.push('{');
                                rendered.push_str(name);
                                rendered.push('}');
                                missing.insert(name.clone());
                            }
                            PlaceholderPolicy::RejectMissing => {
                                return Err(PluralCatalogError::MissingPlaceholder {
                                    message_id: self.message_id.clone(),
                                    placeholder: name.clone(),
                                });
                            }
                        }
                    }
                }
            }
        }

        Ok((
            selector,
            used_other_fallback,
            rendered,
            substituted,
            missing,
        ))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocaleCatalogBundle {
    locale: LocaleTag,
    version: u32,
    entries: BTreeMap<String, PluralPattern>,
}

impl LocaleCatalogBundle {
    pub fn new(locale: LocaleTag, version: u32) -> Self {
        Self {
            locale,
            version,
            entries: BTreeMap::new(),
        }
    }

    pub fn insert(&mut self, pattern: PluralPattern) -> Result<(), PluralCatalogError> {
        let id = pattern.message_id.clone();
        if self.entries.contains_key(&id) {
            return Err(PluralCatalogError::DuplicateMessageId {
                locale: self.locale.canonical(),
                message_id: id,
            });
        }
        self.entries.insert(id, pattern);
        Ok(())
    }

    pub fn locale(&self) -> &LocaleTag {
        &self.locale
    }

    pub fn version(&self) -> u32 {
        self.version
    }

    pub fn get(&self, message_id: &str) -> Option<&PluralPattern> {
        self.entries.get(message_id)
    }

    pub fn entries(&self) -> &BTreeMap<String, PluralPattern> {
        &self.entries
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluralResolveRequest {
    pub locale: LocaleTag,
    pub message_id: String,
    pub operands: PluralOperands,
    pub args: BTreeMap<String, String>,
    pub placeholder_policy: PlaceholderPolicy,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluralResolveOutcome {
    pub resolved_locale: String,
    pub matched_selector: PluralSelector,
    pub used_fallback_locale: bool,
    pub used_other_fallback: bool,
    pub rendered_text: String,
    pub substituted_placeholders: BTreeSet<String>,
    pub missing_placeholders: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocaleAuditDetail {
    pub locale: String,
    pub missing_messages: BTreeSet<String>,
    pub extra_messages: BTreeSet<String>,
    pub placeholder_mismatches: BTreeMap<String, BTreeSet<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogAuditReport {
    pub default_locale: String,
    pub locale_count: usize,
    pub base_message_count: usize,
    pub details: BTreeMap<String, LocaleAuditDetail>,
    pub digest_fnv1a64: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluralCatalog {
    default_locale: LocaleTag,
    bundles: BTreeMap<String, LocaleCatalogBundle>,
    rule_overrides: BTreeMap<(String, PluralRuleKind), PluralRuleOverride>,
    max_depth: usize,
}

impl PluralCatalog {
    pub fn new(default_locale: LocaleTag, max_depth: usize) -> Self {
        Self {
            default_locale,
            bundles: BTreeMap::new(),
            rule_overrides: BTreeMap::new(),
            max_depth: max_depth.max(1),
        }
    }

    pub fn register_bundle(
        &mut self,
        bundle: LocaleCatalogBundle,
    ) -> Result<(), PluralCatalogError> {
        let key = bundle.locale.canonical();
        if self.bundles.contains_key(&key) {
            return Err(PluralCatalogError::DuplicateLocale(key));
        }
        self.bundles.insert(key, bundle);
        Ok(())
    }

    pub fn register_rule_override(&mut self, rule: PluralRuleOverride) {
        self.rule_overrides
            .insert((rule.language.clone(), rule.kind), rule);
    }

    pub fn default_locale(&self) -> &LocaleTag {
        &self.default_locale
    }

    pub fn max_depth(&self) -> usize {
        self.max_depth
    }

    pub fn bundle(&self, locale: &str) -> Option<&LocaleCatalogBundle> {
        let tag = LocaleTag::parse(locale).ok()?;
        self.bundles.get(&tag.canonical())
    }

    pub fn resolve(
        &self,
        request: &PluralResolveRequest,
    ) -> Result<PluralResolveOutcome, PluralCatalogError> {
        if self.bundles.is_empty() {
            return Err(PluralCatalogError::EmptyCatalog);
        }
        let requested_key = request.locale.canonical();
        let chain = request.locale.fallback_chain(Some(&self.default_locale));
        for candidate in chain {
            if let Some(bundle) = self.bundles.get(&candidate)
                && let Some(pattern) = bundle.get(&request.message_id)
            {
                let override_rule = self
                    .rule_overrides
                    .get(&(bundle.locale.language.clone(), pattern.kind));
                let (selector, used_other_fallback, rendered_text, substituted, missing) = pattern
                    .render(
                        &bundle.locale,
                        &request.operands,
                        &request.args,
                        request.placeholder_policy,
                        override_rule,
                    )?;
                return Ok(PluralResolveOutcome {
                    resolved_locale: candidate.clone(),
                    matched_selector: selector,
                    used_fallback_locale: candidate != requested_key,
                    used_other_fallback,
                    rendered_text,
                    substituted_placeholders: substituted,
                    missing_placeholders: missing,
                });
            }
        }
        Err(PluralCatalogError::MessageNotFound {
            locale: requested_key,
            message_id: request.message_id.clone(),
        })
    }

    pub fn audit_catalog(&self) -> Result<CatalogAuditReport, PluralCatalogError> {
        let default_key = self.default_locale.canonical();
        let base_bundle = self
            .bundles
            .get(&default_key)
            .ok_or_else(|| PluralCatalogError::LocaleNotFound(default_key.clone()))?;
        let base_ids: BTreeSet<String> = base_bundle.entries.keys().cloned().collect();
        let mut details = BTreeMap::new();

        for (locale_key, bundle) in &self.bundles {
            if locale_key == &default_key {
                continue;
            }
            let current_ids: BTreeSet<String> = bundle.entries.keys().cloned().collect();
            let missing_messages: BTreeSet<String> =
                base_ids.difference(&current_ids).cloned().collect();
            let extra_messages: BTreeSet<String> =
                current_ids.difference(&base_ids).cloned().collect();
            let mut placeholder_mismatches = BTreeMap::new();

            for id in base_ids.intersection(&current_ids) {
                if let (Some(base_pat), Some(cur_pat)) =
                    (base_bundle.entries.get(id), bundle.entries.get(id))
                    && base_pat.placeholders != cur_pat.placeholders
                {
                    let diff: BTreeSet<String> = base_pat
                        .placeholders
                        .symmetric_difference(&cur_pat.placeholders)
                        .cloned()
                        .collect();
                    placeholder_mismatches.insert(id.clone(), diff);
                }
            }

            details.insert(
                locale_key.clone(),
                LocaleAuditDetail {
                    locale: locale_key.clone(),
                    missing_messages,
                    extra_messages,
                    placeholder_mismatches,
                },
            );
        }

        let digest_fnv1a64 = self.digest_fnv1a64();
        Ok(CatalogAuditReport {
            default_locale: default_key,
            locale_count: self.bundles.len(),
            base_message_count: base_ids.len(),
            details,
            digest_fnv1a64,
        })
    }

    pub fn digest_fnv1a64(&self) -> u64 {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        let prime: u64 = 0x0100_0000_01b3;
        let mut feed = |bytes: &[u8]| {
            for b in bytes {
                hash ^= u64::from(*b);
                hash = hash.wrapping_mul(prime);
            }
            hash ^= 0xff;
            hash = hash.wrapping_mul(prime);
        };
        feed(self.default_locale.canonical().as_bytes());
        for (locale_key, bundle) in &self.bundles {
            feed(locale_key.as_bytes());
            feed(&bundle.version.to_le_bytes());
            for (msg_id, pattern) in &bundle.entries {
                feed(msg_id.as_bytes());
                feed(&pattern.offset.to_le_bytes());
                for exact in pattern.exact_branches.keys() {
                    feed(b"=");
                    feed(&exact.to_le_bytes());
                }
                for cat in pattern.category_branches.keys() {
                    feed(cat.as_keyword().as_bytes());
                }
            }
        }
        hash
    }
}

fn skip_ws(chars: &[char], cursor: &mut usize) {
    while *cursor < chars.len() && chars[*cursor].is_whitespace() {
        *cursor += 1;
    }
}

fn starts_with_chars(chars: &[char], cursor: usize, needle: &str) -> bool {
    let mut idx = cursor;
    for ch in needle.chars() {
        if idx >= chars.len() || chars[idx] != ch {
            return false;
        }
        idx += 1;
    }
    true
}

fn parse_selector(message_id: &str, raw: &str) -> Result<PluralSelector, PluralCatalogError> {
    if let Some(num_raw) = raw.strip_prefix('=') {
        if num_raw.is_empty() || !num_raw.bytes().all(|b| b.is_ascii_digit()) {
            return Err(PluralCatalogError::InvalidPatternSyntax {
                message_id: message_id.to_string(),
                detail: format!("精确选择器无效：{raw}"),
            });
        }
        let val = num_raw
            .parse::<u64>()
            .map_err(|_| PluralCatalogError::InvalidPatternSyntax {
                message_id: message_id.to_string(),
                detail: format!("精确选择器超出范围：{raw}"),
            })?;
        return Ok(PluralSelector::Exact(val));
    }
    match PluralCategory::parse_keyword(raw) {
        Some(cat) => Ok(PluralSelector::Category(cat)),
        None => Err(PluralCatalogError::InvalidPatternSyntax {
            message_id: message_id.to_string(),
            detail: format!("未知复数分类选择器：{raw}"),
        }),
    }
}

fn parse_branch_tokens(
    message_id: &str,
    chars: &[char],
    cursor: &mut usize,
    max_depth: usize,
) -> Result<(Vec<MessageToken>, BTreeSet<String>), PluralCatalogError> {
    let mut tokens = Vec::new();
    let mut placeholders = BTreeSet::new();
    let mut literal = String::new();
    let mut depth = 1usize;

    let flush_literal = |lit: &mut String, out: &mut Vec<MessageToken>| {
        if !lit.is_empty() {
            out.push(MessageToken::Literal(core::mem::take(lit)));
        }
    };

    while *cursor < chars.len() {
        let ch = chars[*cursor];
        match ch {
            '\'' => {
                *cursor += 1;
                if *cursor < chars.len() && chars[*cursor] == '\'' {
                    literal.push('\'');
                    *cursor += 1;
                } else if *cursor < chars.len()
                    && (chars[*cursor] == '#' || chars[*cursor] == '{' || chars[*cursor] == '}')
                {
                    let mut closed = false;
                    while *cursor < chars.len() {
                        if chars[*cursor] == '\'' {
                            *cursor += 1;
                            if *cursor < chars.len() && chars[*cursor] == '\'' {
                                literal.push('\'');
                                *cursor += 1;
                            } else {
                                closed = true;
                                break;
                            }
                        } else {
                            literal.push(chars[*cursor]);
                            *cursor += 1;
                        }
                    }
                    if !closed {
                        return Err(PluralCatalogError::InvalidPatternSyntax {
                            message_id: message_id.to_string(),
                            detail: "单引号转义未闭合".to_string(),
                        });
                    }
                } else {
                    literal.push('\'');
                }
            }
            '#' => {
                flush_literal(&mut literal, &mut tokens);
                tokens.push(MessageToken::Pound);
                *cursor += 1;
            }
            '{' => {
                depth += 1;
                if depth > max_depth {
                    return Err(PluralCatalogError::NestingLimitExceeded {
                        message_id: message_id.to_string(),
                        limit: max_depth,
                    });
                }
                flush_literal(&mut literal, &mut tokens);
                *cursor += 1;
                let name_start = *cursor;
                while *cursor < chars.len() && chars[*cursor] != '}' {
                    if chars[*cursor] == '{' {
                        return Err(PluralCatalogError::InvalidPatternSyntax {
                            message_id: message_id.to_string(),
                            detail: "占位符内部不允许嵌套花括号".to_string(),
                        });
                    }
                    *cursor += 1;
                }
                if *cursor >= chars.len() {
                    return Err(PluralCatalogError::InvalidPatternSyntax {
                        message_id: message_id.to_string(),
                        detail: "占位符缺少右花括号".to_string(),
                    });
                }
                let name: String = chars[name_start..*cursor].iter().collect();
                let trimmed_name = name.trim();
                if trimmed_name.is_empty()
                    || !trimmed_name
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
                {
                    return Err(PluralCatalogError::InvalidPatternSyntax {
                        message_id: message_id.to_string(),
                        detail: format!("无效的占位符名称：{name}"),
                    });
                }
                placeholders.insert(trimmed_name.to_string());
                tokens.push(MessageToken::Placeholder(trimmed_name.to_string()));
                *cursor += 1;
                depth -= 1;
            }
            '}' => {
                flush_literal(&mut literal, &mut tokens);
                *cursor += 1;
                return Ok((tokens, placeholders));
            }
            _ => {
                literal.push(ch);
                *cursor += 1;
            }
        }
    }

    Err(PluralCatalogError::InvalidPatternSyntax {
        message_id: message_id.to_string(),
        detail: "分支缺少右花括号".to_string(),
    })
}

#[cfg(test)]
mod tests;
