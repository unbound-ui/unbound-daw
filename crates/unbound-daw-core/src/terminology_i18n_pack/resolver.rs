use std::collections::{BTreeMap, BTreeSet};

use crate::terminology_i18n_pack::I18nError;
use crate::terminology_i18n_pack::glossary::TermEntry;
use crate::terminology_i18n_pack::locale::LocaleTag;

pub fn resolve_term<'a>(
    entries: &'a BTreeMap<String, TermEntry>,
    key: &str,
    chain: &[LocaleTag],
) -> Option<(LocaleTag, &'a str)> {
    let entry = entries.get(key)?;
    for locale in chain {
        if let Some(value) = entry.translations.get(locale)
            && !value.trim().is_empty()
        {
            return Some((*locale, value.as_str()));
        }
    }
    None
}

pub fn extract_placeholders(template: &str) -> Result<BTreeSet<String>, I18nError> {
    let mut found = BTreeSet::new();
    let mut chars = template.char_indices().peekable();

    while let Some((idx, ch)) = chars.next() {
        match ch {
            '{' => {
                if let Some(&(_, '{')) = chars.peek() {
                    let _ = chars.next();
                    continue;
                }
                let mut name = String::new();
                let mut closed = false;
                while let Some((inner_idx, inner_ch)) = chars.next() {
                    match inner_ch {
                        '{' => return Err(I18nError::NestedOpenBrace(inner_idx)),
                        '}' => {
                            closed = true;
                            break;
                        }
                        other => name.push(other),
                    }
                }
                if !closed {
                    return Err(I18nError::UnclosedBrace(idx));
                }
                let trimmed = name.trim();
                if trimmed.is_empty() {
                    return Err(I18nError::EmptyPlaceholder(idx));
                }
                found.insert(trimmed.to_owned());
            }
            '}' => {
                if let Some(&(_, '}')) = chars.peek() {
                    let _ = chars.next();
                    continue;
                }
                return Err(I18nError::UnmatchedClosingBrace(idx));
            }
            _ => {}
        }
    }

    Ok(found)
}

pub fn format_term(template: &str, args: &BTreeMap<String, String>) -> Result<String, I18nError> {
    let mut output = String::with_capacity(template.len());
    let mut chars = template.char_indices().peekable();

    while let Some((idx, ch)) = chars.next() {
        match ch {
            '{' => {
                if let Some(&(_, '{')) = chars.peek() {
                    let _ = chars.next();
                    output.push('{');
                    continue;
                }
                let mut name = String::new();
                let mut closed = false;
                while let Some((inner_idx, inner_ch)) = chars.next() {
                    match inner_ch {
                        '{' => return Err(I18nError::NestedOpenBrace(inner_idx)),
                        '}' => {
                            closed = true;
                            break;
                        }
                        other => name.push(other),
                    }
                }
                if !closed {
                    return Err(I18nError::UnclosedBrace(idx));
                }
                let trimmed = name.trim();
                if trimmed.is_empty() {
                    return Err(I18nError::EmptyPlaceholder(idx));
                }
                let value = args
                    .get(trimmed)
                    .ok_or_else(|| I18nError::MissingPlaceholderArg(trimmed.to_owned()))?;
                output.push_str(value);
            }
            '}' => {
                if let Some(&(_, '}')) = chars.peek() {
                    let _ = chars.next();
                    output.push('}');
                    continue;
                }
                return Err(I18nError::UnmatchedClosingBrace(idx));
            }
            other => output.push(other),
        }
    }

    Ok(output)
}
