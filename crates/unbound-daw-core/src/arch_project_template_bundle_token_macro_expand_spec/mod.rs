use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MAX_DEFAULT_RECURSION_DEPTH: usize = 8;
const MAX_ALLOWED_OUTPUT_BYTES: usize = 4 * 1024 * 1024;
const MAX_TOKEN_NAME_LEN: usize = 64;
const MAX_BUNDLE_ID_LEN: usize = 96;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TokenKind {
    ProjectName,
    Author,
    SampleRateHz,
    BitDepth,
    TempoBpm,
    TimeSig,
    DateIso,
    UuidHint,
    CustomKey,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenDelimiterStyle {
    DoubleBrace,
    PercentWrap,
    DollarBrace,
}

impl TokenDelimiterStyle {
    pub fn markers(self) -> (&'static str, &'static str) {
        match self {
            Self::DoubleBrace => ("{{", "}}"),
            Self::PercentWrap => ("%", "%"),
            Self::DollarBrace => ("${", "}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaceholderToken {
    pub name: String,
    pub kind: TokenKind,
    pub required: bool,
    pub default_value: Option<String>,
    pub max_len: usize,
    pub allow_empty: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MacroTransform {
    Raw,
    Trim,
    UpperCase,
    LowerCase,
    SnakeCase,
    KebabCase,
    SanitizeFilename,
    DefaultFallback(String),
    TruncateChars(usize),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MacroExpr {
    pub token_name: String,
    pub transforms: Vec<MacroTransform>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TemplateEntryKind {
    ProjectManifest,
    TrackPreset,
    AudioSubdir,
    ReadmeText,
    ScriptHook,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateBundleEntry {
    pub path_template: String,
    pub content_template: String,
    pub kind: TemplateEntryKind,
    pub required: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateBundleSpec {
    pub bundle_id: String,
    pub version: String,
    pub delimiter_style: TokenDelimiterStyle,
    pub tokens: BTreeMap<String, PlaceholderToken>,
    pub entries: Vec<TemplateBundleEntry>,
    pub max_recursion_depth: usize,
    pub max_output_bytes: usize,
    pub allow_unknown_tokens: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpandContext {
    pub values: BTreeMap<String, String>,
    pub strict_mode: bool,
    pub escape_path_segments: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpandedEntry {
    pub resolved_path: String,
    pub resolved_content: String,
    pub kind: TemplateEntryKind,
    pub fallback_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpandDiagnostic {
    pub code: String,
    pub field: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpandReport {
    pub bundle_id: String,
    pub entries: Vec<ExpandedEntry>,
    pub used_tokens: BTreeSet<String>,
    pub defaulted_tokens: BTreeSet<String>,
    pub total_output_bytes: usize,
    pub diagnostics: Vec<ExpandDiagnostic>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExpandError {
    InvalidSpec(String),
    InvalidTokenName(String),
    UnclosedDelimiter {
        position: usize,
    },
    EmptyMacroExpr {
        position: usize,
    },
    UnknownTransform(String),
    InvalidTransformArg(String),
    MissingRequiredToken(String),
    UnknownToken(String),
    EmptyValueDisallowed(String),
    ValueTooLong {
        token: String,
        len: usize,
        max_len: usize,
    },
    RecursionLimitExceeded {
        max_depth: usize,
    },
    CyclicDefaultDependency(String),
    UnsafePathSegment(String),
    OutputSizeExceeded {
        total: usize,
        limit: usize,
    },
}

impl fmt::Display for ExpandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSpec(msg) => write!(f, "模板包规范无效：{msg}"),
            Self::InvalidTokenName(name) => write!(f, "占位符令牌名称非法：{name}"),
            Self::UnclosedDelimiter { position } => {
                write!(f, "模板定界符未闭合，位置偏移：{position}")
            }
            Self::EmptyMacroExpr { position } => {
                write!(f, "宏表达式为空，位置偏移：{position}")
            }
            Self::UnknownTransform(name) => write!(f, "不支持的宏变换函数：{name}"),
            Self::InvalidTransformArg(msg) => write!(f, "宏变换参数无效：{msg}"),
            Self::MissingRequiredToken(name) => write!(f, "缺少必填占位符令牌：{name}"),
            Self::UnknownToken(name) => write!(f, "遇到未声明的占位符令牌：{name}"),
            Self::EmptyValueDisallowed(name) => write!(f, "占位符令牌不允许空值：{name}"),
            Self::ValueTooLong {
                token,
                len,
                max_len,
            } => write!(f, "令牌 {token} 值长度 {len} 超过上限 {max_len}"),
            Self::RecursionLimitExceeded { max_depth } => {
                write!(f, "宏展开递归深度超过上限：{max_depth}")
            }
            Self::CyclicDefaultDependency(chain) => {
                write!(f, "检测到默认值循环依赖：{chain}")
            }
            Self::UnsafePathSegment(path) => write!(f, "展开后的路径存在越界或非法片段：{path}"),
            Self::OutputSizeExceeded { total, limit } => {
                write!(f, "模板展开总字节数 {total} 超过上限 {limit}")
            }
        }
    }
}

impl std::error::Error for ExpandError {}

pub fn is_valid_token_name(name: &str) -> bool {
    if name.is_empty() || name.len() > MAX_TOKEN_NAME_LEN {
        return false;
    }
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !(first.is_ascii_alphabetic() || first == '_') {
        return false;
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.')
}

pub fn validate_bundle_spec(spec: &TemplateBundleSpec) -> Result<(), ExpandError> {
    if spec.bundle_id.trim().is_empty() || spec.bundle_id.len() > MAX_BUNDLE_ID_LEN {
        return Err(ExpandError::InvalidSpec(
            "bundle_id 不能为空且长度不得超过 96 字节".to_string(),
        ));
    }
    if spec.version.trim().is_empty() {
        return Err(ExpandError::InvalidSpec("version 不能为空".to_string()));
    }
    if spec.max_recursion_depth == 0 || spec.max_recursion_depth > MAX_DEFAULT_RECURSION_DEPTH {
        return Err(ExpandError::InvalidSpec(
            "max_recursion_depth 必须位于 1..=8 范围内".to_string(),
        ));
    }
    if spec.max_output_bytes == 0 || spec.max_output_bytes > MAX_ALLOWED_OUTPUT_BYTES {
        return Err(ExpandError::InvalidSpec(
            "max_output_bytes 必须位于 1..=4194304 范围内".to_string(),
        ));
    }
    if spec.entries.is_empty() {
        return Err(ExpandError::InvalidSpec(
            "模板包至少需要一个条目".to_string(),
        ));
    }
    for (key, token) in &spec.tokens {
        if !is_valid_token_name(key) {
            return Err(ExpandError::InvalidTokenName(key.clone()));
        }
        if key != &token.name {
            return Err(ExpandError::InvalidSpec(format!(
                "令牌映射键 {key} 与内部名称 {} 不一致",
                token.name
            )));
        }
        if token.max_len == 0 {
            return Err(ExpandError::InvalidSpec(format!(
                "令牌 {key} 的 max_len 必须大于 0"
            )));
        }
    }
    for entry in &spec.entries {
        if entry.path_template.trim().is_empty() {
            return Err(ExpandError::InvalidSpec(
                "条目 path_template 不能为空".to_string(),
            ));
        }
        let _ = extract_tokens_from_template(&entry.path_template, spec.delimiter_style)?;
        let _ = extract_tokens_from_template(&entry.content_template, spec.delimiter_style)?;
    }
    detect_cyclic_defaults(spec)?;
    Ok(())
}

pub fn parse_macro_expr(raw: &str) -> Result<MacroExpr, ExpandError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(ExpandError::EmptyMacroExpr { position: 0 });
    }
    let mut parts = trimmed.split('|');
    let token_name = parts
        .next()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or(ExpandError::EmptyMacroExpr { position: 0 })?;
    if !is_valid_token_name(token_name) {
        return Err(ExpandError::InvalidTokenName(token_name.to_string()));
    }
    let mut transforms = Vec::new();
    for segment in parts {
        let seg = segment.trim();
        if seg.is_empty() {
            return Err(ExpandError::UnknownTransform("空变换".to_string()));
        }
        let transform = if let Some((func, arg)) = seg.split_once(':') {
            let func_name = func.trim();
            let arg_val = arg.trim();
            match func_name {
                "default" => MacroTransform::DefaultFallback(arg_val.to_string()),
                "truncate" => {
                    let count = arg_val.parse::<usize>().map_err(|_| {
                        ExpandError::InvalidTransformArg(format!(
                            "truncate 参数必须为非负整数：{arg_val}"
                        ))
                    })?;
                    MacroTransform::TruncateChars(count)
                }
                other => return Err(ExpandError::UnknownTransform(other.to_string())),
            }
        } else {
            match seg {
                "raw" => MacroTransform::Raw,
                "trim" => MacroTransform::Trim,
                "upper" => MacroTransform::UpperCase,
                "lower" => MacroTransform::LowerCase,
                "snake" => MacroTransform::SnakeCase,
                "kebab" => MacroTransform::KebabCase,
                "sanitize" => MacroTransform::SanitizeFilename,
                other => return Err(ExpandError::UnknownTransform(other.to_string())),
            }
        };
        transforms.push(transform);
    }
    Ok(MacroExpr {
        token_name: token_name.to_string(),
        transforms,
    })
}

pub fn extract_tokens_from_template(
    text: &str,
    style: TokenDelimiterStyle,
) -> Result<Vec<MacroExpr>, ExpandError> {
    let (open, close) = style.markers();
    let mut exprs = Vec::new();
    let mut cursor = 0usize;
    while let Some(rel_start) = text[cursor..].find(open) {
        let start = cursor + rel_start;
        let inner_start = start + open.len();
        let Some(rel_end) = text[inner_start..].find(close) else {
            return Err(ExpandError::UnclosedDelimiter { position: start });
        };
        let end = inner_start + rel_end;
        let inner = text[inner_start..end].trim();
        if inner.is_empty() {
            return Err(ExpandError::EmptyMacroExpr { position: start });
        }
        exprs.push(parse_macro_expr(inner)?);
        cursor = end + close.len();
    }
    Ok(exprs)
}

pub fn detect_cyclic_defaults(spec: &TemplateBundleSpec) -> Result<(), ExpandError> {
    let mut deps: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (name, token) in &spec.tokens {
        if let Some(def) = &token.default_value {
            let exprs = extract_tokens_from_template(def, spec.delimiter_style)?;
            let refs = exprs.into_iter().map(|e| e.token_name).collect();
            deps.insert(name.clone(), refs);
        }
    }
    let mut visited = BTreeSet::new();
    let mut stack = BTreeSet::new();
    for name in deps.keys() {
        dfs_cycle(name, &deps, &mut visited, &mut stack)?;
    }
    Ok(())
}

fn dfs_cycle(
    node: &str,
    deps: &BTreeMap<String, Vec<String>>,
    visited: &mut BTreeSet<String>,
    stack: &mut BTreeSet<String>,
) -> Result<(), ExpandError> {
    if stack.contains(node) {
        return Err(ExpandError::CyclicDefaultDependency(node.to_string()));
    }
    if visited.contains(node) {
        return Ok(());
    }
    stack.insert(node.to_string());
    if let Some(children) = deps.get(node) {
        for child in children {
            dfs_cycle(child, deps, visited, stack)?;
        }
    }
    stack.remove(node);
    visited.insert(node.to_string());
    Ok(())
}

fn to_separated_case(input: &str, sep: char) -> String {
    let mut out = String::with_capacity(input.len() + 4);
    let mut prev_sep = true;
    for ch in input.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_sep = false;
        } else if !prev_sep && !out.is_empty() {
            out.push(sep);
            prev_sep = true;
        }
    }
    while out.ends_with(sep) {
        out.pop();
    }
    out
}

pub fn sanitize_filename_segment(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        let forbidden = matches!(
            ch,
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\0'
        );
        if forbidden || ch.is_control() {
            out.push('_');
        } else {
            out.push(ch);
        }
    }
    out.trim().trim_matches('.').to_string()
}

pub fn apply_transform_chain(
    initial: &str,
    transforms: &[MacroTransform],
) -> Result<(String, bool), ExpandError> {
    let mut current = initial.to_string();
    let mut used_fallback = false;
    for transform in transforms {
        match transform {
            MacroTransform::Raw => {}
            MacroTransform::Trim => {
                current = current.trim().to_string();
            }
            MacroTransform::UpperCase => {
                current = current.to_uppercase();
            }
            MacroTransform::LowerCase => {
                current = current.to_lowercase();
            }
            MacroTransform::SnakeCase => {
                current = to_separated_case(&current, '_');
            }
            MacroTransform::KebabCase => {
                current = to_separated_case(&current, '-');
            }
            MacroTransform::SanitizeFilename => {
                current = sanitize_filename_segment(&current);
            }
            MacroTransform::DefaultFallback(fallback) => {
                if current.trim().is_empty() {
                    current = fallback.clone();
                    used_fallback = true;
                }
            }
            MacroTransform::TruncateChars(max_chars) => {
                let truncated: String = current.chars().take(*max_chars).collect();
                current = truncated;
            }
        }
    }
    Ok((current, used_fallback))
}

fn resolve_token_raw_value(
    token_name: &str,
    spec: &TemplateBundleSpec,
    ctx: &ExpandContext,
    depth: usize,
    used: &mut BTreeSet<String>,
    defaulted: &mut BTreeSet<String>,
    fallback_count: &mut usize,
) -> Result<String, ExpandError> {
    if depth > spec.max_recursion_depth {
        return Err(ExpandError::RecursionLimitExceeded {
            max_depth: spec.max_recursion_depth,
        });
    }
    if let Some(val) = ctx.values.get(token_name) {
        used.insert(token_name.to_string());
        return Ok(val.clone());
    }
    if let Some(token_spec) = spec.tokens.get(token_name) {
        if let Some(default_tpl) = &token_spec.default_value {
            defaulted.insert(token_name.to_string());
            used.insert(token_name.to_string());
            *fallback_count += 1;
            return expand_with_depth(
                default_tpl,
                spec,
                ctx,
                depth + 1,
                used,
                defaulted,
                fallback_count,
            );
        }
        if token_spec.required || ctx.strict_mode {
            return Err(ExpandError::MissingRequiredToken(token_name.to_string()));
        }
        used.insert(token_name.to_string());
        return Ok(String::new());
    }
    if spec.allow_unknown_tokens && !ctx.strict_mode {
        return Ok(String::new());
    }
    Err(ExpandError::UnknownToken(token_name.to_string()))
}

fn validate_resolved_value(
    token_name: &str,
    value: &str,
    spec: &TemplateBundleSpec,
) -> Result<(), ExpandError> {
    if let Some(token_spec) = spec.tokens.get(token_name) {
        if value.is_empty() && !token_spec.allow_empty {
            return Err(ExpandError::EmptyValueDisallowed(token_name.to_string()));
        }
        if value.chars().count() > token_spec.max_len {
            return Err(ExpandError::ValueTooLong {
                token: token_name.to_string(),
                len: value.chars().count(),
                max_len: token_spec.max_len,
            });
        }
    }
    Ok(())
}

fn expand_with_depth(
    template: &str,
    spec: &TemplateBundleSpec,
    ctx: &ExpandContext,
    depth: usize,
    used: &mut BTreeSet<String>,
    defaulted: &mut BTreeSet<String>,
    fallback_count: &mut usize,
) -> Result<String, ExpandError> {
    if depth > spec.max_recursion_depth {
        return Err(ExpandError::RecursionLimitExceeded {
            max_depth: spec.max_recursion_depth,
        });
    }
    let (open, close) = spec.delimiter_style.markers();
    let mut output = String::with_capacity(template.len());
    let mut cursor = 0usize;
    while let Some(rel_start) = template[cursor..].find(open) {
        let start = cursor + rel_start;
        output.push_str(&template[cursor..start]);
        let inner_start = start + open.len();
        let Some(rel_end) = template[inner_start..].find(close) else {
            return Err(ExpandError::UnclosedDelimiter { position: start });
        };
        let end = inner_start + rel_end;
        let inner = template[inner_start..end].trim();
        if inner.is_empty() {
            return Err(ExpandError::EmptyMacroExpr { position: start });
        }
        let expr = parse_macro_expr(inner)?;
        let raw_val = resolve_token_raw_value(
            &expr.token_name,
            spec,
            ctx,
            depth,
            used,
            defaulted,
            fallback_count,
        )?;
        let (transformed, used_fallback) = apply_transform_chain(&raw_val, &expr.transforms)?;
        if used_fallback {
            *fallback_count += 1;
        }
        validate_resolved_value(&expr.token_name, &transformed, spec)?;
        output.push_str(&transformed);
        cursor = end + close.len();
    }
    output.push_str(&template[cursor..]);
    Ok(output)
}

pub fn expand_template_string(
    template: &str,
    spec: &TemplateBundleSpec,
    ctx: &ExpandContext,
    used: &mut BTreeSet<String>,
    defaulted: &mut BTreeSet<String>,
    fallback_count: &mut usize,
) -> Result<String, ExpandError> {
    expand_with_depth(template, spec, ctx, 0, used, defaulted, fallback_count)
}

fn validate_safe_relative_path(path: &str) -> Result<(), ExpandError> {
    if path.is_empty() || path.starts_with('/') || path.starts_with('\\') {
        return Err(ExpandError::UnsafePathSegment(path.to_string()));
    }
    if path.contains(':') || path.contains('\0') {
        return Err(ExpandError::UnsafePathSegment(path.to_string()));
    }
    for seg in path.split(['/', '\\']) {
        if seg.is_empty() || seg == "." || seg == ".." {
            return Err(ExpandError::UnsafePathSegment(path.to_string()));
        }
    }
    Ok(())
}

pub fn expand_bundle(
    spec: &TemplateBundleSpec,
    ctx: &ExpandContext,
) -> Result<ExpandReport, ExpandError> {
    validate_bundle_spec(spec)?;
    let mut entries = Vec::with_capacity(spec.entries.len());
    let mut used_tokens = BTreeSet::new();
    let mut defaulted_tokens = BTreeSet::new();
    let mut total_output_bytes = 0usize;
    let mut diagnostics = Vec::new();

    for entry in &spec.entries {
        let mut entry_fallbacks = 0usize;
        let mut resolved_path = expand_template_string(
            &entry.path_template,
            spec,
            ctx,
            &mut used_tokens,
            &mut defaulted_tokens,
            &mut entry_fallbacks,
        )?;
        if ctx.escape_path_segments {
            let parts: Vec<String> = resolved_path
                .split('/')
                .map(sanitize_filename_segment)
                .collect();
            resolved_path = parts.join("/");
        }
        validate_safe_relative_path(&resolved_path)?;
        let resolved_content = expand_template_string(
            &entry.content_template,
            spec,
            ctx,
            &mut used_tokens,
            &mut defaulted_tokens,
            &mut entry_fallbacks,
        )?;
        total_output_bytes = total_output_bytes
            .saturating_add(resolved_path.len())
            .saturating_add(resolved_content.len());
        if total_output_bytes > spec.max_output_bytes {
            return Err(ExpandError::OutputSizeExceeded {
                total: total_output_bytes,
                limit: spec.max_output_bytes,
            });
        }
        if entry_fallbacks > 0 {
            diagnostics.push(ExpandDiagnostic {
                code: "TOKEN_DEFAULT_USED".to_string(),
                field: resolved_path.clone(),
                message: format!("条目使用了 {entry_fallbacks} 次默认值回退"),
            });
        }
        entries.push(ExpandedEntry {
            resolved_path,
            resolved_content,
            kind: entry.kind,
            fallback_count: entry_fallbacks,
        });
    }

    for token_name in spec.tokens.keys() {
        if !used_tokens.contains(token_name) {
            diagnostics.push(ExpandDiagnostic {
                code: "TOKEN_UNUSED".to_string(),
                field: token_name.clone(),
                message: format!("声明的令牌 {token_name} 未在任何条目中引用"),
            });
        }
    }

    Ok(ExpandReport {
        bundle_id: spec.bundle_id.clone(),
        entries,
        used_tokens,
        defaulted_tokens,
        total_output_bytes,
        diagnostics,
    })
}

#[cfg(test)]
mod tests;
