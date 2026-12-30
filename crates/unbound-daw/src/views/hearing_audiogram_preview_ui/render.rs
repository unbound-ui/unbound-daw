use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::hearing_audiogram_preview_ui::copy::copy_value;
use crate::views::hearing_audiogram_preview_ui::state::{
    AUDIOGRAM_BAND_LABELS, AUDIOGRAM_UI_BANDS, AudiogramPreviewModeTab,
    HearingAudiogramPreviewState, IntelligibilityLamp,
};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

pub type Draw2dCommandList = Vec<Draw2dCommand>;

pub const MAX_AUDIOGRAM_PREVIEW_UI_PRIMITIVES: usize = 950;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudiogramPreviewRenderReport {
    pub primitive_count: usize,
    pub within_budget: bool,
}

#[derive(Debug, Clone, Copy)]
struct ThemeSemanticTokens {
    surface: Draw2dColor,
    surface_sunken: Draw2dColor,
    surface_raised: Draw2dColor,
    header_bg: Draw2dColor,
    text_primary: Draw2dColor,
    text_secondary: Draw2dColor,
    text_on_primary: Draw2dColor,
    primary: Draw2dColor,
    primary_soft: Draw2dColor,
    accent: Draw2dColor,
    outline: Draw2dColor,
    outline_strong: Draw2dColor,
    grid: Draw2dColor,
    success: Draw2dColor,
    success_soft: Draw2dColor,
    warning: Draw2dColor,
    warning_soft: Draw2dColor,
    error: Draw2dColor,
    none: Draw2dColor,
}

impl ThemeSemanticTokens {
    fn from_theme(theme_id: DawThemeId) -> Self {
        let _tokens = StudioThemeTokens::for_theme(theme_id);
        Self {
            surface: Draw2dColor::Token(Token::SURFACE),
            surface_sunken: Draw2dColor::Token(Token::SURFACE_SUNKEN),
            surface_raised: Draw2dColor::Token(Token::SURFACE_RAISED),
            header_bg: Draw2dColor::Token(Token::HEADER_BG),
            text_primary: Draw2dColor::Token(Token::ON_SURFACE),
            text_secondary: Draw2dColor::Token(Token::SECONDARY),
            text_on_primary: Draw2dColor::Token(Token::ON_PRIMARY),
            primary: Draw2dColor::Token(Token::PRIMARY),
            primary_soft: Draw2dColor::Token(Token::PRIMARY_SOFT),
            accent: Draw2dColor::Token(Token::ACCENT),
            outline: Draw2dColor::Token(Token::OUTLINE),
            outline_strong: Draw2dColor::Token(Token::OUTLINE_STRONG),
            grid: Draw2dColor::Token(Token::GRID),
            success: Draw2dColor::Token(Token::SUCCESS),
            success_soft: Draw2dColor::Token(Token::SUCCESS_SOFT),
            warning: Draw2dColor::Token(Token::WARNING),
            warning_soft: Draw2dColor::Token(Token::WARNING_SOFT),
            error: Draw2dColor::Token(Token::ERROR),
            none: Draw2dColor::Token(Token::NONE),
        }
    }
}

fn sanitize_finite(value: f32, fallback: f32) -> f32 {
    if value.is_finite() { value } else { fallback }
}

fn db_hl_to_y(db_hl: f32, plot: Rect) -> f32 {
    let clamped = sanitize_finite(db_hl, 0.0).clamp(-10.0, 120.0);
    let norm = (clamped + 10.0) / 130.0;
    plot.origin.y + norm * plot.size.y
}

fn gain_db_to_ratio(gain_db: f32) -> f32 {
    (sanitize_finite(gain_db, 0.0).clamp(-12.0, 42.0) / 42.0).clamp(0.0, 1.0)
}

fn band_x(index: usize, plot: Rect) -> f32 {
    let pad = 20.0;
    let span = (plot.size.x - pad * 2.0).max(24.0);
    let frac = if AUDIOGRAM_UI_BANDS > 1 {
        index as f32 / (AUDIOGRAM_UI_BANDS - 1) as f32
    } else {
        0.5
    };
    plot.origin.x + pad + frac * span
}

fn push_header(
    cmds: &mut Draw2dCommandList,
    state: &HearingAudiogramPreviewState,
    palette: ThemeSemanticTokens,
    w: f32,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, 46.0),
        radii: [8.0, 8.0, 0.0, 0.0],
        fill: palette.header_bg,
        stroke: palette.outline,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(14.0, 8.0, (w * 0.44).max(160.0), 18.0),
        copy_value("panel_title"),
        13.5,
        palette.text_primary,
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(14.0, 26.0, (w * 0.44).max(160.0), 14.0),
        state.active_profile_name_zh.clone(),
        10.5,
        palette.text_secondary,
    ));

    let tabs = [
        (AudiogramPreviewModeTab::Bypass, copy_value("mode_bypass")),
        (
            AudiogramPreviewModeTab::SimulateLoss,
            copy_value("mode_simulate"),
        ),
        (
            AudiogramPreviewModeTab::ApplyCompensation,
            copy_value("mode_compensate"),
        ),
    ];
    let tab_w = 82.0;
    let tab_gap = 6.0;
    let tabs_total_w = tab_w * 3.0 + tab_gap * 2.0;
    let tab_start_x = (w - tabs_total_w - 14.0).max(200.0);
    let mut i = 0usize;
    while i < tabs.len() {
        let (mode, label) = tabs[i];
        let active = state.mode_tab == mode;
        let tx = tab_start_x + i as f32 * (tab_w + tab_gap);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(tx, 10.0, tab_w, 26.0),
            radii: [5.0; 4],
            fill: if active {
                palette.primary
            } else {
                palette.surface_raised
            },
            stroke: if active {
                palette.primary
            } else {
                palette.outline
            },
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(tx + 6.0, 16.0, tab_w - 12.0, 14.0),
            label,
            10.5,
            if active {
                palette.text_on_primary
            } else {
                palette.text_primary
            },
        ));
        i += 1;
    }
}

fn push_audiogram_panel(
    cmds: &mut Draw2dCommandList,
    state: &HearingAudiogramPreviewState,
    palette: ThemeSemanticTokens,
    panel: Rect,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: panel,
        radii: [8.0; 4],
        fill: palette.surface_raised,
        stroke: palette.outline,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(panel.origin.x + 14.0, panel.origin.y + 18.0),
        end: Vec2::new(panel.origin.x + 28.0, panel.origin.y + 18.0),
        color: palette.primary,
        width: 2.2,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(panel.origin.x + 34.0, panel.origin.y + 11.0, 72.0, 14.0),
        copy_value("ear_left"),
        10.5,
        palette.text_secondary,
    ));
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(panel.origin.x + 114.0, panel.origin.y + 18.0),
        end: Vec2::new(panel.origin.x + 128.0, panel.origin.y + 18.0),
        color: palette.accent,
        width: 2.2,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(panel.origin.x + 134.0, panel.origin.y + 11.0, 72.0, 14.0),
        copy_value("ear_right"),
        10.5,
        palette.text_secondary,
    ));

    let plot = Rect::new(
        panel.origin.x + 42.0,
        panel.origin.y + 34.0,
        (panel.size.x - 56.0).max(160.0),
        (panel.size.y - 60.0).max(100.0),
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: plot,
        radii: [4.0; 4],
        fill: palette.surface_sunken,
        stroke: palette.outline_strong,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let db_ticks: [(f32, &str); 6] = [
        (0.0, "0"),
        (20.0, "20"),
        (40.0, "40"),
        (60.0, "60"),
        (80.0, "80"),
        (100.0, "100"),
    ];
    let mut t = 0usize;
    while t < db_ticks.len() {
        let (db, label) = db_ticks[t];
        let y = db_hl_to_y(db, plot);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(plot.origin.x + 1.0, y),
            end: Vec2::new(plot.origin.x + plot.size.x - 1.0, y),
            color: palette.grid,
            width: 0.8,
            opacity: 0.75,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(panel.origin.x + 6.0, y - 6.0, 32.0, 12.0),
            label,
            9.0,
            palette.text_secondary,
        ));
        t += 1;
    }

    let mut b = 0usize;
    while b < AUDIOGRAM_UI_BANDS {
        let x = band_x(b, plot);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, plot.origin.y + 1.0),
            end: Vec2::new(x, plot.origin.y + plot.size.y - 1.0),
            color: palette.grid,
            width: 0.6,
            opacity: 0.55,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(x - 16.0, plot.origin.y + plot.size.y + 5.0, 32.0, 12.0),
            AUDIOGRAM_BAND_LABELS[b],
            9.0,
            palette.text_secondary,
        ));
        b += 1;
    }

    let mut seg = 0usize;
    while seg + 1 < AUDIOGRAM_UI_BANDS {
        let lx0 = band_x(seg, plot);
        let ly0 = db_hl_to_y(state.left_thresholds_db_hl[seg], plot);
        let lx1 = band_x(seg + 1, plot);
        let ly1 = db_hl_to_y(state.left_thresholds_db_hl[seg + 1], plot);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(lx0, ly0),
            end: Vec2::new(lx1, ly1),
            color: palette.primary,
            width: 2.0,
            opacity: 1.0,
        });

        let ry0 = db_hl_to_y(state.right_thresholds_db_hl[seg], plot);
        let ry1 = db_hl_to_y(state.right_thresholds_db_hl[seg + 1], plot);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(lx0, ry0),
            end: Vec2::new(lx1, ry1),
            color: palette.accent,
            width: 2.0,
            opacity: 1.0,
        });
        seg += 1;
    }

    let mut p = 0usize;
    while p < AUDIOGRAM_UI_BANDS {
        let x = band_x(p, plot);
        let ly = db_hl_to_y(state.left_thresholds_db_hl[p], plot);
        let ry = db_hl_to_y(state.right_thresholds_db_hl[p], plot);
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(x, ly),
            radius: 3.8,
            fill: palette.primary,
            stroke: palette.surface_sunken,
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(x, ry),
            radius: 3.8,
            fill: palette.accent,
            stroke: palette.surface_sunken,
            stroke_width: 1.0,
            opacity: 1.0,
        });
        p += 1;
    }
}

fn push_wdrc_panel(
    cmds: &mut Draw2dCommandList,
    state: &HearingAudiogramPreviewState,
    palette: ThemeSemanticTokens,
    panel: Rect,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: panel,
        radii: [8.0; 4],
        fill: palette.surface_raised,
        stroke: palette.outline,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(panel.origin.x + 14.0, panel.origin.y + 10.0, 180.0, 16.0),
        copy_value("section_wdrc"),
        11.5,
        palette.text_primary,
    ));

    let chart = Rect::new(
        panel.origin.x + 14.0,
        panel.origin.y + 32.0,
        (panel.size.x - 28.0).max(160.0),
        (panel.size.y - 58.0).max(60.0),
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: chart,
        radii: [4.0; 4],
        fill: palette.surface_sunken,
        stroke: palette.outline,
        stroke_width: 0.8,
        opacity: 1.0,
    });

    let group_w = chart.size.x / AUDIOGRAM_UI_BANDS as f32;
    let bar_w = (group_w * 0.30).clamp(6.0, 24.0);
    let inner_gap = 3.0;
    let max_bar_h = (chart.size.y - 12.0).max(16.0);

    let mut b = 0usize;
    while b < AUDIOGRAM_UI_BANDS {
        let gx = chart.origin.x + b as f32 * group_w;
        let center_x = gx + group_w * 0.5;
        let l_ratio = gain_db_to_ratio(state.left_wdrc_gain_db[b]);
        let r_ratio = gain_db_to_ratio(state.right_wdrc_gain_db[b]);
        let l_h = (l_ratio * max_bar_h).max(2.0);
        let r_h = (r_ratio * max_bar_h).max(2.0);
        let base_y = chart.origin.y + chart.size.y - 4.0;

        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(center_x - bar_w - inner_gap * 0.5, base_y - l_h, bar_w, l_h),
            fill: palette.primary,
            stroke: palette.none,
            stroke_width: 0.0,
            opacity: 0.92,
        });
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(center_x + inner_gap * 0.5, base_y - r_h, bar_w, r_h),
            fill: palette.accent,
            stroke: palette.none,
            stroke_width: 0.0,
            opacity: 0.92,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                gx + 2.0,
                chart.origin.y + chart.size.y + 4.0,
                group_w - 4.0,
                12.0,
            ),
            AUDIOGRAM_BAND_LABELS[b],
            9.0,
            palette.text_secondary,
        ));
        b += 1;
    }
}

fn push_intelligibility_panel(
    cmds: &mut Draw2dCommandList,
    state: &HearingAudiogramPreviewState,
    palette: ThemeSemanticTokens,
    panel: Rect,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: panel,
        radii: [8.0; 4],
        fill: palette.surface_raised,
        stroke: palette.outline,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            panel.origin.x + 14.0,
            panel.origin.y + 10.0,
            panel.size.x - 28.0,
            16.0,
        ),
        copy_value("section_intelligibility"),
        11.5,
        palette.text_primary,
    ));

    let (lamp_fill, lamp_bg, lamp_text) = match state.intelligibility_lamp {
        IntelligibilityLamp::Pass => (
            palette.success,
            palette.success_soft,
            copy_value("badge_pass"),
        ),
        IntelligibilityLamp::Warning => (
            palette.warning,
            palette.warning_soft,
            copy_value("badge_warn"),
        ),
        IntelligibilityLamp::Fail => (
            palette.error,
            palette.warning_soft,
            copy_value("badge_fail"),
        ),
    };

    let badge_rect = Rect::new(
        panel.origin.x + 14.0,
        panel.origin.y + 34.0,
        (panel.size.x - 28.0).max(120.0),
        30.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: badge_rect,
        radii: [6.0; 4],
        fill: lamp_bg,
        stroke: lamp_fill,
        stroke_width: 1.2,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(badge_rect.origin.x + 16.0, badge_rect.origin.y + 15.0),
        radius: 5.5,
        fill: lamp_fill,
        stroke: palette.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            badge_rect.origin.x + 28.0,
            badge_rect.origin.y + 8.0,
            badge_rect.size.x - 36.0,
            14.0,
        ),
        lamp_text,
        11.0,
        palette.text_primary,
    ));

    let snr_val = format!("{:.1} dB", sanitize_finite(state.dialogue_snr_db, 0.0));
    let sti_val = format!("{:.2}", sanitize_finite(state.estimated_sti, 0.0));
    let duck_val = format!("{:.1} dB", sanitize_finite(state.applied_ducking_db, 0.0));

    let metrics: [(&str, &str, f32); 3] = [
        (
            copy_value("label_snr"),
            snr_val.as_str(),
            (sanitize_finite(state.dialogue_snr_db, 0.0) / 24.0).clamp(0.0, 1.0),
        ),
        (
            copy_value("label_sti"),
            sti_val.as_str(),
            sanitize_finite(state.estimated_sti, 0.0).clamp(0.0, 1.0),
        ),
        (
            copy_value("label_ducking"),
            duck_val.as_str(),
            (sanitize_finite(state.applied_ducking_db, 0.0).abs() / 24.0).clamp(0.0, 1.0),
        ),
    ];

    let mut row_y = panel.origin.y + 78.0;
    let row_w = (panel.size.x - 28.0).max(120.0);
    let mut m = 0usize;
    while m < metrics.len() {
        let (label, val_text, ratio) = metrics[m];
        cmds.push(Draw2dCommand::text(
            Rect::new(panel.origin.x + 14.0, row_y, row_w * 0.60, 14.0),
            label,
            10.0,
            palette.text_secondary,
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                panel.origin.x + 14.0 + row_w * 0.60,
                row_y,
                row_w * 0.40,
                14.0,
            ),
            val_text,
            10.5,
            palette.text_primary,
        ));
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(panel.origin.x + 14.0, row_y + 18.0, row_w, 8.0),
            radii: [4.0; 4],
            fill: palette.surface_sunken,
            stroke: palette.outline,
            stroke_width: 0.6,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                panel.origin.x + 14.0,
                row_y + 18.0,
                (row_w * ratio).max(4.0),
                8.0,
            ),
            radii: [4.0; 4],
            fill: if m == 2 {
                palette.accent
            } else {
                palette.primary
            },
            stroke: palette.none,
            stroke_width: 0.0,
            opacity: 1.0,
        });
        row_y += 42.0;
        m += 1;
    }

    let notch_y = (row_y + 8.0).min(panel.origin.y + panel.size.y - 42.0);
    let notch_rect = Rect::new(panel.origin.x + 14.0, notch_y, row_w, 30.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: notch_rect,
        radii: [6.0; 4],
        fill: if state.tinnitus_notch_enabled {
            palette.primary_soft
        } else {
            palette.surface_sunken
        },
        stroke: if state.tinnitus_notch_enabled {
            palette.primary
        } else {
            palette.outline
        },
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            notch_rect.origin.x + 12.0,
            notch_rect.origin.y + 8.0,
            notch_rect.size.x - 44.0,
            14.0,
        ),
        copy_value("toggle_notch"),
        10.5,
        palette.text_primary,
    ));
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(
            notch_rect.origin.x + notch_rect.size.x - 16.0,
            notch_rect.origin.y + 15.0,
        ),
        radius: 5.5,
        fill: if state.tinnitus_notch_enabled {
            palette.primary
        } else {
            palette.outline_strong
        },
        stroke: palette.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });
}

#[must_use]
pub fn render_hearing_audiogram_preview(
    state: &HearingAudiogramPreviewState,
    theme_id: DawThemeId,
    viewport_w: f32,
    viewport_h: f32,
) -> (Draw2dCommandList, AudiogramPreviewRenderReport) {
    let w = sanitize_finite(viewport_w, 960.0).max(480.0);
    let h = sanitize_finite(viewport_h, 540.0).max(360.0);
    let palette = ThemeSemanticTokens::from_theme(theme_id);
    let mut cmds = Vec::with_capacity(180);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [8.0; 4],
        fill: palette.surface,
        stroke: palette.outline,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    push_header(&mut cmds, state, palette, w);

    let pad = 12.0;
    let body_y = 58.0;
    let body_h = (h - body_y - pad).max(240.0);
    let side_w = (w * 0.28).clamp(210.0, 290.0);
    let main_w = (w - side_w - pad * 3.0).max(240.0);
    let top_h = (body_h * 0.56).max(140.0);
    let bot_h = (body_h - top_h - pad).max(100.0);

    push_audiogram_panel(
        &mut cmds,
        state,
        palette,
        Rect::new(pad, body_y, main_w, top_h),
    );
    push_wdrc_panel(
        &mut cmds,
        state,
        palette,
        Rect::new(pad, body_y + top_h + pad, main_w, bot_h),
    );
    push_intelligibility_panel(
        &mut cmds,
        state,
        palette,
        Rect::new(pad * 2.0 + main_w, body_y, side_w, body_h),
    );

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
