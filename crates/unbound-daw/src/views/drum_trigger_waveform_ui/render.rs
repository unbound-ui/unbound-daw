use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::drum_trigger_waveform_ui::bleed_phase_meters::push_bleed_and_phase_meters_commands;
use crate::views::drum_trigger_waveform_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_BLEED_ACTIVE, COPY_BLEED_BYPASSED, COPY_PHASE_MODE_LABEL,
    COPY_VIEW_TITLE, format_header_piece_badge,
};
use crate::views::drum_trigger_waveform_ui::state::{
    DRUM_TRIGGER_WAVEFORM_MAX_PRIMITIVES, DragTarget, DrumTriggerWaveformAction,
    DrumTriggerWaveformLayout, DrumTriggerWaveformRenderStats, DrumTriggerWaveformUiState,
    MAX_RETRIGGER_GUARD_MS, MIN_RETRIGGER_GUARD_MS, PointerPhase,
};
use crate::views::drum_trigger_waveform_ui::theme_bridge::DrumTriggerWaveformColors;
use crate::views::drum_trigger_waveform_ui::threshold_overlay::push_threshold_overlay_commands;
use crate::views::drum_trigger_waveform_ui::waveform_canvas::push_waveform_canvas_commands;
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

pub const KEY_DRUM_TRIGGER_WAVEFORM_ROOT: u64 = canvas_key("daw_drum_trigger_waveform_root");
pub const KEY_DRUM_TRIGGER_WAVEFORM_CANVAS: u64 = canvas_key("daw_drum_trigger_waveform_canvas");

#[must_use]
pub fn build_drum_trigger_waveform_commands_with_stats(
    state: &DrumTriggerWaveformUiState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> (Vec<Draw2dCommand>, DrumTriggerWaveformRenderStats) {
    let layout = DrumTriggerWaveformLayout::compute(viewport_size);
    let colors = DrumTriggerWaveformColors::for_theme(theme_id);
    let mut cmds = Vec::with_capacity(640);

    let chrome_start = cmds.len();
    push_header_and_root(&mut cmds, state, &layout, &colors);
    let chrome_primitives = cmds.len().saturating_sub(chrome_start);

    let waveform_primitives = push_waveform_canvas_commands(state, &layout, &colors, &mut cmds);
    let threshold_primitives = push_threshold_overlay_commands(state, &layout, &colors, &mut cmds);
    let meters_primitives =
        push_bleed_and_phase_meters_commands(state, &layout, &colors, &mut cmds);

    cmds.truncate(DRUM_TRIGGER_WAVEFORM_MAX_PRIMITIVES);
    let total_primitives = cmds.len();

    (
        cmds,
        DrumTriggerWaveformRenderStats {
            chrome_primitives,
            waveform_primitives,
            threshold_primitives,
            meters_primitives,
            total_primitives,
        },
    )
}

#[must_use]
pub fn build_drum_trigger_waveform_commands(
    state: &DrumTriggerWaveformUiState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> Vec<Draw2dCommand> {
    build_drum_trigger_waveform_commands_with_stats(state, viewport_size, theme_id).0
}

pub fn build_drum_trigger_waveform_view(
    state: &DrumTriggerWaveformUiState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> usize {
    let layout = DrumTriggerWaveformLayout::compute(viewport_size);
    let colors = DrumTriggerWaveformColors::for_theme(state.theme_id);
    let (cmds, stats) =
        build_drum_trigger_waveform_commands_with_stats(state, viewport_size, state.theme_id);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_rect.size.x))
        .height(Dim::px(layout.root_rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_DRUM_TRIGGER_WAVEFORM_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_DRUM_TRIGGER_WAVEFORM_CANVAS,
            Some(Vec2::new(layout.root_rect.size.x, layout.root_rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_DRUM_TRIGGER_WAVEFORM_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(
            KEY_DRUM_TRIGGER_WAVEFORM_CANVAS,
            Role::Group,
            COPY_ACC_CANVAS,
        );
    });

    stats.total_primitives
}

#[must_use]
pub fn handle_pointer_event(
    state: &DrumTriggerWaveformUiState,
    viewport_size: Vec2,
    pointer_pos: Vec2,
    phase: PointerPhase,
) -> Option<DrumTriggerWaveformAction> {
    let layout = DrumTriggerWaveformLayout::compute(viewport_size);

    match phase {
        PointerPhase::Up => {
            if state.active_drag != DragTarget::None {
                return Some(DrumTriggerWaveformAction::EndDrag);
            }
            None
        }
        PointerPhase::Move => match state.active_drag {
            DragTarget::ThresholdLine => {
                let db = layout.y_to_db(pointer_pos.y);
                Some(DrumTriggerWaveformAction::SetThresholdDb(db))
            }
            DragTarget::RetriggerGuardEdge => {
                let anchor_ms = state.primary_guard_anchor_ms();
                let cursor_ms = layout.x_to_time(pointer_pos.x, state.window_duration_ms);
                let guard_ms =
                    (cursor_ms - anchor_ms).clamp(MIN_RETRIGGER_GUARD_MS, MAX_RETRIGGER_GUARD_MS);
                Some(DrumTriggerWaveformAction::SetRetriggerGuardMs(guard_ms))
            }
            DragTarget::None => None,
        },
        PointerPhase::Down => {
            if rect_contains(layout.bleed_toggle_rect, pointer_pos.x, pointer_pos.y) {
                return Some(DrumTriggerWaveformAction::ToggleBleedGate);
            }
            if rect_contains(layout.phase_mode_rect, pointer_pos.x, pointer_pos.y) {
                return Some(DrumTriggerWaveformAction::CyclePhaseAlignMode);
            }

            if rect_contains(layout.waveform_plot_rect, pointer_pos.x, pointer_pos.y) {
                let thresh_y = layout.db_to_y(state.threshold_db);
                if (pointer_pos.y - thresh_y).abs() <= 10.0 {
                    return Some(DrumTriggerWaveformAction::BeginDrag(
                        DragTarget::ThresholdLine,
                    ));
                }

                if !state.valid_hits.is_empty() {
                    let guard_handle = layout.guard_edge_handle_rect(state);
                    if rect_contains(guard_handle, pointer_pos.x, pointer_pos.y) {
                        return Some(DrumTriggerWaveformAction::BeginDrag(
                            DragTarget::RetriggerGuardEdge,
                        ));
                    }

                    for (idx, hit) in state.valid_hits.iter().enumerate() {
                        let hx = layout.time_to_x(hit.time_ms, state.window_duration_ms);
                        if (pointer_pos.x - hx).abs() <= 8.0 {
                            return Some(DrumTriggerWaveformAction::SelectHitMarker(Some(idx)));
                        }
                    }
                }
            }

            None
        }
    }
}

fn push_header_and_root(
    cmds: &mut Vec<Draw2dCommand>,
    state: &DrumTriggerWaveformUiState,
    layout: &DrumTriggerWaveformLayout,
    colors: &DrumTriggerWaveformColors,
) {
    cmds.push(Draw2dCommand::Rect {
        rect: layout.root_rect,
        fill: DrumTriggerWaveformColors::draw2d(colors.canvas_bg),
        stroke: DrumTriggerWaveformColors::draw2d(colors.canvas_bg),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let header = layout.header_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: header,
        radii: [8.0; 4],
        fill: DrumTriggerWaveformColors::draw2d(colors.header_bg),
        stroke: DrumTriggerWaveformColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(header.origin.x + 14.0, header.origin.y + 13.0, 230.0, 20.0),
        COPY_VIEW_TITLE,
        14.0,
        DrumTriggerWaveformColors::draw2d(colors.text_primary),
    ));

    let piece_badge = format_header_piece_badge(
        state.piece.label_zh(),
        state.valid_hits.len(),
        state.suppressed_markers.len(),
    );
    let piece_w = 212.0;
    let piece_x = (layout.bleed_toggle_rect.origin.x - piece_w - 8.0).max(header.origin.x + 236.0);
    if piece_x + piece_w <= layout.bleed_toggle_rect.origin.x - 4.0 {
        let piece_rect = Rect::new(piece_x, header.origin.y + 11.0, piece_w, 24.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: piece_rect,
            radii: [12.0; 4],
            fill: DrumTriggerWaveformColors::draw2d(colors.card_bg),
            stroke: DrumTriggerWaveformColors::draw2d(colors.border_subtle),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                piece_rect.origin.x + 10.0,
                piece_rect.origin.y + 5.0,
                piece_rect.size.x - 20.0,
                14.0,
            ),
            piece_badge,
            10.0,
            DrumTriggerWaveformColors::draw2d(colors.text_secondary),
        ));
    }

    let bleed_rect = layout.bleed_toggle_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: bleed_rect,
        radii: [12.0; 4],
        fill: DrumTriggerWaveformColors::draw2d(if state.bleed.enabled {
            colors.selection_fill
        } else {
            colors.card_bg
        }),
        stroke: DrumTriggerWaveformColors::draw2d(if state.bleed.enabled {
            colors.accent_primary
        } else {
            colors.border_strong
        }),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            bleed_rect.origin.x + 10.0,
            bleed_rect.origin.y + 5.0,
            bleed_rect.size.x - 20.0,
            14.0,
        ),
        if state.bleed.enabled {
            COPY_BLEED_ACTIVE
        } else {
            COPY_BLEED_BYPASSED
        },
        10.0,
        DrumTriggerWaveformColors::draw2d(colors.text_primary),
    ));

    let phase_rect = layout.phase_mode_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: phase_rect,
        radii: [12.0; 4],
        fill: DrumTriggerWaveformColors::draw2d(colors.selection_fill),
        stroke: DrumTriggerWaveformColors::draw2d(colors.selection_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            phase_rect.origin.x + 10.0,
            phase_rect.origin.y + 5.0,
            phase_rect.size.x - 20.0,
            14.0,
        ),
        format!("{COPY_PHASE_MODE_LABEL}：{}", state.phase.mode.label_zh()),
        10.0,
        DrumTriggerWaveformColors::draw2d(colors.text_primary),
    ));
}

#[must_use]
fn rect_contains(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}
