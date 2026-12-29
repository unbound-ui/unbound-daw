use serde::{Deserialize, Serialize};
use unbound_ui::theme::ThemeKind;

use crate::views::studio_theme::copy::{
    COPY_THEME_DAYLIGHT_ENV, COPY_THEME_DAYLIGHT_NAME, COPY_THEME_DAYLIGHT_SHORT,
    COPY_THEME_DAYLIGHT_TAGLINE, COPY_THEME_MIDNIGHT_ENV, COPY_THEME_MIDNIGHT_NAME,
    COPY_THEME_MIDNIGHT_SHORT, COPY_THEME_MIDNIGHT_TAGLINE, COPY_THEME_WARM_ENV,
    COPY_THEME_WARM_NAME, COPY_THEME_WARM_SHORT, COPY_THEME_WARM_TAGLINE,
};

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum StudioThemeId {
    #[default]
    MidnightStudio,
    WarmAnalog,
    DaylightHighContrast,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StudioThemeMetadata {
    pub id: StudioThemeId,
    pub slug: &'static str,
    pub display_name: &'static str,
    pub short_name: &'static str,
    pub tagline: &'static str,
    pub recommended_environment: &'static str,
    pub theme_kind: ThemeKind,
    pub min_body_contrast_ratio: f64,
    pub min_ui_contrast_ratio: f64,
}

impl StudioThemeId {
    pub const ALL: [Self; 3] = [
        Self::MidnightStudio,
        Self::WarmAnalog,
        Self::DaylightHighContrast,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::MidnightStudio => 0,
            Self::WarmAnalog => 1,
            Self::DaylightHighContrast => 2,
        }
    }

    pub const fn from_index(index: usize) -> Option<Self> {
        match index {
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

    pub const fn previous(self) -> Self {
        match self {
            Self::MidnightStudio => Self::DaylightHighContrast,
            Self::WarmAnalog => Self::MidnightStudio,
            Self::DaylightHighContrast => Self::WarmAnalog,
        }
    }

    pub const fn theme_kind(self) -> ThemeKind {
        match self {
            Self::MidnightStudio | Self::WarmAnalog => ThemeKind::Dark,
            Self::DaylightHighContrast => ThemeKind::Light,
        }
    }

    pub const fn is_dark(self) -> bool {
        !matches!(self.theme_kind(), ThemeKind::Light)
    }

    pub const fn slug(self) -> &'static str {
        match self {
            Self::MidnightStudio => "midnight-studio",
            Self::WarmAnalog => "warm-analog",
            Self::DaylightHighContrast => "daylight-high-contrast",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        let normalized = raw.trim().to_ascii_lowercase();
        match normalized.as_str() {
            "midnight" | "midnight-studio" | "midnight_studio" | "dark" => {
                Some(Self::MidnightStudio)
            }
            "warm" | "warm-analog" | "warm_analog" | "analog" => Some(Self::WarmAnalog),
            "daylight"
            | "daylight-high-contrast"
            | "daylight_high_contrast"
            | "high-contrast"
            | "high_contrast"
            | "light" => Some(Self::DaylightHighContrast),
            _ => None,
        }
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::MidnightStudio => COPY_THEME_MIDNIGHT_NAME,
            Self::WarmAnalog => COPY_THEME_WARM_NAME,
            Self::DaylightHighContrast => COPY_THEME_DAYLIGHT_NAME,
        }
    }

    pub const fn short_name(self) -> &'static str {
        match self {
            Self::MidnightStudio => COPY_THEME_MIDNIGHT_SHORT,
            Self::WarmAnalog => COPY_THEME_WARM_SHORT,
            Self::DaylightHighContrast => COPY_THEME_DAYLIGHT_SHORT,
        }
    }

    pub const fn tagline(self) -> &'static str {
        match self {
            Self::MidnightStudio => COPY_THEME_MIDNIGHT_TAGLINE,
            Self::WarmAnalog => COPY_THEME_WARM_TAGLINE,
            Self::DaylightHighContrast => COPY_THEME_DAYLIGHT_TAGLINE,
        }
    }

    pub const fn recommended_environment(self) -> &'static str {
        match self {
            Self::MidnightStudio => COPY_THEME_MIDNIGHT_ENV,
            Self::WarmAnalog => COPY_THEME_WARM_ENV,
            Self::DaylightHighContrast => COPY_THEME_DAYLIGHT_ENV,
        }
    }

    pub const fn min_body_contrast_ratio(self) -> f64 {
        match self {
            Self::MidnightStudio | Self::WarmAnalog => 4.5,
            Self::DaylightHighContrast => 7.0,
        }
    }

    pub const fn min_ui_contrast_ratio(self) -> f64 {
        3.0
    }

    pub const fn metadata(self) -> StudioThemeMetadata {
        StudioThemeMetadata {
            id: self,
            slug: self.slug(),
            display_name: self.display_name(),
            short_name: self.short_name(),
            tagline: self.tagline(),
            recommended_environment: self.recommended_environment(),
            theme_kind: self.theme_kind(),
            min_body_contrast_ratio: self.min_body_contrast_ratio(),
            min_ui_contrast_ratio: self.min_ui_contrast_ratio(),
        }
    }
}
