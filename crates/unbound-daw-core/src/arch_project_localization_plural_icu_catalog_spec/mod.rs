use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LocalizationError {
    EmptyLocaleTag,
    InvalidLocaleTag(String),
    EmptyMessageKey,
    InvalidMessageKey(String),
    DuplicateLocaleCatalog(String),
    DuplicateMessageKey {
        locale: String,
        key: String,
    },
    UnknownLocale(String),
    MissingDefaultLocale(String),
    EmptyTemplate {
        locale: String,
        key: String,
    },
    SyntaxError {
        locale: String,
        key: String,
        detail: String,
    },
    UnbalancedBrace {
        locale: String,
        key: String,
        position: usize,
    },
    InvalidPluralCategory(String),
    MissingOtherBranch {
        locale: String,
        key: String,
        argument: String,
    },
    DuplicateBranch {
        locale: String,
        key: String,
        branch: String,
    },
    UnsupportedSelectKind {
        locale: String,
        key: String,
        kind: String,
    },
    MissingArgument {
        key: String,
        name: String,
    },
    ArgumentTypeMismatch {
        key: String,
        name: String,
        expected: String,
        actual: String,
    },
    CyclicFallbackChain(String),
    MessageNotFound {
        key: String,
        checked_locales: Vec<String>,
    },
    SnapshotCorrupted(String),
    SnapshotChecksumMismatch {
        expected: String,
        actual: String,
    },
    InvalidNumberLiteral(String),
}

impl fmt::Display for LocalizationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyLocaleTag => write!(f, "语言区域标签不能为空"),
            Self::InvalidLocaleTag(tag) => write!(f, "非法语言区域标签：{tag}"),
            Self::EmptyMessageKey => write!(f, "词条键名不能为空"),
            Self::InvalidMessageKey(key) => write!(f, "非法词条键名：{key}"),
            Self::DuplicateLocaleCatalog(tag) => write!(f, "语言区域词典重复注册：{tag}"),
            Self::DuplicateMessageKey { locale, key } => {
                write!(f, "语言区域 {locale} 中存在重复词条键名：{key}")
            }
            Self::UnknownLocale(tag) => write!(f, "未注册的语言区域：{tag}"),
            Self::MissingDefaultLocale(tag) => write!(f, "缺少默认语言区域词典：{tag}"),
            Self::EmptyTemplate { locale, key } => {
                write!(f, "语言区域 {locale} 的词条 {key} 模板内容为空")
            }
            Self::SyntaxError {
                locale,
                key,
                detail,
            } => write!(f, "词条语法错误（{locale} / {key}）：{detail}"),
            Self::UnbalancedBrace {
                locale,
                key,
                position,
            } => write!(
                f,
                "词条花括号不匹配（{locale} / {key}，字节偏移 {position}）"
            ),
            Self::InvalidPluralCategory(cat) => write!(f, "非法 ICU 复数分类：{cat}"),
            Self::MissingOtherBranch {
                locale,
                key,
                argument,
            } => write!(
                f,
                "复数或选择表达式缺少兜底 other 分支（{locale} / {key}，参数 {argument}）"
            ),
            Self::DuplicateBranch {
                locale,
                key,
                branch,
            } => write!(f, "表达式存在重复分支（{locale} / {key}）：{branch}"),
            Self::UnsupportedSelectKind { locale, key, kind } => {
                write!(f, "不支持的表达式类型（{locale} / {key}）：{kind}")
            }
            Self::MissingArgument { key, name } => {
                write!(f, "格式化词条 {key} 缺少必需占位符参数：{name}")
            }
            Self::ArgumentTypeMismatch {
                key,
                name,
                expected,
                actual,
            } => write!(
                f,
                "词条 {key} 的占位符参数 {name} 类型不匹配：期望 {expected}，实际 {actual}"
            ),
            Self::CyclicFallbackChain(detail) => {
                write!(f, "缺译回退链存在循环依赖：{detail}")
            }
            Self::MessageNotFound {
                key,
                checked_locales,
            } => write!(
                f,
                "未找到词条 {key}，已依次检索回退链：{}",
                checked_locales.join(" -> ")
            ),
            Self::SnapshotCorrupted(detail) => write!(f, "词典快照已损坏：{detail}"),
            Self::SnapshotChecksumMismatch { expected, actual } => {
                write!(f, "词典快照校验和不匹配：期望 {expected}，实际 {actual}")
            }
            Self::InvalidNumberLiteral(raw) => write!(f, "非法数字字面量：{raw}"),
        }
    }
}

impl std::error::Error for LocalizationError {}

#[derive(Debug, Clone, Eq, PartialEq, Ord, PartialOrd)]
pub struct LocaleTag {
    language: String,
    script: Option<String>,
    region: Option<String>,
    variants: Vec<String>,
}

impl LocaleTag {
    pub fn parse(raw: &str) -> Result<Self, LocalizationError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(LocalizationError::EmptyLocaleTag);
        }
        let normalized = trimmed.replace('_', "-");
        let parts: Vec<&str> = normalized.split('-').collect();
        if parts.is_empty() || parts.iter().any(|p| p.is_empty()) {
            return Err(LocalizationError::InvalidLocaleTag(trimmed.to_string()));
        }

        let lang_raw = parts[0];
        if !(2..=3).contains(&lang_raw.len()) || !lang_raw.bytes().all(|b| b.is_ascii_alphabetic())
        {
            return Err(LocalizationError::InvalidLocaleTag(trimmed.to_string()));
        }
        let language = lang_raw.to_ascii_lowercase();

        let mut idx = 1usize;
        let mut script: Option<String> = None;
        if idx < parts.len()
            && parts[idx].len() == 4
            && parts[idx].bytes().all(|b| b.is_ascii_alphabetic())
        {
            let lower = parts[idx].to_ascii_lowercase();
            let mut chars = lower.chars();
            let formatted = match chars.next() {
                Some(first) => {
                    let mut out = String::new();
                    out.push(first.to_ascii_uppercase());
                    out.push_str(chars.as_str());
                    out
                }
                None => return Err(LocalizationError::InvalidLocaleTag(trimmed.to_string())),
            };
            script = Some(formatted);
            idx += 1;
        }

        let mut region: Option<String> = None;
        if idx < parts.len() {
            let candidate = parts[idx];
            let is_alpha2 =
                candidate.len() == 2 && candidate.bytes().all(|b| b.is_ascii_alphabetic());
            let is_digit3 = candidate.len() == 3 && candidate.bytes().all(|b| b.is_ascii_digit());
            if is_alpha2 || is_digit3 {
                region = Some(candidate.to_ascii_uppercase());
                idx += 1;
            }
        }

        let mut variants: Vec<String> = Vec::new();
        while idx < parts.len() {
            let v = parts[idx];
            if !(5..=8).contains(&v.len()) && !(v.len() == 4 && v.as_bytes()[0].is_ascii_digit()) {
                return Err(LocalizationError::InvalidLocaleTag(trimmed.to_string()));
            }
            if !v.bytes().all(|b| b.is_ascii_alphanumeric()) {
                return Err(LocalizationError::InvalidLocaleTag(trimmed.to_string()));
            }
            let lower = v.to_ascii_lowercase();
            if !variants.contains(&lower) {
                variants.push(lower);
            }
            idx += 1;
        }
        variants.sort();

        Ok(Self {
            language,
            script,
            region,
            variants,
        })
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

    pub fn language(&self) -> &str {
        &self.language
    }

    pub fn script(&self) -> Option<&str> {
        self.script.as_deref()
    }

    pub fn region(&self) -> Option<&str> {
        self.region.as_deref()
    }

    pub fn parent(&self) -> Option<Self> {
        if !self.variants.is_empty() {
            let mut next = self.clone();
            next.variants.pop();
            return Some(next);
        }
        if self.region.is_some() {
            let mut next = self.clone();
            next.region = None;
            return Some(next);
        }
        if self.script.is_some() {
            let mut next = self.clone();
            next.script = None;
            return Some(next);
        }
        None
    }
}

impl fmt::Display for LocaleTag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.canonical())
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Ord, PartialOrd)]
pub enum PluralKind {
    Cardinal,
    Ordinal,
}

impl PluralKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Cardinal => "plural",
            Self::Ordinal => "selectordinal",
        }
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Ord, PartialOrd)]
pub enum PluralCategory {
    Zero,
    One,
    Two,
    Few,
    Many,
    Other,
}

impl PluralCategory {
    pub fn parse(raw: &str) -> Result<Self, LocalizationError> {
        match raw.trim() {
            "zero" => Ok(Self::Zero),
            "one" => Ok(Self::One),
            "two" => Ok(Self::Two),
            "few" => Ok(Self::Few),
            "many" => Ok(Self::Many),
            "other" => Ok(Self::Other),
            other => Err(LocalizationError::InvalidPluralCategory(other.to_string())),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Zero => "zero",
            Self::One => "one",
            Self::Two => "two",
            Self::Few => "few",
            Self::Many => "many",
            Self::Other => "other",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PluralOperands {
    pub abs_value: f64,
    pub integer_part: u64,
    pub visible_fraction_digits: u32,
    pub fraction_digits_no_trailing: u32,
    pub fraction_value: u64,
    pub fraction_value_no_trailing: u64,
    pub compact_exponent: i32,
}

impl PluralOperands {
    pub fn from_i64(value: i64) -> Self {
        let abs_int = value.unsigned_abs();
        Self {
            abs_value: abs_int as f64,
            integer_part: abs_int,
            visible_fraction_digits: 0,
            fraction_digits_no_trailing: 0,
            fraction_value: 0,
            fraction_value_no_trailing: 0,
            compact_exponent: 0,
        }
    }

    pub fn from_decimal_str(raw: &str) -> Result<Self, LocalizationError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(LocalizationError::InvalidNumberLiteral(raw.to_string()));
        }
        let unsigned = trimmed
            .strip_prefix('-')
            .or_else(|| trimmed.strip_prefix('+'))
            .unwrap_or(trimmed);
        let parsed: f64 = unsigned
            .parse()
            .map_err(|_| LocalizationError::InvalidNumberLiteral(raw.to_string()))?;
        if !parsed.is_finite() {
            return Err(LocalizationError::InvalidNumberLiteral(raw.to_string()));
        }

        let (mantissa, compact_exponent) = if let Some((m, e)) = unsigned.split_once(['e', 'E']) {
            let exp: i32 = e
                .parse()
                .map_err(|_| LocalizationError::InvalidNumberLiteral(raw.to_string()))?;
            (m, exp)
        } else {
            (unsigned, 0)
        };

        let (int_str, frac_str) = match mantissa.split_once('.') {
            Some((a, b)) => (a, b),
            None => (mantissa, ""),
        };

        if int_str.is_empty() && frac_str.is_empty() {
            return Err(LocalizationError::InvalidNumberLiteral(raw.to_string()));
        }
        if !int_str.bytes().all(|b| b.is_ascii_digit())
            || !frac_str.bytes().all(|b| b.is_ascii_digit())
        {
            return Err(LocalizationError::InvalidNumberLiteral(raw.to_string()));
        }

        let integer_part: u64 = if int_str.is_empty() {
            0
        } else {
            int_str
                .parse()
                .map_err(|_| LocalizationError::InvalidNumberLiteral(raw.to_string()))?
        };
        let visible_fraction_digits = frac_str.len() as u32;
        let frac_trimmed = frac_str.trim_end_matches('0');
        let fraction_digits_no_trailing = frac_trimmed.len() as u32;
        let fraction_value: u64 = if frac_str.is_empty() {
            0
        } else {
            frac_str
                .parse()
                .map_err(|_| LocalizationError::InvalidNumberLiteral(raw.to_string()))?
        };
        let fraction_value_no_trailing: u64 = if frac_trimmed.is_empty() {
            0
        } else {
            frac_trimmed
                .parse()
                .map_err(|_| LocalizationError::InvalidNumberLiteral(raw.to_string()))?
        };

        Ok(Self {
            abs_value: parsed.abs(),
            integer_part,
            visible_fraction_digits,
            fraction_digits_no_trailing,
            fraction_value,
            fraction_value_no_trailing,
            compact_exponent,
        })
    }
}

pub fn evaluate_plural(locale: &LocaleTag, kind: PluralKind, op: PluralOperands) -> PluralCategory {
    let lang = locale.language();
    let i = op.integer_part;
    let v = op.visible_fraction_digits;
    let n = op.abs_value;
    let e = op.compact_exponent;
    let is_int = v == 0;

    match kind {
        PluralKind::Cardinal => match lang {
            "zh" | "ja" | "ko" | "vi" | "th" | "id" | "ms" => PluralCategory::Other,
            "en" | "de" | "nl" | "sv" | "da" | "no" | "nb" | "nn" | "fi" => {
                if i == 1 && is_int {
                    PluralCategory::One
                } else {
                    PluralCategory::Other
                }
            }
            "fr" => {
                if i == 0 || i == 1 {
                    PluralCategory::One
                } else if e == 0 && i != 0 && i % 1_000_000 == 0 && is_int {
                    PluralCategory::Many
                } else {
                    PluralCategory::Other
                }
            }
            "es" | "it" | "pt" => {
                if (i == 1 && is_int) || (lang == "pt" && i == 0 && is_int) {
                    PluralCategory::One
                } else if e == 0 && i != 0 && i % 1_000_000 == 0 && is_int {
                    PluralCategory::Many
                } else {
                    PluralCategory::Other
                }
            }
            "ru" | "uk" | "be" => {
                if is_int {
                    let mod10 = i % 10;
                    let mod100 = i % 100;
                    if mod10 == 1 && mod100 != 11 {
                        PluralCategory::One
                    } else if (2..=4).contains(&mod10) && !(12..=14).contains(&mod100) {
                        PluralCategory::Few
                    } else if mod10 == 0 || (5..=9).contains(&mod10) || (11..=14).contains(&mod100)
                    {
                        PluralCategory::Many
                    } else {
                        PluralCategory::Other
                    }
                } else {
                    PluralCategory::Other
                }
            }
            "pl" => {
                if is_int {
                    let mod10 = i % 10;
                    let mod100 = i % 100;
                    if i == 1 {
                        PluralCategory::One
                    } else if (2..=4).contains(&mod10) && !(12..=14).contains(&mod100) {
                        PluralCategory::Few
                    } else if (i != 1 && (0..=1).contains(&mod10))
                        || (5..=9).contains(&mod10)
                        || (12..=14).contains(&mod100)
                    {
                        PluralCategory::Many
                    } else {
                        PluralCategory::Other
                    }
                } else {
                    PluralCategory::Other
                }
            }
            "cs" | "sk" => {
                if i == 1 && is_int {
                    PluralCategory::One
                } else if (2..=4).contains(&i) && is_int {
                    PluralCategory::Few
                } else if !is_int {
                    PluralCategory::Many
                } else {
                    PluralCategory::Other
                }
            }
            "ar" => {
                if n == 0.0 {
                    PluralCategory::Zero
                } else if n == 1.0 {
                    PluralCategory::One
                } else if n == 2.0 {
                    PluralCategory::Two
                } else if is_int && (3..=10).contains(&(i % 100)) {
                    PluralCategory::Few
                } else if is_int && (11..=99).contains(&(i % 100)) {
                    PluralCategory::Many
                } else {
                    PluralCategory::Other
                }
            }
            _ => {
                if i == 1 && is_int {
                    PluralCategory::One
                } else {
                    PluralCategory::Other
                }
            }
        },
        PluralKind::Ordinal => match lang {
            "en" => {
                let mod10 = i % 10;
                let mod100 = i % 100;
                if is_int && mod10 == 1 && mod100 != 11 {
                    PluralCategory::One
                } else if is_int && mod10 == 2 && mod100 != 12 {
                    PluralCategory::Two
                } else if is_int && mod10 == 3 && mod100 != 13 {
                    PluralCategory::Few
                } else {
                    PluralCategory::Other
                }
            }
            "fr" => {
                if n == 1.0 {
                    PluralCategory::One
                } else {
                    PluralCategory::Other
                }
            }
            "zh" | "ja" | "ko" | "vi" | "th" | "id" | "ms" | "de" | "ru" | "es" | "pt" => {
                PluralCategory::Other
            }
            _ => PluralCategory::Other,
        },
    }
}

pub fn required_categories(locale: &LocaleTag, kind: PluralKind) -> BTreeSet<PluralCategory> {
    let mut set = BTreeSet::new();
    set.insert(PluralCategory::Other);
    let lang = locale.language();
    match kind {
        PluralKind::Cardinal => match lang {
            "zh" | "ja" | "ko" | "vi" | "th" | "id" | "ms" => {}
            "en" | "de" | "nl" | "sv" | "da" | "no" | "nb" | "nn" | "fi" => {
                set.insert(PluralCategory::One);
            }
            "fr" | "es" | "it" | "pt" => {
                set.insert(PluralCategory::One);
                set.insert(PluralCategory::Many);
            }
            "ru" | "uk" | "be" | "pl" | "cs" | "sk" => {
                set.insert(PluralCategory::One);
                set.insert(PluralCategory::Few);
                set.insert(PluralCategory::Many);
            }
            "ar" => {
                set.insert(PluralCategory::Zero);
                set.insert(PluralCategory::One);
                set.insert(PluralCategory::Two);
                set.insert(PluralCategory::Few);
                set.insert(PluralCategory::Many);
            }
            _ => {
                set.insert(PluralCategory::One);
            }
        },
        PluralKind::Ordinal => match lang {
            "en" => {
                set.insert(PluralCategory::One);
                set.insert(PluralCategory::Two);
                set.insert(PluralCategory::Few);
            }
            "fr" => {
                set.insert(PluralCategory::One);
            }
            _ => {}
        },
    }
    set
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Ord, PartialOrd)]
pub enum PlaceholderType {
    Any,
    Number,
    Date,
    Time,
    PluralCardinal,
    PluralOrdinal,
    Select,
}

impl PlaceholderType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Any => "text",
            Self::Number => "number",
            Self::Date => "date",
            Self::Time => "time",
            Self::PluralCardinal => "plural",
            Self::PluralOrdinal => "selectordinal",
            Self::Select => "select",
        }
    }

    pub fn is_compatible_with(self, other: Self) -> bool {
        if self == other {
            return true;
        }
        matches!(
            (self, other),
            (Self::Number, Self::PluralCardinal)
                | (Self::PluralCardinal, Self::Number)
                | (Self::Number, Self::PluralOrdinal)
                | (Self::PluralOrdinal, Self::Number)
        )
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Ord, PartialOrd)]
pub enum BranchSelector {
    Exact(i64),
    Category(PluralCategory),
}

impl BranchSelector {
    pub fn canonical(self) -> String {
        match self {
            Self::Exact(v) => format!("={v}"),
            Self::Category(cat) => cat.as_str().to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum MessageNode {
    Literal(String),
    Argument {
        name: String,
        kind: PlaceholderType,
        style: Option<String>,
    },
    Plural {
        name: String,
        kind: PluralKind,
        offset: i64,
        branches: BTreeMap<BranchSelector, Vec<MessageNode>>,
    },
    Select {
        name: String,
        branches: BTreeMap<String, Vec<MessageNode>>,
    },
    Pound,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MessageAst {
    pub raw_template: String,
    pub nodes: Vec<MessageNode>,
}

impl MessageAst {
    pub fn parse(locale: &str, key: &str, template: &str) -> Result<Self, LocalizationError> {
        if template.is_empty() {
            return Err(LocalizationError::EmptyTemplate {
                locale: locale.to_string(),
                key: key.to_string(),
            });
        }
        let mut parser = IcuParser {
            locale,
            key,
            input: template,
            pos: 0,
        };
        let nodes = parser.parse_sequence(false, false)?;
        if parser.pos < parser.input.len() {
            return Err(LocalizationError::UnbalancedBrace {
                locale: locale.to_string(),
                key: key.to_string(),
                position: parser.pos,
            });
        }
        Ok(Self {
            raw_template: template.to_string(),
            nodes,
        })
    }

    pub fn collect_placeholders(&self) -> BTreeMap<String, PlaceholderType> {
        let mut map = BTreeMap::new();
        collect_nodes_placeholders(&self.nodes, &mut map);
        map
    }

    pub fn collect_plural_branches(
        &self,
    ) -> BTreeMap<(String, PluralKind), BTreeSet<PluralCategory>> {
        let mut map = BTreeMap::new();
        collect_nodes_plural_branches(&self.nodes, &mut map);
        map
    }
}

fn collect_nodes_placeholders(nodes: &[MessageNode], out: &mut BTreeMap<String, PlaceholderType>) {
    for node in nodes {
        match node {
            MessageNode::Argument { name, kind, .. } => {
                out.entry(name.clone()).or_insert(*kind);
            }
            MessageNode::Plural {
                name,
                kind,
                branches,
                ..
            } => {
                let ph = match kind {
                    PluralKind::Cardinal => PlaceholderType::PluralCardinal,
                    PluralKind::Ordinal => PlaceholderType::PluralOrdinal,
                };
                out.insert(name.clone(), ph);
                for sub in branches.values() {
                    collect_nodes_placeholders(sub, out);
                }
            }
            MessageNode::Select { name, branches } => {
                out.entry(name.clone()).or_insert(PlaceholderType::Select);
                for sub in branches.values() {
                    collect_nodes_placeholders(sub, out);
                }
            }
            MessageNode::Literal(_) | MessageNode::Pound => {}
        }
    }
}

fn collect_nodes_plural_branches(
    nodes: &[MessageNode],
    out: &mut BTreeMap<(String, PluralKind), BTreeSet<PluralCategory>>,
) {
    for node in nodes {
        match node {
            MessageNode::Plural {
                name,
                kind,
                branches,
                ..
            } => {
                {
                    let entry = out.entry((name.clone(), *kind)).or_default();
                    for sel in branches.keys() {
                        if let BranchSelector::Category(cat) = sel {
                            entry.insert(*cat);
                        }
                    }
                }
                for sub in branches.values() {
                    collect_nodes_plural_branches(sub, out);
                }
            }
            MessageNode::Select { branches, .. } => {
                for sub in branches.values() {
                    collect_nodes_plural_branches(sub, out);
                }
            }
            MessageNode::Literal(_) | MessageNode::Argument { .. } | MessageNode::Pound => {}
        }
    }
}

struct IcuParser<'a> {
    locale: &'a str,
    key: &'a str,
    input: &'a str,
    pos: usize,
}

impl<'a> IcuParser<'a> {
    fn rest(&self) -> &'a str {
        &self.input[self.pos..]
    }

    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn bump(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.pos += ch.len_utf8();
        Some(ch)
    }

    fn skip_ws(&mut self) {
        while let Some(ch) = self.peek() {
            if ch.is_whitespace() {
                self.bump();
            } else {
                break;
            }
        }
    }

    fn parse_sequence(
        &mut self,
        stop_at_brace: bool,
        in_plural: bool,
    ) -> Result<Vec<MessageNode>, LocalizationError> {
        let mut nodes: Vec<MessageNode> = Vec::new();
        let mut literal = String::new();

        while let Some(ch) = self.peek() {
            if ch == '}' {
                if stop_at_brace {
                    break;
                }
                return Err(LocalizationError::UnbalancedBrace {
                    locale: self.locale.to_string(),
                    key: self.key.to_string(),
                    position: self.pos,
                });
            }

            if ch == '\'' {
                self.bump();
                if self.peek() == Some('\'') {
                    self.bump();
                    literal.push('\'');
                } else if matches!(self.peek(), Some('{') | Some('}') | Some('#')) {
                    while let Some(inner) = self.bump() {
                        if inner == '\'' {
                            if self.peek() == Some('\'') {
                                self.bump();
                                literal.push('\'');
                            } else {
                                break;
                            }
                        } else {
                            literal.push(inner);
                        }
                    }
                } else {
                    literal.push('\'');
                }
                continue;
            }

            if ch == '#' && in_plural {
                self.bump();
                if !literal.is_empty() {
                    nodes.push(MessageNode::Literal(std::mem::take(&mut literal)));
                }
                nodes.push(MessageNode::Pound);
                continue;
            }

            if ch == '{' {
                if !literal.is_empty() {
                    nodes.push(MessageNode::Literal(std::mem::take(&mut literal)));
                }
                let node = self.parse_placeholder()?;
                nodes.push(node);
                continue;
            }

            self.bump();
            literal.push(ch);
        }

        if !literal.is_empty() {
            nodes.push(MessageNode::Literal(literal));
        }

        Ok(nodes)
    }

    fn read_identifier(&mut self) -> Result<String, LocalizationError> {
        self.skip_ws();
        let start = self.pos;
        while let Some(ch) = self.peek() {
            if ch.is_ascii_alphanumeric() || ch == '_' {
                self.bump();
            } else {
                break;
            }
        }
        let ident = &self.input[start..self.pos];
        if ident.is_empty() {
            return Err(LocalizationError::SyntaxError {
                locale: self.locale.to_string(),
                key: self.key.to_string(),
                detail: format!("字节偏移 {start} 处缺少标识符"),
            });
        }
        if ident.as_bytes()[0].is_ascii_digit() {
            return Err(LocalizationError::SyntaxError {
                locale: self.locale.to_string(),
                key: self.key.to_string(),
                detail: format!("占位符名称不能以数字开头：{ident}"),
            });
        }
        Ok(ident.to_string())
    }

    fn parse_placeholder(&mut self) -> Result<MessageNode, LocalizationError> {
        let open_pos = self.pos;
        self.bump();
        let name = self.read_identifier()?;
        self.skip_ws();

        match self.peek() {
            Some('}') => {
                self.bump();
                Ok(MessageNode::Argument {
                    name,
                    kind: PlaceholderType::Any,
                    style: None,
                })
            }
            Some(',') => {
                self.bump();
                let kind_raw = self.read_identifier()?;
                self.skip_ws();
                match kind_raw.as_str() {
                    "number" | "date" | "time" => {
                        let style = match self.peek() {
                            Some('}') => {
                                self.bump();
                                None
                            }
                            Some(',') => {
                                self.bump();
                                self.skip_ws();
                                let start = self.pos;
                                while let Some(ch) = self.peek() {
                                    if ch == '}' {
                                        break;
                                    }
                                    self.bump();
                                }
                                if self.peek() != Some('}') {
                                    return Err(LocalizationError::UnbalancedBrace {
                                        locale: self.locale.to_string(),
                                        key: self.key.to_string(),
                                        position: open_pos,
                                    });
                                }
                                let s = self.input[start..self.pos].trim().to_string();
                                self.bump();
                                if s.is_empty() { None } else { Some(s) }
                            }
                            _ => {
                                return Err(LocalizationError::UnbalancedBrace {
                                    locale: self.locale.to_string(),
                                    key: self.key.to_string(),
                                    position: open_pos,
                                });
                            }
                        };
                        let kind = match kind_raw.as_str() {
                            "number" => PlaceholderType::Number,
                            "date" => PlaceholderType::Date,
                            _ => PlaceholderType::Time,
                        };
                        Ok(MessageNode::Argument { name, kind, style })
                    }
                    "plural" | "selectordinal" => {
                        if self.peek() != Some(',') {
                            return Err(LocalizationError::SyntaxError {
                                locale: self.locale.to_string(),
                                key: self.key.to_string(),
                                detail: format!("表达式 {name} 缺少分支定义"),
                            });
                        }
                        self.bump();
                        let kind = if kind_raw == "plural" {
                            PluralKind::Cardinal
                        } else {
                            PluralKind::Ordinal
                        };
                        self.parse_plural_body(open_pos, name, kind)
                    }
                    "select" => {
                        if self.peek() != Some(',') {
                            return Err(LocalizationError::SyntaxError {
                                locale: self.locale.to_string(),
                                key: self.key.to_string(),
                                detail: format!("选择表达式 {name} 缺少分支定义"),
                            });
                        }
                        self.bump();
                        self.parse_select_body(open_pos, name)
                    }
                    other => Err(LocalizationError::UnsupportedSelectKind {
                        locale: self.locale.to_string(),
                        key: self.key.to_string(),
                        kind: other.to_string(),
                    }),
                }
            }
            _ => Err(LocalizationError::UnbalancedBrace {
                locale: self.locale.to_string(),
                key: self.key.to_string(),
                position: open_pos,
            }),
        }
    }

    fn parse_plural_body(
        &mut self,
        open_pos: usize,
        name: String,
        kind: PluralKind,
    ) -> Result<MessageNode, LocalizationError> {
        let mut offset: i64 = 0;
        let mut branches: BTreeMap<BranchSelector, Vec<MessageNode>> = BTreeMap::new();

        loop {
            self.skip_ws();
            match self.peek() {
                Some('}') => {
                    self.bump();
                    break;
                }
                None => {
                    return Err(LocalizationError::UnbalancedBrace {
                        locale: self.locale.to_string(),
                        key: self.key.to_string(),
                        position: open_pos,
                    });
                }
                _ => {}
            }

            let token_start = self.pos;
            while let Some(ch) = self.peek() {
                if ch.is_whitespace() || ch == '{' || ch == '}' {
                    break;
                }
                self.bump();
            }
            let token = &self.input[token_start..self.pos];
            if token.is_empty() {
                return Err(LocalizationError::SyntaxError {
                    locale: self.locale.to_string(),
                    key: self.key.to_string(),
                    detail: format!("参数 {name} 出现空的复数分支标签"),
                });
            }

            if let Some(rest_offset) = token.strip_prefix("offset:") {
                offset =
                    rest_offset
                        .parse::<i64>()
                        .map_err(|_| LocalizationError::SyntaxError {
                            locale: self.locale.to_string(),
                            key: self.key.to_string(),
                            detail: format!("非法复数偏移量：{rest_offset}"),
                        })?;
                continue;
            }

            let selector = if let Some(exact_str) = token.strip_prefix('=') {
                let exact_val =
                    exact_str
                        .parse::<i64>()
                        .map_err(|_| LocalizationError::SyntaxError {
                            locale: self.locale.to_string(),
                            key: self.key.to_string(),
                            detail: format!("非法精确复数选择器：{token}"),
                        })?;
                BranchSelector::Exact(exact_val)
            } else {
                BranchSelector::Category(PluralCategory::parse(token)?)
            };

            if branches.contains_key(&selector) {
                return Err(LocalizationError::DuplicateBranch {
                    locale: self.locale.to_string(),
                    key: self.key.to_string(),
                    branch: selector.canonical(),
                });
            }

            self.skip_ws();
            if self.peek() != Some('{') {
                return Err(LocalizationError::SyntaxError {
                    locale: self.locale.to_string(),
                    key: self.key.to_string(),
                    detail: format!("复数分支 {token} 后缺少左花括号"),
                });
            }
            let branch_open = self.pos;
            self.bump();
            let sub_nodes = self.parse_sequence(true, true)?;
            if self.peek() != Some('}') {
                return Err(LocalizationError::UnbalancedBrace {
                    locale: self.locale.to_string(),
                    key: self.key.to_string(),
                    position: branch_open,
                });
            }
            self.bump();
            branches.insert(selector, sub_nodes);
        }

        if !branches.contains_key(&BranchSelector::Category(PluralCategory::Other)) {
            return Err(LocalizationError::MissingOtherBranch {
                locale: self.locale.to_string(),
                key: self.key.to_string(),
                argument: name,
            });
        }

        Ok(MessageNode::Plural {
            name,
            kind,
            offset,
            branches,
        })
    }

    fn parse_select_body(
        &mut self,
        open_pos: usize,
        name: String,
    ) -> Result<MessageNode, LocalizationError> {
        let mut branches: BTreeMap<String, Vec<MessageNode>> = BTreeMap::new();

        loop {
            self.skip_ws();
            match self.peek() {
                Some('}') => {
                    self.bump();
                    break;
                }
                None => {
                    return Err(LocalizationError::UnbalancedBrace {
                        locale: self.locale.to_string(),
                        key: self.key.to_string(),
                        position: open_pos,
                    });
                }
                _ => {}
            }

            let token_start = self.pos;
            while let Some(ch) = self.peek() {
                if ch.is_whitespace() || ch == '{' || ch == '}' {
                    break;
                }
                self.bump();
            }
            let token = &self.input[token_start..self.pos];
            if token.is_empty() {
                return Err(LocalizationError::SyntaxError {
                    locale: self.locale.to_string(),
                    key: self.key.to_string(),
                    detail: format!("选择参数 {name} 出现空分支标签"),
                });
            }
            if branches.contains_key(token) {
                return Err(LocalizationError::DuplicateBranch {
                    locale: self.locale.to_string(),
                    key: self.key.to_string(),
                    branch: token.to_string(),
                });
            }

            self.skip_ws();
            if self.peek() != Some('{') {
                return Err(LocalizationError::SyntaxError {
                    locale: self.locale.to_string(),
                    key: self.key.to_string(),
                    detail: format!("选择分支 {token} 后缺少左花括号"),
                });
            }
            let branch_open = self.pos;
            self.bump();
            let sub_nodes = self.parse_sequence(true, false)?;
            if self.peek() != Some('}') {
                return Err(LocalizationError::UnbalancedBrace {
                    locale: self.locale.to_string(),
                    key: self.key.to_string(),
                    position: branch_open,
                });
            }
            self.bump();
            branches.insert(token.to_string(), sub_nodes);
        }

        if !branches.contains_key("other") {
            return Err(LocalizationError::MissingOtherBranch {
                locale: self.locale.to_string(),
                key: self.key.to_string(),
                argument: name,
            });
        }

        Ok(MessageNode::Select { name, branches })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum MessageArg {
    Text(String),
    Integer(i64),
    Decimal { raw: String, value: f64 },
}

impl MessageArg {
    fn type_label(&self) -> &'static str {
        match self {
            Self::Text(_) => "text",
            Self::Integer(_) => "integer",
            Self::Decimal { .. } => "decimal",
        }
    }

    fn as_plural_operands(&self, offset: i64) -> Option<(PluralOperands, String)> {
        match self {
            Self::Integer(v) => {
                let adjusted = v.saturating_sub(offset);
                Some((PluralOperands::from_i64(adjusted), adjusted.to_string()))
            }
            Self::Decimal { raw, value } => {
                let adjusted_val = value - (offset as f64);
                let display_str = if offset == 0 {
                    raw.clone()
                } else {
                    format!("{adjusted_val}")
                };
                let op = PluralOperands::from_decimal_str(&display_str).ok()?;
                Some((op, display_str))
            }
            Self::Text(_) => None,
        }
    }

    fn as_exact_i64(&self) -> Option<i64> {
        match self {
            Self::Integer(v) => Some(*v),
            Self::Decimal { value, .. } => {
                if value.fract() == 0.0 && value.is_finite() {
                    Some(*value as i64)
                } else {
                    None
                }
            }
            Self::Text(_) => None,
        }
    }

    fn format_plain(&self) -> String {
        match self {
            Self::Text(s) => s.clone(),
            Self::Integer(v) => v.to_string(),
            Self::Decimal { raw, .. } => raw.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FallbackPolicy {
    pub default_locale: LocaleTag,
    pub explicit_fallbacks: BTreeMap<LocaleTag, Vec<LocaleTag>>,
    pub auto_strip_subtags: bool,
}

impl FallbackPolicy {
    pub fn new(default_locale: LocaleTag) -> Self {
        Self {
            default_locale,
            explicit_fallbacks: BTreeMap::new(),
            auto_strip_subtags: true,
        }
    }

    pub fn add_fallback_chain(&mut self, locale: LocaleTag, chain: Vec<LocaleTag>) {
        self.explicit_fallbacks.insert(locale, chain);
    }

    pub fn validate_no_cycles(&self) -> Result<(), LocalizationError> {
        for start in self.explicit_fallbacks.keys() {
            let mut visiting: BTreeSet<LocaleTag> = BTreeSet::new();
            let mut visited: BTreeSet<LocaleTag> = BTreeSet::new();
            self.dfs_cycle(start, &mut visiting, &mut visited)?;
        }
        Ok(())
    }

    fn dfs_cycle(
        &self,
        current: &LocaleTag,
        visiting: &mut BTreeSet<LocaleTag>,
        visited: &mut BTreeSet<LocaleTag>,
    ) -> Result<(), LocalizationError> {
        if visiting.contains(current) {
            return Err(LocalizationError::CyclicFallbackChain(current.canonical()));
        }
        if visited.contains(current) {
            return Ok(());
        }
        visiting.insert(current.clone());
        if let Some(next_list) = self.explicit_fallbacks.get(current) {
            for next in next_list {
                self.dfs_cycle(next, visiting, visited)?;
            }
        }
        visiting.remove(current);
        visited.insert(current.clone());
        Ok(())
    }

    pub fn resolve_chain(&self, requested: &LocaleTag) -> Vec<LocaleTag> {
        let mut chain: Vec<LocaleTag> = Vec::new();
        let mut seen: BTreeSet<LocaleTag> = BTreeSet::new();
        let mut queue: Vec<LocaleTag> = vec![requested.clone()];

        while !queue.is_empty() {
            let current = queue.remove(0);
            if !seen.insert(current.clone()) {
                continue;
            }
            chain.push(current.clone());

            if let Some(explicit) = self.explicit_fallbacks.get(&current) {
                for next in explicit {
                    if !seen.contains(next) {
                        queue.push(next.clone());
                    }
                }
            }

            if self.auto_strip_subtags {
                let mut parent = current.parent();
                while let Some(p) = parent {
                    if !seen.contains(&p) {
                        queue.push(p.clone());
                    }
                    parent = p.parent();
                }
            }
        }

        if !seen.contains(&self.default_locale) {
            chain.push(self.default_locale.clone());
        }

        chain
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub enum AuditSeverity {
    Error,
    Warning,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AuditIssue {
    pub severity: AuditSeverity,
    pub locale: String,
    pub key: String,
    pub code: String,
    pub message_zh: String,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LocaleCoverageStats {
    pub locale: String,
    pub total_source_keys: usize,
    pub translated_keys: usize,
    pub missing_keys: usize,
    pub extra_keys: usize,
    pub coverage_bps: u32,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ValidationReport {
    pub default_locale: String,
    pub stats_by_locale: BTreeMap<String, LocaleCoverageStats>,
    pub issues: Vec<AuditIssue>,
    pub checksum_hex: String,
}

impl ValidationReport {
    pub fn has_errors(&self) -> bool {
        self.issues
            .iter()
            .any(|i| i.severity == AuditSeverity::Error)
    }

    pub fn summary_zh(&self) -> String {
        let error_count = self
            .issues
            .iter()
            .filter(|i| i.severity == AuditSeverity::Error)
            .count();
        let warning_count = self
            .issues
            .iter()
            .filter(|i| i.severity == AuditSeverity::Warning)
            .count();
        format!(
            "默认语言={} | 语言数={} | 错误={} | 警告={} | 校验和={}",
            self.default_locale,
            self.stats_by_locale.len(),
            error_count,
            warning_count,
            self.checksum_hex
        )
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct FallbackResolution {
    pub requested_locale: String,
    pub resolved_locale: String,
    pub is_fallback: bool,
    pub checked_chain: Vec<String>,
    pub rendered_text: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LocalizationCatalog {
    policy: FallbackPolicy,
    entries: BTreeMap<LocaleTag, BTreeMap<String, MessageAst>>,
}

impl LocalizationCatalog {
    pub fn new(policy: FallbackPolicy) -> Result<Self, LocalizationError> {
        policy.validate_no_cycles()?;
        let default_locale = policy.default_locale.clone();
        let mut entries = BTreeMap::new();
        entries.insert(default_locale, BTreeMap::new());
        Ok(Self { policy, entries })
    }

    pub fn register_locale(&mut self, locale: LocaleTag) -> Result<(), LocalizationError> {
        if self.entries.contains_key(&locale) {
            return Err(LocalizationError::DuplicateLocaleCatalog(
                locale.canonical(),
            ));
        }
        self.entries.insert(locale, BTreeMap::new());
        Ok(())
    }

    pub fn insert_message(
        &mut self,
        locale: &LocaleTag,
        key: &str,
        template: &str,
    ) -> Result<(), LocalizationError> {
        validate_message_key(key)?;
        let locale_str = locale.canonical();
        let bucket = self
            .entries
            .get_mut(locale)
            .ok_or_else(|| LocalizationError::UnknownLocale(locale_str.clone()))?;
        if bucket.contains_key(key) {
            return Err(LocalizationError::DuplicateMessageKey {
                locale: locale_str,
                key: key.to_string(),
            });
        }
        let ast = MessageAst::parse(&locale_str, key, template)?;
        bucket.insert(key.to_string(), ast);
        Ok(())
    }

    pub fn validate(&self) -> Result<ValidationReport, LocalizationError> {
        let default_tag = &self.policy.default_locale;
        let source_bucket = self
            .entries
            .get(default_tag)
            .ok_or_else(|| LocalizationError::MissingDefaultLocale(default_tag.canonical()))?;

        let mut stats_by_locale: BTreeMap<String, LocaleCoverageStats> = BTreeMap::new();
        let mut issues: Vec<AuditIssue> = Vec::new();
        let source_count = source_bucket.len();

        for (key, source_ast) in source_bucket {
            self.audit_plural_coverage(default_tag, key, source_ast, &mut issues);
        }

        for (locale_tag, bucket) in &self.entries {
            let locale_str = locale_tag.canonical();
            let mut translated = 0usize;
            let mut missing = 0usize;

            for (key, source_ast) in source_bucket {
                match bucket.get(key) {
                    Some(target_ast) => {
                        translated += 1;
                        if locale_tag != default_tag {
                            self.audit_placeholders(
                                default_tag,
                                locale_tag,
                                key,
                                source_ast,
                                target_ast,
                                &mut issues,
                            );
                            self.audit_plural_coverage(locale_tag, key, target_ast, &mut issues);
                        }
                    }
                    None => {
                        missing += 1;
                        issues.push(AuditIssue {
                            severity: AuditSeverity::Warning,
                            locale: locale_str.clone(),
                            key: key.clone(),
                            code: "MISSING_TRANSLATION".to_string(),
                            message_zh: format!(
                                "语言区域 {locale_str} 缺少词条 {key}，运行时将沿回退链查找"
                            ),
                        });
                    }
                }
            }

            let mut extra = 0usize;
            for key in bucket.keys() {
                if !source_bucket.contains_key(key) {
                    extra += 1;
                    issues.push(AuditIssue {
                        severity: AuditSeverity::Warning,
                        locale: locale_str.clone(),
                        key: key.clone(),
                        code: "EXTRA_ORPHAN_KEY".to_string(),
                        message_zh: format!(
                            "语言区域 {locale_str} 存在默认词典未定义的孤立词条：{key}"
                        ),
                    });
                }
            }

            let coverage_bps = if source_count == 0 {
                10_000
            } else {
                ((translated as u64 * 10_000) / source_count as u64) as u32
            };

            stats_by_locale.insert(
                locale_str.clone(),
                LocaleCoverageStats {
                    locale: locale_str,
                    total_source_keys: source_count,
                    translated_keys: translated,
                    missing_keys: missing,
                    extra_keys: extra,
                    coverage_bps,
                },
            );
        }

        Ok(ValidationReport {
            default_locale: default_tag.canonical(),
            stats_by_locale,
            issues,
            checksum_hex: self.checksum_hex(),
        })
    }

    fn audit_placeholders(
        &self,
        source_locale: &LocaleTag,
        target_locale: &LocaleTag,
        key: &str,
        source_ast: &MessageAst,
        target_ast: &MessageAst,
        issues: &mut Vec<AuditIssue>,
    ) {
        let source_ph = source_ast.collect_placeholders();
        let target_ph = target_ast.collect_placeholders();
        let target_str = target_locale.canonical();
        let source_str = source_locale.canonical();

        for (name, src_ty) in &source_ph {
            match target_ph.get(name) {
                None => {
                    issues.push(AuditIssue {
                        severity: AuditSeverity::Error,
                        locale: target_str.clone(),
                        key: key.to_string(),
                        code: "MISSING_PLACEHOLDER".to_string(),
                        message_zh: format!(
                            "词条 {key}（{target_str}）缺少源语言（{source_str}）占位符：{name}"
                        ),
                    });
                }
                Some(tgt_ty) if !src_ty.is_compatible_with(*tgt_ty) => {
                    issues.push(AuditIssue {
                        severity: AuditSeverity::Error,
                        locale: target_str.clone(),
                        key: key.to_string(),
                        code: "PLACEHOLDER_TYPE_MISMATCH".to_string(),
                        message_zh: format!(
                            "词条 {key}（{target_str}）占位符 {name} 类型不兼容：源为 {}，译文为 {}",
                            src_ty.as_str(),
                            tgt_ty.as_str()
                        ),
                    });
                }
                Some(_) => {}
            }
        }

        for name in target_ph.keys() {
            if !source_ph.contains_key(name) {
                issues.push(AuditIssue {
                    severity: AuditSeverity::Error,
                    locale: target_str.clone(),
                    key: key.to_string(),
                    code: "EXTRA_PLACEHOLDER".to_string(),
                    message_zh: format!(
                        "词条 {key}（{target_str}）包含源语言不存在的多余占位符：{name}"
                    ),
                });
            }
        }
    }

    fn audit_plural_coverage(
        &self,
        locale_tag: &LocaleTag,
        key: &str,
        ast: &MessageAst,
        issues: &mut Vec<AuditIssue>,
    ) {
        let locale_str = locale_tag.canonical();
        let plural_map = ast.collect_plural_branches();
        for ((arg_name, kind), present) in plural_map {
            let required = required_categories(locale_tag, kind);
            let missing: Vec<&str> = required.difference(&present).map(|c| c.as_str()).collect();
            if !missing.is_empty() {
                issues.push(AuditIssue {
                    severity: AuditSeverity::Warning,
                    locale: locale_str.clone(),
                    key: key.to_string(),
                    code: "MISSING_PLURAL_CATEGORY".to_string(),
                    message_zh: format!(
                        "词条 {key}（{locale_str}）参数 {arg_name} 缺少 CLDR 复数分类：{}",
                        missing.join(", ")
                    ),
                });
            }
        }
    }

    pub fn format_with_fallback(
        &self,
        requested: &LocaleTag,
        key: &str,
        args: &BTreeMap<String, MessageArg>,
    ) -> Result<FallbackResolution, LocalizationError> {
        let chain = self.policy.resolve_chain(requested);
        let checked_labels: Vec<String> = chain.iter().map(|t| t.canonical()).collect();

        for (idx, candidate) in chain.iter().enumerate() {
            if let Some(bucket) = self.entries.get(candidate)
                && let Some(ast) = bucket.get(key)
            {
                let mut out = String::new();
                render_nodes(candidate, key, &ast.nodes, args, None, &mut out)?;
                return Ok(FallbackResolution {
                    requested_locale: requested.canonical(),
                    resolved_locale: candidate.canonical(),
                    is_fallback: idx > 0,
                    checked_chain: checked_labels[..=idx].to_vec(),
                    rendered_text: out,
                });
            }
        }

        Err(LocalizationError::MessageNotFound {
            key: key.to_string(),
            checked_locales: checked_labels,
        })
    }

    pub fn checksum_hex(&self) -> String {
        let mut hash: u64 = 0xcbf29ce484222325;
        let feed = |h: &mut u64, bytes: &[u8]| {
            for b in bytes {
                *h ^= *b as u64;
                *h = h.wrapping_mul(0x100000001b3);
            }
        };
        feed(&mut hash, self.policy.default_locale.canonical().as_bytes());
        feed(&mut hash, &[0xff]);
        for (locale, items) in &self.entries {
            feed(&mut hash, locale.canonical().as_bytes());
            feed(&mut hash, &[0xfe]);
            for (k, ast) in items {
                feed(&mut hash, k.as_bytes());
                feed(&mut hash, &[0x01]);
                feed(&mut hash, ast.raw_template.as_bytes());
                feed(&mut hash, &[0x00]);
            }
        }
        format!("{hash:016x}")
    }

    pub fn encode_snapshot(&self) -> String {
        let mut lines: Vec<String> = Vec::new();
        lines.push("LOC_CATALOG_V1".to_string());
        lines.push(format!(
            "DEFAULT={}",
            self.policy.default_locale.canonical()
        ));
        lines.push(format!(
            "AUTO_STRIP={}",
            if self.policy.auto_strip_subtags {
                "1"
            } else {
                "0"
            }
        ));
        for (loc, chain) in &self.policy.explicit_fallbacks {
            let targets: Vec<String> = chain.iter().map(|t| t.canonical()).collect();
            lines.push(format!(
                "FALLBACK={}|{}",
                loc.canonical(),
                targets.join(",")
            ));
        }
        for loc in self.entries.keys() {
            lines.push(format!("LOCALE={}", loc.canonical()));
        }
        for (loc, items) in &self.entries {
            for (key, ast) in items {
                let escaped = escape_snapshot_value(&ast.raw_template);
                lines.push(format!("MSG={}|{}|{}", loc.canonical(), key, escaped));
            }
        }
        lines.push(format!("CHECKSUM={}", self.checksum_hex()));
        lines.join("\n")
    }

    pub fn decode_snapshot(snapshot: &str) -> Result<Self, LocalizationError> {
        let mut lines = snapshot.lines();
        let header = lines
            .next()
            .ok_or_else(|| LocalizationError::SnapshotCorrupted("缺少快照头标识".to_string()))?;
        if header != "LOC_CATALOG_V1" {
            return Err(LocalizationError::SnapshotCorrupted(format!(
                "不支持的快照头标识：{header}"
            )));
        }

        let mut default_locale: Option<LocaleTag> = None;
        let mut auto_strip = true;
        let mut fallbacks: Vec<(LocaleTag, Vec<LocaleTag>)> = Vec::new();
        let mut locales: Vec<LocaleTag> = Vec::new();
        let mut messages: Vec<(LocaleTag, String, String)> = Vec::new();
        let mut expected_checksum: Option<String> = None;

        for line in lines {
            if line.is_empty() {
                continue;
            }
            if let Some(val) = line.strip_prefix("DEFAULT=") {
                default_locale = Some(LocaleTag::parse(val)?);
            } else if let Some(val) = line.strip_prefix("AUTO_STRIP=") {
                auto_strip = match val {
                    "1" => true,
                    "0" => false,
                    _ => {
                        return Err(LocalizationError::SnapshotCorrupted(format!(
                            "非法 AUTO_STRIP 标志：{val}"
                        )));
                    }
                };
            } else if let Some(val) = line.strip_prefix("FALLBACK=") {
                let (src, dsts) = val.split_once('|').ok_or_else(|| {
                    LocalizationError::SnapshotCorrupted(format!("非法回退链记录：{val}"))
                })?;
                let src_tag = LocaleTag::parse(src)?;
                let mut chain = Vec::new();
                if !dsts.is_empty() {
                    for d in dsts.split(',') {
                        chain.push(LocaleTag::parse(d)?);
                    }
                }
                fallbacks.push((src_tag, chain));
            } else if let Some(val) = line.strip_prefix("LOCALE=") {
                locales.push(LocaleTag::parse(val)?);
            } else if let Some(val) = line.strip_prefix("MSG=") {
                let (loc, rest) = val.split_once('|').ok_or_else(|| {
                    LocalizationError::SnapshotCorrupted(format!("非法词条记录：{val}"))
                })?;
                let (key, raw_escaped) = rest.split_once('|').ok_or_else(|| {
                    LocalizationError::SnapshotCorrupted(format!("非法词条键值：{rest}"))
                })?;
                messages.push((
                    LocaleTag::parse(loc)?,
                    key.to_string(),
                    unescape_snapshot_value(raw_escaped)?,
                ));
            } else if let Some(val) = line.strip_prefix("CHECKSUM=") {
                expected_checksum = Some(val.to_string());
            } else {
                return Err(LocalizationError::SnapshotCorrupted(format!(
                    "未知快照字段：{line}"
                )));
            }
        }

        let def_tag = default_locale
            .ok_or_else(|| LocalizationError::SnapshotCorrupted("缺少默认语言字段".to_string()))?;
        let mut policy = FallbackPolicy::new(def_tag.clone());
        policy.auto_strip_subtags = auto_strip;
        for (src, chain) in fallbacks {
            policy.add_fallback_chain(src, chain);
        }

        let mut catalog = Self::new(policy)?;
        for loc in locales {
            if loc != def_tag {
                catalog.register_locale(loc)?;
            }
        }
        for (loc, key, tpl) in messages {
            catalog.insert_message(&loc, &key, &tpl)?;
        }

        let expected = expected_checksum
            .ok_or_else(|| LocalizationError::SnapshotCorrupted("缺少校验和字段".to_string()))?;
        let actual = catalog.checksum_hex();
        if expected != actual {
            return Err(LocalizationError::SnapshotChecksumMismatch { expected, actual });
        }

        Ok(catalog)
    }
}

fn validate_message_key(key: &str) -> Result<(), LocalizationError> {
    if key.is_empty() {
        return Err(LocalizationError::EmptyMessageKey);
    }
    if key.starts_with('.') || key.ends_with('.') || key.contains("..") {
        return Err(LocalizationError::InvalidMessageKey(key.to_string()));
    }
    if !key
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_' || b == b'-')
    {
        return Err(LocalizationError::InvalidMessageKey(key.to_string()));
    }
    Ok(())
}

fn render_nodes(
    locale: &LocaleTag,
    key: &str,
    nodes: &[MessageNode],
    args: &BTreeMap<String, MessageArg>,
    plural_value_display: Option<&str>,
    out: &mut String,
) -> Result<(), LocalizationError> {
    for node in nodes {
        match node {
            MessageNode::Literal(text) => out.push_str(text),
            MessageNode::Pound => {
                if let Some(display) = plural_value_display {
                    out.push_str(display);
                } else {
                    out.push('#');
                }
            }
            MessageNode::Argument { name, kind, .. } => {
                let arg = args
                    .get(name)
                    .ok_or_else(|| LocalizationError::MissingArgument {
                        key: key.to_string(),
                        name: name.clone(),
                    })?;
                if matches!(kind, PlaceholderType::Number) && matches!(arg, MessageArg::Text(_)) {
                    return Err(LocalizationError::ArgumentTypeMismatch {
                        key: key.to_string(),
                        name: name.clone(),
                        expected: "number".to_string(),
                        actual: arg.type_label().to_string(),
                    });
                }
                out.push_str(&arg.format_plain());
            }
            MessageNode::Plural {
                name,
                kind,
                offset,
                branches,
            } => {
                let arg = args
                    .get(name)
                    .ok_or_else(|| LocalizationError::MissingArgument {
                        key: key.to_string(),
                        name: name.clone(),
                    })?;
                let (operands, display_str) = arg.as_plural_operands(*offset).ok_or_else(|| {
                    LocalizationError::ArgumentTypeMismatch {
                        key: key.to_string(),
                        name: name.clone(),
                        expected: "number".to_string(),
                        actual: arg.type_label().to_string(),
                    }
                })?;

                let exact_match = arg
                    .as_exact_i64()
                    .and_then(|v| branches.get(&BranchSelector::Exact(v)));

                let selected = if let Some(exact_nodes) = exact_match {
                    exact_nodes
                } else {
                    let cat = evaluate_plural(locale, *kind, operands);
                    branches
                        .get(&BranchSelector::Category(cat))
                        .or_else(|| branches.get(&BranchSelector::Category(PluralCategory::Other)))
                        .ok_or_else(|| LocalizationError::MissingOtherBranch {
                            locale: locale.canonical(),
                            key: key.to_string(),
                            argument: name.clone(),
                        })?
                };
                render_nodes(locale, key, selected, args, Some(&display_str), out)?;
            }
            MessageNode::Select { name, branches } => {
                let arg = args
                    .get(name)
                    .ok_or_else(|| LocalizationError::MissingArgument {
                        key: key.to_string(),
                        name: name.clone(),
                    })?;
                let key_text = arg.format_plain();
                let selected = branches
                    .get(&key_text)
                    .or_else(|| branches.get("other"))
                    .ok_or_else(|| LocalizationError::MissingOtherBranch {
                        locale: locale.canonical(),
                        key: key.to_string(),
                        argument: name.clone(),
                    })?;
                render_nodes(locale, key, selected, args, plural_value_display, out)?;
            }
        }
    }
    Ok(())
}

fn escape_snapshot_value(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            other => out.push(other),
        }
    }
    out
}

fn unescape_snapshot_value(raw: &str) -> Result<String, LocalizationError> {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('\\') => out.push('\\'),
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some(other) => {
                    return Err(LocalizationError::SnapshotCorrupted(format!(
                        "非法转义字符：\\{other}"
                    )));
                }
                None => {
                    return Err(LocalizationError::SnapshotCorrupted(
                        "快照字符串末尾存在悬空转义符".to_string(),
                    ));
                }
            }
        } else {
            out.push(ch);
        }
    }
    Ok(out)
}
