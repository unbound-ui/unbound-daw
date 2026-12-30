use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    AppContext, AppEvent, Application, Dim, DirtyFlags, EventOutcome, RawNodeDesc, Role,
};
use unbound_ui::math::Vec2;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::saturator_topology_console_ui::copy::{COPY_ACC_CANVAS, COPY_ACC_ROOT};
use crate::views::saturator_topology_console_ui::preset_ab_bar::{
    hit_test_preset_ab_bar, push_preset_ab_bar,
};
use crate::views::saturator_topology_console_ui::state::{
    SaturatorConsoleAction, SaturatorConsoleLayout, SaturatorConsoleViewState, W5_MAX_PRIMITIVES,
};
use crate::views::saturator_topology_console_ui::theme_bridge::SaturatorConsoleThemeColors;
use crate::views::saturator_topology_console_ui::topology_knobs::{
    hit_test_band_topology_and_knobs, push_band_and_topology_section, push_knobs_section,
};
use crate::views::studio_theme::ssot::DawThemeId;

const fn console_key(name: &str) -> u64 {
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

pub const KEY_SATURATOR_CONSOLE_ROOT: u64 = console_key("daw_saturator_topology_console_root");
pub const KEY_SATURATOR_CONSOLE_CANVAS: u64 = console_key("daw_saturator_topology_console_canvas");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SaturatorConsoleRenderStats {
    pub preset_bar_primitives: usize,
    pub topology_section_primitives: usize,
    pub knob_section_primitives: usize,
    pub total_primitives: usize,
}

pub struct SaturatorConsoleHarnessApp {
    pub state: SaturatorConsoleViewState,
    pub theme_id: DawThemeId,
    pub viewport: (f32, f32),
}

impl SaturatorConsoleHarnessApp {
    #[must_use]
    pub fn new(
        state: SaturatorConsoleViewState,
        theme_id: DawThemeId,
        viewport: (f32, f32),
    ) -> Self {
        Self {
            state,
            theme_id,
            viewport,
        }
    }
}

impl Application for SaturatorConsoleHarnessApp {
    type State = SaturatorConsoleViewState;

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
        let _ = build_saturator_console_view(state, self.theme_id, self.viewport, builder);
    }
}

#[must_use]
pub fn build_saturator_console_commands_with_stats(
    state: &SaturatorConsoleViewState,
    theme_id: DawThemeId,
    viewport: (f32, f32),
) -> (Vec<Draw2dCommand>, SaturatorConsoleRenderStats) {
    let layout = SaturatorConsoleLayout::compute(viewport);
    let colors = SaturatorConsoleThemeColors::for_theme(theme_id);
    let mut cmds = Vec::with_capacity(W5_MAX_PRIMITIVES);

    cmds.push(Draw2dCommand::Rect {
        rect: layout.root_rect,
        fill: SaturatorConsoleThemeColors::draw2d(colors.canvas_bg),
        stroke: SaturatorConsoleThemeColors::draw2d(colors.canvas_bg),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let p_start = cmds.len();
    push_preset_ab_bar(&mut cmds, state, &layout, &colors);
    let preset_bar_primitives = cmds.len().saturating_sub(p_start);

    let t_start = cmds.len();
    push_band_and_topology_section(&mut cmds, state, &layout, &colors);
    let topology_section_primitives = cmds.len().saturating_sub(t_start);

    let k_start = cmds.len();
    push_knobs_section(&mut cmds, state, &layout, &colors);
    let knob_section_primitives = cmds.len().saturating_sub(k_start);

    cmds.truncate(W5_MAX_PRIMITIVES);
    let total_primitives = cmds.len();

    (
        cmds,
        SaturatorConsoleRenderStats {
            preset_bar_primitives,
            topology_section_primitives,
            knob_section_primitives,
            total_primitives,
        },
    )
}

#[must_use]
pub fn build_saturator_console_commands(
    state: &SaturatorConsoleViewState,
    theme_id: DawThemeId,
    viewport: (f32, f32),
) -> Vec<Draw2dCommand> {
    build_saturator_console_commands_with_stats(state, theme_id, viewport).0
}

pub fn build_saturator_console_view(
    state: &SaturatorConsoleViewState,
    theme_id: DawThemeId,
    viewport: (f32, f32),
    view: &mut ViewBuilder<'_>,
) -> usize {
    let layout = SaturatorConsoleLayout::compute(viewport);
    let colors = SaturatorConsoleThemeColors::for_theme(theme_id);
    let (cmds, stats) = build_saturator_console_commands_with_stats(state, theme_id, viewport);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_rect.size.x))
        .height(Dim::px(layout.root_rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_SATURATOR_CONSOLE_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_SATURATOR_CONSOLE_CANVAS,
            Some(Vec2::new(layout.root_rect.size.x, layout.root_rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_SATURATOR_CONSOLE_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_SATURATOR_CONSOLE_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    stats.total_primitives
}

#[must_use]
pub fn hit_test_saturator_console(
    state: &SaturatorConsoleViewState,
    viewport: (f32, f32),
    x: f32,
    y: f32,
) -> Option<SaturatorConsoleAction> {
    let layout = SaturatorConsoleLayout::compute(viewport);
    if let Some(action) = hit_test_preset_ab_bar(state, &layout, x, y) {
        return Some(action);
    }
    hit_test_band_topology_and_knobs(state, &layout, x, y)
}
