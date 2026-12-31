use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    AppContext, AppEvent, Application, Dim, DirtyFlags, EventOutcome, RawNodeDesc, Role,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::studio_theme::ssot::DawThemeId;
use crate::views::vocal_align_ui::copy::{
    COPY_AB_ALIGNED, COPY_AB_ORIGINAL, COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_BTN_APPLY,
    COPY_BTN_AUTO_ALIGN, COPY_BTN_REDO, COPY_BTN_UNDO, COPY_DUB_BADGE, COPY_EMPTY_STATE,
    COPY_FOOTER_HINT, COPY_GUIDE_BADGE, COPY_LEGEND_ALIGNED, COPY_LEGEND_ANCHOR, COPY_LEGEND_GUIDE,
    COPY_LEGEND_HEATMAP, COPY_LEGEND_PITCH, COPY_LEGEND_RAW, COPY_LEGEND_STRETCH,
    COPY_READ_ONLY_BADGE, COPY_SLIDER_FORMANT_PRESERVE, COPY_SLIDER_MAX_OFFSET,
    COPY_SLIDER_PITCH_TIGHTNESS, COPY_SLIDER_TIME_TIGHTNESS, COPY_TOGGLE_PITCH_CURVE,
    COPY_TOGGLE_RAW_OVERLAY, COPY_TOGGLE_STRETCH_CURVE, COPY_VIEW_SUBTITLE, COPY_VIEW_TITLE,
    format_anchor_count_zh, format_ms_zh, format_percent_zh, format_residual_badge_zh,
    format_viewport_span_zh,
};
use crate::views::vocal_align_ui::heatmap_bar::push_offset_heatmap_bar;
use crate::views::vocal_align_ui::model::VocalAlignCompareMode;
use crate::views::vocal_align_ui::palette::VocalAlignPalette;
use crate::views::vocal_align_ui::state::{
    MAX_OFFSET_MS_MAX, MAX_OFFSET_MS_MIN, VOCAL_ALIGN_MAX_PRIMITIVES, VocalAlignAction,
    VocalAlignLayout, VocalAlignRenderStats, VocalAlignUiState, hit_test_vocal_align,
};
use crate::views::vocal_align_ui::waveform_overlay::{
    DubWaveformOverlayParams, WarpCurveRenderParams, push_dub_waveform_overlay,
    push_guide_waveform, push_transient_anchors, push_warp_and_pitch_curves,
};

const fn vocal_align_key(name: &str) -> u64 {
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

pub const KEY_VOCAL_ALIGN_ROOT: u64 = vocal_align_key("daw_vocal_align_ui_root");
pub const KEY_VOCAL_ALIGN_CANVAS: u64 = vocal_align_key("daw_vocal_align_ui_canvas");

pub struct VocalAlignCanvas;

impl VocalAlignCanvas {
    #[must_use]
    pub fn build_draw_list(
        state: &VocalAlignUiState,
        viewport: Rect,
        theme_id: DawThemeId,
    ) -> Vec<Draw2dCommand> {
        render_vocal_align_with_stats_themed(state, viewport, theme_id).0
    }

    #[must_use]
    pub fn hit_test(
        state: &VocalAlignUiState,
        viewport: Rect,
        pointer: Vec2,
    ) -> Option<VocalAlignAction> {
        hit_test_vocal_align(state, viewport, pointer)
    }
}

pub struct VocalAlignHarnessApp {
    pub state: VocalAlignUiState,
    pub width: f32,
    pub height: f32,
}

impl VocalAlignHarnessApp {
    #[must_use]
    pub fn new(state: VocalAlignUiState, width: f32, height: f32) -> Self {
        Self {
            state,
            width,
            height,
        }
    }
}

impl Application for VocalAlignHarnessApp {
    type State = VocalAlignUiState;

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
        let _ = build_vocal_align_view(state, Vec2::new(self.width, self.height), builder);
    }
}

#[must_use]
pub fn render_vocal_align_canvas(state: &VocalAlignUiState, viewport: Rect) -> Vec<Draw2dCommand> {
    render_vocal_align_with_stats(state, viewport).0
}

#[must_use]
pub fn render_vocal_align_with_stats(
    state: &VocalAlignUiState,
    viewport: Rect,
) -> (Vec<Draw2dCommand>, VocalAlignRenderStats) {
    render_vocal_align_with_stats_themed(state, viewport, state.theme_id)
}

#[must_use]
pub fn build_vocal_align_view(
    state: &VocalAlignUiState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> usize {
    let viewport = Rect::new(0.0, 0.0, viewport_size.x, viewport_size.y);
    let layout = VocalAlignLayout::compute(viewport, state.dub_tracks.len());
    let palette = VocalAlignPalette::for_theme(state.theme_id);
    let (cmds, stats) = render_vocal_align_with_stats(state, viewport);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_rect.size.x))
        .height(Dim::px(layout.root_rect.size.y))
        .fill_rgba(palette.canvas_bg.to_rgba_array());

    view.container(KEY_VOCAL_ALIGN_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_VOCAL_ALIGN_CANVAS,
            Some(Vec2::new(layout.root_rect.size.x, layout.root_rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_VOCAL_ALIGN_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_VOCAL_ALIGN_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    stats.total_primitives
}

fn push_button(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    active: bool,
    disabled: bool,
    palette: &VocalAlignPalette,
) {
    if cmds.len().saturating_add(2) > VOCAL_ALIGN_MAX_PRIMITIVES {
        return;
    }
    let fill = if active {
        palette.accent_primary
    } else {
        palette.card_bg
    };
    let stroke = if active {
        palette.selection_border
    } else {
        palette.control_border
    };
    let text_color = if disabled {
        palette.text_disabled
    } else if active {
        palette.text_on_accent
    } else {
        palette.text_primary
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [5.0; 4],
        fill: VocalAlignPalette::draw2d(fill),
        stroke: VocalAlignPalette::draw2d(stroke),
        stroke_width: if active { 1.3 } else { 1.0 },
        opacity: if disabled { 0.55 } else { 1.0 },
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 6.0,
            rect.origin.y + 6.0,
            (rect.size.x - 12.0).max(16.0),
            (rect.size.y - 8.0).max(12.0),
        ),
        label,
        11.0,
        VocalAlignPalette::draw2d(text_color),
    ));
}

fn push_slider(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    value_text: &str,
    normalized_01: f32,
    disabled: bool,
    palette: &VocalAlignPalette,
) {
    if cmds.len().saturating_add(5) > VOCAL_ALIGN_MAX_PRIMITIVES {
        return;
    }
    let norm = if normalized_01.is_finite() {
        normalized_01.clamp(0.0, 1.0)
    } else {
        0.0
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x, rect.origin.y, rect.size.x * 0.62, 14.0),
        label,
        10.5,
        VocalAlignPalette::draw2d(if disabled {
            palette.text_disabled
        } else {
            palette.text_secondary
        }),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + rect.size.x * 0.62,
            rect.origin.y,
            rect.size.x * 0.38,
            14.0,
        ),
        value_text,
        10.5,
        VocalAlignPalette::draw2d(if disabled {
            palette.text_disabled
        } else {
            palette.text_primary
        }),
    ));
    let track_y = rect.origin.y + 22.0;
    let track_rect = Rect::new(rect.origin.x, track_y, rect.size.x, 6.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: track_rect,
        radii: [3.0; 4],
        fill: VocalAlignPalette::draw2d(palette.canvas_bg),
        stroke: VocalAlignPalette::draw2d(palette.border_subtle),
        stroke_width: 0.8,
        opacity: 1.0,
    });
    let fill_w = (track_rect.size.x * norm).max(2.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(track_rect.origin.x, track_y, fill_w, 6.0),
        radii: [3.0; 4],
        fill: VocalAlignPalette::draw2d(if disabled {
            palette.text_disabled
        } else {
            palette.accent_primary
        }),
        stroke: VocalAlignPalette::draw2d(palette.accent_primary),
        stroke_width: 0.0,
        opacity: if disabled { 0.45 } else { 0.9 },
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(
            track_rect.origin.x + track_rect.size.x * norm,
            track_y + 3.0,
        ),
        radius: 5.0,
        fill: VocalAlignPalette::draw2d(if disabled {
            palette.text_disabled
        } else {
            palette.text_primary
        }),
        stroke: VocalAlignPalette::draw2d(palette.accent_primary),
        stroke_width: 1.2,
        opacity: 1.0,
    });
}

fn push_chrome_header_and_controls(
    cmds: &mut Vec<Draw2dCommand>,
    state: &VocalAlignUiState,
    layout: &VocalAlignLayout,
    palette: &VocalAlignPalette,
) {
    cmds.push(Draw2dCommand::Rect {
        rect: layout.root_rect,
        fill: VocalAlignPalette::draw2d(palette.canvas_bg),
        stroke: VocalAlignPalette::draw2d(palette.canvas_bg),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.header_rect,
        radii: [6.0; 4],
        fill: VocalAlignPalette::draw2d(palette.panel_bg),
        stroke: VocalAlignPalette::draw2d(palette.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.header_rect.origin.x + 10.0,
            layout.header_rect.origin.y + 4.0,
            220.0,
            15.0,
        ),
        COPY_VIEW_TITLE,
        12.5,
        VocalAlignPalette::draw2d(palette.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.header_rect.origin.x + 10.0,
            layout.header_rect.origin.y + 19.0,
            (layout.header_rect.size.x - 240.0).max(120.0),
            13.0,
        ),
        COPY_VIEW_SUBTITLE,
        10.0,
        VocalAlignPalette::draw2d(palette.text_secondary),
    ));

    let span_text = format_viewport_span_zh(
        state.visible_start_frame,
        state.visible_end_frame,
        state.sample_rate,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.header_rect.origin.x + layout.header_rect.size.x - 210.0,
            layout.header_rect.origin.y + 11.0,
            200.0,
            14.0,
        ),
        span_text,
        10.0,
        VocalAlignPalette::draw2d(palette.text_secondary),
    ));

    if state.read_only {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                layout.header_rect.origin.x + layout.header_rect.size.x - 290.0,
                layout.header_rect.origin.y + 8.0,
                72.0,
                20.0,
            ),
            radii: [4.0; 4],
            fill: VocalAlignPalette::draw2d(palette.status_readonly_bg),
            stroke: VocalAlignPalette::draw2d(palette.status_readonly_text),
            stroke_width: 0.9,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                layout.header_rect.origin.x + layout.header_rect.size.x - 284.0,
                layout.header_rect.origin.y + 11.0,
                60.0,
                14.0,
            ),
            COPY_READ_ONLY_BADGE,
            10.0,
            VocalAlignPalette::draw2d(palette.status_readonly_text),
        ));
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.toolbar_rect,
        radii: [6.0; 4],
        fill: VocalAlignPalette::draw2d(palette.panel_bg),
        stroke: VocalAlignPalette::draw2d(palette.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let ab_label = match state.compare_mode {
        VocalAlignCompareMode::Aligned => COPY_AB_ALIGNED,
        VocalAlignCompareMode::Original => COPY_AB_ORIGINAL,
    };
    push_button(
        cmds,
        layout.btn_auto_align,
        COPY_BTN_AUTO_ALIGN,
        false,
        state.read_only || state.dub_tracks.is_empty(),
        palette,
    );
    push_button(
        cmds,
        layout.btn_ab_toggle,
        ab_label,
        state.compare_mode == VocalAlignCompareMode::Original,
        false,
        palette,
    );
    push_button(
        cmds,
        layout.btn_raw_overlay,
        COPY_TOGGLE_RAW_OVERLAY,
        state.show_raw_overlay,
        false,
        palette,
    );
    push_button(
        cmds,
        layout.btn_stretch_curve,
        COPY_TOGGLE_STRETCH_CURVE,
        state.show_stretch_curve,
        false,
        palette,
    );
    push_button(
        cmds,
        layout.btn_pitch_curve,
        COPY_TOGGLE_PITCH_CURVE,
        state.show_pitch_curve,
        false,
        palette,
    );
    push_button(
        cmds,
        layout.btn_undo,
        COPY_BTN_UNDO,
        false,
        !state.can_undo(),
        palette,
    );
    push_button(
        cmds,
        layout.btn_redo,
        COPY_BTN_REDO,
        false,
        !state.can_redo(),
        palette,
    );
    push_button(
        cmds,
        layout.btn_apply,
        COPY_BTN_APPLY,
        true,
        state.read_only || state.dub_tracks.is_empty(),
        palette,
    );

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.controls_rect,
        radii: [6.0; 4],
        fill: VocalAlignPalette::draw2d(palette.panel_bg),
        stroke: VocalAlignPalette::draw2d(palette.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    push_slider(
        cmds,
        layout.slider_time_tightness,
        COPY_SLIDER_TIME_TIGHTNESS,
        &format_percent_zh(state.time_tightness),
        state.time_tightness,
        state.read_only,
        palette,
    );
    push_slider(
        cmds,
        layout.slider_pitch_tightness,
        COPY_SLIDER_PITCH_TIGHTNESS,
        &format_percent_zh(state.pitch_tightness),
        state.pitch_tightness,
        state.read_only,
        palette,
    );
    push_slider(
        cmds,
        layout.slider_formant_preserve,
        COPY_SLIDER_FORMANT_PRESERVE,
        &format_percent_zh(state.formant_preserve),
        state.formant_preserve,
        state.read_only,
        palette,
    );
    let offset_norm =
        (state.max_offset_ms - MAX_OFFSET_MS_MIN) / (MAX_OFFSET_MS_MAX - MAX_OFFSET_MS_MIN);
    push_slider(
        cmds,
        layout.slider_max_offset,
        COPY_SLIDER_MAX_OFFSET,
        &format_ms_zh(state.max_offset_ms),
        offset_norm,
        state.read_only,
        palette,
    );
}

fn push_footer(
    cmds: &mut Vec<Draw2dCommand>,
    layout: &VocalAlignLayout,
    palette: &VocalAlignPalette,
) {
    if cmds.len().saturating_add(16) > VOCAL_ALIGN_MAX_PRIMITIVES {
        return;
    }
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.footer_rect,
        radii: [5.0; 4],
        fill: VocalAlignPalette::draw2d(palette.panel_bg),
        stroke: VocalAlignPalette::draw2d(palette.border_subtle),
        stroke_width: 0.8,
        opacity: 1.0,
    });

    let legends = [
        (palette.guide_waveform_fill, COPY_LEGEND_GUIDE),
        (palette.dub_aligned_fill, COPY_LEGEND_ALIGNED),
        (palette.dub_raw_overlay, COPY_LEGEND_RAW),
        (palette.anchor_default, COPY_LEGEND_ANCHOR),
        (palette.stretch_curve_line, COPY_LEGEND_STRETCH),
        (palette.pitch_curve_line, COPY_LEGEND_PITCH),
        (palette.heatmap_tiers[2], COPY_LEGEND_HEATMAP),
    ];

    let mut cursor_x = layout.footer_rect.origin.x + 10.0;
    let legend_y = layout.footer_rect.origin.y + 6.0;
    let max_x = layout.footer_rect.origin.x + layout.footer_rect.size.x - 180.0;

    for (swatch, label) in legends {
        if cursor_x + 76.0 > max_x || cmds.len().saturating_add(2) > VOCAL_ALIGN_MAX_PRIMITIVES {
            break;
        }
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(cursor_x + 4.0, legend_y + 6.0),
            radius: 3.5,
            fill: VocalAlignPalette::draw2d(swatch),
            stroke: VocalAlignPalette::draw2d(palette.border_subtle),
            stroke_width: 0.5,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(cursor_x + 11.0, legend_y, 62.0, 14.0),
            label,
            9.5,
            VocalAlignPalette::draw2d(palette.text_secondary),
        ));
        cursor_x += 76.0;
    }

    if cmds.len() < VOCAL_ALIGN_MAX_PRIMITIVES {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                (layout.footer_rect.origin.x + layout.footer_rect.size.x - 172.0).max(cursor_x),
                legend_y,
                164.0,
                14.0,
            ),
            COPY_FOOTER_HINT,
            9.5,
            VocalAlignPalette::draw2d(palette.text_secondary),
        ));
    }
}

fn render_vocal_align_with_stats_themed(
    state: &VocalAlignUiState,
    viewport: Rect,
    theme_id: DawThemeId,
) -> (Vec<Draw2dCommand>, VocalAlignRenderStats) {
    let layout = VocalAlignLayout::compute(viewport, state.dub_tracks.len());
    let palette = VocalAlignPalette::for_theme(theme_id);
    let mut cmds = Vec::with_capacity(VOCAL_ALIGN_MAX_PRIMITIVES.min(512));
    let mut stats = VocalAlignRenderStats::default();

    push_chrome_header_and_controls(&mut cmds, state, &layout, &palette);

    let footer_reserve = 20_usize;
    let body_budget_limit = VOCAL_ALIGN_MAX_PRIMITIVES.saturating_sub(footer_reserve);

    if cmds.len().saturating_add(3) <= body_budget_limit {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: layout.guide_lane_rect,
            radii: [6.0; 4],
            fill: VocalAlignPalette::draw2d(palette.strip_bg),
            stroke: VocalAlignPalette::draw2d(palette.border_subtle),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        let guide_title = if state.guide_track_name.is_empty() {
            COPY_GUIDE_BADGE.to_string()
        } else {
            format!("{} · {}", COPY_GUIDE_BADGE, state.guide_track_name)
        };
        cmds.push(Draw2dCommand::text(
            Rect::new(
                layout.guide_lane_rect.origin.x + 10.0,
                layout.guide_lane_rect.origin.y + 4.0,
                (layout.guide_lane_rect.size.x - 20.0).max(80.0),
                14.0,
            ),
            guide_title,
            10.5,
            VocalAlignPalette::draw2d(palette.text_primary),
        ));
        stats.waveform_primitives += push_guide_waveform(
            &mut cmds,
            layout.guide_waveform_rect,
            &state.guide_peaks,
            &palette,
            64,
            body_budget_limit,
        );
    }

    if state.dub_tracks.is_empty() {
        if cmds.len().saturating_add(2) <= body_budget_limit {
            cmds.push(Draw2dCommand::RoundedRect {
                rect: layout.dub_lanes_rect,
                radii: [6.0; 4],
                fill: VocalAlignPalette::draw2d(palette.strip_bg),
                stroke: VocalAlignPalette::draw2d(palette.border_subtle),
                stroke_width: 1.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    layout.dub_lanes_rect.origin.x + 16.0,
                    layout.dub_lanes_rect.origin.y + layout.dub_lanes_rect.size.y * 0.42,
                    (layout.dub_lanes_rect.size.x - 32.0).max(120.0),
                    18.0,
                ),
                COPY_EMPTY_STATE,
                11.5,
                VocalAlignPalette::draw2d(palette.text_secondary),
            ));
        }
    } else {
        let strip_count = state.dub_tracks.len().max(1);
        let remaining_budget = body_budget_limit.saturating_sub(cmds.len());
        let per_strip_budget = (remaining_budget / strip_count).max(16);

        let max_primary_bars = (per_strip_budget / 4).clamp(16, 64);
        let max_overlay_bars = (per_strip_budget / 5).clamp(12, 48);
        let max_heatmap_bins = (per_strip_budget / 6).clamp(12, 40);
        let max_curve_segments = (per_strip_budget / 10).clamp(8, 24);
        let max_anchors_per_strip = (per_strip_budget / 20).clamp(4, 12);

        for (idx, (strip_vm, strip_layout)) in state
            .dub_tracks
            .iter()
            .zip(layout.dub_strips.iter())
            .enumerate()
        {
            if cmds.len().saturating_add(4) > body_budget_limit {
                stats.budget_clamped = true;
                break;
            }
            let is_selected = idx == state.selected_dub_track;
            cmds.push(Draw2dCommand::RoundedRect {
                rect: strip_layout.strip_rect,
                radii: [6.0; 4],
                fill: VocalAlignPalette::draw2d(palette.strip_bg),
                stroke: VocalAlignPalette::draw2d(if is_selected {
                    palette.selection_border
                } else {
                    palette.border_subtle
                }),
                stroke_width: if is_selected { 1.4 } else { 1.0 },
                opacity: 1.0,
            });

            let strip_anchor_count = state
                .anchors
                .iter()
                .filter(|anchor| anchor.dub_track_index == idx)
                .count();
            let title = if strip_vm.track_label.is_empty() {
                format!("{COPY_DUB_BADGE} {}", idx + 1)
            } else {
                format!("{COPY_DUB_BADGE} · {}", strip_vm.track_label)
            };
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    strip_layout.header_rect.origin.x,
                    strip_layout.header_rect.origin.y,
                    (strip_layout.header_rect.size.x * 0.5).max(80.0),
                    14.0,
                ),
                title,
                10.5,
                VocalAlignPalette::draw2d(palette.text_primary),
            ));
            let metrics = format!(
                "{} · {}",
                format_residual_badge_zh(strip_vm.mean_residual_ms),
                format_anchor_count_zh(strip_anchor_count)
            );
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    strip_layout.header_rect.origin.x + strip_layout.header_rect.size.x * 0.55,
                    strip_layout.header_rect.origin.y,
                    (strip_layout.header_rect.size.x * 0.45).max(80.0),
                    14.0,
                ),
                metrics,
                10.0,
                VocalAlignPalette::draw2d(palette.text_secondary),
            ));

            let strip_limit = cmds
                .len()
                .saturating_add(per_strip_budget)
                .min(body_budget_limit);

            stats.waveform_primitives += push_dub_waveform_overlay(
                &mut cmds,
                strip_layout.waveform_rect,
                strip_vm,
                &palette,
                DubWaveformOverlayParams {
                    compare_mode: state.compare_mode,
                    show_raw_overlay: state.show_raw_overlay,
                    max_primary_bars,
                    max_overlay_bars,
                    primitive_budget_limit: strip_limit,
                },
            );
            stats.curve_primitives += push_warp_and_pitch_curves(
                &mut cmds,
                strip_layout.waveform_rect,
                &strip_vm.warp_curve,
                &palette,
                WarpCurveRenderParams {
                    show_stretch: state.show_stretch_curve,
                    show_pitch: state.show_pitch_curve,
                    max_segments_per_curve: max_curve_segments,
                    primitive_budget_limit: strip_limit,
                },
            );
            stats.anchor_primitives += push_transient_anchors(
                &mut cmds,
                strip_layout.waveform_rect,
                state,
                idx,
                &palette,
                max_anchors_per_strip,
                strip_limit,
            );
            stats.heatmap_primitives += push_offset_heatmap_bar(
                &mut cmds,
                strip_layout.heatmap_rect,
                &strip_vm.offset_ms_bins,
                &palette,
                max_heatmap_bins,
                strip_limit,
            );
        }
    }

    push_footer(&mut cmds, &layout, &palette);
    if cmds.len() > VOCAL_ALIGN_MAX_PRIMITIVES {
        cmds.truncate(VOCAL_ALIGN_MAX_PRIMITIVES);
        stats.budget_clamped = true;
    }
    stats.total_primitives = cmds.len();
    (cmds, stats)
}
