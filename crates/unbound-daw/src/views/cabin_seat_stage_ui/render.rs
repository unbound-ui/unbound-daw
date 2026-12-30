use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::cabin_seat_stage_ui::copy::{
    COPY_CHANNEL_BYPASSED, COPY_CHANNEL_ENABLED, COPY_INSPECTOR_TITLE, COPY_NO_CHANNEL_SELECTED,
    COPY_POLARITY_INVERTED, COPY_POLARITY_NORMAL, COPY_STAGE_FRONT, COPY_STAGE_LEFT,
    COPY_STAGE_REAR, COPY_STAGE_RIGHT, COPY_ZONE_ACTIVE, COPY_ZONE_MUTED, UI_COPY_CATALOG,
    format_channel_badge, format_delay_readout, format_header_summary, format_isolation_readout,
    format_trim_readout,
};
use crate::views::cabin_seat_stage_ui::state::{
    CABIN_SEAT_STAGE_DRAW2D_BUDGET, CabinSeatStageRenderStats, CabinSeatStageViewState,
    CabinStageLayout, MAX_AUTO_DELAY_MS, MAX_STAGE_SPEAKERS, MAX_STAGE_ZONES, MAX_TRIM_DB,
    MIN_TRIM_DB,
};
use crate::views::cabin_seat_stage_ui::theme_bridge::CabinSeatStageThemeBridge;
use crate::views::studio_theme::DawThemeId;

#[must_use]
pub fn build_cabin_seat_stage_commands(
    state: &CabinSeatStageViewState,
    theme_id: DawThemeId,
    viewport_w: f32,
    viewport_h: f32,
) -> (Vec<Draw2dCommand>, CabinSeatStageRenderStats) {
    let bridge = CabinSeatStageThemeBridge::for_theme(theme_id);
    let layout = CabinStageLayout::compute(viewport_w, viewport_h);
    let mut cmds = Vec::with_capacity(256);

    push_root_and_header(&mut cmds, state, &layout, &bridge);
    push_cabin_stage(&mut cmds, state, &layout, &bridge);
    push_inspector_panel(&mut cmds, state, &layout, &bridge);

    let raw_count = cmds.len();
    let within_budget = raw_count <= CABIN_SEAT_STAGE_DRAW2D_BUDGET;
    cmds.truncate(CABIN_SEAT_STAGE_DRAW2D_BUDGET);

    let stats = CabinSeatStageRenderStats {
        primitive_count: cmds.len(),
        within_budget,
    };
    (cmds, stats)
}

#[must_use]
pub fn render_cabin_seat_stage_primitives(
    state: &CabinSeatStageViewState,
    theme_id: DawThemeId,
    viewport_w: f32,
    viewport_h: f32,
) -> CabinSeatStageRenderStats {
    let (_cmds, stats) = build_cabin_seat_stage_commands(state, theme_id, viewport_w, viewport_h);
    stats
}

fn push_root_and_header(
    cmds: &mut Vec<Draw2dCommand>,
    state: &CabinSeatStageViewState,
    layout: &CabinStageLayout,
    bridge: &CabinSeatStageThemeBridge,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.root_rect,
        radii: [0.0; 4],
        fill: bridge.canvas_bg(),
        stroke: bridge.transparent(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.header_rect,
        radii: [8.0; 4],
        fill: bridge.header_bg(),
        stroke: bridge.card_border(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.header_rect.origin.x + 14.0,
            layout.header_rect.origin.y + 8.0,
            280.0,
            18.0,
        ),
        UI_COPY_CATALOG.panel_title,
        14.0,
        bridge.text_primary(),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.header_rect.origin.x + 14.0,
            layout.header_rect.origin.y + 26.0,
            320.0,
            14.0,
        ),
        &state.vehicle_profile_name,
        11.0,
        bridge.text_secondary(),
    ));

    let badge_w = 220.0;
    let badge_rect = Rect::new(
        layout.header_rect.origin.x + layout.header_rect.size.x - badge_w - 12.0,
        layout.header_rect.origin.y + 10.0,
        badge_w,
        24.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: badge_rect,
        radii: [6.0; 4],
        fill: bridge.accent_soft(),
        stroke: bridge.accent(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            badge_rect.origin.x + 10.0,
            badge_rect.origin.y + 5.0,
            badge_w - 20.0,
            14.0,
        ),
        format_header_summary(state.zones.len(), state.speakers.len()),
        11.0,
        bridge.text_primary(),
    ));
}

fn push_cabin_stage(
    cmds: &mut Vec<Draw2dCommand>,
    state: &CabinSeatStageViewState,
    layout: &CabinStageLayout,
    bridge: &CabinSeatStageThemeBridge,
) {
    let card = layout.stage_card_rect;
    let cabin = layout.cabin_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: card,
        radii: [8.0; 4],
        fill: bridge.card_bg(),
        stroke: bridge.border_strong(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(card.origin.x + 14.0, card.origin.y + 10.0, 260.0, 16.0),
        format!(
            "{}：{}",
            UI_COPY_CATALOG.focus_mode_label, state.focus_mode_label
        ),
        12.0,
        bridge.text_primary(),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: cabin,
        radii: [36.0, 36.0, 22.0, 22.0],
        fill: bridge.panel_bg(),
        stroke: bridge.border_strong(),
        stroke_width: 1.5,
        opacity: 1.0,
    });

    let center_x = cabin.origin.x + cabin.size.x * 0.5;
    let mid_y = cabin.origin.y + cabin.size.y * 0.5;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(center_x, cabin.origin.y + 8.0),
        end: Vec2::new(center_x, cabin.origin.y + cabin.size.y - 8.0),
        color: bridge.grid(),
        width: 0.8,
        opacity: 0.6,
    });
    for row_idx in 1..4usize {
        let ry = cabin.origin.y + cabin.size.y * (row_idx as f32 * 0.25);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(cabin.origin.x + 10.0, ry),
            end: Vec2::new(cabin.origin.x + cabin.size.x - 10.0, ry),
            color: bridge.grid(),
            width: 0.8,
            opacity: 0.45,
        });
    }

    cmds.push(Draw2dCommand::text(
        Rect::new(center_x - 20.0, cabin.origin.y - 18.0, 44.0, 14.0),
        COPY_STAGE_FRONT,
        10.0,
        bridge.text_secondary(),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            center_x - 20.0,
            cabin.origin.y + cabin.size.y + 4.0,
            44.0,
            14.0,
        ),
        COPY_STAGE_REAR,
        10.0,
        bridge.text_secondary(),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(cabin.origin.x - 36.0, mid_y - 7.0, 32.0, 14.0),
        COPY_STAGE_LEFT,
        10.0,
        bridge.text_secondary(),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(cabin.origin.x + cabin.size.x + 6.0, mid_y - 7.0, 32.0, 14.0),
        COPY_STAGE_RIGHT,
        10.0,
        bridge.text_secondary(),
    ));

    let ref_point = match state
        .zones
        .iter()
        .find(|z| z.is_selected)
        .or_else(|| state.zones.first())
    {
        Some(z) => Vec2::new(
            cabin.origin.x + z.norm_x.clamp(0.05, 0.95) * cabin.size.x,
            cabin.origin.y + z.norm_y.clamp(0.05, 0.95) * cabin.size.y,
        ),
        None => Vec2::new(center_x, mid_y),
    };

    for zone in state.zones.iter().take(MAX_STAGE_ZONES) {
        let zx = cabin.origin.x + zone.norm_x.clamp(0.05, 0.95) * cabin.size.x;
        let zy = cabin.origin.y + zone.norm_y.clamp(0.05, 0.95) * cabin.size.y;
        let zone_rect = Rect::new(zx - 30.0, zy - 22.0, 60.0, 44.0);

        cmds.push(Draw2dCommand::RoundedRect {
            rect: zone_rect,
            radii: [10.0; 4],
            fill: if zone.is_selected {
                bridge.selection()
            } else if zone.is_muted {
                bridge.warning_soft()
            } else {
                bridge.canvas_bg()
            },
            stroke: if zone.is_selected {
                bridge.accent()
            } else {
                bridge.isolation_color(zone.isolation_db)
            },
            stroke_width: if zone.is_selected { 1.8 } else { 1.1 },
            opacity: if zone.is_muted { 0.7 } else { 1.0 },
        });

        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(zx, zy),
            radius: 30.0,
            fill: bridge.transparent(),
            stroke: bridge.isolation_color(zone.isolation_db),
            stroke_width: 0.9,
            opacity: 0.45,
        });

        cmds.push(Draw2dCommand::text(
            Rect::new(zx - 24.0, zy - 12.0, 48.0, 12.0),
            &zone.zone_label,
            10.0,
            bridge.text_primary(),
        ));

        let status_text = if zone.is_muted {
            COPY_ZONE_MUTED
        } else {
            COPY_ZONE_ACTIVE
        };
        cmds.push(Draw2dCommand::text(
            Rect::new(zx - 24.0, zy + 2.0, 48.0, 11.0),
            format!("{} {:.0}", status_text, zone.isolation_db),
            8.5,
            bridge.text_secondary(),
        ));
    }

    for sp in state.speakers.iter().take(MAX_STAGE_SPEAKERS) {
        let sx = cabin.origin.x + sp.norm_x.clamp(0.03, 0.97) * cabin.size.x;
        let sy = cabin.origin.y + sp.norm_y.clamp(0.03, 0.97) * cabin.size.y;
        let is_selected = state.selected_channel == Some(sp.channel_index);

        if is_selected {
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(sx, sy),
                end: ref_point,
                color: bridge.accent(),
                width: 1.4,
                opacity: 0.85,
            });
            cmds.push(Draw2dCommand::Circle {
                center: Vec2::new(sx, sy),
                radius: 15.0,
                fill: bridge.transparent(),
                stroke: bridge.accent(),
                stroke_width: 1.2,
                opacity: 0.9,
            });
        }

        let node_fill = if !sp.enabled {
            bridge.canvas_bg()
        } else if is_selected {
            bridge.primary()
        } else if sp.polarity_inverted {
            bridge.warning_soft()
        } else {
            bridge.success_soft()
        };

        let node_stroke = if !sp.enabled {
            bridge.text_disabled()
        } else if sp.polarity_inverted {
            bridge.warning()
        } else if is_selected {
            bridge.accent()
        } else {
            bridge.success()
        };

        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(sx, sy),
            radius: 9.5,
            fill: node_fill,
            stroke: node_stroke,
            stroke_width: if is_selected { 1.8 } else { 1.2 },
            opacity: if sp.enabled { 1.0 } else { 0.55 },
        });

        cmds.push(Draw2dCommand::text(
            Rect::new(sx - 9.0, sy - 6.0, 18.0, 12.0),
            format!("{}", sp.channel_index),
            8.5,
            if is_selected {
                bridge.text_on_primary()
            } else {
                bridge.text_primary()
            },
        ));
    }
}

fn push_inspector_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &CabinSeatStageViewState,
    layout: &CabinStageLayout,
    bridge: &CabinSeatStageThemeBridge,
) {
    let card = layout.inspector_card_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: card,
        radii: [8.0; 4],
        fill: bridge.card_bg(),
        stroke: bridge.border_strong(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            card.origin.x + 12.0,
            card.origin.y + 10.0,
            card.size.x - 24.0,
            16.0,
        ),
        COPY_INSPECTOR_TITLE,
        12.5,
        bridge.text_primary(),
    ));

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(card.origin.x + 12.0, card.origin.y + 32.0),
        end: Vec2::new(card.origin.x + card.size.x - 12.0, card.origin.y + 32.0),
        color: bridge.divider(),
        width: 1.0,
        opacity: 1.0,
    });

    let inner_w = (card.size.x - 24.0).max(80.0);
    let mut y = card.origin.y + 42.0;

    if let Some(ch_idx) = state.selected_channel
        && let Some(sp) = state.speakers.iter().find(|s| s.channel_index == ch_idx)
    {
        cmds.push(Draw2dCommand::text(
            Rect::new(card.origin.x + 12.0, y, inner_w, 16.0),
            format_channel_badge(sp.channel_index, &sp.label),
            12.0,
            bridge.accent(),
        ));
        y += 24.0;

        let delay_ratio = (sp.auto_delay_ms / MAX_AUTO_DELAY_MS).clamp(0.0, 1.0);
        push_metric_bar(
            cmds,
            card.origin.x + 12.0,
            y,
            inner_w,
            UI_COPY_CATALOG.speaker_delay_label,
            &format_delay_readout(sp.auto_delay_ms),
            delay_ratio,
            bridge.accent(),
            bridge,
        );
        y += 42.0;

        let trim_ratio = ((sp.trim_db - MIN_TRIM_DB) / (MAX_TRIM_DB - MIN_TRIM_DB)).clamp(0.0, 1.0);
        push_metric_bar(
            cmds,
            card.origin.x + 12.0,
            y,
            inner_w,
            UI_COPY_CATALOG.speaker_trim_label,
            &format_trim_readout(sp.trim_db),
            trim_ratio,
            bridge.primary(),
            bridge,
        );
        y += 44.0;

        let polarity_pill = Rect::new(card.origin.x + 12.0, y, (inner_w - 8.0) * 0.5, 24.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: polarity_pill,
            radii: [5.0; 4],
            fill: if sp.polarity_inverted {
                bridge.warning_soft()
            } else {
                bridge.panel_bg()
            },
            stroke: if sp.polarity_inverted {
                bridge.warning()
            } else {
                bridge.border_subtle()
            },
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                polarity_pill.origin.x + 8.0,
                polarity_pill.origin.y + 5.0,
                polarity_pill.size.x - 16.0,
                14.0,
            ),
            format!(
                "{}: {}",
                UI_COPY_CATALOG.polarity_invert_label,
                if sp.polarity_inverted {
                    COPY_POLARITY_INVERTED
                } else {
                    COPY_POLARITY_NORMAL
                }
            ),
            9.5,
            bridge.text_primary(),
        ));

        let enable_pill = Rect::new(
            polarity_pill.origin.x + polarity_pill.size.x + 8.0,
            y,
            (inner_w - 8.0) * 0.5,
            24.0,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: enable_pill,
            radii: [5.0; 4],
            fill: if sp.enabled {
                bridge.success_soft()
            } else {
                bridge.panel_bg()
            },
            stroke: if sp.enabled {
                bridge.success()
            } else {
                bridge.text_disabled()
            },
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                enable_pill.origin.x + 8.0,
                enable_pill.origin.y + 5.0,
                enable_pill.size.x - 16.0,
                14.0,
            ),
            if sp.enabled {
                COPY_CHANNEL_ENABLED
            } else {
                COPY_CHANNEL_BYPASSED
            },
            9.5,
            bridge.text_primary(),
        ));
        y += 36.0;
    } else {
        cmds.push(Draw2dCommand::text(
            Rect::new(card.origin.x + 12.0, y, inner_w, 16.0),
            COPY_NO_CHANNEL_SELECTED,
            11.0,
            bridge.text_secondary(),
        ));
        y += 28.0;
    }

    cmds.push(Draw2dCommand::text(
        Rect::new(card.origin.x + 12.0, y, inner_w, 14.0),
        UI_COPY_CATALOG.headrest_isolation_label,
        11.0,
        bridge.text_primary(),
    ));
    y += 20.0;

    for zone in state.zones.iter().take(MAX_STAGE_ZONES) {
        if y + 28.0 > layout.footer_action_rect.origin.y - 8.0 {
            break;
        }
        let ratio = (zone.isolation_db / 24.0).clamp(0.0, 1.0);
        push_metric_bar(
            cmds,
            card.origin.x + 12.0,
            y,
            inner_w,
            &zone.zone_label,
            &format_isolation_readout(zone.isolation_db),
            ratio,
            bridge.isolation_color(zone.isolation_db),
            bridge,
        );
        y += 34.0;
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.footer_action_rect,
        radii: [6.0; 4],
        fill: bridge.primary(),
        stroke: bridge.accent(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.footer_action_rect.origin.x + 12.0,
            layout.footer_action_rect.origin.y + 8.0,
            layout.footer_action_rect.size.x - 24.0,
            16.0,
        ),
        UI_COPY_CATALOG.auto_align_action,
        11.5,
        bridge.text_on_primary(),
    ));
}

#[allow(clippy::too_many_arguments)]
fn push_metric_bar(
    cmds: &mut Vec<Draw2dCommand>,
    x: f32,
    y: f32,
    width: f32,
    label: &str,
    value_text: &str,
    ratio: f32,
    bar_color: unbound_ui::widgets::Draw2dColor,
    bridge: &CabinSeatStageThemeBridge,
) {
    cmds.push(Draw2dCommand::text(
        Rect::new(x, y, width * 0.58, 13.0),
        label,
        10.0,
        bridge.text_secondary(),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(x + width * 0.58, y, width * 0.42, 13.0),
        value_text,
        10.0,
        bridge.text_primary(),
    ));

    let track_rect = Rect::new(x, y + 16.0, width, 6.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: track_rect,
        radii: [3.0; 4],
        fill: bridge.panel_bg(),
        stroke: bridge.border_subtle(),
        stroke_width: 0.6,
        opacity: 1.0,
    });

    let fill_w = (width * ratio.clamp(0.0, 1.0)).max(2.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(x, y + 16.0, fill_w, 6.0),
        radii: [3.0; 4],
        fill: bar_color,
        stroke: bridge.transparent(),
        stroke_width: 0.0,
        opacity: 1.0,
    });
}
