use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::rtpc_transition_panel_ui::copy::{
    COPY_EMPTY_STINGERS, COPY_GROUP_STATE_BADGE, COPY_GROUP_SWITCH_BADGE,
    COPY_REGION_B_STATES_TITLE, COPY_REGION_B_STINGERS_TITLE, COPY_STINGER_PLAYING,
    COPY_STINGER_QUEUED, COPY_STINGER_READY,
};
use crate::views::rtpc_transition_panel_ui::state::{
    MAX_VISIBLE_STATE_CHIPS, MAX_VISIBLE_STINGERS, REGION_B_MAX_PRIMITIVES,
    RtpcTransitionPanelState,
};
use crate::views::rtpc_transition_panel_ui::theme_bridge::RtpcPanelColors;

pub fn push_state_matrix_commands(
    state: &RtpcTransitionPanelState,
    states_rect: Rect,
    stingers_rect: Rect,
    colors: &RtpcPanelColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();

    cmds.push(Draw2dCommand::RoundedRect {
        rect: states_rect,
        radii: [8.0; 4],
        fill: RtpcPanelColors::draw2d(colors.panel_bg),
        stroke: RtpcPanelColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            states_rect.origin.x + 12.0,
            states_rect.origin.y + 8.0,
            200.0,
            18.0,
        ),
        COPY_REGION_B_STATES_TITLE,
        12.5,
        RtpcPanelColors::draw2d(colors.text_primary),
    ));

    let state_items: Vec<_> = state
        .state_switch_buttons
        .iter()
        .filter(|b| !b.is_switch)
        .take(MAX_VISIBLE_STATE_CHIPS / 2)
        .collect();
    let switch_items: Vec<_> = state
        .state_switch_buttons
        .iter()
        .filter(|b| b.is_switch)
        .take(MAX_VISIBLE_STATE_CHIPS / 2)
        .collect();

    let row_gap = 10.0;
    let content_y = states_rect.origin.y + 34.0;
    let row_h = ((states_rect.size.y - 48.0 - row_gap) * 0.5).clamp(30.0, 52.0);
    let badge_w = 50.0;
    let chip_gap = 8.0;

    for (row_idx, (badge, items, is_switch)) in [
        (COPY_GROUP_STATE_BADGE, state_items, false),
        (COPY_GROUP_SWITCH_BADGE, switch_items, true),
    ]
    .into_iter()
    .enumerate()
    {
        let ry = content_y + (row_idx as f32) * (row_h + row_gap);
        let badge_rect = Rect::new(
            states_rect.origin.x + 12.0,
            ry + (row_h - 24.0) * 0.5,
            badge_w,
            24.0,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: badge_rect,
            radii: [4.0; 4],
            fill: RtpcPanelColors::draw2d(colors.card_bg),
            stroke: RtpcPanelColors::draw2d(colors.border_strong),
            stroke_width: 0.8,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                badge_rect.origin.x + 10.0,
                badge_rect.origin.y + 5.0,
                badge_w - 14.0,
                14.0,
            ),
            badge,
            10.5,
            RtpcPanelColors::draw2d(colors.text_secondary),
        ));

        let count = items.len();
        if count > 0 {
            let chips_x = badge_rect.origin.x + badge_w + 10.0;
            let avail_w = (states_rect.origin.x + states_rect.size.x
                - 12.0
                - chips_x
                - chip_gap * (count.saturating_sub(1) as f32))
                .max(120.0);
            let chip_w = avail_w / (count as f32);

            for (i, item) in items.iter().enumerate() {
                let cx = chips_x + (i as f32) * (chip_w + chip_gap);
                let chip_rect = Rect::new(cx, ry, chip_w, row_h);
                let (fill, border, dot_color) = if item.is_active {
                    if is_switch {
                        (
                            colors.switch_active_bg,
                            colors.switch_active_border,
                            colors.switch_active_border,
                        )
                    } else {
                        (
                            colors.state_active_bg,
                            colors.state_active_border,
                            colors.accent_primary,
                        )
                    }
                } else {
                    (colors.card_bg, colors.border_subtle, colors.border_strong)
                };

                cmds.push(Draw2dCommand::RoundedRect {
                    rect: chip_rect,
                    radii: [6.0; 4],
                    fill: RtpcPanelColors::draw2d(fill),
                    stroke: RtpcPanelColors::draw2d(border),
                    stroke_width: if item.is_active { 1.6 } else { 1.0 },
                    opacity: 1.0,
                });

                cmds.push(Draw2dCommand::Circle {
                    center: Vec2::new(cx + 12.0, ry + row_h * 0.5),
                    radius: if item.is_active { 3.5 } else { 2.5 },
                    fill: RtpcPanelColors::draw2d(dot_color),
                    stroke: RtpcPanelColors::draw2d(border),
                    stroke_width: 0.6,
                    opacity: 1.0,
                });

                cmds.push(Draw2dCommand::text(
                    Rect::new(
                        cx + 22.0,
                        ry + (row_h - 16.0) * 0.5,
                        (chip_w - 26.0).max(24.0),
                        16.0,
                    ),
                    &item.value_name_zh,
                    11.5,
                    RtpcPanelColors::draw2d(colors.text_primary),
                ));
            }
        }
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: stingers_rect,
        radii: [8.0; 4],
        fill: RtpcPanelColors::draw2d(colors.panel_bg),
        stroke: RtpcPanelColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            stingers_rect.origin.x + 12.0,
            stingers_rect.origin.y + 8.0,
            200.0,
            18.0,
        ),
        COPY_REGION_B_STINGERS_TITLE,
        12.5,
        RtpcPanelColors::draw2d(colors.text_primary),
    ));

    let stinger_count = state.stingers.len().min(MAX_VISIBLE_STINGERS);
    if stinger_count == 0 {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                stingers_rect.origin.x + 14.0,
                stingers_rect.origin.y + stingers_rect.size.y * 0.5 - 8.0,
                200.0,
                16.0,
            ),
            COPY_EMPTY_STINGERS,
            11.0,
            RtpcPanelColors::draw2d(colors.text_secondary),
        ));
        return cmds.len().saturating_sub(start_len);
    }

    let cols = 2usize;
    let rows = stinger_count.div_ceil(cols).max(1);
    let pad = 12.0;
    let gap = 8.0;
    let grid_y = stingers_rect.origin.y + 34.0;
    let cell_w = ((stingers_rect.size.x - pad * 2.0 - gap) * 0.5).max(80.0);
    let cell_h = ((stingers_rect.size.y - 46.0 - gap * (rows.saturating_sub(1) as f32))
        / (rows as f32))
        .clamp(30.0, 52.0);

    for (idx, stinger) in state.stingers.iter().take(stinger_count).enumerate() {
        let col = idx % cols;
        let row = idx / cols;
        let bx = stingers_rect.origin.x + pad + (col as f32) * (cell_w + gap);
        let by = grid_y + (row as f32) * (cell_h + gap);
        let btn_rect = Rect::new(bx, by, cell_w, cell_h);

        let (border, led_color, state_text) = if stinger.is_playing {
            (
                colors.stinger_playing,
                colors.stinger_playing,
                COPY_STINGER_PLAYING,
            )
        } else if stinger.is_queued {
            (
                colors.stinger_queued,
                colors.stinger_queued,
                COPY_STINGER_QUEUED,
            )
        } else {
            (
                colors.border_strong,
                colors.text_disabled,
                COPY_STINGER_READY,
            )
        };

        cmds.push(Draw2dCommand::RoundedRect {
            rect: btn_rect,
            radii: [6.0; 4],
            fill: RtpcPanelColors::draw2d(colors.card_bg),
            stroke: RtpcPanelColors::draw2d(border),
            stroke_width: if stinger.is_playing || stinger.is_queued {
                1.5
            } else {
                1.0
            },
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(bx + 12.0, by + cell_h * 0.36),
            radius: 4.0,
            fill: RtpcPanelColors::draw2d(led_color),
            stroke: RtpcPanelColors::draw2d(colors.border_subtle),
            stroke_width: 0.6,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::text(
            Rect::new(bx + 22.0, by + 5.0, (cell_w - 28.0).max(40.0), 16.0),
            &stinger.name_zh,
            11.5,
            RtpcPanelColors::draw2d(colors.text_primary),
        ));

        let sub = format!("{} · {}", stinger.sync_label_zh, state_text);
        cmds.push(Draw2dCommand::text(
            Rect::new(
                bx + 10.0,
                by + cell_h - 17.0,
                (cell_w - 16.0).max(40.0),
                14.0,
            ),
            &sub,
            9.5,
            RtpcPanelColors::draw2d(colors.text_secondary),
        ));
    }

    let emitted = cmds.len().saturating_sub(start_len);
    debug_assert!(emitted <= REGION_B_MAX_PRIMITIVES);
    emitted
}
