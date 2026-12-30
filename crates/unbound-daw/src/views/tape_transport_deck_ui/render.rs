use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::studio_theme::ssot::DawThemeId;
use crate::views::tape_transport_deck_ui::analog_vu_meter::push_analog_vu_meter_commands;
use crate::views::tape_transport_deck_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_CALIBRATE_ACTIVE, COPY_CALIBRATE_IDLE, COPY_COMPARE_OFF,
    COPY_COMPARE_ON, COPY_VIEW_TITLE, format_formula_badge,
};
use crate::views::tape_transport_deck_ui::hysteresis_curve_panel::push_hysteresis_curve_panel_commands;
use crate::views::tape_transport_deck_ui::reel_canvas::push_reel_canvas_commands;
use crate::views::tape_transport_deck_ui::state::{
    PointerPhase, TAPE_TRANSPORT_DECK_MAX_PRIMITIVES, TapeFormulaVm, TapeSpeedIps,
    TapeTransportDeckAction, TapeTransportDeckLayout, TapeTransportDeckRenderStats,
    TapeTransportDeckState,
};
use crate::views::tape_transport_deck_ui::theme_bridge::TapeDeckColors;

const fn canvas_key(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    hash
}

pub const KEY_TAPE_TRANSPORT_DECK_ROOT: u64 = canvas_key("daw_tape_transport_deck_root");
pub const KEY_TAPE_TRANSPORT_DECK_CANVAS: u64 = canvas_key("daw_tape_transport_deck_canvas");

#[must_use]
pub fn build_tape_transport_deck_commands_with_stats(
    state: &TapeTransportDeckState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> (Vec<Draw2dCommand>, TapeTransportDeckRenderStats) {
    let layout = TapeTransportDeckLayout::compute(viewport_size);
    let colors = TapeDeckColors::for_theme(theme_id);
    let mut cmds = Vec::with_capacity(640);

    let chrome_start = cmds.len();
    push_header_and_footer(&mut cmds, state, &layout, &colors);
    let chrome_primitives = cmds.len().saturating_sub(chrome_start);

    let reel_primitives = push_reel_canvas_commands(state, &layout, &colors, &mut cmds);
    let vu_primitives = push_analog_vu_meter_commands(state, &layout, &colors, &mut cmds);
    let curve_primitives = push_hysteresis_curve_panel_commands(state, &layout, &colors, &mut cmds);

    cmds.truncate(TAPE_TRANSPORT_DECK_MAX_PRIMITIVES);
    let total_primitives = cmds.len();

    (
        cmds,
        TapeTransportDeckRenderStats {
            chrome_primitives,
            reel_primitives,
            vu_primitives,
            curve_primitives,
            total_primitives,
        },
    )
}

#[must_use]
pub fn build_tape_transport_deck_commands(
    state: &TapeTransportDeckState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> Vec<Draw2dCommand> {
    build_tape_transport_deck_commands_with_stats(state, viewport_size, theme_id).0
}

pub fn build_tape_transport_deck_view(
    state: &TapeTransportDeckState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> usize {
    let layout = TapeTransportDeckLayout::compute(viewport_size);
    let colors = TapeDeckColors::for_theme(state.theme_id);
    let (cmds, stats) =
        build_tape_transport_deck_commands_with_stats(state, viewport_size, state.theme_id);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_rect.size.x))
        .height(Dim::px(layout.root_rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_TAPE_TRANSPORT_DECK_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_TAPE_TRANSPORT_DECK_CANVAS,
            Some(Vec2::new(layout.root_rect.size.x, layout.root_rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_TAPE_TRANSPORT_DECK_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_TAPE_TRANSPORT_DECK_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    stats.total_primitives
}

#[must_use]
pub fn handle_pointer_event(
    viewport_size: Vec2,
    pointer_pos: Vec2,
    phase: PointerPhase,
) -> Option<TapeTransportDeckAction> {
    if phase != PointerPhase::Down {
        return None;
    }
    let layout = TapeTransportDeckLayout::compute(viewport_size);

    for (idx, speed) in TapeSpeedIps::ALL.iter().enumerate() {
        if rect_contains(layout.speed_rects[idx], pointer_pos.x, pointer_pos.y) {
            return Some(TapeTransportDeckAction::SetSpeed(*speed));
        }
    }
    for (idx, formula) in TapeFormulaVm::ALL.iter().enumerate() {
        if rect_contains(layout.formula_rects[idx], pointer_pos.x, pointer_pos.y) {
            return Some(TapeTransportDeckAction::SetFormula(*formula));
        }
    }
    if rect_contains(layout.compare_toggle_rect, pointer_pos.x, pointer_pos.y) {
        return Some(TapeTransportDeckAction::ToggleBaselineCompare);
    }
    if rect_contains(layout.calibrate_btn_rect, pointer_pos.x, pointer_pos.y) {
        return Some(TapeTransportDeckAction::TriggerCalibration);
    }
    None
}

fn push_header_and_footer(
    cmds: &mut Vec<Draw2dCommand>,
    state: &TapeTransportDeckState,
    layout: &TapeTransportDeckLayout,
    colors: &TapeDeckColors,
) {
    cmds.push(Draw2dCommand::Rect {
        rect: layout.root_rect,
        fill: TapeDeckColors::draw2d(colors.canvas_bg),
        stroke: TapeDeckColors::draw2d(colors.canvas_bg),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let header = layout.header_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: header,
        radii: [8.0; 4],
        fill: TapeDeckColors::draw2d(colors.header_bg),
        stroke: TapeDeckColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(header.origin.x + 14.0, header.origin.y + 10.0, 224.0, 18.0),
        COPY_VIEW_TITLE,
        14.0,
        TapeDeckColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(header.origin.x + 14.0, header.origin.y + 30.0, 224.0, 14.0),
        format_formula_badge(state.formula.label_zh()),
        10.0,
        TapeDeckColors::draw2d(colors.text_secondary),
    ));

    for (idx, formula) in TapeFormulaVm::ALL.iter().enumerate() {
        let active = *formula == state.formula;
        let rect = layout.formula_rects[idx];
        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [6.0; 4],
            fill: TapeDeckColors::draw2d(if active {
                colors.selection_fill
            } else {
                colors.card_bg
            }),
            stroke: TapeDeckColors::draw2d(if active {
                colors.selection_border
            } else {
                colors.border_subtle
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 6.0,
                rect.origin.y + 6.0,
                rect.size.x - 12.0,
                14.0,
            ),
            formula.label_zh(),
            9.5,
            TapeDeckColors::draw2d(if active {
                colors.text_primary
            } else {
                colors.text_secondary
            }),
        ));
    }

    for (idx, speed) in TapeSpeedIps::ALL.iter().enumerate() {
        let active = *speed == state.speed;
        let rect = layout.speed_rects[idx];
        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [6.0; 4],
            fill: TapeDeckColors::draw2d(if active {
                colors.accent_soft
            } else {
                colors.card_bg
            }),
            stroke: TapeDeckColors::draw2d(if active {
                colors.accent_primary
            } else {
                colors.border_subtle
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 8.0,
                rect.origin.y + 6.0,
                rect.size.x - 16.0,
                14.0,
            ),
            speed.label(),
            9.5,
            TapeDeckColors::draw2d(colors.text_primary),
        ));
    }

    let cmp_rect = layout.compare_toggle_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: cmp_rect,
        radii: [13.0; 4],
        fill: TapeDeckColors::draw2d(if state.compare_baseline_enabled {
            colors.selection_fill
        } else {
            colors.card_bg
        }),
        stroke: TapeDeckColors::draw2d(if state.compare_baseline_enabled {
            colors.selection_border
        } else {
            colors.border_strong
        }),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            cmp_rect.origin.x + 10.0,
            cmp_rect.origin.y + 6.0,
            cmp_rect.size.x - 20.0,
            14.0,
        ),
        if state.compare_baseline_enabled {
            COPY_COMPARE_ON
        } else {
            COPY_COMPARE_OFF
        },
        9.5,
        TapeDeckColors::draw2d(colors.text_primary),
    ));

    let cal_rect = layout.calibrate_btn_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: cal_rect,
        radii: [13.0; 4],
        fill: TapeDeckColors::draw2d(if state.calibration_active {
            colors.status_success_soft
        } else {
            colors.card_bg
        }),
        stroke: TapeDeckColors::draw2d(if state.calibration_active {
            colors.status_success
        } else {
            colors.border_strong
        }),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            cal_rect.origin.x + 12.0,
            cal_rect.origin.y + 6.0,
            cal_rect.size.x - 24.0,
            14.0,
        ),
        if state.calibration_active {
            COPY_CALIBRATE_ACTIVE
        } else {
            COPY_CALIBRATE_IDLE
        },
        9.5,
        TapeDeckColors::draw2d(colors.text_primary),
    ));

    let footer = layout.footer_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: footer,
        radii: [6.0; 4],
        fill: TapeDeckColors::draw2d(colors.panel_bg),
        stroke: TapeDeckColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            footer.origin.x + 12.0,
            footer.origin.y + 8.0,
            footer.size.x - 24.0,
            14.0,
        ),
        state.status_notice,
        10.0,
        TapeDeckColors::draw2d(colors.text_secondary),
    ));
}

#[must_use]
fn rect_contains(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}
