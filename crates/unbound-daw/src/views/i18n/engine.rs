use std::collections::BTreeSet;

use thiserror::Error;

use crate::views::i18n::catalog_en_us::lookup_en_us;
use crate::views::i18n::catalog_zh_cn::lookup_zh_cn;
use crate::views::i18n::keys::MessageKey;
use crate::views::i18n::locale::Locale;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("malformed placeholder braces")]
pub struct PlaceholderSyntaxError;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum FormatError {
    #[error("missing placeholder value for `{placeholder}` in key `{key}`")]
    MissingPlaceholder {
        key: &'static str,
        placeholder: String,
    },
    #[error("unresolved placeholder `{placeholder}` remained in key `{key}`")]
    UnresolvedPlaceholder {
        key: &'static str,
        placeholder: String,
    },
    #[error("malformed placeholder braces in key `{key}`")]
    MalformedBraces { key: &'static str },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Translator {
    locale: Locale,
}

impl Translator {
    pub const fn new(locale: Locale) -> Self {
        Self { locale }
    }

    pub const fn locale(self) -> Locale {
        self.locale
    }

    pub const fn with_locale(self, locale: Locale) -> Self {
        Self { locale }
    }

    pub const fn t(self, key: MessageKey) -> &'static str {
        lookup_raw(self.locale, key)
    }

    pub fn format(self, key: MessageKey, args: &[(&str, &str)]) -> Result<String, FormatError> {
        format_message(self.locale, key, args)
    }
}

pub const fn lookup_raw(locale: Locale, key: MessageKey) -> &'static str {
    match locale {
        Locale::ZhCn => lookup_zh_cn(key),
        Locale::EnUs => lookup_en_us(key),
    }
}

pub fn lookup_with_fallback(locale: Locale, key: MessageKey) -> &'static str {
    for &candidate in locale.fallback_chain() {
        let text = lookup_raw(candidate, key);
        if !text.trim().is_empty() {
            return text;
        }
    }
    lookup_zh_cn(key)
}

pub fn extract_placeholders(template: &str) -> Result<Vec<&str>, PlaceholderSyntaxError> {
    let mut placeholders = Vec::new();
    let bytes = template.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'{' => {
                let start = i + 1;
                let mut end = start;
                while end < bytes.len() && bytes[end] != b'}' {
                    if bytes[end] == b'{' {
                        return Err(PlaceholderSyntaxError);
                    }
                    end += 1;
                }
                if end >= bytes.len() || end == start {
                    return Err(PlaceholderSyntaxError);
                }
                placeholders.push(&template[start..end]);
                i = end + 1;
            }
            b'}' => return Err(PlaceholderSyntaxError),
            _ => i += 1,
        }
    }
    Ok(placeholders)
}

pub fn format_message(
    locale: Locale,
    key: MessageKey,
    args: &[(&str, &str)],
) -> Result<String, FormatError> {
    let template = lookup_with_fallback(locale, key);
    let placeholders = extract_placeholders(template)
        .map_err(|_| FormatError::MalformedBraces { key: key.code() })?;

    let mut out = String::with_capacity(template.len() + 32);
    let mut cursor = 0usize;
    let bytes = template.as_bytes();
    while cursor < bytes.len() {
        if bytes[cursor] == b'{' {
            let start = cursor + 1;
            let mut end = start;
            while end < bytes.len() && bytes[end] != b'}' {
                end += 1;
            }
            let name = &template[start..end];
            let Some((_, value)) = args.iter().find(|(k, _)| *k == name) else {
                return Err(FormatError::MissingPlaceholder {
                    key: key.code(),
                    placeholder: name.to_string(),
                });
            };
            out.push_str(value);
            cursor = end + 1;
        } else {
            let ch = template[cursor..].chars().next().unwrap_or_default();
            out.push(ch);
            cursor += ch.len_utf8();
        }
    }

    if let Ok(remained) = extract_placeholders(&out)
        && let Some(first) = remained.first()
    {
        return Err(FormatError::UnresolvedPlaceholder {
            key: key.code(),
            placeholder: (*first).to_string(),
        });
    }

    let _ = placeholders;
    Ok(out)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogAuditReport {
    pub total_keys: usize,
    pub zh_cn_covered: usize,
    pub en_us_covered: usize,
    pub empty_entries: Vec<String>,
    pub placeholder_mismatches: Vec<String>,
    pub zh_cn_terminology_violations: Vec<String>,
    pub duplicate_codes: Vec<String>,
}

impl CatalogAuditReport {
    pub fn is_clean(&self) -> bool {
        self.zh_cn_covered == self.total_keys
            && self.en_us_covered == self.total_keys
            && self.empty_entries.is_empty()
            && self.placeholder_mismatches.is_empty()
            && self.zh_cn_terminology_violations.is_empty()
            && self.duplicate_codes.is_empty()
    }
}

pub fn audit_catalog_integrity() -> CatalogAuditReport {
    let forbidden_zh_terms = ["音轨", "拍/分"];
    let mut seen_codes = BTreeSet::new();
    let mut duplicate_codes = Vec::new();
    let mut empty_entries = Vec::new();
    let mut placeholder_mismatches = Vec::new();
    let mut zh_cn_terminology_violations = Vec::new();
    let mut zh_cn_covered = 0usize;
    let mut en_us_covered = 0usize;

    for &key in MessageKey::ALL {
        let code = key.code();
        if !seen_codes.insert(code) {
            duplicate_codes.push(code.to_string());
        }

        let zh = lookup_zh_cn(key);
        let en = lookup_en_us(key);

        if zh.trim().is_empty() {
            empty_entries.push(format!("zh-CN:{code}"));
        } else {
            zh_cn_covered += 1;
        }

        if en.trim().is_empty() {
            empty_entries.push(format!("en-US:{code}"));
        } else {
            en_us_covered += 1;
        }

        for term in forbidden_zh_terms {
            if zh.contains(term) {
                zh_cn_terminology_violations.push(format!("{code} contains {term}"));
            }
        }

        let expected: BTreeSet<&str> = key.expected_placeholders().iter().copied().collect();
        match (extract_placeholders(zh), extract_placeholders(en)) {
            (Ok(zh_ph), Ok(en_ph)) => {
                let zh_set: BTreeSet<&str> = zh_ph.into_iter().collect();
                let en_set: BTreeSet<&str> = en_ph.into_iter().collect();
                if zh_set != en_set || zh_set != expected {
                    placeholder_mismatches.push(format!(
                        "{code}: expected={expected:?}, zh={zh_set:?}, en={en_set:?}"
                    ));
                }
            }
            _ => {
                placeholder_mismatches.push(format!("{code}: malformed placeholder syntax"));
            }
        }
    }

    CatalogAuditReport {
        total_keys: MessageKey::ALL.len(),
        zh_cn_covered,
        en_us_covered,
        empty_entries,
        placeholder_mismatches,
        zh_cn_terminology_violations,
        duplicate_codes,
    }
}
