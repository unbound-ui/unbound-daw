pub mod audit;
pub mod codec;
pub mod glossary;
pub mod locale;
pub mod resolver;

#[cfg(test)]
mod tests;

use std::error::Error;
use std::fmt;

pub const TERMINOLOGY_I18N_EXT_KEY: &str = "terminology_i18n_pack_v1";

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum I18nError {
    MissingPlaceholderArg(String),
    UnclosedBrace(usize),
    UnmatchedClosingBrace(usize),
    EmptyPlaceholder(usize),
    NestedOpenBrace(usize),
    InvalidLocaleTag(String),
    InvalidDomainCode(String),
    InvalidCodecFormat(String),
    UnsupportedCodecVersion(String),
    InvalidFallbackChain(String),
}

impl fmt::Display for I18nError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingPlaceholderArg(name) => write!(f, "缺少占位符参数: {name}"),
            Self::UnclosedBrace(pos) => write!(f, "未闭合的左大括号，位置: {pos}"),
            Self::UnmatchedClosingBrace(pos) => write!(f, "多余的右大括号，位置: {pos}"),
            Self::EmptyPlaceholder(pos) => write!(f, "空的占位符名称，位置: {pos}"),
            Self::NestedOpenBrace(pos) => write!(f, "占位符内禁止嵌套左大括号，位置: {pos}"),
            Self::InvalidLocaleTag(tag) => write!(f, "无效的语言区域标签: {tag}"),
            Self::InvalidDomainCode(code) => write!(f, "无效的术语领域标识: {code}"),
            Self::InvalidCodecFormat(msg) => write!(f, "术语状态编解码格式错误: {msg}"),
            Self::UnsupportedCodecVersion(ver) => write!(f, "不支持的术语状态版本: {ver}"),
            Self::InvalidFallbackChain(msg) => write!(f, "无效的回退链配置: {msg}"),
        }
    }
}

impl Error for I18nError {}

pub use audit::{TerminologyAuditReport, audit_all_locales, audit_locale};
pub use codec::{TerminologyState, decode_terminology_state, encode_terminology_state};
pub use glossary::{TermEntry, default_glossary, default_zh_cn_glossary, entries_in_domain};
pub use locale::{LocaleTag, TermDomain, fallback_chain_for};
pub use resolver::{extract_placeholders, format_term, resolve_term};
