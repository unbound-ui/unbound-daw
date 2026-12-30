use unbound_ui::theme::Token;
use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

pub const ALL_DAW_THEMES: [DawThemeId; 4] = [
    DawThemeId::Dark,
    DawThemeId::Light,
    DawThemeId::WarmAnalog,
    DawThemeId::HighContrast,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SceneGridThemeTokens {
    pub theme_id: DawThemeId,
    pub surface_canvas: u32,
    pub surface_panel: u32,
    pub panel_fill: Draw2dColor,
    pub header_fill: Draw2dColor,
    pub track_header_fill: Draw2dColor,
    pub scene_header_fill: Draw2dColor,
    pub scene_active_fill: Draw2dColor,
    pub cell_empty_fill: Draw2dColor,
    pub cell_stopped_fill: Draw2dColor,
    pub cell_playing_fill: Draw2dColor,
    pub cell_recording_fill: Draw2dColor,
    pub cell_overdub_fill: Draw2dColor,
    pub cell_queued_fill: Draw2dColor,
    pub border_default: Draw2dColor,
    pub border_active: Draw2dColor,
    pub border_none: Draw2dColor,
    pub text_primary: Draw2dColor,
    pub text_on_primary: Draw2dColor,
    pub progress_track: Draw2dColor,
    pub progress_playing: Draw2dColor,
    pub progress_recording: Draw2dColor,
    pub progress_queued: Draw2dColor,
    pub track_armed: Draw2dColor,
    pub track_muted: Draw2dColor,
    pub track_soloed: Draw2dColor,
    pub indicator_inactive: Draw2dColor,
    pub rgba_literal_count: usize,
}

impl SceneGridThemeTokens {
    #[must_use]
    pub const fn for_theme(id: DawThemeId) -> Self {
        let studio = StudioThemeTokens::for_theme(id);
        let canvas = studio.surface.canvas;
        let panel = studio.surface.panel;
        Self {
            theme_id: studio.id,
            surface_canvas: ((canvas.r as u32) << 24)
                | ((canvas.g as u32) << 16)
                | ((canvas.b as u32) << 8)
                | (canvas.a as u32),
            surface_panel: ((panel.r as u32) << 24)
                | ((panel.g as u32) << 16)
                | ((panel.b as u32) << 8)
                | (panel.a as u32),
            panel_fill: Draw2dColor::Token(Token::SURFACE_SUNKEN),
            header_fill: Draw2dColor::Token(Token::HEADER_BG),
            track_header_fill: Draw2dColor::Token(Token::SURFACE_RAISED),
            scene_header_fill: Draw2dColor::Token(Token::SURFACE_RAISED),
            scene_active_fill: Draw2dColor::Token(Token::SELECTION),
            cell_empty_fill: Draw2dColor::Token(Token::SURFACE),
            cell_stopped_fill: Draw2dColor::Token(Token::SURFACE_RAISED),
            cell_playing_fill: Draw2dColor::Token(Token::ACCENT_SOFT),
            cell_recording_fill: Draw2dColor::Token(Token::ERROR),
            cell_overdub_fill: Draw2dColor::Token(Token::WARNING),
            cell_queued_fill: Draw2dColor::Token(Token::SELECTION),
            border_default: Draw2dColor::Token(Token::OUTLINE),
            border_active: Draw2dColor::Token(Token::OUTLINE_STRONG),
            border_none: Draw2dColor::Token(Token::NONE),
            text_primary: Draw2dColor::Token(Token::ON_SURFACE),
            text_on_primary: Draw2dColor::Token(Token::ON_PRIMARY),
            progress_track: Draw2dColor::Token(Token::SURFACE_SUNKEN),
            progress_playing: Draw2dColor::Token(Token::PRIMARY),
            progress_recording: Draw2dColor::Token(Token::ERROR),
            progress_queued: Draw2dColor::Token(Token::WARNING),
            track_armed: Draw2dColor::Token(Token::ERROR),
            track_muted: Draw2dColor::Token(Token::WARNING),
            track_soloed: Draw2dColor::Token(Token::ACCENT),
            indicator_inactive: Draw2dColor::Token(Token::DIVIDER),
            rgba_literal_count: 0,
        }
    }

    #[must_use]
    pub const fn fill_for_state(&self, state_key: &str) -> Draw2dColor {
        let bytes = state_key.as_bytes();
        match bytes {
            b"state_recording" | b"recording" => self.cell_recording_fill,
            b"state_overdub" | b"overdub" => self.cell_overdub_fill,
            b"state_playing" | b"playing" => self.cell_playing_fill,
            b"state_queued" | b"queued" => self.cell_queued_fill,
            b"state_stopped" | b"stopped" => self.cell_stopped_fill,
            _ => self.cell_empty_fill,
        }
    }

    #[must_use]
    pub const fn progress_for_state(&self, state_key: &str) -> Draw2dColor {
        let bytes = state_key.as_bytes();
        match bytes {
            b"state_recording" | b"recording" => self.progress_recording,
            b"state_overdub" | b"overdub" | b"state_queued" | b"queued" => self.progress_queued,
            _ => self.progress_playing,
        }
    }
}

#[must_use]
pub const fn all_theme_tokens() -> [SceneGridThemeTokens; 4] {
    [
        SceneGridThemeTokens::for_theme(DawThemeId::Dark),
        SceneGridThemeTokens::for_theme(DawThemeId::Light),
        SceneGridThemeTokens::for_theme(DawThemeId::WarmAnalog),
        SceneGridThemeTokens::for_theme(DawThemeId::HighContrast),
    ]
}
