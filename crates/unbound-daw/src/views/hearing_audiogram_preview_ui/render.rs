use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};

use super::copy::{
    BAND_FREQ_LABELS, COPY_GAIN_LEFT_LABEL, COPY_GAIN_RIGHT_LABEL, COPY_NOTCH_OFF, COPY_NOTCH_ON,
    COPY_PROFILE_PREFIX, COPY_THEME_PREFIX, COPY_UNIT_DB, COPY_UNIT_DB_HL, copy_value,
};
use super::{
    AUDIOGRAM_UI_BANDS, AudiogramPreviewModeTab, AudiogramPreviewRenderReport, Draw2dCommandList,
    HearingAudiogramPreviewState, IntelligibilityLamp, MAX_AUDIOGRAM_PREVIEW_UI_PRIMITIVES,
};

const MIN_THRESHOLD_DB_HL: f32 = -10.0;
const MAX_THRESHOLD_DB_HL: f32 = 120.0;
const MAX_WDRC_GAIN_DB: f32 = 40.0;
const GRID_DB_TICKS: [f32; 5] = [0.0, 30.0, 60.0, 90.0, 120.0];

struct SemanticTokenScheme {
    root_bg: Draw2dColor,
    header_bg: Draw2dColor,
    card_bg: Draw2dColor,
    plot_bg: Draw2dColor,
    border: Draw2dColor,
    divider: Draw2dColor,
    grid: Draw2dColor,
    text_primary: Draw2dColor,
    text_secondary: Draw2dColor,
    tab_active_bg: Draw2dColor,
    tab_inactive_bg: Draw2dColor,
    tab_active_text: Draw2dColor,
    left_ear_color: Draw2dColor,
    right_ear_color: Draw2dColor,
    lamp_pass_bg: Draw2dColor,
    lamp_pass_fg: Draw2dColor,
    lamp_warn_bg: Draw2dColor,
    lamp_warn_fg: Draw2dColor,
    lamp_fail_bg: Draw2dColor,
    lamp_fail_fg: Draw2dColor,
    notch_on_bg: Draw2dColor,
    notch_off_bg: Draw2dColor,
    none: Draw2dColor,
}

fn token_scheme_for_theme(theme_id: DawThemeId) -> SemanticTokenScheme {
    let theme_tokens = StudioThemeTokens::for_theme(theme_id);
    let use_strong_border = theme_tokens.id.is_high_contrast();
    let is_light = !theme_tokens.id.is_dark();

    let border = if use_strong_border {
        Draw2dColor::Token(Token::OUTLINE_STRONG)
    } else {
        Draw2dColor::Token(Token::CARD_BORDER)
    };
    let root_bg = if is_light {
        Draw2dColor::Token(Token::SURFACE)
    } else {
        Draw2dColor::Token(Token::SURFACE_SUNKEN)
    };
    let plot_bg = if is_light {
        Draw2dColor::Token(Token::SURFACE_RAISED)
    } else {
        Draw2dColor::Token(Token::SURFACE)
    };
    let grid = if use_strong_border {
        Draw2dColor::Token(Token::OUTLINE)
    } else {
        Draw2dColor::Token(Token::GRID)
    };

    SemanticTokenScheme {
        root_bg,
        header_bg: Draw2dColor::Token(Token::HEADER_BG),
        card_bg: Draw2dColor::Token(Token::SURFACE_RAISED),
        plot_bg,
        border,
        divider: Draw2dColor::Token(Token::DIVIDER),
        grid,
        text_primary: Draw2dColor::Token(Token::TEXT_PRIMARY),
        text_secondary: Draw2dColor::Token(Token::TEXT_SECONDARY),
        tab_active_bg: Draw2dColor::Token(Token::PRIMARY_SOFT),
        tab_inactive_bg: Draw2dColor::Token(Token::SURFACE_SUNKEN),
        tab_active_text: Draw2dColor::Token(Token::PRIMARY),
        left_ear_color: Draw2dColor::Token(Token::ACCENT),
        right_ear_color: Draw2dColor::Token(Token::SECONDARY),
        lamp_pass_bg: Draw2dColor::Token(Token::SUCCESS_SOFT),
        lamp_pass_fg: Draw2dColor::Token(Token::SUCCESS),
        lamp_warn_bg: Draw2dColor::Token(Token::WARNING_SOFT),
        lamp_warn_fg: Draw2dColor::Token(Token::WARNING),
        lamp_fail_bg: Draw2dColor::Token(Token::ERROR_SOFT),
        lamp_fail_fg: Draw2dColor::Token(Token::ERROR),
        notch_on_bg: Draw2dColor::Token(Token::ACCENT_SOFT),
        notch_off_bg: Draw2dColor::Token(Token::SURFACE_SUNKEN),
        none: Draw2dColor::Token(Token::NONE),
    }
}

fn safe_viewport_dim(value: f32, fallback: f32) -> f32 {
    if value.is_finite() && value >= 120.0 {
        value
    } else {
        fallback
    }
}

fn safe_clamp(value: f32, min_v: f32, max_v: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min_v, max_v)
    } else {
        min_v
    }
}

fn threshold_to_y(db_hl: f32, plot_y: f32, plot_h: f32) -> f32 {
    let clamped = safe_clamp(db_hl, MIN_THRESHOLD_DB_HL, MAX_THRESHOLD_DB_HL);
    let norm = (clamped - MIN_THRESHOLD_DB_HL) / (MAX_THRESHOLD_DB_HL - MIN_THRESHOLD_DB_HL);
    plot_y + norm * plot_h
}

#[must_use]
pub fn render_hearing_audiogram_preview(
    state: &HearingAudiogramPreviewState,
    theme_id: DawThemeId,
    viewport_w: f32,
    viewport_h: f32,
) -> (Draw2dCommandList, AudiogramPreviewRenderReport) {
    let w = safe_viewport_dim(viewport_w, 1280.0);
    let h = safe_viewport_dim(viewport_h, 720.0);
    let theme_tokens = StudioThemeTokens::for_theme(theme_id);
    let scheme = token_scheme_for_theme(theme_id);
    let mut cmds = Vec::with_capacity(128);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [0.0; 4],
        fill: scheme.root_bg,
        stroke: scheme.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let pad = 16.0;
    let header_h = 56.0;
    let header_rect = Rect::new(pad, pad, (w - pad * 2.0).max(80.0), header_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: header_rect,
        radii: [8.0; 4],
        fill: scheme.header_bg,
        stroke: scheme.border,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            header_rect.origin.x + 14.0,
            header_rect.origin.y + 10.0,
            320.0,
            22.0,
        ),
        copy_value("panel_title"),
        15.0,
        scheme.text_primary,
    ));

    let profile_meta = format!(
        "{}：{} · {}：{}",
        COPY_PROFILE_PREFIX,
        state.active_profile_name_zh,
        COPY_THEME_PREFIX,
        theme_tokens.id.short_name()
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            header_rect.origin.x + 14.0,
            header_rect.origin.y + 33.0,
            460.0,
            16.0,
        ),
        profile_meta,
        11.0,
        scheme.text_secondary,
    ));

    let notch_w = 164.0;
    let notch_rect = Rect::new(
        header_rect.origin.x + header_rect.size.x - notch_w - 12.0,
        header_rect.origin.y + 12.0,
        notch_w,
        32.0,
    );
    let notch_status = if state.tinnitus_notch_enabled {
        COPY_NOTCH_ON
    } else {
        COPY_NOTCH_OFF
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: notch_rect,
        radii: [6.0; 4],
        fill: if state.tinnitus_notch_enabled {
            scheme.notch_on_bg
        } else {
            scheme.notch_off_bg
        },
        stroke: scheme.border,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            notch_rect.origin.x + 10.0,
            notch_rect.origin.y + 8.0,
            notch_w - 20.0,
            16.0,
        ),
        format!("{}：{notch_status}", copy_value("toggle_notch")),
        11.0,
        if state.tinnitus_notch_enabled {
            scheme.left_ear_color
        } else {
            scheme.text_secondary
        },
    ));

    let tab_y = header_rect.origin.y + header_h + 10.0;
    let tab_h = 34.0;
    let tab_gap = 8.0;
    let tab_w = 128.0;
    let tab_entries = [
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
    for (idx, (mode, label)) in tab_entries.iter().enumerate() {
        let active = state.mode_tab == *mode;
        let rect = Rect::new(pad + idx as f32 * (tab_w + tab_gap), tab_y, tab_w, tab_h);
        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [6.0; 4],
            fill: if active {
                scheme.tab_active_bg
            } else {
                scheme.tab_inactive_bg
            },
            stroke: if active {
                scheme.tab_active_text
            } else {
                scheme.border
            },
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(rect.origin.x + 16.0, rect.origin.y + 9.0, tab_w - 32.0, 16.0),
            *label,
            12.0,
            if active {
                scheme.tab_active_text
            } else {
                scheme.text_primary
            },
        ));
    }

    let content_y = tab_y + tab_h + 12.0;
    let content_h = (h - content_y - pad).max(180.0);
    let inner_w = (w - pad * 2.0).max(120.0);
    let side_panel_w = (inner_w * 0.31).clamp(240.0, 380.0);
    let left_col_w = (inner_w - side_panel_w - 12.0).max(120.0);

    let audiogram_h = (content_h * 0.56).max(120.0);
    let wdrc_h = (content_h - audiogram_h - 12.0).max(80.0);

    let audiogram_card = Rect::new(pad, content_y, left_col_w, audiogram_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: audiogram_card,
        radii: [8.0; 4],
        fill: scheme.card_bg,
        stroke: scheme.border,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            audiogram_card.origin.x + 14.0,
            audiogram_card.origin.y + 10.0,
            220.0,
            18.0,
        ),
        format!(
            "{} / {} ({COPY_UNIT_DB_HL})",
            copy_value("ear_left"),
            copy_value("ear_right")
        ),
        12.0,
        scheme.text_primary,
    ));

    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(
            audiogram_card.origin.x + audiogram_card.size.x - 168.0,
            audiogram_card.origin.y + 18.0,
        ),
        radius: 4.5,
        fill: scheme.left_ear_color,
        stroke: scheme.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            audiogram_card.origin.x + audiogram_card.size.x - 158.0,
            audiogram_card.origin.y + 11.0,
            64.0,
            16.0,
        ),
        copy_value("ear_left"),
        10.5,
        scheme.text_secondary,
    ));
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(
            audiogram_card.origin.x + audiogram_card.size.x - 84.0,
            audiogram_card.origin.y + 18.0,
        ),
        radius: 4.5,
        fill: scheme.right_ear_color,
        stroke: scheme.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            audiogram_card.origin.x + audiogram_card.size.x - 74.0,
            audiogram_card.origin.y + 11.0,
            64.0,
            16.0,
        ),
        copy_value("ear_right"),
        10.5,
        scheme.text_secondary,
    ));

    let plot_x = audiogram_card.origin.x + 48.0;
    let plot_y = audiogram_card.origin.y + 36.0;
    let plot_w = (audiogram_card.size.x - 66.0).max(80.0);
    let plot_h = (audiogram_card.size.y - 64.0).max(60.0);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(plot_x, plot_y, plot_w, plot_h),
        radii: [4.0; 4],
        fill: scheme.plot_bg,
        stroke: scheme.divider,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for tick_db in GRID_DB_TICKS {
        let y = threshold_to_y(tick_db, plot_y, plot_h);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(plot_x, y),
            end: Vec2::new(plot_x + plot_w, y),
            color: scheme.grid,
            width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(audiogram_card.origin.x + 8.0, y - 7.0, 36.0, 14.0),
            format!("{tick_db:.0}"),
            10.0,
            scheme.text_secondary,
        ));
    }

    let mut left_points = Vec::with_capacity(AUDIOGRAM_UI_BANDS);
    let mut right_points = Vec::with_capacity(AUDIOGRAM_UI_BANDS);
    let step_x = plot_w / (AUDIOGRAM_UI_BANDS - 1) as f32;
    for (idx, freq_label) in BAND_FREQ_LABELS.iter().enumerate() {
        let x = plot_x + idx as f32 * step_x;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, plot_y),
            end: Vec2::new(x, plot_y + plot_h),
            color: scheme.grid,
            width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(x - 18.0, plot_y + plot_h + 6.0, 42.0, 14.0),
            *freq_label,
            9.5,
            scheme.text_secondary,
        ));
        left_points.push(Vec2::new(
            x,
            threshold_to_y(state.left_thresholds_db_hl[idx], plot_y, plot_h),
        ));
        right_points.push(Vec2::new(
            x,
            threshold_to_y(state.right_thresholds_db_hl[idx], plot_y, plot_h),
        ));
    }

    cmds.push(Draw2dCommand::Polyline {
        points: left_points.clone(),
        color: scheme.left_ear_color,
        width: 2.0,
        closed: false,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Polyline {
        points: right_points.clone(),
        color: scheme.right_ear_color,
        width: 2.0,
        closed: false,
        opacity: 1.0,
    });

    for pt in left_points {
        cmds.push(Draw2dCommand::Circle {
            center: pt,
            radius: 4.0,
            fill: scheme.left_ear_color,
            stroke: scheme.none,
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }
    for pt in right_points {
        cmds.push(Draw2dCommand::Circle {
            center: pt,
            radius: 4.0,
            fill: scheme.right_ear_color,
            stroke: scheme.none,
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }

    let wdrc_card = Rect::new(pad, content_y + audiogram_h + 12.0, left_col_w, wdrc_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: wdrc_card,
        radii: [8.0; 4],
        fill: scheme.card_bg,
        stroke: scheme.border,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            wdrc_card.origin.x + 14.0,
            wdrc_card.origin.y + 10.0,
            260.0,
            18.0,
        ),
        format!(
            "{} ({COPY_GAIN_LEFT_LABEL} / {COPY_GAIN_RIGHT_LABEL}, {COPY_UNIT_DB})",
            copy_value("section_wdrc")
        ),
        12.0,
        scheme.text_primary,
    ));

    let bar_plot_x = wdrc_card.origin.x + 24.0;
    let bar_plot_y = wdrc_card.origin.y + 34.0;
    let bar_plot_w = (wdrc_card.size.x - 48.0).max(80.0);
    let bar_plot_h = (wdrc_card.size.y - 58.0).max(36.0);
    let baseline_y = bar_plot_y + bar_plot_h;

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(bar_plot_x, baseline_y),
        end: Vec2::new(bar_plot_x + bar_plot_w, baseline_y),
        color: scheme.divider,
        width: 1.0,
        opacity: 1.0,
    });

    let group_w = bar_plot_w / AUDIOGRAM_UI_BANDS as f32;
    let single_bar_w = (group_w * 0.28).clamp(6.0, 24.0);
    for (idx, freq_label) in BAND_FREQ_LABELS.iter().enumerate() {
        let group_x = bar_plot_x + idx as f32 * group_w;
        let center_x = group_x + group_w * 0.5;
        let left_gain = safe_clamp(state.left_wdrc_gain_db[idx], 0.0, MAX_WDRC_GAIN_DB);
        let right_gain = safe_clamp(state.right_wdrc_gain_db[idx], 0.0, MAX_WDRC_GAIN_DB);
        let left_h = (left_gain / MAX_WDRC_GAIN_DB) * bar_plot_h;
        let right_h = (right_gain / MAX_WDRC_GAIN_DB) * bar_plot_h;

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                center_x - single_bar_w - 2.0,
                baseline_y - left_h,
                single_bar_w,
                left_h.max(2.0),
            ),
            radii: [3.0, 3.0, 0.0, 0.0],
            fill: scheme.left_ear_color,
            stroke: scheme.none,
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                center_x + 2.0,
                baseline_y - right_h,
                single_bar_w,
                right_h.max(2.0),
            ),
            radii: [3.0, 3.0, 0.0, 0.0],
            fill: scheme.right_ear_color,
            stroke: scheme.none,
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(center_x - 20.0, baseline_y + 4.0, 44.0, 14.0),
            *freq_label,
            9.5,
            scheme.text_secondary,
        ));
    }

    let side_card = Rect::new(pad + left_col_w + 12.0, content_y, side_panel_w, content_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: side_card,
        radii: [8.0; 4],
        fill: scheme.card_bg,
        stroke: scheme.border,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            side_card.origin.x + 14.0,
            side_card.origin.y + 12.0,
            side_panel_w - 28.0,
            20.0,
        ),
        copy_value("section_intelligibility"),
        13.0,
        scheme.text_primary,
    ));

    let (lamp_bg, lamp_fg, lamp_label) = match state.intelligibility_lamp {
        IntelligibilityLamp::Pass => (
            scheme.lamp_pass_bg,
            scheme.lamp_pass_fg,
            copy_value("badge_pass"),
        ),
        IntelligibilityLamp::Warning => (
            scheme.lamp_warn_bg,
            scheme.lamp_warn_fg,
            copy_value("badge_warn"),
        ),
        IntelligibilityLamp::Fail => (
            scheme.lamp_fail_bg,
            scheme.lamp_fail_fg,
            copy_value("badge_fail"),
        ),
    };
    let lamp_rect = Rect::new(
        side_card.origin.x + 14.0,
        side_card.origin.y + 42.0,
        side_panel_w - 28.0,
        34.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: lamp_rect,
        radii: [6.0; 4],
        fill: lamp_bg,
        stroke: lamp_fg,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            lamp_rect.origin.x + 12.0,
            lamp_rect.origin.y + 9.0,
            lamp_rect.size.x - 24.0,
            16.0,
        ),
        lamp_label,
        12.0,
        lamp_fg,
    ));

    let snr_safe = safe_clamp(state.dialogue_snr_db, -12.0, 30.0);
    let sti_safe = safe_clamp(state.estimated_sti, 0.0, 1.0);
    let duck_safe = safe_clamp(state.applied_ducking_db, -30.0, 0.0);
    let metrics = [
        (
            copy_value("label_snr"),
            format!("{snr_safe:.1} {COPY_UNIT_DB}"),
            (snr_safe + 12.0) / 42.0,
            lamp_fg,
        ),
        (
            copy_value("label_sti"),
            format!("{sti_safe:.2}"),
            sti_safe,
            scheme.left_ear_color,
        ),
        (
            copy_value("label_ducking"),
            format!("{duck_safe:.1} {COPY_UNIT_DB}"),
            duck_safe.abs() / 30.0,
            scheme.right_ear_color,
        ),
    ];

    for (idx, (label, value_text, ratio, bar_color)) in metrics.iter().enumerate() {
        let card_y = side_card.origin.y + 92.0 + idx as f32 * 78.0;
        let metric_rect = Rect::new(side_card.origin.x + 14.0, card_y, side_panel_w - 28.0, 66.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: metric_rect,
            radii: [6.0; 4],
            fill: scheme.plot_bg,
            stroke: scheme.divider,
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                metric_rect.origin.x + 12.0,
                metric_rect.origin.y + 10.0,
                metric_rect.size.x * 0.55,
                16.0,
            ),
            *label,
            11.0,
            scheme.text_secondary,
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                metric_rect.origin.x + metric_rect.size.x * 0.58,
                metric_rect.origin.y + 9.0,
                metric_rect.size.x * 0.36,
                18.0,
            ),
            value_text.as_str(),
            12.0,
            scheme.text_primary,
        ));
        let track_rect = Rect::new(
            metric_rect.origin.x + 12.0,
            metric_rect.origin.y + 40.0,
            metric_rect.size.x - 24.0,
            10.0,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: track_rect,
            radii: [5.0; 4],
            fill: scheme.tab_inactive_bg,
            stroke: scheme.none,
            stroke_width: 0.0,
            opacity: 1.0,
        });
        let fill_w = (track_rect.size.x * safe_clamp(*ratio, 0.0, 1.0)).max(2.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                track_rect.origin.x,
                track_rect.origin.y,
                fill_w,
                track_rect.size.y,
            ),
            radii: [5.0; 4],
            fill: *bar_color,
            stroke: scheme.none,
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }

    let primitive_count = cmds.len();
    let report = AudiogramPreviewRenderReport {
        primitive_count,
        within_budget: primitive_count <= MAX_AUDIOGRAM_PREVIEW_UI_PRIMITIVES,
    };
    (cmds, report)
}
