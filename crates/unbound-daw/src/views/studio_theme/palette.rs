use unbound_ui::theme::{ThemeKind, Token};
use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::copy::{
    COPY_TRACK_COLOR_BASS, COPY_TRACK_COLOR_DRUMS, COPY_TRACK_COLOR_FX, COPY_TRACK_COLOR_GUITAR,
    COPY_TRACK_COLOR_KEYS, COPY_TRACK_COLOR_STRINGS, COPY_TRACK_COLOR_SYNTH,
    COPY_TRACK_COLOR_VOCAL,
};
use crate::views::studio_theme::preset::StudioThemeId;

pub const TRACK_PALETTE_LEN: usize = 8;
pub const TOKEN_MAPPING_COUNT: usize = 24;
pub const TRANSPARENT: Draw2dColor = Draw2dColor::Rgba([0, 0, 0, 0]);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rgba8 {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba8 {
    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    pub const fn with_alpha(self, a: u8) -> Self {
        Self { a, ..self }
    }

    pub const fn to_draw2d(self) -> Draw2dColor {
        Draw2dColor::Rgba([self.r, self.g, self.b, self.a])
    }

    pub const fn to_rgba_array(self) -> [u8; 4] {
        [self.r, self.g, self.b, self.a]
    }

    pub fn hex_rgb(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SurfaceScale {
    pub base: Rgba8,
    pub sunken: Rgba8,
    pub raised: Rgba8,
    pub overlay: Rgba8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextPalette {
    pub primary: Rgba8,
    pub secondary: Rgba8,
    pub disabled: Rgba8,
    pub on_accent: Rgba8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BorderAndFocusPalette {
    pub subtle: Rgba8,
    pub strong: Rgba8,
    pub divider: Rgba8,
    pub focus_ring: Rgba8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AccentPalette {
    pub primary: Rgba8,
    pub hover: Rgba8,
    pub soft: Rgba8,
    pub selection_fill: Rgba8,
    pub selection_border: Rgba8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimelinePalette {
    pub grid_bar: Rgba8,
    pub grid_beat: Rgba8,
    pub grid_subdivision: Rgba8,
    pub playhead: Rgba8,
    pub loop_region_fill: Rgba8,
    pub ruler_bg: Rgba8,
    pub ruler_text: Rgba8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrackSwatch {
    pub name: &'static str,
    pub fill: Rgba8,
    pub border: Rgba8,
    pub label_on_fill: Rgba8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WaveformPalette {
    pub fill: Rgba8,
    pub peak_stroke: Rgba8,
    pub rms_fill: Rgba8,
    pub envelope_line: Rgba8,
    pub envelope_node: Rgba8,
    pub midi_note_fill: Rgba8,
    pub midi_note_selected: Rgba8,
    pub midi_note_border: Rgba8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LcdReadoutPalette {
    pub background: Rgba8,
    pub border: Rgba8,
    pub primary_digits: Rgba8,
    pub secondary_label: Rgba8,
    pub active_glow: Rgba8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MeterLedPalette {
    pub track_bg: Rgba8,
    pub segment_off: Rgba8,
    pub green: Rgba8,
    pub amber: Rgba8,
    pub red: Rgba8,
    pub peak_hold: Rgba8,
    pub scale_text: Rgba8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SemanticStatusPalette {
    pub success: Rgba8,
    pub success_soft: Rgba8,
    pub warning: Rgba8,
    pub warning_soft: Rgba8,
    pub error: Rgba8,
    pub error_soft: Rgba8,
    pub collab_diff: Rgba8,
    pub collab_diff_soft: Rgba8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TokenMappingEntry {
    pub token: Token,
    pub resolved: Rgba8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StudioThemePalette {
    pub id: StudioThemeId,
    pub theme_kind: ThemeKind,
    pub surface: SurfaceScale,
    pub text: TextPalette,
    pub border: BorderAndFocusPalette,
    pub accent: AccentPalette,
    pub timeline: TimelinePalette,
    pub tracks: [TrackSwatch; TRACK_PALETTE_LEN],
    pub waveform: WaveformPalette,
    pub lcd: LcdReadoutPalette,
    pub meter: MeterLedPalette,
    pub status: SemanticStatusPalette,
}

impl StudioThemePalette {
    pub const fn for_theme(id: StudioThemeId) -> Self {
        match id {
            StudioThemeId::MidnightStudio => MIDNIGHT_STUDIO_PALETTE,
            StudioThemeId::WarmAnalog => WARM_ANALOG_PALETTE,
            StudioThemeId::DaylightHighContrast => DAYLIGHT_HIGH_CONTRAST_PALETTE,
        }
    }

    pub const fn track_swatch(&self, index: usize) -> TrackSwatch {
        self.tracks[index % TRACK_PALETTE_LEN]
    }

    pub const fn token_mapping_table(&self) -> [TokenMappingEntry; TOKEN_MAPPING_COUNT] {
        [
            TokenMappingEntry {
                token: Token::SURFACE,
                resolved: self.surface.base,
            },
            TokenMappingEntry {
                token: Token::SURFACE_SUNKEN,
                resolved: self.surface.sunken,
            },
            TokenMappingEntry {
                token: Token::SURFACE_RAISED,
                resolved: self.surface.raised,
            },
            TokenMappingEntry {
                token: Token::HEADER_BG,
                resolved: self.timeline.ruler_bg,
            },
            TokenMappingEntry {
                token: Token::ON_SURFACE,
                resolved: self.text.primary,
            },
            TokenMappingEntry {
                token: Token::SECONDARY,
                resolved: self.text.secondary,
            },
            TokenMappingEntry {
                token: Token::SECONDARY_SOFT,
                resolved: self.surface.overlay,
            },
            TokenMappingEntry {
                token: Token::DISABLED,
                resolved: self.text.disabled,
            },
            TokenMappingEntry {
                token: Token::ON_PRIMARY,
                resolved: self.text.on_accent,
            },
            TokenMappingEntry {
                token: Token::PRIMARY,
                resolved: self.accent.primary,
            },
            TokenMappingEntry {
                token: Token::PRIMARY_HOVER,
                resolved: self.accent.hover,
            },
            TokenMappingEntry {
                token: Token::PRIMARY_SOFT,
                resolved: self.accent.soft,
            },
            TokenMappingEntry {
                token: Token::ACCENT,
                resolved: self.accent.primary,
            },
            TokenMappingEntry {
                token: Token::ACCENT_SOFT,
                resolved: self.accent.soft,
            },
            TokenMappingEntry {
                token: Token::SELECTION,
                resolved: self.accent.selection_fill,
            },
            TokenMappingEntry {
                token: Token::OUTLINE,
                resolved: self.border.subtle,
            },
            TokenMappingEntry {
                token: Token::OUTLINE_STRONG,
                resolved: self.border.strong,
            },
            TokenMappingEntry {
                token: Token::DIVIDER,
                resolved: self.border.divider,
            },
            TokenMappingEntry {
                token: Token::GRID,
                resolved: self.timeline.grid_beat,
            },
            TokenMappingEntry {
                token: Token::SUCCESS,
                resolved: self.status.success,
            },
            TokenMappingEntry {
                token: Token::SUCCESS_SOFT,
                resolved: self.status.success_soft,
            },
            TokenMappingEntry {
                token: Token::WARNING,
                resolved: self.status.warning,
            },
            TokenMappingEntry {
                token: Token::WARNING_SOFT,
                resolved: self.status.warning_soft,
            },
            TokenMappingEntry {
                token: Token::ERROR,
                resolved: self.status.error,
            },
        ]
    }

    pub fn resolve_token(&self, token: Token) -> Option<Rgba8> {
        self.token_mapping_table()
            .into_iter()
            .find(|entry| entry.token == token)
            .map(|entry| entry.resolved)
    }
}

pub const MIDNIGHT_STUDIO_PALETTE: StudioThemePalette = StudioThemePalette {
    id: StudioThemeId::MidnightStudio,
    theme_kind: ThemeKind::Dark,
    surface: SurfaceScale {
        base: Rgba8::rgb(16, 19, 26),
        sunken: Rgba8::rgb(11, 13, 19),
        raised: Rgba8::rgb(24, 29, 39),
        overlay: Rgba8::rgb(32, 39, 52),
    },
    text: TextPalette {
        primary: Rgba8::rgb(238, 243, 250),
        secondary: Rgba8::rgb(164, 178, 198),
        disabled: Rgba8::rgb(118, 130, 148),
        on_accent: Rgba8::rgb(8, 15, 24),
    },
    border: BorderAndFocusPalette {
        subtle: Rgba8::rgb(52, 62, 80),
        strong: Rgba8::rgb(108, 126, 152),
        divider: Rgba8::rgb(42, 50, 66),
        focus_ring: Rgba8::rgb(103, 232, 249),
    },
    accent: AccentPalette {
        primary: Rgba8::rgb(56, 189, 248),
        hover: Rgba8::rgb(103, 212, 255),
        soft: Rgba8::rgb(22, 52, 74),
        selection_fill: Rgba8::rgb(28, 72, 102),
        selection_border: Rgba8::rgb(96, 206, 252),
    },
    timeline: TimelinePalette {
        grid_bar: Rgba8::rgb(72, 86, 108),
        grid_beat: Rgba8::rgb(44, 53, 70),
        grid_subdivision: Rgba8::rgb(28, 34, 46),
        playhead: Rgba8::rgb(255, 114, 118),
        loop_region_fill: Rgba8::new(56, 189, 248, 44),
        ruler_bg: Rgba8::rgb(19, 23, 32),
        ruler_text: Rgba8::rgb(176, 190, 210),
    },
    tracks: [
        TrackSwatch {
            name: COPY_TRACK_COLOR_DRUMS,
            fill: Rgba8::rgb(188, 52, 68),
            border: Rgba8::rgb(236, 98, 114),
            label_on_fill: Rgba8::rgb(255, 248, 248),
        },
        TrackSwatch {
            name: COPY_TRACK_COLOR_BASS,
            fill: Rgba8::rgb(178, 84, 24),
            border: Rgba8::rgb(232, 134, 64),
            label_on_fill: Rgba8::rgb(255, 250, 244),
        },
        TrackSwatch {
            name: COPY_TRACK_COLOR_KEYS,
            fill: Rgba8::rgb(214, 162, 40),
            border: Rgba8::rgb(246, 202, 88),
            label_on_fill: Rgba8::rgb(18, 14, 6),
        },
        TrackSwatch {
            name: COPY_TRACK_COLOR_SYNTH,
            fill: Rgba8::rgb(16, 126, 82),
            border: Rgba8::rgb(68, 204, 148),
            label_on_fill: Rgba8::rgb(246, 255, 250),
        },
        TrackSwatch {
            name: COPY_TRACK_COLOR_GUITAR,
            fill: Rgba8::rgb(16, 118, 142),
            border: Rgba8::rgb(72, 196, 222),
            label_on_fill: Rgba8::rgb(244, 252, 255),
        },
        TrackSwatch {
            name: COPY_TRACK_COLOR_VOCAL,
            fill: Rgba8::rgb(36, 108, 204),
            border: Rgba8::rgb(96, 164, 250),
            label_on_fill: Rgba8::rgb(246, 250, 255),
        },
        TrackSwatch {
            name: COPY_TRACK_COLOR_STRINGS,
            fill: Rgba8::rgb(112, 74, 198),
            border: Rgba8::rgb(164, 132, 242),
            label_on_fill: Rgba8::rgb(248, 246, 255),
        },
        TrackSwatch {
            name: COPY_TRACK_COLOR_FX,
            fill: Rgba8::rgb(176, 52, 132),
            border: Rgba8::rgb(228, 108, 184),
            label_on_fill: Rgba8::rgb(255, 246, 252),
        },
    ],
    waveform: WaveformPalette {
        fill: Rgba8::rgb(52, 168, 218),
        peak_stroke: Rgba8::rgb(138, 222, 252),
        rms_fill: Rgba8::rgb(92, 198, 242),
        envelope_line: Rgba8::rgb(250, 204, 72),
        envelope_node: Rgba8::rgb(255, 232, 138),
        midi_note_fill: Rgba8::rgb(58, 174, 224),
        midi_note_selected: Rgba8::rgb(136, 226, 255),
        midi_note_border: Rgba8::rgb(18, 48, 72),
    },
    lcd: LcdReadoutPalette {
        background: Rgba8::rgb(9, 14, 22),
        border: Rgba8::rgb(54, 76, 98),
        primary_digits: Rgba8::rgb(116, 242, 206),
        secondary_label: Rgba8::rgb(148, 206, 214),
        active_glow: Rgba8::new(82, 228, 196, 72),
    },
    meter: MeterLedPalette {
        track_bg: Rgba8::rgb(10, 13, 18),
        segment_off: Rgba8::rgb(28, 34, 45),
        green: Rgba8::rgb(46, 213, 115),
        amber: Rgba8::rgb(250, 190, 52),
        red: Rgba8::rgb(255, 92, 108),
        peak_hold: Rgba8::rgb(248, 250, 252),
        scale_text: Rgba8::rgb(164, 178, 198),
    },
    status: SemanticStatusPalette {
        success: Rgba8::rgb(54, 214, 138),
        success_soft: Rgba8::rgb(18, 56, 42),
        warning: Rgba8::rgb(250, 194, 62),
        warning_soft: Rgba8::rgb(64, 48, 18),
        error: Rgba8::rgb(255, 104, 116),
        error_soft: Rgba8::rgb(68, 24, 30),
        collab_diff: Rgba8::rgb(174, 138, 255),
        collab_diff_soft: Rgba8::rgb(46, 32, 74),
    },
};

pub const WARM_ANALOG_PALETTE: StudioThemePalette = StudioThemePalette {
    id: StudioThemeId::WarmAnalog,
    theme_kind: ThemeKind::Dark,
    surface: SurfaceScale {
        base: Rgba8::rgb(26, 21, 18),
        sunken: Rgba8::rgb(19, 15, 13),
        raised: Rgba8::rgb(37, 30, 25),
        overlay: Rgba8::rgb(48, 39, 32),
    },
    text: TextPalette {
        primary: Rgba8::rgb(246, 237, 222),
        secondary: Rgba8::rgb(198, 180, 156),
        disabled: Rgba8::rgb(142, 126, 108),
        on_accent: Rgba8::rgb(24, 14, 6),
    },
    border: BorderAndFocusPalette {
        subtle: Rgba8::rgb(74, 60, 49),
        strong: Rgba8::rgb(148, 124, 100),
        divider: Rgba8::rgb(60, 48, 39),
        focus_ring: Rgba8::rgb(245, 186, 98),
    },
    accent: AccentPalette {
        primary: Rgba8::rgb(228, 154, 72),
        hover: Rgba8::rgb(244, 178, 98),
        soft: Rgba8::rgb(70, 46, 24),
        selection_fill: Rgba8::rgb(92, 60, 30),
        selection_border: Rgba8::rgb(244, 182, 104),
    },
    timeline: TimelinePalette {
        grid_bar: Rgba8::rgb(96, 78, 63),
        grid_beat: Rgba8::rgb(64, 52, 42),
        grid_subdivision: Rgba8::rgb(42, 34, 28),
        playhead: Rgba8::rgb(246, 118, 92),
        loop_region_fill: Rgba8::new(228, 154, 72, 46),
        ruler_bg: Rgba8::rgb(31, 25, 20),
        ruler_text: Rgba8::rgb(206, 188, 162),
    },
    tracks: [
        TrackSwatch {
            name: COPY_TRACK_COLOR_DRUMS,
            fill: Rgba8::rgb(176, 56, 48),
            border: Rgba8::rgb(226, 104, 92),
            label_on_fill: Rgba8::rgb(255, 248, 242),
        },
        TrackSwatch {
            name: COPY_TRACK_COLOR_BASS,
            fill: Rgba8::rgb(172, 86, 26),
            border: Rgba8::rgb(226, 138, 68),
            label_on_fill: Rgba8::rgb(255, 250, 242),
        },
        TrackSwatch {
            name: COPY_TRACK_COLOR_KEYS,
            fill: Rgba8::rgb(212, 162, 54),
            border: Rgba8::rgb(244, 200, 96),
            label_on_fill: Rgba8::rgb(24, 16, 6),
        },
        TrackSwatch {
            name: COPY_TRACK_COLOR_SYNTH,
            fill: Rgba8::rgb(34, 116, 68),
            border: Rgba8::rgb(102, 188, 132),
            label_on_fill: Rgba8::rgb(246, 254, 246),
        },
        TrackSwatch {
            name: COPY_TRACK_COLOR_GUITAR,
            fill: Rgba8::rgb(28, 112, 118),
            border: Rgba8::rgb(96, 184, 188),
            label_on_fill: Rgba8::rgb(244, 254, 252),
        },
        TrackSwatch {
            name: COPY_TRACK_COLOR_VOCAL,
            fill: Rgba8::rgb(58, 104, 168),
            border: Rgba8::rgb(118, 162, 224),
            label_on_fill: Rgba8::rgb(246, 250, 255),
        },
        TrackSwatch {
            name: COPY_TRACK_COLOR_STRINGS,
            fill: Rgba8::rgb(122, 76, 152),
            border: Rgba8::rgb(178, 134, 208),
            label_on_fill: Rgba8::rgb(252, 246, 255),
        },
        TrackSwatch {
            name: COPY_TRACK_COLOR_FX,
            fill: Rgba8::rgb(164, 62, 108),
            border: Rgba8::rgb(218, 114, 162),
            label_on_fill: Rgba8::rgb(255, 246, 250),
        },
    ],
    waveform: WaveformPalette {
        fill: Rgba8::rgb(212, 146, 72),
        peak_stroke: Rgba8::rgb(248, 204, 132),
        rms_fill: Rgba8::rgb(232, 174, 102),
        envelope_line: Rgba8::rgb(128, 214, 154),
        envelope_node: Rgba8::rgb(184, 242, 198),
        midi_note_fill: Rgba8::rgb(206, 138, 66),
        midi_note_selected: Rgba8::rgb(248, 198, 120),
        midi_note_border: Rgba8::rgb(56, 34, 16),
    },
    lcd: LcdReadoutPalette {
        background: Rgba8::rgb(20, 14, 10),
        border: Rgba8::rgb(96, 74, 52),
        primary_digits: Rgba8::rgb(255, 206, 106),
        secondary_label: Rgba8::rgb(218, 180, 132),
        active_glow: Rgba8::new(242, 176, 76, 74),
    },
    meter: MeterLedPalette {
        track_bg: Rgba8::rgb(16, 12, 9),
        segment_off: Rgba8::rgb(42, 33, 27),
        green: Rgba8::rgb(112, 210, 122),
        amber: Rgba8::rgb(246, 184, 66),
        red: Rgba8::rgb(244, 102, 86),
        peak_hold: Rgba8::rgb(252, 240, 216),
        scale_text: Rgba8::rgb(198, 180, 156),
    },
    status: SemanticStatusPalette {
        success: Rgba8::rgb(116, 214, 132),
        success_soft: Rgba8::rgb(30, 56, 34),
        warning: Rgba8::rgb(248, 188, 72),
        warning_soft: Rgba8::rgb(68, 48, 20),
        error: Rgba8::rgb(246, 112, 98),
        error_soft: Rgba8::rgb(72, 30, 26),
        collab_diff: Rgba8::rgb(196, 154, 246),
        collab_diff_soft: Rgba8::rgb(54, 36, 72),
    },
};

pub const DAYLIGHT_HIGH_CONTRAST_PALETTE: StudioThemePalette = StudioThemePalette {
    id: StudioThemeId::DaylightHighContrast,
    theme_kind: ThemeKind::Light,
    surface: SurfaceScale {
        base: Rgba8::rgb(246, 248, 252),
        sunken: Rgba8::rgb(232, 236, 244),
        raised: Rgba8::rgb(255, 255, 255),
        overlay: Rgba8::rgb(250, 251, 254),
    },
    text: TextPalette {
        primary: Rgba8::rgb(15, 20, 30),
        secondary: Rgba8::rgb(38, 46, 60),
        disabled: Rgba8::rgb(92, 102, 118),
        on_accent: Rgba8::rgb(255, 255, 255),
    },
    border: BorderAndFocusPalette {
        subtle: Rgba8::rgb(154, 166, 186),
        strong: Rgba8::rgb(82, 94, 114),
        divider: Rgba8::rgb(184, 194, 210),
        focus_ring: Rgba8::rgb(10, 74, 166),
    },
    accent: AccentPalette {
        primary: Rgba8::rgb(12, 82, 178),
        hover: Rgba8::rgb(8, 66, 148),
        soft: Rgba8::rgb(218, 234, 254),
        selection_fill: Rgba8::rgb(196, 222, 252),
        selection_border: Rgba8::rgb(12, 82, 178),
    },
    timeline: TimelinePalette {
        grid_bar: Rgba8::rgb(126, 138, 158),
        grid_beat: Rgba8::rgb(182, 192, 208),
        grid_subdivision: Rgba8::rgb(212, 220, 232),
        playhead: Rgba8::rgb(188, 24, 42),
        loop_region_fill: Rgba8::new(12, 82, 178, 36),
        ruler_bg: Rgba8::rgb(236, 240, 247),
        ruler_text: Rgba8::rgb(20, 28, 40),
    },
    tracks: [
        TrackSwatch {
            name: COPY_TRACK_COLOR_DRUMS,
            fill: Rgba8::rgb(168, 24, 44),
            border: Rgba8::rgb(126, 14, 30),
            label_on_fill: Rgba8::rgb(255, 255, 255),
        },
        TrackSwatch {
            name: COPY_TRACK_COLOR_BASS,
            fill: Rgba8::rgb(154, 62, 8),
            border: Rgba8::rgb(114, 44, 4),
            label_on_fill: Rgba8::rgb(255, 255, 255),
        },
        TrackSwatch {
            name: COPY_TRACK_COLOR_KEYS,
            fill: Rgba8::rgb(124, 82, 0),
            border: Rgba8::rgb(90, 58, 0),
            label_on_fill: Rgba8::rgb(255, 255, 255),
        },
        TrackSwatch {
            name: COPY_TRACK_COLOR_SYNTH,
            fill: Rgba8::rgb(10, 112, 66),
            border: Rgba8::rgb(6, 82, 48),
            label_on_fill: Rgba8::rgb(255, 255, 255),
        },
        TrackSwatch {
            name: COPY_TRACK_COLOR_GUITAR,
            fill: Rgba8::rgb(10, 102, 126),
            border: Rgba8::rgb(6, 74, 92),
            label_on_fill: Rgba8::rgb(255, 255, 255),
        },
        TrackSwatch {
            name: COPY_TRACK_COLOR_VOCAL,
            fill: Rgba8::rgb(16, 78, 174),
            border: Rgba8::rgb(10, 56, 130),
            label_on_fill: Rgba8::rgb(255, 255, 255),
        },
        TrackSwatch {
            name: COPY_TRACK_COLOR_STRINGS,
            fill: Rgba8::rgb(92, 46, 168),
            border: Rgba8::rgb(66, 30, 126),
            label_on_fill: Rgba8::rgb(255, 255, 255),
        },
        TrackSwatch {
            name: COPY_TRACK_COLOR_FX,
            fill: Rgba8::rgb(154, 24, 104),
            border: Rgba8::rgb(114, 14, 76),
            label_on_fill: Rgba8::rgb(255, 255, 255),
        },
    ],
    waveform: WaveformPalette {
        fill: Rgba8::rgb(18, 92, 186),
        peak_stroke: Rgba8::rgb(10, 56, 124),
        rms_fill: Rgba8::rgb(42, 122, 214),
        envelope_line: Rgba8::rgb(162, 74, 0),
        envelope_node: Rgba8::rgb(122, 52, 0),
        midi_note_fill: Rgba8::rgb(20, 94, 186),
        midi_note_selected: Rgba8::rgb(10, 58, 134),
        midi_note_border: Rgba8::rgb(8, 34, 78),
    },
    lcd: LcdReadoutPalette {
        background: Rgba8::rgb(18, 24, 34),
        border: Rgba8::rgb(74, 88, 110),
        primary_digits: Rgba8::rgb(132, 248, 214),
        secondary_label: Rgba8::rgb(182, 224, 232),
        active_glow: Rgba8::new(92, 228, 194, 68),
    },
    meter: MeterLedPalette {
        track_bg: Rgba8::rgb(218, 224, 234),
        segment_off: Rgba8::rgb(196, 204, 216),
        green: Rgba8::rgb(10, 112, 56),
        amber: Rgba8::rgb(148, 84, 0),
        red: Rgba8::rgb(178, 20, 38),
        peak_hold: Rgba8::rgb(15, 20, 30),
        scale_text: Rgba8::rgb(24, 32, 46),
    },
    status: SemanticStatusPalette {
        success: Rgba8::rgb(10, 112, 56),
        success_soft: Rgba8::rgb(216, 244, 226),
        warning: Rgba8::rgb(146, 82, 0),
        warning_soft: Rgba8::rgb(252, 238, 206),
        error: Rgba8::rgb(178, 20, 38),
        error_soft: Rgba8::rgb(252, 222, 226),
        collab_diff: Rgba8::rgb(98, 42, 174),
        collab_diff_soft: Rgba8::rgb(236, 224, 252),
    },
};

pub const fn palette_for(id: StudioThemeId) -> StudioThemePalette {
    StudioThemePalette::for_theme(id)
}
