pub mod copy;
pub mod preset_manual_bar;
pub mod rotary_knobs;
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

use crate::views::organ_register_console_ui::copy::{COPY_ACC_CANVAS, COPY_ACC_ROOT};
use crate::views::organ_register_console_ui::preset_manual_bar::{
    hit_test_preset_manual_bar, push_preset_manual_bar,
};
use crate::views::organ_register_console_ui::rotary_knobs::{
    hit_test_performance_and_knobs, push_knob_console, push_performance_strip,
};
pub use crate::views::organ_register_console_ui::state::{
    ORGAN_CATEGORY_COUNT, ORGAN_KNOB_COUNT, ORGAN_MANUAL_COUNT, ORGAN_PERCUSSION_PADDLE_COUNT,
    ORGAN_PRESET_COUNT, ORGAN_ROTARY_SPEED_COUNT, ORGAN_SCANNER_MODE_COUNT,
    ORGAN_TONEWHEEL_MODEL_COUNT, OrganConsoleAction, OrganConsoleLayout, OrganConsoleViewState,
    W4_W5_COMBINED_BUDGET, W5_MAX_PRIMITIVES, apply_organ_console_action, knob_bounds,
    knob_default, knob_drag_action, knob_from_normalized, knob_normalize,
};
pub use crate::views::organ_register_console_ui::theme_bridge::OrganConsoleThemeColors;
use crate::views::studio_theme::ssot::DawThemeId;

const fn organ_key(name: &str) -> u64 {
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

pub const KEY_ORGAN_CONSOLE_ROOT: u64 = organ_key("daw_organ_register_console_root");
pub const KEY_ORGAN_CONSOLE_CANVAS: u64 = organ_key("daw_organ_register_console_canvas");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrganConsoleRenderStats {
    pub preset_bar_primitives: usize,
    pub performance_strip_primitives: usize,
    pub knob_console_primitives: usize,
    pub total_primitives: usize,
}

pub struct OrganConsoleHarnessApp {
    pub state: OrganConsoleViewState,
    pub theme_id: DawThemeId,
    pub viewport: (f32, f32),
}

impl OrganConsoleHarnessApp {
    #[must_use]
    pub fn new(state: OrganConsoleViewState, theme_id: DawThemeId, viewport: (f32, f32)) -> Self {
        Self {
            state,
            theme_id,
            viewport,
        }
    }
}

impl Application for OrganConsoleHarnessApp {
    type State = OrganConsoleViewState;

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
        let _ = build_organ_console_view(state, self.theme_id, self.viewport, builder);
    }
}

#[must_use]
pub fn build_organ_console_commands_with_stats(
    state: &OrganConsoleViewState,
    theme_id: DawThemeId,
    viewport: (f32, f32),
) -> (Vec<Draw2dCommand>, OrganConsoleRenderStats) {
    let layout = OrganConsoleLayout::compute(viewport);
    let colors = OrganConsoleThemeColors::for_theme(theme_id);
    let mut cmds = Vec::with_capacity(W5_MAX_PRIMITIVES);

    cmds.push(Draw2dCommand::Rect {
        rect: layout.root_rect,
        fill: OrganConsoleThemeColors::draw2d(colors.canvas_bg),
        stroke: OrganConsoleThemeColors::draw2d(colors.canvas_bg),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let p_start = cmds.len();
    push_preset_manual_bar(&mut cmds, state, &layout, &colors);
    let preset_bar_primitives = cmds.len().saturating_sub(p_start);

    let m_start = cmds.len();
    push_performance_strip(&mut cmds, state, &layout, &colors);
    let performance_strip_primitives = cmds.len().saturating_sub(m_start);

    let k_start = cmds.len();
    push_knob_console(&mut cmds, state, &layout, &colors);
    let knob_console_primitives = cmds.len().saturating_sub(k_start);

    cmds.truncate(W5_MAX_PRIMITIVES);
    let total_primitives = cmds.len();

    (
        cmds,
        OrganConsoleRenderStats {
            preset_bar_primitives,
            performance_strip_primitives,
            knob_console_primitives,
            total_primitives,
        },
    )
}

#[must_use]
pub fn build_organ_console_commands(
    state: &OrganConsoleViewState,
    theme_id: DawThemeId,
    viewport: (f32, f32),
) -> Vec<Draw2dCommand> {
    build_organ_console_commands_with_stats(state, theme_id, viewport).0
}

pub fn build_organ_console_view(
    state: &OrganConsoleViewState,
    theme_id: DawThemeId,
    viewport: (f32, f32),
    view: &mut ViewBuilder<'_>,
) -> usize {
    let layout = OrganConsoleLayout::compute(viewport);
    let colors = OrganConsoleThemeColors::for_theme(theme_id);
    let (cmds, stats) = build_organ_console_commands_with_stats(state, theme_id, viewport);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_rect.size.x))
        .height(Dim::px(layout.root_rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_ORGAN_CONSOLE_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_ORGAN_CONSOLE_CANVAS,
            Some(Vec2::new(layout.root_rect.size.x, layout.root_rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_ORGAN_CONSOLE_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_ORGAN_CONSOLE_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    stats.total_primitives
}

#[must_use]
pub fn hit_test_organ_console(
    _state: &OrganConsoleViewState,
    viewport: (f32, f32),
    x: f32,
    y: f32,
) -> Option<OrganConsoleAction> {
    let layout = OrganConsoleLayout::compute(viewport);
    if let Some(action) = hit_test_preset_manual_bar(&layout, x, y) {
        return Some(action);
    }
    hit_test_performance_and_knobs(&layout, x, y)
}
