use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::interp_console_view::copy::{
    format_booth_count_subtitle, format_countdown_secs, format_floor_source_badge,
    format_footer_status, format_handover_text, format_open_mics_badge, format_relay_hop_label,
    format_seat_role_badge, format_seat_state_badge, lookup_copy,
};
use crate::views::interp_console_view::state::{
    BoothMatrixRowVm, ConsoleLayout, ConsoleViewport, HANDOVER_ALERT_THRESHOLD_SECS,
    INTERP_CONSOLE_MAX_DRAW_COMMANDS, InterpConsoleViewState, MAX_BOOTH_ROWS_RENDERED,
    MAX_QUEUE_CARDS_RENDERED, RenderStats, SeatQueueCardVm,
};
use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};

fn transparent_color() -> Draw2dColor {
    Draw2dColor::Token(Token::NONE)
}

#[must_use]
pub fn render_interp_console_view(
    state: &InterpConsoleViewState,
    viewport: ConsoleViewport,
    theme: DawThemeId,
) -> (Vec<Draw2dCommand>, RenderStats) {
    let tokens = StudioThemeTokens::for_theme(theme);
    let layout = ConsoleLayout::compute(viewport);
    let mut commands = Vec::with_capacity(720);

    push_chrome(&mut commands, state, &layout, tokens);
    let queue_cards_rendered = push_queue_panel(&mut commands, state, &layout, tokens);
    let booth_rows_rendered = push_booth_matrix_panel(&mut commands, state, &layout, tokens);
    push_footer(&mut commands, state, &layout, tokens);

    if commands.len() > INTERP_CONSOLE_MAX_DRAW_COMMANDS {
        commands.truncate(INTERP_CONSOLE_MAX_DRAW_COMMANDS);
    }

    let total_commands = commands.len();
    let stats = RenderStats {
        total_commands,
        queue_cards_rendered,
        booth_rows_rendered,
        within_budget: total_commands <= INTERP_CONSOLE_MAX_DRAW_COMMANDS,
    };
    (commands, stats)
}

fn push_chrome(
    commands: &mut Vec<Draw2dCommand>,
    state: &InterpConsoleViewState,
    layout: &ConsoleLayout,
    tokens: &StudioThemeTokens,
) {
    let transparent = transparent_color();
    commands.push(Draw2dCommand::Rect {
        rect: layout.root_rect,
        fill: tokens.surface.canvas.to_draw2d(),
        stroke: transparent,
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let header = layout.header_rect;
    commands.push(Draw2dCommand::RoundedRect {
        rect: header,
        radii: [8.0; 4],
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let title_text = if state.conference_title.is_empty() {
        lookup_copy("title").to_string()
    } else {
        format!("{} · {}", lookup_copy("title"), state.conference_title)
    };
    commands.push(Draw2dCommand::text(
        Rect::new(
            header.origin.x + 14.0,
            header.origin.y + 8.0,
            (header.size.x - 420.0).max(160.0),
            20.0,
        ),
        title_text,
        13.5,
        tokens.text.primary.to_draw2d(),
    ));
    commands.push(Draw2dCommand::text(
        Rect::new(
            header.origin.x + 14.0,
            header.origin.y + 30.0,
            (header.size.x - 420.0).max(160.0),
            16.0,
        ),
        format_booth_count_subtitle(state.booth_rows.len(), state.seat_queue.len()),
        10.0,
        tokens.text.secondary.to_draw2d(),
    ));

    let mics_badge_rect = Rect::new(
        layout.override_banner_rect.origin.x - 168.0,
        header.origin.y + 12.0,
        158.0,
        32.0,
    );
    commands.push(Draw2dCommand::RoundedRect {
        rect: mics_badge_rect,
        radii: [6.0; 4],
        fill: tokens.accent.soft.to_draw2d(),
        stroke: tokens.accent.selection_border.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    commands.push(Draw2dCommand::text(
        Rect::new(
            mics_badge_rect.origin.x + 10.0,
            mics_badge_rect.origin.y + 8.0,
            mics_badge_rect.size.x - 20.0,
            16.0,
        ),
        format_open_mics_badge(state.active_mic_count, state.max_open_mics),
        10.5,
        tokens.text.primary.to_draw2d(),
    ));

    let override_rect = layout.override_banner_rect;
    let override_fill = if state.chairman_override_active {
        tokens.status.error_soft.to_draw2d()
    } else {
        tokens.surface.card.to_draw2d()
    };
    let override_stroke = if state.chairman_override_active {
        tokens.status.error.to_draw2d()
    } else {
        tokens.border.strong.to_draw2d()
    };
    commands.push(Draw2dCommand::RoundedRect {
        rect: override_rect,
        radii: [6.0; 4],
        fill: override_fill,
        stroke: override_stroke,
        stroke_width: 1.2,
        opacity: 1.0,
    });
    commands.push(Draw2dCommand::text(
        Rect::new(
            override_rect.origin.x + 10.0,
            override_rect.origin.y + 8.0,
            override_rect.size.x - 20.0,
            16.0,
        ),
        lookup_copy("chairman_override"),
        10.5,
        if state.chairman_override_active {
            tokens.status.error.to_draw2d()
        } else {
            tokens.text.secondary.to_draw2d()
        },
    ));

    commands.push(Draw2dCommand::RoundedRect {
        rect: layout.tab_floor_rect,
        radii: [6.0; 4],
        fill: tokens.accent.selection_fill.to_draw2d(),
        stroke: tokens.accent.selection_border.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    commands.push(Draw2dCommand::text(
        Rect::new(
            layout.tab_floor_rect.origin.x + 10.0,
            layout.tab_floor_rect.origin.y + 6.0,
            layout.tab_floor_rect.size.x - 20.0,
            16.0,
        ),
        lookup_copy("tab_floor"),
        10.5,
        tokens.text.primary.to_draw2d(),
    ));

    commands.push(Draw2dCommand::RoundedRect {
        rect: layout.tab_relay_rect,
        radii: [6.0; 4],
        fill: tokens.surface.card.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    commands.push(Draw2dCommand::text(
        Rect::new(
            layout.tab_relay_rect.origin.x + 10.0,
            layout.tab_relay_rect.origin.y + 6.0,
            layout.tab_relay_rect.size.x - 20.0,
            16.0,
        ),
        lookup_copy("tab_relay"),
        10.5,
        tokens.text.secondary.to_draw2d(),
    ));

    let floor_pill = Rect::new(
        layout.tab_relay_rect.origin.x + layout.tab_relay_rect.size.x + 10.0,
        layout.tab_relay_rect.origin.y,
        176.0,
        layout.tab_relay_rect.size.y,
    );
    commands.push(Draw2dCommand::RoundedRect {
        rect: floor_pill,
        radii: [6.0; 4],
        fill: tokens.surface.overlay.to_draw2d(),
        stroke: transparent,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    commands.push(Draw2dCommand::text(
        Rect::new(
            floor_pill.origin.x + 10.0,
            floor_pill.origin.y + 6.0,
            floor_pill.size.x - 20.0,
            16.0,
        ),
        format_floor_source_badge(&state.floor_language_label),
        10.0,
        tokens.text.secondary.to_draw2d(),
    ));
}

fn push_queue_panel(
    commands: &mut Vec<Draw2dCommand>,
    state: &InterpConsoleViewState,
    layout: &ConsoleLayout,
    tokens: &StudioThemeTokens,
) -> usize {
    let panel = layout.queue_panel_rect;
    commands.push(Draw2dCommand::RoundedRect {
        rect: panel,
        radii: [8.0; 4],
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    commands.push(Draw2dCommand::text(
        Rect::new(
            panel.origin.x + 12.0,
            panel.origin.y + 10.0,
            panel.size.x - 24.0,
            18.0,
        ),
        lookup_copy("tab_floor"),
        11.5,
        tokens.text.primary.to_draw2d(),
    ));
    commands.push(Draw2dCommand::Line {
        start: Vec2::new(panel.origin.x + 10.0, panel.origin.y + 32.0),
        end: Vec2::new(panel.origin.x + panel.size.x - 10.0, panel.origin.y + 32.0),
        color: tokens.border.divider.to_draw2d(),
        width: 1.0,
        opacity: 1.0,
    });

    if state.seat_queue.is_empty() {
        let empty_rect = Rect::new(
            panel.origin.x + 14.0,
            panel.origin.y + 52.0,
            panel.size.x - 28.0,
            40.0,
        );
        commands.push(Draw2dCommand::RoundedRect {
            rect: empty_rect,
            radii: [6.0; 4],
            fill: tokens.surface.card.to_draw2d(),
            stroke: tokens.border.divider.to_draw2d(),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        commands.push(Draw2dCommand::text(
            Rect::new(
                empty_rect.origin.x + 10.0,
                empty_rect.origin.y + 12.0,
                empty_rect.size.x - 20.0,
                16.0,
            ),
            lookup_copy("empty_queue"),
            10.5,
            tokens.text.secondary.to_draw2d(),
        ));
        return 0;
    }

    let list_top = panel.origin.y + 40.0;
    let avail_h = (panel.size.y - 48.0).max(32.0);
    let count = state.seat_queue.len().min(MAX_QUEUE_CARDS_RENDERED);
    let row_gap = 4.0;
    let card_h =
        ((avail_h - row_gap * (count.saturating_sub(1) as f32)) / count as f32).clamp(22.0, 44.0);

    let mut rendered = 0usize;
    for seat in state.seat_queue.iter().take(count) {
        let y = list_top + rendered as f32 * (card_h + row_gap);
        push_seat_card(
            commands,
            seat,
            Rect::new(panel.origin.x + 10.0, y, panel.size.x - 20.0, card_h),
            state.chairman_override_active,
            tokens,
        );
        rendered += 1;
    }
    rendered
}

fn push_seat_card(
    commands: &mut Vec<Draw2dCommand>,
    seat: &SeatQueueCardVm,
    rect: Rect,
    override_active: bool,
    tokens: &StudioThemeTokens,
) {
    let suppressed = override_active && !seat.is_chairman;
    let stroke_color = if seat.is_chairman && override_active {
        tokens.status.error.to_draw2d()
    } else if seat.is_live && !suppressed {
        tokens.status.success.to_draw2d()
    } else {
        tokens.border.subtle.to_draw2d()
    };
    let fill_color = if suppressed {
        tokens.surface.canvas.to_draw2d()
    } else {
        tokens.surface.card.to_draw2d()
    };
    commands.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [5.0; 4],
        fill: fill_color,
        stroke: stroke_color,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let role_badge = format_seat_role_badge(seat.is_chairman);
    let state_badge = format_seat_state_badge(seat.is_live, suppressed);
    let dot_color = if suppressed {
        tokens.status.warning.to_draw2d()
    } else if seat.is_live {
        tokens.status.success.to_draw2d()
    } else {
        tokens.text.disabled.to_draw2d()
    };
    commands.push(Draw2dCommand::Circle {
        center: Vec2::new(rect.origin.x + 10.0, rect.origin.y + rect.size.y * 0.5),
        radius: 3.5,
        fill: dot_color,
        stroke: transparent_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    commands.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 20.0,
            rect.origin.y + 4.0,
            rect.size.x - 108.0,
            14.0,
        ),
        format!("{} · {} [{}]", role_badge, seat.seat_label, seat.delegation),
        9.5,
        tokens.text.primary.to_draw2d(),
    ));
    commands.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + rect.size.x - 84.0,
            rect.origin.y + 4.0,
            76.0,
            14.0,
        ),
        format!(
            "{} {}",
            state_badge,
            format_countdown_secs(seat.remaining_secs)
        ),
        9.0,
        if suppressed {
            tokens.status.warning.to_draw2d()
        } else if seat.is_live {
            tokens.status.success.to_draw2d()
        } else {
            tokens.text.secondary.to_draw2d()
        },
    ));
}

fn push_booth_matrix_panel(
    commands: &mut Vec<Draw2dCommand>,
    state: &InterpConsoleViewState,
    layout: &ConsoleLayout,
    tokens: &StudioThemeTokens,
) -> usize {
    let panel = layout.matrix_panel_rect;
    commands.push(Draw2dCommand::RoundedRect {
        rect: panel,
        radii: [8.0; 4],
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let header_y = panel.origin.y + 10.0;
    let x0 = panel.origin.x + 12.0;
    let inner_w = (panel.size.x - 24.0).max(200.0);
    commands.push(Draw2dCommand::text(
        Rect::new(x0, header_y, inner_w * 0.16, 16.0),
        lookup_copy("col_booth"),
        10.0,
        tokens.text.secondary.to_draw2d(),
    ));
    commands.push(Draw2dCommand::text(
        Rect::new(x0 + inner_w * 0.16, header_y, inner_w * 0.15, 16.0),
        lookup_copy("col_source"),
        10.0,
        tokens.text.secondary.to_draw2d(),
    ));
    commands.push(Draw2dCommand::text(
        Rect::new(x0 + inner_w * 0.31, header_y, inner_w * 0.15, 16.0),
        lookup_copy("col_relay"),
        10.0,
        tokens.text.secondary.to_draw2d(),
    ));
    commands.push(Draw2dCommand::text(
        Rect::new(x0 + inner_w * 0.46, header_y, inner_w * 0.34, 16.0),
        lookup_copy("col_outputs"),
        10.0,
        tokens.text.secondary.to_draw2d(),
    ));
    commands.push(Draw2dCommand::text(
        Rect::new(x0 + inner_w * 0.80, header_y, inner_w * 0.20, 16.0),
        lookup_copy("col_status"),
        10.0,
        tokens.text.secondary.to_draw2d(),
    ));
    commands.push(Draw2dCommand::Line {
        start: Vec2::new(x0, panel.origin.y + 30.0),
        end: Vec2::new(x0 + inner_w, panel.origin.y + 30.0),
        color: tokens.border.divider.to_draw2d(),
        width: 1.0,
        opacity: 1.0,
    });

    if state.booth_rows.is_empty() {
        let empty_rect = Rect::new(x0, panel.origin.y + 48.0, inner_w, 42.0);
        commands.push(Draw2dCommand::RoundedRect {
            rect: empty_rect,
            radii: [6.0; 4],
            fill: tokens.surface.card.to_draw2d(),
            stroke: tokens.border.divider.to_draw2d(),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        commands.push(Draw2dCommand::text(
            Rect::new(
                empty_rect.origin.x + 12.0,
                empty_rect.origin.y + 13.0,
                empty_rect.size.x - 24.0,
                16.0,
            ),
            lookup_copy("empty_booths"),
            10.5,
            tokens.text.secondary.to_draw2d(),
        ));
        return 0;
    }

    let list_top = panel.origin.y + 36.0;
    let avail_h = (panel.size.y - 44.0).max(32.0);
    let count = state.booth_rows.len().min(MAX_BOOTH_ROWS_RENDERED);
    let row_gap = 2.0;
    let row_h =
        ((avail_h - row_gap * (count.saturating_sub(1) as f32)) / count as f32).clamp(16.0, 28.0);

    let mut rendered = 0usize;
    for row in state.booth_rows.iter().take(count) {
        let y = list_top + rendered as f32 * (row_h + row_gap);
        let selected = state.selected_booth_id == Some(row.booth_id);
        push_booth_row(
            commands,
            row,
            Rect::new(x0, y, inner_w, row_h),
            selected,
            rendered,
            tokens,
        );
        rendered += 1;
    }
    rendered
}

fn push_booth_row(
    commands: &mut Vec<Draw2dCommand>,
    row: &BoothMatrixRowVm,
    rect: Rect,
    selected: bool,
    row_index: usize,
    tokens: &StudioThemeTokens,
) {
    let transparent = transparent_color();
    let row_fill = if selected {
        tokens.accent.selection_fill.to_draw2d()
    } else if row_index % 2 == 0 {
        tokens.surface.card.to_draw2d()
    } else {
        tokens.surface.overlay.to_draw2d()
    };
    let row_stroke = if selected {
        tokens.accent.selection_border.to_draw2d()
    } else {
        transparent
    };
    commands.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [4.0; 4],
        fill: row_fill,
        stroke: row_stroke,
        stroke_width: if selected { 1.0 } else { 0.0 },
        opacity: 1.0,
    });

    let text_y = rect.origin.y + (rect.size.y - 12.0).max(2.0) * 0.5;
    let mid_y = rect.origin.y + rect.size.y * 0.5;
    let x0 = rect.origin.x;
    let w = rect.size.x;
    let hop_color = match row.relay_hops {
        0 => tokens.status.success.to_draw2d(),
        1 => tokens.accent.primary.to_draw2d(),
        2 => tokens.status.warning.to_draw2d(),
        _ => tokens.status.error.to_draw2d(),
    };

    commands.push(Draw2dCommand::text(
        Rect::new(x0 + 6.0, text_y, w * 0.15, 12.0),
        format!("#{:02} {}", row.booth_id, row.booth_label),
        9.0,
        tokens.text.primary.to_draw2d(),
    ));
    commands.push(Draw2dCommand::text(
        Rect::new(x0 + w * 0.16, text_y, w * 0.14, 12.0),
        row.source_label.as_str(),
        9.0,
        tokens.text.secondary.to_draw2d(),
    ));

    let line_x0 = x0 + w * 0.305;
    let line_x1 = x0 + w * 0.335;
    commands.push(Draw2dCommand::Line {
        start: Vec2::new(line_x0, mid_y),
        end: Vec2::new(line_x1, mid_y),
        color: hop_color,
        width: 1.4,
        opacity: 1.0,
    });
    commands.push(Draw2dCommand::Circle {
        center: Vec2::new(line_x1, mid_y),
        radius: 2.5,
        fill: hop_color,
        stroke: transparent,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    commands.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(
            x0 + w * 0.345,
            rect.origin.y + 2.0,
            w * 0.105,
            (rect.size.y - 4.0).max(10.0),
        ),
        radii: [3.0; 4],
        fill: tokens.surface.canvas.to_draw2d(),
        stroke: hop_color,
        stroke_width: 0.8,
        opacity: 1.0,
    });
    commands.push(Draw2dCommand::text(
        Rect::new(x0 + w * 0.352, text_y, w * 0.095, 12.0),
        format_relay_hop_label(row.relay_hops),
        8.5,
        hop_color,
    ));

    let slot_w = (w * 0.106).max(32.0);
    let slot_h = (rect.size.y - 4.0).max(10.0);
    let slot_y = rect.origin.y + 2.0;
    let bus_labels = [
        (
            lookup_copy("booth_bus_a"),
            row.output_a_label.as_str(),
            tokens.accent.primary.to_draw2d(),
        ),
        (
            lookup_copy("booth_bus_b"),
            row.output_b_label.as_str(),
            tokens.border.subtle.to_draw2d(),
        ),
        (
            lookup_copy("booth_bus_c"),
            row.output_c_label.as_str(),
            tokens.border.divider.to_draw2d(),
        ),
    ];
    for (idx, (bus_name, ch_label, bus_stroke)) in bus_labels.iter().enumerate() {
        let sx = x0 + w * 0.46 + idx as f32 * (slot_w + 4.0);
        commands.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(sx, slot_y, slot_w, slot_h),
            radii: [3.0; 4],
            fill: tokens.surface.canvas.to_draw2d(),
            stroke: *bus_stroke,
            stroke_width: 0.8,
            opacity: 1.0,
        });
        commands.push(Draw2dCommand::text(
            Rect::new(sx + 4.0, text_y, slot_w - 8.0, 12.0),
            format!("{}:{}", bus_name, ch_label),
            8.0,
            tokens.text.primary.to_draw2d(),
        ));
    }

    let cough_color = if row.cough_muted {
        tokens.status.error.to_draw2d()
    } else {
        tokens.status.success.to_draw2d()
    };
    commands.push(Draw2dCommand::Circle {
        center: Vec2::new(x0 + w * 0.81, mid_y),
        radius: 3.0,
        fill: cough_color,
        stroke: transparent,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    commands.push(Draw2dCommand::text(
        Rect::new(x0 + w * 0.825, text_y, w * 0.085, 12.0),
        if row.cough_muted {
            lookup_copy("cough_active")
        } else {
            lookup_copy("cough_ready")
        },
        8.0,
        cough_color,
    ));

    let handover_alert = row.handover_remaining_secs <= HANDOVER_ALERT_THRESHOLD_SECS;
    commands.push(Draw2dCommand::text(
        Rect::new(x0 + w * 0.905, text_y, w * 0.09, 12.0),
        format_handover_text(row.handover_remaining_secs, HANDOVER_ALERT_THRESHOLD_SECS),
        8.0,
        if handover_alert {
            tokens.status.warning.to_draw2d()
        } else {
            tokens.text.secondary.to_draw2d()
        },
    ));
}

fn push_footer(
    commands: &mut Vec<Draw2dCommand>,
    state: &InterpConsoleViewState,
    layout: &ConsoleLayout,
    tokens: &StudioThemeTokens,
) {
    let footer = layout.footer_rect;
    commands.push(Draw2dCommand::RoundedRect {
        rect: footer,
        radii: [6.0; 4],
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    commands.push(Draw2dCommand::text(
        Rect::new(
            footer.origin.x + 12.0,
            footer.origin.y + 6.0,
            footer.size.x - 24.0,
            16.0,
        ),
        format_footer_status(state.chairman_override_active, state.selected_booth_id),
        9.5,
        if state.chairman_override_active {
            tokens.status.error.to_draw2d()
        } else {
            tokens.text.secondary.to_draw2d()
        },
    ));
}
