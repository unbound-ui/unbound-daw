pub mod copy;
pub mod response_canvas;
pub mod state;
pub mod step_mod_canvas;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    AppContext, AppEvent, Application, Dim, DirtyFlags, EventOutcome, RawNodeDesc, Role,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::analog_filter_response_canvas_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_FOOTER_HINT, COPY_VIEW_SUBTITLE, COPY_VIEW_TITLE,
    format_footer_summary_zh, theme_name_zh,
};
use crate::views::analog_filter_response_canvas_ui::response_canvas::{
    ResponsePanelLayout, ResponsePanelStats, hit_test_response_panel, push_response_panel,
};
use crate::views::analog_filter_response_canvas_ui::step_mod_canvas::{
    ModVowelPanelLayout, ModVowelPanelStats, StepSeqPanelLayout, StepSeqPanelStats,
    hit_test_mod_vowel_panel, hit_test_step_seq_panel, push_mod_vowel_panel, push_step_seq_panel,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub use state::{
    ANAFILT_CANVAS_MOD_POINTS, ANAFILT_CANVAS_NODE_COUNT, ANAFILT_CANVAS_RESPONSE_BINS,
    ANAFILT_CANVAS_STEP_COUNT, ANAFILT_W4_MAX_PRIMITIVES, AnalogFilterCanvasAction,
    AnalogFilterCanvasViewState, FilterCanvasNodeState, KEY_ANAFILT_CANVAS_DRAW,
    KEY_ANAFILT_CANVAS_ROOT, apply_analog_filter_canvas_action,
};
pub use theme_bridge::AnalogFilterCanvasColors;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AnalogFilterCanvasLayout {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub footer_rect: Rect,
    pub response_layout: ResponsePanelLayout,
    pub step_seq_layout: StepSeqPanelLayout,
    pub mod_vowel_layout: ModVowelPanelLayout,
}

impl AnalogFilterCanvasLayout {
    #[must_use]
    pub fn compute(width: f32, height: f32) -> Self {
        let w = width.max(640.0);
        let h = height.max(480.0);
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

        let top_h = ((body_h - gap) * 0.54).round();
        let bottom_h = (body_h - gap - top_h).max(140.0);

        let response_rect = Rect::new(pad, body_y, body_w, top_h);
        let bottom_y = body_y + top_h + gap;
        let left_w = ((body_w - gap) * 0.52).round();
        let right_w = (body_w - gap - left_w).max(200.0);

        let step_seq_rect = Rect::new(pad, bottom_y, left_w, bottom_h);
        let mod_vowel_rect = Rect::new(pad + left_w + gap, bottom_y, right_w, bottom_h);

        Self {
            root_rect,
            header_rect,
            footer_rect,
            response_layout: ResponsePanelLayout::compute(response_rect),
            step_seq_layout: StepSeqPanelLayout::compute(step_seq_rect),
            mod_vowel_layout: ModVowelPanelLayout::compute(mod_vowel_rect),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AnalogFilterCanvasRenderStats {
    pub chrome_primitives: usize,
    pub response_stats: ResponsePanelStats,
    pub step_seq_stats: StepSeqPanelStats,
    pub mod_vowel_stats: ModVowelPanelStats,
    pub total_primitives: usize,
}

#[must_use]
pub fn build_analog_filter_canvas_commands_with_stats(
    state: &AnalogFilterCanvasViewState,
    theme_id: DawThemeId,
    viewport: (f32, f32),
) -> (Vec<Draw2dCommand>, AnalogFilterCanvasRenderStats) {
    let layout = AnalogFilterCanvasLayout::compute(viewport.0, viewport.1);
    let colors = AnalogFilterCanvasColors::for_theme(theme_id);
    let mut cmds = Vec::with_capacity(ANAFILT_W4_MAX_PRIMITIVES);

    let chrome_start = cmds.len();
    push_chrome(&mut cmds, state, theme_id, &layout, &colors);
    let chrome_primitives = cmds.len().saturating_sub(chrome_start);

    let response_stats = push_response_panel(&mut cmds, state, &layout.response_layout, &colors);
    let step_seq_stats = push_step_seq_panel(&mut cmds, state, &layout.step_seq_layout, &colors);
    let mod_vowel_stats = push_mod_vowel_panel(&mut cmds, state, &layout.mod_vowel_layout, &colors);

    cmds.truncate(ANAFILT_W4_MAX_PRIMITIVES);
    let total_primitives = cmds.len();

    (
        cmds,
        AnalogFilterCanvasRenderStats {
            chrome_primitives,
            response_stats,
            step_seq_stats,
            mod_vowel_stats,
            total_primitives,
        },
    )
}

#[must_use]
pub fn build_analog_filter_canvas_commands(
    state: &AnalogFilterCanvasViewState,
    theme_id: DawThemeId,
    viewport: (f32, f32),
) -> Vec<Draw2dCommand> {
    build_analog_filter_canvas_commands_with_stats(state, theme_id, viewport).0
}

#[must_use]
pub fn hit_test_analog_filter_canvas(
    state: &AnalogFilterCanvasViewState,
    viewport: (f32, f32),
    x: f32,
    y: f32,
) -> Option<AnalogFilterCanvasAction> {
    let layout = AnalogFilterCanvasLayout::compute(viewport.0, viewport.1);
    if let Some(action) = hit_test_response_panel(state, &layout.response_layout, x, y) {
        return Some(action);
    }
    if let Some(action) = hit_test_step_seq_panel(&layout.step_seq_layout, x, y) {
        return Some(action);
    }
    hit_test_mod_vowel_panel(&layout.mod_vowel_layout, x, y)
}

pub fn build_analog_filter_response_canvas_view(
    state: &AnalogFilterCanvasViewState,
    theme_id: DawThemeId,
    viewport: (f32, f32),
    view: &mut ViewBuilder<'_>,
) -> usize {
    let layout = AnalogFilterCanvasLayout::compute(viewport.0, viewport.1);
    let colors = AnalogFilterCanvasColors::for_theme(theme_id);
    let (cmds, stats) = build_analog_filter_canvas_commands_with_stats(state, theme_id, viewport);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_rect.size.x))
        .height(Dim::px(layout.root_rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_ANAFILT_CANVAS_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_ANAFILT_CANVAS_DRAW,
            Some(Vec2::new(layout.root_rect.size.x, layout.root_rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_ANAFILT_CANVAS_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_ANAFILT_CANVAS_DRAW, Role::Group, COPY_ACC_CANVAS);
    });

    stats.total_primitives
}

pub struct AnalogFilterCanvasHarnessApp {
    pub state: AnalogFilterCanvasViewState,
    pub theme_id: DawThemeId,
    pub width: f32,
    pub height: f32,
}

impl AnalogFilterCanvasHarnessApp {
    #[must_use]
    pub fn new(
        state: AnalogFilterCanvasViewState,
        theme_id: DawThemeId,
        width: f32,
        height: f32,
    ) -> Self {
        Self {
            state,
            theme_id,
            width,
            height,
        }
    }
}

impl Application for AnalogFilterCanvasHarnessApp {
    type State = AnalogFilterCanvasViewState;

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
        let _ = build_analog_filter_response_canvas_view(
            state,
            self.theme_id,
            (self.width, self.height),
            view,
        );
    }
}

fn push_chrome(
    cmds: &mut Vec<Draw2dCommand>,
    state: &AnalogFilterCanvasViewState,
    theme_id: DawThemeId,
    layout: &AnalogFilterCanvasLayout,
    colors: &AnalogFilterCanvasColors,
) {
    cmds.push(Draw2dCommand::Rect {
        rect: layout.root_rect,
        fill: AnalogFilterCanvasColors::draw2d(colors.canvas_bg),
        stroke: AnalogFilterCanvasColors::draw2d_alpha(colors.canvas_bg, 0),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let hr = layout.header_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: hr,
        radii: [8.0; 4],
        fill: AnalogFilterCanvasColors::draw2d(colors.panel_bg),
        stroke: AnalogFilterCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(hr.origin.x + 14.0, hr.origin.y + 6.0, 320.0, 18.0),
        COPY_VIEW_TITLE,
        14.0,
        AnalogFilterCanvasColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            hr.origin.x + 14.0,
            hr.origin.y + 25.0,
            (hr.size.x - 170.0).max(200.0),
            15.0,
        ),
        COPY_VIEW_SUBTITLE,
        9.5,
        AnalogFilterCanvasColors::draw2d(colors.text_secondary),
    ));

    let pill_w = 112.0_f32;
    let pill_h = 24.0_f32;
    let pill_rect = Rect::new(
        hr.origin.x + hr.size.x - pill_w - 12.0,
        hr.origin.y + (hr.size.y - pill_h) * 0.5,
        pill_w,
        pill_h,
    );
    let pill_fg = colors.best_readable_text_on(colors.accent_primary);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: pill_rect,
        radii: [6.0; 4],
        fill: AnalogFilterCanvasColors::draw2d(colors.accent_primary),
        stroke: AnalogFilterCanvasColors::draw2d(colors.focus_ring),
        stroke_width: 0.9,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            pill_rect.origin.x + 10.0,
            pill_rect.origin.y + 5.0,
            pill_w - 20.0,
            14.0,
        ),
        theme_name_zh(theme_id),
        10.0,
        AnalogFilterCanvasColors::draw2d(pill_fg),
    ));

    let fr = layout.footer_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: fr,
        radii: [6.0; 4],
        fill: AnalogFilterCanvasColors::draw2d(colors.panel_bg),
        stroke: AnalogFilterCanvasColors::draw2d(colors.border_subtle),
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
        AnalogFilterCanvasColors::draw2d(colors.text_secondary),
    ));

    let selected_idx = state.clamped_selected_node();
    let node = state.nodes[selected_idx];
    let summary = format_footer_summary_zh(
        selected_idx,
        node.cutoff_hz,
        node.resonance,
        state.clamped_active_step(),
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
        AnalogFilterCanvasColors::draw2d(colors.text_primary),
    ));
}
