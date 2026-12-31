use std::f32::consts::PI;

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::jog_shuttle_learn_ui::copy::{
    COPY_COL_BINDING, COPY_COL_CURVE, COPY_COL_SLOT, COPY_COL_STATE, COPY_COL_TAKEOVER,
    COPY_COL_TARGET, COPY_EMPTY_HINT, COPY_EMPTY_TITLE, COPY_HEARTBEAT_SECTION_TITLE,
    COPY_JOG_SECTION_TITLE, COPY_LEARN_ACTIVE_BADGE, COPY_LEARN_IDLE_BADGE,
    COPY_LEARN_SECTION_TITLE, COPY_PANEL_SUBTITLE, COPY_PANEL_TITLE, COPY_RTT_LABEL,
    COPY_SHUTTLE_LABEL, COPY_SPEED_LABEL, COPY_TIMECODE_LABEL, COPY_WHEEL_ANGLE_LABEL,
    format_bank_badge_zh, format_footer_summary_zh, format_heartbeat_badge_zh,
    format_row_state_zh, format_rtt_ms_zh, format_shuttle_permille_zh, format_speed_ratio_zh,
    format_timecode_bytes, format_wheel_angle_zh, theme_label_zh,
};
use crate::views::jog_shuttle_learn_ui::state::{
    Draw2dCommandList, HeartbeatBadgeStatus, JOG_SHUTTLE_LEARN_PRIMITIVE_BUDGET,
    JogShuttleLearnPanelState, LearnSlotRow, MAX_VISIBLE_LEARN_ROWS, count_row_conflicts,
};
use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};

const MIN_VIEWPORT_W: f32 = 640.0;
const MIN_VIEWPORT_H: f32 = 420.0;
const SHUTTLE_MAX_PERMILLE: f32 = 1000.0;
const SPEED_MAX_PERMILLE: f32 = 4000.0;

#[derive(Debug, Clone, Copy)]
struct PanelThemePalette {
    bg: Draw2dColor,
    panel: Draw2dColor,
    card: Draw2dColor,
    header_bg: Draw2dColor,
    border: Draw2dColor,
    border_strong: Draw2dColor,
    divider: Draw2dColor,
    text_primary: Draw2dColor,
    text_secondary: Draw2dColor,
    accent: Draw2dColor,
    accent_soft: Draw2dColor,
    success: Draw2dColor,
    success_soft: Draw2dColor,
    warning: Draw2dColor,
    warning_soft: Draw2dColor,
    error: Draw2dColor,
    error_soft: Draw2dColor,
    transparent: Draw2dColor,
    outer_stroke_width: f32,
}

impl PanelThemePalette {
    fn from_theme(theme: DawThemeId) -> Self {
        let tokens = StudioThemeTokens::for_theme(theme);
        let is_high_contrast = tokens.id == DawThemeId::HighContrast;
        let is_warm = tokens.id == DawThemeId::WarmAnalog;
        Self {
            bg: Draw2dColor::Token(Token::SURFACE_SUNKEN),
            panel: Draw2dColor::Token(Token::SURFACE),
            card: Draw2dColor::Token(Token::SURFACE_RAISED),
            header_bg: Draw2dColor::Token(Token::HEADER_BG),
            border: Draw2dColor::Token(if is_high_contrast {
                Token::OUTLINE_STRONG
            } else {
                Token::CARD_BORDER
            }),
            border_strong: Draw2dColor::Token(Token::OUTLINE_STRONG),
            divider: Draw2dColor::Token(Token::DIVIDER),
            text_primary: Draw2dColor::Token(Token::TEXT_PRIMARY),
            text_secondary: Draw2dColor::Token(Token::TEXT_SECONDARY),
            accent: Draw2dColor::Token(if is_warm {
                Token::PRIMARY
            } else {
                Token::ACCENT
            }),
            accent_soft: Draw2dColor::Token(Token::ACCENT_SOFT),
            success: Draw2dColor::Token(Token::SUCCESS),
            success_soft: Draw2dColor::Token(Token::SUCCESS_SOFT),
            warning: Draw2dColor::Token(Token::WARNING),
            warning_soft: Draw2dColor::Token(Token::WARNING_SOFT),
            error: Draw2dColor::Token(Token::ERROR),
            error_soft: Draw2dColor::Token(Token::ERROR_SOFT),
            transparent: Draw2dColor::Token(Token::NONE),
            outer_stroke_width: if is_high_contrast { 2.0 } else { 1.0 },
        }
    }

    fn heartbeat_colors(self, status: HeartbeatBadgeStatus) -> (Draw2dColor, Draw2dColor) {
        match status {
            HeartbeatBadgeStatus::Connected => (self.success, self.success_soft),
            HeartbeatBadgeStatus::Reconnecting => (self.warning, self.warning_soft),
            HeartbeatBadgeStatus::TimedOut => (self.error, self.error_soft),
            HeartbeatBadgeStatus::Disconnected => (self.text_secondary, self.panel),
        }
    }
}

pub fn build_jog_shuttle_learn_primitives(
    state: &JogShuttleLearnPanelState,
    viewport: Rect,
    theme: DawThemeId,
) -> Draw2dCommandList {
    let palette = PanelThemePalette::from_theme(theme);
    let safe_w = viewport.size.x.max(MIN_VIEWPORT_W);
    let safe_h = viewport.size.y.max(MIN_VIEWPORT_H);
    let root = Rect::new(viewport.origin.x, viewport.origin.y, safe_w, safe_h);

    let mut cmds = Vec::with_capacity(JOG_SHUTTLE_LEARN_PRIMITIVE_BUDGET.min(256));

    cmds.push(Draw2dCommand::Rect {
        rect: root,
        fill: palette.bg,
        stroke: palette.transparent,
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let pad = 12.0;
    let gap = 10.0;
    let inner_w = (root.size.x - pad * 2.0).max(200.0);
    let header_h = 54.0;
    let footer_h = 28.0;

    let header_rect = Rect::new(root.origin.x + pad, root.origin.y + pad, inner_w, header_h);
    push_header(&mut cmds, header_rect, state, theme, palette);

    let body_y = header_rect.origin.y + header_h + gap;
    let footer_y = root.origin.y + root.size.y - pad - footer_h;
    let body_h = (footer_y - gap - body_y).max(240.0);

    let left_w = (inner_w * 0.34).clamp(220.0, 320.0);
    let right_w = (inner_w - left_w - gap).max(300.0);

    let jog_rect = Rect::new(root.origin.x + pad, body_y, left_w, body_h);
    push_jog_panel(&mut cmds, jog_rect, state, palette);

    let table_rect = Rect::new(jog_rect.origin.x + left_w + gap, body_y, right_w, body_h);
    push_learn_table(&mut cmds, table_rect, state, palette);

    let footer_rect = Rect::new(root.origin.x + pad, footer_y, inner_w, footer_h);
    push_footer(&mut cmds, footer_rect, state, palette);

    cmds.truncate(JOG_SHUTTLE_LEARN_PRIMITIVE_BUDGET);
    cmds
}

fn push_header(
    cmds: &mut Draw2dCommandList,
    rect: Rect,
    state: &JogShuttleLearnPanelState,
    theme: DawThemeId,
    palette: PanelThemePalette,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: palette.header_bg,
        stroke: palette.border,
        stroke_width: palette.outer_stroke_width,
        opacity: 1.0,
    });

    let title_w = (rect.size.x - 360.0).max(160.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 14.0, rect.origin.y + 8.0, title_w, 20.0),
        COPY_PANEL_TITLE,
        14.0,
        palette.text_primary,
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 14.0, rect.origin.y + 30.0, title_w, 16.0),
        COPY_PANEL_SUBTITLE,
        10.0,
        palette.text_secondary,
    ));

    let badge_y = rect.origin.y + 14.0;
    let hb_w = 96.0;
    let hb_x = rect.origin.x + rect.size.x - 14.0 - hb_w;
    let (hb_fg, hb_bg) = palette.heartbeat_colors(state.jog.heartbeat);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(hb_x, badge_y, hb_w, 26.0),
        radii: [13.0; 4],
        fill: hb_bg,
        stroke: hb_fg,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(hb_x + 15.0, badge_y + 13.0),
        radius: 4.5,
        fill: hb_fg,
        stroke: palette.transparent,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(hb_x + 26.0, badge_y + 6.0, hb_w - 32.0, 14.0),
        format_heartbeat_badge_zh(state.jog.heartbeat),
        10.5,
        hb_fg,
    ));

    let bank_w = 136.0;
    let bank_x = hb_x - 8.0 - bank_w;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(bank_x, badge_y, bank_w, 26.0),
        radii: [6.0; 4],
        fill: palette.accent_soft,
        stroke: palette.accent,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let bank_text = format_bank_badge_zh(&state.active_bank_label_zh);
    cmds.push(Draw2dCommand::text(
        Rect::new(bank_x + 8.0, badge_y + 6.0, bank_w - 16.0, 14.0),
        &bank_text,
        10.0,
        palette.text_primary,
    ));

    let theme_w = 88.0;
    let theme_x = bank_x - 8.0 - theme_w;
    if theme_x > rect.origin.x + 160.0 {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(theme_x, badge_y, theme_w, 26.0),
            radii: [6.0; 4],
            fill: palette.card,
            stroke: palette.border,
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(theme_x + 8.0, badge_y + 6.0, theme_w - 16.0, 14.0),
            theme_label_zh(theme),
            10.0,
            palette.text_secondary,
        ));
    }
}

fn push_jog_panel(
    cmds: &mut Draw2dCommandList,
    rect: Rect,
    state: &JogShuttleLearnPanelState,
    palette: PanelThemePalette,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: palette.card,
        stroke: palette.border,
        stroke_width: palette.outer_stroke_width,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 14.0, rect.origin.y + 10.0, rect.size.x - 28.0, 18.0),
        COPY_JOG_SECTION_TITLE,
        12.0,
        palette.text_primary,
    ));

    let wheel_area_h = (rect.size.y - 164.0).clamp(110.0, 210.0);
    let outer_r = (rect.size.x.min(wheel_area_h) * 0.42).max(40.0);
    let center = Vec2::new(
        rect.origin.x + rect.size.x * 0.5,
        rect.origin.y + 34.0 + wheel_area_h * 0.5,
    );

    cmds.push(Draw2dCommand::Circle {
        center,
        radius: outer_r,
        fill: palette.panel,
        stroke: palette.border_strong,
        stroke_width: 1.5,
        opacity: 1.0,
    });

    let shuttle_norm = (state.jog.shuttle_ring_permille as f32 / SHUTTLE_MAX_PERMILLE).clamp(-1.0, 1.0);
    let shuttle_angle = -PI * 0.5 + shuttle_norm * (PI * 0.75);
    let shuttle_tip = Vec2::new(
        center.x + shuttle_angle.cos() * (outer_r - 3.0),
        center.y + shuttle_angle.sin() * (outer_r - 3.0),
    );
    cmds.push(Draw2dCommand::Circle {
        center: shuttle_tip,
        radius: 4.5,
        fill: if shuttle_norm.abs() > 0.02 {
            palette.accent
        } else {
            palette.text_secondary
        },
        stroke: palette.transparent,
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let inner_r = outer_r * 0.72;
    cmds.push(Draw2dCommand::Circle {
        center,
        radius: inner_r,
        fill: palette.bg,
        stroke: palette.border,
        stroke_width: 1.2,
        opacity: 1.0,
    });

    let wheel_rad = (state.jog.wheel_angle_millideg.rem_euclid(360_000) as f32 / 1000.0)
        .to_radians()
        - PI * 0.5;
    let marker_end = Vec2::new(
        center.x + wheel_rad.cos() * (inner_r - 6.0),
        center.y + wheel_rad.sin() * (inner_r - 6.0),
    );
    cmds.push(Draw2dCommand::Line {
        start: center,
        end: marker_end,
        color: palette.accent,
        width: 2.5,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: marker_end,
        radius: 3.5,
        fill: palette.accent,
        stroke: palette.transparent,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center,
        radius: inner_r * 0.22,
        fill: palette.card,
        stroke: palette.border_strong,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for tick_idx in 0..8 {
        let angle = (tick_idx as f32) * (PI * 0.25);
        let p0 = Vec2::new(
            center.x + angle.cos() * (outer_r - 9.0),
            center.y + angle.sin() * (outer_r - 9.0),
        );
        let p1 = Vec2::new(
            center.x + angle.cos() * (outer_r - 3.0),
            center.y + angle.sin() * (outer_r - 3.0),
        );
        cmds.push(Draw2dCommand::Line {
            start: p0,
            end: p1,
            color: palette.divider,
            width: 1.0,
            opacity: 1.0,
        });
    }

    let tc_y = rect.origin.y + 38.0 + wheel_area_h;
    let tc_rect = Rect::new(rect.origin.x + 14.0, tc_y, rect.size.x - 28.0, 40.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: tc_rect,
        radii: [6.0; 4],
        fill: palette.bg,
        stroke: palette.border_strong,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(tc_rect.origin.x + 10.0, tc_rect.origin.y + 5.0, tc_rect.size.x - 20.0, 12.0),
        COPY_TIMECODE_LABEL,
        9.5,
        palette.text_secondary,
    ));
    let tc_text = format_timecode_bytes(&state.jog.timecode_text);
    cmds.push(Draw2dCommand::text(
        Rect::new(tc_rect.origin.x + 10.0, tc_rect.origin.y + 18.0, tc_rect.size.x - 20.0, 18.0),
        &tc_text,
        15.0,
        palette.accent,
    ));

    let bar_y = tc_y + 50.0;
    let speed_norm = (state.jog.speed_ratio_permille as f32 / SPEED_MAX_PERMILLE).clamp(-1.0, 1.0);
    let speed_text = format_speed_ratio_zh(state.jog.speed_ratio_permille);
    let half_w = (rect.size.x - 28.0) * 0.5;
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 14.0, bar_y, half_w, 13.0),
        COPY_SPEED_LABEL,
        10.0,
        palette.text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 14.0 + half_w, bar_y, half_w, 13.0),
        &speed_text,
        10.0,
        palette.text_primary,
    ));

    let track_rect = Rect::new(rect.origin.x + 14.0, bar_y + 16.0, rect.size.x - 28.0, 8.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: track_rect,
        radii: [4.0; 4],
        fill: palette.bg,
        stroke: palette.border,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let zero_x = track_rect.origin.x + track_rect.size.x * 0.5;
    let fill_w = (track_rect.size.x * 0.5 * speed_norm.abs()).max(0.0);
    let fill_x = if speed_norm >= 0.0 {
        zero_x
    } else {
        zero_x - fill_w
    };
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(fill_x, track_rect.origin.y + 1.0, fill_w, track_rect.size.y - 2.0),
        fill: palette.accent,
        stroke: palette.transparent,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(zero_x, track_rect.origin.y - 2.0),
        end: Vec2::new(zero_x, track_rect.origin.y + track_rect.size.y + 2.0),
        color: palette.border_strong,
        width: 1.0,
        opacity: 1.0,
    });

    let metrics_y = bar_y + 32.0;
    let angle_text = format!(
        "{COPY_WHEEL_ANGLE_LABEL} {} · {COPY_SHUTTLE_LABEL} {}",
        format_wheel_angle_zh(state.jog.wheel_angle_millideg),
        format_shuttle_permille_zh(state.jog.shuttle_ring_permille)
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 14.0, metrics_y, rect.size.x - 28.0, 14.0),
        &angle_text,
        9.5,
        palette.text_secondary,
    ));

    let hb_card_y = rect.origin.y + rect.size.y - 48.0;
    let hb_card = Rect::new(rect.origin.x + 14.0, hb_card_y, rect.size.x - 28.0, 36.0);
    let (hb_fg, hb_bg) = palette.heartbeat_colors(state.jog.heartbeat);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: hb_card,
        radii: [6.0; 4],
        fill: hb_bg,
        stroke: hb_fg,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let hb_line = format!(
        "{COPY_HEARTBEAT_SECTION_TITLE}：{} · {COPY_RTT_LABEL}：{}",
        format_heartbeat_badge_zh(state.jog.heartbeat),
        format_rtt_ms_zh(state.jog.heartbeat, state.jog.rtt_ms)
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(hb_card.origin.x + 10.0, hb_card.origin.y + 11.0, hb_card.size.x - 20.0, 14.0),
        &hb_line,
        10.0,
        hb_fg,
    ));
}

fn push_learn_table(
    cmds: &mut Draw2dCommandList,
    rect: Rect,
    state: &JogShuttleLearnPanelState,
    palette: PanelThemePalette,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: palette.card,
        stroke: palette.border,
        stroke_width: palette.outer_stroke_width,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 14.0, rect.origin.y + 10.0, rect.size.x - 140.0, 18.0),
        COPY_LEARN_SECTION_TITLE,
        12.0,
        palette.text_primary,
    ));

    let mode_w = 96.0;
    let mode_rect = Rect::new(
        rect.origin.x + rect.size.x - 14.0 - mode_w,
        rect.origin.y + 8.0,
        mode_w,
        22.0,
    );
    let (mode_fg, mode_bg) = if state.learning_active {
        (palette.accent, palette.accent_soft)
    } else {
        (palette.text_secondary, palette.panel)
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: mode_rect,
        radii: [11.0; 4],
        fill: mode_bg,
        stroke: mode_fg,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(mode_rect.origin.x + 10.0, mode_rect.origin.y + 4.0, mode_rect.size.x - 20.0, 14.0),
        if state.learning_active {
            COPY_LEARN_ACTIVE_BADGE
        } else {
            COPY_LEARN_IDLE_BADGE
        },
        10.0,
        mode_fg,
    ));

    let col_y = rect.origin.y + 36.0;
    let col_h = 22.0;
    let content_x = rect.origin.x + 12.0;
    let content_w = (rect.size.x - 24.0).max(200.0);
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(content_x, col_y, content_w, col_h),
        fill: palette.panel,
        stroke: palette.transparent,
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let c_slot = content_x + 8.0;
    let c_target = content_x + content_w * 0.10;
    let c_binding = content_x + content_w * 0.34;
    let c_curve = content_x + content_w * 0.56;
    let c_takeover = content_x + content_w * 0.71;
    let c_state = content_x + content_w * 0.85;

    cmds.push(Draw2dCommand::text(
        Rect::new(c_slot, col_y + 4.0, 44.0, 14.0),
        COPY_COL_SLOT,
        9.5,
        palette.text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(c_target, col_y + 4.0, content_w * 0.22, 14.0),
        COPY_COL_TARGET,
        9.5,
        palette.text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(c_binding, col_y + 4.0, content_w * 0.20, 14.0),
        COPY_COL_BINDING,
        9.5,
        palette.text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(c_curve, col_y + 4.0, content_w * 0.14, 14.0),
        COPY_COL_CURVE,
        9.5,
        palette.text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(c_takeover, col_y + 4.0, content_w * 0.13, 14.0),
        COPY_COL_TAKEOVER,
        9.5,
        palette.text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(c_state, col_y + 4.0, content_w * 0.14, 14.0),
        COPY_COL_STATE,
        9.5,
        palette.text_secondary,
    ));

    let rows_top = col_y + col_h + 6.0;
    let available_h = (rect.origin.y + rect.size.y - 12.0 - rows_top).max(40.0);

    if state.rows.is_empty() {
        let empty_rect = Rect::new(content_x, rows_top + 12.0, content_w, 64.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: empty_rect,
            radii: [6.0; 4],
            fill: palette.panel,
            stroke: palette.border,
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(empty_rect.origin.x + 16.0, empty_rect.origin.y + 14.0, empty_rect.size.x - 32.0, 16.0),
            COPY_EMPTY_TITLE,
            11.5,
            palette.text_primary,
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(empty_rect.origin.x + 16.0, empty_rect.origin.y + 34.0, empty_rect.size.x - 32.0, 14.0),
            COPY_EMPTY_HINT,
            10.0,
            palette.text_secondary,
        ));
        return;
    }

    let row_h = 26.0;
    let row_gap = 4.0;
    let max_by_height = ((available_h + row_gap) / (row_h + row_gap)).floor().max(1.0) as usize;
    let visible_count = state.rows.len().min(MAX_VISIBLE_LEARN_ROWS).min(max_by_height);

    for (idx, row) in state.rows.iter().take(visible_count).enumerate() {
        let ry = rows_top + idx as f32 * (row_h + row_gap);
        let row_rect = Rect::new(content_x, ry, content_w, row_h);
        push_learn_row(
            cmds,
            row_rect,
            row,
            c_slot,
            c_target,
            c_binding,
            c_curve,
            c_takeover,
            c_state,
            content_w,
            palette,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn push_learn_row(
    cmds: &mut Draw2dCommandList,
    row_rect: Rect,
    row: &LearnSlotRow,
    c_slot: f32,
    c_target: f32,
    c_binding: f32,
    c_curve: f32,
    c_takeover: f32,
    c_state: f32,
    content_w: f32,
    palette: PanelThemePalette,
) {
    let (state_fg, state_bg) = if row.has_conflict {
        (palette.error, palette.error_soft)
    } else if row.armed {
        (palette.warning, palette.warning_soft)
    } else {
        (palette.success, palette.success_soft)
    };

    cmds.push(Draw2dCommand::RoundedRect {
        rect: row_rect,
        radii: [5.0; 4],
        fill: palette.panel,
        stroke: if row.has_conflict || row.armed {
            state_fg
        } else {
            palette.border
        },
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(row_rect.origin.x + 1.0, row_rect.origin.y + 4.0, 3.0, row_rect.size.y - 8.0),
        fill: state_fg,
        stroke: palette.transparent,
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let ty = row_rect.origin.y + 6.0;
    let slot_text = format!("#{:02}", row.slot_index);
    cmds.push(Draw2dCommand::text(
        Rect::new(c_slot, ty, 40.0, 14.0),
        &slot_text,
        10.0,
        palette.text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(c_target, ty, content_w * 0.22, 14.0),
        &row.target_label_zh,
        10.0,
        palette.text_primary,
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(c_binding, ty, content_w * 0.20, 14.0),
        &row.binding_summary,
        9.5,
        palette.text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(c_curve, ty, content_w * 0.14, 14.0),
        row.curve_label_zh,
        9.5,
        palette.text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(c_takeover, ty, content_w * 0.13, 14.0),
        row.takeover_label_zh,
        9.5,
        palette.text_secondary,
    ));

    let pill_w = (content_w * 0.13).clamp(54.0, 74.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(c_state, row_rect.origin.y + 4.0, pill_w, 18.0),
        radii: [9.0; 4],
        fill: state_bg,
        stroke: state_fg,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(c_state + 6.0, ty, pill_w - 12.0, 14.0),
        format_row_state_zh(row.has_conflict, row.armed),
        9.0,
        state_fg,
    ));
}

fn push_footer(
    cmds: &mut Draw2dCommandList,
    rect: Rect,
    state: &JogShuttleLearnPanelState,
    palette: PanelThemePalette,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: palette.panel,
        stroke: palette.border,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let visible = state.rows.len().min(MAX_VISIBLE_LEARN_ROWS);
    let conflicts = count_row_conflicts(&state.rows);
    let summary = format_footer_summary_zh(visible, state.rows.len(), conflicts);
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 7.0, rect.size.x - 24.0, 14.0),
        &summary,
        9.5,
        palette.text_secondary,
    ));
}
