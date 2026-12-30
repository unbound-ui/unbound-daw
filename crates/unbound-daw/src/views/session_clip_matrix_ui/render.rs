use std::f32::consts::{FRAC_PI_2, TAU};

use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::session_clip_matrix_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_PAN_DOWN, COPY_PAN_LEFT, COPY_PAN_RIGHT, COPY_PAN_UP,
    COPY_SCENE_ACTIVE, COPY_SCENE_HEADER_TITLE, COPY_SCENE_LAUNCH, COPY_SCENE_QUEUED,
    COPY_SLOT_EMPTY, COPY_SLOT_PLAYING, COPY_STOP_ALL, COPY_TRACK_ARM_SHORT, COPY_TRACK_MUTE_SHORT,
    COPY_TRACK_SOLO_SHORT, COPY_TRACK_STOP, COPY_VIEW_TITLE, format_clip_flags_zh,
    format_countdown_beats_zh, format_global_tempo_zh, format_scene_override_zh,
    format_scene_title_zh, format_viewport_window_zh,
};
use crate::views::session_clip_matrix_ui::state::{
    CLIP_MATRIX_COLS, CLIP_MATRIX_ROWS, ClipPlaybackStatus, PointerPhase,
    SESSION_CLIP_MATRIX_MAX_PRIMITIVES, SessionClipMatrixAction, SessionClipMatrixLayout,
    SessionClipMatrixRenderStats, SessionClipMatrixState,
};
use crate::views::session_clip_matrix_ui::theme_bridge::SessionMatrixColors;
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

pub const KEY_SESSION_CLIP_MATRIX_ROOT: u64 = canvas_key("daw_session_clip_matrix_root");
pub const KEY_SESSION_CLIP_MATRIX_CANVAS: u64 = canvas_key("daw_session_clip_matrix_canvas");

const PROGRESS_RING_SEGMENTS: usize = 6;

#[must_use]
pub fn build_session_clip_matrix_commands_with_stats(
    state: &SessionClipMatrixState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> (Vec<Draw2dCommand>, SessionClipMatrixRenderStats) {
    let layout = SessionClipMatrixLayout::compute(viewport_size);
    let colors = SessionMatrixColors::for_theme(theme_id);
    let mut cmds = Vec::with_capacity(768);

    let chrome_start = cmds.len();
    push_header_and_footer(&mut cmds, state, &layout, &colors);
    let chrome_primitives = cmds.len().saturating_sub(chrome_start);

    let track_hdr_start = cmds.len();
    push_track_headers(&mut cmds, state, &layout, &colors);
    let track_header_primitives = cmds.len().saturating_sub(track_hdr_start);

    let cells_start = cmds.len();
    push_matrix_cells(&mut cmds, state, &layout, &colors);
    let matrix_cell_primitives = cmds.len().saturating_sub(cells_start);

    let scenes_start = cmds.len();
    push_scene_column(&mut cmds, state, &layout, &colors);
    let scene_column_primitives = cmds.len().saturating_sub(scenes_start);

    let stop_start = cmds.len();
    push_stop_bar(&mut cmds, state, &layout, &colors);
    let stop_bar_primitives = cmds.len().saturating_sub(stop_start);

    cmds.truncate(SESSION_CLIP_MATRIX_MAX_PRIMITIVES);
    let total_primitives = cmds.len();

    (
        cmds,
        SessionClipMatrixRenderStats {
            chrome_primitives,
            track_header_primitives,
            matrix_cell_primitives,
            scene_column_primitives,
            stop_bar_primitives,
            total_primitives,
        },
    )
}

#[must_use]
pub fn build_session_clip_matrix_commands(
    state: &SessionClipMatrixState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> Vec<Draw2dCommand> {
    build_session_clip_matrix_commands_with_stats(state, viewport_size, theme_id).0
}

pub fn build_session_clip_matrix_view(
    state: &SessionClipMatrixState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> usize {
    let layout = SessionClipMatrixLayout::compute(viewport_size);
    let colors = SessionMatrixColors::for_theme(state.theme_id);
    let (cmds, stats) =
        build_session_clip_matrix_commands_with_stats(state, viewport_size, state.theme_id);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_rect.size.x))
        .height(Dim::px(layout.root_rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_SESSION_CLIP_MATRIX_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_SESSION_CLIP_MATRIX_CANVAS,
            Some(Vec2::new(layout.root_rect.size.x, layout.root_rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_SESSION_CLIP_MATRIX_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_SESSION_CLIP_MATRIX_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    stats.total_primitives
}

#[must_use]
pub fn handle_pointer_event(
    viewport_size: Vec2,
    pointer_pos: Vec2,
    phase: PointerPhase,
) -> Option<SessionClipMatrixAction> {
    if phase != PointerPhase::Down {
        return None;
    }
    let layout = SessionClipMatrixLayout::compute(viewport_size);

    if rect_contains(layout.pan_left_rect, pointer_pos.x, pointer_pos.y) {
        return Some(SessionClipMatrixAction::PanTracks(-1));
    }
    if rect_contains(layout.pan_right_rect, pointer_pos.x, pointer_pos.y) {
        return Some(SessionClipMatrixAction::PanTracks(1));
    }
    if rect_contains(layout.pan_up_rect, pointer_pos.x, pointer_pos.y) {
        return Some(SessionClipMatrixAction::PanScenes(-1));
    }
    if rect_contains(layout.pan_down_rect, pointer_pos.x, pointer_pos.y) {
        return Some(SessionClipMatrixAction::PanScenes(1));
    }

    for col in 0..CLIP_MATRIX_COLS {
        if rect_contains(layout.track_mute_rects[col], pointer_pos.x, pointer_pos.y) {
            return Some(SessionClipMatrixAction::ToggleTrackMute(col));
        }
        if rect_contains(layout.track_solo_rects[col], pointer_pos.x, pointer_pos.y) {
            return Some(SessionClipMatrixAction::ToggleTrackSolo(col));
        }
        if rect_contains(layout.track_arm_rects[col], pointer_pos.x, pointer_pos.y) {
            return Some(SessionClipMatrixAction::ToggleTrackArm(col));
        }
        if rect_contains(layout.track_stop_rects[col], pointer_pos.x, pointer_pos.y) {
            return Some(SessionClipMatrixAction::StopTrack(col));
        }
    }

    if rect_contains(layout.stop_all_rect, pointer_pos.x, pointer_pos.y) {
        return Some(SessionClipMatrixAction::StopAll);
    }

    for row in 0..CLIP_MATRIX_ROWS {
        if rect_contains(layout.scene_launch_rects[row], pointer_pos.x, pointer_pos.y)
            || rect_contains(layout.scene_row_rects[row], pointer_pos.x, pointer_pos.y)
        {
            return Some(SessionClipMatrixAction::LaunchScene(row));
        }
        for (col, &cell_rect) in layout.cell_rects[row].iter().enumerate() {
            if rect_contains(cell_rect, pointer_pos.x, pointer_pos.y) {
                return Some(SessionClipMatrixAction::TriggerClip {
                    track_index: col,
                    scene_index: row,
                });
            }
        }
    }

    None
}

fn push_header_and_footer(
    cmds: &mut Vec<Draw2dCommand>,
    state: &SessionClipMatrixState,
    layout: &SessionClipMatrixLayout,
    colors: &SessionMatrixColors,
) {
    cmds.push(Draw2dCommand::Rect {
        rect: layout.root_rect,
        fill: SessionMatrixColors::draw2d(colors.canvas_bg),
        stroke: SessionMatrixColors::draw2d(colors.canvas_bg),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let header = layout.header_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: header,
        radii: [8.0; 4],
        fill: SessionMatrixColors::draw2d(colors.header_bg),
        stroke: SessionMatrixColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(header.origin.x + 14.0, header.origin.y + 7.0, 236.0, 18.0),
        COPY_VIEW_TITLE,
        14.0,
        SessionMatrixColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(header.origin.x + 14.0, header.origin.y + 26.0, 236.0, 14.0),
        format_viewport_window_zh(
            state.track_offset,
            state.scene_offset,
            state.total_tracks,
            state.total_scenes,
        ),
        9.5,
        SessionMatrixColors::draw2d(colors.text_secondary),
    ));

    let pan_buttons = [
        (layout.pan_left_rect, COPY_PAN_LEFT, state.track_offset > 0),
        (
            layout.pan_right_rect,
            COPY_PAN_RIGHT,
            state.track_offset + CLIP_MATRIX_COLS < state.total_tracks,
        ),
        (layout.pan_up_rect, COPY_PAN_UP, state.scene_offset > 0),
        (
            layout.pan_down_rect,
            COPY_PAN_DOWN,
            state.scene_offset + CLIP_MATRIX_ROWS < state.total_scenes,
        ),
    ];
    for (rect, label, enabled) in pan_buttons {
        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [5.0; 4],
            fill: SessionMatrixColors::draw2d(colors.card_bg),
            stroke: SessionMatrixColors::draw2d(if enabled {
                colors.control_border
            } else {
                colors.border_subtle
            }),
            stroke_width: 1.0,
            opacity: if enabled { 1.0 } else { 0.65 },
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 8.0,
                rect.origin.y + 5.0,
                rect.size.x - 16.0,
                14.0,
            ),
            label,
            9.5,
            SessionMatrixColors::draw2d(if enabled {
                colors.text_primary
            } else {
                colors.text_disabled
            }),
        ));
    }

    let quant_w = 104.0;
    let tempo_w = 176.0;
    let right_edge = header.origin.x + header.size.x - 12.0;
    let quant_rect = Rect::new(right_edge - quant_w, header.origin.y + 10.0, quant_w, 26.0);
    let tempo_rect = Rect::new(
        quant_rect.origin.x - 8.0 - tempo_w,
        header.origin.y + 10.0,
        tempo_w,
        26.0,
    );

    cmds.push(Draw2dCommand::RoundedRect {
        rect: tempo_rect,
        radii: [6.0; 4],
        fill: SessionMatrixColors::draw2d(colors.card_bg),
        stroke: SessionMatrixColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            tempo_rect.origin.x + 10.0,
            tempo_rect.origin.y + 6.0,
            tempo_rect.size.x - 20.0,
            14.0,
        ),
        format_global_tempo_zh(
            state.global_bpm_milli,
            state.global_time_sig.0,
            state.global_time_sig.1,
        ),
        10.0,
        SessionMatrixColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: quant_rect,
        radii: [6.0; 4],
        fill: SessionMatrixColors::draw2d(colors.accent_soft),
        stroke: SessionMatrixColors::draw2d(colors.accent_primary),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            quant_rect.origin.x + 8.0,
            quant_rect.origin.y + 6.0,
            quant_rect.size.x - 16.0,
            14.0,
        ),
        state.global_quantize.label_zh(),
        10.0,
        SessionMatrixColors::draw2d(colors.text_primary),
    ));

    let footer = layout.footer_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: footer,
        radii: [6.0; 4],
        fill: SessionMatrixColors::draw2d(colors.panel_bg),
        stroke: SessionMatrixColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            footer.origin.x + 12.0,
            footer.origin.y + 7.0,
            footer.size.x - 24.0,
            14.0,
        ),
        state.status_notice,
        10.0,
        SessionMatrixColors::draw2d(colors.text_secondary),
    ));
}

fn push_track_headers(
    cmds: &mut Vec<Draw2dCommand>,
    state: &SessionClipMatrixState,
    layout: &SessionClipMatrixLayout,
    colors: &SessionMatrixColors,
) {
    for col in 0..CLIP_MATRIX_COLS {
        let track = &state.tracks[col];
        let rect = layout.track_header_rects[col];
        let swatch = colors.track_swatch(track.swatch_index);

        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [6.0; 4],
            fill: SessionMatrixColors::draw2d(colors.panel_bg),
            stroke: SessionMatrixColors::draw2d(colors.border_subtle),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(
                rect.origin.x + 4.0,
                rect.origin.y + 2.0,
                rect.size.x - 8.0,
                4.0,
            ),
            fill: SessionMatrixColors::draw2d(swatch.accent_bar),
            stroke: SessionMatrixColors::draw2d(swatch.accent_bar),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 7.0,
                rect.origin.y + 9.0,
                rect.size.x - 14.0,
                15.0,
            ),
            track.name.as_str(),
            10.5,
            SessionMatrixColors::draw2d(colors.text_primary),
        ));

        let pills = [
            (
                layout.track_mute_rects[col],
                COPY_TRACK_MUTE_SHORT,
                track.muted,
                colors.status_warning_soft,
                colors.status_warning,
            ),
            (
                layout.track_solo_rects[col],
                COPY_TRACK_SOLO_SHORT,
                track.soloed,
                colors.selection_fill,
                colors.selection_border,
            ),
            (
                layout.track_arm_rects[col],
                COPY_TRACK_ARM_SHORT,
                track.armed,
                colors.status_error_soft,
                colors.status_error,
            ),
        ];
        for (pill_rect, label, active, fill_on, stroke_on) in pills {
            cmds.push(Draw2dCommand::RoundedRect {
                rect: pill_rect,
                radii: [4.0; 4],
                fill: SessionMatrixColors::draw2d(if active { fill_on } else { colors.card_bg }),
                stroke: SessionMatrixColors::draw2d(if active {
                    stroke_on
                } else {
                    colors.border_subtle
                }),
                stroke_width: 1.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    pill_rect.origin.x + 5.0,
                    pill_rect.origin.y + 2.5,
                    pill_rect.size.x - 10.0,
                    13.0,
                ),
                label,
                9.0,
                SessionMatrixColors::draw2d(if active {
                    colors.text_primary
                } else {
                    colors.text_secondary
                }),
            ));
        }

        let meter_x = rect.origin.x + 6.0;
        let meter_y = rect.origin.y + 52.0;
        let meter_w = (rect.size.x - 12.0).max(12.0);
        let meter_h = 8.0;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(meter_x, meter_y, meter_w, meter_h),
            radii: [3.0; 4],
            fill: SessionMatrixColors::draw2d(colors.meter_bg),
            stroke: SessionMatrixColors::draw2d(colors.border_subtle),
            stroke_width: 0.6,
            opacity: 1.0,
        });

        let level = if track.meter_level.is_finite() {
            track.meter_level.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let fill_w = (meter_w * level).max(2.0);
        let meter_color = if level >= 0.85 {
            colors.meter_red
        } else if level >= 0.65 {
            colors.meter_yellow
        } else {
            colors.meter_green
        };
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(
                meter_x + 1.0,
                meter_y + 1.0,
                (fill_w - 2.0).max(1.0),
                meter_h - 2.0,
            ),
            fill: SessionMatrixColors::draw2d(meter_color),
            stroke: SessionMatrixColors::draw2d(meter_color),
            stroke_width: 0.0,
            opacity: if track.muted { 0.38 } else { 1.0 },
        });
    }

    let sh = layout.scene_header_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: sh,
        radii: [6.0; 4],
        fill: SessionMatrixColors::draw2d(colors.panel_bg),
        stroke: SessionMatrixColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            sh.origin.x + 12.0,
            sh.origin.y + 16.0,
            sh.size.x - 24.0,
            18.0,
        ),
        COPY_SCENE_HEADER_TITLE,
        12.5,
        SessionMatrixColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            sh.origin.x + 12.0,
            sh.origin.y + 38.0,
            sh.size.x - 24.0,
            14.0,
        ),
        format_global_tempo_zh(
            state.global_bpm_milli,
            state.global_time_sig.0,
            state.global_time_sig.1,
        ),
        9.5,
        SessionMatrixColors::draw2d(colors.text_secondary),
    ));
}

fn push_matrix_cells(
    cmds: &mut Vec<Draw2dCommand>,
    state: &SessionClipMatrixState,
    layout: &SessionClipMatrixLayout,
    colors: &SessionMatrixColors,
) {
    let blink_high = state.blink_phase >= 0.5;
    for row in 0..CLIP_MATRIX_ROWS {
        for col in 0..CLIP_MATRIX_COLS {
            let slot = &state.slots[row][col];
            let rect = layout.cell_rects[row][col];
            let selected = state.selected_slot == (col, row);
            let swatch = colors.track_swatch(state.tracks[col].swatch_index);

            if slot.is_empty() {
                cmds.push(Draw2dCommand::RoundedRect {
                    rect,
                    radii: [6.0; 4],
                    fill: SessionMatrixColors::draw2d(colors.slot_empty_bg),
                    stroke: SessionMatrixColors::draw2d(if selected {
                        colors.focus_ring
                    } else {
                        colors.border_subtle
                    }),
                    stroke_width: if selected { 2.0 } else { 0.8 },
                    opacity: 1.0,
                });
                cmds.push(Draw2dCommand::text(
                    Rect::new(
                        rect.origin.x + 10.0,
                        rect.origin.y + rect.size.y * 0.42,
                        rect.size.x - 20.0,
                        14.0,
                    ),
                    COPY_SLOT_EMPTY,
                    9.0,
                    SessionMatrixColors::draw2d(colors.text_disabled),
                ));
                continue;
            }

            let (fill_color, stroke_color, stroke_width) = match slot.status {
                ClipPlaybackStatus::Playing => (
                    colors.status_success_soft,
                    if selected {
                        colors.focus_ring
                    } else {
                        colors.status_success
                    },
                    if selected { 2.2 } else { 1.5 },
                ),
                ClipPlaybackStatus::Queued => (
                    if blink_high {
                        colors.status_warning_soft
                    } else {
                        colors.accent_soft
                    },
                    if selected {
                        colors.focus_ring
                    } else {
                        colors.status_warning
                    },
                    2.0,
                ),
                ClipPlaybackStatus::StoppingQueued => (
                    if blink_high {
                        colors.status_error_soft
                    } else {
                        colors.card_bg
                    },
                    if selected {
                        colors.focus_ring
                    } else {
                        colors.status_error
                    },
                    1.8,
                ),
                ClipPlaybackStatus::Stopped | ClipPlaybackStatus::Empty => (
                    if selected {
                        colors.selection_fill
                    } else {
                        colors.slot_populated_bg
                    },
                    if selected {
                        colors.selection_border
                    } else {
                        colors.border_subtle
                    },
                    if selected { 2.0 } else { 1.0 },
                ),
            };

            cmds.push(Draw2dCommand::RoundedRect {
                rect,
                radii: [6.0; 4],
                fill: SessionMatrixColors::draw2d(fill_color),
                stroke: SessionMatrixColors::draw2d(stroke_color),
                stroke_width,
                opacity: 1.0,
            });

            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(
                    rect.origin.x + 2.0,
                    rect.origin.y + 4.0,
                    4.0,
                    rect.size.y - 8.0,
                ),
                fill: SessionMatrixColors::draw2d(swatch.accent_bar),
                stroke: SessionMatrixColors::draw2d(swatch.accent_bar),
                stroke_width: 0.0,
                opacity: 1.0,
            });

            let has_ring = slot.status == ClipPlaybackStatus::Playing;
            let text_right_pad = if has_ring { 30.0 } else { 8.0 };
            let text_w = (rect.size.x - 10.0 - text_right_pad).max(32.0);

            cmds.push(Draw2dCommand::text(
                Rect::new(rect.origin.x + 10.0, rect.origin.y + 6.0, text_w, 15.0),
                slot.name.as_str(),
                10.5,
                SessionMatrixColors::draw2d(colors.text_primary),
            ));

            let flags_text =
                format_clip_flags_zh(slot.launch_mode.label_zh(), slot.looped, slot.legato);
            cmds.push(Draw2dCommand::text(
                Rect::new(rect.origin.x + 10.0, rect.origin.y + 24.0, text_w, 13.0),
                flags_text,
                8.5,
                SessionMatrixColors::draw2d(colors.text_secondary),
            ));

            match slot.status {
                ClipPlaybackStatus::Playing => {
                    cmds.push(Draw2dCommand::text(
                        Rect::new(
                            rect.origin.x + 10.0,
                            rect.origin.y + rect.size.y - 16.0,
                            text_w,
                            13.0,
                        ),
                        COPY_SLOT_PLAYING,
                        8.5,
                        SessionMatrixColors::draw2d(colors.status_success),
                    ));
                    let ring_r = (rect.size.y * 0.19).clamp(8.5, 11.5);
                    let ring_center = Vec2::new(
                        rect.origin.x + rect.size.x - ring_r - 7.0,
                        rect.origin.y + rect.size.y * 0.54,
                    );
                    push_progress_ring(cmds, ring_center, ring_r, slot.progress_ratio, colors);
                }
                ClipPlaybackStatus::Queued => {
                    cmds.push(Draw2dCommand::text(
                        Rect::new(
                            rect.origin.x + 10.0,
                            rect.origin.y + rect.size.y - 16.0,
                            rect.size.x - 16.0,
                            13.0,
                        ),
                        format_countdown_beats_zh(slot.countdown_beats, false),
                        8.5,
                        SessionMatrixColors::draw2d(colors.status_warning),
                    ));
                }
                ClipPlaybackStatus::StoppingQueued => {
                    cmds.push(Draw2dCommand::text(
                        Rect::new(
                            rect.origin.x + 10.0,
                            rect.origin.y + rect.size.y - 16.0,
                            rect.size.x - 16.0,
                            13.0,
                        ),
                        format_countdown_beats_zh(slot.countdown_beats, true),
                        8.5,
                        SessionMatrixColors::draw2d(colors.status_error),
                    ));
                }
                ClipPlaybackStatus::Stopped | ClipPlaybackStatus::Empty => {}
            }
        }
    }
}

fn push_progress_ring(
    cmds: &mut Vec<Draw2dCommand>,
    center: Vec2,
    radius: f32,
    progress_ratio: f32,
    colors: &SessionMatrixColors,
) {
    cmds.push(Draw2dCommand::Circle {
        center,
        radius,
        fill: SessionMatrixColors::draw2d(colors.panel_bg),
        stroke: SessionMatrixColors::draw2d(colors.border_strong),
        stroke_width: 1.5,
        opacity: 1.0,
    });

    let ratio = if progress_ratio.is_finite() {
        progress_ratio.clamp(0.05, 1.0)
    } else {
        0.05
    };
    let active_segments =
        ((ratio * PROGRESS_RING_SEGMENTS as f32).ceil() as usize).clamp(1, PROGRESS_RING_SEGMENTS);
    let step_angle = TAU / PROGRESS_RING_SEGMENTS as f32;
    for seg in 0..active_segments {
        let a0 = -FRAC_PI_2 + seg as f32 * step_angle;
        let a1 = a0 + step_angle;
        let p0 = Vec2::new(center.x + a0.cos() * radius, center.y + a0.sin() * radius);
        let p1 = Vec2::new(center.x + a1.cos() * radius, center.y + a1.sin() * radius);
        cmds.push(Draw2dCommand::Line {
            start: p0,
            end: p1,
            color: SessionMatrixColors::draw2d(colors.status_success),
            width: 2.2,
            opacity: 1.0,
        });
    }
}

fn push_scene_column(
    cmds: &mut Vec<Draw2dCommand>,
    state: &SessionClipMatrixState,
    layout: &SessionClipMatrixLayout,
    colors: &SessionMatrixColors,
) {
    let blink_high = state.blink_phase >= 0.5;
    for row in 0..CLIP_MATRIX_ROWS {
        let scene = &state.scenes[row];
        let rect = layout.scene_row_rects[row];
        let launch_rect = layout.scene_launch_rects[row];
        let logical_idx = state.scene_offset + row;

        let (card_fill, card_stroke) = if scene.active {
            (colors.status_success_soft, colors.status_success)
        } else if scene.queued && blink_high {
            (colors.status_warning_soft, colors.status_warning)
        } else {
            (colors.panel_bg, colors.border_subtle)
        };

        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [6.0; 4],
            fill: SessionMatrixColors::draw2d(card_fill),
            stroke: SessionMatrixColors::draw2d(card_stroke),
            stroke_width: if scene.active || scene.queued {
                1.5
            } else {
                1.0
            },
            opacity: 1.0,
        });

        let indicator_color = if scene.active {
            colors.status_success
        } else if scene.queued {
            colors.status_warning
        } else {
            colors.border_strong
        };
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(
                rect.origin.x + 2.0,
                rect.origin.y + 6.0,
                4.0,
                rect.size.y - 12.0,
            ),
            fill: SessionMatrixColors::draw2d(indicator_color),
            stroke: SessionMatrixColors::draw2d(indicator_color),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        let info_w = (launch_rect.origin.x - rect.origin.x - 16.0).max(56.0);
        cmds.push(Draw2dCommand::text(
            Rect::new(rect.origin.x + 10.0, rect.origin.y + 8.0, info_w, 15.0),
            format_scene_title_zh(logical_idx, scene.name.as_str()),
            10.5,
            SessionMatrixColors::draw2d(colors.text_primary),
        ));

        let meta_text = format_scene_override_zh(scene.bpm_override_milli, scene.time_sig_override);
        cmds.push(Draw2dCommand::text(
            Rect::new(rect.origin.x + 10.0, rect.origin.y + 28.0, info_w, 14.0),
            meta_text,
            9.0,
            SessionMatrixColors::draw2d(colors.text_secondary),
        ));

        let (btn_fill, btn_stroke, btn_label) = if scene.active {
            (
                colors.status_success,
                colors.status_success,
                COPY_SCENE_ACTIVE,
            )
        } else if scene.queued {
            (
                colors.status_warning,
                colors.status_warning,
                COPY_SCENE_QUEUED,
            )
        } else {
            (colors.card_bg, colors.control_border, COPY_SCENE_LAUNCH)
        };
        let btn_text_color = if scene.active || scene.queued {
            colors.text_on_accent
        } else {
            colors.text_primary
        };

        cmds.push(Draw2dCommand::RoundedRect {
            rect: launch_rect,
            radii: [5.0; 4],
            fill: SessionMatrixColors::draw2d(btn_fill),
            stroke: SessionMatrixColors::draw2d(btn_stroke),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                launch_rect.origin.x + 8.0,
                launch_rect.origin.y + (launch_rect.size.y - 13.0) * 0.5,
                launch_rect.size.x - 16.0,
                13.0,
            ),
            btn_label,
            9.5,
            SessionMatrixColors::draw2d(btn_text_color),
        ));
    }
}

fn push_stop_bar(
    cmds: &mut Vec<Draw2dCommand>,
    state: &SessionClipMatrixState,
    layout: &SessionClipMatrixLayout,
    colors: &SessionMatrixColors,
) {
    for (col, &rect) in layout.track_stop_rects.iter().enumerate() {
        let active = state.track_has_active_clip(col);
        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [5.0; 4],
            fill: SessionMatrixColors::draw2d(if active {
                colors.card_bg
            } else {
                colors.panel_bg
            }),
            stroke: SessionMatrixColors::draw2d(if active {
                colors.control_border
            } else {
                colors.border_subtle
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 12.0,
                rect.origin.y + 8.0,
                rect.size.x - 24.0,
                14.0,
            ),
            COPY_TRACK_STOP,
            10.0,
            SessionMatrixColors::draw2d(if active {
                colors.text_primary
            } else {
                colors.text_secondary
            }),
        ));
    }

    let stop_all = layout.stop_all_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: stop_all,
        radii: [5.0; 4],
        fill: SessionMatrixColors::draw2d(colors.status_error_soft),
        stroke: SessionMatrixColors::draw2d(colors.status_error),
        stroke_width: 1.2,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            stop_all.origin.x + 16.0,
            stop_all.origin.y + 8.0,
            stop_all.size.x - 32.0,
            14.0,
        ),
        COPY_STOP_ALL,
        10.5,
        SessionMatrixColors::draw2d(colors.text_primary),
    ));
}

#[must_use]
fn rect_contains(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}
