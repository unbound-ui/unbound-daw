use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};
use crate::views::teacher_review_annotator_ui::copy::{
    LABEL_ACTIVE_NOTE, LABEL_COMPOSITE_SCORE, LABEL_DEVIATION_TITLE, LABEL_EMPTY_MARKERS,
    LABEL_IN_TOLERANCE, LABEL_NO_SELECTION, LABEL_OUT_TOLERANCE, LABEL_QUICK_STAMPS,
    LABEL_REPLY_COUNT_PREFIX, LABEL_STATUS_OPEN, LABEL_STATUS_RESOLVED, LABEL_TIMELINE_TITLE,
    LABEL_UNIT_CENTS, LABEL_UNIT_DB, LABEL_UNIT_MS, UI_COPY_CATALOG,
};
use crate::views::teacher_review_annotator_ui::state::{
    AnnotatorMarkerVm, Draw2dBatch, MAX_DYNAMICS_DELTA_DB, MAX_PITCH_DEVIATION_CENTS,
    MAX_TIMING_OFFSET_MS, TeacherReviewAnnotatorVm, active_marker, bipolar_norm, clamp_bipolar,
    clamp_score, ratio_to_unit, visible_markers,
};

pub const MAX_DRAW2D_COMMANDS_ANNOTATOR: usize = 1000;
const MAX_VISIBLE_MARKERS: usize = 64;
const MAX_VISIBLE_REPLIES: usize = 4;
const MIN_PANEL_WIDTH: f32 = 320.0;
const MIN_PANEL_HEIGHT: f32 = 240.0;

#[derive(Clone, Copy)]
struct AnnotatorPalette {
    canvas: Draw2dColor,
    panel: Draw2dColor,
    card: Draw2dColor,
    overlay: Draw2dColor,
    border_subtle: Draw2dColor,
    border_strong: Draw2dColor,
    control_border: Draw2dColor,
    divider: Draw2dColor,
    focus_ring: Draw2dColor,
    text_primary: Draw2dColor,
    text_secondary: Draw2dColor,
    text_disabled: Draw2dColor,
    accent: Draw2dColor,
    accent_soft: Draw2dColor,
    selection_fill: Draw2dColor,
    selection_border: Draw2dColor,
    meter_bg: Draw2dColor,
    lcd_bg: Draw2dColor,
    lcd_border: Draw2dColor,
    lcd_digits: Draw2dColor,
    status_ok: Draw2dColor,
    status_ok_soft: Draw2dColor,
    status_warn: Draw2dColor,
    status_warn_soft: Draw2dColor,
    status_err: Draw2dColor,
    status_err_soft: Draw2dColor,
    collab_diff: Draw2dColor,
    ruler_bg: Draw2dColor,
    grid_beat: Draw2dColor,
    grid_bar: Draw2dColor,
}

impl AnnotatorPalette {
    const fn from_theme(theme_id: DawThemeId) -> Self {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        Self {
            canvas: tokens.surface.canvas.to_draw2d(),
            panel: tokens.surface.panel.to_draw2d(),
            card: tokens.surface.card.to_draw2d(),
            overlay: tokens.surface.overlay.to_draw2d(),
            border_subtle: tokens.border.subtle.to_draw2d(),
            border_strong: tokens.border.strong.to_draw2d(),
            control_border: tokens.border.control_border.to_draw2d(),
            divider: tokens.border.divider.to_draw2d(),
            focus_ring: tokens.border.focus_ring.to_draw2d(),
            text_primary: tokens.text.primary.to_draw2d(),
            text_secondary: tokens.text.secondary.to_draw2d(),
            text_disabled: tokens.text.disabled.to_draw2d(),
            accent: tokens.accent.primary.to_draw2d(),
            accent_soft: tokens.accent.soft.to_draw2d(),
            selection_fill: tokens.accent.selection_fill.to_draw2d(),
            selection_border: tokens.accent.selection_border.to_draw2d(),
            meter_bg: tokens.acoustic_meter.track_bg.to_draw2d(),
            lcd_bg: tokens.lcd.background.to_draw2d(),
            lcd_border: tokens.lcd.border.to_draw2d(),
            lcd_digits: tokens.lcd.primary_digits.to_draw2d(),
            status_ok: tokens.status.success.to_draw2d(),
            status_ok_soft: tokens.status.success_soft.to_draw2d(),
            status_warn: tokens.status.warning.to_draw2d(),
            status_warn_soft: tokens.status.warning_soft.to_draw2d(),
            status_err: tokens.status.error.to_draw2d(),
            status_err_soft: tokens.status.error_soft.to_draw2d(),
            collab_diff: tokens.status.collab_diff.to_draw2d(),
            ruler_bg: tokens.timeline.ruler_bg.to_draw2d(),
            grid_beat: tokens.timeline.grid_beat.to_draw2d(),
            grid_bar: tokens.timeline.grid_bar.to_draw2d(),
        }
    }

    const fn transparent() -> Draw2dColor {
        Draw2dColor::Token(Token::NONE)
    }
}

fn push_bounded(out: &mut Vec<Draw2dCommand>, cmd: Draw2dCommand) {
    if out.len() < MAX_DRAW2D_COMMANDS_ANNOTATOR {
        out.push(cmd);
    }
}

fn render_header(
    out: &mut Vec<Draw2dCommand>,
    pal: &AnnotatorPalette,
    vm: &TeacherReviewAnnotatorVm,
    rect: Rect,
) {
    push_bounded(
        out,
        Draw2dCommand::RoundedRect {
            rect,
            radii: [8.0; 4],
            fill: pal.panel,
            stroke: pal.border_subtle,
            stroke_width: 1.0,
            opacity: 1.0,
        },
    );

    push_bounded(
        out,
        Draw2dCommand::text(
            Rect::new(rect.origin.x + 14.0, rect.origin.y + 12.0, 180.0, 22.0),
            UI_COPY_CATALOG.panel_title,
            15.0,
            pal.text_primary,
        ),
    );

    let tab_h = 26.0;
    let tab_y = rect.origin.y + (rect.size.y - tab_h) * 0.5;
    let tab_w = 88.0;
    let tabs_x = (rect.origin.x + 190.0).min(rect.origin.x + rect.size.x * 0.4);
    let tabs = [
        (UI_COPY_CATALOG.tab_all_notes, !vm.only_open),
        (UI_COPY_CATALOG.tab_open_notes, vm.only_open),
    ];

    for (idx, (label, selected)) in tabs.iter().enumerate() {
        let tx = tabs_x + idx as f32 * (tab_w + 6.0);
        push_bounded(
            out,
            Draw2dCommand::RoundedRect {
                rect: Rect::new(tx, tab_y, tab_w, tab_h),
                radii: [5.0; 4],
                fill: if *selected {
                    pal.selection_fill
                } else {
                    pal.card
                },
                stroke: if *selected {
                    pal.focus_ring
                } else {
                    pal.control_border
                },
                stroke_width: if *selected { 1.5 } else { 1.0 },
                opacity: 1.0,
            },
        );
        push_bounded(
            out,
            Draw2dCommand::text(
                Rect::new(tx + 8.0, tab_y + 5.0, tab_w - 16.0, 16.0),
                *label,
                10.5,
                if *selected {
                    pal.text_primary
                } else {
                    pal.text_secondary
                },
            ),
        );
    }

    let aud_w = 78.0;
    let aud_gap = 6.0;
    let total_aud_w = aud_w * 3.0 + aud_gap * 2.0;
    let aud_start_x =
        (rect.origin.x + rect.size.x - 14.0 - total_aud_w).max(tabs_x + (tab_w + 6.0) * 2.0 + 12.0);
    let audition_labels = [
        UI_COPY_CATALOG.audition_student,
        UI_COPY_CATALOG.audition_reference,
        UI_COPY_CATALOG.audition_split,
    ];
    let active_aud = usize::from(vm.audition_mode_index.min(2));

    for (idx, label) in audition_labels.iter().enumerate() {
        let ax = aud_start_x + idx as f32 * (aud_w + aud_gap);
        if ax + aud_w > rect.origin.x + rect.size.x - 6.0 {
            break;
        }
        let selected = idx == active_aud;
        push_bounded(
            out,
            Draw2dCommand::RoundedRect {
                rect: Rect::new(ax, tab_y, aud_w, tab_h),
                radii: [5.0; 4],
                fill: if selected { pal.accent_soft } else { pal.card },
                stroke: if selected {
                    pal.selection_border
                } else {
                    pal.border_subtle
                },
                stroke_width: 1.0,
                opacity: 1.0,
            },
        );
        push_bounded(
            out,
            Draw2dCommand::text(
                Rect::new(ax + 6.0, tab_y + 5.0, aud_w - 12.0, 16.0),
                *label,
                10.0,
                if selected {
                    pal.accent
                } else {
                    pal.text_secondary
                },
            ),
        );
    }
}

fn render_marker_timeline(
    out: &mut Vec<Draw2dCommand>,
    pal: &AnnotatorPalette,
    markers: &[&AnnotatorMarkerVm],
    selected_id: Option<&str>,
    rect: Rect,
) {
    push_bounded(
        out,
        Draw2dCommand::RoundedRect {
            rect,
            radii: [8.0; 4],
            fill: pal.panel,
            stroke: pal.border_subtle,
            stroke_width: 1.0,
            opacity: 1.0,
        },
    );

    push_bounded(
        out,
        Draw2dCommand::text(
            Rect::new(rect.origin.x + 14.0, rect.origin.y + 8.0, 160.0, 16.0),
            LABEL_TIMELINE_TITLE,
            11.5,
            pal.text_primary,
        ),
    );

    let track_x = rect.origin.x + 14.0;
    let track_y = rect.origin.y + 30.0;
    let track_w = (rect.size.x - 28.0).max(40.0);
    let track_h = (rect.size.y - 42.0).max(28.0);

    push_bounded(
        out,
        Draw2dCommand::RoundedRect {
            rect: Rect::new(track_x, track_y, track_w, track_h),
            radii: [5.0; 4],
            fill: pal.ruler_bg,
            stroke: pal.divider,
            stroke_width: 1.0,
            opacity: 1.0,
        },
    );

    for beat in 1..8 {
        let gx = track_x + track_w * (beat as f32 / 8.0);
        push_bounded(
            out,
            Draw2dCommand::Line {
                start: Vec2::new(gx, track_y + 2.0),
                end: Vec2::new(gx, track_y + track_h - 2.0),
                color: if beat % 4 == 0 {
                    pal.grid_bar
                } else {
                    pal.grid_beat
                },
                width: 1.0,
                opacity: 0.7,
            },
        );
    }

    if markers.is_empty() {
        push_bounded(
            out,
            Draw2dCommand::text(
                Rect::new(
                    track_x + 12.0,
                    track_y + track_h * 0.5 - 8.0,
                    track_w - 24.0,
                    16.0,
                ),
                LABEL_EMPTY_MARKERS,
                10.5,
                pal.text_disabled,
            ),
        );
        return;
    }

    let count = markers.len().min(MAX_VISIBLE_MARKERS);
    for (idx, marker) in markers.iter().take(count).enumerate() {
        let start_u = ratio_to_unit(marker.position_ratio);
        let span_u = ratio_to_unit(marker.span_ratio);
        let mx = (track_x + start_u * track_w).clamp(track_x, track_x + track_w);
        let max_span_w = (track_x + track_w - mx).max(0.0);
        let span_w = (span_u * track_w).clamp(2.0, max_span_w);

        let is_selected = marker.is_selected
            || selected_id
                .map(|id| id == marker.annotation_id)
                .unwrap_or(false);
        let pin_color = if is_selected {
            pal.focus_ring
        } else if marker.is_open {
            pal.status_warn
        } else {
            pal.status_ok
        };

        if span_u > 0.0 && max_span_w >= 2.0 {
            push_bounded(
                out,
                Draw2dCommand::Rect {
                    rect: Rect::new(mx, track_y + 4.0, span_w, (track_h - 8.0).max(8.0)),
                    fill: if is_selected {
                        pal.selection_fill
                    } else if marker.is_open {
                        pal.status_warn_soft
                    } else {
                        pal.status_ok_soft
                    },
                    stroke: AnnotatorPalette::transparent(),
                    stroke_width: 0.0,
                    opacity: 0.55,
                },
            );
        }

        push_bounded(
            out,
            Draw2dCommand::Line {
                start: Vec2::new(mx, track_y + 2.0),
                end: Vec2::new(mx, track_y + track_h - 2.0),
                color: pin_color,
                width: if is_selected { 2.0 } else { 1.2 },
                opacity: 1.0,
            },
        );

        let lane_offset = (idx % 3) as f32 * 10.0;
        let cy = (track_y + 12.0 + lane_offset).clamp(track_y + 6.0, track_y + track_h - 6.0);
        let radius = if is_selected {
            5.5
        } else if marker.reply_count > 0 {
            4.5
        } else {
            3.5
        };

        push_bounded(
            out,
            Draw2dCommand::Circle {
                center: Vec2::new(mx, cy),
                radius,
                fill: pin_color,
                stroke: if is_selected {
                    pal.border_strong
                } else {
                    AnnotatorPalette::transparent()
                },
                stroke_width: if is_selected { 1.2 } else { 0.0 },
                opacity: 1.0,
            },
        );
    }
}

fn render_deviation_row(
    out: &mut Vec<Draw2dCommand>,
    pal: &AnnotatorPalette,
    label: &str,
    unit: &str,
    value: f32,
    limit: f32,
    in_tolerance: bool,
    rect: Rect,
) {
    let clamped = clamp_bipolar(value, limit);
    let norm = bipolar_norm(value, limit);

    let label_w = 68.0;
    let badge_w = 42.0;
    let readout_w = 88.0;
    let bar_x = rect.origin.x + label_w + 8.0;
    let bar_w = (rect.size.x - label_w - badge_w - readout_w - 28.0).max(40.0);
    let bar_h = 12.0;
    let bar_y = rect.origin.y + (rect.size.y - bar_h) * 0.5;

    push_bounded(
        out,
        Draw2dCommand::text(
            Rect::new(rect.origin.x, rect.origin.y + 4.0, label_w, 16.0),
            label,
            10.5,
            pal.text_secondary,
        ),
    );

    push_bounded(
        out,
        Draw2dCommand::RoundedRect {
            rect: Rect::new(bar_x, bar_y, bar_w, bar_h),
            radii: [4.0; 4],
            fill: pal.meter_bg,
            stroke: pal.divider,
            stroke_width: 1.0,
            opacity: 1.0,
        },
    );

    let center_x = bar_x + bar_w * 0.5;
    let half_w = bar_w * 0.5;
    let fill_w = (half_w * norm.abs()).clamp(0.0, half_w);
    let bar_color = if in_tolerance {
        pal.status_ok
    } else if norm.abs() > 0.65 {
        pal.status_err
    } else {
        pal.status_warn
    };

    if fill_w > 0.5 {
        let fill_x = if norm >= 0.0 {
            center_x
        } else {
            (center_x - fill_w).max(bar_x)
        };
        let clamped_fill_w = fill_w.min((bar_x + bar_w - fill_x).max(0.0));
        push_bounded(
            out,
            Draw2dCommand::Rect {
                rect: Rect::new(fill_x, bar_y + 1.0, clamped_fill_w, (bar_h - 2.0).max(2.0)),
                fill: bar_color,
                stroke: AnnotatorPalette::transparent(),
                stroke_width: 0.0,
                opacity: 1.0,
            },
        );
    }

    push_bounded(
        out,
        Draw2dCommand::Line {
            start: Vec2::new(center_x, bar_y - 2.0),
            end: Vec2::new(center_x, bar_y + bar_h + 2.0),
            color: pal.border_strong,
            width: 1.0,
            opacity: 0.9,
        },
    );

    let readout_x = bar_x + bar_w + 8.0;
    push_bounded(
        out,
        Draw2dCommand::text(
            Rect::new(readout_x, rect.origin.y + 4.0, readout_w, 16.0),
            format!("{clamped:+.1} {unit}"),
            9.5,
            pal.lcd_digits,
        ),
    );

    let badge_x = rect.origin.x + rect.size.x - badge_w;
    push_bounded(
        out,
        Draw2dCommand::RoundedRect {
            rect: Rect::new(badge_x, rect.origin.y + 2.0, badge_w, 20.0),
            radii: [4.0; 4],
            fill: if in_tolerance {
                pal.status_ok_soft
            } else {
                pal.status_err_soft
            },
            stroke: if in_tolerance {
                pal.status_ok
            } else {
                pal.status_err
            },
            stroke_width: 1.0,
            opacity: 1.0,
        },
    );
    push_bounded(
        out,
        Draw2dCommand::text(
            Rect::new(badge_x + 6.0, rect.origin.y + 5.0, badge_w - 12.0, 14.0),
            if in_tolerance {
                LABEL_IN_TOLERANCE
            } else {
                LABEL_OUT_TOLERANCE
            },
            9.0,
            if in_tolerance {
                pal.status_ok
            } else {
                pal.status_err
            },
        ),
    );
}

fn render_deviation_strip(
    out: &mut Vec<Draw2dCommand>,
    pal: &AnnotatorPalette,
    vm: &TeacherReviewAnnotatorVm,
    rect: Rect,
) {
    push_bounded(
        out,
        Draw2dCommand::RoundedRect {
            rect,
            radii: [8.0; 4],
            fill: pal.panel,
            stroke: pal.border_subtle,
            stroke_width: 1.0,
            opacity: 1.0,
        },
    );

    push_bounded(
        out,
        Draw2dCommand::text(
            Rect::new(rect.origin.x + 14.0, rect.origin.y + 8.0, 180.0, 18.0),
            LABEL_DEVIATION_TITLE,
            11.5,
            pal.text_primary,
        ),
    );

    let score = clamp_score(vm.deviation.composite_score_0_100);
    let score_w = 112.0;
    let score_x = rect.origin.x + rect.size.x - 14.0 - score_w;
    push_bounded(
        out,
        Draw2dCommand::RoundedRect {
            rect: Rect::new(score_x, rect.origin.y + 6.0, score_w, 22.0),
            radii: [5.0; 4],
            fill: pal.lcd_bg,
            stroke: pal.lcd_border,
            stroke_width: 1.0,
            opacity: 1.0,
        },
    );
    push_bounded(
        out,
        Draw2dCommand::text(
            Rect::new(score_x + 8.0, rect.origin.y + 10.0, score_w - 16.0, 14.0),
            format!("{LABEL_COMPOSITE_SCORE} {score:.1}"),
            10.0,
            pal.lcd_digits,
        ),
    );

    let row_x = rect.origin.x + 14.0;
    let row_w = (rect.size.x - 28.0).max(160.0);
    let row_h = 24.0;
    let start_y = rect.origin.y + 34.0;

    render_deviation_row(
        out,
        pal,
        UI_COPY_CATALOG.deviation_timing_label,
        LABEL_UNIT_MS,
        vm.deviation.timing_offset_ms,
        MAX_TIMING_OFFSET_MS,
        vm.deviation.timing_in_tolerance,
        Rect::new(row_x, start_y, row_w, row_h),
    );
    render_deviation_row(
        out,
        pal,
        UI_COPY_CATALOG.deviation_pitch_label,
        LABEL_UNIT_CENTS,
        vm.deviation.pitch_deviation_cents,
        MAX_PITCH_DEVIATION_CENTS,
        vm.deviation.pitch_in_tolerance,
        Rect::new(row_x, start_y + 28.0, row_w, row_h),
    );
    render_deviation_row(
        out,
        pal,
        UI_COPY_CATALOG.deviation_dynamics_label,
        LABEL_UNIT_DB,
        vm.deviation.dynamics_delta_db,
        MAX_DYNAMICS_DELTA_DB,
        vm.deviation.dynamics_in_tolerance,
        Rect::new(row_x, start_y + 56.0, row_w, row_h),
    );
}

fn render_active_drawer(
    out: &mut Vec<Draw2dCommand>,
    pal: &AnnotatorPalette,
    vm: &TeacherReviewAnnotatorVm,
    marker: Option<&AnnotatorMarkerVm>,
    rect: Rect,
) {
    push_bounded(
        out,
        Draw2dCommand::RoundedRect {
            rect,
            radii: [8.0; 4],
            fill: pal.panel,
            stroke: pal.border_subtle,
            stroke_width: 1.0,
            opacity: 1.0,
        },
    );

    push_bounded(
        out,
        Draw2dCommand::text(
            Rect::new(rect.origin.x + 14.0, rect.origin.y + 10.0, 180.0, 18.0),
            LABEL_ACTIVE_NOTE,
            12.0,
            pal.text_primary,
        ),
    );

    if let Some(active) = marker {
        let btn_w = 88.0;
        let btn_x = rect.origin.x + rect.size.x - 14.0 - btn_w;
        let btn_y = rect.origin.y + 8.0;
        let (btn_fill, btn_stroke, btn_fg, btn_label) = if active.is_open {
            (
                pal.status_ok_soft,
                pal.status_ok,
                pal.status_ok,
                UI_COPY_CATALOG.mark_resolved_btn,
            )
        } else {
            (
                pal.status_warn_soft,
                pal.status_warn,
                pal.status_warn,
                UI_COPY_CATALOG.reopen_btn,
            )
        };
        push_bounded(
            out,
            Draw2dCommand::RoundedRect {
                rect: Rect::new(btn_x, btn_y, btn_w, 22.0),
                radii: [5.0; 4],
                fill: btn_fill,
                stroke: btn_stroke,
                stroke_width: 1.0,
                opacity: 1.0,
            },
        );
        push_bounded(
            out,
            Draw2dCommand::text(
                Rect::new(btn_x + 8.0, btn_y + 4.0, btn_w - 16.0, 14.0),
                btn_label,
                9.5,
                btn_fg,
            ),
        );

        let status_label = if active.is_open {
            LABEL_STATUS_OPEN
        } else {
            LABEL_STATUS_RESOLVED
        };
        let meta_text = format!(
            "{}  {}  {} {}",
            active.category_label, status_label, LABEL_REPLY_COUNT_PREFIX, active.reply_count
        );
        push_bounded(
            out,
            Draw2dCommand::text(
                Rect::new(
                    rect.origin.x + 14.0,
                    rect.origin.y + 34.0,
                    (rect.size.x - 28.0).max(80.0),
                    16.0,
                ),
                meta_text,
                10.0,
                pal.collab_diff,
            ),
        );
    } else {
        push_bounded(
            out,
            Draw2dCommand::text(
                Rect::new(
                    rect.origin.x + 14.0,
                    rect.origin.y + 34.0,
                    (rect.size.x - 28.0).max(80.0),
                    16.0,
                ),
                LABEL_NO_SELECTION,
                10.0,
                pal.text_disabled,
            ),
        );
    }

    let msg_y = rect.origin.y + 56.0;
    let msg_w = (rect.size.x - 28.0).max(80.0);
    push_bounded(
        out,
        Draw2dCommand::RoundedRect {
            rect: Rect::new(rect.origin.x + 14.0, msg_y, msg_w, 34.0),
            radii: [5.0; 4],
            fill: pal.card,
            stroke: pal.divider,
            stroke_width: 1.0,
            opacity: 1.0,
        },
    );
    push_bounded(
        out,
        Draw2dCommand::text(
            Rect::new(rect.origin.x + 22.0, msg_y + 9.0, msg_w - 16.0, 16.0),
            if vm.active_message.is_empty() {
                LABEL_NO_SELECTION
            } else {
                vm.active_message.as_str()
            },
            10.5,
            if vm.active_message.is_empty() {
                pal.text_disabled
            } else {
                pal.text_primary
            },
        ),
    );

    let mut reply_y = msg_y + 42.0;
    let max_reply_y = rect.origin.y + rect.size.y - 38.0;
    for line in vm.active_reply_lines.iter().take(MAX_VISIBLE_REPLIES) {
        if reply_y + 18.0 > max_reply_y {
            break;
        }
        push_bounded(
            out,
            Draw2dCommand::text(
                Rect::new(rect.origin.x + 18.0, reply_y, msg_w - 8.0, 16.0),
                line.as_str(),
                9.5,
                pal.text_secondary,
            ),
        );
        reply_y += 20.0;
    }

    let input_y = (rect.origin.y + rect.size.y - 32.0).max(msg_y + 40.0);
    push_bounded(
        out,
        Draw2dCommand::RoundedRect {
            rect: Rect::new(rect.origin.x + 14.0, input_y, msg_w, 24.0),
            radii: [4.0; 4],
            fill: pal.overlay,
            stroke: pal.control_border,
            stroke_width: 1.0,
            opacity: 1.0,
        },
    );
    push_bounded(
        out,
        Draw2dCommand::text(
            Rect::new(rect.origin.x + 22.0, input_y + 5.0, msg_w - 16.0, 14.0),
            UI_COPY_CATALOG.reply_placeholder,
            9.5,
            pal.text_disabled,
        ),
    );
}

fn render_quick_stamps(out: &mut Vec<Draw2dCommand>, pal: &AnnotatorPalette, rect: Rect) {
    push_bounded(
        out,
        Draw2dCommand::RoundedRect {
            rect,
            radii: [8.0; 4],
            fill: pal.panel,
            stroke: pal.border_subtle,
            stroke_width: 1.0,
            opacity: 1.0,
        },
    );

    push_bounded(
        out,
        Draw2dCommand::text(
            Rect::new(rect.origin.x + 14.0, rect.origin.y + 10.0, 84.0, 16.0),
            LABEL_QUICK_STAMPS,
            10.5,
            pal.text_secondary,
        ),
    );

    let stamps = [
        (UI_COPY_CATALOG.stamp_timing_rush, pal.status_warn),
        (UI_COPY_CATALOG.stamp_timing_drag, pal.status_warn),
        (UI_COPY_CATALOG.stamp_pitch_sharp, pal.status_err),
        (UI_COPY_CATALOG.stamp_pitch_flat, pal.status_err),
        (UI_COPY_CATALOG.stamp_great_take, pal.status_ok),
    ];

    let start_x = rect.origin.x + 104.0;
    let avail_w = (rect.size.x - 118.0).max(120.0);
    let gap = 6.0;
    let chip_w = ((avail_w - gap * 4.0) / 5.0).clamp(52.0, 112.0);
    let chip_h = 22.0;
    let chip_y = rect.origin.y + (rect.size.y - chip_h) * 0.5;

    for (idx, (label, accent_color)) in stamps.iter().enumerate() {
        let cx = start_x + idx as f32 * (chip_w + gap);
        if cx + chip_w > rect.origin.x + rect.size.x - 8.0 {
            break;
        }
        push_bounded(
            out,
            Draw2dCommand::RoundedRect {
                rect: Rect::new(cx, chip_y, chip_w, chip_h),
                radii: [5.0; 4],
                fill: pal.card,
                stroke: *accent_color,
                stroke_width: 1.0,
                opacity: 1.0,
            },
        );
        push_bounded(
            out,
            Draw2dCommand::text(
                Rect::new(cx + 6.0, chip_y + 4.0, chip_w - 12.0, 14.0),
                *label,
                9.5,
                pal.text_primary,
            ),
        );
    }
}

#[must_use]
pub fn build_review_annotator_draw2d(
    vm: &TeacherReviewAnnotatorVm,
    theme_id: DawThemeId,
    width: f32,
    height: f32,
) -> Draw2dBatch {
    if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0 {
        return Draw2dBatch::default();
    }

    let safe_w = width.max(MIN_PANEL_WIDTH);
    let safe_h = height.max(MIN_PANEL_HEIGHT);
    let pal = AnnotatorPalette::from_theme(theme_id);
    let mut commands = Vec::with_capacity(256);

    push_bounded(
        &mut commands,
        Draw2dCommand::Rect {
            rect: Rect::new(0.0, 0.0, safe_w, safe_h),
            fill: pal.canvas,
            stroke: AnnotatorPalette::transparent(),
            stroke_width: 0.0,
            opacity: 1.0,
        },
    );

    let pad = 12.0;
    let gap = 10.0;
    let inner_w = (safe_w - pad * 2.0).max(160.0);
    let header_h = 46.0;
    let stamps_h = 38.0;

    render_header(
        &mut commands,
        &pal,
        vm,
        Rect::new(pad, pad, inner_w, header_h),
    );

    let timeline_y = pad + header_h + gap;
    let timeline_h = 74.0;
    let markers = visible_markers(vm);
    let selected_id = vm.selected_annotation_id.as_deref();
    render_marker_timeline(
        &mut commands,
        &pal,
        &markers,
        selected_id,
        Rect::new(pad, timeline_y, inner_w, timeline_h),
    );

    let mid_y = timeline_y + timeline_h + gap;
    let mid_h = (safe_h - pad - stamps_h - gap - mid_y).max(124.0);
    let dev_h = 122.0_f32.min(mid_h);

    render_deviation_strip(
        &mut commands,
        &pal,
        vm,
        Rect::new(pad, mid_y, inner_w, dev_h),
    );

    let drawer_y = mid_y + dev_h + gap;
    let drawer_h = (safe_h - pad - stamps_h - gap - drawer_y).max(96.0);
    let active = active_marker(vm);
    render_active_drawer(
        &mut commands,
        &pal,
        vm,
        active,
        Rect::new(pad, drawer_y, inner_w, drawer_h),
    );

    let stamps_y = (drawer_y + drawer_h + gap).min(safe_h - pad - stamps_h);
    render_quick_stamps(
        &mut commands,
        &pal,
        Rect::new(pad, stamps_y, inner_w, stamps_h),
    );

    Draw2dBatch { commands }
}
