use serde::{Deserialize, Serialize};
use unbound_ui::theme::ThemeKind;

use crate::views::studio_theme::copy::{
    COPY_THEME_DAYLIGHT_DESC, COPY_THEME_DAYLIGHT_NAME, COPY_THEME_DAYLIGHT_SHORT,
    COPY_THEME_MIDNIGHT_DESC, COPY_THEME_MIDNIGHT_NAME, COPY_THEME_MIDNIGHT_SHORT,
    COPY_THEME_WARM_DESC, COPY_THEME_WARM_NAME, COPY_THEME_WARM_SHORT,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StudioThemeId {
    #[default]
    MidnightStudio,
    WarmAnalog,
    DaylightHighContrast,
}

pub const ALL_STUDIO_THEMES: [StudioThemeId; 3] = [
    StudioThemeId::MidnightStudio,
    StudioThemeId::WarmAnalog,
    StudioThemeId::DaylightHighContrast,
];

impl StudioThemeId {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::MidnightStudio => "midnight_studio",
            Self::WarmAnalog => "warm_analog",
            Self::DaylightHighContrast => "daylight_high_contrast",
        }
    }

    pub fn parse_id(raw: &str) -> Option<Self> {
        let normalized = raw.trim().to_ascii_lowercase();
        match normalized.as_str() {
            "midnight_studio" | "midnight" | "studio_dark" | "dark" | "暗夜专业棚" => {
                Some(Self::MidnightStudio)
            }
            "warm_analog" | "warm" | "analog" | "暖木模拟" => Some(Self::WarmAnalog),
            "daylight_high_contrast"
            | "daylight"
            | "high_contrast"
            | "light"
            | "浅色高对比日间"
            | "日间高对比" => Some(Self::DaylightHighContrast),
            _ => None,
        }
    }

    pub const fn theme_kind(self) -> ThemeKind {
        match self {
            Self::MidnightStudio | Self::WarmAnalog => ThemeKind::Dark,
            Self::DaylightHighContrast => ThemeKind::HighContrast,
        }
    }

    pub const fn is_dark(self) -> bool {
        matches!(self, Self::MidnightStudio | Self::WarmAnalog)
    }

    pub const fn is_high_contrast(self) -> bool {
        matches!(self, Self::DaylightHighContrast)
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::MidnightStudio => COPY_THEME_MIDNIGHT_NAME,
            Self::WarmAnalog => COPY_THEME_WARM_NAME,
            Self::DaylightHighContrast => COPY_THEME_DAYLIGHT_NAME,
        }
    }

    pub const fn short_label(self) -> &'static str {
        match self {
            Self::MidnightStudio => COPY_THEME_MIDNIGHT_SHORT,
            Self::WarmAnalog => COPY_THEME_WARM_SHORT,
            Self::DaylightHighContrast => COPY_THEME_DAYLIGHT_SHORT,
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::MidnightStudio => COPY_THEME_MIDNIGHT_DESC,
            Self::WarmAnalog => COPY_THEME_WARM_DESC,
            Self::DaylightHighContrast => COPY_THEME_DAYLIGHT_DESC,
        }
    }

    pub const fn index(self) -> usize {
        match self {
            Self::MidnightStudio => 0,
            Self::WarmAnalog => 1,
            Self::DaylightHighContrast => 2,
        }
    }

    pub const fn from_index(idx: usize) -> Option<Self> {
        match idx {
            0 => Some(Self::MidnightStudio),
            1 => Some(Self::WarmAnalog),
            2 => Some(Self::DaylightHighContrast),
            _ => None,
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::MidnightStudio => Self::WarmAnalog,
            Self::WarmAnalog => Self::DaylightHighContrast,
            Self::DaylightHighContrast => Self::MidnightStudio,
        }
    }

    pub const fn prev(self) -> Self {
        match self {
            Self::MidnightStudio => Self::DaylightHighContrast,
            Self::WarmAnalog => Self::MidnightStudio,
            Self::DaylightHighContrast => Self::WarmAnalog,
        }
    }
}
