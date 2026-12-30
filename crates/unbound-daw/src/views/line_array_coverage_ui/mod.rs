pub mod copy;
pub mod polar_canvas;
pub mod rigging_canvas;
pub mod state;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::line_array_coverage_ui::copy::{
    COPY_BTN_AUTO_OPTIMIZE, COPY_PANEL_TITLE, format_header_metrics,
};
use crate::views::line_array_coverage_ui::polar_canvas::push_polar_canvas_commands;
use crate::views::line_array_coverage_ui::rigging_canvas::push_rigging_and_coverage_commands;
use crate::views::line_array_coverage_ui::theme_bridge::LineArrayCoverageColors;
use crate::views::studio_theme::ssot::StudioThemeTokens;

pub use copy::UI_COPY_CATALOG;
pub use state::{
    CoverageCabinetVm, CoverageLayoutMetrics, CoverageProbeVm, LINE_ARRAY_COVERAGE_MAX_PRIMITIVES,
    LineArrayCoverageAction, LineArrayCoverageRenderReport, LineArrayCoverageViewState,
    MAX_COVERAGE_CABINETS, MAX_COVERAGE_PROBES, POLAR_BIN_COUNT, PolarBinVm, SubTopologyPreset,
    SuspensionPreset, build_polar_pattern,
};
pub use theme_bridge::LineArrayCoverageColors as LineArrayThemeColors;

pub struct LineArrayCoverageView;

impl LineArrayCoverageView {
    #[must_use]
    pub fn render_into(
        cmds: &mut Vec<Draw2dCommand>,
        rect: Rect,
        theme: &StudioThemeTokens,
        state: &LineArrayCoverageViewState,
    ) -> LineArrayCoverageRenderReport {
        let start_len = cmds.len();
        let layout = CoverageLayoutMetrics::compute(rect);
        let colors = LineArrayCoverageColors::from_tokens(theme);

        cmds.push(Draw2dCommand::RoundedRect {
            rect: layout.root_rect,
            radii: [0.0; 4],
            fill: LineArrayCoverageColors::draw2d(colors.canvas_bg),
            stroke: LineArrayCoverageColors::transparent(),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::RoundedRect {
            rect: layout.header_rect,
            radii: [8.0; 4],
            fill: LineArrayCoverageColors::draw2d(colors.panel_bg),
            stroke: LineArrayCoverageColors::draw2d(colors.border_strong),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::text(
            Rect::new(
                layout.header_rect.origin.x + 12.0,
                layout.header_rect.origin.y + 7.0,
                220.0,
                16.0,
            ),
            COPY_PANEL_TITLE,
            13.0,
            LineArrayCoverageColors::draw2d(colors.text_primary),
        ));

        let subtitle = format_header_metrics(
            state.trim_height_m,
            state.total_weight_kg,
            state.safety_factor,
        );
        cmds.push(Draw2dCommand::text(
            Rect::new(
                layout.header_rect.origin.x + 12.0,
                layout.header_rect.origin.y + 25.0,
                380.0,
                14.0,
            ),
            subtitle,
            10.0,
            LineArrayCoverageColors::draw2d(colors.text_secondary),
        ));

        cmds.push(Draw2dCommand::RoundedRect {
            rect: layout.auto_optimize_btn_rect,
            radii: [5.0; 4],
            fill: LineArrayCoverageColors::draw2d(colors.accent_primary),
            stroke: LineArrayCoverageColors::transparent(),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                layout.auto_optimize_btn_rect.origin.x + 10.0,
                layout.auto_optimize_btn_rect.origin.y + 6.0,
                84.0,
                14.0,
            ),
            COPY_BTN_AUTO_OPTIMIZE,
            10.0,
            LineArrayCoverageColors::draw2d(colors.text_on_accent),
        ));

        let topo_label = state.active_topology_preset().label();
        cmds.push(Draw2dCommand::RoundedRect {
            rect: layout.topology_btn_rect,
            radii: [5.0; 4],
            fill: LineArrayCoverageColors::draw2d(colors.card_bg),
            stroke: LineArrayCoverageColors::draw2d(colors.border_strong),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                layout.topology_btn_rect.origin.x + 10.0,
                layout.topology_btn_rect.origin.y + 6.0,
                84.0,
                14.0,
            ),
            topo_label,
            10.0,
            LineArrayCoverageColors::draw2d(colors.text_primary),
        ));

        let _ = push_rigging_and_coverage_commands(state, &layout, &colors, cmds);
        let _ = push_polar_canvas_commands(state, &layout, &colors, cmds);

        let primitive_count = cmds.len().saturating_sub(start_len);
        LineArrayCoverageRenderReport {
            primitive_count,
            within_budget: primitive_count <= LINE_ARRAY_COVERAGE_MAX_PRIMITIVES,
        }
    }
}
