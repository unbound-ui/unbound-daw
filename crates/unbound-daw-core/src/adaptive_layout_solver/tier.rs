use serde::{Deserialize, Serialize};

pub const COMPACT_NARROW_MAX_WIDTH_PX: f32 = 1360.0;
pub const STANDARD_DESKTOP_MAX_WIDTH_PX: f32 = 2400.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ViewportTier {
    CompactNarrow,
    StandardDesktop,
    UltrawideOr4k,
}

impl ViewportTier {
    pub const ALL: [Self; 3] = [
        Self::CompactNarrow,
        Self::StandardDesktop,
        Self::UltrawideOr4k,
    ];

    #[must_use]
    pub const fn display_name_zh(self) -> &'static str {
        match self {
            Self::CompactNarrow => "窄屏紧凑",
            Self::StandardDesktop => "标准桌面",
            Self::UltrawideOr4k => "4K 宽屏",
        }
    }

    #[must_use]
    pub const fn default_studio_mode(self) -> StudioLayoutMode {
        match self {
            Self::CompactNarrow => StudioLayoutMode::SingleColumnTabbed,
            Self::StandardDesktop => StudioLayoutMode::SplitDualColumn,
            Self::UltrawideOr4k => StudioLayoutMode::ExpandedWideThreeColumn,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum StudioLayoutMode {
    SingleColumnTabbed,
    SplitDualColumn,
    ExpandedWideThreeColumn,
}

impl StudioLayoutMode {
    #[must_use]
    pub const fn display_name_zh(self) -> &'static str {
        match self {
            Self::SingleColumnTabbed => "单栏页签",
            Self::SplitDualColumn => "双栏分屏",
            Self::ExpandedWideThreeColumn => "三栏宽屏",
        }
    }

    #[must_use]
    pub const fn column_count(self) -> usize {
        match self {
            Self::SingleColumnTabbed => 1,
            Self::SplitDualColumn => 2,
            Self::ExpandedWideThreeColumn => 3,
        }
    }
}

#[must_use]
pub fn sanitize_scale_factor(scale_factor: f32) -> f32 {
    if scale_factor.is_finite() && scale_factor > 0.0 {
        scale_factor.clamp(0.75, 4.0)
    } else {
        1.0
    }
}

#[must_use]
pub fn classify_viewport_tier(width_px: f32, scale_factor: f32) -> ViewportTier {
    let _scale = sanitize_scale_factor(scale_factor);
    let safe_width = if width_px.is_finite() && width_px > 0.0 {
        width_px
    } else {
        1280.0
    };
    if safe_width < COMPACT_NARROW_MAX_WIDTH_PX {
        ViewportTier::CompactNarrow
    } else if safe_width < STANDARD_DESKTOP_MAX_WIDTH_PX {
        ViewportTier::StandardDesktop
    } else {
        ViewportTier::UltrawideOr4k
    }
}
