use unbound_ui::theme::Token;
use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::preset::StudioThemeId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RgbaColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl RgbaColor {
    pub const fn from_rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    pub const fn from_rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub const fn to_array(self) -> [u8; 4] {
        [self.r, self.g, self.b, self.a]
    }

    pub const fn to_draw2d(self) -> Draw2dColor {
        Draw2dColor::Rgba([self.r, self.g, self.b, self.a])
    }

    pub fn to_hex_string(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StudioSurfaceTier {
    pub base: RgbaColor,
    pub sunken: RgbaColor,
    pub raised: RgbaColor,
    pub overlay: RgbaColor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StudioTextPalette {
    pub primary: RgbaColor,
    pub secondary: RgbaColor,
    pub disabled: RgbaColor,
    pub on_accent: RgbaColor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StudioBorderPalette {
    pub subtle: RgbaColor,
    pub strong: RgbaColor,
    pub focus_ring: RgbaColor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StudioTimelinePalette {
    pub grid_bar: RgbaColor,
    pub grid_beat: RgbaColor,
    pub playhead: RgbaColor,
    pub loop_bar: RgbaColor,
    pub selection_fill: RgbaColor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StudioWaveformPalette {
    pub fill: RgbaColor,
    pub envelope: RgbaColor,
    pub rms_fill: RgbaColor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StudioLcdPalette {
    pub panel_bg: RgbaColor,
    pub panel_border: RgbaColor,
    pub readout_primary: RgbaColor,
    pub readout_secondary: RgbaColor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StudioMeterPalette {
    pub led_green: RgbaColor,
    pub led_amber: RgbaColor,
    pub led_red: RgbaColor,
    pub peak_hold: RgbaColor,
    pub clip_indicator: RgbaColor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StudioStatusPalette {
    pub success: RgbaColor,
    pub warning: RgbaColor,
    pub error: RgbaColor,
    pub collab_diff: RgbaColor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StudioThemePalette {
    pub surface: StudioSurfaceTier,
    pub text: StudioTextPalette,
    pub border: StudioBorderPalette,
    pub accent_primary: RgbaColor,
    pub accent_secondary: RgbaColor,
    pub timeline: StudioTimelinePalette,
    pub track_categories: [RgbaColor; 8],
    pub waveform: StudioWaveformPalette,
    pub lcd: StudioLcdPalette,
    pub meter: StudioMeterPalette,
    pub status: StudioStatusPalette,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TokenMappingEntry {
    pub semantic_slot: &'static str,
    pub framework_token: Token,
}

pub const STUDIO_TOKEN_MAPPING_TABLE: &[TokenMappingEntry] = &[
    TokenMappingEntry {
        semantic_slot: "surface.base",
        framework_token: Token::SURFACE,
    },
    TokenMappingEntry {
        semantic_slot: "surface.sunken",
        framework_token: Token::SURFACE_SUNKEN,
    },
    TokenMappingEntry {
        semantic_slot: "surface.raised",
        framework_token: Token::SURFACE_RAISED,
    },
    TokenMappingEntry {
        semantic_slot: "surface.overlay",
        framework_token: Token::OVERLAY_BG,
    },
    TokenMappingEntry {
        semantic_slot: "text.primary",
        framework_token: Token::TEXT_PRIMARY,
    },
    TokenMappingEntry {
        semantic_slot: "text.secondary",
        framework_token: Token::TEXT_SECONDARY,
    },
    TokenMappingEntry {
        semantic_slot: "text.disabled",
        framework_token: Token::TEXT_DISABLED,
    },
    TokenMappingEntry {
        semantic_slot: "text.on_accent",
        framework_token: Token::ON_PRIMARY,
    },
    TokenMappingEntry {
        semantic_slot: "border.subtle",
        framework_token: Token::OUTLINE,
    },
    TokenMappingEntry {
        semantic_slot: "border.strong",
        framework_token: Token::OUTLINE_STRONG,
    },
    TokenMappingEntry {
        semantic_slot: "border.focus_ring",
        framework_token: Token::FOCUS_RING,
    },
    TokenMappingEntry {
        semantic_slot: "accent.primary",
        framework_token: Token::PRIMARY,
    },
    TokenMappingEntry {
        semantic_slot: "accent.secondary",
        framework_token: Token::ACCENT,
    },
    TokenMappingEntry {
        semantic_slot: "timeline.grid_bar",
        framework_token: Token::GRID,
    },
    TokenMappingEntry {
        semantic_slot: "timeline.selection_fill",
        framework_token: Token::SELECTION,
    },
    TokenMappingEntry {
        semantic_slot: "lcd.panel_bg",
        framework_token: Token::HUD_BG,
    },
    TokenMappingEntry {
        semantic_slot: "lcd.readout_primary",
        framework_token: Token::HUD_TEXT,
    },
    TokenMappingEntry {
        semantic_slot: "status.success",
        framework_token: Token::SUCCESS,
    },
    TokenMappingEntry {
        semantic_slot: "status.warning",
        framework_token: Token::WARNING,
    },
    TokenMappingEntry {
        semantic_slot: "status.error",
        framework_token: Token::ERROR,
    },
    TokenMappingEntry {
        semantic_slot: "status.collab_diff",
        framework_token: Token::INFO,
    },
    TokenMappingEntry {
        semantic_slot: "track.category_0",
        framework_token: Token::DAG_LANE_0,
    },
    TokenMappingEntry {
        semantic_slot: "track.category_1",
        framework_token: Token::DAG_LANE_1,
    },
    TokenMappingEntry {
        semantic_slot: "track.category_2",
        framework_token: Token::DAG_LANE_2,
    },
    TokenMappingEntry {
        semantic_slot: "track.category_3",
        framework_token: Token::DAG_LANE_3,
    },
    TokenMappingEntry {
        semantic_slot: "track.category_4",
        framework_token: Token::DAG_LANE_4,
    },
    TokenMappingEntry {
        semantic_slot: "track.category_5",
        framework_token: Token::DAG_LANE_5,
    },
    TokenMappingEntry {
        semantic_slot: "track.category_6",
        framework_token: Token::DAG_LANE_6,
    },
    TokenMappingEntry {
        semantic_slot: "track.category_7",
        framework_token: Token::DAG_LANE_7,
    },
];

pub const MIDNIGHT_STUDIO_PALETTE: StudioThemePalette = StudioThemePalette {
    surface: StudioSurfaceTier {
        base: RgbaColor::from_rgb(18, 20, 26),
        sunken: RgbaColor::from_rgb(12, 14, 19),
        raised: RgbaColor::from_rgb(26, 29, 38),
        overlay: RgbaColor::from_rgb(34, 38, 50),
    },
    text: StudioTextPalette {
        primary: RgbaColor::from_rgb(238, 242, 248),
        secondary: RgbaColor::from_rgb(176, 186, 204),
        disabled: RgbaColor::from_rgb(122, 132, 150),
        on_accent: RgbaColor::from_rgb(10, 14, 22),
    },
    border: StudioBorderPalette {
        subtle: RgbaColor::from_rgb(92, 102, 122),
        strong: RgbaColor::from_rgb(130, 142, 166),
        focus_ring: RgbaColor::from_rgb(110, 198, 255),
    },
    accent_primary: RgbaColor::from_rgb(88, 174, 255),
    accent_secondary: RgbaColor::from_rgb(120, 214, 198),
    timeline: StudioTimelinePalette {
        grid_bar: RgbaColor::from_rgb(114, 126, 148),
        grid_beat: RgbaColor::from_rgb(76, 86, 104),
        playhead: RgbaColor::from_rgb(255, 196, 68),
        loop_bar: RgbaColor::from_rgb(88, 174, 255),
        selection_fill: RgbaColor::from_rgba(88, 174, 255, 72),
    },
    track_categories: [
        RgbaColor::from_rgb(86, 178, 255),
        RgbaColor::from_rgb(92, 212, 154),
        RgbaColor::from_rgb(246, 176, 72),
        RgbaColor::from_rgb(240, 114, 152),
        RgbaColor::from_rgb(172, 138, 255),
        RgbaColor::from_rgb(84, 216, 224),
        RgbaColor::from_rgb(228, 204, 88),
        RgbaColor::from_rgb(255, 132, 98),
    ],
    waveform: StudioWaveformPalette {
        fill: RgbaColor::from_rgb(96, 186, 255),
        envelope: RgbaColor::from_rgb(198, 232, 255),
        rms_fill: RgbaColor::from_rgb(142, 212, 255),
    },
    lcd: StudioLcdPalette {
        panel_bg: RgbaColor::from_rgb(10, 14, 20),
        panel_border: RgbaColor::from_rgb(92, 112, 138),
        readout_primary: RgbaColor::from_rgb(126, 232, 255),
        readout_secondary: RgbaColor::from_rgb(166, 200, 220),
    },
    meter: StudioMeterPalette {
        led_green: RgbaColor::from_rgb(56, 214, 126),
        led_amber: RgbaColor::from_rgb(246, 184, 52),
        led_red: RgbaColor::from_rgb(255, 92, 92),
        peak_hold: RgbaColor::from_rgb(242, 248, 255),
        clip_indicator: RgbaColor::from_rgb(255, 108, 108),
    },
    status: StudioStatusPalette {
        success: RgbaColor::from_rgb(72, 218, 138),
        warning: RgbaColor::from_rgb(248, 190, 64),
        error: RgbaColor::from_rgb(255, 104, 104),
        collab_diff: RgbaColor::from_rgb(178, 138, 255),
    },
};

pub const WARM_ANALOG_PALETTE: StudioThemePalette = StudioThemePalette {
    surface: StudioSurfaceTier {
        base: RgbaColor::from_rgb(28, 22, 19),
        sunken: RgbaColor::from_rgb(20, 15, 13),
        raised: RgbaColor::from_rgb(40, 32, 27),
        overlay: RgbaColor::from_rgb(52, 41, 34),
    },
    text: StudioTextPalette {
        primary: RgbaColor::from_rgb(246, 236, 220),
        secondary: RgbaColor::from_rgb(204, 186, 162),
        disabled: RgbaColor::from_rgb(150, 134, 116),
        on_accent: RgbaColor::from_rgb(24, 16, 10),
    },
    border: StudioBorderPalette {
        subtle: RgbaColor::from_rgb(120, 100, 84),
        strong: RgbaColor::from_rgb(158, 136, 114),
        focus_ring: RgbaColor::from_rgb(250, 192, 92),
    },
    accent_primary: RgbaColor::from_rgb(238, 162, 68),
    accent_secondary: RgbaColor::from_rgb(138, 206, 152),
    timeline: StudioTimelinePalette {
        grid_bar: RgbaColor::from_rgb(136, 114, 96),
        grid_beat: RgbaColor::from_rgb(92, 76, 64),
        playhead: RgbaColor::from_rgb(255, 214, 102),
        loop_bar: RgbaColor::from_rgb(238, 162, 68),
        selection_fill: RgbaColor::from_rgba(238, 162, 68, 76),
    },
    track_categories: [
        RgbaColor::from_rgb(240, 166, 76),
        RgbaColor::from_rgb(124, 206, 138),
        RgbaColor::from_rgb(238, 126, 98),
        RgbaColor::from_rgb(132, 188, 238),
        RgbaColor::from_rgb(212, 148, 228),
        RgbaColor::from_rgb(112, 208, 196),
        RgbaColor::from_rgb(242, 206, 96),
        RgbaColor::from_rgb(244, 136, 166),
    ],
    waveform: StudioWaveformPalette {
        fill: RgbaColor::from_rgb(242, 174, 86),
        envelope: RgbaColor::from_rgb(255, 228, 174),
        rms_fill: RgbaColor::from_rgb(250, 200, 122),
    },
    lcd: StudioLcdPalette {
        panel_bg: RgbaColor::from_rgb(18, 14, 11),
        panel_border: RgbaColor::from_rgb(134, 110, 86),
        readout_primary: RgbaColor::from_rgb(255, 206, 104),
        readout_secondary: RgbaColor::from_rgb(220, 188, 136),
    },
    meter: StudioMeterPalette {
        led_green: RgbaColor::from_rgb(98, 212, 112),
        led_amber: RgbaColor::from_rgb(246, 182, 58),
        led_red: RgbaColor::from_rgb(252, 98, 86),
        peak_hold: RgbaColor::from_rgb(255, 240, 214),
        clip_indicator: RgbaColor::from_rgb(255, 112, 100),
    },
    status: StudioStatusPalette {
        success: RgbaColor::from_rgb(106, 218, 122),
        warning: RgbaColor::from_rgb(248, 190, 68),
        error: RgbaColor::from_rgb(255, 112, 100),
        collab_diff: RgbaColor::from_rgb(224, 152, 246),
    },
};

pub const DAYLIGHT_HIGH_CONTRAST_PALETTE: StudioThemePalette = StudioThemePalette {
    surface: StudioSurfaceTier {
        base: RgbaColor::from_rgb(248, 249, 251),
        sunken: RgbaColor::from_rgb(236, 239, 244),
        raised: RgbaColor::from_rgb(255, 255, 255),
        overlay: RgbaColor::from_rgb(242, 244, 248),
    },
    text: StudioTextPalette {
        primary: RgbaColor::from_rgb(12, 16, 24),
        secondary: RgbaColor::from_rgb(42, 50, 64),
        disabled: RgbaColor::from_rgb(76, 84, 98),
        on_accent: RgbaColor::from_rgb(255, 255, 255),
    },
    border: StudioBorderPalette {
        subtle: RgbaColor::from_rgb(100, 108, 122),
        strong: RgbaColor::from_rgb(48, 56, 70),
        focus_ring: RgbaColor::from_rgb(0, 68, 180),
    },
    accent_primary: RgbaColor::from_rgb(0, 74, 173),
    accent_secondary: RgbaColor::from_rgb(12, 108, 96),
    timeline: StudioTimelinePalette {
        grid_bar: RgbaColor::from_rgb(84, 94, 110),
        grid_beat: RgbaColor::from_rgb(124, 134, 148),
        playhead: RgbaColor::from_rgb(180, 32, 24),
        loop_bar: RgbaColor::from_rgb(0, 74, 173),
        selection_fill: RgbaColor::from_rgba(0, 74, 173, 56),
    },
    track_categories: [
        RgbaColor::from_rgb(0, 82, 180),
        RgbaColor::from_rgb(14, 118, 62),
        RgbaColor::from_rgb(154, 78, 0),
        RgbaColor::from_rgb(172, 24, 76),
        RgbaColor::from_rgb(96, 40, 176),
        RgbaColor::from_rgb(0, 110, 130),
        RgbaColor::from_rgb(126, 98, 0),
        RgbaColor::from_rgb(168, 46, 20),
    ],
    waveform: StudioWaveformPalette {
        fill: RgbaColor::from_rgb(0, 86, 184),
        envelope: RgbaColor::from_rgb(10, 34, 76),
        rms_fill: RgbaColor::from_rgb(16, 112, 196),
    },
    lcd: StudioLcdPalette {
        panel_bg: RgbaColor::from_rgb(16, 22, 32),
        panel_border: RgbaColor::from_rgb(48, 58, 76),
        readout_primary: RgbaColor::from_rgb(236, 252, 255),
        readout_secondary: RgbaColor::from_rgb(176, 226, 242),
    },
    meter: StudioMeterPalette {
        led_green: RgbaColor::from_rgb(12, 122, 58),
        led_amber: RgbaColor::from_rgb(146, 86, 0),
        led_red: RgbaColor::from_rgb(186, 24, 24),
        peak_hold: RgbaColor::from_rgb(12, 16, 24),
        clip_indicator: RgbaColor::from_rgb(178, 18, 18),
    },
    status: StudioStatusPalette {
        success: RgbaColor::from_rgb(10, 114, 54),
        warning: RgbaColor::from_rgb(138, 78, 0),
        error: RgbaColor::from_rgb(178, 18, 18),
        collab_diff: RgbaColor::from_rgb(102, 34, 178),
    },
};

pub const fn palette_for_theme(theme_id: StudioThemeId) -> &'static StudioThemePalette {
    match theme_id {
        StudioThemeId::MidnightStudio => &MIDNIGHT_STUDIO_PALETTE,
        StudioThemeId::WarmAnalog => &WARM_ANALOG_PALETTE,
        StudioThemeId::DaylightHighContrast => &DAYLIGHT_HIGH_CONTRAST_PALETTE,
    }
}

pub const fn token_mapping_table() -> &'static [TokenMappingEntry] {
    STUDIO_TOKEN_MAPPING_TABLE
}
