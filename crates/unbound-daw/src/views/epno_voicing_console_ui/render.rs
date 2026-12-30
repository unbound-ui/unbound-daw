use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    AppContext, AppEvent, Application, Dim, DirtyFlags, EventOutcome, RawNodeDesc, Role,
};
use unbound_ui::math::Vec2;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::epno_voicing_console_ui::copy::{COPY_ACC_CANVAS, COPY_ACC_ROOT};
use crate::views::epno_voicing_console_ui::model_preset_bar::{
    hit_test_top_and_middle_bars, push_model_and_preset_bar, push_pickup_and_tremolo_bar,
};
use crate::views::epno_voicing_console_ui::state::{
    EPNO_W5_PRIMITIVE_BUDGET, EpnoConsoleIntent, EpnoConsoleLayout, EpnoConsoleState,
};
use crate::views::epno_voicing_console_ui::theme_bridge::EpnoConsoleThemeColors;
use crate::views::epno_voicing_console_ui::voicing_knobs::{
    hit_test_voicing_knobs, push_voicing_knobs_section,
};

const fn epno_console_key(name: &str) -> u64 {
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

pub const KEY_EPNO_CONSOLE_ROOT: u64 = epno_console_key("daw_epno_voicing_console_root");
pub const KEY_EPNO_CONSOLE_CANVAS: u64 = epno_console_key("daw_epno_voicing_console_canvas");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EpnoConsoleRenderStats {
    pub model_preset_bar_primitives: usize,
    pub switch_tremolo_bar_primitives: usize,
    pub knob_section_primitives: usize,
    pub total_primitives: usize,
}

pub struct EpnoConsoleHarnessApp {
    pub state: EpnoConsoleState,
    pub size: Vec2,
}

impl EpnoConsoleHarnessApp {
    #[must_use]
    pub fn new(state: EpnoConsoleState, size: Vec2) -> Self {
        Self { state, size }
    }
}

impl Application for EpnoConsoleHarnessApp {
    type State = EpnoConsoleState;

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
        let _ = build_epno_voicing_console_view(state, self.size, builder);
    }
}

#[must_use]
pub fn build_epno_voicing_console_commands_with_stats(
    state: &EpnoConsoleState,
    size: Vec2,
) -> (Vec<Draw2dCommand>, EpnoConsoleRenderStats) {
    let layout = EpnoConsoleLayout::compute(size);
    let colors = EpnoConsoleThemeColors::for_theme(state.theme_id);
    let mut cmds = Vec::with_capacity(EPNO_W5_PRIMITIVE_BUDGET);

    cmds.push(Draw2dCommand::Rect {
        rect: layout.root_rect,
        fill: EpnoConsoleThemeColors::draw2d(colors.canvas_bg),
        stroke: EpnoConsoleThemeColors::draw2d(colors.canvas_bg),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let top_start = cmds.len();
    push_model_and_preset_bar(&mut cmds, state, &layout, &colors);
    let model_preset_bar_primitives = cmds.len().saturating_sub(top_start);

    let mid_start = cmds.len();
    push_pickup_and_tremolo_bar(&mut cmds, state, &layout, &colors);
    let switch_tremolo_bar_primitives = cmds.len().saturating_sub(mid_start);

    let knob_start = cmds.len();
    push_voicing_knobs_section(&mut cmds, state, &layout, &colors);
    let knob_section_primitives = cmds.len().saturating_sub(knob_start);

    cmds.truncate(EPNO_W5_PRIMITIVE_BUDGET);
    let total_primitives = cmds.len();

    (
        cmds,
        EpnoConsoleRenderStats {
            model_preset_bar_primitives,
            switch_tremolo_bar_primitives,
            knob_section_primitives,
            total_primitives,
        },
    )
}

#[must_use]
pub fn build_epno_voicing_console_commands(
    state: &EpnoConsoleState,
    size: Vec2,
) -> Vec<Draw2dCommand> {
    build_epno_voicing_console_commands_with_stats(state, size).0
}

pub fn build_epno_voicing_console_view(
    state: &EpnoConsoleState,
    size: Vec2,
    builder: &mut ViewBuilder<'_>,
) -> usize {
    let layout = EpnoConsoleLayout::compute(size);
    let colors = EpnoConsoleThemeColors::for_theme(state.theme_id);
    let (cmds, stats) = build_epno_voicing_console_commands_with_stats(state, size);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_rect.size.x))
        .height(Dim::px(layout.root_rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    builder.container(KEY_EPNO_CONSOLE_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_EPNO_CONSOLE_CANVAS,
            Some(Vec2::new(layout.root_rect.size.x, layout.root_rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_EPNO_CONSOLE_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_EPNO_CONSOLE_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    stats.total_primitives
}

#[must_use]
pub fn hit_test_epno_voicing_console(
    state: &EpnoConsoleState,
    size: Vec2,
    x: f32,
    y: f32,
) -> Option<EpnoConsoleIntent> {
    let layout = EpnoConsoleLayout::compute(size);
    if let Some(intent) = hit_test_top_and_middle_bars(state, &layout, x, y) {
        return Some(intent);
    }
    hit_test_voicing_knobs(&layout, x, y)
}
