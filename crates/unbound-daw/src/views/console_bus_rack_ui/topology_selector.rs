use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::console_bus_rack_ui::copy::{
    COPY_LABEL_ACTIVE_BADGE, COPY_LABEL_STANDBY_BADGE, COPY_LABEL_TRANSFORMER_DEPTH,
    COPY_SECTION_TOPOLOGY, COPY_SECTION_TOPOLOGY_HINT, format_percent_norm, topology_circuit_badge,
    topology_harmonic_summary, topology_name_label,
};
use crate::views::console_bus_rack_ui::state::{
    ConsoleBusRackState, ConsoleTopologyKind, TOPOLOGY_SELECTOR_MAX_PRIMITIVES,
};
use crate::views::console_bus_rack_ui::theme_bridge::ConsoleBusRackColors;

fn topology_accent(
    kind: ConsoleTopologyKind,
    colors: &ConsoleBusRackColors,
) -> crate::views::studio_theme::palette::Rgba8 {
    match kind {
        ConsoleTopologyKind::BritishVca => colors.topology_british,
        ConsoleTopologyKind::AmericanDiscrete => colors.topology_american,
        ConsoleTopologyKind::TubeBus => colors.topology_tube,
    }
}

pub fn push_topology_selector_commands(
    state: &ConsoleBusRackState,
    rect: Rect,
    colors: &ConsoleBusRackColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: ConsoleBusRackColors::draw2d(colors.panel_bg),
        stroke: ConsoleBusRackColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 8.0, 140.0, 18.0),
        COPY_SECTION_TOPOLOGY,
        12.0,
        ConsoleBusRackColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 154.0,
            rect.origin.y + 9.0,
            (rect.size.x - 166.0).max(200.0),
            16.0,
        ),
        COPY_SECTION_TOPOLOGY_HINT,
        10.0,
        ConsoleBusRackColors::draw2d(colors.text_secondary),
    ));

    let pad_x = 12.0;
    let gap = 10.0;
    let cards_y = rect.origin.y + 30.0;
    let cards_h = (rect.size.y - 38.0).max(76.0);
    let card_w = ((rect.size.x - pad_x * 2.0 - gap * 2.0) / 3.0).max(160.0);

    for (idx, kind) in ConsoleTopologyKind::ALL.iter().copied().enumerate() {
        let card_x = rect.origin.x + pad_x + idx as f32 * (card_w + gap);
        let card_rect = Rect::new(card_x, cards_y, card_w, cards_h);
        let selected = state.topology == kind;
        let accent = topology_accent(kind, colors);
        let card_fill = if selected {
            colors.overlay_bg
        } else {
            colors.card_bg
        };
        let card_stroke = if selected {
            colors.selection_border
        } else {
            colors.border_subtle
        };

        cmds.push(Draw2dCommand::RoundedRect {
            rect: card_rect,
            radii: [6.0; 4],
            fill: ConsoleBusRackColors::draw2d(card_fill),
            stroke: ConsoleBusRackColors::draw2d(card_stroke),
            stroke_width: if selected { 1.8 } else { 1.0 },
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(card_x + 1.0, cards_y + 1.0, card_w - 2.0, 3.5),
            radii: [4.0, 4.0, 0.0, 0.0],
            fill: ConsoleBusRackColors::draw2d(if selected {
                accent
            } else {
                colors.border_subtle
            }),
            stroke: ConsoleBusRackColors::draw2d(accent),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::text(
            Rect::new(card_x + 10.0, cards_y + 10.0, card_w - 80.0, 18.0),
            topology_name_label(kind),
            12.0,
            ConsoleBusRackColors::draw2d(colors.text_primary),
        ));

        let badge_w = 58.0;
        let badge_rect = Rect::new(
            card_x + card_w - badge_w - 10.0,
            cards_y + 9.0,
            badge_w,
            18.0,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: badge_rect,
            radii: [4.0; 4],
            fill: ConsoleBusRackColors::draw2d(if selected {
                colors.accent_primary
            } else {
                colors.panel_bg
            }),
            stroke: ConsoleBusRackColors::draw2d(if selected {
                colors.accent_primary
            } else {
                colors.control_border
            }),
            stroke_width: 0.8,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                badge_rect.origin.x + 7.0,
                badge_rect.origin.y + 2.5,
                44.0,
                14.0,
            ),
            if selected {
                COPY_LABEL_ACTIVE_BADGE
            } else {
                COPY_LABEL_STANDBY_BADGE
            },
            9.5,
            ConsoleBusRackColors::draw2d(if selected {
                colors.text_on_accent
            } else {
                colors.text_secondary
            }),
        ));

        cmds.push(Draw2dCommand::text(
            Rect::new(card_x + 10.0, cards_y + 31.0, card_w - 20.0, 15.0),
            topology_circuit_badge(kind),
            10.0,
            ConsoleBusRackColors::draw2d(accent),
        ));

        cmds.push(Draw2dCommand::text(
            Rect::new(card_x + 10.0, cards_y + 47.0, card_w - 20.0, 15.0),
            topology_harmonic_summary(kind),
            9.5,
            ConsoleBusRackColors::draw2d(colors.text_secondary),
        ));

        let depth = if selected {
            state.transformer_depth_norm.clamp(0.0, 1.0)
        } else {
            kind.nominal_transformer_depth()
        };
        let bar_y = cards_y + cards_h - 20.0;
        let label_w = 88.0;
        let pct_w = 34.0;
        let track_x = card_x + 10.0 + label_w;
        let track_w = (card_w - 20.0 - label_w - pct_w - 8.0).max(40.0);

        cmds.push(Draw2dCommand::text(
            Rect::new(card_x + 10.0, bar_y, label_w, 14.0),
            COPY_LABEL_TRANSFORMER_DEPTH,
            9.5,
            ConsoleBusRackColors::draw2d(colors.text_secondary),
        ));

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(track_x, bar_y + 3.0, track_w, 7.0),
            radii: [3.5; 4],
            fill: ConsoleBusRackColors::draw2d(colors.meter_track),
            stroke: ConsoleBusRackColors::draw2d(colors.control_border),
            stroke_width: 0.7,
            opacity: 1.0,
        });

        let fill_w = (track_w * depth).max(4.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(track_x, bar_y + 3.0, fill_w, 7.0),
            radii: [3.5; 4],
            fill: ConsoleBusRackColors::draw2d(if selected { accent } else { colors.accent_soft }),
            stroke: ConsoleBusRackColors::draw2d(accent),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        let pct_text = format_percent_norm(depth);
        cmds.push(Draw2dCommand::text(
            Rect::new(track_x + track_w + 6.0, bar_y, pct_w, 14.0),
            &pct_text,
            9.5,
            ConsoleBusRackColors::draw2d(colors.text_primary),
        ));
    }

    let count = cmds.len().saturating_sub(start_len);
    debug_assert!(count <= TOPOLOGY_SELECTOR_MAX_PRIMITIVES);
    count
}
