use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::loudness_radar_canvas_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_BTN_CLEAR_METER, COPY_BTN_RESET_LATCH, COPY_VIEW_TITLE,
    format_target_summary_zh,
};
use crate::views::loudness_radar_canvas_ui::history_chart::push_history_chart_commands;
use crate::views::loudness_radar_canvas_ui::radar_canvas::push_radar_canvas_commands;
use crate::views::loudness_radar_canvas_ui::readout_panel::push_readout_panel_commands;
use crate::views::loudness_radar_canvas_ui::state::{
    LOUDNESS_RADAR_CANVAS_MAX_PRIMITIVES, LoudnessRadarCanvasAction, LoudnessRadarCanvasLayout,
    LoudnessRadarCanvasRenderStats, LoudnessRadarCanvasState, LoudnessTargetPreset, PointerPhase,
    RadarSweepSpeed,
};
use crate::views::loudness_radar_canvas_ui::theme_bridge::LoudnessRadarColors;
use crate::views::studio_theme::ssot::DawThemeId;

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

pub const KEY_LOUDNESS_RADAR_ROOT: u64 = canvas_key("daw_loudness_radar_canvas_root");
pub const KEY_LOUDNESS_RADAR_CANVAS: u64 = canvas_key("daw_loudness_radar_canvas_surface");

#[must_use]
pub fn build_loudness_radar_canvas_commands_with_stats(
    state: &LoudnessRadarCanvasState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> (Vec<Draw2dCommand>, LoudnessRadarCanvasRenderStats) {
    let layout = LoudnessRadarCanvasLayout::compute(viewport_size);
    let colors = LoudnessRadarColors::for_theme(theme_id);
    let mut cmds = Vec::with_capacity(640);

    let chrome_start = cmds.len();
    push_header_and_footer(&mut cmds, state, &layout, &colors);
    let chrome_primitives = cmds.len().saturating_sub(chrome_start);

    let radar_primitives = push_radar_canvas_commands(state, &layout, &colors, &mut cmds);
    let readout_primitives = push_readout_panel_commands(state, &layout, &colors, &mut cmds);
    let history_primitives = push_history_chart_commands(state, &layout, &colors, &mut cmds);

    cmds.truncate(LOUDNESS_RADAR_CANVAS_MAX_PRIMITIVES);
    let total_primitives = cmds.len();

    (
        cmds,
        LoudnessRadarCanvasRenderStats {
            chrome_primitives,
            radar_primitives,
            readout_primitives,
            history_primitives,
            total_primitives,
        },
    )
}

#[must_use]
pub fn build_loudness_radar_canvas_commands(
    state: &LoudnessRadarCanvasState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> Vec<Draw2dCommand> {
    build_loudness_radar_canvas_commands_with_stats(state, viewport_size, theme_id).0
}

pub fn build_loudness_radar_canvas_view(
    state: &LoudnessRadarCanvasState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> usize {
    let layout = LoudnessRadarCanvasLayout::compute(viewport_size);
    let colors = LoudnessRadarColors::for_theme(state.theme_id);
    let (cmds, stats) =
        build_loudness_radar_canvas_commands_with_stats(state, viewport_size, state.theme_id);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_rect.size.x))
        .height(Dim::px(layout.root_rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_LOUDNESS_RADAR_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_LOUDNESS_RADAR_CANVAS,
            Some(Vec2::new(layout.root_rect.size.x, layout.root_rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_LOUDNESS_RADAR_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_LOUDNESS_RADAR_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    stats.total_primitives
}

#[must_use]
pub fn handle_pointer_event(
    viewport_size: Vec2,
    pointer_pos: Vec2,
    phase: PointerPhase,
) -> Option<LoudnessRadarCanvasAction> {
    if phase != PointerPhase::Down {
        return None;
    }
    let layout = LoudnessRadarCanvasLayout::compute(viewport_size);

    for (idx, preset) in LoudnessTargetPreset::ALL.iter().enumerate() {
        if rect_contains(layout.preset_rects[idx], pointer_pos.x, pointer_pos.y) {
            return Some(LoudnessRadarCanvasAction::SelectTargetPreset(*preset));
        }
    }
    for (idx, speed) in RadarSweepSpeed::ALL.iter().enumerate() {
        if rect_contains(layout.sweep_rects[idx], pointer_pos.x, pointer_pos.y) {
            return Some(LoudnessRadarCanvasAction::SelectSweepSpeed(*speed));
        }
    }
    if rect_contains(layout.reset_latch_btn_rect, pointer_pos.x, pointer_pos.y)
        || rect_contains(layout.latch_banner_rect, pointer_pos.x, pointer_pos.y)
    {
        return Some(LoudnessRadarCanvasAction::ResetPeakLatch);
    }
    if rect_contains(layout.clear_meter_btn_rect, pointer_pos.x, pointer_pos.y) {
        return Some(LoudnessRadarCanvasAction::ResetMeasurement);
    }
    None
}

fn push_header_and_footer(
    cmds: &mut Vec<Draw2dCommand>,
    state: &LoudnessRadarCanvasState,
    layout: &LoudnessRadarCanvasLayout,
    colors: &LoudnessRadarColors,
) {
    cmds.push(Draw2dCommand::Rect {
        rect: layout.root_rect,
        fill: LoudnessRadarColors::draw2d(colors.canvas_bg),
        stroke: LoudnessRadarColors::draw2d(colors.canvas_bg),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let header = layout.header_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: header,
        radii: [8.0; 4],
        fill: LoudnessRadarColors::draw2d(colors.header_bg),
        stroke: LoudnessRadarColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(header.origin.x + 14.0, header.origin.y + 10.0, 236.0, 18.0),
        COPY_VIEW_TITLE,
        13.5,
        LoudnessRadarColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(header.origin.x + 14.0, header.origin.y + 30.0, 236.0, 14.0),
        format_target_summary_zh(
            state.target_preset.label_zh(),
            state.readout.target_lufs,
            state.readout.true_peak_ceiling_dbtp,
        ),
        9.5,
        LoudnessRadarColors::draw2d(colors.text_secondary),
    ));

    for (idx, preset) in LoudnessTargetPreset::ALL.iter().enumerate() {
        let active = *preset == state.target_preset;
        let rect = layout.preset_rects[idx];
        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [6.0; 4],
            fill: LoudnessRadarColors::draw2d(if active {
                colors.selection_fill
            } else {
                colors.card_bg
            }),
            stroke: LoudnessRadarColors::draw2d(if active {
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
            preset.label_zh(),
            9.5,
            LoudnessRadarColors::draw2d(if active {
                colors.text_primary
            } else {
                colors.text_secondary
            }),
        ));
    }

    for (idx, speed) in RadarSweepSpeed::ALL.iter().enumerate() {
        let active = *speed == state.sweep_speed;
        let rect = layout.sweep_rects[idx];
        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [6.0; 4],
            fill: LoudnessRadarColors::draw2d(if active {
                colors.accent_soft
            } else {
                colors.card_bg
            }),
            stroke: LoudnessRadarColors::draw2d(if active {
                colors.accent_primary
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
            speed.label_zh(),
            9.0,
            LoudnessRadarColors::draw2d(colors.text_primary),
        ));
    }

    let reset_rect = layout.reset_latch_btn_rect;
    let latch_active = state.readout.true_peak_latched || state.readout.loudness_over_latched;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: reset_rect,
        radii: [13.0; 4],
        fill: LoudnessRadarColors::draw2d(if latch_active {
            colors.status_error_soft
        } else {
            colors.card_bg
        }),
        stroke: LoudnessRadarColors::draw2d(if latch_active {
            colors.status_error
        } else {
            colors.border_strong
        }),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            reset_rect.origin.x + 12.0,
            reset_rect.origin.y + 6.0,
            reset_rect.size.x - 24.0,
            14.0,
        ),
        COPY_BTN_RESET_LATCH,
        9.5,
        LoudnessRadarColors::draw2d(colors.text_primary),
    ));

    let clear_rect = layout.clear_meter_btn_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clear_rect,
        radii: [13.0; 4],
        fill: LoudnessRadarColors::draw2d(colors.card_bg),
        stroke: LoudnessRadarColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            clear_rect.origin.x + 12.0,
            clear_rect.origin.y + 6.0,
            clear_rect.size.x - 24.0,
            14.0,
        ),
        COPY_BTN_CLEAR_METER,
        9.5,
        LoudnessRadarColors::draw2d(colors.text_primary),
    ));

    let footer = layout.footer_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: footer,
        radii: [6.0; 4],
        fill: LoudnessRadarColors::draw2d(colors.panel_bg),
        stroke: LoudnessRadarColors::draw2d(colors.border_subtle),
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
        LoudnessRadarColors::draw2d(colors.text_secondary),
    ));
}

#[must_use]
fn rect_contains(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}
