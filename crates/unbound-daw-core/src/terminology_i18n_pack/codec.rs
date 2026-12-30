use std::collections::BTreeSet;

use crate::terminology_i18n_pack::I18nError;
use crate::terminology_i18n_pack::locale::{LocaleTag, TermDomain, fallback_chain_for};

const CODEC_VERSION: &str = "1";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TerminologyState {
    pub active_locale: LocaleTag,
    pub fallback_chain: Vec<LocaleTag>,
    pub show_key_overlay: bool,
    pub pinned_domains: BTreeSet<TermDomain>,
}

impl Default for TerminologyState {
    fn default() -> Self {
        let active_locale = LocaleTag::default();
        Self {
            active_locale,
            fallback_chain: fallback_chain_for(active_locale),
            show_key_overlay: false,
            pinned_domains: BTreeSet::new(),
        }
    }
}

pub fn encode_terminology_state(state: &TerminologyState) -> String {
    let fallback_list: Vec<&str> = state.fallback_chain.iter().map(|l| l.as_bcp47()).collect();
    let domain_list: Vec<&str> = state.pinned_domains.iter().map(|d| d.as_code()).collect();

    format!(
        "v={}\nactive_locale={}\nfallback_chain={}\nshow_key_overlay={}\npinned_domains={}\n",
        CODEC_VERSION,
        state.active_locale.as_bcp47(),
        fallback_list.join(","),
        if state.show_key_overlay {
            "true"
        } else {
            "false"
        },
        domain_list.join(","),
    )
}

pub fn decode_terminology_state(raw: &str) -> Result<TerminologyState, I18nError> {
    let mut version: Option<&str> = None;
    let mut active_locale: Option<LocaleTag> = None;
    let mut fallback_chain: Option<Vec<LocaleTag>> = None;
    let mut show_key_overlay: Option<bool> = None;
    let mut pinned_domains: Option<BTreeSet<TermDomain>> = None;

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Some((key, value)) = trimmed.split_once('=') else {
            return Err(I18nError::InvalidCodecFormat(format!(
                "缺少键值分隔符: {trimmed}"
            )));
        };
        match key.trim() {
            "v" => {
                if version.is_some() {
                    return Err(I18nError::InvalidCodecFormat("重复字段 v".to_owned()));
                }
                version = Some(value.trim());
            }
            "active_locale" => {
                if active_locale.is_some() {
                    return Err(I18nError::InvalidCodecFormat(
                        "重复字段 active_locale".to_owned(),
                    ));
                }
                active_locale = Some(LocaleTag::parse_bcp47(value)?);
            }
            "fallback_chain" => {
                if fallback_chain.is_some() {
                    return Err(I18nError::InvalidCodecFormat(
                        "重复字段 fallback_chain".to_owned(),
                    ));
                }
                let mut chain = Vec::new();
                let mut seen = BTreeSet::new();
                for token in value.split(',') {
                    let t = token.trim();
                    if t.is_empty() {
                        continue;
                    }
                    let loc = LocaleTag::parse_bcp47(t)?;
                    if !seen.insert(loc) {
                        return Err(I18nError::InvalidFallbackChain(format!(
                            "回退链存在重复语言: {}",
                            loc.as_bcp47()
                        )));
                    }
                    chain.push(loc);
                }
                if chain.is_empty() {
                    return Err(I18nError::InvalidFallbackChain("回退链不能为空".to_owned()));
                }
                fallback_chain = Some(chain);
            }
            "show_key_overlay" => {
                if show_key_overlay.is_some() {
                    return Err(I18nError::InvalidCodecFormat(
                        "重复字段 show_key_overlay".to_owned(),
                    ));
                }
                let parsed = match value.trim() {
                    "true" => true,
                    "false" => false,
                    other => {
                        return Err(I18nError::InvalidCodecFormat(format!(
                            "非法布尔值: {other}"
                        )));
                    }
                };
                show_key_overlay = Some(parsed);
            }
            "pinned_domains" => {
                if pinned_domains.is_some() {
                    return Err(I18nError::InvalidCodecFormat(
                        "重复字段 pinned_domains".to_owned(),
                    ));
                }
                let mut set = BTreeSet::new();
                for token in value.split(',') {
                    let t = token.trim();
                    if t.is_empty() {
                        continue;
                    }
                    set.insert(TermDomain::parse_code(t)?);
                }
                pinned_domains = Some(set);
            }
            other => {
                return Err(I18nError::InvalidCodecFormat(format!("未知字段: {other}")));
            }
        }
    }

    let ver = version.ok_or_else(|| I18nError::InvalidCodecFormat("缺少字段 v".to_owned()))?;
    if ver != CODEC_VERSION {
        return Err(I18nError::UnsupportedCodecVersion(ver.to_owned()));
    }

    let locale = active_locale
        .ok_or_else(|| I18nError::InvalidCodecFormat("缺少字段 active_locale".to_owned()))?;
    let chain = fallback_chain
        .ok_or_else(|| I18nError::InvalidCodecFormat("缺少字段 fallback_chain".to_owned()))?;
    let overlay = show_key_overlay
        .ok_or_else(|| I18nError::InvalidCodecFormat("缺少字段 show_key_overlay".to_owned()))?;
    let domains = pinned_domains.unwrap_or_default();

    Ok(TerminologyState {
        active_locale: locale,
        fallback_chain: chain,
        show_key_overlay: overlay,
        pinned_domains: domains,
    })
}
