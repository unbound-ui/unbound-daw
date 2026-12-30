use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::drum_pad_slicer_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_BADGE_MUTE, COPY_BADGE_SOLO, COPY_BTN_AUTO_SLICE,
    COPY_BTN_EXPORT_MIDI, COPY_BTN_MAP_TO_PADS, COPY_DRAG_SLICE_HINT, COPY_EMPTY_WAVEFORM_HINT,
    COPY_PAD_SECTION_TITLE, COPY_PARAM_CHOKE, COPY_PARAM_DECAY, COPY_PARAM_MUTE, COPY_PARAM_PITCH,
    COPY_PARAM_ROUND_ROBIN, COPY_PARAM_SOLO, COPY_PARAM_TRANSIENT, COPY_PARAMS_SECTION_TITLE,
    COPY_SELECTED_PAD_LABEL, COPY_SENSITIVITY_LABEL, COPY_SLICER_SECTION_TITLE, COPY_VIEW_SUBTITLE,
    COPY_VIEW_TITLE, format_bank_label, format_choke_badge, format_decay_zh, format_layer_count,
    format_pad_code, format_percent_zh, format_pitch_zh, format_slice_count, format_slice_index,
    format_velocity_zh,
};
use crate::views::drum_pad_slicer_ui::layout::{DrumPadSlicerLayout, rect_contains};
use crate::views::drum_pad_slicer_ui::state::{
    BANK_COUNT, CHROME_MAX_PRIMITIVES, DRUM_PAD_SLICER_MAX_PRIMITIVES, DrumPadBankId,
    DrumPadSlicerAction, DrumPadSlicerDragTarget, DrumPadSlicerPointerPhase,
    DrumPadSlicerRenderStats, DrumPadSlicerState, MAX_SLICE_MARKERS, MAX_WAVEFORM_BUCKETS,
    PADS_MAX_PRIMITIVES, PADS_PER_BANK, PARAMS_MAX_PRIMITIVES, SLICER_MAX_PRIMITIVES,
};
use crate::views::drum_pad_slicer_ui::theme_bridge::DrumPadSlicerColors;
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

pub const KEY_DRUM_PAD_SLICER_ROOT: u64 = canvas_key("daw_drum_pad_slicer_root");
pub const KEY_DRUM_PAD_SLICER_CANVAS: u64 = canvas_key("daw_drum_pad_slicer_canvas");

#[must_use]
pub fn build_drum_pad_slicer_commands_with_stats(
    state: &DrumPadSlicerState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> (Vec<Draw2dCommand>, DrumPadSlicerRenderStats) {
    let layout = DrumPadSlicerLayout::compute(viewport_size);
    let colors = DrumPadSlicerColors::for_theme(theme_id);
    let mut cmds = Vec::with_capacity(512);

    let chrome_primitives = push_chrome(&mut cmds, state, &layout, &colors);
    let pads_primitives = push_pads_matrix(&mut cmds, state, &layout, &colors);
    let slicer_primitives = push_slicer_panel(&mut cmds, state, &layout, &colors);
    let params_primitives = push_quick_params(&mut cmds, state, &layout, &colors);

    cmds.truncate(DRUM_PAD_SLICER_MAX_PRIMITIVES);
    let total_primitives = cmds.len();

    (
        cmds,
        DrumPadSlicerRenderStats {
            chrome_primitives,
            pads_primitives,
            slicer_primitives,
            params_primitives,
            total_primitives,
        },
    )
}

#[must_use]
pub fn build_drum_pad_slicer_commands(
    state: &DrumPadSlicerState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> Vec<Draw2dCommand> {
    build_drum_pad_slicer_commands_with_stats(state, viewport_size, theme_id).0
}

pub fn build_drum_pad_slicer_view(
    state: &DrumPadSlicerState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> usize {
    let layout = DrumPadSlicerLayout::compute(viewport_size);
    let colors = DrumPadSlicerColors::for_theme(state.theme_id);
    let (cmds, stats) =
        build_drum_pad_slicer_commands_with_stats(state, viewport_size, state.theme_id);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_rect.size.x))
        .height(Dim::px(layout.root_rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_DRUM_PAD_SLICER_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_DRUM_PAD_SLICER_CANVAS,
            Some(Vec2::new(layout.root_rect.size.x, layout.root_rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_DRUM_PAD_SLICER_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_DRUM_PAD_SLICER_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    stats.total_primitives
}

#[must_use]
pub fn handle_pad_slicer_pointer_event(
    state: &DrumPadSlicerState,
    viewport_size: Vec2,
    pointer_pos: Vec2,
    phase: DrumPadSlicerPointerPhase,
) -> Option<DrumPadSlicerAction> {
    let layout = DrumPadSlicerLayout::compute(viewport_size);

    match phase {
        DrumPadSlicerPointerPhase::Up => {
            if state.active_drag != DrumPadSlicerDragTarget::None {
                Some(DrumPadSlicerAction::EndDrag)
            } else {
                None
            }
        }
        DrumPadSlicerPointerPhase::Move => match state.active_drag {
            DrumPadSlicerDragTarget::SliceMarker(slice_index) => {
                let norm = layout.x_to_slice_norm(pointer_pos.x);
                Some(DrumPadSlicerAction::MoveSliceMarker {
                    slice_index,
                    position_norm: norm,
                })
            }
            DrumPadSlicerDragTarget::None => None,
        },
        DrumPadSlicerPointerPhase::Down => {
            for (idx, rect) in layout.bank_rects.iter().enumerate() {
                if rect_contains(*rect, pointer_pos.x, pointer_pos.y) {
                    return Some(DrumPadSlicerAction::SelectBank(DrumPadBankId::from_index(
                        idx,
                    )));
                }
            }

            for (idx, rect) in layout.pad_rects.iter().enumerate() {
                if rect_contains(*rect, pointer_pos.x, pointer_pos.y) {
                    let rel_y = ((rect.origin.y + rect.size.y - pointer_pos.y)
                        / rect.size.y.max(1.0))
                    .clamp(0.1, 1.0);
                    let velocity = (rel_y * 127.0).round().clamp(16.0, 127.0) as u8;
                    return Some(DrumPadSlicerAction::TriggerPad {
                        local_index: idx,
                        velocity,
                    });
                }
            }

            if rect_contains(layout.auto_slice_btn_rect, pointer_pos.x, pointer_pos.y) {
                return Some(DrumPadSlicerAction::AutoSlice);
            }
            if rect_contains(layout.map_pads_btn_rect, pointer_pos.x, pointer_pos.y) {
                return Some(DrumPadSlicerAction::MapSlicesToCurrentBank);
            }
            if rect_contains(layout.export_midi_btn_rect, pointer_pos.x, pointer_pos.y) {
                return Some(DrumPadSlicerAction::ExportMidiGroove);
            }

            if rect_contains(layout.mute_btn_rect, pointer_pos.x, pointer_pos.y) {
                return Some(DrumPadSlicerAction::ToggleMuteSelected);
            }
            if rect_contains(layout.solo_btn_rect, pointer_pos.x, pointer_pos.y) {
                return Some(DrumPadSlicerAction::ToggleSoloSelected);
            }
            if rect_contains(layout.choke_btn_rect, pointer_pos.x, pointer_pos.y) {
                return Some(DrumPadSlicerAction::CycleChokeGroupSelected);
            }
            if rect_contains(layout.round_robin_btn_rect, pointer_pos.x, pointer_pos.y) {
                return Some(DrumPadSlicerAction::CycleRoundRobinSelected);
            }

            if rect_contains(layout.waveform_plot_rect, pointer_pos.x, pointer_pos.y) {
                for marker in &state.slice_markers {
                    let handle = layout.slice_handle_rect(marker.position_norm);
                    if rect_contains(handle, pointer_pos.x, pointer_pos.y) {
                        return Some(DrumPadSlicerAction::BeginSliceDrag(marker.slice_index));
                    }
                    let sx = layout.slice_x(marker.position_norm);
                    if (pointer_pos.x - sx).abs() <= 6.0 {
                        return Some(DrumPadSlicerAction::BeginSliceDrag(marker.slice_index));
                    }
                }
            }

            None
        }
    }
}

fn push_chrome(
    cmds: &mut Vec<Draw2dCommand>,
    state: &DrumPadSlicerState,
    layout: &DrumPadSlicerLayout,
    colors: &DrumPadSlicerColors,
) -> usize {
    let start = cmds.len();
    let header = layout.header_rect;

    cmds.push(Draw2dCommand::Rect {
        rect: layout.root_rect,
        fill: DrumPadSlicerColors::draw2d(colors.canvas_bg),
        stroke: DrumPadSlicerColors::draw2d(colors.canvas_bg),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: header,
        radii: [8.0; 4],
        fill: DrumPadSlicerColors::draw2d(colors.panel_bg),
        stroke: DrumPadSlicerColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(header.origin.x + 14.0, header.origin.y + 8.0, 260.0, 20.0),
        COPY_VIEW_TITLE,
        15.0,
        DrumPadSlicerColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(header.origin.x + 14.0, header.origin.y + 29.0, 320.0, 16.0),
        COPY_VIEW_SUBTITLE,
        11.0,
        DrumPadSlicerColors::draw2d(colors.text_secondary),
    ));

    for i in 0..BANK_COUNT {
        let active = state.active_bank.index() == i;
        let rect = layout.bank_rects[i];
        let accent = colors.bank_accent(i);
        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [6.0; 4],
            fill: DrumPadSlicerColors::draw2d(if active {
                colors.selection_fill
            } else {
                colors.card_bg
            }),
            stroke: DrumPadSlicerColors::draw2d(if active {
                accent
            } else {
                colors.control_border
            }),
            stroke_width: if active { 1.8 } else { 1.0 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 12.0,
                rect.origin.y + 6.0,
                rect.size.x - 16.0,
                16.0,
            ),
            format_bank_label(i),
            12.0,
            DrumPadSlicerColors::draw2d(if active {
                colors.text_primary
            } else {
                colors.text_secondary
            }),
        ));
    }

    let produced = cmds.len().saturating_sub(start);
    if produced > CHROME_MAX_PRIMITIVES {
        cmds.truncate(start + CHROME_MAX_PRIMITIVES);
        CHROME_MAX_PRIMITIVES
    } else {
        produced
    }
}

fn push_pads_matrix(
    cmds: &mut Vec<Draw2dCommand>,
    state: &DrumPadSlicerState,
    layout: &DrumPadSlicerLayout,
    colors: &DrumPadSlicerColors,
) -> usize {
    let start = cmds.len();
    let panel = layout.pads_panel_rect;
    let bank_label = format_bank_label(state.active_bank.index());
    let bank_accent = colors.bank_accent(state.active_bank.index());
    let any_solo = state.has_any_solo_in_active_bank();

    cmds.push(Draw2dCommand::RoundedRect {
        rect: panel,
        radii: [8.0; 4],
        fill: DrumPadSlicerColors::draw2d(colors.panel_bg),
        stroke: DrumPadSlicerColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(panel.origin.x + 12.0, panel.origin.y + 10.0, 220.0, 18.0),
        format!("{COPY_PAD_SECTION_TITLE} · {bank_label}"),
        13.0,
        DrumPadSlicerColors::draw2d(colors.text_primary),
    ));

    for local_idx in 0..PADS_PER_BANK {
        let rect = layout.pad_rects[local_idx];
        let Some(pad) = state.pad_in_active_bank(local_idx) else {
            continue;
        };
        let is_selected = state.selected_pad_local == local_idx;
        let is_dimmed = pad.muted || (any_solo && !pad.soloed);
        let fill_color = if is_selected {
            colors.selection_fill
        } else {
            colors.card_bg
        };
        let stroke_color = if is_selected {
            colors.focus_ring
        } else if pad.peak_level > 0.1 {
            bank_accent
        } else {
            colors.control_border
        };

        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [6.0; 4],
            fill: DrumPadSlicerColors::draw2d(fill_color),
            stroke: DrumPadSlicerColors::draw2d(stroke_color),
            stroke_width: if is_selected { 2.0 } else { 1.0 },
            opacity: if is_dimmed { 0.55 } else { 1.0 },
        });

        let vel_norm = (f32::from(pad.velocity) / 127.0).clamp(0.0, 1.0);
        let meter_bg = Rect::new(
            rect.origin.x + 6.0,
            rect.origin.y + rect.size.y - 10.0,
            rect.size.x - 12.0,
            5.0,
        );
        cmds.push(Draw2dCommand::Rect {
            rect: meter_bg,
            fill: DrumPadSlicerColors::draw2d(colors.meter_track_bg),
            stroke: DrumPadSlicerColors::draw2d(colors.meter_track_bg),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        let active_w = (meter_bg.size.x * pad.peak_level.clamp(0.0, 1.0)).max(0.0);
        if active_w > 0.5 {
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(
                    meter_bg.origin.x,
                    meter_bg.origin.y,
                    active_w,
                    meter_bg.size.y,
                ),
                fill: DrumPadSlicerColors::draw2d(colors.meter_color_for_level(pad.peak_level)),
                stroke: DrumPadSlicerColors::draw2d(colors.meter_color_for_level(pad.peak_level)),
                stroke_width: 0.0,
                opacity: 0.95,
            });
        }

        let ring_rect = Rect::new(
            rect.origin.x + rect.size.x - 18.0,
            rect.origin.y + 6.0,
            12.0,
            12.0,
        );
        let ring_color = if pad.peak_level > 0.05 {
            colors.meter_color_for_level(pad.peak_level)
        } else {
            colors.meter_segment_off
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: ring_rect,
            radii: [6.0; 4],
            fill: DrumPadSlicerColors::draw2d(colors.meter_track_bg),
            stroke: DrumPadSlicerColors::draw2d(ring_color),
            stroke_width: 2.0,
            opacity: 0.9 + 0.1 * vel_norm,
        });

        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 6.0,
                rect.origin.y + 5.0,
                rect.size.x - 28.0,
                14.0,
            ),
            format_pad_code(bank_label, local_idx),
            10.0,
            DrumPadSlicerColors::draw2d(colors.text_secondary),
        ));

        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 6.0,
                rect.origin.y + 20.0,
                rect.size.x - 12.0,
                16.0,
            ),
            pad.label.as_str(),
            11.0,
            DrumPadSlicerColors::draw2d(colors.text_primary),
        ));

        let layer_text = format_layer_count(pad.velocity_layers);
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 6.0,
                rect.origin.y + 36.0,
                rect.size.x - 12.0,
                13.0,
            ),
            layer_text,
            9.5,
            DrumPadSlicerColors::draw2d(colors.meter_scale_text),
        ));

        if pad.choke_group > 0 {
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    rect.origin.x + 6.0,
                    rect.origin.y + rect.size.y - 24.0,
                    rect.size.x - 36.0,
                    12.0,
                ),
                format_choke_badge(pad.choke_group),
                9.0,
                DrumPadSlicerColors::draw2d(colors.status_warning),
            ));
        }

        if pad.muted {
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    rect.origin.x + rect.size.x - 20.0,
                    rect.origin.y + rect.size.y - 24.0,
                    14.0,
                    12.0,
                ),
                COPY_BADGE_MUTE,
                9.5,
                DrumPadSlicerColors::draw2d(colors.status_error),
            ));
        } else if pad.soloed {
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    rect.origin.x + rect.size.x - 20.0,
                    rect.origin.y + rect.size.y - 24.0,
                    14.0,
                    12.0,
                ),
                COPY_BADGE_SOLO,
                9.5,
                DrumPadSlicerColors::draw2d(colors.status_success),
            ));
        }
    }

    let produced = cmds.len().saturating_sub(start);
    if produced > PADS_MAX_PRIMITIVES {
        cmds.truncate(start + PADS_MAX_PRIMITIVES);
        PADS_MAX_PRIMITIVES
    } else {
        produced
    }
}

fn push_slicer_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &DrumPadSlicerState,
    layout: &DrumPadSlicerLayout,
    colors: &DrumPadSlicerColors,
) -> usize {
    let start = cmds.len();
    let panel = layout.slicer_panel_rect;
    let plot = layout.waveform_plot_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: panel,
        radii: [8.0; 4],
        fill: DrumPadSlicerColors::draw2d(colors.panel_bg),
        stroke: DrumPadSlicerColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(panel.origin.x + 12.0, panel.origin.y + 10.0, 180.0, 18.0),
        COPY_SLICER_SECTION_TITLE,
        13.0,
        DrumPadSlicerColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(
            panel.origin.x + panel.size.x - 230.0,
            panel.origin.y + 11.0,
            218.0,
            16.0,
        ),
        format!(
            "{COPY_SENSITIVITY_LABEL} {} · {}",
            format_percent_zh(state.transient_sensitivity),
            format_slice_count(state.slice_markers.len())
        ),
        10.5,
        DrumPadSlicerColors::draw2d(colors.text_secondary),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: plot,
        radii: [6.0; 4],
        fill: DrumPadSlicerColors::draw2d(colors.lcd_bg),
        stroke: DrumPadSlicerColors::draw2d(colors.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let mid_y = plot.origin.y + plot.size.y * 0.5;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(plot.origin.x, mid_y),
        end: Vec2::new(plot.origin.x + plot.size.x, mid_y),
        color: DrumPadSlicerColors::draw2d(colors.grid_bar),
        width: 1.0,
        opacity: 0.7,
    });

    for step in 1..4 {
        let gx = plot.origin.x + plot.size.x * ((step as f32) / 4.0);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(gx, plot.origin.y),
            end: Vec2::new(gx, plot.origin.y + plot.size.y),
            color: DrumPadSlicerColors::draw2d(colors.grid_beat),
            width: 1.0,
            opacity: 0.45,
        });
    }

    if state.waveform_buckets.is_empty() {
        cmds.push(Draw2dCommand::text(
            Rect::new(plot.origin.x + 16.0, mid_y - 9.0, plot.size.x - 32.0, 18.0),
            COPY_EMPTY_WAVEFORM_HINT,
            11.0,
            DrumPadSlicerColors::draw2d(colors.text_secondary),
        ));
    } else {
        let count = state.waveform_buckets.len().min(MAX_WAVEFORM_BUCKETS);
        let step_w = plot.size.x / (count as f32).max(1.0);
        let bar_w = (step_w * 0.72).max(1.5);
        let half_h = plot.size.y * 0.44;
        for (i, bucket) in state.waveform_buckets.iter().take(count).enumerate() {
            let x = plot.origin.x + (i as f32) * step_w + (step_w - bar_w) * 0.5;
            let top = mid_y - bucket.max_amp.clamp(0.0, 1.0) * half_h;
            let bottom = mid_y - bucket.min_amp.clamp(-1.0, 0.0) * half_h;
            let h = (bottom - top).max(2.0);
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(x, top, bar_w, h),
                fill: DrumPadSlicerColors::draw2d(colors.waveform_fill),
                stroke: DrumPadSlicerColors::draw2d(colors.waveform_peak_stroke),
                stroke_width: 0.5,
                opacity: 0.9,
            });
            let rms_h = (bucket.rms_amp.clamp(0.0, 1.0) * half_h * 1.4).max(1.5);
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(x, mid_y - rms_h * 0.5, bar_w, rms_h),
                fill: DrumPadSlicerColors::draw2d(colors.waveform_rms_fill),
                stroke: DrumPadSlicerColors::draw2d(colors.waveform_rms_fill),
                stroke_width: 0.0,
                opacity: 0.75,
            });
        }
    }

    for marker in state.slice_markers.iter().take(MAX_SLICE_MARKERS) {
        let sx = layout.slice_x(marker.position_norm);
        let is_dragged =
            state.active_drag == DrumPadSlicerDragTarget::SliceMarker(marker.slice_index);
        let line_color = if is_dragged {
            colors.focus_ring
        } else {
            colors.playhead
        };
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(sx, plot.origin.y),
            end: Vec2::new(sx, plot.origin.y + plot.size.y),
            color: DrumPadSlicerColors::draw2d(line_color),
            width: if is_dragged { 2.4 } else { 1.4 },
            opacity: 0.95,
        });
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(sx - 6.0, plot.origin.y + 2.0, 12.0, 14.0),
            radii: [3.0; 4],
            fill: DrumPadSlicerColors::draw2d(if is_dragged {
                colors.accent_primary
            } else {
                colors.overlay_bg
            }),
            stroke: DrumPadSlicerColors::draw2d(line_color),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(sx - 5.0, plot.origin.y + 18.0, 42.0, 12.0),
            format_slice_index(marker.slice_index),
            8.5,
            DrumPadSlicerColors::draw2d(colors.lcd_digits),
        ));
    }

    cmds.push(Draw2dCommand::text(
        Rect::new(plot.origin.x, plot.origin.y - 16.0, plot.size.x, 14.0),
        COPY_DRAG_SLICE_HINT,
        9.5,
        DrumPadSlicerColors::draw2d(colors.text_secondary),
    ));

    push_action_button(
        cmds,
        layout.auto_slice_btn_rect,
        COPY_BTN_AUTO_SLICE,
        false,
        colors,
    );
    push_action_button(
        cmds,
        layout.map_pads_btn_rect,
        COPY_BTN_MAP_TO_PADS,
        true,
        colors,
    );
    push_action_button(
        cmds,
        layout.export_midi_btn_rect,
        COPY_BTN_EXPORT_MIDI,
        false,
        colors,
    );

    let produced = cmds.len().saturating_sub(start);
    if produced > SLICER_MAX_PRIMITIVES {
        cmds.truncate(start + SLICER_MAX_PRIMITIVES);
        SLICER_MAX_PRIMITIVES
    } else {
        produced
    }
}

fn push_action_button(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    primary: bool,
    colors: &DrumPadSlicerColors,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [5.0; 4],
        fill: DrumPadSlicerColors::draw2d(if primary {
            colors.accent_primary
        } else {
            colors.card_bg
        }),
        stroke: DrumPadSlicerColors::draw2d(if primary {
            colors.selection_border
        } else {
            colors.control_border
        }),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 10.0,
            rect.origin.y + 6.0,
            rect.size.x - 16.0,
            15.0,
        ),
        label,
        11.0,
        DrumPadSlicerColors::draw2d(if primary {
            colors.text_on_accent
        } else {
            colors.text_primary
        }),
    ));
}

fn push_quick_params(
    cmds: &mut Vec<Draw2dCommand>,
    state: &DrumPadSlicerState,
    layout: &DrumPadSlicerLayout,
    colors: &DrumPadSlicerColors,
) -> usize {
    let start = cmds.len();
    let panel = layout.params_panel_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: panel,
        radii: [8.0; 4],
        fill: DrumPadSlicerColors::draw2d(colors.panel_bg),
        stroke: DrumPadSlicerColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let header_text = if let Some(pad) = state.selected_pad() {
        format!(
            "{COPY_PARAMS_SECTION_TITLE} · {COPY_SELECTED_PAD_LABEL} {} · {} · {}",
            pad.label,
            format_velocity_zh(pad.velocity),
            state.status_message
        )
    } else {
        COPY_PARAMS_SECTION_TITLE.to_string()
    };

    cmds.push(Draw2dCommand::text(
        Rect::new(
            panel.origin.x + 12.0,
            panel.origin.y + 9.0,
            panel.size.x - 24.0,
            17.0,
        ),
        header_text,
        12.0,
        DrumPadSlicerColors::draw2d(colors.text_primary),
    ));

    if let Some(pad) = state.selected_pad() {
        push_param_card(
            cmds,
            layout.pitch_card_rect,
            COPY_PARAM_PITCH,
            format_pitch_zh(pad.pitch_semitones),
            colors,
        );
        push_param_card(
            cmds,
            layout.decay_card_rect,
            COPY_PARAM_DECAY,
            format_decay_zh(pad.decay_ms),
            colors,
        );
        push_param_card(
            cmds,
            layout.transient_card_rect,
            COPY_PARAM_TRANSIENT,
            format_percent_zh(pad.transient_punch),
            colors,
        );
        push_param_card(
            cmds,
            layout.choke_btn_rect,
            COPY_PARAM_CHOKE,
            format_choke_badge(pad.choke_group),
            colors,
        );
        push_param_card(
            cmds,
            layout.round_robin_btn_rect,
            COPY_PARAM_ROUND_ROBIN,
            pad.round_robin.label_zh().to_string(),
            colors,
        );

        push_toggle_button(
            cmds,
            layout.mute_btn_rect,
            COPY_PARAM_MUTE,
            pad.muted,
            colors.status_error,
            colors,
        );
        push_toggle_button(
            cmds,
            layout.solo_btn_rect,
            COPY_PARAM_SOLO,
            pad.soloed,
            colors.status_success,
            colors,
        );
    }

    let produced = cmds.len().saturating_sub(start);
    if produced > PARAMS_MAX_PRIMITIVES {
        cmds.truncate(start + PARAMS_MAX_PRIMITIVES);
        PARAMS_MAX_PRIMITIVES
    } else {
        produced
    }
}

fn push_param_card(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    value: String,
    colors: &DrumPadSlicerColors,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: DrumPadSlicerColors::draw2d(colors.card_bg),
        stroke: DrumPadSlicerColors::draw2d(colors.border_strong),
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
        label,
        10.0,
        DrumPadSlicerColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 8.0,
            rect.origin.y + 23.0,
            rect.size.x - 16.0,
            16.0,
        ),
        value,
        12.0,
        DrumPadSlicerColors::draw2d(colors.text_primary),
    ));
}

fn push_toggle_button(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    active: bool,
    active_color: crate::views::studio_theme::palette::Rgba8,
    colors: &DrumPadSlicerColors,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: DrumPadSlicerColors::draw2d(if active { active_color } else { colors.card_bg }),
        stroke: DrumPadSlicerColors::draw2d(if active {
            active_color
        } else {
            colors.control_border
        }),
        stroke_width: 1.2,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 12.0,
            rect.origin.y + 15.0,
            rect.size.x - 20.0,
            16.0,
        ),
        label,
        12.0,
        DrumPadSlicerColors::draw2d(if active {
            colors.text_on_accent
        } else {
            colors.text_primary
        }),
    ));
}
