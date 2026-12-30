pub mod circuit_knobs;
pub mod copy;
pub mod preset_routing_bar;
pub mod state;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    AppContext, AppEvent, Application, Dim, DirtyFlags, EventOutcome, RawNodeDesc, Role,
};
use unbound_ui::math::Vec2;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::analog_filter_mod_console_ui::circuit_knobs::{
    hit_test_circuit_and_knobs, push_circuit_response_mod_section, push_knobs_section,
};
use crate::views::analog_filter_mod_console_ui::copy::{COPY_ACC_CANVAS, COPY_ACC_ROOT};
use crate::views::analog_filter_mod_console_ui::preset_routing_bar::{
    hit_test_preset_routing_bar, push_preset_routing_bar,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub use state::{
    ANAFILT_CONSOLE_CATEGORY_COUNT, ANAFILT_CONSOLE_CIRCUIT_COUNT, ANAFILT_CONSOLE_KNOB_COUNT,
    ANAFILT_CONSOLE_MOD_TOGGLE_COUNT, ANAFILT_CONSOLE_NODE_COUNT, ANAFILT_CONSOLE_PRESET_COUNT,
    ANAFILT_CONSOLE_RESPONSE_COUNT, ANAFILT_CONSOLE_ROUTING_COUNT, ANAFILT_W4_W5_COMBINED_BUDGET,
    ANAFILT_W5_MAX_PRIMITIVES, AnalogFilterConsoleAction, AnalogFilterConsoleLayout,
    AnalogFilterConsoleViewState, ConsoleAbSlot, ConsoleCircuitKind, ConsoleKnobId,
    ConsoleResponseKind, ConsoleRoutingKind, apply_analog_filter_console_action,
    knob_double_click_reset_action, knob_drag_action,
};
pub use theme_bridge::AnalogFilterConsoleThemeColors;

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

pub const KEY_ANAFILT_CONSOLE_ROOT: u64 = console_key("daw_analog_filter_mod_console_root");
pub const KEY_ANAFILT_CONSOLE_CANVAS: u64 = console_key("daw_analog_filter_mod_console_canvas");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AnalogFilterConsoleRenderStats {
    pub preset_routing_primitives: usize,
    pub circuit_mod_primitives: usize,
    pub knob_section_primitives: usize,
    pub total_primitives: usize,
}

pub struct AnalogFilterConsoleHarnessApp {
    pub state: AnalogFilterConsoleViewState,
    pub theme_id: DawThemeId,
    pub viewport: (f32, f32),
}

impl AnalogFilterConsoleHarnessApp {
    #[must_use]
    pub fn new(
        state: AnalogFilterConsoleViewState,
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

impl Application for AnalogFilterConsoleHarnessApp {
    type State = AnalogFilterConsoleViewState;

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
        let _ = build_analog_filter_console_view(state, self.theme_id, self.viewport, builder);
    }
}

#[must_use]
pub fn build_analog_filter_console_commands_with_stats(
    state: &AnalogFilterConsoleViewState,
    theme_id: DawThemeId,
    viewport: (f32, f32),
) -> (Vec<Draw2dCommand>, AnalogFilterConsoleRenderStats) {
    let layout = AnalogFilterConsoleLayout::compute(viewport);
    let colors = AnalogFilterConsoleThemeColors::for_theme(theme_id);
    let mut cmds = Vec::with_capacity(ANAFILT_W5_MAX_PRIMITIVES);

    cmds.push(Draw2dCommand::Rect {
        rect: layout.root_rect,
        fill: AnalogFilterConsoleThemeColors::draw2d(colors.canvas_bg),
        stroke: AnalogFilterConsoleThemeColors::draw2d(colors.canvas_bg),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let p_start = cmds.len();
    push_preset_routing_bar(&mut cmds, state, &layout, &colors);
    let preset_routing_primitives = cmds.len().saturating_sub(p_start);

    let c_start = cmds.len();
    push_circuit_response_mod_section(&mut cmds, state, &layout, &colors);
    let circuit_mod_primitives = cmds.len().saturating_sub(c_start);

    let k_start = cmds.len();
    push_knobs_section(&mut cmds, state, &layout, &colors);
    let knob_section_primitives = cmds.len().saturating_sub(k_start);

    cmds.truncate(ANAFILT_W5_MAX_PRIMITIVES);
    let total_primitives = cmds.len();

    (
        cmds,
        AnalogFilterConsoleRenderStats {
            preset_routing_primitives,
            circuit_mod_primitives,
            knob_section_primitives,
            total_primitives,
        },
    )
}

#[must_use]
pub fn build_analog_filter_console_commands(
    state: &AnalogFilterConsoleViewState,
    theme_id: DawThemeId,
    viewport: (f32, f32),
) -> Vec<Draw2dCommand> {
    build_analog_filter_console_commands_with_stats(state, theme_id, viewport).0
}

pub fn build_analog_filter_console_view(
    state: &AnalogFilterConsoleViewState,
    theme_id: DawThemeId,
    viewport: (f32, f32),
    view: &mut ViewBuilder<'_>,
) -> usize {
    let layout = AnalogFilterConsoleLayout::compute(viewport);
    let colors = AnalogFilterConsoleThemeColors::for_theme(theme_id);
    let (cmds, stats) = build_analog_filter_console_commands_with_stats(state, theme_id, viewport);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_rect.size.x))
        .height(Dim::px(layout.root_rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_ANAFILT_CONSOLE_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_ANAFILT_CONSOLE_CANVAS,
            Some(Vec2::new(layout.root_rect.size.x, layout.root_rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_ANAFILT_CONSOLE_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_ANAFILT_CONSOLE_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    stats.total_primitives
}

#[must_use]
pub fn hit_test_analog_filter_console(
    _state: &AnalogFilterConsoleViewState,
    viewport: (f32, f32),
    x: f32,
    y: f32,
) -> Option<AnalogFilterConsoleAction> {
    let layout = AnalogFilterConsoleLayout::compute(viewport);
    if let Some(action) = hit_test_preset_routing_bar(&layout, x, y) {
        return Some(action);
    }
    hit_test_circuit_and_knobs(&layout, x, y)
}
