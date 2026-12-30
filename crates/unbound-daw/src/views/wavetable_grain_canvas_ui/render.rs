use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    AppContext, AppEvent, Application, Dim, DirtyFlags, EventOutcome, RawNodeDesc, Role,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::studio_theme::ssot::DawThemeId;
use crate::views::wavetable_grain_canvas_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_FOOTER_HINT, COPY_FORMANT_HANDLE_LABEL,
    COPY_LEGEND_ACTIVE_FRAME, COPY_LEGEND_FORMANT, COPY_LEGEND_FORWARD, COPY_LEGEND_REVERSE,
    COPY_SPECTRUM_PANEL_TITLE, COPY_TERRAIN_PANEL_TITLE, COPY_THEME_DARK, COPY_THEME_HC,
    COPY_THEME_LIGHT, COPY_THEME_WARM, COPY_VIEW_SUBTITLE, COPY_VIEW_TITLE,
    format_active_grains_zh, format_formant_window_badge_zh, format_frame_readout_zh,
    format_harmonic_tilt_zh, format_morph_percent_zh,
};
use crate::views::wavetable_grain_canvas_ui::state::{
    CanvasDragTarget, CanvasViewMode, FORMANT_SHIFT_MAX_ST, FORMANT_SHIFT_MIN_ST,
    GrainWindowKindMirror, MAX_ACTIVE_GRAINS, PointerPhase, SPECTRUM_BAND_COUNT,
    TERRAIN_SEGMENTS_PER_SLICE, TERRAIN_SLICE_COUNT, WAVETABLE_GRAIN_CANVAS_MAX_PRIMITIVES,
    WAVETABLE_TOTAL_FRAMES, WavetableGrainCanvasAction, WavetableGrainCanvasLayout,
    WavetableGrainCanvasState, WavetableGrainRenderStats,
};
use crate::views::wavetable_grain_canvas_ui::theme_bridge::WavetableGrainCanvasColors;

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

pub const KEY_WAVETABLE_GRAIN_ROOT: u64 = canvas_key("daw_wavetable_grain_canvas_root");
pub const KEY_WAVETABLE_GRAIN_CANVAS: u64 = canvas_key("daw_wavetable_grain_canvas_surface");

const FORMANT_HANDLE_HIT_RADIUS: f32 = 18.0;

pub struct WavetableGrainCanvasHarnessApp {
    pub state: WavetableGrainCanvasState,
    pub width: f32,
    pub height: f32,
}

impl WavetableGrainCanvasHarnessApp {
    #[must_use]
    pub fn new(state: WavetableGrainCanvasState, width: f32, height: f32) -> Self {
        Self {
            state,
            width,
            height,
        }
    }
}

impl Application for WavetableGrainCanvasHarnessApp {
    type State = WavetableGrainCanvasState;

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
            build_wavetable_grain_canvas_view(state, Vec2::new(self.width, self.height), builder);
    }
}

#[must_use]
pub fn build_wavetable_grain_canvas_commands_with_stats(
    state: &WavetableGrainCanvasState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> (Vec<Draw2dCommand>, WavetableGrainRenderStats) {
    let layout = WavetableGrainCanvasLayout::compute(viewport_size);
    let colors = WavetableGrainCanvasColors::for_theme(theme_id);
    let mut cmds = Vec::with_capacity(WAVETABLE_GRAIN_CANVAS_MAX_PRIMITIVES);

    let chrome_start = cmds.len();
    push_header_and_footer(&mut cmds, state, &layout, &colors);
    let chrome_primitives = cmds.len().saturating_sub(chrome_start);

    let terrain_start = cmds.len();
    push_isometric_terrain_layer(&mut cmds, state, &layout, &colors);
    let terrain_primitives = cmds.len().saturating_sub(terrain_start);

    let spectrum_start = cmds.len();
    push_spectrum_and_formant_layer(&mut cmds, state, &layout, &colors);
    let spectrum_primitives = cmds.len().saturating_sub(spectrum_start);

    let grain_start = cmds.len();
    push_grain_swarm_layer(&mut cmds, state, &layout, &colors);
    let grain_primitives = cmds.len().saturating_sub(grain_start);

    let interaction_start = cmds.len();
    push_interaction_overlays(&mut cmds, state, &layout, &colors);
    let interaction_primitives = cmds.len().saturating_sub(interaction_start);

    cmds.truncate(WAVETABLE_GRAIN_CANVAS_MAX_PRIMITIVES);
    let total_primitives = cmds.len();

    (
        cmds,
        WavetableGrainRenderStats {
            chrome_primitives,
            terrain_primitives,
            spectrum_primitives,
            grain_primitives,
            interaction_primitives,
            total_primitives,
        },
    )
}

#[must_use]
pub fn build_wavetable_grain_canvas_commands(
    state: &WavetableGrainCanvasState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> Vec<Draw2dCommand> {
    build_wavetable_grain_canvas_commands_with_stats(state, viewport_size, theme_id).0
}

pub fn build_wavetable_grain_canvas_view(
    state: &WavetableGrainCanvasState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> usize {
    let layout = WavetableGrainCanvasLayout::compute(viewport_size);
    let colors = WavetableGrainCanvasColors::for_theme(state.theme_id);
    let (cmds, stats) =
        build_wavetable_grain_canvas_commands_with_stats(state, viewport_size, state.theme_id);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_rect.size.x))
        .height(Dim::px(layout.root_rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_WAVETABLE_GRAIN_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_WAVETABLE_GRAIN_CANVAS,
            Some(Vec2::new(layout.root_rect.size.x, layout.root_rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_WAVETABLE_GRAIN_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_WAVETABLE_GRAIN_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    stats.total_primitives
}

#[must_use]
pub fn handle_wavetable_grain_pointer(
    state: &WavetableGrainCanvasState,
    viewport_size: Vec2,
    pointer_pos: Vec2,
    phase: PointerPhase,
) -> Vec<WavetableGrainCanvasAction> {
    let layout = WavetableGrainCanvasLayout::compute(viewport_size);
    let mut actions = Vec::new();

    match phase {
        PointerPhase::Up => {
            if state.active_drag != CanvasDragTarget::None {
                actions.push(WavetableGrainCanvasAction::EndDrag);
            }
        }
        PointerPhase::Down => {
            for (idx, mode) in CanvasViewMode::ALL.iter().enumerate() {
                if WavetableGrainCanvasLayout::rect_contains(
                    layout.view_mode_rects[idx],
                    pointer_pos,
                ) {
                    actions.push(WavetableGrainCanvasAction::SelectViewMode(*mode));
                    return actions;
                }
            }

            for (idx, kind) in GrainWindowKindMirror::ALL.iter().enumerate() {
                if WavetableGrainCanvasLayout::rect_contains(
                    layout.window_pill_rects[idx],
                    pointer_pos,
                ) {
                    actions.push(WavetableGrainCanvasAction::SelectWindowKind(*kind));
                    return actions;
                }
            }

            let handle_center = layout.formant_handle_center(state.formant_shift_st);
            let dist_sq = (pointer_pos.x - handle_center.x).powi(2)
                + (pointer_pos.y - handle_center.y).powi(2);
            if dist_sq <= FORMANT_HANDLE_HIT_RADIUS * FORMANT_HANDLE_HIT_RADIUS
                || WavetableGrainCanvasLayout::rect_contains(layout.formant_rail_rect, pointer_pos)
            {
                actions.push(WavetableGrainCanvasAction::BeginDrag(
                    CanvasDragTarget::FormantHandle,
                ));
                actions.push(WavetableGrainCanvasAction::SetFormantShift {
                    semitones: pointer_to_formant_semitones(&layout, pointer_pos.x),
                });
                return actions;
            }

            if WavetableGrainCanvasLayout::rect_contains(layout.terrain_plot_rect, pointer_pos) {
                actions.push(WavetableGrainCanvasAction::BeginDrag(
                    CanvasDragTarget::TerrainMorph,
                ));
                actions.push(WavetableGrainCanvasAction::SetMorphPosition {
                    position_norm: pointer_to_morph_norm(&layout, pointer_pos.y),
                });
            }
        }
        PointerPhase::Move => match state.active_drag {
            CanvasDragTarget::TerrainMorph => {
                actions.push(WavetableGrainCanvasAction::SetMorphPosition {
                    position_norm: pointer_to_morph_norm(&layout, pointer_pos.y),
                });
            }
            CanvasDragTarget::FormantHandle => {
                actions.push(WavetableGrainCanvasAction::SetFormantShift {
                    semitones: pointer_to_formant_semitones(&layout, pointer_pos.x),
                });
            }
            CanvasDragTarget::None => {}
        },
    }

    actions
}

fn pointer_to_morph_norm(layout: &WavetableGrainCanvasLayout, y: f32) -> f32 {
    let top = layout.terrain_plot_rect.origin.y + 34.0;
    let span = (layout.terrain_plot_rect.size.y - 52.0).max(1.0);
    ((y - top) / span).clamp(0.0, 1.0)
}

fn pointer_to_formant_semitones(layout: &WavetableGrainCanvasLayout, x: f32) -> f32 {
    let span = layout.formant_rail_rect.size.x.max(1.0);
    let norm = ((x - layout.formant_rail_rect.origin.x) / span).clamp(0.0, 1.0);
    FORMANT_SHIFT_MIN_ST + norm * (FORMANT_SHIFT_MAX_ST - FORMANT_SHIFT_MIN_ST)
}

fn theme_label_zh(theme_id: DawThemeId) -> &'static str {
    match theme_id {
        DawThemeId::Dark => COPY_THEME_DARK,
        DawThemeId::Light => COPY_THEME_LIGHT,
        DawThemeId::WarmAnalog => COPY_THEME_WARM,
        DawThemeId::HighContrast => COPY_THEME_HC,
    }
}

fn project_terrain_point(plot: Rect, phase_norm: f32, depth_norm: f32, amplitude: f32) -> Vec2 {
    let margin_x = 18.0_f32;
    let margin_top = 34.0_f32;
    let margin_bottom = 18.0_f32;
    let inner_w = (plot.size.x - margin_x * 2.0).max(40.0);
    let inner_h = (plot.size.y - margin_top - margin_bottom).max(40.0);
    let skew_x = inner_w * 0.14;
    let slice_span_x = inner_w - skew_x;
    let u = phase_norm.clamp(0.0, 1.0);
    let d = depth_norm.clamp(0.0, 1.0);
    let base_x = plot.origin.x + margin_x + (1.0 - d) * skew_x + u * slice_span_x;
    let base_y = plot.origin.y + margin_top + d * inner_h * 0.78 + inner_h * 0.11;
    let amp_scale = (inner_h * 0.12).clamp(8.0, 30.0);
    let x = base_x.clamp(plot.origin.x + 4.0, plot.origin.x + plot.size.x - 4.0);
    let y = (base_y - amplitude.clamp(-1.0, 1.0) * amp_scale)
        .clamp(plot.origin.y + 4.0, plot.origin.y + plot.size.y - 4.0);
    Vec2::new(x, y)
}

fn push_header_and_footer(
    cmds: &mut Vec<Draw2dCommand>,
    state: &WavetableGrainCanvasState,
    layout: &WavetableGrainCanvasLayout,
    colors: &WavetableGrainCanvasColors,
) {
    cmds.push(Draw2dCommand::Rect {
        rect: layout.root_rect,
        fill: WavetableGrainCanvasColors::draw2d(colors.canvas_bg),
        stroke: WavetableGrainCanvasColors::draw2d(colors.canvas_bg),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.header_rect,
        radii: [8.0; 4],
        fill: WavetableGrainCanvasColors::draw2d(colors.panel_bg),
        stroke: WavetableGrainCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let title_x = layout.header_rect.origin.x + 14.0;
    let title_w = 240.0_f32;
    cmds.push(Draw2dCommand::text(
        Rect::new(title_x, layout.header_rect.origin.y + 8.0, title_w, 18.0),
        COPY_VIEW_TITLE,
        14.0,
        WavetableGrainCanvasColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(title_x, layout.header_rect.origin.y + 30.0, 290.0, 14.0),
        COPY_VIEW_SUBTITLE,
        10.0,
        WavetableGrainCanvasColors::draw2d(colors.text_secondary),
    ));

    let badge_y = layout.header_rect.origin.y + 14.0;
    let badge_h = 28.0_f32;
    let frame_badge_x = title_x + 215.0;
    let frame_badge_w = 104.0_f32;
    let frame_badge_rect = Rect::new(frame_badge_x, badge_y, frame_badge_w, badge_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: frame_badge_rect,
        radii: [6.0; 4],
        fill: WavetableGrainCanvasColors::draw2d(colors.card_bg),
        stroke: WavetableGrainCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            frame_badge_x + 8.0,
            badge_y + 7.0,
            frame_badge_w - 16.0,
            14.0,
        ),
        format_frame_readout_zh(state.active_frame_one_based(), WAVETABLE_TOTAL_FRAMES),
        10.5,
        WavetableGrainCanvasColors::draw2d(colors.text_primary),
    ));

    let grain_badge_x = frame_badge_x + frame_badge_w + 8.0;
    let grain_badge_w = 110.0_f32;
    let grain_badge_rect = Rect::new(grain_badge_x, badge_y, grain_badge_w, badge_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: grain_badge_rect,
        radii: [6.0; 4],
        fill: WavetableGrainCanvasColors::draw2d(colors.card_bg),
        stroke: WavetableGrainCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            grain_badge_x + 8.0,
            badge_y + 7.0,
            grain_badge_w - 16.0,
            14.0,
        ),
        format_active_grains_zh(state.active_grain_count, MAX_ACTIVE_GRAINS),
        10.5,
        WavetableGrainCanvasColors::draw2d(colors.text_primary),
    ));

    let formant_badge_x = grain_badge_x + grain_badge_w + 8.0;
    let formant_badge_max_w =
        (layout.view_mode_rects[0].origin.x - formant_badge_x - 10.0).max(0.0);
    if formant_badge_max_w >= 130.0 {
        let formant_badge_w = formant_badge_max_w.min(188.0);
        let formant_badge_rect = Rect::new(formant_badge_x, badge_y, formant_badge_w, badge_h);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: formant_badge_rect,
            radii: [6.0; 4],
            fill: WavetableGrainCanvasColors::draw2d(colors.card_bg),
            stroke: WavetableGrainCanvasColors::draw2d(colors.border_subtle),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                formant_badge_x + 8.0,
                badge_y + 7.0,
                formant_badge_w - 16.0,
                14.0,
            ),
            format_formant_window_badge_zh(state.formant_shift_st, state.window_kind.label_zh()),
            10.0,
            WavetableGrainCanvasColors::draw2d(colors.text_primary),
        ));
    }

    for (idx, mode) in CanvasViewMode::ALL.iter().enumerate() {
        let rect = layout.view_mode_rects[idx];
        let active = *mode == state.view_mode;
        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [6.0; 4],
            fill: WavetableGrainCanvasColors::draw2d(if active {
                colors.accent_primary
            } else {
                colors.card_bg
            }),
            stroke: WavetableGrainCanvasColors::draw2d(if active {
                colors.focus_ring
            } else {
                colors.control_border
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 8.0,
                rect.origin.y + 7.0,
                rect.size.x - 16.0,
                14.0,
            ),
            mode.label_zh(),
            10.5,
            WavetableGrainCanvasColors::draw2d(if active {
                colors.text_on_accent
            } else {
                colors.text_primary
            }),
        ));
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.theme_badge_rect,
        radii: [6.0; 4],
        fill: WavetableGrainCanvasColors::draw2d(colors.card_bg),
        stroke: WavetableGrainCanvasColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.theme_badge_rect.origin.x + 10.0,
            layout.theme_badge_rect.origin.y + 7.0,
            layout.theme_badge_rect.size.x - 20.0,
            14.0,
        ),
        theme_label_zh(colors.theme_id),
        10.5,
        WavetableGrainCanvasColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.footer_rect,
        radii: [8.0; 4],
        fill: WavetableGrainCanvasColors::draw2d(colors.panel_bg),
        stroke: WavetableGrainCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for (idx, kind) in GrainWindowKindMirror::ALL.iter().enumerate() {
        let pill = layout.window_pill_rects[idx];
        let active = *kind == state.window_kind;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: pill,
            radii: [6.0; 4],
            fill: WavetableGrainCanvasColors::draw2d(if active {
                colors.accent_primary
            } else {
                colors.card_bg
            }),
            stroke: WavetableGrainCanvasColors::draw2d(if active {
                colors.focus_ring
            } else {
                colors.control_border
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                pill.origin.x + 8.0,
                pill.origin.y + 6.0,
                pill.size.x - 16.0,
                14.0,
            ),
            kind.label_zh(),
            10.0,
            WavetableGrainCanvasColors::draw2d(if active {
                colors.text_on_accent
            } else {
                colors.text_primary
            }),
        ));
    }

    let legend_items = [
        (colors.grain_forward, COPY_LEGEND_FORWARD),
        (colors.grain_reverse, COPY_LEGEND_REVERSE),
        (colors.formant_envelope, COPY_LEGEND_FORMANT),
        (colors.active_frame_stroke, COPY_LEGEND_ACTIVE_FRAME),
    ];
    let mut legend_x =
        layout.window_pill_rects[3].origin.x + layout.window_pill_rects[3].size.x + 18.0;
    let legend_cy = layout.footer_rect.origin.y + layout.footer_rect.size.y * 0.5;
    for (dot_color, label) in legend_items {
        if legend_x + 82.0 <= layout.footer_rect.origin.x + layout.footer_rect.size.x - 210.0 {
            cmds.push(Draw2dCommand::Circle {
                center: Vec2::new(legend_x + 5.0, legend_cy),
                radius: 4.5,
                fill: WavetableGrainCanvasColors::draw2d(dot_color),
                stroke: WavetableGrainCanvasColors::draw2d(colors.border_strong),
                stroke_width: 0.8,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(legend_x + 14.0, legend_cy - 7.0, 68.0, 14.0),
                label,
                10.0,
                WavetableGrainCanvasColors::draw2d(colors.text_secondary),
            ));
            legend_x += 86.0;
        }
    }

    let hint_w = 240.0_f32;
    let hint_x = (layout.footer_rect.origin.x + layout.footer_rect.size.x - hint_w - 12.0)
        .max(legend_x + 6.0);
    let avail_hint_w =
        (layout.footer_rect.origin.x + layout.footer_rect.size.x - hint_x - 10.0).max(0.0);
    if avail_hint_w >= 80.0 {
        cmds.push(Draw2dCommand::text(
            Rect::new(hint_x, legend_cy - 7.0, avail_hint_w, 14.0),
            COPY_FOOTER_HINT,
            9.5,
            WavetableGrainCanvasColors::draw2d(colors.text_secondary),
        ));
    }
}

fn push_isometric_terrain_layer(
    cmds: &mut Vec<Draw2dCommand>,
    state: &WavetableGrainCanvasState,
    layout: &WavetableGrainCanvasLayout,
    colors: &WavetableGrainCanvasColors,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.terrain_card_rect,
        radii: [8.0; 4],
        fill: WavetableGrainCanvasColors::draw2d(colors.panel_bg),
        stroke: WavetableGrainCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.terrain_plot_rect,
        radii: [6.0; 4],
        fill: WavetableGrainCanvasColors::draw2d(colors.plot_bg),
        stroke: WavetableGrainCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.terrain_card_rect.origin.x + 14.0,
            layout.terrain_card_rect.origin.y + 8.0,
            220.0,
            16.0,
        ),
        COPY_TERRAIN_PANEL_TITLE,
        12.0,
        WavetableGrainCanvasColors::draw2d(colors.text_primary),
    ));

    let morph_text = format_morph_percent_zh(state.morph_position);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.terrain_card_rect.origin.x + layout.terrain_card_rect.size.x - 130.0,
            layout.terrain_card_rect.origin.y + 9.0,
            116.0,
            14.0,
        ),
        morph_text,
        10.5,
        WavetableGrainCanvasColors::draw2d(colors.text_secondary),
    ));

    let plot = layout.terrain_plot_rect;
    let p_back_left = project_terrain_point(plot, 0.0, 0.0, 0.0);
    let p_back_right = project_terrain_point(plot, 1.0, 0.0, 0.0);
    let p_front_left = project_terrain_point(plot, 0.0, 1.0, 0.0);
    let p_front_right = project_terrain_point(plot, 1.0, 1.0, 0.0);

    let frame_edges = [
        (p_back_left, p_back_right),
        (p_front_left, p_front_right),
        (p_back_left, p_front_left),
        (p_back_right, p_front_right),
    ];
    for (start, end) in frame_edges {
        cmds.push(Draw2dCommand::Line {
            start,
            end,
            color: WavetableGrainCanvasColors::draw2d(colors.border_subtle),
            width: 1.0,
            opacity: 0.7,
        });
    }

    let active_slice = state.active_slice_index();
    let terrain_dim = if state.view_mode == CanvasViewMode::SpectrumProfile {
        0.35_f32
    } else {
        1.0_f32
    };

    for (slice_idx, slice) in state.terrain_slices.iter().enumerate() {
        let depth = slice_idx as f32 / (TERRAIN_SLICE_COUNT.saturating_sub(1)) as f32;
        let is_active = slice_idx == active_slice;
        let ridge_color = if is_active {
            colors.active_frame_stroke
        } else if slice_idx < 5 {
            colors.terrain_ridge_far
        } else if slice_idx < 11 {
            colors.terrain_ridge_mid
        } else {
            colors.terrain_ridge_near
        };
        let line_width = if is_active { 2.4 } else { 1.15 };
        let opacity = if is_active {
            1.0
        } else {
            (0.42 + depth * 0.44) * terrain_dim
        };

        for seg in 0..TERRAIN_SEGMENTS_PER_SLICE {
            let u0 = seg as f32 / TERRAIN_SEGMENTS_PER_SLICE as f32;
            let u1 = (seg + 1) as f32 / TERRAIN_SEGMENTS_PER_SLICE as f32;
            let a0 = slice[seg];
            let a1 = slice[seg + 1];
            let start = project_terrain_point(plot, u0, depth, a0);
            let end = project_terrain_point(plot, u1, depth, a1);
            cmds.push(Draw2dCommand::Line {
                start,
                end,
                color: WavetableGrainCanvasColors::draw2d(ridge_color),
                width: line_width,
                opacity,
            });
        }
    }

    let active_depth = active_slice as f32 / (TERRAIN_SLICE_COUNT.saturating_sub(1)) as f32;
    for ribbon_idx in 0..12 {
        let u = (ribbon_idx as f32 + 0.5) / 12.0;
        let pt_idx = ((u * TERRAIN_SEGMENTS_PER_SLICE as f32).round() as usize)
            .min(TERRAIN_SEGMENTS_PER_SLICE);
        let env_idx = ((u * (SPECTRUM_BAND_COUNT.saturating_sub(1)) as f32).round() as usize)
            .min(SPECTRUM_BAND_COUNT.saturating_sub(1));
        let top_amp = state.terrain_slices[active_slice][pt_idx];
        let env_scale = state.formant_envelope[env_idx];
        let p_top = project_terrain_point(plot, u, active_depth, top_amp);
        let p_base = project_terrain_point(plot, u, active_depth, -0.35 * env_scale);
        cmds.push(Draw2dCommand::Line {
            start: p_top,
            end: p_base,
            color: WavetableGrainCanvasColors::draw2d_alpha(colors.formant_envelope, 140),
            width: 3.0,
            opacity: 0.45 * terrain_dim,
        });
    }

    let morph_left = project_terrain_point(plot, 0.0, state.morph_position, 0.0);
    let morph_right = project_terrain_point(plot, 1.0, state.morph_position, 0.0);
    cmds.push(Draw2dCommand::Line {
        start: morph_left,
        end: morph_right,
        color: WavetableGrainCanvasColors::draw2d(colors.active_frame_stroke),
        width: 1.5,
        opacity: 0.85,
    });
}

fn push_spectrum_and_formant_layer(
    cmds: &mut Vec<Draw2dCommand>,
    state: &WavetableGrainCanvasState,
    layout: &WavetableGrainCanvasLayout,
    colors: &WavetableGrainCanvasColors,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.spectrum_card_rect,
        radii: [8.0; 4],
        fill: WavetableGrainCanvasColors::draw2d(colors.panel_bg),
        stroke: WavetableGrainCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.spectrum_plot_rect,
        radii: [6.0; 4],
        fill: WavetableGrainCanvasColors::draw2d(colors.plot_bg),
        stroke: WavetableGrainCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.spectrum_card_rect.origin.x + 14.0,
            layout.spectrum_card_rect.origin.y + 8.0,
            240.0,
            16.0,
        ),
        COPY_SPECTRUM_PANEL_TITLE,
        12.0,
        WavetableGrainCanvasColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.spectrum_card_rect.origin.x + layout.spectrum_card_rect.size.x - 245.0,
            layout.spectrum_card_rect.origin.y + 9.0,
            115.0,
            14.0,
        ),
        COPY_FORMANT_HANDLE_LABEL,
        10.0,
        WavetableGrainCanvasColors::draw2d(colors.text_secondary),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.spectrum_card_rect.origin.x + layout.spectrum_card_rect.size.x - 125.0,
            layout.spectrum_card_rect.origin.y + 9.0,
            112.0,
            14.0,
        ),
        format_harmonic_tilt_zh(state.harmonic_tilt),
        10.0,
        WavetableGrainCanvasColors::draw2d(colors.text_secondary),
    ));

    let plot = layout.spectrum_plot_rect;
    for grid_idx in 1..=2 {
        let gy = plot.origin.y + plot.size.y * (grid_idx as f32 / 3.0);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(plot.origin.x + 4.0, gy),
            end: Vec2::new(plot.origin.x + plot.size.x - 4.0, gy),
            color: WavetableGrainCanvasColors::draw2d(colors.border_subtle),
            width: 1.0,
            opacity: 0.55,
        });
    }

    let spec_opacity = if state.view_mode == CanvasViewMode::IsometricTerrain {
        0.72_f32
    } else {
        1.0_f32
    };
    let pad_x = 8.0_f32;
    let inner_w = (plot.size.x - pad_x * 2.0).max(32.0);
    let slot_w = inner_w / SPECTRUM_BAND_COUNT as f32;
    let bar_w = (slot_w - 4.0).max(2.0);
    let max_bar_h = (plot.size.y - 12.0).max(10.0);
    let bottom_y = plot.origin.y + plot.size.y - 5.0;

    let mut env_points = [Vec2::new(0.0, 0.0); SPECTRUM_BAND_COUNT];
    for (band, point_out) in env_points.iter_mut().enumerate() {
        let energy = state.spectrum_bands[band].clamp(0.02, 1.0);
        let bar_h = (energy * max_bar_h).clamp(2.0, max_bar_h);
        let bx = plot.origin.x + pad_x + band as f32 * slot_w + (slot_w - bar_w) * 0.5;
        let by = (bottom_y - bar_h).max(plot.origin.y + 4.0);
        let bar_color = if energy > 0.78 {
            colors.spectrum_high
        } else if energy > 0.48 {
            colors.spectrum_mid
        } else {
            colors.spectrum_low
        };
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(bx, by, bar_w, (bottom_y - by).max(2.0)),
            fill: WavetableGrainCanvasColors::draw2d(bar_color),
            stroke: WavetableGrainCanvasColors::draw2d(colors.border_subtle),
            stroke_width: 0.5,
            opacity: 0.88 * spec_opacity,
        });

        let env = state.formant_envelope[band].clamp(0.05, 1.0);
        let ey = (bottom_y - env * max_bar_h).clamp(plot.origin.y + 5.0, bottom_y);
        *point_out = Vec2::new(bx + bar_w * 0.5, ey);
    }

    for seg in 0..(SPECTRUM_BAND_COUNT.saturating_sub(1)) {
        cmds.push(Draw2dCommand::Line {
            start: env_points[seg],
            end: env_points[seg + 1],
            color: WavetableGrainCanvasColors::draw2d(colors.formant_envelope),
            width: 2.0,
            opacity: 0.96,
        });
    }

    let tilt_norm = (state.harmonic_tilt / 2.0).clamp(-1.0, 1.0);
    let mid_y = plot.origin.y + plot.size.y * 0.48;
    let tilt_delta = (plot.size.y * 0.18) * tilt_norm;
    let tilt_start = Vec2::new(
        plot.origin.x + 12.0,
        (mid_y + tilt_delta).clamp(plot.origin.y + 6.0, bottom_y - 4.0),
    );
    let tilt_end = Vec2::new(
        plot.origin.x + plot.size.x - 12.0,
        (mid_y - tilt_delta).clamp(plot.origin.y + 6.0, bottom_y - 4.0),
    );
    cmds.push(Draw2dCommand::Line {
        start: tilt_start,
        end: tilt_end,
        color: WavetableGrainCanvasColors::draw2d(colors.harmonic_tilt_line),
        width: 1.4,
        opacity: 0.78,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(
            layout.formant_rail_rect.origin.x,
            layout.formant_rail_rect.origin.y + 4.0,
            layout.formant_rail_rect.size.x,
            6.0,
        ),
        radii: [3.0; 4],
        fill: WavetableGrainCanvasColors::draw2d(colors.card_bg),
        stroke: WavetableGrainCanvasColors::draw2d(colors.control_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let handle_center = layout.formant_handle_center(state.formant_shift_st);
    let dragging_formant = state.active_drag == CanvasDragTarget::FormantHandle;
    cmds.push(Draw2dCommand::Circle {
        center: handle_center,
        radius: if dragging_formant { 8.0 } else { 6.5 },
        fill: WavetableGrainCanvasColors::draw2d(colors.formant_handle),
        stroke: WavetableGrainCanvasColors::draw2d(colors.focus_ring),
        stroke_width: if dragging_formant { 2.2 } else { 1.4 },
        opacity: 1.0,
    });
}

fn push_grain_swarm_layer(
    cmds: &mut Vec<Draw2dCommand>,
    state: &WavetableGrainCanvasState,
    layout: &WavetableGrainCanvasLayout,
    colors: &WavetableGrainCanvasColors,
) {
    let plot = layout.terrain_plot_rect;
    let grain_opacity = if state.view_mode == CanvasViewMode::SpectrumProfile {
        0.45_f32
    } else {
        1.0_f32
    };

    let count = state.active_grain_count.min(MAX_ACTIVE_GRAINS);
    for grain in state.grains.iter().take(count) {
        if !grain.active {
            continue;
        }
        let slice_idx = ((grain.frame_pos_norm.clamp(0.0, 1.0)
            * (TERRAIN_SLICE_COUNT.saturating_sub(1)) as f32)
            .round() as usize)
            .min(TERRAIN_SLICE_COUNT.saturating_sub(1));
        let pt_idx =
            ((grain.phase_norm.clamp(0.0, 1.0) * TERRAIN_SEGMENTS_PER_SLICE as f32).round()
                as usize)
                .min(TERRAIN_SEGMENTS_PER_SLICE);
        let surface_amp = state.terrain_slices[slice_idx][pt_idx];
        let base_pt =
            project_terrain_point(plot, grain.phase_norm, grain.frame_pos_norm, surface_amp);

        let win = grain.window_amp.clamp(0.05, 1.0);
        let lift = 8.0 + win * 22.0;
        let grain_y =
            (base_pt.y - lift).clamp(plot.origin.y + 10.0, plot.origin.y + plot.size.y - 10.0);
        let grain_pt = Vec2::new(
            base_pt
                .x
                .clamp(plot.origin.x + 12.0, plot.origin.x + plot.size.x - 12.0),
            grain_y,
        );
        let core_color = if grain.reverse {
            colors.grain_reverse
        } else {
            colors.grain_forward
        };

        cmds.push(Draw2dCommand::Line {
            start: grain_pt,
            end: base_pt,
            color: WavetableGrainCanvasColors::draw2d_alpha(core_color, 130),
            width: 1.0,
            opacity: 0.45 * grain_opacity,
        });

        let halo_radius = (4.2 + win * 4.8).min(9.5);
        cmds.push(Draw2dCommand::Circle {
            center: grain_pt,
            radius: halo_radius,
            fill: WavetableGrainCanvasColors::draw2d_alpha(core_color, 52),
            stroke: WavetableGrainCanvasColors::draw2d_alpha(core_color, 150),
            stroke_width: 0.9,
            opacity: (0.40 + win * 0.35) * grain_opacity,
        });

        let core_radius = (2.2 + win * 1.8).min(4.2);
        cmds.push(Draw2dCommand::Circle {
            center: grain_pt,
            radius: core_radius,
            fill: WavetableGrainCanvasColors::draw2d(core_color),
            stroke: WavetableGrainCanvasColors::draw2d(colors.plot_bg),
            stroke_width: 0.6,
            opacity: (0.75 + win * 0.25) * grain_opacity,
        });

        let dir_dx = if grain.reverse { -6.5_f32 } else { 6.5_f32 };
        let tail_x =
            (grain_pt.x + dir_dx).clamp(plot.origin.x + 4.0, plot.origin.x + plot.size.x - 4.0);
        cmds.push(Draw2dCommand::Line {
            start: grain_pt,
            end: Vec2::new(tail_x, grain_pt.y),
            color: WavetableGrainCanvasColors::draw2d(core_color),
            width: 1.2,
            opacity: 0.72 * grain_opacity,
        });
    }
}

fn push_interaction_overlays(
    cmds: &mut Vec<Draw2dCommand>,
    state: &WavetableGrainCanvasState,
    layout: &WavetableGrainCanvasLayout,
    colors: &WavetableGrainCanvasColors,
) {
    let plot = layout.terrain_plot_rect;
    let cursor = project_terrain_point(plot, 0.5, state.morph_position, 0.0);
    let dragging_morph = state.active_drag == CanvasDragTarget::TerrainMorph;
    cmds.push(Draw2dCommand::Circle {
        center: cursor,
        radius: if dragging_morph { 7.5 } else { 5.5 },
        fill: WavetableGrainCanvasColors::draw2d(colors.active_frame_stroke),
        stroke: WavetableGrainCanvasColors::draw2d(colors.focus_ring),
        stroke_width: if dragging_morph { 2.0 } else { 1.2 },
        opacity: 0.95,
    });
}
