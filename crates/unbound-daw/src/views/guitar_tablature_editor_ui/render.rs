use std::collections::BTreeMap;

use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::guitar_tablature_editor_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_BEND_FULL, COPY_BEND_HALF, COPY_BTN_AUTO_OPTIMIZE,
    COPY_BTN_EXPORT_ASCII, COPY_BTN_FOLLOW_OFF, COPY_BTN_FOLLOW_ON, COPY_BTN_IMPORT_TAB,
    COPY_MEASURE_PREFIX, COPY_MEASURE_SUFFIX, COPY_PALM_MUTE_BADGE, COPY_SECTION_CHORD_STRIP,
    COPY_SECTION_FINGERING_STYLE, COPY_SECTION_INSPECTOR, COPY_SECTION_PICK_DIRECTION,
    COPY_SECTION_SELECTION_SUMMARY, COPY_SECTION_STRUM_SLIDERS, COPY_SECTION_TECHNIQUES,
    COPY_SLIDER_ACCEL_CURVE, COPY_SLIDER_BEND_SEMITONES, COPY_SLIDER_PALM_MUTE,
    COPY_SLIDER_STRUM_SPREAD, COPY_SLIDER_SYMPATHETIC, COPY_SLIDER_TIMING_JITTER, COPY_TITLE_MAIN,
    format_curve_factor, format_ms, format_percent_ratio, format_selection_summary,
    format_semitones, format_tuning_badge, format_zoom_badge,
};
use crate::views::guitar_tablature_editor_ui::state::{
    FingeringStylePreset, GuitarTablatureEditorState, GuitarTablatureLayoutMetrics,
    GuitarTablatureRenderStats, GuitarTablatureUiAction, GuitarTechnique, GuitarTechniqueKind,
    MAX_GUITAR_TABLATURE_PRIMITIVES, MAX_TAB_STRINGS, MIN_TAB_STRINGS, PickDirection,
    TICKS_PER_MEASURE_4_4, TabNoteItem, TabStrumStroke,
};
use crate::views::guitar_tablature_editor_ui::theme::GuitarTablatureStyle;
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

pub const KEY_GUITAR_TAB_ROOT: u64 = canvas_key("daw_guitar_tablature_editor_root");
pub const KEY_GUITAR_TAB_CANVAS: u64 = canvas_key("daw_guitar_tablature_editor_canvas");

const NOTE_HIT_HALF_W: f32 = 14.0;
const NOTE_HIT_HALF_H: f32 = 11.0;

#[must_use]
pub fn build_guitar_tablature_editor_commands(
    state: &GuitarTablatureEditorState,
    canvas_size: Vec2,
    theme_id: DawThemeId,
) -> Vec<Draw2dCommand> {
    let (cmds, _) = build_guitar_tablature_editor_commands_with_stats(state, canvas_size, theme_id);
    cmds
}

#[must_use]
pub fn build_guitar_tablature_editor_commands_with_stats(
    state: &GuitarTablatureEditorState,
    canvas_size: Vec2,
    theme_id: DawThemeId,
) -> (Vec<Draw2dCommand>, GuitarTablatureRenderStats) {
    let width = if canvas_size.x.is_finite() {
        canvas_size.x.max(480.0)
    } else {
        1280.0
    };
    let height = if canvas_size.y.is_finite() {
        canvas_size.y.max(360.0)
    } else {
        800.0
    };
    let root_rect = Rect::new(0.0, 0.0, width, height);
    let layout = GuitarTablatureLayoutMetrics::compute(root_rect, state.zoom_scale);
    let style = GuitarTablatureStyle::from_theme(theme_id);

    let mut cmds = Vec::with_capacity(640);

    cmds.push(Draw2dCommand::Rect {
        rect: root_rect,
        fill: GuitarTablatureStyle::draw2d(style.canvas_bg),
        stroke: Draw2dColor::Token(Token::NONE),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let header_start = cmds.len();
    render_header(state, &layout, &style, &mut cmds);
    let header_primitives = cmds.len().saturating_sub(header_start);

    let chord_start = cmds.len();
    render_chord_strip(state, &layout, &style, &mut cmds);
    let chord_strip_primitives = cmds.len().saturating_sub(chord_start);

    let inspector_start = cmds.len();
    render_inspector_panel(state, &layout, &style, &mut cmds);
    let inspector_primitives = cmds.len().saturating_sub(inspector_start);

    let staff_start = cmds.len();
    render_tablature_staff(state, &layout, &style, &mut cmds);
    render_footer(state, &layout, &style, &mut cmds);
    let staff_primitives = cmds.len().saturating_sub(staff_start);

    if cmds.len() > MAX_GUITAR_TABLATURE_PRIMITIVES {
        cmds.truncate(MAX_GUITAR_TABLATURE_PRIMITIVES);
    }

    let stats = GuitarTablatureRenderStats {
        header_primitives,
        chord_strip_primitives,
        staff_primitives,
        inspector_primitives,
        total_primitives: cmds.len(),
    };
    (cmds, stats)
}

pub fn build_guitar_tablature_view(
    state: &GuitarTablatureEditorState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) {
    let width = if viewport_size.x.is_finite() {
        viewport_size.x.max(480.0)
    } else {
        1280.0
    };
    let height = if viewport_size.y.is_finite() {
        viewport_size.y.max(360.0)
    } else {
        800.0
    };
    let style = GuitarTablatureStyle::from_theme(state.theme);
    let cmds = build_guitar_tablature_editor_commands(state, Vec2::new(width, height), state.theme);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(width))
        .height(Dim::px(height))
        .fill_rgba(style.canvas_bg.to_rgba_array());

    view.container(KEY_GUITAR_TAB_ROOT, root_desc, |root| {
        root.canvas_draw_list(KEY_GUITAR_TAB_CANVAS, Some(Vec2::new(width, height)), cmds);
        root.declare_semantic(KEY_GUITAR_TAB_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_GUITAR_TAB_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });
}

#[must_use]
pub fn handle_guitar_tablature_pointer_event(
    state: &GuitarTablatureEditorState,
    viewport_size: Vec2,
    pointer_xy: [f32; 2],
    is_pressed: bool,
    additive_modifier: bool,
) -> Vec<GuitarTablatureUiAction> {
    if !is_pressed || !pointer_xy[0].is_finite() || !pointer_xy[1].is_finite() {
        return Vec::new();
    }
    let width = if viewport_size.x.is_finite() {
        viewport_size.x.max(480.0)
    } else {
        1280.0
    };
    let height = if viewport_size.y.is_finite() {
        viewport_size.y.max(360.0)
    } else {
        800.0
    };
    let layout =
        GuitarTablatureLayoutMetrics::compute(Rect::new(0.0, 0.0, width, height), state.zoom_scale);
    let px = pointer_xy[0];
    let py = pointer_xy[1];

    if rect_contains(layout.btn_follow_rect, px, py) {
        return vec![GuitarTablatureUiAction::SetFollowPlayhead(
            !state.follow_playhead,
        )];
    }
    if rect_contains(layout.btn_auto_optimize_rect, px, py) {
        return vec![GuitarTablatureUiAction::RequestAutoOptimizeFingering(
            state.fingering_style,
        )];
    }
    if rect_contains(layout.btn_export_rect, px, py) {
        return vec![GuitarTablatureUiAction::RequestExportAsciiTab];
    }
    if rect_contains(layout.btn_import_rect, px, py) {
        return vec![GuitarTablatureUiAction::RequestImportTab];
    }

    for (idx, rect) in layout.technique_rects.iter().enumerate() {
        if rect_contains(*rect, px, py)
            && let Some(kind) = GuitarTechniqueKind::ALL.get(idx)
        {
            return vec![GuitarTablatureUiAction::ToggleTechniqueKind(*kind)];
        }
    }

    for (idx, rect) in layout.pick_direction_rects.iter().enumerate() {
        if rect_contains(*rect, px, py)
            && let Some(dir) = PickDirection::ALL.get(idx)
        {
            let mut updated = state.active_strum_params;
            updated.pick_direction = *dir;
            return vec![GuitarTablatureUiAction::UpdateStrumParams(updated)];
        }
    }

    for (idx, rect) in layout.fingering_style_rects.iter().enumerate() {
        if rect_contains(*rect, px, py)
            && let Some(style_preset) = FingeringStylePreset::ALL.get(idx)
        {
            return vec![GuitarTablatureUiAction::RequestAutoOptimizeFingering(
                *style_preset,
            )];
        }
    }

    for (idx, rect) in layout.slider_rects.iter().enumerate() {
        let hit_rect = Rect::new(rect.origin.x, rect.origin.y - 8.0, rect.size.x, 24.0);
        if rect_contains(hit_rect, px, py) {
            let norm = ((px - rect.origin.x) / rect.size.x.max(1.0)).clamp(0.0, 1.0);
            return match idx {
                0 => {
                    let mut p = state.active_strum_params;
                    p.strum_spread_ms = norm * 120.0;
                    vec![GuitarTablatureUiAction::UpdateStrumParams(p)]
                }
                1 => {
                    let mut p = state.active_strum_params;
                    p.acceleration_curve = 0.4 + norm * 2.1;
                    vec![GuitarTablatureUiAction::UpdateStrumParams(p)]
                }
                2 => {
                    let mut p = state.active_strum_params;
                    p.timing_jitter_ms = norm * 25.0;
                    vec![GuitarTablatureUiAction::UpdateStrumParams(p)]
                }
                3 => {
                    let mut p = state.active_articulation_params;
                    p.palm_mute_depth = norm;
                    vec![GuitarTablatureUiAction::UpdateArticulationParams(p)]
                }
                4 => {
                    let mut p = state.active_articulation_params;
                    p.sympathetic_resonance_mix = norm;
                    vec![GuitarTablatureUiAction::UpdateArticulationParams(p)]
                }
                5 => {
                    let mut p = state.active_articulation_params;
                    p.bend_semitones = norm * 3.0;
                    vec![GuitarTablatureUiAction::UpdateArticulationParams(p)]
                }
                _ => Vec::new(),
            };
        }
    }

    let string_count = state.string_count.clamp(MIN_TAB_STRINGS, MAX_TAB_STRINGS);
    for note in &state.notes {
        let nx = layout.tick_to_x(note.tick, state.scroll_x);
        let ny = layout.string_y(note.pos.string_index, string_count);
        if (px - nx).abs() <= NOTE_HIT_HALF_W && (py - ny).abs() <= NOTE_HIT_HALF_H {
            return vec![GuitarTablatureUiAction::SelectNote {
                note_id: note.note_id,
                additive: additive_modifier,
            }];
        }
    }

    Vec::new()
}

fn render_header(
    state: &GuitarTablatureEditorState,
    layout: &GuitarTablatureLayoutMetrics,
    style: &GuitarTablatureStyle,
    cmds: &mut Vec<Draw2dCommand>,
) {
    cmds.push(Draw2dCommand::Rect {
        rect: layout.header_rect,
        fill: GuitarTablatureStyle::draw2d(style.header_bg),
        stroke: Draw2dColor::Token(Token::NONE),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(
            layout.header_rect.origin.x,
            layout.header_rect.origin.y + layout.header_rect.size.y,
        ),
        end: Vec2::new(
            layout.header_rect.origin.x + layout.header_rect.size.x,
            layout.header_rect.origin.y + layout.header_rect.size.y,
        ),
        color: GuitarTablatureStyle::draw2d(style.border_subtle),
        width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.header_rect.origin.x + 14.0,
            layout.header_rect.origin.y + 13.0,
            170.0,
            22.0,
        ),
        COPY_TITLE_MAIN,
        15.0,
        GuitarTablatureStyle::draw2d(style.text_primary),
    ));

    let bpm = state.measures.first().map_or(120, |m| m.tempo_bpm);
    let badge = format_tuning_badge(state.string_count, state.capo_fret, bpm);
    let badge_rect = Rect::new(
        layout.header_rect.origin.x + 186.0,
        layout.header_rect.origin.y + 11.0,
        248.0,
        26.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: badge_rect,
        radii: [6.0; 4],
        fill: GuitarTablatureStyle::draw2d(style.card_bg),
        stroke: GuitarTablatureStyle::draw2d(style.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            badge_rect.origin.x + 10.0,
            badge_rect.origin.y + 5.0,
            badge_rect.size.x - 16.0,
            16.0,
        ),
        badge,
        11.5,
        GuitarTablatureStyle::draw2d(style.text_secondary),
    ));

    let follow_label = if state.follow_playhead {
        COPY_BTN_FOLLOW_ON
    } else {
        COPY_BTN_FOLLOW_OFF
    };
    push_pill_button(
        cmds,
        layout.btn_follow_rect,
        follow_label,
        state.follow_playhead,
        style,
    );
    push_pill_button(
        cmds,
        layout.btn_auto_optimize_rect,
        COPY_BTN_AUTO_OPTIMIZE,
        true,
        style,
    );
    push_pill_button(
        cmds,
        layout.btn_export_rect,
        COPY_BTN_EXPORT_ASCII,
        false,
        style,
    );
    push_pill_button(
        cmds,
        layout.btn_import_rect,
        COPY_BTN_IMPORT_TAB,
        false,
        style,
    );
}

fn render_chord_strip(
    state: &GuitarTablatureEditorState,
    layout: &GuitarTablatureLayoutMetrics,
    style: &GuitarTablatureStyle,
    cmds: &mut Vec<Draw2dCommand>,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.chord_strip_rect,
        radii: [8.0; 4],
        fill: GuitarTablatureStyle::draw2d(style.panel_bg),
        stroke: GuitarTablatureStyle::draw2d(style.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.chord_strip_rect.origin.x + 12.0,
            layout.chord_strip_rect.origin.y + 8.0,
            180.0,
            16.0,
        ),
        COPY_SECTION_CHORD_STRIP,
        11.5,
        GuitarTablatureStyle::draw2d(style.text_secondary),
    ));

    let max_cards = 4usize.min(state.chord_diagrams.len());
    if max_cards == 0 {
        return;
    }
    let inner_x = layout.chord_strip_rect.origin.x + 12.0;
    let inner_w = layout.chord_strip_rect.size.x - 24.0;
    let card_gap = 10.0;
    let card_w = ((inner_w - card_gap * ((max_cards.saturating_sub(1)) as f32))
        / (max_cards as f32))
        .clamp(112.0, 210.0);
    let card_y = layout.chord_strip_rect.origin.y + 28.0;
    let card_h = layout.chord_strip_rect.size.y - 36.0;

    for (idx, chord) in state.chord_diagrams.iter().take(max_cards).enumerate() {
        let cx = inner_x + (idx as f32) * (card_w + card_gap);
        let card_rect = Rect::new(cx, card_y, card_w, card_h);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: card_rect,
            radii: [6.0; 4],
            fill: GuitarTablatureStyle::draw2d(style.card_bg),
            stroke: GuitarTablatureStyle::draw2d(style.border_subtle),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::text(
            Rect::new(cx + 10.0, card_y + 8.0, 68.0, 18.0),
            chord.symbol.clone(),
            13.5,
            GuitarTablatureStyle::draw2d(style.text_primary),
        ));
        let measure_tag = format!(
            "{COPY_MEASURE_PREFIX}{}{COPY_MEASURE_SUFFIX}",
            u32::from(chord.measure_index) + 1
        );
        cmds.push(Draw2dCommand::text(
            Rect::new(cx + 10.0, card_y + 30.0, 68.0, 15.0),
            measure_tag,
            10.5,
            GuitarTablatureStyle::draw2d(style.text_secondary),
        ));

        let grid_w = 56.0;
        let grid_h = 46.0;
        let gx = (cx + card_w - grid_w - 12.0).max(cx + 70.0);
        let gy = card_y + 14.0;

        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(gx, gy),
            end: Vec2::new(gx + grid_w, gy),
            color: GuitarTablatureStyle::draw2d(style.border_strong),
            width: 2.2,
            opacity: 1.0,
        });
        for fret_row in 1..=4 {
            let fy = gy + (fret_row as f32) * (grid_h / 4.0);
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(gx, fy),
                end: Vec2::new(gx + grid_w, fy),
                color: GuitarTablatureStyle::draw2d(style.border_subtle),
                width: 1.0,
                opacity: 1.0,
            });
        }
        let strings = chord.frets.len().clamp(4, 6);
        let step_x = grid_w / ((strings.saturating_sub(1)).max(1) as f32);
        for s in 0..strings {
            let sx = gx + (s as f32) * step_x;
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(sx, gy),
                end: Vec2::new(sx, gy + grid_h),
                color: GuitarTablatureStyle::draw2d(style.string_line_treble),
                width: 1.0,
                opacity: 1.0,
            });
            if let Some(Some(fret_val)) = chord.frets.get(s) {
                if *fret_val > 0 {
                    let rel = fret_val
                        .saturating_sub(chord.base_fret.saturating_sub(1))
                        .clamp(1, 4);
                    let dot_y = gy + (f32::from(rel) - 0.5) * (grid_h / 4.0);
                    cmds.push(Draw2dCommand::Circle {
                        center: Vec2::new(sx, dot_y),
                        radius: 3.6,
                        fill: GuitarTablatureStyle::draw2d(style.chord_dot),
                        stroke: Draw2dColor::Token(Token::NONE),
                        stroke_width: 0.0,
                        opacity: 1.0,
                    });
                } else {
                    cmds.push(Draw2dCommand::Circle {
                        center: Vec2::new(sx, gy - 5.0),
                        radius: 2.3,
                        fill: Draw2dColor::Token(Token::NONE),
                        stroke: GuitarTablatureStyle::draw2d(style.text_secondary),
                        stroke_width: 1.1,
                        opacity: 1.0,
                    });
                }
            }
        }
    }
}

fn render_tablature_staff(
    state: &GuitarTablatureEditorState,
    layout: &GuitarTablatureLayoutMetrics,
    style: &GuitarTablatureStyle,
    cmds: &mut Vec<Draw2dCommand>,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.staff_card_rect,
        radii: [8.0; 4],
        fill: GuitarTablatureStyle::draw2d(style.panel_bg),
        stroke: GuitarTablatureStyle::draw2d(style.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let inner_staff_rect = Rect::new(
        layout.staff_card_rect.origin.x + 8.0,
        layout.staff_card_rect.origin.y + 8.0,
        layout.staff_card_rect.size.x - 16.0,
        layout.staff_card_rect.size.y - 16.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: inner_staff_rect,
        radii: [6.0; 4],
        fill: GuitarTablatureStyle::draw2d(style.staff_bg),
        stroke: GuitarTablatureStyle::draw2d(style.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let string_count = state.string_count.clamp(MIN_TAB_STRINGS, MAX_TAB_STRINGS);
    let top_y = layout.string_y(0, string_count);
    let bot_y = layout.string_y(string_count.saturating_sub(1), string_count);
    let grid_left = layout.staff_grid_rect.origin.x;
    let grid_right = layout.staff_grid_rect.origin.x + layout.staff_grid_rect.size.x;

    let tab_letters = ["T", "A", "B"];
    let tab_span = (bot_y - top_y).max(48.0);
    for (i, ch) in tab_letters.iter().enumerate() {
        let ty = top_y + tab_span * (0.18 + (i as f32) * 0.28);
        cmds.push(Draw2dCommand::text(
            Rect::new(layout.staff_card_rect.origin.x + 14.0, ty, 16.0, 18.0),
            *ch,
            13.0,
            GuitarTablatureStyle::draw2d(style.accent_primary),
        ));
    }

    for s in 0..string_count {
        let sy = layout.string_y(s, string_count);
        let thickness =
            1.0 + (f32::from(s) / f32::from(string_count.saturating_sub(1).max(1))) * 0.9;
        let line_color = style.string_color(s, string_count);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(grid_left, sy),
            end: Vec2::new(grid_right, sy),
            color: GuitarTablatureStyle::draw2d(line_color),
            width: thickness,
            opacity: 1.0,
        });
        let label = state
            .string_labels
            .get(usize::from(s))
            .map_or("E", String::as_str);
        cmds.push(Draw2dCommand::text(
            Rect::new(grid_left - 22.0, sy - 7.0, 18.0, 14.0),
            label,
            10.5,
            GuitarTablatureStyle::draw2d(style.text_secondary),
        ));
    }

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(grid_left, top_y),
        end: Vec2::new(grid_left, bot_y),
        color: GuitarTablatureStyle::draw2d(style.barline),
        width: 2.0,
        opacity: 1.0,
    });

    for measure in &state.measures {
        let mx = layout.tick_to_x(
            u64::from(measure.index) * TICKS_PER_MEASURE_4_4,
            state.scroll_x,
        ) - 18.0;
        let mx_end = mx + layout.measure_width_px;
        if mx_end < grid_left || mx > grid_right {
            continue;
        }
        let clamped_start = mx.max(grid_left);
        if mx > grid_left + 8.0 && mx < grid_right {
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(mx, top_y),
                end: Vec2::new(mx, bot_y),
                color: GuitarTablatureStyle::draw2d(style.barline),
                width: 1.3,
                opacity: 1.0,
            });
        }
        if mx_end > grid_left + 8.0 && mx_end <= grid_right + 2.0 {
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(mx_end.min(grid_right), top_y),
                end: Vec2::new(mx_end.min(grid_right), bot_y),
                color: GuitarTablatureStyle::draw2d(style.barline),
                width: 1.3,
                opacity: 1.0,
            });
        }
        let num_label = format!("{}", u32::from(measure.index) + 1);
        cmds.push(Draw2dCommand::text(
            Rect::new(clamped_start + 4.0, top_y - 44.0, 24.0, 14.0),
            num_label,
            10.5,
            GuitarTablatureStyle::draw2d(style.text_secondary),
        ));

        if measure.has_palm_mute_span {
            let pm_y = top_y - 26.0;
            let pm_x0 = clamped_start + 6.0;
            let pm_x1 = (mx_end - 8.0).min(grid_right - 4.0);
            if pm_x1 > pm_x0 + 36.0 {
                cmds.push(Draw2dCommand::text(
                    Rect::new(pm_x0, pm_y - 7.0, 32.0, 14.0),
                    COPY_PALM_MUTE_BADGE,
                    10.0,
                    GuitarTablatureStyle::draw2d(style.palm_mute_line),
                ));
                let dash_start = pm_x0 + 30.0;
                let mut dx = dash_start;
                while dx + 8.0 < pm_x1 && cmds.len() + 24 < MAX_GUITAR_TABLATURE_PRIMITIVES {
                    cmds.push(Draw2dCommand::Line {
                        start: Vec2::new(dx, pm_y),
                        end: Vec2::new((dx + 6.0).min(pm_x1), pm_y),
                        color: GuitarTablatureStyle::draw2d(style.palm_mute_line),
                        width: 1.3,
                        opacity: 0.9,
                    });
                    dx += 11.0;
                }
            }
        }
    }

    let mut visible_notes: Vec<(&TabNoteItem, f32, f32)> = Vec::new();
    for note in &state.notes {
        let nx = layout.tick_to_x(note.tick, state.scroll_x);
        if nx < grid_left + 12.0 || nx > grid_right - 12.0 {
            continue;
        }
        let ny = layout.string_y(note.pos.string_index, string_count);
        visible_notes.push((note, nx, ny));
    }

    let mut beat_columns: BTreeMap<u64, (f32, u8, bool, Option<u8>)> = BTreeMap::new();

    for (idx, (note, nx, ny)) in visible_notes.iter().enumerate() {
        if cmds.len() + 36 >= MAX_GUITAR_TABLATURE_PRIMITIVES {
            break;
        }
        let nx = *nx;
        let ny = *ny;

        beat_columns
            .entry(note.tick)
            .and_modify(|entry| {
                entry.1 = entry.1.max(note.duration.beam_count());
                entry.2 |= note.dotted;
            })
            .or_insert((
                nx,
                note.duration.beam_count(),
                note.dotted,
                note.triplet_group,
            ));

        if let Some(stroke) = note.strum {
            let arrow_x = nx - 14.0;
            let a_top = top_y + 2.0;
            let a_bot = bot_y - 2.0;
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(arrow_x, a_top),
                end: Vec2::new(arrow_x, a_bot),
                color: GuitarTablatureStyle::draw2d(style.strum_arrow),
                width: 1.4,
                opacity: 0.9,
            });
            let head = match stroke {
                TabStrumStroke::Down => vec![
                    Vec2::new(arrow_x - 3.5, a_bot - 5.5),
                    Vec2::new(arrow_x, a_bot),
                    Vec2::new(arrow_x + 3.5, a_bot - 5.5),
                ],
                TabStrumStroke::Up => vec![
                    Vec2::new(arrow_x - 3.5, a_top + 5.5),
                    Vec2::new(arrow_x, a_top),
                    Vec2::new(arrow_x + 3.5, a_top + 5.5),
                ],
            };
            cmds.push(Draw2dCommand::Polyline {
                points: head,
                color: GuitarTablatureStyle::draw2d(style.strum_arrow),
                width: 1.4,
                closed: false,
                opacity: 0.9,
            });
        }

        if note.connect_to_next_on_string
            && let Some((next_note, next_x, next_y)) = visible_notes
                .iter()
                .skip(idx + 1)
                .find(|(n, _, _)| n.pos.string_index == note.pos.string_index)
        {
            let has_slide = note
                .techniques
                .iter()
                .any(|t| matches!(t, GuitarTechnique::Slide(_)));
            let has_hp = note
                .techniques
                .iter()
                .any(|t| matches!(t, GuitarTechnique::HammerOn | GuitarTechnique::PullOff));
            if has_slide {
                let slope = if next_note.pos.fret >= note.pos.fret {
                    -5.0
                } else {
                    5.0
                };
                cmds.push(Draw2dCommand::Line {
                    start: Vec2::new(nx + 10.0, ny - slope),
                    end: Vec2::new(*next_x - 10.0, *next_y + slope),
                    color: GuitarTablatureStyle::draw2d(style.legato_arc),
                    width: 1.6,
                    opacity: 1.0,
                });
            }
            if has_hp {
                let mid_x = (nx + *next_x) * 0.5;
                let arc_y = ny.min(*next_y) - 14.0;
                cmds.push(Draw2dCommand::Polyline {
                    points: vec![
                        Vec2::new(nx + 3.0, ny - 8.0),
                        Vec2::new(mid_x, arc_y),
                        Vec2::new(*next_x - 3.0, *next_y - 8.0),
                    ],
                    color: GuitarTablatureStyle::draw2d(style.legato_arc),
                    width: 1.4,
                    closed: false,
                    opacity: 1.0,
                });
                let hp_tag = if note
                    .techniques
                    .iter()
                    .any(|t| matches!(t, GuitarTechnique::HammerOn))
                {
                    "H"
                } else {
                    "P"
                };
                cmds.push(Draw2dCommand::text(
                    Rect::new(mid_x - 4.0, arc_y - 13.0, 12.0, 12.0),
                    hp_tag,
                    9.5,
                    GuitarTablatureStyle::draw2d(style.legato_arc),
                ));
            }
        }

        for tech in &note.techniques {
            if cmds.len() + 24 >= MAX_GUITAR_TABLATURE_PRIMITIVES {
                break;
            }
            match tech {
                GuitarTechnique::Bend { points, .. } => {
                    let peak = points
                        .iter()
                        .map(|p| p.semitone_offset)
                        .fold(1.0_f32, f32::max);
                    let bend_top = top_y - 18.0;
                    cmds.push(Draw2dCommand::Polyline {
                        points: vec![
                            Vec2::new(nx + 9.0, ny),
                            Vec2::new(nx + 17.0, ny - 4.0),
                            Vec2::new(nx + 22.0, (ny + bend_top) * 0.5),
                            Vec2::new(nx + 23.0, bend_top),
                        ],
                        color: GuitarTablatureStyle::draw2d(style.bend_curve),
                        width: 1.6,
                        closed: false,
                        opacity: 1.0,
                    });
                    cmds.push(Draw2dCommand::Polyline {
                        points: vec![
                            Vec2::new(nx + 19.5, bend_top + 5.0),
                            Vec2::new(nx + 23.0, bend_top),
                            Vec2::new(nx + 26.5, bend_top + 5.0),
                        ],
                        color: GuitarTablatureStyle::draw2d(style.bend_curve),
                        width: 1.6,
                        closed: false,
                        opacity: 1.0,
                    });
                    let bend_label = if peak >= 1.5 {
                        COPY_BEND_FULL
                    } else {
                        COPY_BEND_HALF
                    };
                    cmds.push(Draw2dCommand::text(
                        Rect::new(nx + 8.0, bend_top - 15.0, 40.0, 13.0),
                        bend_label,
                        9.5,
                        GuitarTablatureStyle::draw2d(style.bend_curve),
                    ));
                }
                GuitarTechnique::Vibrato { .. } => {
                    let vy = top_y - 12.0;
                    let wave = vec![
                        Vec2::new(nx - 6.0, vy),
                        Vec2::new(nx - 2.0, vy - 3.5),
                        Vec2::new(nx + 2.0, vy + 3.5),
                        Vec2::new(nx + 6.0, vy - 3.5),
                        Vec2::new(nx + 10.0, vy + 3.5),
                        Vec2::new(nx + 14.0, vy),
                    ];
                    cmds.push(Draw2dCommand::Polyline {
                        points: wave,
                        color: GuitarTablatureStyle::draw2d(style.accent_primary),
                        width: 1.4,
                        closed: false,
                        opacity: 0.95,
                    });
                }
                GuitarTechnique::Harmonic { .. } => {
                    let diamond = vec![
                        Vec2::new(nx, ny - 11.0),
                        Vec2::new(nx + 4.0, ny - 15.0),
                        Vec2::new(nx, ny - 19.0),
                        Vec2::new(nx - 4.0, ny - 15.0),
                    ];
                    cmds.push(Draw2dCommand::Polyline {
                        points: diamond,
                        color: GuitarTablatureStyle::draw2d(style.accent_primary),
                        width: 1.3,
                        closed: true,
                        opacity: 1.0,
                    });
                }
                GuitarTechnique::Tap => {
                    cmds.push(Draw2dCommand::text(
                        Rect::new(nx - 4.0, top_y - 18.0, 12.0, 13.0),
                        "T",
                        10.0,
                        GuitarTablatureStyle::draw2d(style.accent_primary),
                    ));
                }
                GuitarTechnique::HammerOn
                | GuitarTechnique::PullOff
                | GuitarTechnique::Slide(_)
                | GuitarTechnique::PalmMute { .. }
                | GuitarTechnique::LetRing => {}
            }
        }

        let selected = state.selected_note_ids.contains(&note.note_id);
        let fret_str = format!("{}", note.pos.fret);
        let cap_w = if fret_str.len() > 1 { 22.0 } else { 16.0 };
        let cap_h = 16.0;
        let cap_rect = Rect::new(nx - cap_w * 0.5, ny - cap_h * 0.5, cap_w, cap_h);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: cap_rect,
            radii: [4.0; 4],
            fill: GuitarTablatureStyle::draw2d(if selected {
                style.selection_fill
            } else {
                style.staff_bg
            }),
            stroke: if selected {
                GuitarTablatureStyle::draw2d(style.selection_border)
            } else {
                Draw2dColor::Token(Token::NONE)
            },
            stroke_width: if selected { 1.4 } else { 0.0 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                cap_rect.origin.x + 3.0,
                cap_rect.origin.y + 1.5,
                cap_w - 4.0,
                13.0,
            ),
            fret_str,
            11.5,
            GuitarTablatureStyle::draw2d(style.text_primary),
        ));
    }

    let stem_top = bot_y + 12.0;
    let stem_bot = bot_y + 38.0;
    let cols: Vec<(u64, f32, u8, bool, Option<u8>)> = beat_columns
        .into_iter()
        .map(|(tick, (x, beams, dotted, trip))| (tick, x, beams, dotted, trip))
        .collect();

    for (idx, (_, cx, beams, dotted, _)) in cols.iter().enumerate() {
        if cmds.len() + 16 >= MAX_GUITAR_TABLATURE_PRIMITIVES {
            break;
        }
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(*cx, stem_top),
            end: Vec2::new(*cx, stem_bot),
            color: GuitarTablatureStyle::draw2d(style.rhythm_stem),
            width: 1.3,
            opacity: 1.0,
        });
        if *dotted {
            cmds.push(Draw2dCommand::Circle {
                center: Vec2::new(*cx + 6.0, stem_bot - 6.0),
                radius: 2.0,
                fill: GuitarTablatureStyle::draw2d(style.rhythm_stem),
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }
        if *beams > 0
            && let Some((_, next_x, next_beams, _, _)) = cols.get(idx + 1)
            && *next_beams > 0
            && (*next_x - *cx) <= layout.measure_width_px * 0.48
        {
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(*cx, stem_bot - 2.5, *next_x - *cx, 3.0),
                fill: GuitarTablatureStyle::draw2d(style.rhythm_stem),
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 1.0,
            });
            if *beams >= 2 && *next_beams >= 2 {
                cmds.push(Draw2dCommand::Rect {
                    rect: Rect::new(*cx, stem_bot - 7.5, *next_x - *cx, 2.5),
                    fill: GuitarTablatureStyle::draw2d(style.rhythm_stem),
                    stroke: Draw2dColor::Token(Token::NONE),
                    stroke_width: 0.0,
                    opacity: 1.0,
                });
            }
        }
    }

    let mut triplet_spans: BTreeMap<u8, (f32, f32)> = BTreeMap::new();
    for (_, cx, _, _, trip) in &cols {
        if let Some(group) = trip {
            triplet_spans
                .entry(*group)
                .and_modify(|span| {
                    span.0 = span.0.min(*cx);
                    span.1 = span.1.max(*cx);
                })
                .or_insert((*cx, *cx));
        }
    }
    for (x0, x1) in triplet_spans.into_values() {
        if x1 > x0 + 10.0 && cmds.len() + 8 < MAX_GUITAR_TABLATURE_PRIMITIVES {
            let ty = stem_bot + 12.0;
            cmds.push(Draw2dCommand::Polyline {
                points: vec![
                    Vec2::new(x0, ty - 4.0),
                    Vec2::new(x0, ty),
                    Vec2::new(x1, ty),
                    Vec2::new(x1, ty - 4.0),
                ],
                color: GuitarTablatureStyle::draw2d(style.text_secondary),
                width: 1.1,
                closed: false,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new((x0 + x1) * 0.5 - 4.0, ty + 1.0, 12.0, 12.0),
                "3",
                10.0,
                GuitarTablatureStyle::draw2d(style.text_secondary),
            ));
        }
    }

    let playhead_x = layout.tick_to_x(state.playhead_tick, state.scroll_x);
    if playhead_x >= grid_left
        && playhead_x <= grid_right
        && cmds.len() + 4 < MAX_GUITAR_TABLATURE_PRIMITIVES
    {
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(playhead_x, top_y - 38.0),
            end: Vec2::new(playhead_x, stem_bot + 6.0),
            color: GuitarTablatureStyle::draw2d(style.playhead),
            width: 2.0,
            opacity: 0.95,
        });
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(playhead_x - 5.0, top_y - 44.0, 10.0, 8.0),
            radii: [3.0; 4],
            fill: GuitarTablatureStyle::draw2d(style.playhead),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }
}

fn render_footer(
    state: &GuitarTablatureEditorState,
    layout: &GuitarTablatureLayoutMetrics,
    style: &GuitarTablatureStyle,
    cmds: &mut Vec<Draw2dCommand>,
) {
    if cmds.len() + 6 >= MAX_GUITAR_TABLATURE_PRIMITIVES {
        return;
    }
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.footer_rect,
        radii: [6.0; 4],
        fill: GuitarTablatureStyle::draw2d(style.panel_bg),
        stroke: GuitarTablatureStyle::draw2d(style.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.footer_rect.origin.x + 12.0,
            layout.footer_rect.origin.y + 9.0,
            (layout.footer_rect.size.x - 240.0).max(160.0),
            16.0,
        ),
        state.status_message.clone(),
        11.0,
        GuitarTablatureStyle::draw2d(style.text_secondary),
    ));

    let track_w = 110.0;
    let track_x = layout.footer_rect.origin.x + layout.footer_rect.size.x - track_w - 86.0;
    let track_y = layout.footer_rect.origin.y + 13.0;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(track_x, track_y, track_w, 8.0),
        radii: [4.0; 4],
        fill: GuitarTablatureStyle::draw2d(style.slider_track),
        stroke: Draw2dColor::Token(Token::NONE),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    let thumb_ratio = (state.scroll_x / 1200.0).clamp(0.0, 0.72);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(
            track_x + thumb_ratio * track_w,
            track_y,
            track_w * 0.28,
            8.0,
        ),
        radii: [4.0; 4],
        fill: GuitarTablatureStyle::draw2d(style.slider_fill),
        stroke: Draw2dColor::Token(Token::NONE),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.footer_rect.origin.x + layout.footer_rect.size.x - 76.0,
            layout.footer_rect.origin.y + 9.0,
            68.0,
            16.0,
        ),
        format_zoom_badge(state.zoom_scale),
        11.0,
        GuitarTablatureStyle::draw2d(style.text_primary),
    ));
}

fn render_inspector_panel(
    state: &GuitarTablatureEditorState,
    layout: &GuitarTablatureLayoutMetrics,
    style: &GuitarTablatureStyle,
    cmds: &mut Vec<Draw2dCommand>,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.inspector_rect,
        radii: [8.0; 4],
        fill: GuitarTablatureStyle::draw2d(style.panel_bg),
        stroke: GuitarTablatureStyle::draw2d(style.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let ins_x = layout.inspector_rect.origin.x + 12.0;
    let ins_w = layout.inspector_rect.size.x - 24.0;

    cmds.push(Draw2dCommand::text(
        Rect::new(ins_x, layout.inspector_rect.origin.y + 11.0, ins_w, 20.0),
        COPY_SECTION_INSPECTOR,
        13.5,
        GuitarTablatureStyle::draw2d(style.text_primary),
    ));
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(ins_x, layout.inspector_rect.origin.y + 34.0),
        end: Vec2::new(ins_x + ins_w, layout.inspector_rect.origin.y + 34.0),
        color: GuitarTablatureStyle::draw2d(style.border_subtle),
        width: 1.0,
        opacity: 1.0,
    });

    let tech_title_y = layout.technique_rects[0].origin.y - 18.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(ins_x, tech_title_y, ins_w, 15.0),
        COPY_SECTION_TECHNIQUES,
        11.0,
        GuitarTablatureStyle::draw2d(style.text_secondary),
    ));
    for (idx, kind) in GuitarTechniqueKind::ALL.iter().enumerate() {
        let active = state.active_techniques.contains(kind);
        push_pill_button(
            cmds,
            layout.technique_rects[idx],
            kind.label(),
            active,
            style,
        );
    }

    let pick_title_y = layout.pick_direction_rects[0].origin.y - 18.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(ins_x, pick_title_y, ins_w, 15.0),
        COPY_SECTION_PICK_DIRECTION,
        11.0,
        GuitarTablatureStyle::draw2d(style.text_secondary),
    ));
    for (idx, dir) in PickDirection::ALL.iter().enumerate() {
        let active = state.active_strum_params.pick_direction == *dir;
        push_pill_button(
            cmds,
            layout.pick_direction_rects[idx],
            dir.label(),
            active,
            style,
        );
    }

    let style_title_y = layout.fingering_style_rects[0].origin.y - 18.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(ins_x, style_title_y, ins_w, 15.0),
        COPY_SECTION_FINGERING_STYLE,
        11.0,
        GuitarTablatureStyle::draw2d(style.text_secondary),
    ));
    for (idx, preset) in FingeringStylePreset::ALL.iter().enumerate() {
        let active = state.fingering_style == *preset;
        push_pill_button(
            cmds,
            layout.fingering_style_rects[idx],
            preset.label(),
            active,
            style,
        );
    }

    let slider_title_y = layout.slider_rects[0].origin.y - 34.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(ins_x, slider_title_y, ins_w, 15.0),
        COPY_SECTION_STRUM_SLIDERS,
        11.0,
        GuitarTablatureStyle::draw2d(style.text_secondary),
    ));

    let sp = state.active_strum_params;
    let ap = state.active_articulation_params;
    let sliders = [
        (
            COPY_SLIDER_STRUM_SPREAD,
            format_ms(sp.strum_spread_ms),
            (sp.strum_spread_ms / 120.0).clamp(0.0, 1.0),
        ),
        (
            COPY_SLIDER_ACCEL_CURVE,
            format_curve_factor(sp.acceleration_curve),
            ((sp.acceleration_curve - 0.4) / 2.1).clamp(0.0, 1.0),
        ),
        (
            COPY_SLIDER_TIMING_JITTER,
            format_ms(sp.timing_jitter_ms),
            (sp.timing_jitter_ms / 25.0).clamp(0.0, 1.0),
        ),
        (
            COPY_SLIDER_PALM_MUTE,
            format_percent_ratio(ap.palm_mute_depth),
            ap.palm_mute_depth.clamp(0.0, 1.0),
        ),
        (
            COPY_SLIDER_SYMPATHETIC,
            format_percent_ratio(ap.sympathetic_resonance_mix),
            ap.sympathetic_resonance_mix.clamp(0.0, 1.0),
        ),
        (
            COPY_SLIDER_BEND_SEMITONES,
            format_semitones(ap.bend_semitones),
            (ap.bend_semitones / 3.0).clamp(0.0, 1.0),
        ),
    ];

    for (idx, (label, val_text, ratio)) in sliders.into_iter().enumerate() {
        let track = layout.slider_rects[idx];
        cmds.push(Draw2dCommand::text(
            Rect::new(
                track.origin.x,
                track.origin.y - 16.0,
                track.size.x - 74.0,
                14.0,
            ),
            label,
            10.5,
            GuitarTablatureStyle::draw2d(style.text_primary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                track.origin.x + track.size.x - 72.0,
                track.origin.y - 16.0,
                72.0,
                14.0,
            ),
            val_text,
            10.5,
            GuitarTablatureStyle::draw2d(style.text_secondary),
        ));
        cmds.push(Draw2dCommand::RoundedRect {
            rect: track,
            radii: [4.0; 4],
            fill: GuitarTablatureStyle::draw2d(style.slider_track),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        let fill_w = (track.size.x * ratio).max(6.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(track.origin.x, track.origin.y, fill_w, track.size.y),
            radii: [4.0; 4],
            fill: GuitarTablatureStyle::draw2d(style.slider_fill),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(
                (track.origin.x + fill_w)
                    .clamp(track.origin.x + 5.0, track.origin.x + track.size.x - 5.0),
                track.origin.y + track.size.y * 0.5,
            ),
            radius: 5.5,
            fill: GuitarTablatureStyle::draw2d(style.text_on_accent),
            stroke: GuitarTablatureStyle::draw2d(style.accent_primary),
            stroke_width: 1.6,
            opacity: 1.0,
        });
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.summary_card_rect,
        radii: [6.0; 4],
        fill: GuitarTablatureStyle::draw2d(style.card_bg),
        stroke: GuitarTablatureStyle::draw2d(style.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.summary_card_rect.origin.x + 10.0,
            layout.summary_card_rect.origin.y + 7.0,
            layout.summary_card_rect.size.x - 20.0,
            14.0,
        ),
        COPY_SECTION_SELECTION_SUMMARY,
        10.5,
        GuitarTablatureStyle::draw2d(style.text_secondary),
    ));

    let primary_note = state
        .selected_note_ids
        .iter()
        .next()
        .and_then(|id| state.notes.iter().find(|n| n.note_id == *id));
    let summary_text = format_selection_summary(
        state.selected_note_ids.len(),
        primary_note.map(|n| n.pos.string_index),
        primary_note.map(|n| n.pos.fret),
        state.active_techniques.len(),
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.summary_card_rect.origin.x + 10.0,
            layout.summary_card_rect.origin.y + 26.0,
            layout.summary_card_rect.size.x - 20.0,
            16.0,
        ),
        summary_text,
        11.0,
        GuitarTablatureStyle::draw2d(style.text_primary),
    ));
}

fn push_pill_button(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    active: bool,
    style: &GuitarTablatureStyle,
) {
    let fill = if active {
        style.accent_primary
    } else {
        style.card_bg
    };
    let border = if active {
        style.accent_primary
    } else {
        style.border_subtle
    };
    let text_col = if active {
        style.text_on_accent
    } else {
        style.text_primary
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: GuitarTablatureStyle::draw2d(fill),
        stroke: GuitarTablatureStyle::draw2d(border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 8.0,
            rect.origin.y + (rect.size.y - 14.0) * 0.5,
            (rect.size.x - 14.0).max(20.0),
            15.0,
        ),
        label,
        11.0,
        GuitarTablatureStyle::draw2d(text_col),
    ));
}

#[must_use]
fn rect_contains(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}
