use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::guitar_fretboard_canvas_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_CAPO_DEC, COPY_CAPO_INC, COPY_LEGEND_AUDITION,
    COPY_LEGEND_CHORD, COPY_LEGEND_ROOT, COPY_LEGEND_SCALE, COPY_RANGE_FULL, COPY_RANGE_HIGH,
    COPY_RANGE_LOW, COPY_RANGE_MID, COPY_STATUS_READY, COPY_VIEW_TITLE, format_audition_readout,
    format_capo_badge, format_header_summary, fret_label_mode_text, handedness_label,
    pitch_class_name, pitch_name_with_octave, scale_degree_name, tuning_preset_label,
};
use crate::views::guitar_fretboard_canvas_ui::state::{
    CONTROL_LABEL_MODES, CONTROL_TUNING_PRESETS, FRET_RANGE_PRESETS, FretLabelMode, FretPosition,
    GuitarFretboardCanvasState, GuitarFretboardLayoutMetrics, GuitarFretboardUiAction, Handedness,
    MAX_CAPO_FRET, MAX_GUITAR_FRETBOARD_PRIMITIVES, MAX_GUITAR_FRETS, rect_contains,
};
use crate::views::guitar_fretboard_canvas_ui::theme::GuitarFretboardStyle;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

const fn canvas_key(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut idx = 0;
    while idx < bytes.len() {
        hash ^= bytes[idx] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        idx += 1;
    }
    hash
}

pub const KEY_GUITAR_FRETBOARD_ROOT: u64 = canvas_key("guitar_fretboard_canvas_ui::root");
pub const KEY_GUITAR_FRETBOARD_CANVAS: u64 = canvas_key("guitar_fretboard_canvas_ui::canvas");

const SINGLE_INLAY_FRETS: [u8; 8] = [3, 5, 7, 9, 15, 17, 19, 21];
const DOUBLE_INLAY_FRETS: [u8; 2] = [12, 24];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GuitarFretboardRenderStats {
    pub control_bar_primitives: usize,
    pub board_primitives: usize,
    pub overlay_primitives: usize,
    pub total_primitives: usize,
}

#[must_use]
pub fn build_guitar_fretboard_canvas_commands_with_stats(
    state: &GuitarFretboardCanvasState,
    canvas_size: Vec2,
    theme_id: DawThemeId,
) -> (Vec<Draw2dCommand>, GuitarFretboardRenderStats) {
    let tokens = StudioThemeTokens::for_theme(theme_id);
    let style = GuitarFretboardStyle::from_tokens(tokens);
    let layout = GuitarFretboardLayoutMetrics::compute(canvas_size, state);
    let mut cmds = Vec::with_capacity(640);

    let start_ctrl = cmds.len();
    push_control_bar_and_footer(state, &layout, &style, &mut cmds);
    let control_bar_primitives = cmds.len().saturating_sub(start_ctrl);

    let start_board = cmds.len();
    push_fretboard_base(state, &layout, &style, &mut cmds);
    let board_primitives = cmds.len().saturating_sub(start_board);

    let start_overlay = cmds.len();
    push_heatmap_and_highlights(state, &layout, &style, &mut cmds);
    let overlay_primitives = cmds.len().saturating_sub(start_overlay);

    if cmds.len() > MAX_GUITAR_FRETBOARD_PRIMITIVES {
        cmds.truncate(MAX_GUITAR_FRETBOARD_PRIMITIVES);
    }

    let stats = GuitarFretboardRenderStats {
        control_bar_primitives,
        board_primitives,
        overlay_primitives: cmds.len().saturating_sub(start_overlay),
        total_primitives: cmds.len(),
    };
    let _ = overlay_primitives;
    (cmds, stats)
}

#[must_use]
pub fn build_guitar_fretboard_canvas_commands(
    state: &GuitarFretboardCanvasState,
    canvas_size: Vec2,
    theme_id: DawThemeId,
) -> Vec<Draw2dCommand> {
    let (cmds, _) = build_guitar_fretboard_canvas_commands_with_stats(state, canvas_size, theme_id);
    cmds
}

pub fn build_guitar_fretboard_view(
    state: &GuitarFretboardCanvasState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) {
    let size = Vec2::new(viewport_size.x.max(640.0), viewport_size.y.max(420.0));
    let style = GuitarFretboardStyle::from_theme(state.theme);
    let cmds = build_guitar_fretboard_canvas_commands(state, size, state.theme);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(size.x))
        .height(Dim::px(size.y))
        .fill_rgba(style.canvas_bg.to_rgba_array());

    view.container(KEY_GUITAR_FRETBOARD_ROOT, root_desc, |root| {
        root.canvas_draw_list(KEY_GUITAR_FRETBOARD_CANVAS, Some(size), cmds);
        root.declare_semantic(KEY_GUITAR_FRETBOARD_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_GUITAR_FRETBOARD_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });
}

#[must_use]
pub fn handle_guitar_fretboard_pointer(
    state: &mut GuitarFretboardCanvasState,
    canvas_size: Vec2,
    pointer: Vec2,
    clicked: bool,
) -> Option<GuitarFretboardUiAction> {
    if !pointer.x.is_finite() || !pointer.y.is_finite() {
        return None;
    }
    let layout = GuitarFretboardLayoutMetrics::compute(canvas_size, state);

    if !clicked {
        state.hovered_position = layout.hit_test_fret(pointer);
        return None;
    }

    for (idx, &btn_rect) in layout.tuning_btn_rects.iter().enumerate() {
        if rect_contains(btn_rect, pointer)
            && let Some(&preset) = CONTROL_TUNING_PRESETS.get(idx)
        {
            return Some(GuitarFretboardUiAction::SelectTuningPreset(preset));
        }
    }

    for (idx, &btn_rect) in layout.label_btn_rects.iter().enumerate() {
        if rect_contains(btn_rect, pointer)
            && let Some(&mode) = CONTROL_LABEL_MODES.get(idx)
        {
            return Some(GuitarFretboardUiAction::SetLabelMode(mode));
        }
    }

    if rect_contains(layout.handedness_btn_rect, pointer) {
        let next = match state.handedness {
            Handedness::RightHanded => Handedness::LeftHanded,
            Handedness::LeftHanded => Handedness::RightHanded,
        };
        return Some(GuitarFretboardUiAction::ToggleHandedness(next));
    }

    if rect_contains(layout.capo_dec_rect, pointer) {
        let next = state.tuning.clamped_capo().saturating_sub(1);
        return Some(GuitarFretboardUiAction::SetCapoFret(next));
    }

    if rect_contains(layout.capo_inc_rect, pointer) {
        let next = state
            .tuning
            .clamped_capo()
            .saturating_add(1)
            .min(MAX_CAPO_FRET);
        return Some(GuitarFretboardUiAction::SetCapoFret(next));
    }

    for (idx, &btn_rect) in layout.range_btn_rects.iter().enumerate() {
        if rect_contains(btn_rect, pointer)
            && let Some(&(start, end)) = FRET_RANGE_PRESETS.get(idx)
        {
            return Some(GuitarFretboardUiAction::SetVisibleFretRange { start, end });
        }
    }

    if let Some(pos) = layout.hit_test_fret(pointer) {
        state.hovered_position = Some(pos);
        if let Some(midi_pitch) = state.tuning.pitch_at(pos) {
            return Some(GuitarFretboardUiAction::AuditionFret {
                pos,
                midi_pitch,
                velocity: 0.85,
            });
        }
    }

    None
}

fn push_pill_button(
    rect: Rect,
    label: &str,
    active: bool,
    style: &GuitarFretboardStyle,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let fill = if active {
        style.accent_primary
    } else {
        style.card_bg
    };
    let stroke = if active {
        style.focus_ring
    } else {
        style.border_subtle
    };
    let text_color = if active {
        style.readable_text_on(style.accent_primary)
    } else {
        style.text_primary
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: GuitarFretboardStyle::draw2d(fill),
        stroke: GuitarFretboardStyle::draw2d(stroke),
        stroke_width: if active { 1.4 } else { 1.0 },
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 6.0,
            rect.origin.y + 7.0,
            (rect.size.x - 12.0).max(20.0),
            16.0,
        ),
        label,
        11.0,
        GuitarFretboardStyle::draw2d(text_color),
    ));
}

fn push_control_bar_and_footer(
    state: &GuitarFretboardCanvasState,
    layout: &GuitarFretboardLayoutMetrics,
    style: &GuitarFretboardStyle,
    cmds: &mut Vec<Draw2dCommand>,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.root_rect,
        radii: [10.0; 4],
        fill: GuitarFretboardStyle::draw2d(style.canvas_bg),
        stroke: GuitarFretboardStyle::draw2d(style.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.header_rect,
        radii: [8.0; 4],
        fill: GuitarFretboardStyle::draw2d(style.header_bg),
        stroke: GuitarFretboardStyle::draw2d(style.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.header_rect.origin.x + 14.0,
            layout.header_rect.origin.y + 12.0,
            260.0,
            22.0,
        ),
        COPY_VIEW_TITLE,
        14.0,
        GuitarFretboardStyle::draw2d(style.text_primary),
    ));

    let summary_text = format_header_summary(
        &state.tuning.name_zh,
        state.tuning.string_count(),
        layout.visible_start_fret,
        layout.visible_end_fret,
        state.tuning.clamped_capo(),
    );
    let summary_w = 340.0_f32.min(layout.header_rect.size.x * 0.45);
    let summary_rect = Rect::new(
        layout.header_rect.origin.x + layout.header_rect.size.x - summary_w - 12.0,
        layout.header_rect.origin.y + 10.0,
        summary_w,
        26.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: summary_rect,
        radii: [6.0; 4],
        fill: GuitarFretboardStyle::draw2d(style.lcd_bg),
        stroke: GuitarFretboardStyle::draw2d(style.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            summary_rect.origin.x + 10.0,
            summary_rect.origin.y + 6.0,
            (summary_rect.size.x - 20.0).max(40.0),
            16.0,
        ),
        summary_text,
        11.0,
        GuitarFretboardStyle::draw2d(style.lcd_digits),
    ));

    for (idx, preset) in CONTROL_TUNING_PRESETS.iter().copied().enumerate() {
        let active = state.tuning.preset == Some(preset);
        push_pill_button(
            layout.tuning_btn_rects[idx],
            tuning_preset_label(preset),
            active,
            style,
            cmds,
        );
    }

    for (idx, mode) in CONTROL_LABEL_MODES.iter().copied().enumerate() {
        let active = state.label_mode == mode;
        push_pill_button(
            layout.label_btn_rects[idx],
            fret_label_mode_text(mode),
            active,
            style,
            cmds,
        );
    }

    push_pill_button(
        layout.handedness_btn_rect,
        handedness_label(state.handedness),
        state.handedness == Handedness::LeftHanded,
        style,
        cmds,
    );

    push_pill_button(layout.capo_dec_rect, COPY_CAPO_DEC, false, style, cmds);

    let capo = state.tuning.clamped_capo();
    let capo_fill = if capo > 0 {
        style.capo_fill
    } else {
        style.card_bg
    };
    let capo_text_color = if capo > 0 {
        style.readable_text_on(style.capo_fill)
    } else {
        style.text_secondary
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.capo_badge_rect,
        radii: [6.0; 4],
        fill: GuitarFretboardStyle::draw2d(capo_fill),
        stroke: GuitarFretboardStyle::draw2d(style.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.capo_badge_rect.origin.x + 8.0,
            layout.capo_badge_rect.origin.y + 7.0,
            (layout.capo_badge_rect.size.x - 16.0).max(20.0),
            16.0,
        ),
        format_capo_badge(capo),
        11.0,
        GuitarFretboardStyle::draw2d(capo_text_color),
    ));

    push_pill_button(layout.capo_inc_rect, COPY_CAPO_INC, false, style, cmds);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.footer_rect,
        radii: [8.0; 4],
        fill: GuitarFretboardStyle::draw2d(style.panel_bg),
        stroke: GuitarFretboardStyle::draw2d(style.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let range_labels = [
        COPY_RANGE_FULL,
        COPY_RANGE_LOW,
        COPY_RANGE_MID,
        COPY_RANGE_HIGH,
    ];
    for (idx, &(s, e)) in FRET_RANGE_PRESETS.iter().enumerate() {
        let active = layout.visible_start_fret == s && layout.visible_end_fret == e;
        push_pill_button(
            layout.range_btn_rects[idx],
            range_labels[idx],
            active,
            style,
            cmds,
        );
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.range_track_rect,
        radii: [6.0; 4],
        fill: GuitarFretboardStyle::draw2d(style.slider_track),
        stroke: GuitarFretboardStyle::draw2d(style.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let frac_start = f32::from(layout.visible_start_fret) / f32::from(MAX_GUITAR_FRETS);
    let frac_end = f32::from(layout.visible_end_fret) / f32::from(MAX_GUITAR_FRETS);
    let thumb_x = layout.range_track_rect.origin.x + layout.range_track_rect.size.x * frac_start;
    let thumb_w = (layout.range_track_rect.size.x * (frac_end - frac_start).max(0.08)).max(12.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(
            thumb_x,
            layout.range_track_rect.origin.y + 1.0,
            thumb_w,
            layout.range_track_rect.size.y - 2.0,
        ),
        radii: [5.0; 4],
        fill: GuitarFretboardStyle::draw2d(style.slider_fill),
        stroke: GuitarFretboardStyle::draw2d(style.focus_ring),
        stroke_width: 0.8,
        opacity: 1.0,
    });

    let legend_items = [
        (style.root_fill, COPY_LEGEND_ROOT),
        (style.chord_fill, COPY_LEGEND_CHORD),
        (style.heat_mid, COPY_LEGEND_SCALE),
        (style.audition_fill, COPY_LEGEND_AUDITION),
    ];
    let mut lx = layout.range_track_rect.origin.x + layout.range_track_rect.size.x + 14.0;
    let ly = layout.footer_rect.origin.y + 27.0;
    for (dot_color, label) in legend_items {
        if lx + 68.0 < layout.footer_rect.origin.x + layout.footer_rect.size.x - 180.0 {
            cmds.push(Draw2dCommand::Circle {
                center: Vec2::new(lx + 5.0, ly),
                radius: 4.5,
                fill: GuitarFretboardStyle::draw2d(dot_color),
                stroke: GuitarFretboardStyle::draw2d(style.border_strong),
                stroke_width: 0.8,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(lx + 13.0, layout.footer_rect.origin.y + 19.0, 56.0, 16.0),
                label,
                10.0,
                GuitarFretboardStyle::draw2d(style.text_secondary),
            ));
            lx += 70.0;
        }
    }

    let status_text = if let Some(pos) = state.auditioning_position {
        if let Some(pitch) = state.tuning.pitch_at(pos) {
            format_audition_readout(pos.string_index, pos.fret, pitch)
        } else {
            COPY_STATUS_READY.to_string()
        }
    } else {
        COPY_STATUS_READY.to_string()
    };
    let status_w = 195.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.footer_rect.origin.x + layout.footer_rect.size.x - status_w - 10.0,
            layout.footer_rect.origin.y + 19.0,
            status_w,
            16.0,
        ),
        status_text,
        10.5,
        GuitarFretboardStyle::draw2d(style.text_primary),
    ));
}

fn push_fretboard_base(
    state: &GuitarFretboardCanvasState,
    layout: &GuitarFretboardLayoutMetrics,
    style: &GuitarFretboardStyle,
    cmds: &mut Vec<Draw2dCommand>,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.board_container_rect,
        radii: [8.0; 4],
        fill: GuitarFretboardStyle::draw2d(style.panel_bg),
        stroke: GuitarFretboardStyle::draw2d(style.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.fretboard_rect,
        radii: [6.0; 4],
        fill: GuitarFretboardStyle::draw2d(style.board_bg),
        stroke: GuitarFretboardStyle::draw2d(style.board_edge),
        stroke_width: 1.5,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.open_column_rect,
        radii: [6.0; 4],
        fill: GuitarFretboardStyle::draw2d(style.nut_fill),
        stroke: GuitarFretboardStyle::draw2d(style.nut_border),
        stroke_width: 1.2,
        opacity: 1.0,
    });

    if let Some(nut_x) = layout.wire_x(0) {
        let nut_rect = Rect::new(
            nut_x - 3.5,
            layout.fretboard_rect.origin.y,
            7.0,
            layout.fretboard_rect.size.y,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: nut_rect,
            radii: [2.0; 4],
            fill: GuitarFretboardStyle::draw2d(style.nut_border),
            stroke: GuitarFretboardStyle::draw2d(style.board_edge),
            stroke_width: 0.8,
            opacity: 1.0,
        });
    }

    for &(fret, wx) in &layout.fret_wire_xs {
        if fret == 0 {
            continue;
        }
        let is_octave = fret == 12 || fret == 24;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(wx, layout.fretboard_rect.origin.y + 1.0),
            end: Vec2::new(
                wx,
                layout.fretboard_rect.origin.y + layout.fretboard_rect.size.y - 1.0,
            ),
            color: GuitarFretboardStyle::draw2d(if is_octave {
                style.fret_wire_octave
            } else {
                style.fret_wire
            }),
            width: if is_octave { 2.4 } else { 1.3 },
            opacity: 0.95,
        });
    }

    let fb_mid_y = layout.fretboard_rect.origin.y + layout.fretboard_rect.size.y * 0.5;
    let fb_q1_y = layout.fretboard_rect.origin.y + layout.fretboard_rect.size.y * 0.28;
    let fb_q3_y = layout.fretboard_rect.origin.y + layout.fretboard_rect.size.y * 0.72;
    for fret in SINGLE_INLAY_FRETS {
        if fret > layout.visible_start_fret
            && fret <= layout.visible_end_fret
            && let Some(cx) = layout.fret_center_x(fret)
        {
            let radius = (layout.fret_slot_width(fret) * 0.16).clamp(3.0, 6.5);
            cmds.push(Draw2dCommand::Circle {
                center: Vec2::new(cx, fb_mid_y),
                radius,
                fill: GuitarFretboardStyle::draw2d(style.inlay_dot),
                stroke: GuitarFretboardStyle::draw2d(style.border_subtle),
                stroke_width: 0.8,
                opacity: 0.45,
            });
        }
    }
    for fret in DOUBLE_INLAY_FRETS {
        if fret > layout.visible_start_fret
            && fret <= layout.visible_end_fret
            && let Some(cx) = layout.fret_center_x(fret)
        {
            let radius = (layout.fret_slot_width(fret) * 0.15).clamp(3.0, 6.0);
            for cy in [fb_q1_y, fb_q3_y] {
                cmds.push(Draw2dCommand::Circle {
                    center: Vec2::new(cx, cy),
                    radius,
                    fill: GuitarFretboardStyle::draw2d(style.inlay_dot),
                    stroke: GuitarFretboardStyle::draw2d(style.border_subtle),
                    stroke_width: 0.8,
                    opacity: 0.55,
                });
            }
        }
    }

    let ruler_y = layout.fretboard_rect.origin.y + layout.fretboard_rect.size.y + 8.0;
    let visible_span = layout
        .visible_end_fret
        .saturating_sub(layout.visible_start_fret);
    for fret in layout.visible_start_fret..=layout.visible_end_fret {
        let is_marker =
            fret == 0 || SINGLE_INLAY_FRETS.contains(&fret) || DOUBLE_INLAY_FRETS.contains(&fret);
        if visible_span > 14 && !is_marker {
            continue;
        }
        if let Some(cx) = layout.fret_center_x(fret) {
            cmds.push(Draw2dCommand::text(
                Rect::new(cx - 10.0, ruler_y, 22.0, 16.0),
                format!("{fret}"),
                10.5,
                GuitarFretboardStyle::draw2d(if is_marker {
                    style.text_primary
                } else {
                    style.text_secondary
                }),
            ));
        }
    }

    let string_count = layout.string_count;
    for (idx, &sy) in layout.string_ys.iter().enumerate() {
        let denom = string_count.saturating_sub(1).max(1) as f32;
        let gauge = 1.2 + (idx as f32 / denom) * 2.1;
        let s_color = style.string_color(idx, string_count);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(layout.fretboard_rect.origin.x, sy),
            end: Vec2::new(
                layout.fretboard_rect.origin.x + layout.fretboard_rect.size.x,
                sy,
            ),
            color: GuitarFretboardStyle::draw2d(s_color),
            width: gauge,
            opacity: 0.92,
        });

        if let Some(&open_pitch) = state.tuning.open_midi_pitches.get(idx) {
            let label = pitch_name_with_octave(open_pitch);
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    layout.open_column_rect.origin.x + 8.0,
                    sy - 7.5,
                    layout.open_column_rect.size.x - 12.0,
                    16.0,
                ),
                label,
                10.5,
                GuitarFretboardStyle::draw2d(style.text_primary),
            ));
        }
    }

    let capo = state.tuning.clamped_capo();
    if capo > 0
        && capo > layout.visible_start_fret
        && capo <= layout.visible_end_fret
        && let Some(cx) = layout.fret_center_x(capo)
    {
        let bar_w = (layout.fret_slot_width(capo) * 0.42).clamp(8.0, 16.0);
        let capo_rect = Rect::new(
            cx - bar_w * 0.5,
            layout.fretboard_rect.origin.y - 10.0,
            bar_w,
            layout.fretboard_rect.size.y + 20.0,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: capo_rect,
            radii: [4.0; 4],
            fill: GuitarFretboardStyle::draw2d(style.capo_fill),
            stroke: GuitarFretboardStyle::draw2d(style.capo_border),
            stroke_width: 1.4,
            opacity: 0.92,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(cx - 28.0, layout.fretboard_rect.origin.y - 26.0, 56.0, 14.0),
            format_capo_badge(capo),
            9.5,
            GuitarFretboardStyle::draw2d(style.text_primary),
        ));
    }
}

fn format_marker_label(
    state: &GuitarFretboardCanvasState,
    pos: FretPosition,
    midi_pitch: u8,
) -> String {
    match state.label_mode {
        FretLabelMode::NoteName => pitch_class_name(midi_pitch % 12).to_string(),
        FretLabelMode::ScaleDegree => {
            scale_degree_name(midi_pitch % 12, state.root_pitch_class).to_string()
        }
        FretLabelMode::FingerNumber => {
            if let Some(&finger) = state.chord_finger_numbers.get(&pos.string_index)
                && state.active_chord_positions.get(&pos.string_index) == Some(&pos.fret)
            {
                format!("{finger}")
            } else if pos.fret == 0 {
                "O".to_string()
            } else {
                format!("{}", pos.fret)
            }
        }
        FretLabelMode::FretNumber => format!("{}", pos.fret),
    }
}

fn push_heatmap_and_highlights(
    state: &GuitarFretboardCanvasState,
    layout: &GuitarFretboardLayoutMetrics,
    style: &GuitarFretboardStyle,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let string_step = if layout.string_ys.len() > 1 {
        (layout.string_ys[1] - layout.string_ys[0]).abs()
    } else {
        36.0
    };
    let max_dot_r = (string_step * 0.36).clamp(6.5, 13.5);
    let capo = state.tuning.clamped_capo();

    for s_idx in 0..layout.string_count {
        let s_u8 = s_idx as u8;
        let sy = layout.string_ys[s_idx];
        let chord_fret = state.active_chord_positions.get(&s_u8).copied();

        for fret in layout.visible_start_fret..=layout.visible_end_fret {
            if cmds.len() + 6 >= MAX_GUITAR_FRETBOARD_PRIMITIVES {
                return;
            }
            if capo > 0 && fret > 0 && fret < capo {
                continue;
            }
            let pos = FretPosition {
                string_index: s_u8,
                fret,
            };
            let Some(midi_pitch) = state.tuning.pitch_at(pos) else {
                continue;
            };
            let Some(cx) = layout.fret_center_x(fret) else {
                continue;
            };
            let pitch_class = midi_pitch % 12;
            let is_root = pitch_class == state.root_pitch_class % 12;
            let is_chord = chord_fret == Some(fret);
            let in_scale = state.is_pitch_class_in_scale(pitch_class);
            let heat = state
                .heatmap_weights
                .get(&(s_u8, fret))
                .copied()
                .filter(|w| w.is_finite())
                .map(|w| w.clamp(0.0, 1.0))
                .unwrap_or(0.0);

            if !is_chord && !in_scale && heat <= 0.05 {
                continue;
            }

            let slot_w = layout.fret_slot_width(fret);
            let base_r = (slot_w * 0.34).min(max_dot_r).max(5.0);

            if is_root && (is_chord || in_scale) {
                cmds.push(Draw2dCommand::Circle {
                    center: Vec2::new(cx, sy),
                    radius: base_r + 2.6,
                    fill: GuitarFretboardStyle::draw2d(style.accent_soft),
                    stroke: GuitarFretboardStyle::draw2d(style.root_ring),
                    stroke_width: 1.6,
                    opacity: 0.95,
                });
                cmds.push(Draw2dCommand::Circle {
                    center: Vec2::new(cx, sy),
                    radius: base_r,
                    fill: GuitarFretboardStyle::draw2d(style.root_fill),
                    stroke: GuitarFretboardStyle::draw2d(style.root_ring),
                    stroke_width: 1.0,
                    opacity: 1.0,
                });
                if slot_w >= 18.0 {
                    let lbl = format_marker_label(state, pos, midi_pitch);
                    let fg = style.readable_text_on(style.root_fill);
                    cmds.push(Draw2dCommand::text(
                        Rect::new(cx - base_r + 1.0, sy - 6.0, base_r * 2.0, 12.0),
                        lbl,
                        9.0,
                        GuitarFretboardStyle::draw2d(fg),
                    ));
                }
            } else if is_chord {
                cmds.push(Draw2dCommand::Circle {
                    center: Vec2::new(cx, sy),
                    radius: base_r,
                    fill: GuitarFretboardStyle::draw2d(style.chord_fill),
                    stroke: GuitarFretboardStyle::draw2d(style.chord_border),
                    stroke_width: 1.2,
                    opacity: 1.0,
                });
                if slot_w >= 18.0 {
                    let lbl = format_marker_label(state, pos, midi_pitch);
                    let fg = style.readable_text_on(style.chord_fill);
                    cmds.push(Draw2dCommand::text(
                        Rect::new(cx - base_r + 1.0, sy - 6.0, base_r * 2.0, 12.0),
                        lbl,
                        9.0,
                        GuitarFretboardStyle::draw2d(fg),
                    ));
                }
            } else {
                let effective_heat = if heat > 0.05 { heat } else { 0.35 };
                let fill_rgba = style.heatmap_color(effective_heat);
                let radius = (base_r * (0.72 + effective_heat * 0.25)).max(4.5);
                cmds.push(Draw2dCommand::Circle {
                    center: Vec2::new(cx, sy),
                    radius,
                    fill: GuitarFretboardStyle::draw2d(fill_rgba),
                    stroke: GuitarFretboardStyle::draw2d(style.border_subtle),
                    stroke_width: 0.8,
                    opacity: 0.35 + effective_heat * 0.55,
                });
                if slot_w >= 26.0 && effective_heat >= 0.45 {
                    let lbl = format_marker_label(state, pos, midi_pitch);
                    let fg = style.readable_text_on(fill_rgba);
                    cmds.push(Draw2dCommand::text(
                        Rect::new(cx - radius + 1.0, sy - 5.5, radius * 2.0, 12.0),
                        lbl,
                        8.5,
                        GuitarFretboardStyle::draw2d(fg),
                    ));
                }
            }
        }
    }

    if let Some(hover) = state.hovered_position
        && cmds.len() + 2 <= MAX_GUITAR_FRETBOARD_PRIMITIVES
        && let (Some(&sy), Some(cx)) = (
            layout.string_ys.get(usize::from(hover.string_index)),
            layout.fret_center_x(hover.fret),
        )
    {
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(cx, sy),
            radius: max_dot_r + 3.5,
            fill: GuitarFretboardStyle::draw2d(style.accent_soft),
            stroke: GuitarFretboardStyle::draw2d(style.hover_ring),
            stroke_width: 1.4,
            opacity: 0.55,
        });
    }

    if let Some(audition) = state.auditioning_position
        && cmds.len() + 4 <= MAX_GUITAR_FRETBOARD_PRIMITIVES
        && let (Some(&sy), Some(cx)) = (
            layout.string_ys.get(usize::from(audition.string_index)),
            layout.fret_center_x(audition.fret),
        )
    {
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(cx, sy),
            radius: max_dot_r + 8.0,
            fill: GuitarFretboardStyle::draw2d(style.accent_soft),
            stroke: GuitarFretboardStyle::draw2d(style.audition_ripple),
            stroke_width: 1.6,
            opacity: 0.45,
        });
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(cx, sy),
            radius: max_dot_r + 4.0,
            fill: GuitarFretboardStyle::draw2d(style.accent_soft),
            stroke: GuitarFretboardStyle::draw2d(style.audition_fill),
            stroke_width: 2.0,
            opacity: 0.85,
        });
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(cx, sy),
            radius: max_dot_r * 0.65,
            fill: GuitarFretboardStyle::draw2d(style.audition_fill),
            stroke: GuitarFretboardStyle::draw2d(style.focus_ring),
            stroke_width: 1.0,
            opacity: 1.0,
        });
    }
}
