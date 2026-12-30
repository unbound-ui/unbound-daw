use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};
use crate::views::teacher_review_annotator_ui::copy::{QUICK_STAMPS, UI_COPY_CATALOG};
use crate::views::teacher_review_annotator_ui::state::{
    AnnotatorMarkerVm, TeacherReviewAnnotatorVm,
};

pub const MAX_DRAW2D_COMMANDS_ANNOTATOR: usize = 1000;
const RATIO_SCALE: f32 = 10000.0;
const MAX_TIMING_MS: f32 = 500.0;
const MAX_PITCH_CENTS: f32 = 1200.0;
const MAX_DYNAMICS_DB: f32 = 48.0;
const MAX_RENDERED_MARKERS: usize = 64;
const MAX_RENDERED_REPLIES: usize = 8;

#[derive(Clone, Debug, PartialEq)]
pub struct Draw2dBatch {
    pub theme_id: DawThemeId,
    pub width: f32,
    pub height: f32,
    pub commands: Vec<Draw2dCommand>,
}

struct AnnotatorPalette {
    panel_bg: Draw2dColor,
    card_bg: Draw2dColor,
    sunken_bg: Draw2dColor,
    header_bg: Draw2dColor,
    border_subtle: Draw2dColor,
    border_strong: Draw2dColor,
    divider: Draw2dColor,
    grid: Draw2dColor,
    text_primary: Draw2dColor,
    text_secondary: Draw2dColor,
    text_on_primary: Draw2dColor,
    accent: Draw2dColor,
    accent_soft: Draw2dColor,
    selection: Draw2dColor,
    success: Draw2dColor,
    success_soft: Draw2dColor,
    warning: Draw2dColor,
    warning_soft: Draw2dColor,
    error: Draw2dColor,
    transparent: Draw2dColor,
}

impl AnnotatorPalette {
    fn for_theme(theme_id: DawThemeId) -> Self {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        let (border_strong, accent) = match tokens.id {
            DawThemeId::Dark => (
                Draw2dColor::Token(Token::OUTLINE_STRONG),
                Draw2dColor::Token(Token::PRIMARY),
            ),
            DawThemeId::Light => (
                Draw2dColor::Token(Token::OUTLINE_STRONG),
                Draw2dColor::Token(Token::ACCENT),
            ),
            DawThemeId::WarmAnalog => (
                Draw2dColor::Token(Token::OUTLINE),
                Draw2dColor::Token(Token::PRIMARY_HOVER),
            ),
            DawThemeId::HighContrast => (
                Draw2dColor::Token(Token::ON_SURFACE),
                Draw2dColor::Token(Token::PRIMARY),
            ),
        };
        Self {
            panel_bg: Draw2dColor::Token(Token::SURFACE),
            card_bg: Draw2dColor::Token(Token::SURFACE_RAISED),
            sunken_bg: Draw2dColor::Token(Token::SURFACE_SUNKEN),
            header_bg: Draw2dColor::Token(Token::HEADER_BG),
            border_subtle: Draw2dColor::Token(Token::OUTLINE),
            border_strong,
            divider: Draw2dColor::Token(Token::DIVIDER),
            grid: Draw2dColor::Token(Token::GRID),
            text_primary: Draw2dColor::Token(Token::ON_SURFACE),
            text_secondary: Draw2dColor::Token(Token::SECONDARY),
            text_on_primary: Draw2dColor::Token(Token::ON_PRIMARY),
            accent,
            accent_soft: Draw2dColor::Token(Token::PRIMARY_SOFT),
            selection: Draw2dColor::Token(Token::SELECTION),
            success: Draw2dColor::Token(Token::SUCCESS),
            success_soft: Draw2dColor::Token(Token::SUCCESS_SOFT),
            warning: Draw2dColor::Token(Token::WARNING),
            warning_soft: Draw2dColor::Token(Token::WARNING_SOFT),
            error: Draw2dColor::Token(Token::ERROR),
            transparent: Draw2dColor::Token(Token::NONE),
        }
    }
}

fn sanitize_finite(value: f32, limit: f32) -> f32 {
    if value.is_finite() {
        value.clamp(-limit, limit)
    } else {
        0.0
    }
}

fn sanitize_score(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 100.0)
    } else {
        0.0
    }
}

fn push_bounded(commands: &mut Vec<Draw2dCommand>, cmd: Draw2dCommand) {
    if commands.len() < MAX_DRAW2D_COMMANDS_ANNOTATOR {
        commands.push(cmd);
    }
}

fn draw_pill(
    commands: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    fill: Draw2dColor,
    stroke: Draw2dColor,
    text_color: Draw2dColor,
    font_size: f32,
) {
    push_bounded(
        commands,
        Draw2dCommand::RoundedRect {
            rect,
            radii: [4.0; 4],
            fill,
            stroke,
            stroke_width: 1.0,
            opacity: 1.0,
        },
    );
    push_bounded(
        commands,
        Draw2dCommand::text(
            Rect::new(rect.x + 6.0, rect.y + 4.0, (rect.width - 12.0).max(8.0), (rect.height - 8.0).max(10.0)),
            label,
            font_size,
            text_color,
        ),
    );
}

fn draw_header(
    commands: &mut Vec<Draw2dCommand>,
    vm: &TeacherReviewAnnotatorVm,
    palette: &AnnotatorPalette,
    w: f32,
) {
    push_bounded(
        commands,
        Draw2dCommand::RoundedRect {
            rect: Rect::new(8.0, 8.0, w - 16.0, 38.0),
            radii: [6.0; 4],
            fill: palette.header_bg,
            stroke: palette.border_subtle,
            stroke_width: 1.0,
            opacity: 1.0,
        },
    );
    push_bounded(
        commands,
        Draw2dCommand::text(
            Rect::new(18.0, 18.0, 150.0, 18.0),
            UI_COPY_CATALOG.panel_title,
            13.5,
            palette.text_primary,
        ),
    );

    let tab_all_active = !vm.only_open;
    let tab_x = (w * 0.24).clamp(158.0, 260.0);
    draw_pill(
        commands,
        Rect::new(tab_x, 14.0, 74.0, 26.0),
        UI_COPY_CATALOG.tab_all_notes,
        if tab_all_active {
            palette.accent
        } else {
            palette.card_bg
        },
        if tab_all_active {
            palette.border_strong
        } else {
            palette.border_subtle
        },
        if tab_all_active {
            palette.text_on_primary
        } else {
            palette.text_secondary
        },
        10.5,
    );
    draw_pill(
        commands,
        Rect::new(tab_x + 80.0, 14.0, 66.0, 26.0),
        UI_COPY_CATALOG.tab_open_notes,
        if vm.only_open {
            palette.warning
        } else {
            palette.card_bg
        },
        if vm.only_open {
            palette.border_strong
        } else {
            palette.border_subtle
        },
        if vm.only_open {
            palette.text_on_primary
        } else {
            palette.text_secondary
        },
        10.5,
    );

    let modes = [
        UI_COPY_CATALOG.audition_student,
        UI_COPY_CATALOG.audition_reference,
        UI_COPY_CATALOG.audition_split,
    ];
    let mode_idx = usize::from(vm.audition_mode_index.min(2));
    let mode_w = 72.0;
    let mode_gap = 6.0;
    let total_mode_w = mode_w * 3.0 + mode_gap * 2.0;
    let mode_start_x = (w - 16.0 - total_mode_w).max(tab_x + 156.0);
    for (idx, label) in modes.iter().enumerate() {
        let active = idx == mode_idx;
        let x = mode_start_x + idx as f32 * (mode_w + mode_gap);
        draw_pill(
            commands,
            Rect::new(x, 14.0, mode_w, 26.0),
            label,
            if active {
                palette.accent_soft
            } else {
                palette.card_bg
            },
            if active {
                palette.accent
            } else {
                palette.border_subtle
            },
            if active {
                palette.text_primary
            } else {
                palette.text_secondary
            },
            10.0,
        );
    }
}

fn draw_deviation_meter(
    commands: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    value_text: &str,
    normalized_signed: f32,
    in_tolerance: bool,
    palette: &AnnotatorPalette,
) {
    let clamped = if normalized_signed.is_finite() {
        normalized_signed.clamp(-1.0, 1.0)
    } else {
        0.0
    };
    let status_color = if in_tolerance {
        palette.success
    } else {
        palette.warning
    };
    push_bounded(
        commands,
        Draw2dCommand::RoundedRect {
            rect,
            radii: [5.0; 4],
            fill: palette.card_bg,
            stroke: if in_tolerance {
                palette.border_subtle
            } else {
                palette.warning
            },
            stroke_width: 1.0,
            opacity: 1.0,
        },
    );
    push_bounded(
        commands,
        Draw2dCommand::text(
            Rect::new(rect.x + 8.0, rect.y + 6.0, rect.width * 0.5, 14.0),
            label,
            10.0,
            palette.text_secondary,
        ),
    );
    push_bounded(
        commands,
        Draw2dCommand::text(
            Rect::new(
                rect.x + rect.width * 0.45,
                rect.y + 6.0,
                rect.width * 0.5 - 8.0,
                14.0,
            ),
            value_text,
            10.0,
            status_color,
        ),
    );

    let bar_x = rect.x + 8.0;
    let bar_y = rect.y + rect.height - 15.0;
    let bar_w = (rect.width - 16.0).max(24.0);
    let bar_h = 7.0;
    push_bounded(
        commands,
        Draw2dCommand::Rect {
            rect: Rect::new(bar_x, bar_y, bar_w, bar_h),
            fill: palette.sunken_bg,
            stroke: palette.transparent,
            stroke_width: 0.0,
            opacity: 1.0,
        },
    );

    let center_x = bar_x + bar_w * 0.5;
    let fill_w = (bar_w * 0.5 * clamped.abs()).max(2.0);
    let fill_x = if clamped >= 0.0 {
        center_x
    } else {
        (center_x - fill_w).max(bar_x)
    };
    push_bounded(
        commands,
        Draw2dCommand::Rect {
            rect: Rect::new(fill_x, bar_y, fill_w.min(bar_x + bar_w - fill_x), bar_h),
            fill: status_color,
            stroke: palette.transparent,
            stroke_width: 0.0,
            opacity: 0.95,
        },
    );
    push_bounded(
        commands,
        Draw2dCommand::Rect {
            rect: Rect::new(center_x - 0.75, bar_y - 2.0, 1.5, bar_h + 4.0),
            fill: palette.border_strong,
            stroke: palette.transparent,
            stroke_width: 0.0,
            opacity: 1.0,
        },
    );
}

fn draw_deviation_strip(
    commands: &mut Vec<Draw2dCommand>,
    vm: &TeacherReviewAnnotatorVm,
    palette: &AnnotatorPalette,
    w: f32,
) {
    let strip_y = 54.0;
    let strip_h = 62.0;
    push_bounded(
        commands,
        Draw2dCommand::RoundedRect {
            rect: Rect::new(8.0, strip_y, w - 16.0, strip_h),
            radii: [6.0; 4],
            fill: palette.sunken_bg,
            stroke: palette.border_subtle,
            stroke_width: 1.0,
            opacity: 1.0,
        },
    );

    let inner_x = 14.0;
    let inner_w = (w - 28.0).max(200.0);
    let score_w = 88.0;
    let gap = 8.0;
    let meter_w = ((inner_w - score_w - gap * 3.0) / 3.0).max(48.0);
    let meter_y = strip_y + 8.0;
    let meter_h = strip_h - 16.0;

    let timing_ms = sanitize_finite(vm.deviation.timing_offset_ms, MAX_TIMING_MS);
    let pitch_cents = sanitize_finite(vm.deviation.pitch_deviation_cents, MAX_PITCH_CENTS);
    let dynamics_db = sanitize_finite(vm.deviation.dynamics_delta_db, MAX_DYNAMICS_DB);
    let score = sanitize_score(vm.deviation.composite_score_0_100);

    draw_deviation_meter(
        commands,
        Rect::new(inner_x, meter_y, meter_w, meter_h),
        UI_COPY_CATALOG.deviation_timing_label,
        &format!("{timing_ms:+.1} ms"),
        timing_ms / MAX_TIMING_MS,
        vm.deviation.timing_in_tolerance,
        palette,
    );
    draw_deviation_meter(
        commands,
        Rect::new(inner_x + meter_w + gap, meter_y, meter_w, meter_h),
        UI_COPY_CATALOG.deviation_pitch_label,
        &format!("{pitch_cents:+.1} 音分"),
        pitch_cents / MAX_PITCH_CENTS,
        vm.deviation.pitch_in_tolerance,
        palette,
    );
    draw_deviation_meter(
        commands,
        Rect::new(inner_x + (meter_w + gap) * 2.0, meter_y, meter_w, meter_h),
        UI_COPY_CATALOG.deviation_dynamics_label,
        &format!("{dynamics_db:+.1} dB"),
        dynamics_db / MAX_DYNAMICS_DB,
        vm.deviation.dynamics_in_tolerance,
        palette,
    );

    let score_x = inner_x + (meter_w + gap) * 3.0;
    let score_bg = if score >= 85.0 {
        palette.success_soft
    } else if score >= 60.0 {
        palette.warning_soft
    } else {
        palette.card_bg
    };
    let score_fg = if score >= 85.0 {
        palette.success
    } else if score >= 60.0 {
        palette.warning
    } else {
        palette.error
    };
    push_bounded(
        commands,
        Draw2dCommand::RoundedRect {
            rect: Rect::new(score_x, meter_y, score_w, meter_h),
            radii: [5.0; 4],
            fill: score_bg,
            stroke: score_fg,
            stroke_width: 1.0,
            opacity: 1.0,
        },
    );
    push_bounded(
        commands,
        Draw2dCommand::text(
            Rect::new(score_x + 6.0, meter_y + 12.0, score_w - 12.0, 22.0),
            format!("{score:.0} 分"),
            14.0,
            score_fg,
        ),
    );
}

fn draw_timeline_markers(
    commands: &mut Vec<Draw2dCommand>,
    markers: &[&AnnotatorMarkerVm],
    palette: &AnnotatorPalette,
    rect: Rect,
) {
    push_bounded(
        commands,
        Draw2dCommand::RoundedRect {
            rect,
            radii: [6.0; 4],
            fill: palette.sunken_bg,
            stroke: palette.border_subtle,
            stroke_width: 1.0,
            opacity: 1.0,
        },
    );

    let track_x = rect.x + 12.0;
    let track_w = (rect.width - 24.0).max(40.0);
    let track_y = rect.y + 12.0;
    let track_h = (rect.height - 24.0).max(24.0);

    for step in 0..=4u8 {
        let gx = track_x + track_w * (step as f32 / 4.0);
        push_bounded(
            commands,
            Draw2dCommand::Rect {
                rect: Rect::new(gx, track_y, 1.0, track_h),
                fill: palette.grid,
                stroke: palette.transparent,
                stroke_width: 0.0,
                opacity: 0.7,
            },
        );
    }

    let lane_count = 4usize;
    let lane_h = (track_h / lane_count as f32).max(12.0);
    let compact_mode = markers.len() > 24;

    for (idx, marker) in markers.iter().take(MAX_RENDERED_MARKERS).enumerate() {
        let pos_norm = (marker.position_ratio as f32 / RATIO_SCALE).clamp(0.0, 1.0);
        let span_norm = (marker.span_ratio as f32 / RATIO_SCALE).clamp(0.0, 1.0 - pos_norm);
        let mx = track_x + pos_norm * track_w;
        let mw = (span_norm * track_w).max(6.0).min(track_x + track_w - mx);
        let lane = idx % lane_count;
        let my = track_y + lane as f32 * lane_h + 2.0;
        let mh = (lane_h - 6.0).max(8.0);

        let fill = if marker.is_selected {
            palette.selection
        } else if marker.is_open {
            palette.warning_soft
        } else {
            palette.success_soft
        };
        let stroke = if marker.is_selected {
            palette.accent
        } else if marker.is_open {
            palette.warning
        } else {
            palette.success
        };

        push_bounded(
            commands,
            Draw2dCommand::RoundedRect {
                rect: Rect::new(mx, my, mw, mh),
                radii: [3.0; 4],
                fill,
                stroke,
                stroke_width: if marker.is_selected { 1.8 } else { 1.0 },
                opacity: 1.0,
            },
        );
        push_bounded(
            commands,
            Draw2dCommand::Circle {
                center: Vec2::new(mx + 3.0, my + mh * 0.5),
                radius: 2.5,
                fill: stroke,
                stroke: palette.transparent,
                stroke_width: 0.0,
                opacity: 1.0,
            },
        );

        if !compact_mode || marker.is_selected {
            let label = if marker.reply_count > 0 {
                format!("{} ({})", marker.category_label, marker.reply_count)
            } else {
                marker.category_label.clone()
            };
            push_bounded(
                commands,
                Draw2dCommand::text(
                    Rect::new(mx + 8.0, my + 1.0, (mw - 10.0).max(24.0), mh),
                    label,
                    9.0,
                    palette.text_primary,
                ),
            );
        }
    }
}

fn draw_drawer(
    commands: &mut Vec<Draw2dCommand>,
    vm: &TeacherReviewAnnotatorVm,
    selected_marker: Option<&AnnotatorMarkerVm>,
    palette: &AnnotatorPalette,
    rect: Rect,
) {
    push_bounded(
        commands,
        Draw2dCommand::RoundedRect {
            rect,
            radii: [6.0; 4],
            fill: palette.card_bg,
            stroke: palette.border_subtle,
            stroke_width: 1.0,
            opacity: 1.0,
        },
    );

    let pad = 12.0;
    let content_x = rect.x + pad;
    let content_w = (rect.width - pad * 2.0).max(80.0);
    let action_btn_w = 88.0;

    let action_label = match selected_marker {
        Some(marker) if !marker.is_open => UI_COPY_CATALOG.reopen_btn,
        _ => UI_COPY_CATALOG.mark_resolved_btn,
    };
    let title_text = match selected_marker {
        Some(marker) => format!("{} · {}", UI_COPY_CATALOG.panel_title, marker.category_label),
        None => UI_COPY_CATALOG.panel_title.to_string(),
    };
    push_bounded(
        commands,
        Draw2dCommand::text(
            Rect::new(content_x, rect.y + 12.0, (content_w - action_btn_w - 8.0).max(40.0), 18.0),
            title_text,
            12.0,
            palette.text_primary,
        ),
    );
    draw_pill(
        commands,
        Rect::new(rect.x + rect.width - pad - action_btn_w, rect.y + 8.0, action_btn_w, 24.0),
        action_label,
        palette.accent,
        palette.border_strong,
        palette.text_on_primary,
        10.0,
    );

    push_bounded(
        commands,
        Draw2dCommand::Rect {
            rect: Rect::new(content_x, rect.y + 38.0, content_w, 1.0),
            fill: palette.divider,
            stroke: palette.transparent,
            stroke_width: 0.0,
            opacity: 1.0,
        },
    );

    let message_text = if vm.active_message.is_empty() {
        UI_COPY_CATALOG.reply_placeholder
    } else {
        vm.active_message.as_str()
    };
    push_bounded(
        commands,
        Draw2dCommand::RoundedRect {
            rect: Rect::new(content_x, rect.y + 46.0, content_w, 42.0),
            radii: [4.0; 4],
            fill: palette.sunken_bg,
            stroke: palette.border_subtle,
            stroke_width: 1.0,
            opacity: 1.0,
        },
    );
    push_bounded(
        commands,
        Draw2dCommand::text(
            Rect::new(content_x + 8.0, rect.y + 54.0, (content_w - 16.0).max(24.0), 26.0),
            message_text,
            10.5,
            if vm.active_message.is_empty() {
                palette.text_secondary
            } else {
                palette.text_primary
            },
        ),
    );

    let mut reply_y = rect.y + 96.0;
    let stamp_bar_y = (rect.y + rect.height - 38.0).max(reply_y + 18.0);
    for line in vm.active_reply_lines.iter().take(MAX_RENDERED_REPLIES) {
        if reply_y + 20.0 > stamp_bar_y - 6.0 {
            break;
        }
        push_bounded(
            commands,
            Draw2dCommand::RoundedRect {
                rect: Rect::new(content_x, reply_y, content_w, 18.0),
                radii: [3.0; 4],
                fill: palette.panel_bg,
                stroke: palette.divider,
                stroke_width: 0.8,
                opacity: 1.0,
            },
        );
        push_bounded(
            commands,
            Draw2dCommand::text(
                Rect::new(content_x + 6.0, reply_y + 2.0, (content_w - 12.0).max(24.0), 14.0),
                line.as_str(),
                9.5,
                palette.text_secondary,
            ),
        );
        reply_y += 22.0;
    }

    let stamp_gap = 6.0;
    let stamp_w = ((content_w - stamp_gap * (QUICK_STAMPS.len() as f32 - 1.0))
        / QUICK_STAMPS.len() as f32)
        .max(40.0);
    for (idx, stamp) in QUICK_STAMPS.iter().enumerate() {
        let sx = content_x + idx as f32 * (stamp_w + stamp_gap);
        draw_pill(
            commands,
            Rect::new(sx, stamp_bar_y, stamp_w, 26.0),
            stamp,
            palette.accent_soft,
            palette.border_subtle,
            palette.text_primary,
            9.5,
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
    let w = if width.is_finite() {
        width.max(360.0)
    } else {
        800.0
    };
    let h = if height.is_finite() {
        height.max(320.0)
    } else {
        520.0
    };
    let palette = AnnotatorPalette::for_theme(theme_id);
    let mut commands = Vec::with_capacity(256);

    push_bounded(
        &mut commands,
        Draw2dCommand::RoundedRect {
            rect: Rect::new(0.0, 0.0, w, h),
            radii: [8.0; 4],
            fill: palette.panel_bg,
            stroke: palette.border_strong,
            stroke_width: 1.2,
            opacity: 1.0,
        },
    );

    draw_header(&mut commands, vm, &palette, w);
    draw_deviation_strip(&mut commands, vm, &palette, w);

    let visible = vm.visible_markers();
    let timeline_y = 124.0;
    let body_h = (h - timeline_y - 10.0).max(160.0);
    let timeline_h = (body_h * 0.42).clamp(86.0, 180.0);
    let timeline_rect = Rect::new(8.0, timeline_y, w - 16.0, timeline_h);
    draw_timeline_markers(&mut commands, &visible, &palette, timeline_rect);

    let selected_marker = vm
        .selected_annotation_id
        .as_deref()
        .and_then(|id| visible.iter().copied().find(|m| m.annotation_id == id))
        .or_else(|| visible.iter().copied().find(|m| m.is_selected));

    let drawer_y = timeline_y + timeline_h + 8.0;
    let drawer_h = (h - drawer_y - 8.0).max(100.0);
    draw_drawer(
        &mut commands,
        vm,
        selected_marker,
        &palette,
        Rect::new(8.0, drawer_y, w - 16.0, drawer_h),
    );

    Draw2dBatch {
        theme_id,
        width: w,
        height: h,
        commands,
    }
}
