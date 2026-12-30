use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::midi_learn_matrix_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_COL_ADDRESS, COPY_COL_CHANNEL, COPY_COL_CURVE,
    COPY_COL_PROTOCOL, COPY_COL_TAKEOVER, COPY_COL_TARGET, COPY_CONFLICT_BADGE,
    COPY_CONFLICT_BAR_TITLE, COPY_CONFLICT_KEEP_BTN, COPY_CONFLICT_RELATIVE_BTN,
    COPY_CONFLICT_REPLACE_BTN, COPY_CURVE_AXIS_IN, COPY_CURVE_AXIS_OUT, COPY_CURVE_PANEL_TITLE,
    COPY_LEARN_CANCEL_BTN, COPY_LEARN_CONFIRM_BTN, COPY_LEARN_PANEL_TITLE, COPY_LEARN_SOURCE_LABEL,
    COPY_LEARN_START_BTN, COPY_LEARN_TARGET_LABEL, COPY_LEARN_WAITING_SOURCE,
    COPY_MATRIX_PANEL_TITLE, COPY_OSC_CLEAR_BTN, COPY_OSC_DIR_IN, COPY_OSC_DIR_OUT,
    COPY_OSC_EMPTY_HINT, COPY_OSC_FILTER_ALL, COPY_OSC_FILTER_IN, COPY_OSC_FILTER_OUT,
    COPY_OSC_PANEL_TITLE, COPY_PHASE_HINT_IDLE, COPY_TAKEOVER_SECTION_TITLE,
    COPY_WORKBENCH_SUBTITLE, COPY_WORKBENCH_TITLE, format_captured_value_zh, format_channel_zh,
    format_conflict_summary_zh, format_curve_io_zh, format_mapping_count_zh,
    format_osc_counters_zh, format_search_filter_zh,
};
use crate::views::midi_learn_matrix_ui::state::{
    ConflictResolution, MIDI_LEARN_MATRIX_MAX_PRIMITIVES, MidiLearnMatrixAction,
    MidiLearnMatrixLayout, MidiLearnMatrixRenderStats, MidiLearnMatrixState, MidiLearnPhase,
    OscDirection, OscFilterMode, PointerPhase, ResponseCurveKind, TakeoverMode,
    evaluate_response_curve,
};
use crate::views::midi_learn_matrix_ui::theme_bridge::MidiLearnMatrixColors;
use crate::views::studio_theme::palette::Rgba8;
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

pub const KEY_MIDI_LEARN_MATRIX_ROOT: u64 = canvas_key("daw_midi_learn_matrix_root");
pub const KEY_MIDI_LEARN_MATRIX_CANVAS: u64 = canvas_key("daw_midi_learn_matrix_canvas");

const CURVE_SAMPLE_SEGMENTS: usize = 20;

#[must_use]
pub fn build_midi_learn_matrix_commands_with_stats(
    state: &MidiLearnMatrixState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> (Vec<Draw2dCommand>, MidiLearnMatrixRenderStats) {
    let layout = MidiLearnMatrixLayout::compute(viewport_size);
    let colors = MidiLearnMatrixColors::for_theme(theme_id);
    let mut cmds = Vec::with_capacity(512);

    let header_start = cmds.len();
    push_header(&mut cmds, state, &layout, &colors);
    let header_primitives = cmds.len().saturating_sub(header_start);

    let learn_start = cmds.len();
    push_learn_panel(&mut cmds, state, &layout, &colors);
    let learn_panel_primitives = cmds.len().saturating_sub(learn_start);

    let matrix_start = cmds.len();
    push_matrix_panel(&mut cmds, state, &layout, &colors);
    let matrix_table_primitives = cmds.len().saturating_sub(matrix_start);

    let curve_start = cmds.len();
    push_curve_and_takeover_panel(&mut cmds, state, &layout, &colors);
    let curve_editor_primitives = cmds.len().saturating_sub(curve_start);

    let osc_start = cmds.len();
    push_osc_monitor_panel(&mut cmds, state, &layout, &colors);
    let osc_monitor_primitives = cmds.len().saturating_sub(osc_start);

    cmds.truncate(MIDI_LEARN_MATRIX_MAX_PRIMITIVES);
    let total_primitives = cmds.len();

    (
        cmds,
        MidiLearnMatrixRenderStats {
            header_primitives,
            learn_panel_primitives,
            matrix_table_primitives,
            curve_editor_primitives,
            osc_monitor_primitives,
            total_primitives,
        },
    )
}

#[must_use]
pub fn build_midi_learn_matrix_commands(
    state: &MidiLearnMatrixState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> Vec<Draw2dCommand> {
    build_midi_learn_matrix_commands_with_stats(state, viewport_size, theme_id).0
}

pub fn build_midi_learn_matrix_view(
    state: &MidiLearnMatrixState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> usize {
    let layout = MidiLearnMatrixLayout::compute(viewport_size);
    let colors = MidiLearnMatrixColors::for_theme(state.theme_id);
    let (cmds, stats) =
        build_midi_learn_matrix_commands_with_stats(state, viewport_size, state.theme_id);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_rect.size.x))
        .height(Dim::px(layout.root_rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_MIDI_LEARN_MATRIX_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_MIDI_LEARN_MATRIX_CANVAS,
            Some(Vec2::new(layout.root_rect.size.x, layout.root_rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_MIDI_LEARN_MATRIX_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_MIDI_LEARN_MATRIX_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    stats.total_primitives
}

#[must_use]
pub fn handle_pointer_event(
    viewport_size: Vec2,
    pointer_pos: Vec2,
    phase: PointerPhase,
) -> Option<MidiLearnMatrixAction> {
    if phase != PointerPhase::Down {
        return None;
    }
    let layout = MidiLearnMatrixLayout::compute(viewport_size);
    let px = pointer_pos.x;
    let py = pointer_pos.y;

    if rect_contains(layout.learn_toggle_btn_rect, px, py) {
        return Some(MidiLearnMatrixAction::ToggleListening);
    }
    if rect_contains(layout.learn_confirm_btn_rect, px, py) {
        return Some(MidiLearnMatrixAction::ConfirmCapture);
    }
    if rect_contains(layout.learn_cancel_btn_rect, px, py) {
        return Some(MidiLearnMatrixAction::CancelLearn);
    }

    if rect_contains(layout.conflict_replace_btn_rect, px, py) {
        return Some(MidiLearnMatrixAction::ResolveConflict(
            ConflictResolution::ReplaceExisting,
        ));
    }
    if rect_contains(layout.conflict_keep_btn_rect, px, py) {
        return Some(MidiLearnMatrixAction::ResolveConflict(
            ConflictResolution::KeepExisting,
        ));
    }
    if rect_contains(layout.conflict_relative_btn_rect, px, py) {
        return Some(MidiLearnMatrixAction::ResolveConflict(
            ConflictResolution::SwitchToRelative,
        ));
    }

    for (idx, rect) in layout.matrix_row_rects.iter().enumerate() {
        if rect_contains(*rect, px, py) {
            return Some(MidiLearnMatrixAction::SelectMapping(idx));
        }
    }

    for (idx, rect) in layout.curve_tab_rects.iter().enumerate() {
        if rect_contains(*rect, px, py) {
            return Some(MidiLearnMatrixAction::SetResponseCurve(
                ResponseCurveKind::ALL[idx],
            ));
        }
    }

    if rect_contains(layout.curve_plot_rect, px, py) {
        let plot_pad = 16.0_f32;
        let inner_w = (layout.curve_plot_rect.size.x - plot_pad * 2.0).max(1.0);
        let norm_x =
            ((px - (layout.curve_plot_rect.origin.x + plot_pad)) / inner_w).clamp(0.0, 1.0);
        return Some(MidiLearnMatrixAction::SetPreviewInput(norm_x));
    }

    for (idx, rect) in layout.takeover_btn_rects.iter().enumerate() {
        if rect_contains(*rect, px, py) {
            return Some(MidiLearnMatrixAction::SetTakeoverMode(
                TakeoverMode::ALL[idx],
            ));
        }
    }

    if rect_contains(layout.osc_filter_all_rect, px, py) {
        return Some(MidiLearnMatrixAction::SetOscFilterMode(OscFilterMode::All));
    }
    if rect_contains(layout.osc_filter_in_rect, px, py) {
        return Some(MidiLearnMatrixAction::SetOscFilterMode(
            OscFilterMode::InboundOnly,
        ));
    }
    if rect_contains(layout.osc_filter_out_rect, px, py) {
        return Some(MidiLearnMatrixAction::SetOscFilterMode(
            OscFilterMode::OutboundOnly,
        ));
    }
    if rect_contains(layout.osc_clear_btn_rect, px, py) {
        return Some(MidiLearnMatrixAction::ClearOscLog);
    }

    None
}

fn phase_accent_and_soft(phase: MidiLearnPhase, colors: &MidiLearnMatrixColors) -> (Rgba8, Rgba8) {
    match phase {
        MidiLearnPhase::Idle => (colors.text_secondary, colors.card_bg),
        MidiLearnPhase::Listening => (colors.accent_primary, colors.accent_soft),
        MidiLearnPhase::Captured => (colors.status_success, colors.status_success_soft),
        MidiLearnPhase::Conflict => (colors.status_error, colors.status_error_soft),
    }
}

fn push_header(
    cmds: &mut Vec<Draw2dCommand>,
    state: &MidiLearnMatrixState,
    layout: &MidiLearnMatrixLayout,
    colors: &MidiLearnMatrixColors,
) {
    cmds.push(Draw2dCommand::Rect {
        rect: layout.root_rect,
        fill: MidiLearnMatrixColors::draw2d(colors.canvas_bg),
        stroke: MidiLearnMatrixColors::draw2d(colors.canvas_bg),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let h = layout.header_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: h,
        radii: [8.0; 4],
        fill: MidiLearnMatrixColors::draw2d(colors.header_bg),
        stroke: MidiLearnMatrixColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(h.origin.x + 14.0, h.origin.y + 8.0, 290.0, 18.0),
        COPY_WORKBENCH_TITLE,
        14.0,
        MidiLearnMatrixColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(h.origin.x + 14.0, h.origin.y + 27.0, 340.0, 14.0),
        COPY_WORKBENCH_SUBTITLE,
        10.0,
        MidiLearnMatrixColors::draw2d(colors.text_secondary),
    ));

    let (phase_accent, phase_soft) = phase_accent_and_soft(state.learn_phase, colors);
    let badge_w = 112.0_f32;
    let badge_rect = Rect::new(
        h.origin.x + h.size.x - badge_w - 14.0,
        h.origin.y + 10.0,
        badge_w,
        26.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: badge_rect,
        radii: [13.0; 4],
        fill: MidiLearnMatrixColors::draw2d(phase_soft),
        stroke: MidiLearnMatrixColors::draw2d(phase_accent),
        stroke_width: 1.3,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(badge_rect.origin.x + 14.0, badge_rect.origin.y + 13.0),
        radius: 4.5,
        fill: MidiLearnMatrixColors::draw2d(phase_accent),
        stroke: MidiLearnMatrixColors::draw2d(phase_accent),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            badge_rect.origin.x + 25.0,
            badge_rect.origin.y + 6.0,
            badge_rect.size.x - 32.0,
            15.0,
        ),
        state.learn_phase.label_zh(),
        11.0,
        MidiLearnMatrixColors::draw2d(colors.text_primary),
    ));

    let summary_text = format_mapping_count_zh(state.mappings.len(), state.conflict_count());
    let summary_rect = Rect::new(badge_rect.origin.x - 210.0, h.origin.y + 10.0, 198.0, 26.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: summary_rect,
        radii: [6.0; 4],
        fill: MidiLearnMatrixColors::draw2d(colors.card_bg),
        stroke: MidiLearnMatrixColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            summary_rect.origin.x + 10.0,
            summary_rect.origin.y + 6.0,
            summary_rect.size.x - 20.0,
            15.0,
        ),
        summary_text,
        10.5,
        MidiLearnMatrixColors::draw2d(colors.text_primary),
    ));
}

fn push_learn_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &MidiLearnMatrixState,
    layout: &MidiLearnMatrixLayout,
    colors: &MidiLearnMatrixColors,
) {
    let p = layout.learn_panel_rect;
    let (active_accent, _) = phase_accent_and_soft(state.learn_phase, colors);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: p,
        radii: [8.0; 4],
        fill: MidiLearnMatrixColors::draw2d(colors.panel_bg),
        stroke: MidiLearnMatrixColors::draw2d(if state.learn_phase == MidiLearnPhase::Idle {
            colors.border_subtle
        } else {
            active_accent
        }),
        stroke_width: if state.learn_phase == MidiLearnPhase::Idle {
            1.0
        } else {
            1.5
        },
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(p.origin.x + 12.0, p.origin.y + 10.0, 220.0, 18.0),
        COPY_LEARN_PANEL_TITLE,
        12.5,
        MidiLearnMatrixColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            p.origin.x + 190.0,
            p.origin.y + 12.0,
            p.size.x - 204.0,
            15.0,
        ),
        state.learn_phase.hint_zh(),
        10.0,
        MidiLearnMatrixColors::draw2d(colors.text_secondary),
    ));

    for (idx, phase) in MidiLearnPhase::ALL.iter().enumerate() {
        let rect = layout.learn_phase_rects[idx];
        let is_current = *phase == state.learn_phase;
        let (p_accent, p_soft) = phase_accent_and_soft(*phase, colors);
        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [6.0; 4],
            fill: MidiLearnMatrixColors::draw2d(if is_current { p_soft } else { colors.card_bg }),
            stroke: MidiLearnMatrixColors::draw2d(if is_current {
                p_accent
            } else {
                colors.border_subtle
            }),
            stroke_width: if is_current { 1.4 } else { 1.0 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(rect.origin.x + 13.0, rect.origin.y + rect.size.y * 0.5),
            radius: if is_current { 4.2 } else { 3.2 },
            fill: MidiLearnMatrixColors::draw2d(if is_current {
                p_accent
            } else {
                colors.text_disabled
            }),
            stroke: MidiLearnMatrixColors::draw2d(p_accent),
            stroke_width: if is_current { 0.8 } else { 0.0 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 24.0,
                rect.origin.y + 7.0,
                rect.size.x - 30.0,
                15.0,
            ),
            phase.label_zh(),
            10.5,
            MidiLearnMatrixColors::draw2d(if is_current {
                colors.text_primary
            } else {
                colors.text_secondary
            }),
        ));
    }

    let info_y = p.origin.y + 72.0;
    let info_w = p.size.x - 24.0;
    let left_info_w = (info_w * 0.48).floor();
    cmds.push(Draw2dCommand::text(
        Rect::new(p.origin.x + 12.0, info_y, left_info_w, 14.0),
        format!(
            "{}：{}",
            COPY_LEARN_TARGET_LABEL, state.pending_target_param
        ),
        10.5,
        MidiLearnMatrixColors::draw2d(colors.text_primary),
    ));

    let source_display = if state.captured_source_label.is_empty() {
        COPY_LEARN_WAITING_SOURCE.to_string()
    } else {
        format!(
            "{} · {}",
            format_channel_zh(state.captured_channel, false),
            state.captured_source_label
        )
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(
            p.origin.x + 12.0 + left_info_w + 10.0,
            info_y,
            info_w - left_info_w - 10.0,
            14.0,
        ),
        format!("{}：{source_display}", COPY_LEARN_SOURCE_LABEL),
        10.5,
        MidiLearnMatrixColors::draw2d(colors.text_secondary),
    ));

    let meter_x =
        layout.learn_cancel_btn_rect.origin.x + layout.learn_cancel_btn_rect.size.x + 16.0;
    let meter_y = layout.learn_toggle_btn_rect.origin.y + 7.0;
    let meter_w = (p.origin.x + p.size.x - 14.0 - meter_x).max(80.0);
    let meter_h = 12.0_f32;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(meter_x, meter_y, meter_w, meter_h),
        radii: [4.0; 4],
        fill: MidiLearnMatrixColors::draw2d(colors.meter_bg),
        stroke: MidiLearnMatrixColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let fill_ratio = state.captured_value.clamp(0.0, 1.0);
    if fill_ratio > 0.01 {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                meter_x + 1.0,
                meter_y + 1.0,
                ((meter_w - 2.0) * fill_ratio).max(4.0),
                meter_h - 2.0,
            ),
            radii: [3.0; 4],
            fill: MidiLearnMatrixColors::draw2d(active_accent),
            stroke: MidiLearnMatrixColors::draw2d(active_accent),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }
    cmds.push(Draw2dCommand::text(
        Rect::new(meter_x, meter_y - 14.0, meter_w, 13.0),
        format_captured_value_zh(state.captured_value),
        9.5,
        MidiLearnMatrixColors::draw2d(colors.text_secondary),
    ));

    let toggle_label = if state.learn_phase == MidiLearnPhase::Listening {
        COPY_LEARN_CANCEL_BTN
    } else {
        COPY_LEARN_START_BTN
    };
    push_action_button(
        cmds,
        layout.learn_toggle_btn_rect,
        toggle_label,
        colors.accent_primary,
        colors.accent_primary,
        colors.text_on_accent,
    );

    let confirm_ready = matches!(
        state.learn_phase,
        MidiLearnPhase::Captured | MidiLearnPhase::Conflict
    );
    push_action_button(
        cmds,
        layout.learn_confirm_btn_rect,
        COPY_LEARN_CONFIRM_BTN,
        if confirm_ready {
            colors.status_success_soft
        } else {
            colors.card_bg
        },
        if confirm_ready {
            colors.status_success
        } else {
            colors.border_subtle
        },
        if confirm_ready {
            colors.text_primary
        } else {
            colors.text_disabled
        },
    );

    push_action_button(
        cmds,
        layout.learn_cancel_btn_rect,
        COPY_LEARN_CANCEL_BTN,
        colors.card_bg,
        colors.control_border,
        colors.text_primary,
    );
}

fn push_matrix_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &MidiLearnMatrixState,
    layout: &MidiLearnMatrixLayout,
    colors: &MidiLearnMatrixColors,
) {
    let p = layout.matrix_panel_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: p,
        radii: [8.0; 4],
        fill: MidiLearnMatrixColors::draw2d(colors.panel_bg),
        stroke: MidiLearnMatrixColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(p.origin.x + 12.0, p.origin.y + 10.0, 240.0, 18.0),
        COPY_MATRIX_PANEL_TITLE,
        12.5,
        MidiLearnMatrixColors::draw2d(colors.text_primary),
    ));

    let hdr = layout.matrix_header_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: hdr,
        radii: [5.0; 4],
        fill: MidiLearnMatrixColors::draw2d(colors.card_bg),
        stroke: MidiLearnMatrixColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let col_offsets = compute_matrix_columns(hdr);
    let col_titles = [
        COPY_COL_PROTOCOL,
        COPY_COL_CHANNEL,
        COPY_COL_ADDRESS,
        COPY_COL_TARGET,
        COPY_COL_CURVE,
        COPY_COL_TAKEOVER,
    ];
    for (idx, title) in col_titles.iter().enumerate() {
        let (cx, cw) = col_offsets[idx];
        cmds.push(Draw2dCommand::text(
            Rect::new(cx, hdr.origin.y + 6.0, cw, 14.0),
            *title,
            10.0,
            MidiLearnMatrixColors::draw2d(colors.text_secondary),
        ));
    }

    for (idx, row_rect) in layout.matrix_row_rects.iter().enumerate() {
        let Some(entry) = state.mappings.get(idx) else {
            break;
        };
        let is_selected = idx == state.selected_mapping_idx;
        let fill = if entry.has_conflict {
            colors.status_error_soft
        } else if is_selected {
            colors.selection_fill
        } else if idx % 2 == 0 {
            colors.card_bg
        } else {
            colors.row_alt_bg
        };
        let stroke = if entry.has_conflict {
            colors.status_error
        } else if is_selected {
            colors.selection_border
        } else {
            colors.border_subtle
        };

        cmds.push(Draw2dCommand::RoundedRect {
            rect: *row_rect,
            radii: [5.0; 4],
            fill: MidiLearnMatrixColors::draw2d(fill),
            stroke: MidiLearnMatrixColors::draw2d(stroke),
            stroke_width: if entry.has_conflict || is_selected {
                1.4
            } else {
                0.8
            },
            opacity: 1.0,
        });

        if entry.has_conflict {
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(
                    row_rect.origin.x + 2.0,
                    row_rect.origin.y + 4.0,
                    4.0,
                    row_rect.size.y - 8.0,
                ),
                fill: MidiLearnMatrixColors::draw2d(colors.status_error),
                stroke: MidiLearnMatrixColors::draw2d(colors.status_error),
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }

        let text_y = row_rect.origin.y + (row_rect.size.y - 14.0) * 0.5;
        let ch_text = format_channel_zh(entry.channel, entry.protocol.is_network());
        let proto_label = if entry.has_conflict {
            format!("{} · {}", entry.protocol.label_zh(), COPY_CONFLICT_BADGE)
        } else {
            entry.protocol.label_zh().to_string()
        };

        let values = [
            proto_label,
            ch_text,
            entry.address.clone(),
            entry.target_param.clone(),
            entry.curve.label_zh().to_string(),
            entry.takeover.label_zh().to_string(),
        ];

        for (col_idx, text) in values.iter().enumerate() {
            let (cx, cw) = col_offsets[col_idx];
            let color = if col_idx == 0 && entry.has_conflict {
                colors.status_error
            } else if col_idx == 3 || is_selected {
                colors.text_primary
            } else {
                colors.text_secondary
            };
            cmds.push(Draw2dCommand::text(
                Rect::new(cx, text_y, cw, 14.0),
                text.clone(),
                10.0,
                MidiLearnMatrixColors::draw2d(color),
            ));
        }
    }

    let bar = layout.conflict_bar_rect;
    let has_conflict = state.has_any_conflict();
    cmds.push(Draw2dCommand::RoundedRect {
        rect: bar,
        radii: [6.0; 4],
        fill: MidiLearnMatrixColors::draw2d(if has_conflict {
            colors.status_error_soft
        } else {
            colors.card_bg
        }),
        stroke: MidiLearnMatrixColors::draw2d(if has_conflict {
            colors.status_error
        } else {
            colors.border_subtle
        }),
        stroke_width: if has_conflict { 1.4 } else { 1.0 },
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(bar.origin.x + 10.0, bar.origin.y + 6.0, 220.0, 14.0),
        COPY_CONFLICT_BAR_TITLE,
        10.5,
        MidiLearnMatrixColors::draw2d(if has_conflict {
            colors.status_error
        } else {
            colors.text_secondary
        }),
    ));

    let conflict_desc = if let Some(target) = &state.conflict_existing_target {
        format_conflict_summary_zh(target)
    } else if let Some(row) = state.mappings.iter().find(|m| m.has_conflict) {
        format_conflict_summary_zh(&row.target_param)
    } else {
        COPY_PHASE_HINT_IDLE.to_string()
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(
            bar.origin.x + 10.0,
            bar.origin.y + 25.0,
            (layout.conflict_replace_btn_rect.origin.x - bar.origin.x - 18.0).max(120.0),
            15.0,
        ),
        conflict_desc,
        10.0,
        MidiLearnMatrixColors::draw2d(colors.text_primary),
    ));

    push_action_button(
        cmds,
        layout.conflict_replace_btn_rect,
        COPY_CONFLICT_REPLACE_BTN,
        if has_conflict {
            colors.status_error
        } else {
            colors.panel_bg
        },
        if has_conflict {
            colors.status_error
        } else {
            colors.border_subtle
        },
        if has_conflict {
            colors.text_on_accent
        } else {
            colors.text_disabled
        },
    );
    push_action_button(
        cmds,
        layout.conflict_keep_btn_rect,
        COPY_CONFLICT_KEEP_BTN,
        colors.card_bg,
        if has_conflict {
            colors.control_border
        } else {
            colors.border_subtle
        },
        if has_conflict {
            colors.text_primary
        } else {
            colors.text_disabled
        },
    );
    push_action_button(
        cmds,
        layout.conflict_relative_btn_rect,
        COPY_CONFLICT_RELATIVE_BTN,
        if has_conflict {
            colors.accent_soft
        } else {
            colors.panel_bg
        },
        if has_conflict {
            colors.accent_primary
        } else {
            colors.border_subtle
        },
        if has_conflict {
            colors.text_primary
        } else {
            colors.text_disabled
        },
    );
}

fn push_curve_and_takeover_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &MidiLearnMatrixState,
    layout: &MidiLearnMatrixLayout,
    colors: &MidiLearnMatrixColors,
) {
    let p = layout.curve_panel_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: p,
        radii: [8.0; 4],
        fill: MidiLearnMatrixColors::draw2d(colors.panel_bg),
        stroke: MidiLearnMatrixColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let active_curve = state.active_curve();
    let active_takeover = state.active_takeover();
    let input_val = state.preview_input.clamp(0.0, 1.0);
    let output_val = evaluate_response_curve(active_curve, input_val);

    cmds.push(Draw2dCommand::text(
        Rect::new(p.origin.x + 12.0, p.origin.y + 10.0, 200.0, 18.0),
        COPY_CURVE_PANEL_TITLE,
        12.5,
        MidiLearnMatrixColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            p.origin.x + p.size.x - 168.0,
            p.origin.y + 12.0,
            156.0,
            14.0,
        ),
        format_curve_io_zh(input_val, output_val),
        10.0,
        MidiLearnMatrixColors::draw2d(colors.accent_primary),
    ));

    for (idx, kind) in ResponseCurveKind::ALL.iter().enumerate() {
        let rect = layout.curve_tab_rects[idx];
        let selected = *kind == active_curve;
        push_action_button(
            cmds,
            rect,
            kind.label_zh(),
            if selected {
                colors.accent_primary
            } else {
                colors.card_bg
            },
            if selected {
                colors.accent_primary
            } else {
                colors.control_border
            },
            if selected {
                colors.text_on_accent
            } else {
                colors.text_primary
            },
        );
    }

    let plot = layout.curve_plot_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: plot,
        radii: [6.0; 4],
        fill: MidiLearnMatrixColors::draw2d(colors.canvas_bg),
        stroke: MidiLearnMatrixColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let pad_x = 18.0_f32;
    let pad_y = 14.0_f32;
    let gx0 = plot.origin.x + pad_x;
    let gy0 = plot.origin.y + pad_y;
    let gw = (plot.size.x - pad_x * 2.0).max(40.0);
    let gh = (plot.size.y - pad_y * 2.0).max(40.0);

    for step in 1..4 {
        let frac = (step as f32) * 0.25;
        let x = gx0 + gw * frac;
        let y = gy0 + gh * frac;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, gy0),
            end: Vec2::new(x, gy0 + gh),
            color: MidiLearnMatrixColors::draw2d(colors.curve_grid),
            width: 1.0,
            opacity: 0.7,
        });
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(gx0, y),
            end: Vec2::new(gx0 + gw, y),
            color: MidiLearnMatrixColors::draw2d(colors.curve_grid),
            width: 1.0,
            opacity: 0.7,
        });
    }

    let mut prev = Vec2::new(
        gx0,
        gy0 + gh * (1.0 - evaluate_response_curve(active_curve, 0.0)),
    );
    for seg in 1..=CURVE_SAMPLE_SEGMENTS {
        let nx = (seg as f32) / (CURVE_SAMPLE_SEGMENTS as f32);
        let ny = evaluate_response_curve(active_curve, nx);
        let curr = Vec2::new(gx0 + gw * nx, gy0 + gh * (1.0 - ny));
        cmds.push(Draw2dCommand::Line {
            start: prev,
            end: curr,
            color: MidiLearnMatrixColors::draw2d(colors.curve_stroke),
            width: 2.2,
            opacity: 1.0,
        });
        prev = curr;
    }

    let pt_x = gx0 + gw * input_val;
    let pt_y = gy0 + gh * (1.0 - output_val);
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(pt_x, gy0 + gh),
        end: Vec2::new(pt_x, pt_y),
        color: MidiLearnMatrixColors::draw2d(colors.status_warning),
        width: 1.2,
        opacity: 0.85,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(gx0, pt_y),
        end: Vec2::new(pt_x, pt_y),
        color: MidiLearnMatrixColors::draw2d(colors.status_warning),
        width: 1.2,
        opacity: 0.85,
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(pt_x, pt_y),
        radius: 5.0,
        fill: MidiLearnMatrixColors::draw2d(colors.status_warning),
        stroke: MidiLearnMatrixColors::draw2d(colors.text_primary),
        stroke_width: 1.2,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(plot.origin.x + 6.0, plot.origin.y + 4.0, 34.0, 12.0),
        COPY_CURVE_AXIS_OUT,
        9.0,
        MidiLearnMatrixColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            plot.origin.x + plot.size.x - 36.0,
            plot.origin.y + plot.size.y - 14.0,
            32.0,
            12.0,
        ),
        COPY_CURVE_AXIS_IN,
        9.0,
        MidiLearnMatrixColors::draw2d(colors.text_secondary),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(
            p.origin.x + 12.0,
            layout.takeover_btn_rects[0].origin.y - 18.0,
            160.0,
            14.0,
        ),
        COPY_TAKEOVER_SECTION_TITLE,
        11.0,
        MidiLearnMatrixColors::draw2d(colors.text_primary),
    ));

    for (idx, mode) in TakeoverMode::ALL.iter().enumerate() {
        let rect = layout.takeover_btn_rects[idx];
        let selected = *mode == active_takeover;
        push_action_button(
            cmds,
            rect,
            mode.label_zh(),
            if selected {
                colors.selection_fill
            } else {
                colors.card_bg
            },
            if selected {
                colors.selection_border
            } else {
                colors.control_border
            },
            colors.text_primary,
        );
    }

    let desc_rect = layout.takeover_desc_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: desc_rect,
        radii: [5.0; 4],
        fill: MidiLearnMatrixColors::draw2d(colors.card_bg),
        stroke: MidiLearnMatrixColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            desc_rect.origin.x + 10.0,
            desc_rect.origin.y + 7.0,
            desc_rect.size.x - 20.0,
            16.0,
        ),
        active_takeover.description_zh(),
        10.0,
        MidiLearnMatrixColors::draw2d(colors.text_secondary),
    ));
}

fn push_osc_monitor_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &MidiLearnMatrixState,
    layout: &MidiLearnMatrixLayout,
    colors: &MidiLearnMatrixColors,
) {
    let p = layout.osc_panel_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: p,
        radii: [8.0; 4],
        fill: MidiLearnMatrixColors::draw2d(colors.panel_bg),
        stroke: MidiLearnMatrixColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(p.origin.x + 12.0, p.origin.y + 10.0, 200.0, 18.0),
        COPY_OSC_PANEL_TITLE,
        12.5,
        MidiLearnMatrixColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            p.origin.x + p.size.x - 168.0,
            p.origin.y + 12.0,
            156.0,
            14.0,
        ),
        format_osc_counters_zh(state.osc_inbound_count, state.osc_outbound_count),
        10.0,
        MidiLearnMatrixColors::draw2d(colors.text_secondary),
    ));

    let filters = [
        (
            layout.osc_filter_all_rect,
            COPY_OSC_FILTER_ALL,
            OscFilterMode::All,
        ),
        (
            layout.osc_filter_in_rect,
            COPY_OSC_FILTER_IN,
            OscFilterMode::InboundOnly,
        ),
        (
            layout.osc_filter_out_rect,
            COPY_OSC_FILTER_OUT,
            OscFilterMode::OutboundOnly,
        ),
    ];
    for (rect, label, mode) in filters {
        let selected = state.osc_filter_mode == mode;
        push_action_button(
            cmds,
            rect,
            label,
            if selected {
                colors.accent_primary
            } else {
                colors.card_bg
            },
            if selected {
                colors.accent_primary
            } else {
                colors.control_border
            },
            if selected {
                colors.text_on_accent
            } else {
                colors.text_primary
            },
        );
    }

    push_action_button(
        cmds,
        layout.osc_clear_btn_rect,
        COPY_OSC_CLEAR_BTN,
        colors.card_bg,
        colors.control_border,
        colors.text_secondary,
    );

    let search = layout.osc_search_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: search,
        radii: [5.0; 4],
        fill: MidiLearnMatrixColors::draw2d(colors.canvas_bg),
        stroke: MidiLearnMatrixColors::draw2d(colors.control_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            search.origin.x + 8.0,
            search.origin.y + 5.0,
            search.size.x - 16.0,
            14.0,
        ),
        format_search_filter_zh(&state.osc_search_query),
        10.0,
        MidiLearnMatrixColors::draw2d(if state.osc_search_query.trim().is_empty() {
            colors.text_disabled
        } else {
            colors.text_primary
        }),
    ));

    let filtered = state.filtered_osc_messages();
    if filtered.is_empty() {
        let empty_rect = layout.osc_row_rects[0];
        cmds.push(Draw2dCommand::text(
            Rect::new(
                empty_rect.origin.x + 8.0,
                empty_rect.origin.y + 4.0,
                empty_rect.size.x - 16.0,
                16.0,
            ),
            COPY_OSC_EMPTY_HINT,
            10.0,
            MidiLearnMatrixColors::draw2d(colors.text_secondary),
        ));
        return;
    }

    for (idx, msg) in filtered.iter().enumerate() {
        let Some(row_rect) = layout.osc_row_rects.get(idx) else {
            break;
        };
        let dir_color = match msg.direction {
            OscDirection::Inbound => colors.osc_inbound,
            OscDirection::Outbound => colors.osc_outbound,
        };
        let dir_label = match msg.direction {
            OscDirection::Inbound => COPY_OSC_DIR_IN,
            OscDirection::Outbound => COPY_OSC_DIR_OUT,
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: *row_rect,
            radii: [4.0; 4],
            fill: MidiLearnMatrixColors::draw2d(if idx % 2 == 0 {
                colors.card_bg
            } else {
                colors.row_alt_bg
            }),
            stroke: MidiLearnMatrixColors::draw2d(colors.border_subtle),
            stroke_width: 0.8,
            opacity: 1.0,
        });
        let ty = row_rect.origin.y + (row_rect.size.y - 13.0) * 0.5;
        cmds.push(Draw2dCommand::text(
            Rect::new(row_rect.origin.x + 8.0, ty, 38.0, 13.0),
            dir_label,
            9.5,
            MidiLearnMatrixColors::draw2d(dir_color),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                row_rect.origin.x + 48.0,
                ty,
                (row_rect.size.x - 178.0).max(90.0),
                13.0,
            ),
            msg.address.clone(),
            9.5,
            MidiLearnMatrixColors::draw2d(colors.text_primary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(row_rect.origin.x + row_rect.size.x - 126.0, ty, 64.0, 13.0),
            msg.value_summary.clone(),
            9.5,
            MidiLearnMatrixColors::draw2d(colors.text_secondary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(row_rect.origin.x + row_rect.size.x - 60.0, ty, 54.0, 13.0),
            msg.timestamp_label.clone(),
            9.0,
            MidiLearnMatrixColors::draw2d(colors.text_disabled),
        ));
    }
}

fn push_action_button(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    fill: Rgba8,
    stroke: Rgba8,
    text_color: Rgba8,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [5.0; 4],
        fill: MidiLearnMatrixColors::draw2d(fill),
        stroke: MidiLearnMatrixColors::draw2d(stroke),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 8.0,
            rect.origin.y + (rect.size.y - 13.0) * 0.5,
            (rect.size.x - 16.0).max(20.0),
            14.0,
        ),
        label,
        10.0,
        MidiLearnMatrixColors::draw2d(text_color),
    ));
}

#[must_use]
fn compute_matrix_columns(hdr: Rect) -> [(f32, f32); 6] {
    let x = hdr.origin.x + 10.0;
    let w = (hdr.size.x - 20.0).max(320.0);
    let w0 = (w * 0.14).floor();
    let w1 = (w * 0.11).floor();
    let w2 = (w * 0.21).floor();
    let w3 = (w * 0.28).floor();
    let w4 = (w * 0.13).floor();
    let w5 = (w - w0 - w1 - w2 - w3 - w4).max(48.0);
    [
        (x, w0),
        (x + w0, w1),
        (x + w0 + w1, w2),
        (x + w0 + w1 + w2, w3),
        (x + w0 + w1 + w2 + w3, w4),
        (x + w0 + w1 + w2 + w3 + w4, w5),
    ]
}

#[must_use]
fn rect_contains(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}
