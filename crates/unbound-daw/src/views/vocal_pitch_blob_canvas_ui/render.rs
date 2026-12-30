use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    AppContext, AppEvent, Application, Dim, DirtyFlags, EventOutcome, RawNodeDesc, Role,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::studio_theme::ssot::DawThemeId;
use crate::views::vocal_pitch_blob_canvas_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_FOOTER_HINT, COPY_HANDLE_FORMANT, COPY_LEGEND_CORRECTED,
    COPY_LEGEND_HARMONY, COPY_LEGEND_RAW, COPY_LEGEND_SIBILANCE, COPY_NO_SELECTION,
    COPY_RULER_TITLE, COPY_THEME_DARK, COPY_THEME_HC, COPY_THEME_LIGHT, COPY_THEME_WARM,
    COPY_TOGGLE_HARMONY, COPY_TOGGLE_RAW_CURVE, COPY_TOGGLE_SIBILANCE, COPY_VIEW_SUBTITLE,
    COPY_VIEW_TITLE, COPY_VOICE_ALL, format_beat_marker_zh, format_blob_readout_zh,
    format_midi_note_name, format_scale_badge_zh, voice_label_zh,
};
use crate::views::vocal_pitch_blob_canvas_ui::state::{
    BlobCanvasItem, BlobEditTool, PointerPhase, VOCAL_BLOB_CANVAS_MAX_PRIMITIVES,
    VOCAL_BLOB_CANVAS_VOICE_LAYERS, VocalPitchBlobCanvasAction, VocalPitchBlobCanvasLayout,
    VocalPitchBlobCanvasState, VocalPitchBlobRenderStats, is_black_key, is_pitch_in_scale,
};
use crate::views::vocal_pitch_blob_canvas_ui::theme_bridge::VocalPitchBlobCanvasColors;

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

pub const KEY_VOCAL_BLOB_ROOT: u64 = canvas_key("daw_vocal_pitch_blob_canvas_root");
pub const KEY_VOCAL_BLOB_CANVAS: u64 = canvas_key("daw_vocal_pitch_blob_canvas_surface");

const CURVE_SAMPLE_SEGMENTS: usize = 4;
const MAX_RENDERED_BLOBS: usize = 48;
const MAX_RENDERED_OVERLAYS: usize = 64;

pub struct VocalPitchBlobCanvasHarnessApp {
    pub state: VocalPitchBlobCanvasState,
    pub width: f32,
    pub height: f32,
}

impl VocalPitchBlobCanvasHarnessApp {
    #[must_use]
    pub fn new(state: VocalPitchBlobCanvasState, width: f32, height: f32) -> Self {
        Self {
            state,
            width,
            height,
        }
    }
}

impl Application for VocalPitchBlobCanvasHarnessApp {
    type State = VocalPitchBlobCanvasState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        _state: &mut Self::State,
        _event: AppEvent,
        _ctx: &mut AppContext,
    ) -> EventOutcome {
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        let _ =
            build_vocal_pitch_blob_canvas_view(state, Vec2::new(self.width, self.height), builder);
    }
}

#[must_use]
pub fn render_vocal_pitch_blob_canvas(
    state: &VocalPitchBlobCanvasState,
    width: f32,
    height: f32,
) -> Vec<Draw2dCommand> {
    render_vocal_pitch_blob_canvas_with_stats(state, Vec2::new(width, height)).0
}

#[must_use]
pub fn render_vocal_pitch_blob_canvas_with_stats(
    state: &VocalPitchBlobCanvasState,
    viewport_size: Vec2,
) -> (Vec<Draw2dCommand>, VocalPitchBlobRenderStats) {
    let layout = VocalPitchBlobCanvasLayout::compute(viewport_size);
    let colors = VocalPitchBlobCanvasColors::for_theme(state.theme_id);
    let mut cmds = Vec::with_capacity(VOCAL_BLOB_CANVAS_MAX_PRIMITIVES);

    let chrome_start = cmds.len();
    push_header_and_footer(&mut cmds, state, &layout, &colors);
    let chrome_primitives = cmds.len().saturating_sub(chrome_start);

    let ruler_start = cmds.len();
    push_piano_ruler_and_grid(&mut cmds, state, &layout, &colors);
    let ruler_and_grid_primitives = cmds.len().saturating_sub(ruler_start);

    let overlay_start = cmds.len();
    push_harmony_overlay_layer(&mut cmds, state, &layout, &colors);
    let harmony_overlay_primitives = cmds.len().saturating_sub(overlay_start);

    let blob_start = cmds.len();
    push_pitch_blobs_and_curves(&mut cmds, state, &layout, &colors);
    let blob_and_curve_primitives = cmds.len().saturating_sub(blob_start);

    let handle_start = cmds.len();
    push_selected_blob_handles(&mut cmds, state, &layout, &colors);
    let handle_primitives = cmds.len().saturating_sub(handle_start);

    cmds.truncate(VOCAL_BLOB_CANVAS_MAX_PRIMITIVES);
    let total_primitives = cmds.len();

    (
        cmds,
        VocalPitchBlobRenderStats {
            chrome_primitives,
            ruler_and_grid_primitives,
            harmony_overlay_primitives,
            blob_and_curve_primitives,
            handle_primitives,
            total_primitives,
        },
    )
}

pub fn build_vocal_pitch_blob_canvas_view(
    state: &VocalPitchBlobCanvasState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> usize {
    let layout = VocalPitchBlobCanvasLayout::compute(viewport_size);
    let colors = VocalPitchBlobCanvasColors::for_theme(state.theme_id);
    let (cmds, stats) = render_vocal_pitch_blob_canvas_with_stats(state, viewport_size);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_rect.size.x))
        .height(Dim::px(layout.root_rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_VOCAL_BLOB_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_VOCAL_BLOB_CANVAS,
            Some(Vec2::new(layout.root_rect.size.x, layout.root_rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_VOCAL_BLOB_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_VOCAL_BLOB_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    stats.total_primitives
}

#[must_use]
pub fn handle_vocal_pitch_blob_pointer(
    state: &VocalPitchBlobCanvasState,
    viewport_size: Vec2,
    pointer_pos: Vec2,
    phase: PointerPhase,
) -> Vec<VocalPitchBlobCanvasAction> {
    let mut actions = Vec::new();
    if phase != PointerPhase::Down {
        return actions;
    }

    let layout = VocalPitchBlobCanvasLayout::compute(viewport_size);

    for (idx, tool) in BlobEditTool::ALL.iter().enumerate() {
        if VocalPitchBlobCanvasLayout::rect_contains(layout.tool_pill_rects[idx], pointer_pos) {
            actions.push(VocalPitchBlobCanvasAction::SelectTool(*tool));
            return actions;
        }
    }

    if VocalPitchBlobCanvasLayout::rect_contains(layout.toggle_harmony_rect, pointer_pos) {
        actions.push(VocalPitchBlobCanvasAction::ToggleHarmonyOverlay);
        return actions;
    }
    if VocalPitchBlobCanvasLayout::rect_contains(layout.toggle_raw_curve_rect, pointer_pos) {
        actions.push(VocalPitchBlobCanvasAction::ToggleRawPitchCurve);
        return actions;
    }
    if VocalPitchBlobCanvasLayout::rect_contains(layout.toggle_sibilance_rect, pointer_pos) {
        actions.push(VocalPitchBlobCanvasAction::ToggleSibilanceZones);
        return actions;
    }

    if VocalPitchBlobCanvasLayout::rect_contains(layout.voice_all_rect, pointer_pos) {
        actions.push(VocalPitchBlobCanvasAction::FocusHarmonyVoice(None));
        return actions;
    }
    for (idx, rect) in layout.voice_focus_rects.iter().enumerate() {
        if VocalPitchBlobCanvasLayout::rect_contains(*rect, pointer_pos) {
            actions.push(VocalPitchBlobCanvasAction::FocusHarmonyVoice(Some(
                idx as u8,
            )));
            return actions;
        }
    }

    if VocalPitchBlobCanvasLayout::rect_contains(layout.canvas_plot_rect, pointer_pos) {
        for blob in &state.blobs {
            if let Some(rect) = layout.blob_rect(
                blob.start_beat,
                blob.duration_beats,
                blob.target_midi,
                state,
            ) && VocalPitchBlobCanvasLayout::rect_contains(rect, pointer_pos)
            {
                actions.push(VocalPitchBlobCanvasAction::SelectBlob(Some(blob.blob_id)));
                return actions;
            }
        }
        actions.push(VocalPitchBlobCanvasAction::SelectBlob(None));
    }

    actions
}

fn theme_label_zh(theme_id: DawThemeId) -> &'static str {
    match theme_id {
        DawThemeId::Dark => COPY_THEME_DARK,
        DawThemeId::Light => COPY_THEME_LIGHT,
        DawThemeId::WarmAnalog => COPY_THEME_WARM,
        DawThemeId::HighContrast => COPY_THEME_HC,
    }
}

fn push_pill(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    active: bool,
    accent: crate::views::studio_theme::palette::Rgba8,
    colors: &VocalPitchBlobCanvasColors,
) {
    let fill = if active { accent } else { colors.card_bg };
    let stroke = if active {
        colors.focus_ring
    } else {
        colors.control_border
    };
    let text_color = if active {
        colors.text_on_accent
    } else {
        colors.text_primary
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: VocalPitchBlobCanvasColors::draw2d(fill),
        stroke: VocalPitchBlobCanvasColors::draw2d(stroke),
        stroke_width: if active { 1.4 } else { 1.0 },
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 6.0,
            rect.origin.y + 6.0,
            (rect.size.x - 12.0).max(16.0),
            (rect.size.y - 10.0).max(12.0),
        ),
        label,
        11.0,
        VocalPitchBlobCanvasColors::draw2d(text_color),
    ));
}

fn push_header_and_footer(
    cmds: &mut Vec<Draw2dCommand>,
    state: &VocalPitchBlobCanvasState,
    layout: &VocalPitchBlobCanvasLayout,
    colors: &VocalPitchBlobCanvasColors,
) {
    cmds.push(Draw2dCommand::Rect {
        rect: layout.root_rect,
        fill: VocalPitchBlobCanvasColors::draw2d(colors.canvas_bg),
        stroke: VocalPitchBlobCanvasColors::draw2d(colors.canvas_bg),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.header_rect,
        radii: [8.0; 4],
        fill: VocalPitchBlobCanvasColors::draw2d(colors.panel_bg),
        stroke: VocalPitchBlobCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let title_x = layout.header_rect.origin.x + 12.0;
    let title_y = layout.header_rect.origin.y + 8.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(title_x, title_y, 210.0, 18.0),
        COPY_VIEW_TITLE,
        14.0,
        VocalPitchBlobCanvasColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(title_x, title_y + 20.0, 310.0, 14.0),
        COPY_VIEW_SUBTITLE,
        10.0,
        VocalPitchBlobCanvasColors::draw2d(colors.text_secondary),
    ));

    let badge_x = title_x + 216.0;
    let scale_badge_w = 132.0_f32;
    let scale_badge_rect = Rect::new(badge_x, title_y + 1.0, scale_badge_w, 22.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: scale_badge_rect,
        radii: [5.0; 4],
        fill: VocalPitchBlobCanvasColors::draw2d(colors.card_bg),
        stroke: VocalPitchBlobCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let scale_label = format_scale_badge_zh(state.root_pc, state.scale_mask_12);
    cmds.push(Draw2dCommand::text(
        Rect::new(badge_x + 8.0, title_y + 5.0, scale_badge_w - 16.0, 14.0),
        scale_label,
        10.5,
        VocalPitchBlobCanvasColors::draw2d(colors.text_primary),
    ));

    let theme_badge_x = badge_x + scale_badge_w + 8.0;
    let theme_badge_w = 88.0_f32;
    if theme_badge_x + theme_badge_w + 8.0 < layout.toggle_harmony_rect.origin.x {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(theme_badge_x, title_y + 1.0, theme_badge_w, 22.0),
            radii: [5.0; 4],
            fill: VocalPitchBlobCanvasColors::draw2d(colors.card_bg),
            stroke: VocalPitchBlobCanvasColors::draw2d(colors.border_subtle),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                theme_badge_x + 8.0,
                title_y + 5.0,
                theme_badge_w - 16.0,
                14.0,
            ),
            theme_label_zh(state.theme_id),
            10.5,
            VocalPitchBlobCanvasColors::draw2d(colors.text_secondary),
        ));
    }

    push_pill(
        cmds,
        layout.toggle_harmony_rect,
        COPY_TOGGLE_HARMONY,
        state.show_harmony_overlay,
        colors.accent_primary,
        colors,
    );
    push_pill(
        cmds,
        layout.toggle_raw_curve_rect,
        COPY_TOGGLE_RAW_CURVE,
        state.show_raw_pitch_curve,
        colors.accent_primary,
        colors,
    );
    push_pill(
        cmds,
        layout.toggle_sibilance_rect,
        COPY_TOGGLE_SIBILANCE,
        state.show_sibilance_zones,
        colors.accent_primary,
        colors,
    );

    for (idx, tool) in BlobEditTool::ALL.iter().enumerate() {
        push_pill(
            cmds,
            layout.tool_pill_rects[idx],
            tool.label_zh(),
            state.active_tool == *tool,
            colors.accent_primary,
            colors,
        );
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.readout_rect,
        radii: [6.0; 4],
        fill: VocalPitchBlobCanvasColors::draw2d(colors.card_bg),
        stroke: VocalPitchBlobCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let readout_text = match state.selected_blob() {
        Some(blob) => format_blob_readout_zh(
            blob.target_midi,
            blob.drift_cents,
            blob.vibrato_depth_pct,
            blob.formant_shift_cents,
            blob.locked,
        ),
        None => String::from(COPY_NO_SELECTION),
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.readout_rect.origin.x + 10.0,
            layout.readout_rect.origin.y + 6.0,
            (layout.readout_rect.size.x - 20.0).max(40.0),
            14.0,
        ),
        readout_text,
        10.5,
        VocalPitchBlobCanvasColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.footer_rect,
        radii: [8.0; 4],
        fill: VocalPitchBlobCanvasColors::draw2d(colors.panel_bg),
        stroke: VocalPitchBlobCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    push_pill(
        cmds,
        layout.voice_all_rect,
        COPY_VOICE_ALL,
        state.focused_harmony_voice.is_none(),
        colors.accent_primary,
        colors,
    );
    for (idx, rect) in layout.voice_focus_rects.iter().enumerate() {
        let voice_idx = idx as u8;
        let active = state.focused_harmony_voice == Some(voice_idx);
        push_pill(
            cmds,
            *rect,
            voice_label_zh(voice_idx),
            active,
            colors.voice_color(voice_idx),
            colors,
        );
    }

    let legend_start_x = layout.voice_focus_rects[VOCAL_BLOB_CANVAS_VOICE_LAYERS - 1]
        .origin
        .x
        + 88.0;
    let footer_right = layout.footer_rect.origin.x + layout.footer_rect.size.x - 12.0;
    let legend_y = layout.footer_rect.origin.y + 14.0;
    let legends = [
        (colors.raw_pitch_curve, COPY_LEGEND_RAW),
        (colors.corrected_pitch_curve, COPY_LEGEND_CORRECTED),
        (colors.sibilance_zone, COPY_LEGEND_SIBILANCE),
        (colors.voice_color(0), COPY_LEGEND_HARMONY),
    ];
    let mut cursor_x = legend_start_x;
    for (swatch, label) in legends {
        if cursor_x + 74.0 > footer_right {
            break;
        }
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(cursor_x + 5.0, legend_y + 7.0),
            radius: 4.0,
            fill: VocalPitchBlobCanvasColors::draw2d(swatch),
            stroke: VocalPitchBlobCanvasColors::draw2d(colors.border_subtle),
            stroke_width: 0.6,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(cursor_x + 13.0, legend_y, 58.0, 14.0),
            label,
            10.0,
            VocalPitchBlobCanvasColors::draw2d(colors.text_secondary),
        ));
        cursor_x += 74.0;
    }

    if cursor_x + 160.0 <= footer_right {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                cursor_x + 6.0,
                legend_y,
                footer_right - cursor_x - 6.0,
                14.0,
            ),
            COPY_FOOTER_HINT,
            10.0,
            VocalPitchBlobCanvasColors::draw2d(colors.text_secondary),
        ));
    }
}

fn push_piano_ruler_and_grid(
    cmds: &mut Vec<Draw2dCommand>,
    state: &VocalPitchBlobCanvasState,
    layout: &VocalPitchBlobCanvasLayout,
    colors: &VocalPitchBlobCanvasColors,
) {
    cmds.push(Draw2dCommand::Rect {
        rect: layout.ruler_corner_rect,
        fill: VocalPitchBlobCanvasColors::draw2d(colors.panel_bg),
        stroke: VocalPitchBlobCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.ruler_corner_rect.origin.x + 10.0,
            layout.ruler_corner_rect.origin.y + 5.0,
            layout.ruler_corner_rect.size.x - 16.0,
            14.0,
        ),
        COPY_RULER_TITLE,
        10.0,
        VocalPitchBlobCanvasColors::draw2d(colors.text_secondary),
    ));

    cmds.push(Draw2dCommand::Rect {
        rect: layout.beat_ruler_rect,
        fill: VocalPitchBlobCanvasColors::draw2d(colors.panel_bg),
        stroke: VocalPitchBlobCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::Rect {
        rect: layout.canvas_plot_rect,
        fill: VocalPitchBlobCanvasColors::draw2d(colors.plot_bg),
        stroke: VocalPitchBlobCanvasColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let min_midi = state.min_visible_midi;
    let max_midi = state.max_visible_midi.max(min_midi);
    let row_h = layout.semitone_height(min_midi, max_midi);

    for midi in min_midi..=max_midi {
        let row_index = usize::from(max_midi - midi);
        let row_y = layout.piano_ruler_rect.origin.y + (row_index as f32) * row_h;
        let clamped_h = (layout.piano_ruler_rect.origin.y + layout.piano_ruler_rect.size.y - row_y)
            .min(row_h)
            .max(1.0);
        let black = is_black_key(midi);
        let in_scale = is_pitch_in_scale(midi, state.root_pc, state.scale_mask_12);
        let is_octave_c = midi % 12 == 0;

        let key_fill = if black {
            colors.black_key_bg
        } else {
            colors.white_key_bg
        };
        let key_rect = Rect::new(
            layout.piano_ruler_rect.origin.x,
            row_y,
            layout.piano_ruler_rect.size.x,
            clamped_h,
        );
        cmds.push(Draw2dCommand::Rect {
            rect: key_rect,
            fill: VocalPitchBlobCanvasColors::draw2d(key_fill),
            stroke: VocalPitchBlobCanvasColors::draw2d(colors.border_subtle),
            stroke_width: 0.6,
            opacity: 1.0,
        });

        if in_scale {
            let dot_r = (clamped_h * 0.22).clamp(2.0, 3.6);
            cmds.push(Draw2dCommand::Circle {
                center: Vec2::new(
                    layout.piano_ruler_rect.origin.x + layout.piano_ruler_rect.size.x - 8.0,
                    row_y + clamped_h * 0.5,
                ),
                radius: dot_r,
                fill: VocalPitchBlobCanvasColors::draw2d(colors.scale_indicator),
                stroke: VocalPitchBlobCanvasColors::draw2d(colors.scale_indicator),
                stroke_width: 0.4,
                opacity: 0.85,
            });
        }

        if is_octave_c || (!black && clamped_h >= 16.0) {
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    layout.piano_ruler_rect.origin.x + 8.0,
                    row_y + (clamped_h - 12.0).max(0.0) * 0.5,
                    48.0,
                    12.0_f32.min(clamped_h),
                ),
                format_midi_note_name(midi),
                if is_octave_c { 10.5 } else { 9.5 },
                VocalPitchBlobCanvasColors::draw2d(if is_octave_c {
                    colors.text_primary
                } else {
                    colors.text_secondary
                }),
            ));
        }

        if in_scale && !black {
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(
                    layout.canvas_plot_rect.origin.x + 1.0,
                    row_y,
                    (layout.canvas_plot_rect.size.x - 2.0).max(1.0),
                    clamped_h,
                ),
                fill: VocalPitchBlobCanvasColors::draw2d_alpha(colors.accent_soft, 32),
                stroke: VocalPitchBlobCanvasColors::draw2d_alpha(colors.accent_soft, 0),
                stroke_width: 0.0,
                opacity: 0.45,
            });
        }

        let line_color = if is_octave_c {
            colors.octave_line
        } else {
            colors.beat_grid_line
        };
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(layout.canvas_plot_rect.origin.x, row_y + clamped_h),
            end: Vec2::new(
                layout.canvas_plot_rect.origin.x + layout.canvas_plot_rect.size.x,
                row_y + clamped_h,
            ),
            color: VocalPitchBlobCanvasColors::draw2d(line_color),
            width: if is_octave_c { 1.2 } else { 0.6 },
            opacity: if is_octave_c { 0.85 } else { 0.45 },
        });
    }

    let total_beats = state.visible_beats.max(1.0).ceil() as u32;
    let beat_step = if total_beats > 16 { 2 } else { 1 };
    let mut beat = 0_u32;
    while beat <= total_beats {
        let x = layout.beat_to_x(beat as f32, state.visible_beats);
        let is_bar = beat.is_multiple_of(4);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, layout.canvas_plot_rect.origin.y),
            end: Vec2::new(
                x,
                layout.canvas_plot_rect.origin.y + layout.canvas_plot_rect.size.y,
            ),
            color: VocalPitchBlobCanvasColors::draw2d(if is_bar {
                colors.octave_line
            } else {
                colors.beat_grid_line
            }),
            width: if is_bar { 1.1 } else { 0.6 },
            opacity: if is_bar { 0.72 } else { 0.35 },
        });
        if beat < total_beats && beat.is_multiple_of(2) {
            let label_x = (x + 4.0)
                .min(layout.beat_ruler_rect.origin.x + layout.beat_ruler_rect.size.x - 42.0);
            cmds.push(Draw2dCommand::text(
                Rect::new(label_x, layout.beat_ruler_rect.origin.y + 5.0, 42.0, 14.0),
                format_beat_marker_zh(beat + 1),
                10.0,
                VocalPitchBlobCanvasColors::draw2d(if is_bar {
                    colors.text_primary
                } else {
                    colors.text_secondary
                }),
            ));
        }
        beat += beat_step;
    }
}

fn push_harmony_overlay_layer(
    cmds: &mut Vec<Draw2dCommand>,
    state: &VocalPitchBlobCanvasState,
    layout: &VocalPitchBlobCanvasLayout,
    colors: &VocalPitchBlobCanvasColors,
) {
    if !state.show_harmony_overlay {
        return;
    }

    for overlay in state.harmony_overlays.iter().take(MAX_RENDERED_OVERLAYS) {
        let Some(rect) = layout.blob_rect(
            overlay.start_beat,
            overlay.duration_beats,
            overlay.target_midi,
            state,
        ) else {
            continue;
        };
        let voice_color = colors.voice_color(overlay.voice_index);
        let is_focused = state.focused_harmony_voice == Some(overlay.voice_index);
        let opacity = match state.focused_harmony_voice {
            Some(focused) if focused == overlay.voice_index => 0.78,
            Some(_) => 0.24,
            None => 0.48,
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [rect.size.y * 0.42; 4],
            fill: VocalPitchBlobCanvasColors::draw2d_alpha(
                voice_color,
                if is_focused { 140 } else { 78 },
            ),
            stroke: VocalPitchBlobCanvasColors::draw2d(voice_color),
            stroke_width: if is_focused { 1.5 } else { 0.8 },
            opacity,
        });
    }
}

fn sample_pitch_y(
    layout: &VocalPitchBlobCanvasLayout,
    state: &VocalPitchBlobCanvasState,
    base_midi: f32,
    drift_cents: f32,
    vibrato_depth_pct: f32,
    t: f32,
    is_raw: bool,
) -> f32 {
    let drift_semi = (drift_cents / 100.0) * (t - 0.5);
    let vib_amp_semi = (vibrato_depth_pct / 100.0) * if is_raw { 0.22 } else { 0.14 };
    let vib = (t * std::f32::consts::TAU * 2.0).sin() * vib_amp_semi;
    let midi = base_midi + drift_semi + vib;
    layout.midi_to_y(midi, state.min_visible_midi, state.max_visible_midi)
}

fn push_single_blob(
    cmds: &mut Vec<Draw2dCommand>,
    blob: &BlobCanvasItem,
    selected: bool,
    state: &VocalPitchBlobCanvasState,
    layout: &VocalPitchBlobCanvasLayout,
    colors: &VocalPitchBlobCanvasColors,
) {
    let Some(rect) = layout.blob_rect(
        blob.start_beat,
        blob.duration_beats,
        blob.target_midi,
        state,
    ) else {
        return;
    };
    let radius = (rect.size.y * 0.46).min(rect.size.x * 0.35);
    let fill_color = if selected {
        colors.blob_selected_fill
    } else {
        colors.blob_body_fill
    };
    let stroke_color = if blob.locked {
        colors.blob_locked_stroke
    } else if selected {
        colors.focus_ring
    } else {
        colors.border_strong
    };

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [radius; 4],
        fill: VocalPitchBlobCanvasColors::draw2d_alpha(
            fill_color,
            if selected { 196 } else { 148 },
        ),
        stroke: VocalPitchBlobCanvasColors::draw2d(stroke_color),
        stroke_width: if selected || blob.locked { 1.8 } else { 1.0 },
        opacity: 0.96,
    });

    if state.show_sibilance_zones {
        let lead_ratio = blob.leading_sibilance_ratio.clamp(0.0, 0.42);
        if lead_ratio > 0.02 {
            let lead_w = (rect.size.x * lead_ratio).max(3.0).min(rect.size.x * 0.42);
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(
                    rect.origin.x + 1.0,
                    rect.origin.y + 1.0,
                    lead_w,
                    (rect.size.y - 2.0).max(2.0),
                ),
                radii: [radius.min(lead_w * 0.5), 2.0, 2.0, radius.min(lead_w * 0.5)],
                fill: VocalPitchBlobCanvasColors::draw2d_alpha(colors.sibilance_zone, 118),
                stroke: VocalPitchBlobCanvasColors::draw2d_alpha(colors.sibilance_zone, 180),
                stroke_width: 0.7,
                opacity: 0.85,
            });
        }
        let trail_ratio = blob.trailing_breath_ratio.clamp(0.0, 0.42);
        if trail_ratio > 0.02 {
            let trail_w = (rect.size.x * trail_ratio).max(3.0).min(rect.size.x * 0.42);
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(
                    rect.origin.x + rect.size.x - trail_w - 1.0,
                    rect.origin.y + 1.0,
                    trail_w,
                    (rect.size.y - 2.0).max(2.0),
                ),
                radii: [
                    2.0,
                    radius.min(trail_w * 0.5),
                    radius.min(trail_w * 0.5),
                    2.0,
                ],
                fill: VocalPitchBlobCanvasColors::draw2d_alpha(colors.breath_zone, 110),
                stroke: VocalPitchBlobCanvasColors::draw2d_alpha(colors.breath_zone, 175),
                stroke_width: 0.7,
                opacity: 0.82,
            });
        }
    }

    if state.show_raw_pitch_curve {
        for seg in 0..CURVE_SAMPLE_SEGMENTS {
            let t0 = (seg as f32) / (CURVE_SAMPLE_SEGMENTS as f32);
            let t1 = ((seg + 1) as f32) / (CURVE_SAMPLE_SEGMENTS as f32);
            let x0 = rect.origin.x + t0 * rect.size.x;
            let x1 = rect.origin.x + t1 * rect.size.x;
            let y0 = sample_pitch_y(
                layout,
                state,
                blob.detected_midi,
                blob.drift_cents * 1.25,
                blob.vibrato_depth_pct,
                t0,
                true,
            );
            let y1 = sample_pitch_y(
                layout,
                state,
                blob.detected_midi,
                blob.drift_cents * 1.25,
                blob.vibrato_depth_pct,
                t1,
                true,
            );
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(x0, y0),
                end: Vec2::new(x1, y1),
                color: VocalPitchBlobCanvasColors::draw2d(colors.raw_pitch_curve),
                width: 1.0,
                opacity: 0.65,
            });
        }
    }

    let curve_color = if selected {
        colors.text_on_accent
    } else {
        colors.corrected_pitch_curve
    };
    for seg in 0..CURVE_SAMPLE_SEGMENTS {
        let t0 = (seg as f32) / (CURVE_SAMPLE_SEGMENTS as f32);
        let t1 = ((seg + 1) as f32) / (CURVE_SAMPLE_SEGMENTS as f32);
        let x0 = rect.origin.x + t0 * rect.size.x;
        let x1 = rect.origin.x + t1 * rect.size.x;
        let y0 = sample_pitch_y(
            layout,
            state,
            blob.target_midi,
            blob.drift_cents,
            blob.vibrato_depth_pct,
            t0,
            false,
        );
        let y1 = sample_pitch_y(
            layout,
            state,
            blob.target_midi,
            blob.drift_cents,
            blob.vibrato_depth_pct,
            t1,
            false,
        );
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x0, y0),
            end: Vec2::new(x1, y1),
            color: VocalPitchBlobCanvasColors::draw2d(curve_color),
            width: if selected { 2.0 } else { 1.4 },
            opacity: 0.96,
        });
    }
}

fn push_pitch_blobs_and_curves(
    cmds: &mut Vec<Draw2dCommand>,
    state: &VocalPitchBlobCanvasState,
    layout: &VocalPitchBlobCanvasLayout,
    colors: &VocalPitchBlobCanvasColors,
) {
    for blob in state.blobs.iter().take(MAX_RENDERED_BLOBS) {
        let selected = state.selected_blob_id == Some(blob.blob_id);
        push_single_blob(cmds, blob, selected, state, layout, colors);
    }
}

fn push_selected_blob_handles(
    cmds: &mut Vec<Draw2dCommand>,
    state: &VocalPitchBlobCanvasState,
    layout: &VocalPitchBlobCanvasLayout,
    colors: &VocalPitchBlobCanvasColors,
) {
    let Some(blob) = state.selected_blob() else {
        return;
    };
    let Some(rect) = layout.blob_rect(
        blob.start_beat,
        blob.duration_beats,
        blob.target_midi,
        state,
    ) else {
        return;
    };
    let plot = layout.canvas_plot_rect;
    let clamp_pt = |x: f32, y: f32| {
        Vec2::new(
            x.clamp(plot.origin.x + 6.0, plot.origin.x + plot.size.x - 6.0),
            y.clamp(plot.origin.y + 6.0, plot.origin.y + plot.size.y - 6.0),
        )
    };

    let center_pt = clamp_pt(
        rect.origin.x + rect.size.x * 0.5,
        rect.origin.y + rect.size.y * 0.5,
    );
    let drift_offset = (blob.drift_cents / 200.0).clamp(-1.0, 1.0) * 10.0;
    let left_drift_pt = clamp_pt(rect.origin.x + 4.0, center_pt.y - drift_offset);
    let right_drift_pt = clamp_pt(
        rect.origin.x + rect.size.x - 4.0,
        center_pt.y + drift_offset,
    );

    let vib_half = (blob.vibrato_depth_pct / 200.0).clamp(0.15, 1.0) * (rect.size.y * 0.65);
    let vib_top_pt = clamp_pt(center_pt.x, center_pt.y - vib_half - 6.0);
    let vib_bot_y =
        (center_pt.y + vib_half).clamp(plot.origin.y + 4.0, plot.origin.y + plot.size.y - 4.0);
    let vib_top_y =
        (center_pt.y - vib_half).clamp(plot.origin.y + 4.0, plot.origin.y + plot.size.y - 4.0);

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(rect.origin.x, vib_top_y),
        end: Vec2::new(rect.origin.x + rect.size.x, vib_top_y),
        color: VocalPitchBlobCanvasColors::draw2d(colors.handle_vibrato),
        width: 1.0,
        opacity: 0.72,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(rect.origin.x, vib_bot_y),
        end: Vec2::new(rect.origin.x + rect.size.x, vib_bot_y),
        color: VocalPitchBlobCanvasColors::draw2d(colors.handle_vibrato),
        width: 1.0,
        opacity: 0.72,
    });

    cmds.push(Draw2dCommand::Line {
        start: left_drift_pt,
        end: right_drift_pt,
        color: VocalPitchBlobCanvasColors::draw2d(colors.handle_drift),
        width: 1.3,
        opacity: 0.85,
    });
    cmds.push(Draw2dCommand::Circle {
        center: left_drift_pt,
        radius: 4.2,
        fill: VocalPitchBlobCanvasColors::draw2d(colors.handle_drift),
        stroke: VocalPitchBlobCanvasColors::draw2d(colors.focus_ring),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: right_drift_pt,
        radius: 4.2,
        fill: VocalPitchBlobCanvasColors::draw2d(colors.handle_drift),
        stroke: VocalPitchBlobCanvasColors::draw2d(colors.focus_ring),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::Circle {
        center: center_pt,
        radius: if state.active_tool == BlobEditTool::PitchCenter {
            5.8
        } else {
            4.8
        },
        fill: VocalPitchBlobCanvasColors::draw2d(colors.handle_center),
        stroke: VocalPitchBlobCanvasColors::draw2d(colors.focus_ring),
        stroke_width: 1.5,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::Line {
        start: center_pt,
        end: vib_top_pt,
        color: VocalPitchBlobCanvasColors::draw2d(colors.handle_vibrato),
        width: 1.1,
        opacity: 0.85,
    });
    cmds.push(Draw2dCommand::Circle {
        center: vib_top_pt,
        radius: if state.active_tool == BlobEditTool::VibratoDepth {
            5.4
        } else {
            4.2
        },
        fill: VocalPitchBlobCanvasColors::draw2d(colors.handle_vibrato),
        stroke: VocalPitchBlobCanvasColors::draw2d(colors.focus_ring),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let rail_x = (rect.origin.x + rect.size.x + 14.0).min(plot.origin.x + plot.size.x - 16.0);
    let rail_top = (center_pt.y - 26.0).max(plot.origin.y + 8.0);
    let rail_bot = (center_pt.y + 26.0).min(plot.origin.y + plot.size.y - 8.0);
    let formant_norm = ((blob.formant_shift_cents + 1200.0) / 2400.0).clamp(0.0, 1.0);
    let formant_y = rail_bot - formant_norm * (rail_bot - rail_top);
    let formant_pt = clamp_pt(rail_x, formant_y);

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(rail_x, rail_top),
        end: Vec2::new(rail_x, rail_bot),
        color: VocalPitchBlobCanvasColors::draw2d(colors.handle_formant),
        width: 2.0,
        opacity: 0.78,
    });
    cmds.push(Draw2dCommand::Circle {
        center: formant_pt,
        radius: if state.active_tool == BlobEditTool::FormantShift {
            5.6
        } else {
            4.5
        },
        fill: VocalPitchBlobCanvasColors::draw2d(colors.handle_formant),
        stroke: VocalPitchBlobCanvasColors::draw2d(colors.focus_ring),
        stroke_width: 1.2,
        opacity: 1.0,
    });

    let tag_x = (rail_x + 8.0).min(plot.origin.x + plot.size.x - 48.0);
    let tag_y = (formant_pt.y - 7.0).clamp(plot.origin.y + 4.0, plot.origin.y + plot.size.y - 16.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(tag_x, tag_y, 44.0, 13.0),
        COPY_HANDLE_FORMANT,
        9.5,
        VocalPitchBlobCanvasColors::draw2d(colors.text_primary),
    ));
}
