pub mod copy;
pub mod crossover_plot;
pub mod state;
pub mod theme_bridge;
pub mod way_strips;

#[cfg(test)]
mod tests;

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::studio_theme::ssot::DawThemeId;

pub use copy::UI_COPY_CATALOG;
pub use crossover_plot::{
    hit_test_header_action, plot_db_to_y, plot_freq_to_x, render_crossover_plot,
    render_header_and_presets,
};
pub use state::{
    FOH_MAX_DELAY_MS, FOH_MAX_FREQ_HZ, FOH_MAX_GAIN_DB, FOH_MIN_DELAY_MS, FOH_MIN_FREQ_HZ,
    FOH_MIN_GAIN_DB, FOH_PLOT_MAX_DB, FOH_PLOT_MIN_DB, FOH_PRESET_COUNT,
    FOH_PROCESSOR_MAX_PRIMITIVES, FOH_RESPONSE_POINTS, FOH_WAY_COUNT, FohProcessorAction,
    FohProcessorLayoutMetrics, FohProcessorRenderReport, FohProcessorViewState, FohWayStripLayout,
    FohWayStripVm, LINEARRAY_COMBINED_MAX_PRIMITIVES, compute_fnv1a_64, evaluate_air_shelf_db,
    evaluate_way_magnitude_db, lr4_highpass_power, lr4_lowpass_power, preset_config,
    recompute_composite_response_db, response_bin_freq_hz,
};
pub use theme_bridge::FohProcessorColors;
pub use way_strips::{hit_test_way_strips, render_way_strips};

pub const KEY_FOH_PROCESSOR_ROOT: u64 = compute_fnv1a_64(b"daw_foh_speaker_processor_ui_root");
pub const KEY_FOH_PROCESSOR_CANVAS: u64 = compute_fnv1a_64(b"daw_foh_speaker_processor_ui_canvas");

#[must_use]
pub fn build_foh_speaker_processor_commands(
    state: &FohProcessorViewState,
    bounds: Rect,
    theme_id: DawThemeId,
) -> (Vec<Draw2dCommand>, FohProcessorRenderReport) {
    let layout = FohProcessorLayoutMetrics::from_bounds(bounds);
    let colors = FohProcessorColors::for_theme(theme_id);
    let mut cmds = Vec::with_capacity(FOH_PROCESSOR_MAX_PRIMITIVES.min(640));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: bounds,
        radii: [0.0; 4],
        fill: FohProcessorColors::draw2d(colors.canvas_bg),
        stroke: FohProcessorColors::transparent(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let _ = render_header_and_presets(state, &layout, &colors, &mut cmds);
    let _ = render_crossover_plot(state, &layout, &colors, &mut cmds);
    let _ = render_way_strips(state, &layout, &colors, &mut cmds);

    let primitive_count = cmds.len();
    let report = FohProcessorRenderReport {
        primitive_count,
        within_budget: primitive_count <= FOH_PROCESSOR_MAX_PRIMITIVES,
    };
    (cmds, report)
}

#[must_use]
pub fn hit_test_foh_speaker_processor(point: Vec2, bounds: Rect) -> Option<FohProcessorAction> {
    let layout = FohProcessorLayoutMetrics::from_bounds(bounds);
    if let Some(action) = hit_test_header_action(point, &layout) {
        return Some(action);
    }
    hit_test_way_strips(point, &layout)
}
