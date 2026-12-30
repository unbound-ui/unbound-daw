use serde::{Deserialize, Serialize};
use unbound_ui::math::Rect;

use crate::views::a11y_dpi_layout::copy::{
    COPY_BREAKPOINT_COMPACT, COPY_BREAKPOINT_STANDARD, COPY_BREAKPOINT_ULTRAWIDE,
    COPY_BREAKPOINT_WIDE, COPY_SCALE_100, COPY_SCALE_125, COPY_SCALE_150, COPY_SCALE_200,
    COPY_VIEWPORT_1024X720, COPY_VIEWPORT_1280X800, COPY_VIEWPORT_1920X1080,
    COPY_VIEWPORT_2560X1440, COPY_VIEWPORT_3840X2160,
};

pub const MIN_SAFE_HIT_TARGET_PX: f32 = 24.0;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum DpiScalePreset {
    #[default]
    Scale100,
    Scale125,
    Scale150,
    Scale200,
}

impl DpiScalePreset {
    pub const ALL: [Self; 4] = [
        Self::Scale100,
        Self::Scale125,
        Self::Scale150,
        Self::Scale200,
    ];

    #[must_use]
    pub const fn factor(self) -> f32 {
        match self {
            Self::Scale100 => 1.0,
            Self::Scale125 => 1.25,
            Self::Scale150 => 1.5,
            Self::Scale200 => 2.0,
        }
    }

    #[must_use]
    pub const fn percent(self) -> u16 {
        match self {
            Self::Scale100 => 100,
            Self::Scale125 => 125,
            Self::Scale150 => 150,
            Self::Scale200 => 200,
        }
    }

    #[must_use]
    pub fn from_factor(scale_factor: f32) -> Self {
        let clamped = sanitize_scale(scale_factor);
        if clamped < 1.125 {
            Self::Scale100
        } else if clamped < 1.375 {
            Self::Scale125
        } else if clamped < 1.75 {
            Self::Scale150
        } else {
            Self::Scale200
        }
    }

    #[must_use]
    pub const fn is_high_dpi(self) -> bool {
        matches!(self, Self::Scale150 | Self::Scale200)
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Scale100 => COPY_SCALE_100,
            Self::Scale125 => COPY_SCALE_125,
            Self::Scale150 => COPY_SCALE_150,
            Self::Scale200 => COPY_SCALE_200,
        }
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum ViewportPreset {
    Compact1024x720,
    #[default]
    Laptop1280x800,
    FullHd1920x1080,
    Qhd2560x1440,
    Uhd3840x2160,
}

impl ViewportPreset {
    pub const ALL: [Self; 5] = [
        Self::Compact1024x720,
        Self::Laptop1280x800,
        Self::FullHd1920x1080,
        Self::Qhd2560x1440,
        Self::Uhd3840x2160,
    ];

    #[must_use]
    pub const fn dimensions_px(self) -> (f32, f32) {
        match self {
            Self::Compact1024x720 => (1024.0, 720.0),
            Self::Laptop1280x800 => (1280.0, 800.0),
            Self::FullHd1920x1080 => (1920.0, 1080.0),
            Self::Qhd2560x1440 => (2560.0, 1440.0),
            Self::Uhd3840x2160 => (3840.0, 2160.0),
        }
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Compact1024x720 => COPY_VIEWPORT_1024X720,
            Self::Laptop1280x800 => COPY_VIEWPORT_1280X800,
            Self::FullHd1920x1080 => COPY_VIEWPORT_1920X1080,
            Self::Qhd2560x1440 => COPY_VIEWPORT_2560X1440,
            Self::Uhd3840x2160 => COPY_VIEWPORT_3840X2160,
        }
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum DensityBreakpoint {
    Compact,
    #[default]
    Standard,
    Wide,
    UltraWide,
}

impl DensityBreakpoint {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Compact => COPY_BREAKPOINT_COMPACT,
            Self::Standard => COPY_BREAKPOINT_STANDARD,
            Self::Wide => COPY_BREAKPOINT_WIDE,
            Self::UltraWide => COPY_BREAKPOINT_ULTRAWIDE,
        }
    }

    #[must_use]
    pub const fn spacing_px(self) -> f32 {
        match self {
            Self::Compact => 4.0,
            Self::Standard => 6.0,
            Self::Wide => 8.0,
            Self::UltraWide => 10.0,
        }
    }

    #[must_use]
    pub const fn outer_padding_px(self) -> f32 {
        match self {
            Self::Compact => 4.0,
            Self::Standard => 6.0,
            Self::Wide => 8.0,
            Self::UltraWide => 10.0,
        }
    }

    #[must_use]
    pub const fn top_bar_height_px(self) -> f32 {
        match self {
            Self::Compact => 36.0,
            Self::Standard => 40.0,
            Self::Wide => 42.0,
            Self::UltraWide => 44.0,
        }
    }

    #[must_use]
    pub const fn drawer_header_height_px(self) -> f32 {
        match self {
            Self::Compact => 32.0,
            Self::Standard => 34.0,
            Self::Wide => 36.0,
            Self::UltraWide => 38.0,
        }
    }

    #[must_use]
    pub const fn status_bar_height_px(self) -> f32 {
        match self {
            Self::Compact => 28.0,
            Self::Standard => 28.0,
            Self::Wide => 30.0,
            Self::UltraWide => 32.0,
        }
    }

    #[must_use]
    pub const fn font_size_px(self) -> f32 {
        match self {
            Self::Compact => 12.0,
            Self::Standard => 12.5,
            Self::Wide => 13.0,
            Self::UltraWide => 13.5,
        }
    }

    #[must_use]
    pub const fn min_hit_target_px(self) -> f32 {
        match self {
            Self::Compact => MIN_SAFE_HIT_TARGET_PX,
            Self::Standard => 26.0,
            Self::Wide => 28.0,
            Self::UltraWide => 30.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DpiViewportProfile {
    pub logical_width_px: f32,
    pub logical_height_px: f32,
    pub physical_width_px: f32,
    pub physical_height_px: f32,
    pub scale_factor: f32,
    pub scale_preset: DpiScalePreset,
    pub effective_density_width_px: f32,
    pub effective_density_height_px: f32,
    pub breakpoint: DensityBreakpoint,
}

impl DpiViewportProfile {
    #[must_use]
    pub fn from_logical(logical_width_px: f32, logical_height_px: f32, scale_factor: f32) -> Self {
        let scale = sanitize_scale(scale_factor);
        let w = sanitize_dimension(logical_width_px, 1280.0);
        let h = sanitize_dimension(logical_height_px, 800.0);
        let physical_w = (w * scale).round();
        let physical_h = (h * scale).round();
        let pressure = density_pressure(scale);
        let effective_w = w / pressure;
        let effective_h = h / pressure;
        let breakpoint = classify_breakpoint(effective_w, effective_h);
        Self {
            logical_width_px: w,
            logical_height_px: h,
            physical_width_px: physical_w,
            physical_height_px: physical_h,
            scale_factor: scale,
            scale_preset: DpiScalePreset::from_factor(scale),
            effective_density_width_px: effective_w,
            effective_density_height_px: effective_h,
            breakpoint,
        }
    }

    #[must_use]
    pub fn from_physical(
        physical_width_px: f32,
        physical_height_px: f32,
        scale_factor: f32,
    ) -> Self {
        let scale = sanitize_scale(scale_factor);
        let pw = sanitize_dimension(physical_width_px, 1280.0);
        let ph = sanitize_dimension(physical_height_px, 800.0);
        let logical_w = (pw / scale).max(640.0);
        let logical_h = (ph / scale).max(480.0);
        Self::from_logical(logical_w, logical_h, scale)
    }

    #[must_use]
    pub fn from_presets(viewport: ViewportPreset, scale: DpiScalePreset) -> Self {
        let (w, h) = viewport.dimensions_px();
        Self::from_logical(w, h, scale.factor())
    }

    #[must_use]
    pub fn standard_matrix() -> Vec<(ViewportPreset, DpiScalePreset, Self)> {
        let mut matrix = Vec::with_capacity(ViewportPreset::ALL.len() * DpiScalePreset::ALL.len());
        for viewport in ViewportPreset::ALL {
            for scale in DpiScalePreset::ALL {
                matrix.push((viewport, scale, Self::from_presets(viewport, scale)));
            }
        }
        matrix
    }

    #[must_use]
    pub const fn is_compact(self) -> bool {
        matches!(self.breakpoint, DensityBreakpoint::Compact)
    }

    #[must_use]
    pub fn is_narrow_exclusive(self) -> bool {
        self.logical_width_px <= 1080.0 || self.effective_density_width_px <= 960.0
    }

    #[must_use]
    pub const fn is_high_dpi(self) -> bool {
        self.scale_preset.is_high_dpi()
    }

    #[must_use]
    pub fn snap(self, logical_px: f32) -> f32 {
        pixel_snap(logical_px, self.scale_factor)
    }

    #[must_use]
    pub fn snap_rect(self, rect: Rect) -> Rect {
        snap_rect(rect, self.scale_factor)
    }

    #[must_use]
    pub fn snap_rect_inside(self, rect: Rect, bounds: Rect) -> Rect {
        snap_rect_inside(rect, bounds, self.scale_factor)
    }
}

impl Default for DpiViewportProfile {
    fn default() -> Self {
        Self::from_presets(ViewportPreset::Laptop1280x800, DpiScalePreset::Scale100)
    }
}

#[must_use]
pub fn sanitize_scale(scale_factor: f32) -> f32 {
    if scale_factor.is_finite() && scale_factor > 0.0 {
        scale_factor.clamp(1.0, 2.0)
    } else {
        1.0
    }
}

fn sanitize_dimension(value: f32, fallback: f32) -> f32 {
    if value.is_finite() && value >= 640.0 {
        value
    } else if value.is_finite() && value > 0.0 {
        value.max(640.0)
    } else {
        fallback
    }
}

fn density_pressure(scale_factor: f32) -> f32 {
    1.0 + (scale_factor - 1.0) * 0.5
}

fn classify_breakpoint(effective_w: f32, effective_h: f32) -> DensityBreakpoint {
    if effective_w <= 1120.0 || effective_h <= 740.0 {
        DensityBreakpoint::Compact
    } else if effective_w <= 1680.0 {
        DensityBreakpoint::Standard
    } else if effective_w <= 2400.0 {
        DensityBreakpoint::Wide
    } else {
        DensityBreakpoint::UltraWide
    }
}

#[must_use]
pub fn pixel_snap(logical_px: f32, scale_factor: f32) -> f32 {
    let scale = sanitize_scale(scale_factor);
    if !logical_px.is_finite() {
        return 0.0;
    }
    (logical_px * scale).round() / scale
}

#[must_use]
pub fn pixel_snap_floor(logical_px: f32, scale_factor: f32) -> f32 {
    let scale = sanitize_scale(scale_factor);
    if !logical_px.is_finite() {
        return 0.0;
    }
    (logical_px * scale).floor() / scale
}

#[must_use]
pub fn pixel_snap_ceil(logical_px: f32, scale_factor: f32) -> f32 {
    let scale = sanitize_scale(scale_factor);
    if !logical_px.is_finite() {
        return 0.0;
    }
    (logical_px * scale).ceil() / scale
}

#[must_use]
pub fn snap_rect(rect: Rect, scale_factor: f32) -> Rect {
    let x0 = pixel_snap(rect.origin.x, scale_factor);
    let y0 = pixel_snap(rect.origin.y, scale_factor);
    let x1 = pixel_snap(rect.origin.x + rect.size.x.max(0.0), scale_factor);
    let y1 = pixel_snap(rect.origin.y + rect.size.y.max(0.0), scale_factor);
    Rect::new(x0, y0, (x1 - x0).max(0.0), (y1 - y0).max(0.0))
}

#[must_use]
pub fn snap_rect_inside(rect: Rect, bounds: Rect, scale_factor: f32) -> Rect {
    let min_x = pixel_snap_ceil(bounds.origin.x, scale_factor);
    let min_y = pixel_snap_ceil(bounds.origin.y, scale_factor);
    let max_x = pixel_snap_floor(bounds.origin.x + bounds.size.x.max(0.0), scale_factor);
    let max_y = pixel_snap_floor(bounds.origin.y + bounds.size.y.max(0.0), scale_factor);
    let x0 = pixel_snap(rect.origin.x, scale_factor).clamp(min_x, max_x.max(min_x));
    let y0 = pixel_snap(rect.origin.y, scale_factor).clamp(min_y, max_y.max(min_y));
    let raw_x1 = pixel_snap(rect.origin.x + rect.size.x.max(0.0), scale_factor);
    let raw_y1 = pixel_snap(rect.origin.y + rect.size.y.max(0.0), scale_factor);
    let x1 = raw_x1.clamp(x0, max_x.max(x0));
    let y1 = raw_y1.clamp(y0, max_y.max(y0));
    Rect::new(x0, y0, (x1 - x0).max(0.0), (y1 - y0).max(0.0))
}
