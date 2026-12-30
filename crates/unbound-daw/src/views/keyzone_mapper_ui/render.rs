use unbound_app::prelude::{Dim, RawNodeDesc, Role, ViewBuilder};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::keyzone_mapper_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_BTN_AUTO_FILL, COPY_BTN_KS_ALL, COPY_BTN_RELEASE_LAYER,
    COPY_BTN_RR_ALL, COPY_BTN_TUNE_DOWN, COPY_BTN_TUNE_UP, COPY_PANEL_SUBTITLE, COPY_PANEL_TITLE,
    format_rr_badge, format_selected_summary,
};
use crate::views::keyzone_mapper_ui::piano_keyboard::{
    append_piano_keyboard, hit_test_piano_keyboard,
};
use crate::views::keyzone_mapper_ui::state::{
    KeyzoneMapperAction, KeyzoneMapperLayout, KeyzoneMapperRenderStats, KeyzoneMapperUiState,
    MAX_KEYSWITCH_CHIPS,
};
use crate::views::keyzone_mapper_ui::theme_bridge::KeyzoneMapperThemeBridge;
use crate::views::keyzone_mapper_ui::zone_matrix_canvas::{
    append_zone_matrix, hit_test_zone_matrix,
};

pub const KEY_KEYZONE_MAPPER_ROOT: u64 = 0x4B5A_4D41_5050_0001;
pub const KEY_KEYZONE_MAPPER_CANVAS: u64 = 0x4B5A_4D41_5050_0002;

fn point_in_rect(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}

fn push_toolbar_button(
    rect: Rect,
    label: &str,
    active: bool,
    bridge: &KeyzoneMapperThemeBridge,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let fill = if active {
        bridge.control_active_bg
    } else {
        bridge.control_bg
    };
    let text_color = if active {
        bridge.text_on_accent
    } else {
        bridge.text_primary
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [4.0; 4],
        fill: KeyzoneMapperThemeBridge::draw(fill),
        stroke: KeyzoneMapperThemeBridge::draw(bridge.control_border),
        stroke_width: 0.75,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 6.0,
            rect.origin.y + 4.0,
            (rect.size.x - 12.0).max(8.0),
            13.0,
        ),
        label,
        9.5,
        KeyzoneMapperThemeBridge::draw(text_color),
    ));
}

fn append_toolbar(
    state: &KeyzoneMapperUiState,
    layout: &KeyzoneMapperLayout,
    bridge: &KeyzoneMapperThemeBridge,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let tb = layout.toolbar;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: tb,
        radii: [6.0; 4],
        fill: KeyzoneMapperThemeBridge::draw(bridge.toolbar_bg),
        stroke: KeyzoneMapperThemeBridge::draw(bridge.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(tb.origin.x + 10.0, tb.origin.y + 6.0, 120.0, 16.0),
        COPY_PANEL_TITLE,
        12.5,
        KeyzoneMapperThemeBridge::draw(bridge.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(tb.origin.x + 128.0, tb.origin.y + 8.0, 160.0, 14.0),
        COPY_PANEL_SUBTITLE,
        9.5,
        KeyzoneMapperThemeBridge::draw(bridge.text_secondary),
    ));

    let summary = format_selected_summary(
        state.selected_zone_ids.len(),
        state.selected_average_tune_cents(),
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(tb.origin.x + 288.0, tb.origin.y + 8.0, 220.0, 14.0),
        &summary,
        9.5,
        KeyzoneMapperThemeBridge::draw(bridge.text_secondary),
    ));

    push_toolbar_button(
        layout.btn_auto_fill,
        COPY_BTN_AUTO_FILL,
        false,
        bridge,
        cmds,
    );
    push_toolbar_button(
        layout.btn_tune_down,
        COPY_BTN_TUNE_DOWN,
        false,
        bridge,
        cmds,
    );
    push_toolbar_button(layout.btn_tune_up, COPY_BTN_TUNE_UP, false, bridge, cmds);
    push_toolbar_button(
        layout.btn_release_layer,
        COPY_BTN_RELEASE_LAYER,
        state.show_release_layer,
        bridge,
        cmds,
    );

    push_toolbar_button(
        layout.btn_ks_all,
        COPY_BTN_KS_ALL,
        state.active_keyswitch_group.is_none(),
        bridge,
        cmds,
    );
    for (idx, chip) in state
        .keyswitch_chips
        .iter()
        .take(MAX_KEYSWITCH_CHIPS)
        .enumerate()
    {
        let rect = layout.keyswitch_chip_rect(idx);
        if rect.origin.x + rect.size.x > layout.rr_legend_chip_rect(0).origin.x - 8.0 {
            break;
        }
        push_toolbar_button(rect, &chip.name_zh, chip.active, bridge, cmds);
    }

    for rr in 0u8..4 {
        let rect = layout.rr_legend_chip_rect(rr);
        let swatch = bridge.rr_swatch(rr);
        let active = state.filter_rr_group == Some(rr);
        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [4.0; 4],
            fill: KeyzoneMapperThemeBridge::draw(if active {
                bridge.control_active_bg
            } else {
                swatch.fill
            }),
            stroke: KeyzoneMapperThemeBridge::draw(if active {
                bridge.zone_selected_border
            } else {
                swatch.border
            }),
            stroke_width: if active { 1.5 } else { 0.75 },
            opacity: 1.0,
        });
        let label = format_rr_badge(rr);
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 5.0,
                rect.origin.y + 4.0,
                rect.size.x - 10.0,
                12.0,
            ),
            &label,
            8.5,
            KeyzoneMapperThemeBridge::draw(if active {
                bridge.text_on_accent
            } else {
                swatch.label
            }),
        ));
    }

    push_toolbar_button(
        layout.btn_rr_all,
        COPY_BTN_RR_ALL,
        state.filter_rr_group.is_none(),
        bridge,
        cmds,
    );

    cmds.len() - start_len
}

#[must_use]
pub fn build_keyzone_mapper_draw_commands(
    state: &KeyzoneMapperUiState,
    width_px: f32,
    height_px: f32,
) -> (Vec<Draw2dCommand>, KeyzoneMapperRenderStats) {
    let layout = KeyzoneMapperLayout::compute(width_px, height_px);
    let bridge = KeyzoneMapperThemeBridge::from_theme_id(state.theme_id);
    let mut cmds = Vec::with_capacity(512);

    cmds.push(Draw2dCommand::Rect {
        rect: layout.outer,
        fill: KeyzoneMapperThemeBridge::draw(bridge.panel_bg),
        stroke: Draw2dColor::Token(Token::NONE),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let toolbar_primitives = append_toolbar(state, &layout, &bridge, &mut cmds);
    let matrix_primitives =
        append_zone_matrix(state, layout.axis_left, layout.matrix, &bridge, &mut cmds);
    let keyboard_primitives = append_piano_keyboard(state, layout.keyboard, &bridge, &mut cmds);

    let stats = KeyzoneMapperRenderStats {
        total_primitives: cmds.len(),
        keyboard_primitives,
        matrix_primitives,
        toolbar_primitives,
    };
    (cmds, stats)
}

pub fn build_keyzone_mapper_view(
    state: &KeyzoneMapperUiState,
    width_px: f32,
    height_px: f32,
    view: &mut ViewBuilder<'_>,
) -> KeyzoneMapperRenderStats {
    let layout = KeyzoneMapperLayout::compute(width_px, height_px);
    let (cmds, stats) = build_keyzone_mapper_draw_commands(state, width_px, height_px);
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.outer.size.x))
        .height(Dim::px(layout.outer.size.y))
        .fill(Token::SURFACE.raw());
    view.container(KEY_KEYZONE_MAPPER_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_KEYZONE_MAPPER_CANVAS,
            Some(Vec2::new(layout.outer.size.x, layout.outer.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_KEYZONE_MAPPER_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });
    view.declare_semantic(KEY_KEYZONE_MAPPER_ROOT, Role::Group, COPY_ACC_ROOT);
    stats
}

#[must_use]
pub fn hit_test_keyzone_mapper(
    state: &KeyzoneMapperUiState,
    width_px: f32,
    height_px: f32,
    pointer_x: f32,
    pointer_y: f32,
) -> Option<KeyzoneMapperAction> {
    if !pointer_x.is_finite() || !pointer_y.is_finite() {
        return None;
    }
    let layout = KeyzoneMapperLayout::compute(width_px, height_px);

    if point_in_rect(layout.btn_auto_fill, pointer_x, pointer_y) {
        return Some(KeyzoneMapperAction::AutoFillSelectedGroup);
    }
    if point_in_rect(layout.btn_tune_down, pointer_x, pointer_y) {
        return Some(KeyzoneMapperAction::BatchAdjustTuneCents(-1));
    }
    if point_in_rect(layout.btn_tune_up, pointer_x, pointer_y) {
        return Some(KeyzoneMapperAction::BatchAdjustTuneCents(1));
    }
    if point_in_rect(layout.btn_release_layer, pointer_x, pointer_y) {
        return Some(KeyzoneMapperAction::ToggleReleaseLayer(
            !state.show_release_layer,
        ));
    }
    if point_in_rect(layout.btn_ks_all, pointer_x, pointer_y) {
        return Some(KeyzoneMapperAction::SelectKeyswitchGroup(None));
    }
    if point_in_rect(layout.btn_rr_all, pointer_x, pointer_y) {
        return Some(KeyzoneMapperAction::FilterRoundRobinGroup(None));
    }

    for (idx, chip) in state
        .keyswitch_chips
        .iter()
        .take(MAX_KEYSWITCH_CHIPS)
        .enumerate()
    {
        let rect = layout.keyswitch_chip_rect(idx);
        if rect.origin.x + rect.size.x > layout.rr_legend_chip_rect(0).origin.x - 8.0 {
            break;
        }
        if point_in_rect(rect, pointer_x, pointer_y) {
            return Some(KeyzoneMapperAction::SelectKeyswitchGroup(Some(
                chip.group_id,
            )));
        }
    }

    for rr in 0u8..4 {
        let rect = layout.rr_legend_chip_rect(rr);
        if point_in_rect(rect, pointer_x, pointer_y) {
            return Some(KeyzoneMapperAction::FilterRoundRobinGroup(Some(rr)));
        }
    }

    if let Some(action) = hit_test_zone_matrix(state, layout.matrix, pointer_x, pointer_y) {
        return Some(action);
    }

    if let Some(midi_key) = hit_test_piano_keyboard(state, layout.keyboard, pointer_x, pointer_y) {
        return Some(KeyzoneMapperAction::AuditionMidiKey {
            midi_key,
            velocity: 100,
        });
    }

    None
}
