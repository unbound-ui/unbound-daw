use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::hearing_audiogram_preview_ui::copy::{
    AUDIOGRAM_BAND_LABELS_ZH, lamp_badge_key, lookup_copy, mode_label_key,
};
use crate::views::hearing_audiogram_preview_ui::state::{
    AUDIOGRAM_UI_BANDS, AudiogramPreviewModeTab, HearingAudiogramPreviewState, IntelligibilityLamp,
    sanitize_finite,
};
use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};

pub const MAX_AUDIOGRAM_PREVIEW_UI_PRIMITIVES: usize = 950;
pub type Draw2dCommandList = Vec<Draw2dCommand>;

const MIN_VIEWPORT_W: f32 = 320.0;
const MIN_VIEWPORT_H: f32 = 240.0;
const MAX_VIEWPORT_W: f32 = 7680.0;
const MAX_VIEWPORT_H: f32 = 4320.0;
const HL_MIN_DB: f32 = -10.0;
const HL_MAX_DB: f32 = 120.0;
const WDRC_MAX_GAIN_DB: f32 = 30.0;
const SNR_MIN_DB: f32 = -10.0;
const SNR_MAX_DB: f32 = 30.0;
const DUCKING_MIN_DB: f32 = -24.0;
const DUCKING_MAX_DB: f32 = 0.0;
const HL_GRID_STEPS: [f32; 7] = [0.0, 20.0, 40.0, 60.0, 80.0, 100.0, 120.0];
const MODE_TABS: [AudiogramPreviewModeTab; 3] = [
    AudiogramPreviewModeTab::Bypass,
    AudiogramPreviewModeTab::SimulateLoss,
    AudiogramPreviewModeTab::ApplyCompensation,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudiogramPreviewRenderReport {
    pub primitive_count: usize,
    pub within_budget: bool,
}

#[derive(Debug, Clone, Copy)]
struct ThemeTokenPalette {
    surface: Draw2dColor,
    surface_raised: Draw2dColor,
    surface_sunken: Draw2dColor,
    border_subtle: Draw2dColor,
    border_strong: Draw2dColor,
    grid: Draw2dColor,
    divider: Draw2dColor,
    text_primary: Draw2dColor,
    text_secondary: Draw2dColor,
    left_ear: Draw2dColor,
    right_ear: Draw2dColor,
    primary: Draw2dColor,
    primary_soft: Draw2dColor,
    accent: Draw2dColor,
    accent_soft: Draw2dColor,
    success: Draw2dColor,
    success_soft: Draw2dColor,
    warning: Draw2dColor,
    warning_soft: Draw2dColor,
    error: Draw2dColor,
    error_soft: Draw2dColor,
    transparent: Draw2dColor,
    border_width: f32,
}

impl ThemeTokenPalette {
    fn from_tokens(tokens: &'static StudioThemeTokens) -> Self {
        let is_high_contrast = tokens.id == DawThemeId::HighContrast;
        let _ = tokens.resolve_token(Token::SURFACE);
        let _ = tokens.resolve_token(Token::TEXT_PRIMARY);
        Self {
            surface: Draw2dColor::Token(Token::SURFACE),
            surface_raised: Draw2dColor::Token(Token::SURFACE_RAISED),
            surface_sunken: Draw2dColor::Token(Token::SURFACE_SUNKEN),
            border_subtle: Draw2dColor::Token(if is_high_contrast {
                Token::OUTLINE_STRONG
            } else {
                Token::CARD_BORDER
            }),
            border_strong: Draw2dColor::Token(Token::OUTLINE_STRONG),
            grid: Draw2dColor::Token(Token::GRID),
            divider: Draw2dColor::Token(Token::DIVIDER),
            text_primary: Draw2dColor::Token(Token::TEXT_PRIMARY),
            text_secondary: Draw2dColor::Token(Token::TEXT_SECONDARY),
            left_ear: Draw2dColor::Token(Token::PRIMARY),
            right_ear: Draw2dColor::Token(Token::WARNING),
            primary: Draw2dColor::Token(Token::PRIMARY),
            primary_soft: Draw2dColor::Token(Token::PRIMARY_SOFT),
            accent: Draw2dColor::Token(Token::ACCENT),
            accent_soft: Draw2dColor::Token(Token::ACCENT_SOFT),
            success: Draw2dColor::Token(Token::SUCCESS),
            success_soft: Draw2dColor::Token(Token::SUCCESS_SOFT),
            warning: Draw2dColor::Token(Token::WARNING),
            warning_soft: Draw2dColor::Token(Token::WARNING_SOFT),
            error: Draw2dColor::Token(Token::ERROR),
            error_soft: Draw2dColor::Token(Token::ERROR_SOFT),
            transparent: Draw2dColor::Token(Token::NONE),
            border_width: if is_high_contrast { 2.0 } else { 1.0 },
        }
    }

    const fn lamp_colors(&self, lamp: IntelligibilityLamp) -> (Draw2dColor, Draw2dColor) {
        match lamp {
            IntelligibilityLamp::Pass => (self.success, self.success_soft),
            IntelligibilityLamp::Warning => (self.warning, self.warning_soft),
            IntelligibilityLamp::Fail => (self.error, self.error_soft),
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct PanelLayout {
    root: Rect,
    header: Rect,
    audiogram_card: Rect,
    audiogram_plot: Rect,
    wdrc_card: Rect,
    wdrc_plot: Rect,
    intel_card: Rect,
}

fn compute_layout(viewport_w: f32, viewport_h: f32) -> PanelLayout {
    let w = sanitize_finite(viewport_w, 1280.0).clamp(MIN_VIEWPORT_W, MAX_VIEWPORT_W);
    let h = sanitize_finite(viewport_h, 720.0).clamp(MIN_VIEWPORT_H, MAX_VIEWPORT_H);
    let pad = (w * 0.015).clamp(8.0, 20.0);
    let gap = (h * 0.015).clamp(8.0, 14.0);
    let root = Rect::new(0.0, 0.0, w, h);
    let inner_w = (w - pad * 2.0).max(120.0);
    let header_h = (h * 0.11).clamp(46.0, 68.0);
    let header = Rect::new(pad, pad, inner_w, header_h);
    let body_y = header.origin.y + header.size.y + gap;
    let body_h = (h - body_y - pad).max(120.0);
    let audio_h = (body_h * 0.56).max(72.0);
    let audiogram_card = Rect::new(pad, body_y, inner_w, audio_h);
    let plot_left = audiogram_card.origin.x + 54.0;
    let plot_right = (audiogram_card.origin.x + audiogram_card.size.x - 20.0).max(plot_left + 40.0);
    let plot_top = audiogram_card.origin.y + 34.0;
    let plot_bottom = (audiogram_card.origin.y + audiogram_card.size.y - 26.0).max(plot_top + 32.0);
    let audiogram_plot = Rect::new(
        plot_left,
        plot_top,
        plot_right - plot_left,
        plot_bottom - plot_top,
    );
    let lower_y = audiogram_card.origin.y + audiogram_card.size.y + gap;
    let lower_h = (h - lower_y - pad).max(56.0);
    let wdrc_w = ((inner_w - gap) * 0.58).max(96.0);
    let wdrc_card = Rect::new(pad, lower_y, wdrc_w, lower_h);
    let wdrc_plot = Rect::new(
        wdrc_card.origin.x + 16.0,
        wdrc_card.origin.y + 30.0,
        (wdrc_card.size.x - 32.0).max(60.0),
        (wdrc_card.size.y - 52.0).max(20.0),
    );
    let intel_x = wdrc_card.origin.x + wdrc_card.size.x + gap;
    let intel_w = (w - pad - intel_x).max(80.0);
    let intel_card = Rect::new(intel_x, lower_y, intel_w, lower_h);
    PanelLayout {
        root,
        header,
        audiogram_card,
        audiogram_plot,
        wdrc_card,
        wdrc_plot,
        intel_card,
    }
}

#[must_use]
pub fn render_hearing_audiogram_preview(
    state: &HearingAudiogramPreviewState,
    theme_id: DawThemeId,
    viewport_w: f32,
    viewport_h: f32,
) -> (Draw2dCommandList, AudiogramPreviewRenderReport) {
    let tokens = StudioThemeTokens::for_theme(theme_id);
    let palette = ThemeTokenPalette::from_tokens(tokens);
    let layout = compute_layout(viewport_w, viewport_h);
    let mut cmds = Vec::with_capacity(140);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.root,
        radii: [8.0; 4],
        fill: palette.surface,
        stroke: palette.border_subtle,
        stroke_width: palette.border_width,
        opacity: 1.0,
    });

    push_header(&mut cmds, state, &layout, &palette);
    push_audiogram_card(&mut cmds, state, &layout, &palette);
    push_wdrc_card(&mut cmds, state, &layout, &palette);
    push_intelligibility_card(&mut cmds, state, &layout, &palette);

    let primitive_count = cmds.len();
    let within_budget = primitive_count <= MAX_AUDIOGRAM_PREVIEW_UI_PRIMITIVES;
    (
        cmds,
        AudiogramPreviewRenderReport {
            primitive_count,
            within_budget,
        },
    )
}

fn push_header(
    cmds: &mut Draw2dCommandList,
    state: &HearingAudiogramPreviewState,
    layout: &PanelLayout,
    palette: &ThemeTokenPalette,
) {
    let h = layout.header;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: h,
        radii: [6.0; 4],
        fill: palette.surface_raised,
        stroke: palette.border_subtle,
        stroke_width: palette.border_width,
        opacity: 1.0,
    });

    let title_w = (h.size.x * 0.30).max(120.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(h.origin.x + 12.0, h.origin.y + 8.0, title_w, 20.0),
        lookup_copy("panel_title"),
        14.0,
        palette.text_primary,
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(h.origin.x + 12.0, h.origin.y + 28.0, title_w, 16.0),
        state.active_profile_name_zh.as_str(),
        11.0,
        palette.text_secondary,
    ));

    let tab_area_x = h.origin.x + title_w + 16.0;
    let tab_w = ((h.size.x * 0.28) / 3.0).clamp(54.0, 96.0);
    let tab_h = (h.size.y - 16.0).clamp(24.0, 34.0);
    let tab_y = h.origin.y + (h.size.y - tab_h) * 0.5;
    for (idx, mode) in MODE_TABS.iter().enumerate() {
        let active = *mode == state.mode_tab;
        let rect = Rect::new(tab_area_x + idx as f32 * (tab_w + 6.0), tab_y, tab_w, tab_h);
        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [5.0; 4],
            fill: if active {
                palette.primary_soft
            } else {
                palette.surface_sunken
            },
            stroke: if active {
                palette.primary
            } else {
                palette.border_subtle
            },
            stroke_width: if active {
                palette.border_width + 0.5
            } else {
                palette.border_width
            },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 6.0,
                rect.origin.y,
                rect.size.x - 12.0,
                rect.size.y,
            ),
            lookup_copy(mode_label_key(*mode)),
            11.0,
            if active {
                palette.primary
            } else {
                palette.text_secondary
            },
        ));
    }

    let badge_w = (h.size.x * 0.14).clamp(76.0, 120.0);
    let badge_rect = Rect::new(
        h.origin.x + h.size.x - badge_w - 10.0,
        tab_y,
        badge_w,
        tab_h,
    );
    let (lamp_fg, lamp_bg) = palette.lamp_colors(state.intelligibility_lamp);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: badge_rect,
        radii: [5.0; 4],
        fill: lamp_bg,
        stroke: lamp_fg,
        stroke_width: palette.border_width,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            badge_rect.origin.x + 8.0,
            badge_rect.origin.y,
            badge_rect.size.x - 16.0,
            badge_rect.size.y,
        ),
        lookup_copy(lamp_badge_key(state.intelligibility_lamp)),
        11.0,
        lamp_fg,
    ));

    let notch_w = (h.size.x * 0.14).clamp(76.0, 120.0);
    let notch_rect = Rect::new(badge_rect.origin.x - notch_w - 8.0, tab_y, notch_w, tab_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: notch_rect,
        radii: [5.0; 4],
        fill: if state.tinnitus_notch_enabled {
            palette.accent_soft
        } else {
            palette.surface_sunken
        },
        stroke: if state.tinnitus_notch_enabled {
            palette.accent
        } else {
            palette.border_subtle
        },
        stroke_width: palette.border_width,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            notch_rect.origin.x + 6.0,
            notch_rect.origin.y,
            notch_rect.size.x - 12.0,
            notch_rect.size.y,
        ),
        lookup_copy("toggle_notch"),
        10.5,
        if state.tinnitus_notch_enabled {
            palette.accent
        } else {
            palette.text_secondary
        },
    ));
}

fn push_audiogram_card(
    cmds: &mut Draw2dCommandList,
    state: &HearingAudiogramPreviewState,
    layout: &PanelLayout,
    palette: &ThemeTokenPalette,
) {
    let card = layout.audiogram_card;
    let plot = layout.audiogram_plot;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: card,
        radii: [6.0; 4],
        fill: palette.surface_raised,
        stroke: palette.border_subtle,
        stroke_width: palette.border_width,
        opacity: 1.0,
    });

    let legend_y = card.origin.y + 8.0;
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(card.origin.x + 18.0, legend_y + 9.0),
        radius: 4.5,
        fill: palette.left_ear,
        stroke: palette.transparent,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(card.origin.x + 28.0, legend_y, 72.0, 18.0),
        lookup_copy("ear_left"),
        11.0,
        palette.text_primary,
    ));
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(card.origin.x + 112.0, legend_y + 9.0),
        radius: 4.5,
        fill: palette.right_ear,
        stroke: palette.transparent,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(card.origin.x + 122.0, legend_y, 72.0, 18.0),
        lookup_copy("ear_right"),
        11.0,
        palette.text_primary,
    ));

    cmds.push(Draw2dCommand::Rect {
        rect: plot,
        fill: palette.surface_sunken,
        stroke: palette.border_subtle,
        stroke_width: palette.border_width,
        opacity: 1.0,
    });

    for &hl in &HL_GRID_STEPS {
        let y = db_hl_to_y(hl, plot);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(plot.origin.x, y),
            end: Vec2::new(plot.origin.x + plot.size.x, y),
            color: if (hl - 0.0).abs() < f32::EPSILON {
                palette.border_strong
            } else {
                palette.grid
            },
            width: 1.0,
            opacity: 0.85,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(plot.origin.x - 44.0, y - 8.0, 38.0, 16.0),
            format!("{hl:.0}"),
            9.5,
            palette.text_secondary,
        ));
    }

    if state.tinnitus_notch_enabled {
        let x0 = band_index_to_x(4, plot);
        let x1 = band_index_to_x(6, plot);
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(x0, plot.origin.y, (x1 - x0).max(8.0), plot.size.y),
            fill: palette.accent_soft,
            stroke: palette.accent,
            stroke_width: 1.0,
            opacity: 0.35,
        });
    }

    for (idx, label) in AUDIOGRAM_BAND_LABELS_ZH.iter().enumerate() {
        let x = band_index_to_x(idx, plot);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, plot.origin.y),
            end: Vec2::new(x, plot.origin.y + plot.size.y),
            color: palette.grid,
            width: 1.0,
            opacity: 0.65,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(x - 22.0, plot.origin.y + plot.size.y + 4.0, 44.0, 16.0),
            *label,
            9.5,
            palette.text_secondary,
        ));
    }

    let gain_scale = match state.mode_tab {
        AudiogramPreviewModeTab::Bypass => 0.0,
        AudiogramPreviewModeTab::SimulateLoss => -0.35,
        AudiogramPreviewModeTab::ApplyCompensation => 0.75,
    };

    let mut left_pts = Vec::with_capacity(AUDIOGRAM_UI_BANDS);
    let mut right_pts = Vec::with_capacity(AUDIOGRAM_UI_BANDS);
    for idx in 0..AUDIOGRAM_UI_BANDS {
        let x = band_index_to_x(idx, plot);
        let l_base = sanitize_finite(state.left_thresholds_db_hl[idx], 20.0);
        let l_gain = sanitize_finite(state.left_wdrc_gain_db[idx], 0.0);
        let r_base = sanitize_finite(state.right_thresholds_db_hl[idx], 20.0);
        let r_gain = sanitize_finite(state.right_wdrc_gain_db[idx], 0.0);
        let l_y = db_hl_to_y(l_base - l_gain * gain_scale, plot);
        let r_y = db_hl_to_y(r_base - r_gain * gain_scale, plot);
        left_pts.push(Vec2::new(x, l_y));
        right_pts.push(Vec2::new(x, r_y));
    }

    cmds.push(Draw2dCommand::Polyline {
        points: left_pts.clone(),
        color: palette.left_ear,
        width: 2.2,
        closed: false,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Polyline {
        points: right_pts.clone(),
        color: palette.right_ear,
        width: 2.2,
        closed: false,
        opacity: 1.0,
    });

    for pt in left_pts {
        cmds.push(Draw2dCommand::Circle {
            center: pt,
            radius: 4.5,
            fill: palette.left_ear,
            stroke: palette.surface,
            stroke_width: 1.2,
            opacity: 1.0,
        });
    }
    for pt in right_pts {
        cmds.push(Draw2dCommand::Circle {
            center: pt,
            radius: 4.5,
            fill: palette.right_ear,
            stroke: palette.surface,
            stroke_width: 1.2,
            opacity: 1.0,
        });
    }
}

fn push_wdrc_card(
    cmds: &mut Draw2dCommandList,
    state: &HearingAudiogramPreviewState,
    layout: &PanelLayout,
    palette: &ThemeTokenPalette,
) {
    let card = layout.wdrc_card;
    let plot = layout.wdrc_plot;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: card,
        radii: [6.0; 4],
        fill: palette.surface_raised,
        stroke: palette.border_subtle,
        stroke_width: palette.border_width,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(card.origin.x + 12.0, card.origin.y + 8.0, 180.0, 18.0),
        lookup_copy("section_wdrc"),
        12.0,
        palette.text_primary,
    ));

    let base_y = plot.origin.y + plot.size.y;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(plot.origin.x, base_y),
        end: Vec2::new(plot.origin.x + plot.size.x, base_y),
        color: palette.divider,
        width: 1.0,
        opacity: 1.0,
    });

    let active_scale = match state.mode_tab {
        AudiogramPreviewModeTab::Bypass => 0.15,
        AudiogramPreviewModeTab::SimulateLoss => 0.45,
        AudiogramPreviewModeTab::ApplyCompensation => 1.0,
    };
    let slot_w = plot.size.x / AUDIOGRAM_UI_BANDS as f32;
    let bar_w = (slot_w * 0.30).clamp(4.0, 18.0);
    for idx in 0..AUDIOGRAM_UI_BANDS {
        let slot_x = plot.origin.x + idx as f32 * slot_w;
        let center_x = slot_x + slot_w * 0.5;
        let l_norm = (sanitize_finite(state.left_wdrc_gain_db[idx], 0.0) * active_scale
            / WDRC_MAX_GAIN_DB)
            .clamp(0.0, 1.0);
        let r_norm = (sanitize_finite(state.right_wdrc_gain_db[idx], 0.0) * active_scale
            / WDRC_MAX_GAIN_DB)
            .clamp(0.0, 1.0);
        let l_h = (l_norm * plot.size.y).max(2.0);
        let r_h = (r_norm * plot.size.y).max(2.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(center_x - bar_w - 1.5, base_y - l_h, bar_w, l_h),
            radii: [2.0; 4],
            fill: palette.left_ear,
            stroke: palette.transparent,
            stroke_width: 0.0,
            opacity: 0.92,
        });
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(center_x + 1.5, base_y - r_h, bar_w, r_h),
            radii: [2.0; 4],
            fill: palette.right_ear,
            stroke: palette.transparent,
            stroke_width: 0.0,
            opacity: 0.92,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(slot_x, base_y + 3.0, slot_w, 15.0),
            AUDIOGRAM_BAND_LABELS_ZH[idx],
            9.0,
            palette.text_secondary,
        ));
    }
}

fn push_intelligibility_card(
    cmds: &mut Draw2dCommandList,
    state: &HearingAudiogramPreviewState,
    layout: &PanelLayout,
    palette: &ThemeTokenPalette,
) {
    let card = layout.intel_card;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: card,
        radii: [6.0; 4],
        fill: palette.surface_raised,
        stroke: palette.border_subtle,
        stroke_width: palette.border_width,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            card.origin.x + 12.0,
            card.origin.y + 8.0,
            card.size.x - 44.0,
            18.0,
        ),
        lookup_copy("section_intelligibility"),
        12.0,
        palette.text_primary,
    ));

    let (lamp_fg, lamp_bg) = palette.lamp_colors(state.intelligibility_lamp);
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(card.origin.x + card.size.x - 20.0, card.origin.y + 17.0),
        radius: 6.0,
        fill: lamp_fg,
        stroke: lamp_bg,
        stroke_width: 2.0,
        opacity: 1.0,
    });

    let snr = sanitize_finite(state.dialogue_snr_db, 0.0);
    let sti = sanitize_finite(state.estimated_sti, 0.0).clamp(0.0, 1.0);
    let duck = sanitize_finite(state.applied_ducking_db, 0.0).clamp(DUCKING_MIN_DB, DUCKING_MAX_DB);
    let snr_norm = ((snr - SNR_MIN_DB) / (SNR_MAX_DB - SNR_MIN_DB)).clamp(0.0, 1.0);
    let duck_norm = ((duck.abs()) / DUCKING_MIN_DB.abs()).clamp(0.0, 1.0);

    let rows: [(&str, String, f32, Draw2dColor); 3] = [
        (
            lookup_copy("label_snr"),
            format!("{snr:.1}"),
            snr_norm,
            lamp_fg,
        ),
        (
            lookup_copy("label_sti"),
            format!("{sti:.2}"),
            sti,
            palette.primary,
        ),
        (
            lookup_copy("label_ducking"),
            format!("{duck:.1}"),
            duck_norm,
            palette.accent,
        ),
    ];

    let inner_x = card.origin.x + 12.0;
    let inner_w = (card.size.x - 24.0).max(48.0);
    let start_y = card.origin.y + 34.0;
    let row_step = ((card.size.y - 42.0) / 3.0).clamp(24.0, 48.0);
    for (idx, (label, value_text, norm, fill)) in rows.iter().enumerate() {
        let y = start_y + idx as f32 * row_step;
        cmds.push(Draw2dCommand::text(
            Rect::new(inner_x, y, inner_w * 0.65, 16.0),
            *label,
            10.5,
            palette.text_secondary,
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(inner_x + inner_w * 0.68, y, inner_w * 0.32, 16.0),
            value_text.as_str(),
            10.5,
            palette.text_primary,
        ));
        let bar_rect = Rect::new(inner_x, y + 18.0, inner_w, 6.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: bar_rect,
            radii: [3.0; 4],
            fill: palette.surface_sunken,
            stroke: palette.transparent,
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                bar_rect.origin.x,
                bar_rect.origin.y,
                (bar_rect.size.x * *norm).max(2.0),
                bar_rect.size.y,
            ),
            radii: [3.0; 4],
            fill: *fill,
            stroke: palette.transparent,
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }
}

fn band_index_to_x(index: usize, plot: Rect) -> f32 {
    let denom = (AUDIOGRAM_UI_BANDS - 1) as f32;
    let pad_x = (plot.size.x * 0.04).clamp(6.0, 20.0);
    let usable_w = (plot.size.x - pad_x * 2.0).max(16.0);
    plot.origin.x + pad_x + (index as f32 / denom) * usable_w
}

fn db_hl_to_y(db_hl: f32, plot: Rect) -> f32 {
    let clamped = sanitize_finite(db_hl, 20.0).clamp(HL_MIN_DB, HL_MAX_DB);
    let norm = (clamped - HL_MIN_DB) / (HL_MAX_DB - HL_MIN_DB);
    plot.origin.y + norm * plot.size.y
}
