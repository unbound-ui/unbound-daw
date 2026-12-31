use std::collections::BTreeMap;

use crate::terminology_i18n_pack::glossary::TermEntry;
use crate::terminology_i18n_pack::locale::LocaleTag;
use crate::terminology_i18n_pack::resolver::extract_placeholders;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TerminologyAuditReport {
    pub locale: LocaleTag,
    pub total_keys: usize,
    pub translated_keys: usize,
    pub missing_keys: Vec<String>,
    pub placeholder_mismatches: Vec<String>,
    pub forbidden_term_hits: Vec<String>,
    pub coverage_bps: u16,
}

pub fn audit_locale(
    entries: &BTreeMap<String, TermEntry>,
    locale: LocaleTag,
) -> TerminologyAuditReport {
    let total_keys = entries.len();
    let mut translated_keys = 0usize;
    let mut missing_keys = Vec::new();
    let mut placeholder_mismatches = Vec::new();
    let mut forbidden_term_hits = Vec::new();

    for (key, entry) in entries {
        let Some(text) = entry.translations.get(&locale) else {
            missing_keys.push(key.clone());
            continue;
        };

        if text.trim().is_empty() {
            missing_keys.push(key.clone());
            continue;
        }

        translated_keys += 1;

        match extract_placeholders(text) {
            Ok(actual) => {
                if actual != entry.placeholders {
                    placeholder_mismatches.push(key.clone());
                }
            }
            Err(_) => {
                placeholder_mismatches.push(key.clone());
            }
        }

        if let Some(variants) = entry.forbidden_variants.get(&locale) {
            let has_hit = variants
                .iter()
                .any(|variant| !variant.is_empty() && text.contains(variant.as_str()));
            if has_hit {
                forbidden_term_hits.push(key.clone());
            }
        }
    }

    let coverage_bps = if total_keys == 0 {
        0
    } else {
        let scaled = (translated_keys as u128).saturating_mul(10_000) / (total_keys as u128);
        u16::try_from(scaled).unwrap_or(10_000)
    };

    TerminologyAuditReport {
        locale,
        total_keys,
        translated_keys,
        missing_keys,
        placeholder_mismatches,
        forbidden_term_hits,
        coverage_bps,
    }
}

pub fn audit_all_locales(entries: &BTreeMap<String, TermEntry>) -> Vec<TerminologyAuditReport> {
    LocaleTag::ALL
        .iter()
        .copied()
        .map(|locale| audit_locale(entries, locale))
        .collect()
}
