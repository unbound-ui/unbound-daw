use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::foley_ucs_batch::error::FoleyBatchError;
use crate::foley_ucs_batch::ucs_catalog::{UcsCategoryEntry, lookup_ucs_category};

pub const MAX_UCS_FILENAME_BYTES: usize = 255;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UcsNamingRequest {
    pub cat_id: String,
    pub user_category: Option<String>,
    pub fx_name: String,
    pub creator_id: String,
    pub source_id: String,
    pub user_data: Option<String>,
    pub description_zh: String,
}

fn is_illegal_path_or_ucs_delimiter(ch: char) -> bool {
    matches!(
        ch,
        '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '_' | '.'
    ) || ch.is_control()
}

pub(crate) fn sanitize_ascii_identifier(
    raw: &str,
    field: &'static str,
    uppercase: bool,
) -> Result<String, FoleyBatchError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(FoleyBatchError::InvalidField {
            field,
            reason: "must not be empty".to_string(),
        });
    }
    let mut out = String::with_capacity(trimmed.len());
    for ch in trimmed.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(if uppercase {
                ch.to_ascii_uppercase()
            } else {
                ch
            });
        }
    }
    if out.is_empty() {
        return Err(FoleyBatchError::InvalidField {
            field,
            reason: "must contain at least one ASCII alphanumeric character".to_string(),
        });
    }
    Ok(out)
}

pub(crate) fn sanitize_ucs_segment(
    raw: &str,
    field: &'static str,
) -> Result<String, FoleyBatchError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(FoleyBatchError::InvalidField {
            field,
            reason: "must not be empty".to_string(),
        });
    }
    let mut out = String::with_capacity(trimmed.len());
    let mut prev_space = false;
    for ch in trimmed.chars() {
        if is_illegal_path_or_ucs_delimiter(ch) || ch.is_whitespace() {
            if !out.is_empty() && !prev_space {
                out.push(' ');
                prev_space = true;
            }
        } else {
            out.push(ch);
            prev_space = false;
        }
    }
    let cleaned = out.trim().to_string();
    if cleaned.is_empty() {
        return Err(FoleyBatchError::InvalidField {
            field,
            reason: "empty after illegal character sanitization".to_string(),
        });
    }
    Ok(cleaned)
}

pub(crate) fn sanitize_optional_segment(
    raw: Option<&str>,
    field: &'static str,
) -> Result<Option<String>, FoleyBatchError> {
    match raw {
        None => Ok(None),
        Some(value) => {
            if value.trim().is_empty() {
                Ok(None)
            } else {
                Ok(Some(sanitize_ucs_segment(value, field)?))
            }
        }
    }
}

pub(crate) fn resolve_ucs_entry(
    cat_id: &str,
) -> Result<&'static UcsCategoryEntry, FoleyBatchError> {
    let trimmed = cat_id.trim();
    if trimmed.is_empty() {
        return Err(FoleyBatchError::InvalidField {
            field: "cat_id",
            reason: "must not be empty".to_string(),
        });
    }
    if !trimmed.chars().all(|ch| ch.is_ascii_alphanumeric()) {
        return Err(FoleyBatchError::UnknownUcsCatId {
            cat_id: trimmed.to_string(),
        });
    }
    lookup_ucs_category(trimmed).ok_or_else(|| FoleyBatchError::UnknownUcsCatId {
        cat_id: trimmed.to_string(),
    })
}

pub fn format_ucs_filename(
    req: &UcsNamingRequest,
    variation_index: u16,
) -> Result<String, FoleyBatchError> {
    let entry = resolve_ucs_entry(&req.cat_id)?;
    let user_category = sanitize_optional_segment(req.user_category.as_deref(), "user_category")?;
    let fx_name = sanitize_ucs_segment(&req.fx_name, "fx_name")?;
    let creator_id = sanitize_ascii_identifier(&req.creator_id, "creator_id", true)?;
    let source_id = sanitize_ascii_identifier(&req.source_id, "source_id", true)?;
    let user_data = sanitize_optional_segment(req.user_data.as_deref(), "user_data")?;

    let mut filename = String::with_capacity(96);
    filename.push_str(entry.cat_id);
    if let Some(uc) = user_category {
        filename.push('_');
        filename.push_str(&uc);
    }
    filename.push('-');
    filename.push_str(&fx_name);
    filename.push('_');
    filename.push_str(&creator_id);
    filename.push('_');
    filename.push_str(&source_id);
    if let Some(ud) = user_data {
        filename.push('_');
        filename.push_str(&ud);
    }
    filename.push_str(&format!("_v{variation_index:02}.wav"));

    if filename.len() > MAX_UCS_FILENAME_BYTES {
        return Err(FoleyBatchError::FilenameTooLong {
            length: filename.len(),
            max: MAX_UCS_FILENAME_BYTES,
        });
    }
    Ok(filename)
}

pub(crate) fn build_bwf_description(
    entry: &UcsCategoryEntry,
    req: &UcsNamingRequest,
    variation_index: u16,
) -> String {
    let desc_zh = req.description_zh.trim();
    if desc_zh.is_empty() {
        format!(
            "[{}] {}/{} ({}/{}) - {} v{:02}",
            entry.cat_id,
            entry.category_en,
            entry.subcategory_en,
            entry.category_zh,
            entry.subcategory_zh,
            req.fx_name.trim(),
            variation_index
        )
    } else {
        format!(
            "[{}] {}/{} ({}/{}) - {} | {} v{:02}",
            entry.cat_id,
            entry.category_en,
            entry.subcategory_en,
            entry.category_zh,
            entry.subcategory_zh,
            req.fx_name.trim(),
            desc_zh,
            variation_index
        )
    }
}

pub(crate) fn build_ixml_keywords(entry: &UcsCategoryEntry, req: &UcsNamingRequest) -> String {
    let mut keywords = BTreeSet::new();
    keywords.insert(entry.cat_id.to_string());
    keywords.insert(entry.category_en.to_string());
    keywords.insert(entry.subcategory_en.to_string());
    keywords.insert(entry.category_zh.to_string());
    keywords.insert(entry.subcategory_zh.to_string());
    for syn in entry.synonyms_zh {
        keywords.insert((*syn).to_string());
    }
    if let Some(uc) = &req.user_category {
        let trimmed = uc.trim();
        if !trimmed.is_empty() {
            keywords.insert(trimmed.to_string());
        }
    }
    if let Some(ud) = &req.user_data {
        let trimmed = ud.trim();
        if !trimmed.is_empty() {
            keywords.insert(trimmed.to_string());
        }
    }
    keywords.into_iter().collect::<Vec<_>>().join(", ")
}
