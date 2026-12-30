use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_daw_core::acoustic_ir_synthesizer::Iso3382Metrics;
use unbound_daw_core::convolution_reverb_studio::{
    ConvolutionReverbProjectState, IrChannelTopology, MAX_ALPHA, MAX_DRY_WET_PCT,
    MAX_DUCKING_DEPTH_DB, MAX_DUCKING_RELEASE_MS, MAX_DUCKING_THRESHOLD_DB, MAX_MOD_DEPTH_CENTS,
    MAX_MOD_RATE_HZ, MAX_ROOM_HEIGHT_M, MAX_ROOM_LENGTH_M, MAX_ROOM_WIDTH_M, MAX_SHIMMER_MIX_PCT,
    MAX_SHIMMER_SEMITONES, MIN_ALPHA, MIN_DRY_WET_PCT, MIN_DUCKING_DEPTH_DB,
    MIN_DUCKING_RELEASE_MS, MIN_DUCKING_THRESHOLD_DB, MIN_MOD_DEPTH_CENTS, MIN_MOD_RATE_HZ,
    MIN_ROOM_HEIGHT_M, MIN_ROOM_LENGTH_M, MIN_ROOM_WIDTH_M, MIN_SHIMMER_MIX_PCT,
    MIN_SHIMMER_SEMITONES,
};
use unbound_daw_dsp::partitioned_ir_reverb_dsp::ReverbTelemetrySnapshot;
use unbound_ui::math::{Rect, Vec2};

use crate::views::reverb_room_designer_ui::copy::{COPY_ACC_CANVAS, COPY_ACC_ROOT};
use crate::views::reverb_room_designer_ui::header_and_tabs::push_header_and_tabs_commands;
use crate::views::reverb_room_designer_ui::iso_sidebar_renderer::push_iso_sidebar_commands;
use crate::views::reverb_room_designer_ui::state::{
    Draw2dContext, Draw2dRect, REVERB_ROOM_DESIGNER_MAX_PRIMITIVES, ReverbRoomDesignerUiState,
    RoomDesignerEvent, RoomDesignerLayoutMetrics, RoomDesignerRenderStats, RoomDesignerTab,
    filtered_builtin_presets, wall_material_presets,
};
use crate::views::reverb_room_designer_ui::tabs_renderer::push_active_tab_commands;
use crate::views::reverb_room_designer_ui::theme_bridge::RoomDesignerColors;
use crate::views::studio_theme::ssot::StudioThemeTokens;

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

pub const KEY_ROOM_DESIGNER_ROOT: u64 = canvas_key("daw_reverb_room_designer_root");
pub const KEY_ROOM_DESIGNER_CANVAS: u64 = canvas_key("daw_reverb_room_designer_canvas");

const MARKER_HIT_RADIUS_PX: f32 = 20.0;

pub struct ReverbRoomDesignerView;

impl ReverbRoomDesignerView {
    #[allow(clippy::too_many_arguments)]
    pub fn render(
        ctx: &mut Draw2dContext,
        rect: Draw2dRect,
        theme: &StudioThemeTokens,
        project_state: &ConvolutionReverbProjectState,
        metrics: &Iso3382Metrics,
        telemetry: &ReverbTelemetrySnapshot,
        ui_state: &ReverbRoomDesignerUiState,
    ) -> usize {
        let stats = Self::render_with_stats(
            ctx,
            rect,
            theme,
            project_state,
            metrics,
            telemetry,
            ui_state,
        );
        stats.total_primitives
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render_with_stats(
        ctx: &mut Draw2dContext,
        rect: Draw2dRect,
        theme: &StudioThemeTokens,
        project_state: &ConvolutionReverbProjectState,
        metrics: &Iso3382Metrics,
        telemetry: &ReverbTelemetrySnapshot,
        ui_state: &ReverbRoomDesignerUiState,
    ) -> RoomDesignerRenderStats {
        let start_len = ctx.len();
        let layout = RoomDesignerLayoutMetrics::compute(rect);
        let colors = RoomDesignerColors::from_tokens(theme);

        let header_and_tabs_primitives = push_header_and_tabs_commands(
            project_state,
            telemetry,
            ui_state,
            &layout,
            &colors,
            ctx,
        );

        let active_tab_primitives =
            push_active_tab_commands(project_state, ui_state, &layout, &colors, ctx);

        let iso_sidebar_primitives = push_iso_sidebar_commands(
            project_state,
            metrics,
            telemetry,
            ui_state,
            &layout,
            &colors,
            ctx,
        );

        let total_drawn = ctx.len().saturating_sub(start_len);
        let capped_total = if total_drawn > REVERB_ROOM_DESIGNER_MAX_PRIMITIVES {
            ctx.truncate(start_len + REVERB_ROOM_DESIGNER_MAX_PRIMITIVES);
            REVERB_ROOM_DESIGNER_MAX_PRIMITIVES
        } else {
            total_drawn
        };

        RoomDesignerRenderStats {
            total_primitives: capped_total,
            header_and_tabs_primitives,
            active_tab_primitives,
            iso_sidebar_primitives,
        }
    }

    pub fn handle_pointer_event(
        rect: Draw2dRect,
        pointer_pos: [f32; 2],
        pressed: bool,
        released: bool,
        project_state: &ConvolutionReverbProjectState,
        ui_state: &mut ReverbRoomDesignerUiState,
    ) -> Vec<RoomDesignerEvent> {
        let mut events = Vec::new();
        let px = pointer_pos[0];
        let py = pointer_pos[1];
        if !px.is_finite() || !py.is_finite() || released || !pressed {
            return events;
        }

        let layout = RoomDesignerLayoutMetrics::compute(rect);

        let topologies = [
            IrChannelTopology::Mono,
            IrChannelTopology::Stereo,
            IrChannelTopology::TrueStereo4Ch,
        ];
        for (idx, topology) in topologies.iter().copied().enumerate() {
            if rect_contains(layout.topology_btn_rects[idx], px, py) {
                events.push(RoomDesignerEvent::SetTopology(topology));
                return events;
            }
        }

        if rect_contains(layout.preview_btn_rect, px, py) {
            events.push(RoomDesignerEvent::TriggerPreviewImpulse);
            return events;
        }

        for (idx, tab) in RoomDesignerTab::ALL.iter().copied().enumerate() {
            if rect_contains(layout.tab_rects[idx], px, py) {
                ui_state.active_tab = tab;
                return events;
            }
        }

        match ui_state.active_tab {
            RoomDesignerTab::PresetBrowser => {
                let presets = filtered_builtin_presets(&ui_state.search_filter);
                for (idx, preset) in presets
                    .iter()
                    .take(layout.preset_card_rects.len())
                    .enumerate()
                {
                    if rect_contains(layout.preset_card_rects[idx], px, py) {
                        events.push(RoomDesignerEvent::SelectPreset(preset.id.clone()));
                        return events;
                    }
                }
            }
            RoomDesignerTab::RoomGeometry => {
                let plan = layout.room_plan_rect(&project_state.room);
                if rect_contains(plan, px, py) {
                    let src_px = RoomDesignerLayoutMetrics::room_meters_to_px(
                        plan,
                        &project_state.room,
                        project_state.room.source_pos_m[0],
                        project_state.room.source_pos_m[1],
                    );
                    let lis_px = RoomDesignerLayoutMetrics::room_meters_to_px(
                        plan,
                        &project_state.room,
                        project_state.room.listener_pos_m[0],
                        project_state.room.listener_pos_m[1],
                    );
                    let d_src = dist_sq(px, py, src_px[0], src_px[1]);
                    let d_lis = dist_sq(px, py, lis_px[0], lis_px[1]);
                    let hit_r2 = MARKER_HIT_RADIUS_PX * MARKER_HIT_RADIUS_PX;
                    let (x_m, y_m) = RoomDesignerLayoutMetrics::px_to_room_meters(
                        plan,
                        &project_state.room,
                        px,
                        py,
                    );
                    if d_src <= hit_r2 && d_src <= d_lis {
                        events.push(RoomDesignerEvent::DragSourcePos { x_m, y_m });
                    } else if d_lis <= hit_r2 {
                        events.push(RoomDesignerEvent::DragListenerPos { x_m, y_m });
                    } else if d_src <= d_lis {
                        events.push(RoomDesignerEvent::DragSourcePos { x_m, y_m });
                    } else {
                        events.push(RoomDesignerEvent::DragListenerPos { x_m, y_m });
                    }
                    return events;
                }

                for (idx, slider) in layout.dim_slider_rects.iter().copied().enumerate() {
                    if rect_contains(slider, px, py) {
                        let norm = slider_x_norm(slider, px);
                        let mut length_m = project_state.room.length_m;
                        let mut width_m = project_state.room.width_m;
                        let mut height_m = project_state.room.height_m;
                        match idx {
                            0 => {
                                length_m = MIN_ROOM_LENGTH_M
                                    + (MAX_ROOM_LENGTH_M - MIN_ROOM_LENGTH_M) * norm;
                            }
                            1 => {
                                width_m =
                                    MIN_ROOM_WIDTH_M + (MAX_ROOM_WIDTH_M - MIN_ROOM_WIDTH_M) * norm;
                            }
                            _ => {
                                height_m = MIN_ROOM_HEIGHT_M
                                    + (MAX_ROOM_HEIGHT_M - MIN_ROOM_HEIGHT_M) * norm;
                            }
                        }
                        events.push(RoomDesignerEvent::UpdateRoomDimensions {
                            length_m,
                            width_m,
                            height_m,
                        });
                        return events;
                    }
                }
            }
            RoomDesignerTab::WallMaterials => {
                for (idx, btn) in layout.wall_selector_rects.iter().copied().enumerate() {
                    if rect_contains(btn, px, py) {
                        ui_state.selected_wall_index = idx;
                        return events;
                    }
                }

                let wall_index = ui_state.selected_wall_index.min(5);
                let presets = wall_material_presets();
                for (idx, btn) in layout.material_preset_rects.iter().copied().enumerate() {
                    if rect_contains(btn, px, py) {
                        let surface = presets[idx].surface;
                        for (band_index, alpha) in surface.alpha.iter().copied().enumerate() {
                            events.push(RoomDesignerEvent::UpdateWallAbsorption {
                                wall_index,
                                band_index,
                                alpha,
                            });
                        }
                        return events;
                    }
                }

                for (band_index, bar) in layout.absorption_bar_rects.iter().copied().enumerate() {
                    if rect_contains(bar, px, py) {
                        let usable_h = (bar.size.y - 16.0).max(1.0);
                        let bottom = bar.origin.y + bar.size.y;
                        let norm = ((bottom - py) / usable_h).clamp(0.0, 1.0) as f64;
                        let alpha = MIN_ALPHA + (MAX_ALPHA - MIN_ALPHA) * norm;
                        events.push(RoomDesignerEvent::UpdateWallAbsorption {
                            wall_index,
                            band_index,
                            alpha,
                        });
                        return events;
                    }
                }
            }
            RoomDesignerTab::ModAndDucking => {
                for (idx, slider) in layout.mod_slider_rects.iter().copied().enumerate() {
                    if rect_contains(slider, px, py) {
                        let norm = slider_x_norm(slider, px);
                        let mut next = project_state.modulation.clone();
                        match idx {
                            0 => {
                                next.mod_rate_hz =
                                    MIN_MOD_RATE_HZ + (MAX_MOD_RATE_HZ - MIN_MOD_RATE_HZ) * norm;
                            }
                            1 => {
                                next.mod_depth_cents = MIN_MOD_DEPTH_CENTS
                                    + (MAX_MOD_DEPTH_CENTS - MIN_MOD_DEPTH_CENTS) * norm;
                            }
                            2 => {
                                next.shimmer_mix_pct = MIN_SHIMMER_MIX_PCT
                                    + (MAX_SHIMMER_MIX_PCT - MIN_SHIMMER_MIX_PCT) * norm;
                            }
                            3 => {
                                let raw = f64::from(MIN_SHIMMER_SEMITONES)
                                    + (f64::from(MAX_SHIMMER_SEMITONES)
                                        - f64::from(MIN_SHIMMER_SEMITONES))
                                        * norm;
                                next.shimmer_semitones = raw.round().clamp(
                                    f64::from(MIN_SHIMMER_SEMITONES),
                                    f64::from(MAX_SHIMMER_SEMITONES),
                                ) as i8;
                            }
                            4 => {
                                next.ducking_threshold_db = MIN_DUCKING_THRESHOLD_DB
                                    + (MAX_DUCKING_THRESHOLD_DB - MIN_DUCKING_THRESHOLD_DB) * norm;
                            }
                            5 => {
                                next.ducking_depth_db = MIN_DUCKING_DEPTH_DB
                                    + (MAX_DUCKING_DEPTH_DB - MIN_DUCKING_DEPTH_DB) * norm;
                            }
                            6 => {
                                next.ducking_release_ms = MIN_DUCKING_RELEASE_MS
                                    + (MAX_DUCKING_RELEASE_MS - MIN_DUCKING_RELEASE_MS) * norm;
                            }
                            _ => {
                                next.dry_wet_pct =
                                    MIN_DRY_WET_PCT + (MAX_DRY_WET_PCT - MIN_DRY_WET_PCT) * norm;
                            }
                        }
                        events.push(RoomDesignerEvent::UpdateModParams(next));
                        return events;
                    }
                }
            }
            RoomDesignerTab::SweepCapture => {
                if rect_contains(layout.sweep_generate_btn_rect, px, py) {
                    events.push(RoomDesignerEvent::TriggerGenerateSweep);
                    return events;
                }
                if rect_contains(layout.sweep_deconvolve_btn_rect, px, py) {
                    events.push(RoomDesignerEvent::TriggerDeconvolveCapture);
                    return events;
                }
            }
        }

        events
    }
}

#[allow(clippy::too_many_arguments)]
pub fn build_reverb_room_designer_view(
    theme: &StudioThemeTokens,
    project_state: &ConvolutionReverbProjectState,
    metrics: &Iso3382Metrics,
    telemetry: &ReverbTelemetrySnapshot,
    ui_state: &ReverbRoomDesignerUiState,
    width_px: f32,
    height_px: f32,
    view: &mut ViewBuilder<'_>,
) -> RoomDesignerRenderStats {
    let rect = Rect::new(0.0, 0.0, width_px.max(480.0), height_px.max(360.0));
    let colors = RoomDesignerColors::from_tokens(theme);
    let mut cmds = Vec::with_capacity(384);
    let stats = ReverbRoomDesignerView::render_with_stats(
        &mut cmds,
        rect,
        theme,
        project_state,
        metrics,
        telemetry,
        ui_state,
    );

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(rect.size.x))
        .height(Dim::px(rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_ROOM_DESIGNER_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_ROOM_DESIGNER_CANVAS,
            Some(Vec2::new(rect.size.x, rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_ROOM_DESIGNER_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_ROOM_DESIGNER_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    stats
}

#[must_use]
fn slider_x_norm(slider: Rect, px: f32) -> f64 {
    ((px - slider.origin.x) / slider.size.x.max(1.0)).clamp(0.0, 1.0) as f64
}

#[must_use]
fn dist_sq(ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let dx = ax - bx;
    let dy = ay - by;
    dx * dx + dy * dy
}

#[must_use]
fn rect_contains(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}
