pub mod copy;
pub mod modal_bleed_canvas;
pub mod stage_canvas;
pub mod state;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    AppContext, AppEvent, Application, Dim, DirtyFlags, EventOutcome, RawNodeDesc, Role,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::acoustic_drum_kit_stage_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_VIEW_SUBTITLE, COPY_VIEW_TITLE, theme_name_zh,
};
use crate::views::acoustic_drum_kit_stage_ui::modal_bleed_canvas::{
    BleedHeatmapLayout, ModalSpectrumLayout, hit_test_bleed_grid, hit_test_modal_target,
    push_bleed_heatmap_panel, push_modal_spectrum_panel,
};
use crate::views::acoustic_drum_kit_stage_ui::stage_canvas::{
    StageCanvasLayout, hit_test_stage_canvas, push_stage_canvas,
};
use crate::views::acoustic_drum_kit_stage_ui::state::{
    ACDRUM_BLEED_HEATMAP_BUDGET, ACDRUM_MODAL_SPECTRUM_BUDGET, ACDRUM_STAGE_CANVAS_BUDGET,
    ACDRUM_STAGE_TOTAL_BUDGET, AcousticDrumStageHit, AcousticDrumStageViewState,
    KEY_ACDRUM_STAGE_CANVAS, KEY_ACDRUM_STAGE_ROOT,
};
use crate::views::acoustic_drum_kit_stage_ui::theme_bridge::AcousticDrumStageColors;
use crate::views::studio_theme::ssot::DawThemeId;

pub type Draw2d = Vec<Draw2dCommand>;
pub type Point = Vec2;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AcousticDrumStageLayout {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub stage_layout: StageCanvasLayout,
    pub modal_layout: ModalSpectrumLayout,
    pub bleed_layout: BleedHeatmapLayout,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AcousticDrumStageRenderReport {
    pub chrome_primitives: usize,
    pub stage_primitives: usize,
    pub modal_primitives: usize,
    pub bleed_primitives: usize,
    pub total_primitives: usize,
}

#[must_use]
fn safe_dim(v: f32) -> f32 {
    if v.is_finite() { v.max(0.0) } else { 0.0 }
}

#[must_use]
fn safe_origin(v: f32) -> f32 {
    if v.is_finite() { v } else { 0.0 }
}

impl AcousticDrumStageLayout {
    #[must_use]
    pub fn compute(bounds: Rect, state: &AcousticDrumStageViewState) -> Self {
        let ox = safe_origin(bounds.origin.x);
        let oy = safe_origin(bounds.origin.y);
        let w = safe_dim(bounds.size.x);
        let h = safe_dim(bounds.size.y);
        let root_rect = Rect::new(ox, oy, w, h);

        let pad = (w.min(h) * 0.018).clamp(0.0, 12.0);
        let gap = (w.min(h) * 0.015).clamp(0.0, 10.0);
        let header_h = if h >= 220.0 {
            (h * 0.075).clamp(24.0, 44.0)
        } else {
            (h * 0.14).clamp(0.0, 22.0)
        };
        let header_rect = Rect::new(ox + pad, oy + pad, (w - pad * 2.0).max(0.0), header_h);

        let body_y = oy + pad + header_h + gap;
        let body_w = (w - pad * 2.0).max(0.0);
        let body_h = (oy + h - pad - body_y).max(0.0);

        let stage_h = ((body_h - gap).max(0.0) * 0.54).round();
        let bottom_h = (body_h - gap - stage_h).max(0.0);

        let stage_rect = Rect::new(ox + pad, body_y, body_w, stage_h);
        let bottom_y = body_y + stage_h + gap;
        let modal_w = ((body_w - gap).max(0.0) * 0.56).round();
        let bleed_w = (body_w - gap - modal_w).max(0.0);

        let modal_rect = Rect::new(ox + pad, bottom_y, modal_w, bottom_h);
        let bleed_rect = Rect::new(ox + pad + modal_w + gap, bottom_y, bleed_w, bottom_h);

        Self {
            root_rect,
            header_rect,
            stage_layout: StageCanvasLayout::compute(stage_rect, state),
            modal_layout: ModalSpectrumLayout::compute(modal_rect),
            bleed_layout: BleedHeatmapLayout::compute(bleed_rect),
        }
    }
}

fn push_chrome(
    draw: &mut Draw2d,
    layout: &AcousticDrumStageLayout,
    theme: DawThemeId,
    colors: &AcousticDrumStageColors,
) -> usize {
    let start_len = draw.len();
    let root = layout.root_rect;
    let hr = layout.header_rect;
    if root.size.x <= 1.0 || root.size.y <= 1.0 {
        return 0;
    }

    draw.push(Draw2dCommand::Rect {
        rect: root,
        fill: AcousticDrumStageColors::draw2d(colors.canvas_bg),
        stroke: AcousticDrumStageColors::draw2d_alpha(colors.canvas_bg, 0),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    if hr.size.x >= 40.0 && hr.size.y >= 12.0 {
        let header_border = colors.border_contrast_color(colors.panel_bg);
        draw.push(Draw2dCommand::RoundedRect {
            rect: hr,
            radii: [7.0; 4],
            fill: AcousticDrumStageColors::draw2d(colors.panel_bg),
            stroke: AcousticDrumStageColors::draw2d(header_border),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        let title_font = (hr.size.y * 0.36).clamp(9.0, 14.0);
        draw.push(Draw2dCommand::text(
            Rect::new(
                hr.origin.x + 10.0,
                hr.origin.y + 4.0,
                (hr.size.x - 130.0).max(20.0).min(hr.size.x - 12.0),
                (hr.size.y * 0.5).max(10.0),
            ),
            COPY_VIEW_TITLE,
            title_font,
            AcousticDrumStageColors::draw2d(colors.text_primary),
        ));

        if hr.size.y >= 34.0 && hr.size.x >= 280.0 {
            draw.push(Draw2dCommand::text(
                Rect::new(
                    hr.origin.x + 10.0,
                    hr.origin.y + hr.size.y * 0.54,
                    (hr.size.x - 140.0).max(40.0),
                    (hr.size.y * 0.42).max(10.0),
                ),
                COPY_VIEW_SUBTITLE,
                9.5,
                AcousticDrumStageColors::draw2d(colors.text_secondary),
            ));
        }

        if hr.size.x >= 200.0 && hr.size.y >= 20.0 {
            let pill_w = 96.0_f32.min(hr.size.x * 0.3);
            let pill_h = (hr.size.y * 0.62).clamp(14.0, 24.0);
            let pill = Rect::new(
                hr.origin.x + hr.size.x - pill_w - 10.0,
                hr.origin.y + (hr.size.y - pill_h) * 0.5,
                pill_w,
                pill_h,
            );
            let pill_fg = colors.best_readable_text_on(colors.accent_primary);
            draw.push(Draw2dCommand::RoundedRect {
                rect: pill,
                radii: [5.0; 4],
                fill: AcousticDrumStageColors::draw2d(colors.accent_primary),
                stroke: AcousticDrumStageColors::draw2d(colors.focus_ring),
                stroke_width: 0.9,
                opacity: 1.0,
            });
            draw.push(Draw2dCommand::text(
                Rect::new(
                    pill.origin.x + 8.0,
                    pill.origin.y + 3.0,
                    (pill_w - 16.0).max(8.0),
                    (pill_h - 6.0).max(8.0),
                ),
                theme_name_zh(theme),
                9.5,
                AcousticDrumStageColors::draw2d(pill_fg),
            ));
        }
    }

    draw.len().saturating_sub(start_len)
}

#[must_use]
pub fn render_acoustic_drum_stage(
    draw: &mut Draw2d,
    bounds: Rect,
    state: &AcousticDrumStageViewState,
    theme: DawThemeId,
) -> AcousticDrumStageRenderReport {
    let base_len = draw.len();
    let mut clean = state.sanitized();
    clean.theme_id = theme;
    let layout = AcousticDrumStageLayout::compute(bounds, &clean);
    let colors = AcousticDrumStageColors::for_theme(theme);

    let chrome_primitives = push_chrome(draw, &layout, theme, &colors);
    let stage_primitives = push_stage_canvas(draw, &clean, &layout.stage_layout, &colors);
    let modal_primitives = push_modal_spectrum_panel(draw, &clean, &layout.modal_layout, &colors);
    let bleed_primitives = push_bleed_heatmap_panel(draw, &clean, &layout.bleed_layout, &colors);

    debug_assert!(stage_primitives <= ACDRUM_STAGE_CANVAS_BUDGET);
    debug_assert!(modal_primitives <= ACDRUM_MODAL_SPECTRUM_BUDGET);
    debug_assert!(bleed_primitives <= ACDRUM_BLEED_HEATMAP_BUDGET);

    let written = draw.len().saturating_sub(base_len);
    if written > ACDRUM_STAGE_TOTAL_BUDGET {
        draw.truncate(base_len + ACDRUM_STAGE_TOTAL_BUDGET);
    }
    let total_primitives = draw.len().saturating_sub(base_len);

    AcousticDrumStageRenderReport {
        chrome_primitives,
        stage_primitives,
        modal_primitives,
        bleed_primitives,
        total_primitives,
    }
}

#[must_use]
pub fn hit_test_acoustic_drum_stage(
    bounds: Rect,
    point: Point,
    state: &AcousticDrumStageViewState,
) -> Option<AcousticDrumStageHit> {
    if !point.x.is_finite() || !point.y.is_finite() {
        return None;
    }
    let clean = state.sanitized();
    let layout = AcousticDrumStageLayout::compute(bounds, &clean);
    if let Some(hit) = hit_test_stage_canvas(&layout.stage_layout, point) {
        return Some(hit);
    }
    if let Some(hit) = hit_test_modal_target(&layout.modal_layout, point) {
        return Some(hit);
    }
    hit_test_bleed_grid(&layout.bleed_layout, point)
}

#[must_use]
pub fn build_acoustic_drum_stage_view(
    state: &AcousticDrumStageViewState,
    size: Vec2,
    builder: &mut ViewBuilder<'_>,
) -> AcousticDrumStageRenderReport {
    let w = safe_dim(size.x).max(160.0);
    let h = safe_dim(size.y).max(120.0);
    let bounds = Rect::new(0.0, 0.0, w, h);
    let colors = AcousticDrumStageColors::for_theme(state.theme_id);
    let mut cmds = Vec::with_capacity(512);
    let report = render_acoustic_drum_stage(&mut cmds, bounds, state, state.theme_id);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(w))
        .height(Dim::px(h))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    builder.container(KEY_ACDRUM_STAGE_ROOT, root_desc, |root| {
        root.canvas_draw_list(KEY_ACDRUM_STAGE_CANVAS, Some(Vec2::new(w, h)), cmds);
        root.declare_semantic(KEY_ACDRUM_STAGE_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_ACDRUM_STAGE_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    report
}

pub struct AcousticDrumStageHarnessApp {
    pub state: AcousticDrumStageViewState,
    pub size: Vec2,
}

impl AcousticDrumStageHarnessApp {
    #[must_use]
    pub fn with_theme(
        mut state: AcousticDrumStageViewState,
        theme_id: DawThemeId,
        width: f32,
        height: f32,
    ) -> Self {
        state.theme_id = theme_id;
        Self {
            state,
            size: Vec2::new(width, height),
        }
    }
}

impl Application for AcousticDrumStageHarnessApp {
    type State = AcousticDrumStageViewState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.sanitized()
    }

    fn reduce(
        &mut self,
        _state: &mut Self::State,
        _event: AppEvent,
        _ctx: &mut AppContext,
    ) -> EventOutcome {
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, view: &mut ViewBuilder<'_>) {
        let _ = build_acoustic_drum_stage_view(state, self.size, view);
    }
}
