pub mod bleed_mixer_knobs;
pub mod copy;
pub mod preset_material_bar;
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

use crate::views::acoustic_drum_bleed_console_ui::bleed_mixer_knobs::{
    hit_test_bleed_mixer_and_knobs, push_bleed_mixer_section, push_precision_knobs_section,
};
use crate::views::acoustic_drum_bleed_console_ui::copy::{COPY_ACC_CANVAS, COPY_ACC_ROOT};
use crate::views::acoustic_drum_bleed_console_ui::preset_material_bar::{
    hit_test_preset_material_bar, push_preset_material_bar,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub use state::{
    ACDRUM_CONSOLE_CATEGORY_COUNT, ACDRUM_CONSOLE_KNOB_COUNT, ACDRUM_CONSOLE_MATERIAL_COUNT,
    ACDRUM_CONSOLE_MIC_COUNT, ACDRUM_CONSOLE_PRESET_COUNT, ACDRUM_CONSOLE_ROOM_COUNT,
    ACDRUM_W4_W5_COMBINED_BUDGET, ACDRUM_W5_MAX_PRIMITIVES, AcousticDrumConsoleHit,
    AcousticDrumConsoleLayout, AcousticDrumConsoleViewState, ConsoleAbSlot, ConsoleSlotSnapshot,
    DrumKnobId, DrumRoomProfile, DrumShellMaterial, MicChannelState,
    apply_acoustic_drum_console_hit,
};
pub use theme_bridge::AcousticDrumConsoleThemeColors;

pub type Point = Vec2;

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

pub const KEY_ACDRUM_CONSOLE_ROOT: u64 = console_key("daw_acoustic_drum_bleed_console_root");
pub const KEY_ACDRUM_CONSOLE_CANVAS: u64 = console_key("daw_acoustic_drum_bleed_console_canvas");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AcousticDrumConsoleRenderReport {
    pub preset_material_primitives: usize,
    pub bleed_mixer_primitives: usize,
    pub knob_section_primitives: usize,
    pub total_primitives: usize,
}

pub struct AcousticDrumConsoleHarnessApp {
    pub state: AcousticDrumConsoleViewState,
    pub theme_id: DawThemeId,
    pub viewport: (f32, f32),
}

impl AcousticDrumConsoleHarnessApp {
    #[must_use]
    pub fn new(
        state: AcousticDrumConsoleViewState,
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

impl Application for AcousticDrumConsoleHarnessApp {
    type State = AcousticDrumConsoleViewState;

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
        let _ = build_acoustic_drum_console_view(state, self.theme_id, self.viewport, builder);
    }
}

pub fn render_acoustic_drum_console(
    draw: &mut Vec<Draw2dCommand>,
    bounds: Rect,
    state: &AcousticDrumConsoleViewState,
    theme: DawThemeId,
) -> AcousticDrumConsoleRenderReport {
    let start_len = draw.len();
    let layout = AcousticDrumConsoleLayout::compute(bounds);
    let colors = AcousticDrumConsoleThemeColors::for_theme(theme);

    draw.push(Draw2dCommand::Rect {
        rect: layout.root_rect,
        fill: AcousticDrumConsoleThemeColors::draw2d(colors.canvas_bg),
        stroke: AcousticDrumConsoleThemeColors::draw2d(colors.canvas_bg),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let p_start = draw.len();
    push_preset_material_bar(draw, state, &layout, &colors);
    let preset_material_primitives = draw.len().saturating_sub(p_start);

    let m_start = draw.len();
    push_bleed_mixer_section(draw, state, &layout, &colors);
    let bleed_mixer_primitives = draw.len().saturating_sub(m_start);

    let k_start = draw.len();
    push_precision_knobs_section(draw, state, &layout, &colors);
    let knob_section_primitives = draw.len().saturating_sub(k_start);

    let max_len = start_len.saturating_add(ACDRUM_W5_MAX_PRIMITIVES);
    if draw.len() > max_len {
        draw.truncate(max_len);
    }
    let total_primitives = draw.len().saturating_sub(start_len);

    AcousticDrumConsoleRenderReport {
        preset_material_primitives,
        bleed_mixer_primitives,
        knob_section_primitives,
        total_primitives,
    }
}

#[must_use]
pub fn build_acoustic_drum_console_commands_with_report(
    state: &AcousticDrumConsoleViewState,
    theme: DawThemeId,
    bounds: Rect,
) -> (Vec<Draw2dCommand>, AcousticDrumConsoleRenderReport) {
    let mut cmds = Vec::with_capacity(ACDRUM_W5_MAX_PRIMITIVES);
    let report = render_acoustic_drum_console(&mut cmds, bounds, state, theme);
    (cmds, report)
}

pub fn build_acoustic_drum_console_view(
    state: &AcousticDrumConsoleViewState,
    theme: DawThemeId,
    viewport: (f32, f32),
    view: &mut ViewBuilder<'_>,
) -> AcousticDrumConsoleRenderReport {
    let bounds = Rect::new(0.0, 0.0, viewport.0, viewport.1);
    let layout = AcousticDrumConsoleLayout::compute(bounds);
    let colors = AcousticDrumConsoleThemeColors::for_theme(theme);
    let (cmds, report) = build_acoustic_drum_console_commands_with_report(state, theme, bounds);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_rect.size.x))
        .height(Dim::px(layout.root_rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_ACDRUM_CONSOLE_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_ACDRUM_CONSOLE_CANVAS,
            Some(Vec2::new(layout.root_rect.size.x, layout.root_rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_ACDRUM_CONSOLE_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_ACDRUM_CONSOLE_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    report
}

#[must_use]
pub fn hit_test_acoustic_drum_console(
    bounds: Rect,
    point: Point,
    _state: &AcousticDrumConsoleViewState,
) -> Option<AcousticDrumConsoleHit> {
    let layout = AcousticDrumConsoleLayout::compute(bounds);
    if let Some(hit) = hit_test_preset_material_bar(&layout, point) {
        return Some(hit);
    }
    hit_test_bleed_mixer_and_knobs(&layout, point)
}
