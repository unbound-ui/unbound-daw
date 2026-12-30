use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::Draw2dCommandList;
use super::copy::copy_text;
use super::state::{
    AdCaptionRenderReport, AdCaptionViewState, CaptionFilterMode, CaptionRowSeverity,
    MAX_AD_CAPTION_UI_PRIMITIVES, visible_caption_rows,
};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

const DEFAULT_VIEWPORT_W: f32 = 960.0;
const DEFAULT_VIEWPORT_H: f32 = 560.0;
const MIN_VIEWPORT_W: f32 = 360.0;
const MIN_VIEWPORT_H: f32 = 220.0;

const OUTER_PAD: f32 = 12.0;
const HEADER_H: f32 = 40.0;
const TAB_BAR_H: f32 = 32.0;
const TABLE_HEADER_H: f32 = 26.0;
const ROW_H: f32 = 24.0;
const ROW_GAP: f32 = 3.0;
const CPS_SAFE_LIMIT: f32 = 17.0;
const CPS_MAX_SCALE: f32 = 25.0;

const BASE_CHROME_PRIMITIVES: usize = 29;
const EMPTY_STATE_PRIMITIVES: usize = 2;
const PRIMITIVES_PER_ROW: usize = 11;

const FILTER_TABS: [(CaptionFilterMode, &str); 4] = [
    (CaptionFilterMode::All, "tab_all"),
    (CaptionFilterMode::AudioDescriptionOnly, "tab_ad"),
    (CaptionFilterMode::SdhOnly, "tab_sdh"),
    (CaptionFilterMode::IssuesOnly, "tab_issues"),
];

fn sanitize_dimension(value: f32, default_value: f32, min_value: f32) -> f32 {
    if value.is_finite() {
        value.max(min_value)
    } else {
        default_value
    }
}

fn severity_badge_key(severity: CaptionRowSeverity) -> &'static str {
    match severity {
        CaptionRowSeverity::Compliant => "badge_compliant",
        CaptionRowSeverity::Warning => "badge_gap_warn",
        CaptionRowSeverity::Violation => "badge_over_cps",
    }
}

fn severity_colors(
    tokens: &StudioThemeTokens,
    severity: CaptionRowSeverity,
) -> (Draw2dColor, Draw2dColor) {
    match severity {
        CaptionRowSeverity::Compliant => (
            tokens.status.success_soft.to_draw2d(),
            tokens.status.success.to_draw2d(),
        ),
        CaptionRowSeverity::Warning => (
            tokens.status.warning_soft.to_draw2d(),
            tokens.status.warning.to_draw2d(),
        ),
        CaptionRowSeverity::Violation => (
            tokens.status.error_soft.to_draw2d(),
            tokens.status.error.to_draw2d(),
        ),
    }
}

fn safe_cps(value: f32) -> f32 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    }
}

pub fn count_ad_caption_primitives(state: &AdCaptionViewState) -> usize {
    let visible_count = visible_caption_rows(state).len();
    if visible_count == 0 {
        BASE_CHROME_PRIMITIVES + EMPTY_STATE_PRIMITIVES
    } else {
        BASE_CHROME_PRIMITIVES + visible_count * PRIMITIVES_PER_ROW
    }
}

pub fn render_ad_caption_view(
    state: &AdCaptionViewState,
    theme_id: DawThemeId,
    viewport_w: f32,
    viewport_h: f32,
) -> (Draw2dCommandList, AdCaptionRenderReport) {
    let tokens = StudioThemeTokens::for_theme(theme_id);
    let w = sanitize_dimension(viewport_w, DEFAULT_VIEWPORT_W, MIN_VIEWPORT_W);
    let h = sanitize_dimension(viewport_h, DEFAULT_VIEWPORT_H, MIN_VIEWPORT_H);
    let visible = visible_caption_rows(state);
    let expected = count_ad_caption_primitives(state);
    let mut cmds = Vec::with_capacity(expected);
    let none = Draw2dColor::Token(Token::NONE);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [8.0; 4],
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.strong.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(1.0, 1.0, (w - 2.0).max(1.0), HEADER_H),
        fill: tokens.surface.card.to_draw2d(),
        stroke: none,
        stroke_width: 0.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(1.0, HEADER_H + 1.0),
        end: Vec2::new((w - 1.0).max(1.0), HEADER_H + 1.0),
        color: tokens.border.divider.to_draw2d(),
        width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(OUTER_PAD, 10.0, 240.0, 22.0),
        copy_text("panel_title"),
        14.0,
        tokens.text.primary.to_draw2d(),
    ));

    let peak_cps = safe_cps(state.peak_cps);
    let summary_text = format!(
        "{}/{} | {:.1}",
        state.compliant_count, state.total_count, peak_cps
    );
    let summary_w = 112.0;
    let duck_w = 112.0;
    let srt_w = 78.0;
    let vtt_w = 88.0;
    let gap = 6.0;

    let vtt_x = (w - OUTER_PAD - vtt_w).max(OUTER_PAD);
    let srt_x = (vtt_x - gap - srt_w).max(OUTER_PAD);
    let duck_x = (srt_x - gap - duck_w).max(OUTER_PAD);
    let summary_x = (duck_x - gap - summary_w).max(OUTER_PAD);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(summary_x, 9.0, summary_w, 24.0),
        radii: [5.0; 4],
        fill: tokens.lcd.background.to_draw2d(),
        stroke: tokens.lcd.border.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(summary_x + 8.0, 12.0, summary_w - 16.0, 18.0),
        summary_text,
        10.5,
        tokens.lcd.primary_digits.to_draw2d(),
    ));

    let duck_fill = if state.ad_ducking_enabled {
        tokens.accent.soft.to_draw2d()
    } else {
        tokens.surface.canvas.to_draw2d()
    };
    let duck_stroke = if state.ad_ducking_enabled {
        tokens.accent.primary.to_draw2d()
    } else {
        tokens.border.control_border.to_draw2d()
    };
    let duck_dot = if state.ad_ducking_enabled {
        tokens.status.success.to_draw2d()
    } else {
        tokens.text.disabled.to_draw2d()
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(duck_x, 9.0, duck_w, 24.0),
        radii: [5.0; 4],
        fill: duck_fill,
        stroke: duck_stroke,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(duck_x + 11.0, 21.0),
        radius: 3.5,
        fill: duck_dot,
        stroke: none,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(duck_x + 20.0, 12.0, duck_w - 24.0, 18.0),
        copy_text("action_toggle_duck"),
        10.5,
        tokens.text.primary.to_draw2d(),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(srt_x, 9.0, srt_w, 24.0),
        radii: [5.0; 4],
        fill: tokens.surface.canvas.to_draw2d(),
        stroke: tokens.border.control_border.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(srt_x + 8.0, 12.0, srt_w - 16.0, 18.0),
        copy_text("action_export_srt"),
        10.5,
        tokens.text.primary.to_draw2d(),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(vtt_x, 9.0, vtt_w, 24.0),
        radii: [5.0; 4],
        fill: tokens.accent.primary.to_draw2d(),
        stroke: tokens.accent.primary.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(vtt_x + 8.0, 12.0, vtt_w - 16.0, 18.0),
        copy_text("action_export_vtt"),
        10.5,
        tokens.text.on_accent.to_draw2d(),
    ));

    let tab_y = HEADER_H + 6.0;
    let tab_w = 88.0;
    let tab_gap = 6.0;
    let mut active_tab_x = OUTER_PAD;
    for (idx, &(mode, key)) in FILTER_TABS.iter().enumerate() {
        let tx = OUTER_PAD + idx as f32 * (tab_w + tab_gap);
        let active = state.filter_mode == mode;
        if active {
            active_tab_x = tx;
        }
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(tx, tab_y, tab_w, TAB_BAR_H - 6.0),
            radii: [5.0; 4],
            fill: if active {
                tokens.accent.selection_fill.to_draw2d()
            } else {
                tokens.surface.canvas.to_draw2d()
            },
            stroke: if active {
                tokens.accent.selection_border.to_draw2d()
            } else {
                tokens.border.subtle.to_draw2d()
            },
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(tx + 10.0, tab_y + 4.0, tab_w - 20.0, 18.0),
            copy_text(key),
            11.0,
            if active {
                tokens.text.primary.to_draw2d()
            } else {
                tokens.text.secondary.to_draw2d()
            },
        ));
    }

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(active_tab_x + 8.0, tab_y + TAB_BAR_H - 6.0),
        end: Vec2::new(active_tab_x + tab_w - 8.0, tab_y + TAB_BAR_H - 6.0),
        color: tokens.accent.primary.to_draw2d(),
        width: 2.0,
        opacity: 1.0,
    });

    let inner_w = (w - OUTER_PAD * 2.0).max(200.0);
    let col_time_x = OUTER_PAD + 8.0;
    let col_tag_x = OUTER_PAD + inner_w * 0.14;
    let col_speaker_x = OUTER_PAD + inner_w * 0.27;
    let col_text_x = OUTER_PAD + inner_w * 0.39;
    let col_cps_x = OUTER_PAD + inner_w * 0.78;
    let col_badge_x = OUTER_PAD + inner_w * 0.90;

    let thead_y = tab_y + TAB_BAR_H + 4.0;
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(OUTER_PAD, thead_y, inner_w, TABLE_HEADER_H),
        fill: tokens.timeline.ruler_bg.to_draw2d(),
        stroke: none,
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let header_color = tokens.timeline.ruler_text.to_draw2d();
    cmds.push(Draw2dCommand::text(
        Rect::new(col_time_x, thead_y + 5.0, inner_w * 0.12, 16.0),
        copy_text("col_timecode"),
        10.5,
        header_color,
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(col_tag_x, thead_y + 5.0, inner_w * 0.12, 16.0),
        copy_text("col_tag"),
        10.5,
        header_color,
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(col_speaker_x, thead_y + 5.0, inner_w * 0.11, 16.0),
        copy_text("col_speaker"),
        10.5,
        header_color,
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(col_text_x, thead_y + 5.0, inner_w * 0.37, 16.0),
        copy_text("col_text"),
        10.5,
        header_color,
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(col_cps_x, thead_y + 5.0, inner_w * 0.20, 16.0),
        copy_text("col_cps"),
        10.5,
        header_color,
    ));
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(OUTER_PAD, thead_y + TABLE_HEADER_H),
        end: Vec2::new(OUTER_PAD + inner_w, thead_y + TABLE_HEADER_H),
        color: tokens.border.divider.to_draw2d(),
        width: 1.0,
        opacity: 1.0,
    });

    let body_y = thead_y + TABLE_HEADER_H + 6.0;
    if visible.is_empty() {
        let empty_h = (h - body_y - OUTER_PAD).max(48.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(OUTER_PAD, body_y, inner_w, empty_h),
            radii: [6.0; 4],
            fill: tokens.surface.canvas.to_draw2d(),
            stroke: tokens.border.subtle.to_draw2d(),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                OUTER_PAD + 20.0,
                body_y + empty_h * 0.5 - 10.0,
                (inner_w - 40.0).max(120.0),
                20.0,
            ),
            copy_text("empty_state"),
            12.0,
            tokens.text.secondary.to_draw2d(),
        ));
    } else {
        for (idx, row) in visible.iter().enumerate() {
            let ry = body_y + idx as f32 * (ROW_H + ROW_GAP);
            let is_selected = row.selected || state.selected_cue_id == Some(row.cue_id);
            let row_fill = if is_selected {
                tokens.accent.selection_fill.to_draw2d()
            } else if idx % 2 == 0 {
                tokens.surface.canvas.to_draw2d()
            } else {
                tokens.surface.card.to_draw2d()
            };
            let row_stroke = if is_selected {
                tokens.accent.selection_border.to_draw2d()
            } else {
                tokens.border.subtle.to_draw2d()
            };

            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(OUTER_PAD, ry, inner_w, ROW_H),
                radii: [4.0; 4],
                fill: row_fill,
                stroke: row_stroke,
                stroke_width: 1.0,
                opacity: 1.0,
            });

            cmds.push(Draw2dCommand::text(
                Rect::new(col_time_x, ry + 4.0, inner_w * 0.12, 16.0),
                row.timecode_label.as_str(),
                10.5,
                tokens.lcd.primary_digits.to_draw2d(),
            ));

            let tag_w = (inner_w * 0.11).max(46.0);
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(col_tag_x, ry + 3.0, tag_w, ROW_H - 6.0),
                radii: [4.0; 4],
                fill: tokens.accent.soft.to_draw2d(),
                stroke: none,
                stroke_width: 0.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(col_tag_x + 4.0, ry + 4.0, tag_w - 8.0, 16.0),
                row.tag_label_zh.as_str(),
                10.0,
                tokens.text.primary.to_draw2d(),
            ));

            cmds.push(Draw2dCommand::text(
                Rect::new(col_speaker_x, ry + 4.0, inner_w * 0.11, 16.0),
                row.speaker_label_zh.as_str(),
                10.5,
                tokens.text.secondary.to_draw2d(),
            ));

            cmds.push(Draw2dCommand::text(
                Rect::new(col_text_x, ry + 4.0, inner_w * 0.37, 16.0),
                row.text_preview.as_str(),
                10.5,
                tokens.text.primary.to_draw2d(),
            ));

            let cps = safe_cps(row.cps_value);
            let cps_ratio = (cps / CPS_MAX_SCALE).clamp(0.0, 1.0);
            let bar_w = (inner_w * 0.07).max(28.0);
            let bar_color = if cps > CPS_SAFE_LIMIT {
                tokens.acoustic_meter.red.to_draw2d()
            } else if cps > CPS_SAFE_LIMIT * 0.85 {
                tokens.acoustic_meter.yellow.to_draw2d()
            } else {
                tokens.acoustic_meter.green.to_draw2d()
            };
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(col_cps_x, ry + 8.0, bar_w, 8.0),
                fill: tokens.acoustic_meter.track_bg.to_draw2d(),
                stroke: none,
                stroke_width: 0.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(col_cps_x, ry + 8.0, bar_w * cps_ratio, 8.0),
                fill: bar_color,
                stroke: none,
                stroke_width: 0.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(col_cps_x + bar_w + 4.0, ry + 4.0, 34.0, 16.0),
                format!("{cps:.1}"),
                9.5,
                tokens.text.secondary.to_draw2d(),
            ));

            let (badge_fill, badge_text_color) = severity_colors(tokens, row.severity);
            let badge_w = (inner_w * 0.09).max(46.0);
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(col_badge_x, ry + 3.0, badge_w, ROW_H - 6.0),
                radii: [4.0; 4],
                fill: badge_fill,
                stroke: badge_text_color,
                stroke_width: 1.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(col_badge_x + 4.0, ry + 4.0, badge_w - 8.0, 16.0),
                copy_text(severity_badge_key(row.severity)),
                9.5,
                badge_text_color,
            ));
        }
    }

    let report = AdCaptionRenderReport {
        primitive_count: cmds.len(),
        visible_rows: visible.len(),
        within_budget: cmds.len() <= MAX_AD_CAPTION_UI_PRIMITIVES,
    };
    (cmds, report)
}
