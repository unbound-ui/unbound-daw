use unbound_ui::theme::Token;
use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::ssot::{
    DARK_STUDIO_TOKENS, DawThemeId, LIGHT_STUDIO_TOKENS, SSOT_PAD_CYAN_INDEX,
    SSOT_TRACK_SWATCH_COUNT, tokens_for,
};

pub const TRACK_COLOR_COUNT: usize = SSOT_TRACK_SWATCH_COUNT;
pub const MAX_TRACK_COLOR_INDEX: u8 = (TRACK_COLOR_COUNT - 1) as u8;
pub const PAD_CYAN_COLOR_INDEX: u8 = SSOT_PAD_CYAN_INDEX as u8;
pub const PAD_CYAN_DARK_RGBA: [u8; 4] = DARK_STUDIO_TOKENS.tracks[SSOT_PAD_CYAN_INDEX]
    .fill
    .to_rgba_array();
pub const PAD_CYAN_DARK_TOP_RGBA: [u8; 4] = DARK_STUDIO_TOKENS.tracks[SSOT_PAD_CYAN_INDEX]
    .accent_bar
    .to_rgba_array();
pub const PAD_CYAN_LIGHT_RGBA: [u8; 4] = LIGHT_STUDIO_TOKENS.tracks[SSOT_PAD_CYAN_INDEX]
    .fill
    .to_rgba_array();
pub const PAD_CYAN_LIGHT_TOP_RGBA: [u8; 4] = LIGHT_STUDIO_TOKENS.tracks[SSOT_PAD_CYAN_INDEX]
    .accent_bar
    .to_rgba_array();
pub const DEFAULT_PIXELS_PER_TICK: f32 = 0.06;
pub const MIN_PIXELS_PER_TICK: f32 = 0.01;
pub const MAX_PIXELS_PER_TICK: f32 = 0.5;
pub const DEFAULT_TRACK_HEIGHT_PX: f32 = 52.0;
pub const DEFAULT_PIANO_KEY_WIDTH_PX: f32 = 52.0;
pub const DEFAULT_PIANO_ROW_HEIGHT_PX: f32 = 14.0;
pub const DEFAULT_VELOCITY_LANE_HEIGHT_PX: f32 = 72.0;
pub const MAX_FRAME_PRIMITIVES_BUDGET: usize = 4096;

pub fn track_color_token(color_index: u8) -> Token {
    match usize::from(color_index) % TRACK_COLOR_COUNT {
        0 => Token::PRIMARY,
        1 => Token::SUCCESS,
        2 => Token::WARNING,
        3 => Token::ACCENT,
        4 => Token::ERROR,
        5 => Token::SECONDARY,
        6 => Token::PRIMARY_HOVER,
        7 => Token::SUCCESS_SOFT,
        8 => Token::WARNING_SOFT,
        9 => Token::ACCENT_SOFT,
        10 => Token::ERROR_SOFT,
        _ => Token::SECONDARY_SOFT,
    }
}

pub fn track_accent_bar_token(color_index: u8) -> Token {
    match usize::from(color_index) % TRACK_COLOR_COUNT {
        0 => Token::PRIMARY_HOVER,
        1 => Token::SUCCESS_SOFT,
        2 => Token::WARNING_SOFT,
        3 => Token::ACCENT_SOFT,
        4 => Token::ERROR_SOFT,
        5 => Token::SECONDARY_SOFT,
        6 => Token::PRIMARY,
        7 => Token::SUCCESS,
        8 => Token::WARNING,
        9 => Token::ACCENT,
        10 => Token::ERROR,
        _ => Token::SECONDARY,
    }
}

pub fn track_color_draw(color_index: u8, is_dark: bool) -> Draw2dColor {
    if usize::from(color_index) % TRACK_COLOR_COUNT == usize::from(PAD_CYAN_COLOR_INDEX) {
        if is_dark {
            Draw2dColor::Rgba(PAD_CYAN_DARK_RGBA)
        } else {
            Draw2dColor::Rgba(PAD_CYAN_LIGHT_RGBA)
        }
    } else {
        Draw2dColor::Token(track_color_token(color_index))
    }
}

pub fn track_accent_bar_draw(color_index: u8, is_dark: bool) -> Draw2dColor {
    if usize::from(color_index) % TRACK_COLOR_COUNT == usize::from(PAD_CYAN_COLOR_INDEX) {
        if is_dark {
            Draw2dColor::Rgba(PAD_CYAN_DARK_TOP_RGBA)
        } else {
            Draw2dColor::Rgba(PAD_CYAN_LIGHT_TOP_RGBA)
        }
    } else {
        Draw2dColor::Token(track_accent_bar_token(color_index))
    }
}

pub fn track_color_draw_for_theme(color_index: u8, theme: DawThemeId) -> Draw2dColor {
    tokens_for(theme)
        .track_swatch(usize::from(color_index))
        .fill_draw2d()
}

pub fn track_accent_bar_draw_for_theme(color_index: u8, theme: DawThemeId) -> Draw2dColor {
    tokens_for(theme)
        .track_swatch(usize::from(color_index))
        .accent_bar_draw2d()
}

pub fn track_label_on_fill_for_theme(color_index: u8, theme: DawThemeId) -> Draw2dColor {
    tokens_for(theme)
        .track_swatch(usize::from(color_index))
        .label_draw2d()
}

pub fn track_color_label(color_index: u8) -> &'static str {
    DARK_STUDIO_TOKENS
        .track_swatch(usize::from(color_index))
        .name
}
