pub mod comping_pro_view;
pub mod copy;
pub mod punch_bar_view;
pub mod state;
pub mod take_pool_view;
pub mod theme_bridge;
pub mod tuner_monitor_view;

#[cfg(test)]
mod tests;

use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::studio_theme::ssot::DawThemeId;

pub use copy::UI_COPY_CATALOG;
pub use state::{
    CompAlternativeSlot, CompLanePreview, CompRegionPreview, CompSeamCurveUi, MonitorModeUi,
    PunchBarState, RecordingPhaseUi, RecordingStudioAction, RecordingStudioLayout,
    RecordingStudioRenderStats, RecordingStudioState, TakePoolItemUi, TunerMonitorState,
};
pub use theme_bridge::RecordingStudioColors;

pub const RECORDING_STUDIO_MAX_PRIMITIVES: usize = 1_350;

#[must_use]
pub fn build_recording_studio_canvas_commands_with_stats(
    state: &RecordingStudioState,
    bounds: Rect,
    theme_id: DawThemeId,
) -> (Vec<Draw2dCommand>, RecordingStudioRenderStats) {
    let layout = RecordingStudioLayout::compute(bounds);
    let colors = RecordingStudioColors::for_theme(theme_id);
    let mut cmds = Vec::with_capacity(320);

    cmds.push(Draw2dCommand::Rect {
        rect: layout.bounds,
        fill: RecordingStudioColors::draw2d(colors.canvas_bg),
        stroke: RecordingStudioColors::draw2d(colors.canvas_bg),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let punch_primitives =
        punch_bar_view::push_punch_bar_commands(state, &layout, &colors, &mut cmds);
    let tuner_primitives =
        tuner_monitor_view::push_tuner_monitor_commands(state, &layout, &colors, &mut cmds);
    let comping_primitives =
        comping_pro_view::push_comping_pro_commands(state, &layout, &colors, &mut cmds);
    let pool_primitives =
        take_pool_view::push_take_pool_commands(state, &layout, &colors, &mut cmds);

    let stats = RecordingStudioRenderStats {
        total_primitives: cmds.len(),
        punch_primitives,
        tuner_primitives,
        comping_primitives,
        pool_primitives,
    };
    (cmds, stats)
}
