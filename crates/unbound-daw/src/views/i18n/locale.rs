use serde::{Deserialize, Serialize};

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
pub enum Locale {
    #[default]
    ZhCn,
    EnUs,
}

impl Locale {
    pub const ALL: &'static [Self] = &[Self::ZhCn, Self::EnUs];

    pub const fn tag(self) -> &'static str {
        match self {
            Self::ZhCn => "zh-CN",
            Self::EnUs => "en-US",
        }
    }

    pub const fn native_name(self) -> &'static str {
        match self {
            Self::ZhCn => "简体中文",
            Self::EnUs => "English (US)",
        }
    }

    pub const fn short_label(self) -> &'static str {
        match self {
            Self::ZhCn => "中文",
            Self::EnUs => "EN",
        }
    }

    pub const fn is_default(self) -> bool {
        matches!(self, Self::ZhCn)
    }

    pub const fn index(self) -> usize {
        match self {
            Self::ZhCn => 0,
            Self::EnUs => 1,
        }
    }

    pub const fn from_index(index: usize) -> Option<Self> {
        match index {
            0 => Some(Self::ZhCn),
            1 => Some(Self::EnUs),
            _ => None,
        }
    }

    pub const fn toggle(self) -> Self {
        match self {
            Self::ZhCn => Self::EnUs,
            Self::EnUs => Self::ZhCn,
        }
    }

    pub const fn fallback_chain(self) -> &'static [Self] {
        match self {
            Self::ZhCn => &[Self::ZhCn],
            Self::EnUs => &[Self::EnUs, Self::ZhCn],
        }
    }

    pub fn from_tag(raw: &str) -> Option<Self> {
        let normalized = raw.trim().replace('_', "-").to_ascii_lowercase();
        match normalized.as_str() {
            "zh" | "zh-cn" | "zh-hans" | "zh-hans-cn" => Some(Self::ZhCn),
            "en" | "en-us" | "en-gb" => Some(Self::EnUs),
            _ => None,
        }
    }

    pub fn resolve_or_default(raw: &str) -> Self {
        Self::from_tag(raw).unwrap_or_default()
    }
}
