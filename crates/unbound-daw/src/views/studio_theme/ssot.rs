use serde::{Deserialize, Serialize};
use unbound_ui::theme::{ThemeKind, Token};
use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::copy::{
    COPY_SSOT_THEME_DARK_ENV, COPY_SSOT_THEME_DARK_NAME, COPY_SSOT_THEME_DARK_SHORT,
    COPY_SSOT_THEME_DARK_TAGLINE, COPY_SSOT_THEME_HC_ENV, COPY_SSOT_THEME_HC_NAME,
    COPY_SSOT_THEME_HC_SHORT, COPY_SSOT_THEME_HC_TAGLINE, COPY_SSOT_THEME_LIGHT_ENV,
    COPY_SSOT_THEME_LIGHT_NAME, COPY_SSOT_THEME_LIGHT_SHORT, COPY_SSOT_THEME_LIGHT_TAGLINE,
    COPY_SSOT_THEME_WARM_ENV, COPY_SSOT_THEME_WARM_NAME, COPY_SSOT_THEME_WARM_SHORT,
    COPY_SSOT_THEME_WARM_TAGLINE, COPY_TRACK_SWATCH_0, COPY_TRACK_SWATCH_1, COPY_TRACK_SWATCH_2,
    COPY_TRACK_SWATCH_3, COPY_TRACK_SWATCH_4, COPY_TRACK_SWATCH_5, COPY_TRACK_SWATCH_6,
    COPY_TRACK_SWATCH_7, COPY_TRACK_SWATCH_8, COPY_TRACK_SWATCH_9, COPY_TRACK_SWATCH_10,
    COPY_TRACK_SWATCH_11,
};
use crate::views::studio_theme::palette::{
    AccentPalette, BorderAndFocusPalette, LcdReadoutPalette, MeterLedPalette, Rgba8,
    SemanticStatusPalette, StudioThemePalette, SurfaceScale, TOKEN_MAPPING_COUNT, TextPalette,
    TimelinePalette, TokenMappingEntry, TrackSwatch, WaveformPalette,
};
use crate::views::studio_theme::preset::StudioThemeId;

pub const SSOT_TRACK_SWATCH_COUNT: usize = 12;
pub const SSOT_PAD_CYAN_INDEX: usize = 3;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum DawThemeId {
    #[default]
    Dark,
    Light,
    WarmAnalog,
    HighContrast,
}

impl DawThemeId {
    pub const ALL: [Self; 4] = [
        Self::Dark,
        Self::Light,
        Self::WarmAnalog,
        Self::HighContrast,
    ];

    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::Dark => 0,
            Self::Light => 1,
            Self::WarmAnalog => 2,
            Self::HighContrast => 3,
        }
    }

    #[must_use]
    pub const fn from_index(index: usize) -> Option<Self> {
        match index {
            0 => Some(Self::Dark),
            1 => Some(Self::Light),
            2 => Some(Self::WarmAnalog),
            3 => Some(Self::HighContrast),
            _ => None,
        }
    }

    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::Dark => Self::Light,
            Self::Light => Self::WarmAnalog,
            Self::WarmAnalog => Self::HighContrast,
            Self::HighContrast => Self::Dark,
        }
    }

    #[must_use]
    pub const fn previous(self) -> Self {
        match self {
            Self::Dark => Self::HighContrast,
            Self::Light => Self::Dark,
            Self::WarmAnalog => Self::Light,
            Self::HighContrast => Self::WarmAnalog,
        }
    }

    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Dark => "dark",
            Self::Light => "light",
            Self::WarmAnalog => "warm-analog",
            Self::HighContrast => "high-contrast",
        }
    }

    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        let normalized = raw.trim().to_ascii_lowercase();
        match normalized.as_str() {
            "dark" | "midnight" | "midnight-studio" | "midnight_studio" => Some(Self::Dark),
            "light" | "daylight" | "daylight-studio" | "daylight_studio" => Some(Self::Light),
            "warm" | "warm-analog" | "warm_analog" | "analog" => Some(Self::WarmAnalog),
            "high-contrast" | "high_contrast" | "highcontrast" | "hc" => Some(Self::HighContrast),
            _ => None,
        }
    }

    #[must_use]
    pub const fn theme_kind(self) -> ThemeKind {
        match self {
            Self::Dark | Self::WarmAnalog => ThemeKind::Dark,
            Self::Light => ThemeKind::Light,
            Self::HighContrast => ThemeKind::HighContrast,
        }
    }

    #[must_use]
    pub const fn from_theme_kind(kind: ThemeKind) -> Self {
        match kind {
            ThemeKind::Dark => Self::Dark,
            ThemeKind::Light => Self::Light,
            ThemeKind::HighContrast => Self::HighContrast,
        }
    }

    #[must_use]
    pub const fn from_studio_theme_id(id: StudioThemeId) -> Self {
        match id {
            StudioThemeId::MidnightStudio => Self::Dark,
            StudioThemeId::WarmAnalog => Self::WarmAnalog,
            StudioThemeId::DaylightHighContrast => Self::Light,
        }
    }

    #[must_use]
    pub const fn to_legacy_studio_theme_id(self) -> StudioThemeId {
        match self {
            Self::Dark => StudioThemeId::MidnightStudio,
            Self::WarmAnalog => StudioThemeId::WarmAnalog,
            Self::Light | Self::HighContrast => StudioThemeId::DaylightHighContrast,
        }
    }

    #[must_use]
    pub const fn is_dark(self) -> bool {
        !matches!(self, Self::Light)
    }

    #[must_use]
    pub const fn is_high_contrast(self) -> bool {
        matches!(self, Self::HighContrast)
    }

    #[must_use]
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Dark => COPY_SSOT_THEME_DARK_NAME,
            Self::Light => COPY_SSOT_THEME_LIGHT_NAME,
            Self::WarmAnalog => COPY_SSOT_THEME_WARM_NAME,
            Self::HighContrast => COPY_SSOT_THEME_HC_NAME,
        }
    }

    #[must_use]
    pub const fn short_name(self) -> &'static str {
        match self {
            Self::Dark => COPY_SSOT_THEME_DARK_SHORT,
            Self::Light => COPY_SSOT_THEME_LIGHT_SHORT,
            Self::WarmAnalog => COPY_SSOT_THEME_WARM_SHORT,
            Self::HighContrast => COPY_SSOT_THEME_HC_SHORT,
        }
    }

    #[must_use]
    pub const fn tagline(self) -> &'static str {
        match self {
            Self::Dark => COPY_SSOT_THEME_DARK_TAGLINE,
            Self::Light => COPY_SSOT_THEME_LIGHT_TAGLINE,
            Self::WarmAnalog => COPY_SSOT_THEME_WARM_TAGLINE,
            Self::HighContrast => COPY_SSOT_THEME_HC_TAGLINE,
        }
    }

    #[must_use]
    pub const fn recommended_environment(self) -> &'static str {
        match self {
            Self::Dark => COPY_SSOT_THEME_DARK_ENV,
            Self::Light => COPY_SSOT_THEME_LIGHT_ENV,
            Self::WarmAnalog => COPY_SSOT_THEME_WARM_ENV,
            Self::HighContrast => COPY_SSOT_THEME_HC_ENV,
        }
    }

    #[must_use]
    pub const fn min_body_contrast_ratio(self) -> f64 {
        match self {
            Self::Dark | Self::Light | Self::WarmAnalog => 4.5,
            Self::HighContrast => 7.0,
        }
    }

    #[must_use]
    pub const fn min_control_border_contrast_ratio(self) -> f64 {
        match self {
            Self::Dark | Self::Light | Self::WarmAnalog => 3.0,
            Self::HighContrast => 7.0,
        }
    }

    #[must_use]
    pub const fn min_ui_contrast_ratio(self) -> f64 {
        match self {
            Self::Dark | Self::Light | Self::WarmAnalog => 3.0,
            Self::HighContrast => 7.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThemeSurfaceTokens {
    pub canvas: Rgba8,
    pub panel: Rgba8,
    pub card: Rgba8,
    pub overlay: Rgba8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThemeBorderFocusTokens {
    pub subtle: Rgba8,
    pub strong: Rgba8,
    pub control_border: Rgba8,
    pub divider: Rgba8,
    pub focus_ring: Rgba8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AcousticMeterTokens {
    pub track_bg: Rgba8,
    pub segment_off: Rgba8,
    pub green: Rgba8,
    pub yellow: Rgba8,
    pub red: Rgba8,
    pub clip: Rgba8,
    pub peak_hold: Rgba8,
    pub scale_text: Rgba8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrackTokenSwatch {
    pub name: &'static str,
    pub fill: Rgba8,
    pub accent_bar: Rgba8,
    pub border: Rgba8,
    pub label_on_fill: Rgba8,
}

impl TrackTokenSwatch {
    #[must_use]
    pub const fn fill_draw2d(self) -> Draw2dColor {
        self.fill.to_draw2d()
    }

    #[must_use]
    pub const fn accent_bar_draw2d(self) -> Draw2dColor {
        self.accent_bar.to_draw2d()
    }

    #[must_use]
    pub const fn label_draw2d(self) -> Draw2dColor {
        self.label_on_fill.to_draw2d()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StudioThemeTokens {
    pub id: DawThemeId,
    pub theme_kind: ThemeKind,
    pub surface: ThemeSurfaceTokens,
    pub text: TextPalette,
    pub border: ThemeBorderFocusTokens,
    pub accent: AccentPalette,
    pub acoustic_meter: AcousticMeterTokens,
    pub tracks: [TrackTokenSwatch; SSOT_TRACK_SWATCH_COUNT],
    pub timeline: TimelinePalette,
    pub waveform: WaveformPalette,
    pub lcd: LcdReadoutPalette,
    pub status: SemanticStatusPalette,
}

impl StudioThemeTokens {
    #[must_use]
    pub const fn for_theme(id: DawThemeId) -> &'static Self {
        match id {
            DawThemeId::Dark => &DARK_STUDIO_TOKENS,
            DawThemeId::Light => &LIGHT_STUDIO_TOKENS,
            DawThemeId::WarmAnalog => &WARM_ANALOG_STUDIO_TOKENS,
            DawThemeId::HighContrast => &HIGH_CONTRAST_STUDIO_TOKENS,
        }
    }

    #[must_use]
    pub const fn track_swatch(&self, index: usize) -> TrackTokenSwatch {
        self.tracks[index % SSOT_TRACK_SWATCH_COUNT]
    }

    #[must_use]
    pub const fn accent_srgb_f32(&self) -> [f32; 4] {
        [
            self.accent.primary.r as f32 / 255.0,
            self.accent.primary.g as f32 / 255.0,
            self.accent.primary.b as f32 / 255.0,
            self.accent.primary.a as f32 / 255.0,
        ]
    }

    #[must_use]
    pub const fn surface_panel_srgb_f32(&self) -> [f32; 4] {
        [
            self.surface.panel.r as f32 / 255.0,
            self.surface.panel.g as f32 / 255.0,
            self.surface.panel.b as f32 / 255.0,
            self.surface.panel.a as f32 / 255.0,
        ]
    }

    #[must_use]
    pub const fn surface_card_srgb_f32(&self) -> [f32; 4] {
        [
            self.surface.card.r as f32 / 255.0,
            self.surface.card.g as f32 / 255.0,
            self.surface.card.b as f32 / 255.0,
            self.surface.card.a as f32 / 255.0,
        ]
    }

    #[must_use]
    pub const fn token_mapping_table(&self) -> [TokenMappingEntry; TOKEN_MAPPING_COUNT] {
        [
            TokenMappingEntry {
                token: Token::SURFACE,
                resolved: self.surface.panel,
            },
            TokenMappingEntry {
                token: Token::SURFACE_SUNKEN,
                resolved: self.surface.canvas,
            },
            TokenMappingEntry {
                token: Token::SURFACE_RAISED,
                resolved: self.surface.card,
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

    #[must_use]
    pub fn resolve_token(&self, token: Token) -> Option<Rgba8> {
        self.token_mapping_table()
            .into_iter()
            .find(|entry| entry.token == token)
            .map(|entry| entry.resolved)
    }

    #[must_use]
    pub const fn to_studio_palette(&self) -> StudioThemePalette {
        StudioThemePalette {
            id: self.id.to_legacy_studio_theme_id(),
            theme_kind: self.theme_kind,
            surface: SurfaceScale {
                base: self.surface.panel,
                sunken: self.surface.canvas,
                raised: self.surface.card,
                overlay: self.surface.overlay,
            },
            text: self.text,
            border: BorderAndFocusPalette {
                subtle: self.border.subtle,
                strong: self.border.strong,
                divider: self.border.divider,
                focus_ring: self.border.focus_ring,
            },
            accent: self.accent,
            timeline: self.timeline,
            tracks: [
                TrackSwatch {
                    name: self.tracks[0].name,
                    fill: self.tracks[0].fill,
                    border: self.tracks[0].border,
                    label_on_fill: self.tracks[0].label_on_fill,
                },
                TrackSwatch {
                    name: self.tracks[1].name,
                    fill: self.tracks[1].fill,
                    border: self.tracks[1].border,
                    label_on_fill: self.tracks[1].label_on_fill,
                },
                TrackSwatch {
                    name: self.tracks[2].name,
                    fill: self.tracks[2].fill,
                    border: self.tracks[2].border,
                    label_on_fill: self.tracks[2].label_on_fill,
                },
                TrackSwatch {
                    name: self.tracks[3].name,
                    fill: self.tracks[3].fill,
                    border: self.tracks[3].border,
                    label_on_fill: self.tracks[3].label_on_fill,
                },
                TrackSwatch {
                    name: self.tracks[4].name,
                    fill: self.tracks[4].fill,
                    border: self.tracks[4].border,
                    label_on_fill: self.tracks[4].label_on_fill,
                },
                TrackSwatch {
                    name: self.tracks[5].name,
                    fill: self.tracks[5].fill,
                    border: self.tracks[5].border,
                    label_on_fill: self.tracks[5].label_on_fill,
                },
                TrackSwatch {
                    name: self.tracks[6].name,
                    fill: self.tracks[6].fill,
                    border: self.tracks[6].border,
                    label_on_fill: self.tracks[6].label_on_fill,
                },
                TrackSwatch {
                    name: self.tracks[7].name,
                    fill: self.tracks[7].fill,
                    border: self.tracks[7].border,
                    label_on_fill: self.tracks[7].label_on_fill,
                },
            ],
            waveform: self.waveform,
            lcd: self.lcd,
            meter: MeterLedPalette {
                track_bg: self.acoustic_meter.track_bg,
                segment_off: self.acoustic_meter.segment_off,
                green: self.acoustic_meter.green,
                amber: self.acoustic_meter.yellow,
                red: self.acoustic_meter.red,
                peak_hold: self.acoustic_meter.peak_hold,
                scale_text: self.acoustic_meter.scale_text,
            },
            status: self.status,
        }
    }
}

pub const DARK_STUDIO_TOKENS: StudioThemeTokens = StudioThemeTokens {
    id: DawThemeId::Dark,
    theme_kind: ThemeKind::Dark,
    surface: ThemeSurfaceTokens {
        canvas: Rgba8::rgb(11, 14, 20),
        panel: Rgba8::rgb(17, 21, 29),
        card: Rgba8::rgb(25, 31, 43),
        overlay: Rgba8::rgb(34, 42, 57),
    },
    text: TextPalette {
        primary: Rgba8::rgb(240, 244, 250),
        secondary: Rgba8::rgb(174, 187, 208),
        disabled: Rgba8::rgb(118, 130, 148),
        on_accent: Rgba8::rgb(8, 15, 24),
    },
    border: ThemeBorderFocusTokens {
        subtle: Rgba8::rgb(52, 63, 82),
        strong: Rgba8::rgb(112, 130, 156),
        control_border: Rgba8::rgb(110, 128, 154),
        divider: Rgba8::rgb(42, 51, 67),
        focus_ring: Rgba8::rgb(103, 232, 249),
    },
    accent: AccentPalette {
        primary: Rgba8::rgb(56, 189, 248),
        hover: Rgba8::rgb(103, 212, 255),
        soft: Rgba8::rgb(22, 52, 74),
        selection_fill: Rgba8::rgb(28, 72, 102),
        selection_border: Rgba8::rgb(96, 206, 252),
    },
    acoustic_meter: AcousticMeterTokens {
        track_bg: Rgba8::rgb(10, 13, 18),
        segment_off: Rgba8::rgb(28, 34, 45),
        green: Rgba8::rgb(46, 213, 115),
        yellow: Rgba8::rgb(250, 194, 52),
        red: Rgba8::rgb(255, 92, 108),
        clip: Rgba8::rgb(255, 58, 92),
        peak_hold: Rgba8::rgb(248, 250, 252),
        scale_text: Rgba8::rgb(174, 187, 208),
    },
    tracks: [
        TrackTokenSwatch {
            name: COPY_TRACK_SWATCH_0,
            fill: Rgba8::rgb(36, 108, 204),
            accent_bar: Rgba8::rgb(96, 164, 250),
            border: Rgba8::rgb(96, 164, 250),
            label_on_fill: Rgba8::rgb(246, 250, 255),
        },
        TrackTokenSwatch {
            name: COPY_TRACK_SWATCH_1,
            fill: Rgba8::rgb(16, 126, 82),
            accent_bar: Rgba8::rgb(68, 204, 148),
            border: Rgba8::rgb(68, 204, 148),
            label_on_fill: Rgba8::rgb(246, 255, 250),
        },
        TrackTokenSwatch {
            name: COPY_TRACK_SWATCH_2,
            fill: Rgba8::rgb(214, 162, 40),
            accent_bar: Rgba8::rgb(246, 202, 88),
            border: Rgba8::rgb(246, 202, 88),
            label_on_fill: Rgba8::rgb(18, 14, 6),
        },
        TrackTokenSwatch {
            name: COPY_TRACK_SWATCH_3,
            fill: Rgba8::rgb(56, 199, 214),
            accent_bar: Rgba8::rgb(115, 230, 240),
            border: Rgba8::rgb(115, 230, 240),
            label_on_fill: Rgba8::rgb(8, 18, 24),
        },
        TrackTokenSwatch {
            name: COPY_TRACK_SWATCH_4,
            fill: Rgba8::rgb(188, 52, 68),
            accent_bar: Rgba8::rgb(236, 98, 114),
            border: Rgba8::rgb(236, 98, 114),
            label_on_fill: Rgba8::rgb(255, 248, 248),
        },
        TrackTokenSwatch {
            name: COPY_TRACK_SWATCH_5,
            fill: Rgba8::rgb(112, 74, 198),
            accent_bar: Rgba8::rgb(164, 132, 242),
            border: Rgba8::rgb(164, 132, 242),
            label_on_fill: Rgba8::rgb(248, 246, 255),
        },
        TrackTokenSwatch {
            name: COPY_TRACK_SWATCH_6,
            fill: Rgba8::rgb(28, 92, 178),
            accent_bar: Rgba8::rgb(84, 148, 236),
            border: Rgba8::rgb(84, 148, 236),
            label_on_fill: Rgba8::rgb(244, 250, 255),
        },
        TrackTokenSwatch {
            name: COPY_TRACK_SWATCH_7,
            fill: Rgba8::rgb(26, 118, 96),
            accent_bar: Rgba8::rgb(78, 194, 166),
            border: Rgba8::rgb(78, 194, 166),
            label_on_fill: Rgba8::rgb(244, 255, 250),
        },
        TrackTokenSwatch {
            name: COPY_TRACK_SWATCH_8,
            fill: Rgba8::rgb(168, 84, 22),
            accent_bar: Rgba8::rgb(232, 146, 72),
            border: Rgba8::rgb(232, 146, 72),
            label_on_fill: Rgba8::rgb(255, 250, 244),
        },
        TrackTokenSwatch {
            name: COPY_TRACK_SWATCH_9,
            fill: Rgba8::rgb(16, 118, 142),
            accent_bar: Rgba8::rgb(72, 196, 222),
            border: Rgba8::rgb(72, 196, 222),
            label_on_fill: Rgba8::rgb(244, 252, 255),
        },
        TrackTokenSwatch {
            name: COPY_TRACK_SWATCH_10,
            fill: Rgba8::rgb(176, 52, 112),
            accent_bar: Rgba8::rgb(228, 108, 166),
            border: Rgba8::rgb(228, 108, 166),
            label_on_fill: Rgba8::rgb(255, 246, 252),
        },
        TrackTokenSwatch {
            name: COPY_TRACK_SWATCH_11,
            fill: Rgba8::rgb(138, 66, 178),
            accent_bar: Rgba8::rgb(192, 124, 232),
            border: Rgba8::rgb(192, 124, 232),
            label_on_fill: Rgba8::rgb(252, 246, 255),
        },
    ],
    timeline: TimelinePalette {
        grid_bar: Rgba8::rgb(72, 86, 108),
        grid_beat: Rgba8::rgb(44, 53, 70),
        grid_subdivision: Rgba8::rgb(28, 34, 46),
        playhead: Rgba8::rgb(255, 114, 118),
        loop_region_fill: Rgba8::new(56, 189, 248, 44),
        ruler_bg: Rgba8::rgb(19, 23, 32),
        ruler_text: Rgba8::rgb(176, 190, 210),
    },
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

pub const LIGHT_STUDIO_TOKENS: StudioThemeTokens = StudioThemeTokens {
    id: DawThemeId::Light,
    theme_kind: ThemeKind::Light,
    surface: ThemeSurfaceTokens {
        canvas: Rgba8::rgb(236, 240, 247),
        panel: Rgba8::rgb(245, 247, 251),
        card: Rgba8::rgb(255, 255, 255),
        overlay: Rgba8::rgb(250, 252, 255),
    },
    text: TextPalette {
        primary: Rgba8::rgb(15, 21, 33),
        secondary: Rgba8::rgb(54, 65, 84),
        disabled: Rgba8::rgb(104, 114, 130),
        on_accent: Rgba8::rgb(255, 255, 255),
    },
    border: ThemeBorderFocusTokens {
        subtle: Rgba8::rgb(160, 172, 190),
        strong: Rgba8::rgb(82, 94, 114),
        control_border: Rgba8::rgb(88, 100, 120),
        divider: Rgba8::rgb(188, 198, 214),
        focus_ring: Rgba8::rgb(12, 78, 176),
    },
    accent: AccentPalette {
        primary: Rgba8::rgb(16, 90, 194),
        hover: Rgba8::rgb(10, 72, 160),
        soft: Rgba8::rgb(220, 236, 254),
        selection_fill: Rgba8::rgb(198, 224, 252),
        selection_border: Rgba8::rgb(16, 90, 194),
    },
    acoustic_meter: AcousticMeterTokens {
        track_bg: Rgba8::rgb(218, 224, 234),
        segment_off: Rgba8::rgb(196, 204, 216),
        green: Rgba8::rgb(10, 112, 56),
        yellow: Rgba8::rgb(148, 84, 0),
        red: Rgba8::rgb(178, 20, 38),
        clip: Rgba8::rgb(150, 8, 28),
        peak_hold: Rgba8::rgb(15, 21, 33),
        scale_text: Rgba8::rgb(34, 44, 60),
    },
    tracks: [
        TrackTokenSwatch {
            name: COPY_TRACK_SWATCH_0,
            fill: Rgba8::rgb(16, 78, 174),
            accent_bar: Rgba8::rgb(10, 56, 130),
            border: Rgba8::rgb(10, 56, 130),
            label_on_fill: Rgba8::rgb(255, 255, 255),
        },
        TrackTokenSwatch {
            name: COPY_TRACK_SWATCH_1,
            fill: Rgba8::rgb(10, 112, 66),
            accent_bar: Rgba8::rgb(6, 82, 48),
            border: Rgba8::rgb(6, 82, 48),
            label_on_fill: Rgba8::rgb(255, 255, 255),
        },
        TrackTokenSwatch {
            name: COPY_TRACK_SWATCH_2,
            fill: Rgba8::rgb(124, 82, 0),
            accent_bar: Rgba8::rgb(90, 58, 0),
            border: Rgba8::rgb(90, 58, 0),
            label_on_fill: Rgba8::rgb(255, 255, 255),
        },
        TrackTokenSwatch {
            name: COPY_TRACK_SWATCH_3,
            fill: Rgba8::rgb(15, 143, 163),
            accent_bar: Rgba8::rgb(41, 173, 194),
            border: Rgba8::rgb(8, 96, 112),
            label_on_fill: Rgba8::rgb(8, 20, 26),
        },
        TrackTokenSwatch {
            name: COPY_TRACK_SWATCH_4,
            fill: Rgba8::rgb(168, 24, 44),
            accent_bar: Rgba8::rgb(126, 14, 30),
            border: Rgba8::rgb(126, 14, 30),
            label_on_fill: Rgba8::rgb(255, 255, 255),
        },
        TrackTokenSwatch {
            name: COPY_TRACK_SWATCH_5,
            fill: Rgba8::rgb(92, 46, 168),
            accent_bar: Rgba8::rgb(66, 30, 126),
            border: Rgba8::rgb(66, 30, 126),
            label_on_fill: Rgba8::rgb(255, 255, 255),
        },
        TrackTokenSwatch {
            name: COPY_TRACK_SWATCH_6,
            fill: Rgba8::rgb(14, 66, 152),
            accent_bar: Rgba8::rgb(8, 46, 112),
            border: Rgba8::rgb(8, 46, 112),
            label_on_fill: Rgba8::rgb(255, 255, 255),
        },
        TrackTokenSwatch {
            name: COPY_TRACK_SWATCH_7,
            fill: Rgba8::rgb(12, 108, 86),
            accent_bar: Rgba8::rgb(8, 78, 62),
            border: Rgba8::rgb(8, 78, 62),
            label_on_fill: Rgba8::rgb(255, 255, 255),
        },
        TrackTokenSwatch {
            name: COPY_TRACK_SWATCH_8,
            fill: Rgba8::rgb(154, 62, 8),
            accent_bar: Rgba8::rgb(114, 44, 4),
            border: Rgba8::rgb(114, 44, 4),
            label_on_fill: Rgba8::rgb(255, 255, 255),
        },
        TrackTokenSwatch {
            name: COPY_TRACK_SWATCH_9,
            fill: Rgba8::rgb(10, 102, 126),
            accent_bar: Rgba8::rgb(6, 74, 92),
            border: Rgba8::rgb(6, 74, 92),
            label_on_fill: Rgba8::rgb(255, 255, 255),
        },
        TrackTokenSwatch {
            name: COPY_TRACK_SWATCH_10,
            fill: Rgba8::rgb(154, 24, 104),
            accent_bar: Rgba8::rgb(114, 14, 76),
            border: Rgba8::rgb(114, 14, 76),
            label_on_fill: Rgba8::rgb(255, 255, 255),
        },
        TrackTokenSwatch {
            name: COPY_TRACK_SWATCH_11,
            fill: Rgba8::rgb(110, 40, 152),
            accent_bar: Rgba8::rgb(78, 26, 112),
            border: Rgba8::rgb(78, 26, 112),
            label_on_fill: Rgba8::rgb(255, 255, 255),
        },
    ],
    timeline: TimelinePalette {
        grid_bar: Rgba8::rgb(126, 138, 158),
        grid_beat: Rgba8::rgb(182, 192, 208),
        grid_subdivision: Rgba8::rgb(212, 220, 232),
        playhead: Rgba8::rgb(188, 24, 42),
        loop_region_fill: Rgba8::new(16, 90, 194, 36),
        ruler_bg: Rgba8::rgb(236, 240, 247),
        ruler_text: Rgba8::rgb(20, 28, 40),
    },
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

pub const WARM_ANALOG_STUDIO_TOKENS: StudioThemeTokens = StudioThemeTokens {
    id: DawThemeId::WarmAnalog,
    theme_kind: ThemeKind::Dark,
    surface: ThemeSurfaceTokens {
        canvas: Rgba8::rgb(19, 15, 13),
        panel: Rgba8::rgb(26, 21, 18),
        card: Rgba8::rgb(37, 30, 25),
        overlay: Rgba8::rgb(48, 39, 32),
    },
    text: TextPalette {
        primary: Rgba8::rgb(246, 237, 222),
        secondary: Rgba8::rgb(200, 182, 158),
        disabled: Rgba8::rgb(142, 126, 108),
        on_accent: Rgba8::rgb(24, 14, 6),
    },
    border: ThemeBorderFocusTokens {
        subtle: Rgba8::rgb(74, 60, 49),
        strong: Rgba8::rgb(150, 126, 102),
        control_border: Rgba8::rgb(148, 124, 100),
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
    acoustic_meter: AcousticMeterTokens {
        track_bg: Rgba8::rgb(16, 12, 9),
        segment_off: Rgba8::rgb(42, 33, 27),
        green: Rgba8::rgb(112, 210, 122),
        yellow: Rgba8::rgb(246, 184, 66),
        red: Rgba8::rgb(244, 102, 86),
        clip: Rgba8::rgb(255, 72, 64),
        peak_hold: Rgba8::rgb(252, 240, 216),
        scale_text: Rgba8::rgb(200, 182, 158),
    },
    tracks: [
        TrackTokenSwatch {
            name: COPY_TRACK_SWATCH_0,
            fill: Rgba8::rgb(58, 104, 168),
            accent_bar: Rgba8::rgb(118, 162, 224),
            border: Rgba8::rgb(118, 162, 224),
            label_on_fill: Rgba8::rgb(246, 250, 255),
        },
        TrackTokenSwatch {
            name: COPY_TRACK_SWATCH_1,
            fill: Rgba8::rgb(34, 116, 68),
            accent_bar: Rgba8::rgb(102, 188, 132),
            border: Rgba8::rgb(102, 188, 132),
            label_on_fill: Rgba8::rgb(246, 254, 246),
        },
        TrackTokenSwatch {
            name: COPY_TRACK_SWATCH_2,
            fill: Rgba8::rgb(212, 162, 54),
            accent_bar: Rgba8::rgb(244, 200, 96),
            border: Rgba8::rgb(244, 200, 96),
            label_on_fill: Rgba8::rgb(24, 16, 6),
        },
        TrackTokenSwatch {
            name: COPY_TRACK_SWATCH_3,
            fill: Rgba8::rgb(28, 112, 118),
            accent_bar: Rgba8::rgb(96, 184, 188),
            border: Rgba8::rgb(96, 184, 188),
            label_on_fill: Rgba8::rgb(244, 254, 252),
        },
        TrackTokenSwatch {
            name: COPY_TRACK_SWATCH_4,
            fill: Rgba8::rgb(176, 56, 48),
            accent_bar: Rgba8::rgb(226, 104, 92),
            border: Rgba8::rgb(226, 104, 92),
            label_on_fill: Rgba8::rgb(255, 248, 242),
        },
        TrackTokenSwatch {
            name: COPY_TRACK_SWATCH_5,
            fill: Rgba8::rgb(122, 76, 152),
            accent_bar: Rgba8::rgb(178, 134, 208),
            border: Rgba8::rgb(178, 134, 208),
            label_on_fill: Rgba8::rgb(252, 246, 255),
        },
        TrackTokenSwatch {
            name: COPY_TRACK_SWATCH_6,
            fill: Rgba8::rgb(46, 92, 148),
            accent_bar: Rgba8::rgb(104, 148, 204),
            border: Rgba8::rgb(104, 148, 204),
            label_on_fill: Rgba8::rgb(246, 250, 255),
        },
        TrackTokenSwatch {
            name: COPY_TRACK_SWATCH_7,
            fill: Rgba8::rgb(42, 112, 82),
            accent_bar: Rgba8::rgb(106, 182, 148),
            border: Rgba8::rgb(106, 182, 148),
            label_on_fill: Rgba8::rgb(246, 254, 248),
        },
        TrackTokenSwatch {
            name: COPY_TRACK_SWATCH_8,
            fill: Rgba8::rgb(172, 86, 26),
            accent_bar: Rgba8::rgb(226, 138, 68),
            border: Rgba8::rgb(226, 138, 68),
            label_on_fill: Rgba8::rgb(255, 250, 242),
        },
        TrackTokenSwatch {
            name: COPY_TRACK_SWATCH_9,
            fill: Rgba8::rgb(36, 108, 128),
            accent_bar: Rgba8::rgb(100, 176, 198),
            border: Rgba8::rgb(100, 176, 198),
            label_on_fill: Rgba8::rgb(244, 252, 255),
        },
        TrackTokenSwatch {
            name: COPY_TRACK_SWATCH_10,
            fill: Rgba8::rgb(164, 62, 108),
            accent_bar: Rgba8::rgb(218, 114, 162),
            border: Rgba8::rgb(218, 114, 162),
            label_on_fill: Rgba8::rgb(255, 246, 250),
        },
        TrackTokenSwatch {
            name: COPY_TRACK_SWATCH_11,
            fill: Rgba8::rgb(138, 70, 138),
            accent_bar: Rgba8::rgb(194, 126, 194),
            border: Rgba8::rgb(194, 126, 194),
            label_on_fill: Rgba8::rgb(255, 246, 254),
        },
    ],
    timeline: TimelinePalette {
        grid_bar: Rgba8::rgb(96, 78, 63),
        grid_beat: Rgba8::rgb(64, 52, 42),
        grid_subdivision: Rgba8::rgb(42, 34, 28),
        playhead: Rgba8::rgb(246, 118, 92),
        loop_region_fill: Rgba8::new(228, 154, 72, 46),
        ruler_bg: Rgba8::rgb(31, 25, 20),
        ruler_text: Rgba8::rgb(206, 188, 162),
    },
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

pub const HIGH_CONTRAST_STUDIO_TOKENS: StudioThemeTokens = StudioThemeTokens {
    id: DawThemeId::HighContrast,
    theme_kind: ThemeKind::HighContrast,
    surface: ThemeSurfaceTokens {
        canvas: Rgba8::rgb(0, 0, 0),
        panel: Rgba8::rgb(8, 8, 12),
        card: Rgba8::rgb(14, 14, 20),
        overlay: Rgba8::rgb(20, 20, 28),
    },
    text: TextPalette {
        primary: Rgba8::rgb(255, 255, 255),
        secondary: Rgba8::rgb(228, 236, 246),
        disabled: Rgba8::rgb(176, 184, 196),
        on_accent: Rgba8::rgb(0, 0, 0),
    },
    border: ThemeBorderFocusTokens {
        subtle: Rgba8::rgb(192, 204, 220),
        strong: Rgba8::rgb(246, 250, 255),
        control_border: Rgba8::rgb(236, 242, 252),
        divider: Rgba8::rgb(196, 208, 224),
        focus_ring: Rgba8::rgb(0, 255, 255),
    },
    accent: AccentPalette {
        primary: Rgba8::rgb(255, 230, 0),
        hover: Rgba8::rgb(255, 246, 122),
        soft: Rgba8::rgb(36, 32, 0),
        selection_fill: Rgba8::rgb(46, 42, 0),
        selection_border: Rgba8::rgb(255, 230, 0),
    },
    acoustic_meter: AcousticMeterTokens {
        track_bg: Rgba8::rgb(0, 0, 0),
        segment_off: Rgba8::rgb(40, 44, 54),
        green: Rgba8::rgb(64, 255, 140),
        yellow: Rgba8::rgb(255, 230, 0),
        red: Rgba8::rgb(255, 114, 122),
        clip: Rgba8::rgb(255, 148, 255),
        peak_hold: Rgba8::rgb(255, 255, 255),
        scale_text: Rgba8::rgb(248, 250, 255),
    },
    tracks: [
        TrackTokenSwatch {
            name: COPY_TRACK_SWATCH_0,
            fill: Rgba8::rgb(10, 62, 160),
            accent_bar: Rgba8::rgb(120, 200, 255),
            border: Rgba8::rgb(236, 242, 252),
            label_on_fill: Rgba8::rgb(255, 255, 255),
        },
        TrackTokenSwatch {
            name: COPY_TRACK_SWATCH_1,
            fill: Rgba8::rgb(4, 92, 52),
            accent_bar: Rgba8::rgb(64, 255, 140),
            border: Rgba8::rgb(236, 242, 252),
            label_on_fill: Rgba8::rgb(255, 255, 255),
        },
        TrackTokenSwatch {
            name: COPY_TRACK_SWATCH_2,
            fill: Rgba8::rgb(255, 224, 32),
            accent_bar: Rgba8::rgb(255, 246, 128),
            border: Rgba8::rgb(236, 242, 252),
            label_on_fill: Rgba8::rgb(0, 0, 0),
        },
        TrackTokenSwatch {
            name: COPY_TRACK_SWATCH_3,
            fill: Rgba8::rgb(0, 238, 255),
            accent_bar: Rgba8::rgb(148, 250, 255),
            border: Rgba8::rgb(236, 242, 252),
            label_on_fill: Rgba8::rgb(0, 0, 0),
        },
        TrackTokenSwatch {
            name: COPY_TRACK_SWATCH_4,
            fill: Rgba8::rgb(142, 12, 32),
            accent_bar: Rgba8::rgb(255, 120, 134),
            border: Rgba8::rgb(236, 242, 252),
            label_on_fill: Rgba8::rgb(255, 255, 255),
        },
        TrackTokenSwatch {
            name: COPY_TRACK_SWATCH_5,
            fill: Rgba8::rgb(78, 28, 152),
            accent_bar: Rgba8::rgb(212, 174, 255),
            border: Rgba8::rgb(236, 242, 252),
            label_on_fill: Rgba8::rgb(255, 255, 255),
        },
        TrackTokenSwatch {
            name: COPY_TRACK_SWATCH_6,
            fill: Rgba8::rgb(8, 52, 138),
            accent_bar: Rgba8::rgb(112, 190, 255),
            border: Rgba8::rgb(236, 242, 252),
            label_on_fill: Rgba8::rgb(255, 255, 255),
        },
        TrackTokenSwatch {
            name: COPY_TRACK_SWATCH_7,
            fill: Rgba8::rgb(6, 88, 72),
            accent_bar: Rgba8::rgb(92, 248, 206),
            border: Rgba8::rgb(236, 242, 252),
            label_on_fill: Rgba8::rgb(255, 255, 255),
        },
        TrackTokenSwatch {
            name: COPY_TRACK_SWATCH_8,
            fill: Rgba8::rgb(255, 174, 48),
            accent_bar: Rgba8::rgb(255, 214, 112),
            border: Rgba8::rgb(236, 242, 252),
            label_on_fill: Rgba8::rgb(0, 0, 0),
        },
        TrackTokenSwatch {
            name: COPY_TRACK_SWATCH_9,
            fill: Rgba8::rgb(4, 80, 108),
            accent_bar: Rgba8::rgb(108, 232, 255),
            border: Rgba8::rgb(236, 242, 252),
            label_on_fill: Rgba8::rgb(255, 255, 255),
        },
        TrackTokenSwatch {
            name: COPY_TRACK_SWATCH_10,
            fill: Rgba8::rgb(134, 14, 84),
            accent_bar: Rgba8::rgb(255, 136, 206),
            border: Rgba8::rgb(236, 242, 252),
            label_on_fill: Rgba8::rgb(255, 255, 255),
        },
        TrackTokenSwatch {
            name: COPY_TRACK_SWATCH_11,
            fill: Rgba8::rgb(98, 22, 132),
            accent_bar: Rgba8::rgb(228, 162, 255),
            border: Rgba8::rgb(236, 242, 252),
            label_on_fill: Rgba8::rgb(255, 255, 255),
        },
    ],
    timeline: TimelinePalette {
        grid_bar: Rgba8::rgb(196, 208, 224),
        grid_beat: Rgba8::rgb(122, 134, 150),
        grid_subdivision: Rgba8::rgb(68, 76, 88),
        playhead: Rgba8::rgb(255, 230, 0),
        loop_region_fill: Rgba8::new(0, 255, 255, 64),
        ruler_bg: Rgba8::rgb(0, 0, 0),
        ruler_text: Rgba8::rgb(255, 255, 255),
    },
    waveform: WaveformPalette {
        fill: Rgba8::rgb(0, 212, 240),
        peak_stroke: Rgba8::rgb(255, 255, 255),
        rms_fill: Rgba8::rgb(64, 242, 255),
        envelope_line: Rgba8::rgb(255, 230, 0),
        envelope_node: Rgba8::rgb(255, 255, 255),
        midi_note_fill: Rgba8::rgb(0, 224, 245),
        midi_note_selected: Rgba8::rgb(255, 230, 0),
        midi_note_border: Rgba8::rgb(255, 255, 255),
    },
    lcd: LcdReadoutPalette {
        background: Rgba8::rgb(0, 0, 0),
        border: Rgba8::rgb(236, 242, 252),
        primary_digits: Rgba8::rgb(255, 230, 0),
        secondary_label: Rgba8::rgb(255, 255, 255),
        active_glow: Rgba8::new(0, 255, 255, 96),
    },
    status: SemanticStatusPalette {
        success: Rgba8::rgb(72, 255, 152),
        success_soft: Rgba8::rgb(6, 44, 24),
        warning: Rgba8::rgb(255, 226, 64),
        warning_soft: Rgba8::rgb(48, 38, 4),
        error: Rgba8::rgb(255, 122, 130),
        error_soft: Rgba8::rgb(58, 12, 18),
        collab_diff: Rgba8::rgb(214, 176, 255),
        collab_diff_soft: Rgba8::rgb(36, 18, 62),
    },
};

#[must_use]
pub const fn tokens_for(id: DawThemeId) -> &'static StudioThemeTokens {
    StudioThemeTokens::for_theme(id)
}
