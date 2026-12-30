use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::console_bus_rack_ui::copy::{
    COPY_GROUP_BYPASS_OFF, COPY_GROUP_BYPASS_ON, COPY_GROUP_DRIVE_LABEL, COPY_GROUP_LINKED_OFF,
    COPY_GROUP_LINKED_ON, COPY_SECTION_GROUP_LINK, COPY_SECTION_GROUP_LINK_HINT,
    format_group_header, format_group_tracks_badge, format_signed_db, tape_formula_label,
};
use crate::views::console_bus_rack_ui::state::{
    ConsoleBusRackState, GROUP_LINK_RACK_MAX_PRIMITIVES, GroupLinkSlotVm, MAX_GROUP_LINK_SLOTS,
};
use crate::views::console_bus_rack_ui::theme_bridge::ConsoleBusRackColors;

fn push_group_slot_card(
    slot: &GroupLinkSlotVm,
    selected: bool,
    rect: Rect,
    colors: &ConsoleBusRackColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let accent = if slot.enabled && !slot.bypassed {
        colors.group_accent(slot.group_index)
    } else {
        colors.text_disabled
    };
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
        rect,
        radii: [6.0; 4],
        fill: ConsoleBusRackColors::draw2d(card_fill),
        stroke: ConsoleBusRackColors::draw2d(card_stroke),
        stroke_width: if selected { 1.8 } else { 1.0 },
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(
            rect.origin.x + 1.0,
            rect.origin.y + 1.0,
            rect.size.x - 2.0,
            4.0,
        ),
        radii: [4.0, 4.0, 0.0, 0.0],
        fill: ConsoleBusRackColors::draw2d(accent),
        stroke: ConsoleBusRackColors::draw2d(accent),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let inner_x = rect.origin.x + 8.0;
    let inner_w = (rect.size.x - 16.0).max(60.0);

    let header = format_group_header(slot.group_index);
    cmds.push(Draw2dCommand::text(
        Rect::new(inner_x, rect.origin.y + 10.0, inner_w - 40.0, 15.0),
        &header,
        10.5,
        ConsoleBusRackColors::draw2d(colors.text_primary),
    ));

    let tracks_badge = format_group_tracks_badge(slot.linked_track_count);
    let badge_w = 38.0;
    let badge_rect = Rect::new(
        rect.origin.x + rect.size.x - badge_w - 7.0,
        rect.origin.y + 9.0,
        badge_w,
        16.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: badge_rect,
        radii: [4.0; 4],
        fill: ConsoleBusRackColors::draw2d(colors.panel_bg),
        stroke: ConsoleBusRackColors::draw2d(colors.control_border),
        stroke_width: 0.7,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            badge_rect.origin.x + 5.0,
            badge_rect.origin.y + 2.0,
            badge_w - 8.0,
            13.0,
        ),
        &tracks_badge,
        9.0,
        ConsoleBusRackColors::draw2d(colors.text_secondary),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(inner_x, rect.origin.y + 29.0, inner_w, 16.0),
        &slot.label_zh,
        11.0,
        ConsoleBusRackColors::draw2d(if slot.bypassed {
            colors.text_disabled
        } else {
            colors.text_primary
        }),
    ));

    let link_rect = Rect::new(inner_x, rect.origin.y + 49.0, inner_w, 20.0);
    let link_active = slot.enabled && !slot.bypassed;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: link_rect,
        radii: [4.0; 4],
        fill: ConsoleBusRackColors::draw2d(if link_active {
            colors.accent_primary
        } else {
            colors.panel_bg
        }),
        stroke: ConsoleBusRackColors::draw2d(if link_active {
            colors.accent_primary
        } else {
            colors.control_border
        }),
        stroke_width: 0.9,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            link_rect.origin.x + 8.0,
            link_rect.origin.y + 3.5,
            inner_w - 16.0,
            14.0,
        ),
        if slot.enabled {
            COPY_GROUP_LINKED_ON
        } else {
            COPY_GROUP_LINKED_OFF
        },
        9.5,
        ConsoleBusRackColors::draw2d(if link_active {
            colors.text_on_accent
        } else {
            colors.text_secondary
        }),
    ));

    let meter_y = rect.origin.y + 77.0;
    let level = if slot.bus_level_norm.is_finite() {
        slot.bus_level_norm.clamp(0.0, 1.0)
    } else {
        0.0
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(inner_x, meter_y, inner_w, 8.0),
        radii: [4.0; 4],
        fill: ConsoleBusRackColors::draw2d(colors.meter_track),
        stroke: ConsoleBusRackColors::draw2d(colors.control_border),
        stroke_width: 0.6,
        opacity: 1.0,
    });
    let level_color = if slot.bypassed {
        colors.meter_off
    } else if level >= 0.85 {
        colors.meter_red
    } else if level >= 0.68 {
        colors.meter_yellow
    } else {
        colors.meter_green
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(inner_x, meter_y, (inner_w * level).max(3.0), 8.0),
        radii: [4.0; 4],
        fill: ConsoleBusRackColors::draw2d(level_color),
        stroke: ConsoleBusRackColors::draw2d(level_color),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let drive_label_y = rect.origin.y + 93.0;
    let drive_text = format_signed_db(slot.drive_trim_db, -6.0, 6.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(inner_x, drive_label_y, inner_w * 0.52, 14.0),
        COPY_GROUP_DRIVE_LABEL,
        9.0,
        ConsoleBusRackColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            inner_x + inner_w * 0.48,
            drive_label_y,
            inner_w * 0.52,
            14.0,
        ),
        &drive_text,
        9.0,
        ConsoleBusRackColors::draw2d(colors.text_primary),
    ));

    let trim_bar_y = rect.origin.y + 111.0;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(inner_x, trim_bar_y, inner_w, 7.0),
        radii: [3.5; 4],
        fill: ConsoleBusRackColors::draw2d(colors.meter_track),
        stroke: ConsoleBusRackColors::draw2d(colors.control_border),
        stroke_width: 0.6,
        opacity: 1.0,
    });
    let center_x = inner_x + inner_w * 0.5;
    let norm_trim = (slot.drive_trim_db.clamp(-6.0, 6.0) / 6.0) * (inner_w * 0.5);
    let (trim_x, trim_w) = if norm_trim >= 0.0 {
        (center_x, norm_trim.max(2.0))
    } else {
        (center_x + norm_trim, (-norm_trim).max(2.0))
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(trim_x, trim_bar_y, trim_w, 7.0),
        radii: [3.0; 4],
        fill: ConsoleBusRackColors::draw2d(accent),
        stroke: ConsoleBusRackColors::draw2d(accent),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(center_x, trim_bar_y - 1.5),
        end: Vec2::new(center_x, trim_bar_y + 8.5),
        color: ConsoleBusRackColors::draw2d(colors.border_strong),
        width: 1.0,
        opacity: 0.9,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(inner_x, rect.origin.y + 126.0, inner_w, 14.0),
        tape_formula_label(slot.formula_tag),
        9.0,
        ConsoleBusRackColors::draw2d(colors.text_secondary),
    ));

    let bypass_rect = Rect::new(inner_x, rect.origin.y + rect.size.y - 29.0, inner_w, 21.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: bypass_rect,
        radii: [4.0; 4],
        fill: ConsoleBusRackColors::draw2d(if slot.bypassed {
            colors.status_warning
        } else {
            colors.panel_bg
        }),
        stroke: ConsoleBusRackColors::draw2d(if slot.bypassed {
            colors.status_warning
        } else {
            colors.control_border
        }),
        stroke_width: 0.9,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            bypass_rect.origin.x + 8.0,
            bypass_rect.origin.y + 4.0,
            inner_w - 16.0,
            14.0,
        ),
        if slot.bypassed {
            COPY_GROUP_BYPASS_ON
        } else {
            COPY_GROUP_BYPASS_OFF
        },
        9.5,
        ConsoleBusRackColors::draw2d(if slot.bypassed {
            colors.canvas_bg
        } else {
            colors.text_primary
        }),
    ));
}

pub fn push_group_link_rack_commands(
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
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 8.0, 148.0, 18.0),
        COPY_SECTION_GROUP_LINK,
        12.0,
        ConsoleBusRackColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 162.0,
            rect.origin.y + 9.0,
            (rect.size.x - 174.0).max(200.0),
            16.0,
        ),
        COPY_SECTION_GROUP_LINK_HINT,
        10.0,
        ConsoleBusRackColors::draw2d(colors.text_secondary),
    ));

    let pad_x = 12.0;
    let gap = 8.0;
    let cards_y = rect.origin.y + 30.0;
    let cards_h = (rect.size.y - 38.0).max(150.0);
    let col_w = ((rect.size.x - pad_x * 2.0 - gap * (MAX_GROUP_LINK_SLOTS as f32 - 1.0))
        / MAX_GROUP_LINK_SLOTS as f32)
        .max(68.0);

    for idx in 0..MAX_GROUP_LINK_SLOTS {
        let col_x = rect.origin.x + pad_x + idx as f32 * (col_w + gap);
        let col_rect = Rect::new(col_x, cards_y, col_w, cards_h);
        push_group_slot_card(
            &state.groups[idx],
            state.selected_group == idx,
            col_rect,
            colors,
            cmds,
        );
    }

    let count = cmds.len().saturating_sub(start_len);
    debug_assert!(count <= GROUP_LINK_RACK_MAX_PRIMITIVES);
    count
}
