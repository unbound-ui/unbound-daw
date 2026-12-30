pub mod copy;
pub mod harmonic_velocity_canvas;
pub mod pickup_geometry_canvas;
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

use crate::views::epno_pickup_action_canvas_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_FOOTER_HINT, COPY_VIEW_SUBTITLE, COPY_VIEW_TITLE,
    format_bark_percent_zh, format_offset_zh, format_vertical_distance_zh, model_name_zh,
    theme_name_zh,
};
use crate::views::epno_pickup_action_canvas_ui::harmonic_velocity_canvas::{
    HarmonicPanelLayout, HarmonicPanelStats, VelocityTremoloPanelLayout, VelocityTremoloPanelStats,
    push_harmonic_transfer_panel, push_velocity_tremolo_panel,
};
use crate::views::epno_pickup_action_canvas_ui::pickup_geometry_canvas::{
    PickupGeometryLayout, PickupGeometryStats, hit_test_pickup_geometry_panel,
    push_pickup_geometry_panel,
};
use crate::views::epno_pickup_action_canvas_ui::state::{
    KEY_EPNO_CANVAS_DRAW, KEY_EPNO_CANVAS_ROOT,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub use harmonic_velocity_canvas::{EPNO_HARMONIC_PANEL_BUDGET, EPNO_VELOCITY_PANEL_BUDGET};
pub use pickup_geometry_canvas::EPNO_PICKUP_PANEL_BUDGET;
pub use state::{
    EPNO_HARMONIC_COUNT, EPNO_PICKUP_CURVE_POINTS, EPNO_VELOCITY_CURVE_POINTS,
    EPNO_W4_PRIMITIVE_BUDGET, EpnoCanvasIntent, EpnoCanvasModelKind, EpnoCanvasTelemetry,
    EpnoPickupCanvasState, apply_epno_canvas_intent,
};
pub use theme_bridge::EpnoCanvasColors;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EpnoCanvasLayout {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub footer_rect: Rect,
    pub pickup_layout: PickupGeometryLayout,
    pub harmonic_layout: HarmonicPanelLayout,
    pub velocity_layout: VelocityTremoloPanelLayout,
}

impl EpnoCanvasLayout {
    #[must_use]
    pub fn compute(width: f32, height: f32) -> Self {
        let w = if width.is_finite() {
            width.max(640.0)
        } else {
            1280.0
        };
        let h = if height.is_finite() {
            height.max(480.0)
        } else {
            720.0
        };
        let pad = 12.0_f32;
        let gap = 10.0_f32;
        let header_h = 46.0_f32;
        let footer_h = 28.0_f32;

        let root_rect = Rect::new(0.0, 0.0, w, h);
        let header_rect = Rect::new(pad, pad, w - pad * 2.0, header_h);
        let footer_rect = Rect::new(pad, h - pad - footer_h, w - pad * 2.0, footer_h);

        let body_y = pad + header_h + gap;
        let body_h = (footer_rect.origin.y - gap - body_y).max(240.0);
        let body_w = (w - pad * 2.0).max(400.0);

        let top_h = ((body_h - gap) * 0.50).round();
        let bottom_h = (body_h - gap - top_h).max(140.0);

        let pickup_rect = Rect::new(pad, body_y, body_w, top_h);
        let bottom_y = body_y + top_h + gap;
        let harmonic_w = ((body_w - gap) * 0.54).round();
        let velocity_w = (body_w - gap - harmonic_w).max(200.0);

        let harmonic_rect = Rect::new(pad, bottom_y, harmonic_w, bottom_h);
        let velocity_rect = Rect::new(pad + harmonic_w + gap, bottom_y, velocity_w, bottom_h);

        Self {
            root_rect,
            header_rect,
            footer_rect,
            pickup_layout: PickupGeometryLayout::compute(pickup_rect),
            harmonic_layout: HarmonicPanelLayout::compute(harmonic_rect),
            velocity_layout: VelocityTremoloPanelLayout::compute(velocity_rect),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EpnoCanvasRenderStats {
    pub chrome_primitives: usize,
    pub pickup_stats: PickupGeometryStats,
    pub harmonic_stats: HarmonicPanelStats,
    pub velocity_stats: VelocityTremoloPanelStats,
    pub total_primitives: usize,
}

#[must_use]
pub fn build_epno_canvas_commands_with_stats(
    state: &EpnoPickupCanvasState,
    size: Vec2,
) -> (Vec<Draw2dCommand>, EpnoCanvasRenderStats) {
    let clean = state.sanitized();
    let layout = EpnoCanvasLayout::compute(size.x, size.y);
    let colors = EpnoCanvasColors::for_theme(clean.theme_id);
    let mut cmds = Vec::with_capacity(EPNO_W4_PRIMITIVE_BUDGET);

    let chrome_start = cmds.len();
    push_chrome(&mut cmds, &clean, &layout, &colors);
    let chrome_primitives = cmds.len().saturating_sub(chrome_start);

    let pickup_stats =
        push_pickup_geometry_panel(&mut cmds, &clean, &layout.pickup_layout, &colors);
    let harmonic_stats =
        push_harmonic_transfer_panel(&mut cmds, &clean, &layout.harmonic_layout, &colors);
    let velocity_stats =
        push_velocity_tremolo_panel(&mut cmds, &clean, &layout.velocity_layout, &colors);

    debug_assert!(pickup_stats.total_primitives <= EPNO_PICKUP_PANEL_BUDGET);
    debug_assert!(harmonic_stats.total_primitives <= EPNO_HARMONIC_PANEL_BUDGET);
    debug_assert!(velocity_stats.total_primitives <= EPNO_VELOCITY_PANEL_BUDGET);

    cmds.truncate(EPNO_W4_PRIMITIVE_BUDGET);
    let total_primitives = cmds.len();

    (
        cmds,
        EpnoCanvasRenderStats {
            chrome_primitives,
            pickup_stats,
            harmonic_stats,
            velocity_stats,
            total_primitives,
        },
    )
}

#[must_use]
pub fn build_epno_canvas_commands(state: &EpnoPickupCanvasState, size: Vec2) -> Vec<Draw2dCommand> {
    build_epno_canvas_commands_with_stats(state, size).0
}

#[must_use]
pub fn hit_test_epno_canvas(
    state: &EpnoPickupCanvasState,
    size: Vec2,
    x: f32,
    y: f32,
) -> Option<EpnoCanvasIntent> {
    let layout = EpnoCanvasLayout::compute(size.x, size.y);
    hit_test_pickup_geometry_panel(state, &layout.pickup_layout, x, y)
}

pub fn build_epno_pickup_action_canvas_view(
    state: &EpnoPickupCanvasState,
    size: Vec2,
    builder: &mut ViewBuilder<'_>,
) -> usize {
    let clean = state.sanitized();
    let layout = EpnoCanvasLayout::compute(size.x, size.y);
    let colors = EpnoCanvasColors::for_theme(clean.theme_id);
    let (cmds, stats) = build_epno_canvas_commands_with_stats(&clean, size);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_rect.size.x))
        .height(Dim::px(layout.root_rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    builder.container(KEY_EPNO_CANVAS_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_EPNO_CANVAS_DRAW,
            Some(Vec2::new(layout.root_rect.size.x, layout.root_rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_EPNO_CANVAS_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_EPNO_CANVAS_DRAW, Role::Group, COPY_ACC_CANVAS);
    });

    stats.total_primitives
}

pub struct EpnoCanvasHarnessApp {
    pub state: EpnoPickupCanvasState,
    pub size: Vec2,
}

impl EpnoCanvasHarnessApp {
    #[must_use]
    pub fn new(state: EpnoPickupCanvasState, width: f32, height: f32) -> Self {
        Self {
            state,
            size: Vec2::new(width, height),
        }
    }

    #[must_use]
    pub fn with_theme(
        mut state: EpnoPickupCanvasState,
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

impl Application for EpnoCanvasHarnessApp {
    type State = EpnoPickupCanvasState;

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

    fn view(&mut self, state: &Self::State, view: &mut ViewBuilder<'_>) {
        let _ = build_epno_pickup_action_canvas_view(state, self.size, view);
    }
}

fn push_chrome(
    cmds: &mut Vec<Draw2dCommand>,
    state: &EpnoPickupCanvasState,
    layout: &EpnoCanvasLayout,
    colors: &EpnoCanvasColors,
) {
    cmds.push(Draw2dCommand::Rect {
        rect: layout.root_rect,
        fill: EpnoCanvasColors::draw2d(colors.canvas_bg),
        stroke: EpnoCanvasColors::draw2d_alpha(colors.canvas_bg, 0),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let hr = layout.header_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: hr,
        radii: [8.0; 4],
        fill: EpnoCanvasColors::draw2d(colors.panel_bg),
        stroke: EpnoCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(hr.origin.x + 14.0, hr.origin.y + 6.0, 280.0, 18.0),
        COPY_VIEW_TITLE,
        14.0,
        EpnoCanvasColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            hr.origin.x + 14.0,
            hr.origin.y + 25.0,
            (hr.size.x - 290.0).max(200.0),
            15.0,
        ),
        COPY_VIEW_SUBTITLE,
        9.5,
        EpnoCanvasColors::draw2d(colors.text_secondary),
    ));

    let theme_pill_w = 114.0_f32;
    let pill_h = 24.0_f32;
    let theme_pill = Rect::new(
        hr.origin.x + hr.size.x - theme_pill_w - 12.0,
        hr.origin.y + (hr.size.y - pill_h) * 0.5,
        theme_pill_w,
        pill_h,
    );
    let theme_fg = colors.best_readable_text_on(colors.accent_primary);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: theme_pill,
        radii: [6.0; 4],
        fill: EpnoCanvasColors::draw2d(colors.accent_primary),
        stroke: EpnoCanvasColors::draw2d(colors.focus_ring),
        stroke_width: 0.9,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            theme_pill.origin.x + 10.0,
            theme_pill.origin.y + 5.0,
            theme_pill_w - 20.0,
            14.0,
        ),
        theme_name_zh(state.theme_id),
        10.0,
        EpnoCanvasColors::draw2d(theme_fg),
    ));

    let model_pill_w = 124.0_f32;
    let model_pill = Rect::new(
        theme_pill.origin.x - model_pill_w - 8.0,
        hr.origin.y + (hr.size.y - pill_h) * 0.5,
        model_pill_w,
        pill_h,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: model_pill,
        radii: [6.0; 4],
        fill: EpnoCanvasColors::draw2d(colors.card_bg),
        stroke: EpnoCanvasColors::draw2d(colors.control_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            model_pill.origin.x + 10.0,
            model_pill.origin.y + 5.0,
            model_pill_w - 20.0,
            14.0,
        ),
        model_name_zh(state.model),
        10.0,
        EpnoCanvasColors::draw2d(colors.text_primary),
    ));

    let fr = layout.footer_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: fr,
        radii: [6.0; 4],
        fill: EpnoCanvasColors::draw2d(colors.panel_bg),
        stroke: EpnoCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 0.9,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            fr.origin.x + 12.0,
            fr.origin.y + 7.0,
            (fr.size.x - 360.0).max(160.0),
            14.0,
        ),
        COPY_FOOTER_HINT,
        9.5,
        EpnoCanvasColors::draw2d(colors.text_secondary),
    ));

    let summary = format!(
        "水平偏移 {} · 垂直间距 {} · 吠叫强度 {}",
        format_offset_zh(state.horizontal_offset),
        format_vertical_distance_zh(state.vertical_distance),
        format_bark_percent_zh(state.telemetry.bark_intensity),
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            fr.origin.x + fr.size.x - 344.0,
            fr.origin.y + 7.0,
            332.0,
            14.0,
        ),
        &summary,
        9.5,
        EpnoCanvasColors::draw2d(colors.text_primary),
    ));
}
