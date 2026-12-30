use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::classroom_assignment_hub_ui::copy::UI_COPY_CATALOG;
use crate::views::classroom_assignment_hub_ui::state::{
    AssignmentHubRow, ClassroomAssignmentHubVm, HubFilter,
};
use crate::views::design_system::layout_tokens::RadiusScale;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

pub const MAX_DRAW2D_COMMANDS_HUB: usize = 1200;
const MAX_VISIBLE_ASSIGNMENTS: usize = 24;
const MAX_VISIBLE_RUBRIC_ROWS: usize = 32;
const MIN_VIEW_WIDTH: f32 = 320.0;
const MIN_VIEW_HEIGHT: f32 = 240.0;
const MAX_VIEW_DIMENSION: f32 = 8192.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HubThemeSnapshot {
    pub theme_id: DawThemeId,
    pub canvas_rgba: [u8; 4],
    pub panel_rgba: [u8; 4],
    pub card_rgba: [u8; 4],
    pub text_primary_rgba: [u8; 4],
    pub text_secondary_rgba: [u8; 4],
    pub accent_rgba: [u8; 4],
    pub border_rgba: [u8; 4],
    pub success_rgba: [u8; 4],
    pub warning_rgba: [u8; 4],
    pub error_rgba: [u8; 4],
}

impl HubThemeSnapshot {
    #[must_use]
    pub const fn for_theme(theme_id: DawThemeId) -> Self {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        Self {
            theme_id,
            canvas_rgba: tokens.surface.canvas.to_rgba_array(),
            panel_rgba: tokens.surface.panel.to_rgba_array(),
            card_rgba: tokens.surface.card.to_rgba_array(),
            text_primary_rgba: tokens.text.primary.to_rgba_array(),
            text_secondary_rgba: tokens.text.secondary.to_rgba_array(),
            accent_rgba: tokens.accent.primary.to_rgba_array(),
            border_rgba: tokens.border.subtle.to_rgba_array(),
            success_rgba: tokens.status.success.to_rgba_array(),
            warning_rgba: tokens.status.warning.to_rgba_array(),
            error_rgba: tokens.status.error.to_rgba_array(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Draw2dBatch {
    pub theme_id: DawThemeId,
    pub theme_snapshot: HubThemeSnapshot,
    pub width: f32,
    pub height: f32,
    pub commands: Vec<Draw2dCommand>,
}

impl Draw2dBatch {
    #[must_use]
    pub fn len(&self) -> usize {
        self.commands.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.commands.is_empty()
    }

    #[must_use]
    pub fn commands(&self) -> &[Draw2dCommand] {
        &self.commands
    }
}

fn sanitize_dimension(value: f32, fallback: f32, min_value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min_value, MAX_VIEW_DIMENSION)
    } else {
        fallback
    }
}

fn format_bps_percent(bps: u32) -> String {
    let whole = bps / 100;
    let frac = bps % 100;
    format!("{whole}.{frac:02}%")
}

fn status_token(row: &AssignmentHubRow) -> Token {
    if row.unresolved_notes > 0 {
        Token::WARNING
    } else if row.final_score_bps.is_some() {
        Token::SUCCESS
    } else {
        Token::ACCENT
    }
}

fn push_rect(
    commands: &mut Vec<Draw2dCommand>,
    rect: Rect,
    radii: RadiusScale,
    fill: Token,
    stroke: Token,
    stroke_width: f32,
) {
    commands.push(Draw2dCommand::RoundedRect {
        rect,
        radii: radii.radii(),
        fill: Draw2dColor::Token(fill),
        stroke: Draw2dColor::Token(stroke),
        stroke_width,
        opacity: 1.0,
    });
}

fn push_line(commands: &mut Vec<Draw2dCommand>, start: Vec2, end: Vec2, color: Token, width: f32) {
    commands.push(Draw2dCommand::Line {
        start,
        end,
        color: Draw2dColor::Token(color),
        width,
        opacity: 1.0,
    });
}

fn push_text(
    commands: &mut Vec<Draw2dCommand>,
    rect: Rect,
    text: &str,
    font_size: f32,
    color: Token,
) {
    commands.push(Draw2dCommand::text(
        rect,
        text,
        font_size,
        Draw2dColor::Token(color),
    ));
}

#[must_use]
pub fn build_assignment_hub_draw2d(
    vm: &ClassroomAssignmentHubVm,
    theme_id: DawThemeId,
    width: f32,
    height: f32,
) -> Draw2dBatch {
    let safe_w = sanitize_dimension(width, 1024.0, MIN_VIEW_WIDTH);
    let safe_h = sanitize_dimension(height, 640.0, MIN_VIEW_HEIGHT);
    let theme_snapshot = HubThemeSnapshot::for_theme(theme_id);
    let mut commands = Vec::with_capacity(128);

    let pad = 16.0;
    let header_h = 48.0;
    let tab_bar_h = 36.0;
    let content_top = pad + header_h + tab_bar_h + 12.0;
    let content_h = (safe_h - content_top - pad).max(80.0);
    let content_w = (safe_w - pad * 2.0).max(200.0);
    let split_gap = 12.0;
    let left_w = (content_w * 0.44).clamp(160.0, (content_w - 160.0).max(160.0));
    let right_x = pad + left_w + split_gap;
    let right_w = (content_w - left_w - split_gap).max(120.0);

    push_rect(
        &mut commands,
        Rect::new(0.0, 0.0, safe_w, safe_h),
        RadiusScale::Panel,
        Token::CANVAS_BACKDROP,
        Token::NONE,
        0.0,
    );

    push_rect(
        &mut commands,
        Rect::new(pad, pad, content_w, header_h),
        RadiusScale::Card,
        Token::HEADER_BG,
        Token::OUTLINE,
        1.0,
    );

    push_text(
        &mut commands,
        Rect::new(pad + 14.0, pad + 12.0, content_w * 0.55, 24.0),
        UI_COPY_CATALOG.panel_title,
        16.0,
        Token::TEXT_PRIMARY,
    );

    let role_text = if vm.is_instructor_view {
        UI_COPY_CATALOG.role_instructor
    } else {
        UI_COPY_CATALOG.role_student
    };
    let role_chip_w = 88.0;
    let role_chip_x = (pad + content_w - role_chip_w - 12.0).max(pad + 14.0);
    push_rect(
        &mut commands,
        Rect::new(role_chip_x, pad + 10.0, role_chip_w, 28.0),
        RadiusScale::Control,
        Token::ACCENT_SOFT,
        Token::ACCENT,
        1.0,
    );
    push_text(
        &mut commands,
        Rect::new(role_chip_x + 12.0, pad + 16.0, role_chip_w - 16.0, 18.0),
        role_text,
        12.0,
        Token::TEXT_PRIMARY,
    );

    let tab_y = pad + header_h + 6.0;
    let tab_gap = 8.0;
    let tab_w = ((content_w - tab_gap * 3.0) / 4.0).max(60.0);
    for (idx, filter) in HubFilter::ALL.iter().enumerate() {
        let tx = pad + idx as f32 * (tab_w + tab_gap);
        let active = *filter == vm.filter;
        let fill = if active {
            Token::PRIMARY
        } else {
            Token::SURFACE_RAISED
        };
        let stroke = if active {
            Token::FOCUS_RING
        } else {
            Token::CONTROL_STROKE_SUBTLE
        };
        let text_color = if active {
            Token::ON_PRIMARY
        } else {
            Token::TEXT_SECONDARY
        };
        push_rect(
            &mut commands,
            Rect::new(tx, tab_y, tab_w, tab_bar_h - 4.0),
            RadiusScale::Control,
            fill,
            stroke,
            1.0,
        );
        push_text(
            &mut commands,
            Rect::new(tx + 10.0, tab_y + 8.0, (tab_w - 20.0).max(24.0), 18.0),
            filter.label(),
            12.0,
            text_color,
        );
    }

    push_rect(
        &mut commands,
        Rect::new(pad, content_top, left_w, content_h),
        RadiusScale::Card,
        Token::SURFACE,
        Token::CARD_BORDER,
        1.0,
    );

    let visible_rows = vm.filtered_rows();
    if visible_rows.is_empty() {
        push_text(
            &mut commands,
            Rect::new(pad + 16.0, content_top + 28.0, left_w - 32.0, 22.0),
            UI_COPY_CATALOG.empty_assignments_hint,
            13.0,
            Token::TEXT_SECONDARY,
        );
    } else {
        let row_h = 56.0;
        let row_gap = 6.0;
        for (idx, row) in visible_rows
            .iter()
            .take(MAX_VISIBLE_ASSIGNMENTS)
            .enumerate()
        {
            let ry = content_top + 10.0 + idx as f32 * (row_h + row_gap);
            if ry + row_h > content_top + content_h - 6.0 {
                break;
            }
            let selected = vm.selected_assignment_id.as_deref() == Some(row.assignment_id.as_str());
            let row_fill = if selected {
                Token::SELECTION
            } else {
                Token::CARD_BG
            };
            let row_stroke = if selected {
                Token::FOCUS_RING
            } else {
                Token::CONTROL_STROKE_SUBTLE
            };
            push_rect(
                &mut commands,
                Rect::new(pad + 8.0, ry, left_w - 16.0, row_h),
                RadiusScale::Control,
                row_fill,
                row_stroke,
                1.0,
            );
            push_rect(
                &mut commands,
                Rect::new(pad + 12.0, ry + 10.0, 4.0, row_h - 20.0),
                RadiusScale::Control,
                status_token(row),
                Token::NONE,
                0.0,
            );
            push_text(
                &mut commands,
                Rect::new(pad + 24.0, ry + 8.0, (left_w - 110.0).max(60.0), 18.0),
                &row.title,
                13.0,
                Token::TEXT_PRIMARY,
            );
            let meta = format!("{} · {}", row.due_label, row.status_label);
            push_text(
                &mut commands,
                Rect::new(pad + 24.0, ry + 30.0, (left_w - 110.0).max(60.0), 16.0),
                &meta,
                11.0,
                Token::TEXT_SECONDARY,
            );
            let badge_text = match row.final_score_bps {
                Some(score) => format_bps_percent(score),
                None if row.unresolved_notes > 0 => format!("批注 {}", row.unresolved_notes),
                None => row.status_label.clone(),
            };
            push_text(
                &mut commands,
                Rect::new(pad + left_w - 90.0, ry + 18.0, 74.0, 18.0),
                &badge_text,
                11.0,
                status_token(row),
            );
        }
    }

    push_rect(
        &mut commands,
        Rect::new(right_x, content_top, right_w, content_h),
        RadiusScale::Card,
        Token::SURFACE,
        Token::CARD_BORDER,
        1.0,
    );

    let summary_h = 68.0;
    push_rect(
        &mut commands,
        Rect::new(
            right_x + 10.0,
            content_top + 10.0,
            right_w - 20.0,
            summary_h,
        ),
        RadiusScale::Control,
        Token::SURFACE_RAISED,
        Token::OUTLINE,
        1.0,
    );
    let final_score = format!(
        "{}：{}",
        UI_COPY_CATALOG.final_score_label,
        format_bps_percent(vm.effective_score_bps())
    );
    let penalty_text = format!(
        "{}：{}",
        UI_COPY_CATALOG.late_penalty_label,
        format_bps_percent(vm.late_penalty_bps)
    );
    push_text(
        &mut commands,
        Rect::new(right_x + 22.0, content_top + 20.0, right_w - 44.0, 22.0),
        &final_score,
        15.0,
        Token::TEXT_PRIMARY,
    );
    push_text(
        &mut commands,
        Rect::new(right_x + 22.0, content_top + 46.0, right_w - 44.0, 18.0),
        &penalty_text,
        12.0,
        Token::TEXT_SECONDARY,
    );

    let rubric_top = content_top + summary_h + 22.0;
    push_text(
        &mut commands,
        Rect::new(right_x + 14.0, rubric_top, right_w - 28.0, 20.0),
        UI_COPY_CATALOG.rubric_heading,
        13.0,
        Token::TEXT_PRIMARY,
    );
    push_line(
        &mut commands,
        Vec2::new(right_x + 12.0, rubric_top + 24.0),
        Vec2::new(right_x + right_w - 12.0, rubric_top + 24.0),
        Token::DIVIDER,
        1.0,
    );

    let rubric_list_y = rubric_top + 32.0;
    let footer_h = 34.0;
    let available_rubric_h = (content_top + content_h - footer_h - rubric_list_y - 8.0).max(0.0);
    let rubric_count = vm.rubric_rows.len().min(MAX_VISIBLE_RUBRIC_ROWS);
    let row_step = if rubric_count > 12 {
        (available_rubric_h / rubric_count as f32).clamp(18.0, 32.0)
    } else {
        32.0
    };

    for (idx, rubric) in vm
        .rubric_rows
        .iter()
        .take(MAX_VISIBLE_RUBRIC_ROWS)
        .enumerate()
    {
        if commands.len() + 6 >= MAX_DRAW2D_COMMANDS_HUB {
            break;
        }
        let ry = rubric_list_y + idx as f32 * row_step;
        if ry + 16.0 > content_top + content_h - footer_h {
            break;
        }
        push_rect(
            &mut commands,
            Rect::new(
                right_x + 12.0,
                ry,
                right_w - 24.0,
                (row_step - 4.0).max(14.0),
            ),
            RadiusScale::Control,
            Token::CARD_BG,
            Token::CONTROL_STROKE_SUBTLE,
            1.0,
        );
        let score_label = format!("{}/{}", rubric.awarded_points, rubric.max_points);
        push_text(
            &mut commands,
            Rect::new(right_x + 20.0, ry + 2.0, (right_w - 130.0).max(60.0), 16.0),
            &rubric.title,
            11.0,
            Token::TEXT_PRIMARY,
        );
        push_text(
            &mut commands,
            Rect::new(right_x + right_w - 92.0, ry + 2.0, 72.0, 16.0),
            &score_label,
            11.0,
            Token::ACCENT,
        );
        let bar_w = (right_w - 40.0).max(20.0);
        let ratio = if rubric.max_points > 0 {
            (f32::from(rubric.awarded_points.min(rubric.max_points)) / f32::from(rubric.max_points))
                .clamp(0.0, 1.0)
        } else {
            0.0
        };
        let bar_y = ry + (row_step - 9.0).max(10.0);
        push_rect(
            &mut commands,
            Rect::new(right_x + 20.0, bar_y, bar_w, 3.0),
            RadiusScale::Control,
            Token::CONTROL_TRACK,
            Token::NONE,
            0.0,
        );
        if ratio > 0.0 {
            push_rect(
                &mut commands,
                Rect::new(right_x + 20.0, bar_y, (bar_w * ratio).max(2.0), 3.0),
                RadiusScale::Control,
                Token::ACCENT,
                Token::NONE,
                0.0,
            );
        }
    }

    let history_y = content_top + content_h - footer_h;
    push_line(
        &mut commands,
        Vec2::new(right_x + 12.0, history_y),
        Vec2::new(right_x + right_w - 12.0, history_y),
        Token::DIVIDER,
        1.0,
    );
    push_text(
        &mut commands,
        Rect::new(right_x + 14.0, history_y + 8.0, right_w - 28.0, 18.0),
        UI_COPY_CATALOG.submission_history_heading,
        12.0,
        Token::TEXT_SECONDARY,
    );

    commands.truncate(MAX_DRAW2D_COMMANDS_HUB);

    Draw2dBatch {
        theme_id,
        theme_snapshot,
        width: safe_w,
        height: safe_h,
        commands,
    }
}
