use unbound_app::prelude::{CardDesc, Dim, RawNodeDesc};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::math::Rect;
use unbound_ui::theme::Token;

use crate::views::studio_theme::palette::{Rgba8, StudioThemePalette};
use crate::views::studio_theme::preset::StudioThemeId;

pub const GRID_BASE_UNIT_PX: f32 = 4.0;
pub const TOOLBAR_HEIGHT_PX: f32 = 28.0;
pub const CONTROL_HEIGHT_STANDARD_PX: f32 = 28.0;
pub const CONTROL_HEIGHT_COMPACT_PX: f32 = 24.0;
pub const TOP_CHROME_HEIGHT_PX: f32 = 36.0;
pub const NARROW_BREAKPOINT_COMPACT_PX: f32 = 960.0;
pub const NARROW_BREAKPOINT_STACK_PX: f32 = 720.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SpacingScale {
    Compact,
    Standard,
    Card,
    Modal,
}

impl SpacingScale {
    pub const ALL: [Self; 4] = [Self::Compact, Self::Standard, Self::Card, Self::Modal];

    pub const fn horizontal_px(self) -> f32 {
        match self {
            Self::Compact => 6.0,
            Self::Standard => 8.0,
            Self::Card => 10.0,
            Self::Modal => 12.0,
        }
    }

    pub const fn vertical_px(self) -> f32 {
        match self {
            Self::Compact => 4.0,
            Self::Standard => 6.0,
            Self::Card => 8.0,
            Self::Modal => 10.0,
        }
    }

    pub const fn gap_px(self) -> f32 {
        match self {
            Self::Compact => 4.0,
            Self::Standard => 6.0,
            Self::Card => 8.0,
            Self::Modal => 10.0,
        }
    }

    pub const fn edges(self) -> Edges {
        Edges::ltrb(
            self.horizontal_px(),
            self.vertical_px(),
            self.horizontal_px(),
            self.vertical_px(),
        )
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Compact => "紧凑间距",
            Self::Standard => "标准间距",
            Self::Card => "卡片间距",
            Self::Modal => "弹窗间距",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum RadiusScale {
    Micro,
    Control,
    Card,
    Overlay,
}

impl RadiusScale {
    pub const ALL: [Self; 4] = [Self::Micro, Self::Control, Self::Card, Self::Overlay];

    pub const fn px(self) -> f32 {
        match self {
            Self::Micro => 2.0,
            Self::Control => 4.0,
            Self::Card => 6.0,
            Self::Overlay => 8.0,
        }
    }

    pub const fn radii(self) -> [f32; 4] {
        let r = self.px();
        [r, r, r, r]
    }

    pub fn is_integer_px(self) -> bool {
        (self.px().fract()).abs() < f32::EPSILON
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Micro => "微圆角",
            Self::Control => "控件圆角",
            Self::Card => "卡片圆角",
            Self::Overlay => "浮层圆角",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SurfaceElevation {
    L0Sunken,
    L1Base,
    L2Raised,
    L3Overlay,
}

impl SurfaceElevation {
    pub const ALL: [Self; 4] = [
        Self::L0Sunken,
        Self::L1Base,
        Self::L2Raised,
        Self::L3Overlay,
    ];

    pub const fn level(self) -> u8 {
        match self {
            Self::L0Sunken => 0,
            Self::L1Base => 1,
            Self::L2Raised => 2,
            Self::L3Overlay => 3,
        }
    }

    pub const fn fill_token(self) -> Token {
        match self {
            Self::L0Sunken => Token::SURFACE_SUNKEN,
            Self::L1Base => Token::SURFACE,
            Self::L2Raised | Self::L3Overlay => Token::SURFACE_RAISED,
        }
    }

    pub const fn border_token(self) -> Token {
        match self {
            Self::L0Sunken | Self::L1Base | Self::L2Raised => Token::CARD_BORDER,
            Self::L3Overlay => Token::CARD_BORDER_HOVER,
        }
    }

    pub const fn default_radius(self) -> RadiusScale {
        match self {
            Self::L0Sunken | Self::L1Base => RadiusScale::Control,
            Self::L2Raised => RadiusScale::Card,
            Self::L3Overlay => RadiusScale::Overlay,
        }
    }

    pub const fn default_spacing(self) -> SpacingScale {
        match self {
            Self::L0Sunken => SpacingScale::Compact,
            Self::L1Base => SpacingScale::Standard,
            Self::L2Raised => SpacingScale::Card,
            Self::L3Overlay => SpacingScale::Modal,
        }
    }

    pub const fn card_elevation_tier(self) -> u8 {
        match self {
            Self::L0Sunken | Self::L1Base => 0,
            Self::L2Raised => 1,
            Self::L3Overlay => 2,
        }
    }

    pub const fn resolve_surface_rgba(self, palette: &StudioThemePalette) -> Rgba8 {
        match self {
            Self::L0Sunken => palette.surface.sunken,
            Self::L1Base => palette.surface.base,
            Self::L2Raised => palette.surface.raised,
            Self::L3Overlay => palette.surface.overlay,
        }
    }

    pub const fn resolve_border_rgba(self, palette: &StudioThemePalette) -> Rgba8 {
        match self {
            Self::L0Sunken | Self::L1Base | Self::L2Raised => palette.border.subtle,
            Self::L3Overlay => palette.border.strong,
        }
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::L0Sunken => "凹陷画布层",
            Self::L1Base => "基础底板层",
            Self::L2Raised => "抬升卡片层",
            Self::L3Overlay => "悬浮浮层",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ElevationCard {
    pub elevation: SurfaceElevation,
    pub spacing: SpacingScale,
    pub radius: RadiusScale,
    pub width: Dim,
    pub height: Dim,
    pub flex_grow: f32,
    pub border_width_px: f32,
    pub theme_override: Option<StudioThemeId>,
    pub direction_row: bool,
}

impl ElevationCard {
    pub const fn new(elevation: SurfaceElevation) -> Self {
        Self {
            elevation,
            spacing: elevation.default_spacing(),
            radius: elevation.default_radius(),
            width: Dim::AUTO,
            height: Dim::AUTO,
            flex_grow: 0.0,
            border_width_px: 1.0,
            theme_override: None,
            direction_row: false,
        }
    }

    pub const fn sunken() -> Self {
        Self::new(SurfaceElevation::L0Sunken)
    }

    pub const fn base() -> Self {
        Self::new(SurfaceElevation::L1Base)
    }

    pub const fn raised() -> Self {
        Self::new(SurfaceElevation::L2Raised)
    }

    pub const fn overlay() -> Self {
        Self::new(SurfaceElevation::L3Overlay)
    }

    pub const fn with_spacing(mut self, spacing: SpacingScale) -> Self {
        self.spacing = spacing;
        self
    }

    pub const fn with_radius(mut self, radius: RadiusScale) -> Self {
        self.radius = radius;
        self
    }

    pub const fn with_width(mut self, width: Dim) -> Self {
        self.width = width;
        self
    }

    pub const fn with_height(mut self, height: Dim) -> Self {
        self.height = height;
        self
    }

    pub const fn with_flex_grow(mut self, flex_grow: f32) -> Self {
        self.flex_grow = flex_grow;
        self
    }

    pub const fn with_border_width(mut self, border_width_px: f32) -> Self {
        self.border_width_px = border_width_px;
        self
    }

    pub const fn with_theme(mut self, theme_id: StudioThemeId) -> Self {
        self.theme_override = Some(theme_id);
        self
    }

    pub const fn row(mut self) -> Self {
        self.direction_row = true;
        self
    }

    pub const fn column(mut self) -> Self {
        self.direction_row = false;
        self
    }

    pub fn to_raw_node_desc(&self) -> RawNodeDesc {
        let mut node = RawNodeDesc::container();
        node = if self.direction_row {
            node.row()
        } else {
            node.column()
        };
        node = node
            .width(self.width)
            .height(self.height)
            .padding(self.spacing.edges())
            .gap(self.spacing.gap_px())
            .radius(self.radius.px());

        if self.flex_grow > 0.0 {
            node = node.flex_grow(self.flex_grow);
        }

        if let Some(theme_id) = self.theme_override {
            let palette = StudioThemePalette::for_theme(theme_id);
            let fill = self.elevation.resolve_surface_rgba(&palette);
            let border = self.elevation.resolve_border_rgba(&palette);
            node = node
                .fill_rgba(fill.to_rgba_array())
                .border_rgba(border.to_rgba_array(), self.border_width_px.max(0.0));
        } else {
            node = node.fill(self.elevation.fill_token().raw()).border(
                self.elevation.border_token().raw(),
                self.border_width_px.max(0.0),
            );
        }

        node
    }

    pub fn to_card_desc(&self) -> CardDesc {
        let mut desc = CardDesc::new(Rect::ZERO).elevated(self.elevation.card_elevation_tier());
        desc.radius = self.radius.px();
        desc
    }

    pub fn build<F>(&self, key: u64, view: &mut ViewBuilder<'_>, children: F)
    where
        F: FnOnce(&mut ViewBuilder<'_>),
    {
        view.container(key, self.to_raw_node_desc(), children);
    }
}
