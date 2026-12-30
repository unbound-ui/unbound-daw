use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy::{
    COPY_ACTION_ALL_CLEAR, COPY_ACTION_FIREMAN_OVERRIDE, COPY_ACTION_TOGGLE_MUTE,
    COPY_ACTIVE_BADGE, COPY_EMPTY_FACILITY, COPY_LINE_SUPERVISION_LABEL, COPY_MUTED_BADGE,
    COPY_NO_ZONES, COPY_PANEL_TITLE,
};
use super::state::{
    PAVA_ZONE_MATRIX_MAX_VISIBLE_ZONES, PavaZoneCardVm, PavaZoneMatrixRenderStats,
    PavaZoneMatrixState,
};

pub const PAVA_ZONE_MATRIX_DRAW2D_BUDGET: usize = 1150;

const OUTER_PAD: f32 = 12.0;
const BANNER_HEIGHT: f32 = 64.0;
const FOOTER_HEIGHT: f32 = 54.0;
const SECTION_GAP: f32 = 10.0;
const CARD_GAP: f32 = 8.0;
const CARD_RADIUS: f32 = 8.0;
const PILL_RADIUS: f32 = 5.0;

fn transparent_color() -> Draw2dColor {
    Draw2dColor::Token(Token::NONE)
}

fn push_rounded_panel(
    commands: &mut Vec<Draw2dCommand>,
    rect: Rect,
    radius: f32,
    fill: Draw2dColor,
    stroke: Draw2dColor,
    stroke_width: f32,
) {
    commands.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [radius; 4],
        fill,
        stroke,
        stroke_width,
        opacity: 1.0,
    });
}

fn push_header_banner(
    commands: &mut Vec<Draw2dCommand>,
    state: &PavaZoneMatrixState,
    tokens: &StudioThemeTokens,
    banner_rect: Rect,
) {
    let banner_fill = if state.emergency_banner_active {
        tokens.status.error_soft.to_draw2d()
    } else {
        tokens.surface.panel.to_draw2d()
    };
    let banner_stroke = if state.emergency_banner_active {
        tokens.status.error.to_draw2d()
    } else {
        tokens.border.subtle.to_draw2d()
    };
    push_rounded_panel(
        commands,
        banner_rect,
        CARD_RADIUS,
        banner_fill,
        banner_stroke,
        if state.emergency_banner_active {
            2.0
        } else {
            1.0
        },
    );

    let indicator_color = if state.emergency_banner_active {
        tokens.status.error.to_draw2d()
    } else if state.faulted_zone_count > 0 {
        tokens.status.warning.to_draw2d()
    } else {
        tokens.status.success.to_draw2d()
    };

    commands.push(Draw2dCommand::Rect {
        rect: Rect::new(
            banner_rect.origin.x,
            banner_rect.origin.y + 8.0,
            4.0,
            (banner_rect.size.y - 16.0).max(4.0),
        ),
        fill: indicator_color,
        stroke: transparent_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    commands.push(Draw2dCommand::Circle {
        center: Vec2::new(
            banner_rect.origin.x + 22.0,
            banner_rect.origin.y + banner_rect.size.y * 0.5,
        ),
        radius: 6.0,
        fill: indicator_color,
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let title_w = (banner_rect.size.x * 0.48).max(120.0);
    commands.push(Draw2dCommand::text(
        Rect::new(
            banner_rect.origin.x + 36.0,
            banner_rect.origin.y + 10.0,
            title_w,
            22.0,
        ),
        COPY_PANEL_TITLE,
        15.0,
        tokens.text.primary.to_draw2d(),
    ));

    let facility_label = if state.facility_name.trim().is_empty() {
        COPY_EMPTY_FACILITY
    } else {
        state.facility_name.as_str()
    };
    let subtitle = format!("{} · {}", state.phase_label_zh, facility_label);
    commands.push(Draw2dCommand::text(
        Rect::new(
            banner_rect.origin.x + 36.0,
            banner_rect.origin.y + 34.0,
            (banner_rect.size.x * 0.62).max(140.0),
            20.0,
        ),
        subtitle,
        12.0,
        tokens.text.secondary.to_draw2d(),
    ));

    let pill_w = (banner_rect.size.x * 0.30).clamp(160.0, 290.0);
    let pill_rect = Rect::new(
        (banner_rect.origin.x + banner_rect.size.x - pill_w - 12.0).max(banner_rect.origin.x),
        banner_rect.origin.y + 14.0,
        pill_w,
        36.0,
    );
    push_rounded_panel(
        commands,
        pill_rect,
        PILL_RADIUS,
        tokens.lcd.background.to_draw2d(),
        tokens.lcd.border.to_draw2d(),
        1.0,
    );
    let summary_text = format!(
        "{}：故障 {} / 备机 {}",
        COPY_LINE_SUPERVISION_LABEL, state.faulted_zone_count, state.failover_zone_count
    );
    commands.push(Draw2dCommand::text(
        Rect::new(
            pill_rect.origin.x + 8.0,
            pill_rect.origin.y + 9.0,
            (pill_rect.size.x - 16.0).max(40.0),
            18.0,
        ),
        summary_text,
        11.0,
        tokens.lcd.primary_digits.to_draw2d(),
    ));
}

fn push_zone_card(
    commands: &mut Vec<Draw2dCommand>,
    zone: &PavaZoneCardVm,
    selected: bool,
    tokens: &StudioThemeTokens,
    card_rect: Rect,
) {
    let card_stroke = if selected {
        tokens.accent.selection_border.to_draw2d()
    } else if zone.emergency_active || zone.fault_detected {
        tokens.status.error.to_draw2d()
    } else if zone.failover_engaged {
        tokens.status.warning.to_draw2d()
    } else {
        tokens.border.control_border.to_draw2d()
    };
    let card_fill = if zone.emergency_active {
        tokens.status.error_soft.to_draw2d()
    } else if selected {
        tokens.accent.selection_fill.to_draw2d()
    } else {
        tokens.surface.card.to_draw2d()
    };

    push_rounded_panel(
        commands,
        card_rect,
        CARD_RADIUS,
        card_fill,
        card_stroke,
        if selected || zone.emergency_active {
            2.0
        } else {
            1.0
        },
    );

    let stripe_color = if zone.emergency_active || zone.fault_detected {
        tokens.status.error.to_draw2d()
    } else if zone.failover_engaged {
        tokens.status.warning.to_draw2d()
    } else {
        tokens.accent.primary.to_draw2d()
    };
    commands.push(Draw2dCommand::Rect {
        rect: Rect::new(
            card_rect.origin.x + 1.0,
            card_rect.origin.y + 1.0,
            (card_rect.size.x - 2.0).max(2.0),
            4.0,
        ),
        fill: stripe_color,
        stroke: transparent_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let inner_x = card_rect.origin.x + 10.0;
    let inner_w = (card_rect.size.x - 20.0).max(40.0);

    commands.push(Draw2dCommand::text(
        Rect::new(
            inner_x,
            card_rect.origin.y + 10.0,
            (inner_w * 0.62).max(24.0),
            18.0,
        ),
        zone.zone_name.clone(),
        12.5,
        tokens.text.primary.to_draw2d(),
    ));

    let badge_w = (inner_w * 0.36).clamp(50.0, 84.0);
    let badge_rect = Rect::new(
        card_rect.origin.x + card_rect.size.x - badge_w - 10.0,
        card_rect.origin.y + 9.0,
        badge_w,
        20.0,
    );
    let badge_fill = if zone.emergency_active {
        tokens.status.error.to_draw2d()
    } else {
        tokens.accent.soft.to_draw2d()
    };
    let badge_text_color = if zone.emergency_active {
        tokens.text.on_accent.to_draw2d()
    } else {
        tokens.text.primary.to_draw2d()
    };
    push_rounded_panel(
        commands,
        badge_rect,
        PILL_RADIUS,
        badge_fill,
        transparent_color(),
        0.0,
    );
    commands.push(Draw2dCommand::text(
        Rect::new(
            badge_rect.origin.x + 4.0,
            badge_rect.origin.y + 3.0,
            (badge_rect.size.x - 8.0).max(16.0),
            14.0,
        ),
        zone.priority_badge_zh.clone(),
        10.0,
        badge_text_color,
    ));

    commands.push(Draw2dCommand::text(
        Rect::new(inner_x, card_rect.origin.y + 32.0, inner_w, 16.0),
        zone.active_source_label_zh.clone(),
        11.0,
        tokens.text.secondary.to_draw2d(),
    ));

    let led_y = (card_rect.origin.y + card_rect.size.y - 22.0).max(card_rect.origin.y + 52.0);
    let led_a_color = if zone.fault_detected {
        tokens.status.error.to_draw2d()
    } else {
        tokens.status.success.to_draw2d()
    };
    let led_b_color = if zone.failover_engaged {
        tokens.status.warning.to_draw2d()
    } else if zone.fault_detected {
        tokens.status.error.to_draw2d()
    } else {
        tokens.status.success.to_draw2d()
    };

    commands.push(Draw2dCommand::Circle {
        center: Vec2::new(inner_x + 5.0, led_y),
        radius: 4.0,
        fill: led_a_color,
        stroke: transparent_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    commands.push(Draw2dCommand::Circle {
        center: Vec2::new(inner_x + 17.0, led_y),
        radius: 4.0,
        fill: led_b_color,
        stroke: transparent_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    commands.push(Draw2dCommand::text(
        Rect::new(
            inner_x + 26.0,
            led_y - 8.0,
            (inner_w - 86.0).max(32.0),
            16.0,
        ),
        zone.line_status_zh.clone(),
        10.5,
        tokens.text.secondary.to_draw2d(),
    ));

    let mute_w = 52.0_f32.min(inner_w * 0.45);
    let mute_rect = Rect::new(
        card_rect.origin.x + card_rect.size.x - mute_w - 10.0,
        led_y - 10.0,
        mute_w,
        20.0,
    );
    let (mute_fill, mute_text, mute_text_color) = if zone.muted {
        (
            tokens.status.warning_soft.to_draw2d(),
            COPY_MUTED_BADGE,
            tokens.status.warning.to_draw2d(),
        )
    } else {
        (
            tokens.status.success_soft.to_draw2d(),
            COPY_ACTIVE_BADGE,
            tokens.status.success.to_draw2d(),
        )
    };
    push_rounded_panel(
        commands,
        mute_rect,
        PILL_RADIUS,
        mute_fill,
        tokens.border.subtle.to_draw2d(),
        1.0,
    );
    commands.push(Draw2dCommand::text(
        Rect::new(
            mute_rect.origin.x + 4.0,
            mute_rect.origin.y + 3.0,
            (mute_rect.size.x - 8.0).max(16.0),
            14.0,
        ),
        mute_text,
        10.0,
        mute_text_color,
    ));
}

fn push_footer_control_bar(
    commands: &mut Vec<Draw2dCommand>,
    state: &PavaZoneMatrixState,
    tokens: &StudioThemeTokens,
    footer_rect: Rect,
    rendered_zones: usize,
) {
    commands.push(Draw2dCommand::Line {
        start: Vec2::new(footer_rect.origin.x, footer_rect.origin.y - 4.0),
        end: Vec2::new(
            footer_rect.origin.x + footer_rect.size.x,
            footer_rect.origin.y - 4.0,
        ),
        color: tokens.border.divider.to_draw2d(),
        width: 1.0,
        opacity: 1.0,
    });

    push_rounded_panel(
        commands,
        footer_rect,
        CARD_RADIUS,
        tokens.surface.panel.to_draw2d(),
        tokens.border.strong.to_draw2d(),
        1.0,
    );

    let btn_h = (footer_rect.size.y - 16.0).max(20.0);
    let btn_y = footer_rect.origin.y + 8.0;
    let override_w = (footer_rect.size.x * 0.24).clamp(110.0, 190.0);
    let clear_w = (footer_rect.size.x * 0.20).clamp(96.0, 160.0);
    let mute_w = (footer_rect.size.x * 0.20).clamp(96.0, 160.0);

    let override_rect = Rect::new(footer_rect.origin.x + 12.0, btn_y, override_w, btn_h);
    let override_fill = if state.fireman_override_engaged {
        tokens.status.error.to_draw2d()
    } else {
        tokens.status.error_soft.to_draw2d()
    };
    let override_text = if state.fireman_override_engaged {
        tokens.text.on_accent.to_draw2d()
    } else {
        tokens.status.error.to_draw2d()
    };
    push_rounded_panel(
        commands,
        override_rect,
        PILL_RADIUS,
        override_fill,
        tokens.status.error.to_draw2d(),
        1.5,
    );
    commands.push(Draw2dCommand::text(
        Rect::new(
            override_rect.origin.x + 8.0,
            override_rect.origin.y + 9.0,
            (override_rect.size.x - 16.0).max(32.0),
            18.0,
        ),
        COPY_ACTION_FIREMAN_OVERRIDE,
        12.0,
        override_text,
    ));

    let clear_rect = Rect::new(
        override_rect.origin.x + override_rect.size.x + 10.0,
        btn_y,
        clear_w,
        btn_h,
    );
    push_rounded_panel(
        commands,
        clear_rect,
        PILL_RADIUS,
        tokens.status.success_soft.to_draw2d(),
        tokens.status.success.to_draw2d(),
        1.0,
    );
    commands.push(Draw2dCommand::text(
        Rect::new(
            clear_rect.origin.x + 8.0,
            clear_rect.origin.y + 9.0,
            (clear_rect.size.x - 16.0).max(32.0),
            18.0,
        ),
        COPY_ACTION_ALL_CLEAR,
        12.0,
        tokens.status.success.to_draw2d(),
    ));

    let mute_rect = Rect::new(
        clear_rect.origin.x + clear_rect.size.x + 10.0,
        btn_y,
        mute_w,
        btn_h,
    );
    push_rounded_panel(
        commands,
        mute_rect,
        PILL_RADIUS,
        tokens.accent.soft.to_draw2d(),
        tokens.border.control_border.to_draw2d(),
        1.0,
    );
    commands.push(Draw2dCommand::text(
        Rect::new(
            mute_rect.origin.x + 8.0,
            mute_rect.origin.y + 9.0,
            (mute_rect.size.x - 16.0).max(32.0),
            18.0,
        ),
        COPY_ACTION_TOGGLE_MUTE,
        12.0,
        tokens.text.primary.to_draw2d(),
    ));

    let status_x = mute_rect.origin.x + mute_rect.size.x + 14.0;
    let status_w = (footer_rect.origin.x + footer_rect.size.x - status_x - 12.0).max(0.0);
    if status_w >= 80.0 {
        let status_summary = format!(
            "已显示分区 {} / {} · 故障 {} · 备机 {}",
            rendered_zones,
            PAVA_ZONE_MATRIX_MAX_VISIBLE_ZONES,
            state.faulted_zone_count,
            state.failover_zone_count
        );
        commands.push(Draw2dCommand::text(
            Rect::new(status_x, btn_y + 10.0, status_w, 18.0),
            status_summary,
            11.0,
            tokens.text.secondary.to_draw2d(),
        ));
    }
}

#[must_use]
pub fn build_pava_zone_matrix_commands(
    state: &PavaZoneMatrixState,
    theme_id: DawThemeId,
    viewport_w: f32,
    viewport_h: f32,
) -> (Vec<Draw2dCommand>, PavaZoneMatrixRenderStats) {
    if !viewport_w.is_finite() || !viewport_h.is_finite() || viewport_w <= 0.0 || viewport_h <= 0.0
    {
        return (
            Vec::new(),
            PavaZoneMatrixRenderStats {
                primitive_count: 0,
                rendered_zones: 0,
                within_budget: true,
            },
        );
    }

    let tokens = StudioThemeTokens::for_theme(theme_id);
    let visible = state.visible_zones();
    let rendered_zones = visible.len();

    let mut commands = Vec::with_capacity(24 + rendered_zones * 13);
    commands.push(Draw2dCommand::Rect {
        rect: Rect::new(0.0, 0.0, viewport_w, viewport_h),
        fill: tokens.surface.canvas.to_draw2d(),
        stroke: transparent_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let inner_w = (viewport_w - OUTER_PAD * 2.0).max(1.0);
    let banner_rect = Rect::new(
        OUTER_PAD,
        OUTER_PAD,
        inner_w,
        BANNER_HEIGHT.min(viewport_h * 0.25),
    );
    push_header_banner(&mut commands, state, tokens, banner_rect);

    let footer_h = FOOTER_HEIGHT.min(viewport_h * 0.20);
    let footer_rect = Rect::new(
        OUTER_PAD,
        (viewport_h - OUTER_PAD - footer_h)
            .max(banner_rect.origin.y + banner_rect.size.y + SECTION_GAP),
        inner_w,
        footer_h,
    );

    let grid_top = banner_rect.origin.y + banner_rect.size.y + SECTION_GAP;
    let grid_h = (footer_rect.origin.y - SECTION_GAP - grid_top).max(1.0);

    if rendered_zones == 0 {
        let empty_rect = Rect::new(OUTER_PAD, grid_top, inner_w, grid_h);
        push_rounded_panel(
            &mut commands,
            empty_rect,
            CARD_RADIUS,
            tokens.surface.card.to_draw2d(),
            tokens.border.subtle.to_draw2d(),
            1.0,
        );
        commands.push(Draw2dCommand::text(
            Rect::new(
                empty_rect.origin.x + 16.0,
                empty_rect.origin.y + grid_h * 0.5 - 10.0,
                (empty_rect.size.x - 32.0).max(40.0),
                20.0,
            ),
            COPY_NO_ZONES,
            13.0,
            tokens.text.secondary.to_draw2d(),
        ));
    } else {
        let cols: usize = if viewport_w >= 840.0 {
            4
        } else if viewport_w >= 480.0 {
            2
        } else {
            1
        };
        let rows = rendered_zones.div_ceil(cols);
        let cell_w =
            ((inner_w - CARD_GAP * (cols.saturating_sub(1) as f32)) / (cols as f32)).max(60.0);
        let cell_h =
            ((grid_h - CARD_GAP * (rows.saturating_sub(1) as f32)) / (rows as f32)).max(56.0);

        for (index, zone) in visible.iter().enumerate() {
            let col = index % cols;
            let row = index / cols;
            let card_rect = Rect::new(
                OUTER_PAD + (col as f32) * (cell_w + CARD_GAP),
                grid_top + (row as f32) * (cell_h + CARD_GAP),
                cell_w,
                cell_h,
            );
            let selected = state.selected_zone_index == Some(index);
            push_zone_card(&mut commands, zone, selected, tokens, card_rect);
        }
    }

    push_footer_control_bar(&mut commands, state, tokens, footer_rect, rendered_zones);

    let primitive_count = commands.len();
    let stats = PavaZoneMatrixRenderStats {
        primitive_count,
        rendered_zones,
        within_budget: primitive_count <= PAVA_ZONE_MATRIX_DRAW2D_BUDGET,
    };
    (commands, stats)
}
