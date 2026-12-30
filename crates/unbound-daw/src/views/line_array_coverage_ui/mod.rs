pub mod copy;
pub mod polar_canvas;
pub mod rigging_canvas;
pub mod state;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

pub use copy::UI_COPY_CATALOG;
use copy::{
    COPY_AUTO_OPTIMIZE, COPY_METRIC_UNIFORMITY, COPY_VIEW_TITLE, safety_status_label,
    theme_label_zh, topology_label_by_slot,
};
use polar_canvas::{PolarCanvasLayout, push_polar_canvas};
use rigging_canvas::{RiggingCanvasLayout, hit_test_rigging_cabinet, push_rigging_canvas};
pub use state::{
    CoverageCabinetVm, CoverageProbeVm, LINE_ARRAY_COVERAGE_MAX_PRIMITIVES,
    LineArrayCoverageAction, LineArrayCoverageRenderReport, LineArrayCoverageViewState, PolarBinVm,
};
use theme_bridge::LineArrayCoverageColors;

use crate::views::studio_theme::ssot::DawThemeId;

pub type Draw2d = Vec<Draw2dCommand>;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LineArrayCoverageLayout {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub auto_optimize_btn: Rect,
    pub topology_btn: Rect,
    pub rigging_layout: RiggingCanvasLayout,
    pub polar_layout: PolarCanvasLayout,
}

impl LineArrayCoverageLayout {
    #[must_use]
    pub fn compute(bounds: Rect) -> Self {
        let ox = if bounds.origin.x.is_finite() {
            bounds.origin.x
        } else {
            0.0
        };
        let oy = if bounds.origin.y.is_finite() {
            bounds.origin.y
        } else {
            0.0
        };
        let w = if bounds.size.x.is_finite() {
            bounds.size.x.max(320.0)
        } else {
            1280.0
        };
        let h = if bounds.size.y.is_finite() {
            bounds.size.y.max(240.0)
        } else {
            720.0
        };
        let root_rect = Rect::new(ox, oy, w, h);
        let pad = 12.0;
        let header_h = 48.0;
        let header_rect = Rect::new(ox + pad, oy + pad, w - pad * 2.0, header_h);
        let btn_h = 26.0;
        let btn_y = header_rect.origin.y + (header_h - btn_h) * 0.5;
        let topo_w = 104.0;
        let opt_w = 104.0;
        let topology_btn = Rect::new(
            header_rect.origin.x + header_rect.size.x - pad - topo_w,
            btn_y,
            topo_w,
            btn_h,
        );
        let auto_optimize_btn = Rect::new(topology_btn.origin.x - 8.0 - opt_w, btn_y, opt_w, btn_h);

        let body_y = header_rect.origin.y + header_h + pad;
        let body_h = (h - header_h - pad * 3.0).max(160.0);
        let gap = 12.0;
        let body_w = (w - pad * 2.0 - gap).max(200.0);
        let rigging_w = body_w * 0.62;
        let polar_w = body_w - rigging_w;

        let rigging_rect = Rect::new(ox + pad, body_y, rigging_w, body_h);
        let polar_rect = Rect::new(
            rigging_rect.origin.x + rigging_w + gap,
            body_y,
            polar_w,
            body_h,
        );

        Self {
            root_rect,
            header_rect,
            auto_optimize_btn,
            topology_btn,
            rigging_layout: RiggingCanvasLayout::compute(rigging_rect),
            polar_layout: PolarCanvasLayout::compute(polar_rect),
        }
    }
}

#[must_use]
fn point_in_rect(point: Vec2, rect: Rect) -> bool {
    point.x >= rect.origin.x
        && point.x <= rect.origin.x + rect.size.x
        && point.y >= rect.origin.y
        && point.y <= rect.origin.y + rect.size.y
}

#[must_use]
pub fn render_line_array_coverage(
    draw: &mut Draw2d,
    bounds: Rect,
    state: &LineArrayCoverageViewState,
    theme_id: DawThemeId,
) -> LineArrayCoverageRenderReport {
    let start_len = draw.len();
    let colors = LineArrayCoverageColors::for_theme(theme_id);
    let clean = state.sanitized();
    let layout = LineArrayCoverageLayout::compute(bounds);

    draw.push(Draw2dCommand::Rect {
        rect: layout.root_rect,
        fill: LineArrayCoverageColors::draw2d(colors.canvas_bg),
        stroke: LineArrayCoverageColors::transparent(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let header_border = colors.border_contrast_color(colors.panel_bg);
    draw.push(Draw2dCommand::RoundedRect {
        rect: layout.header_rect,
        radii: [8.0; 4],
        fill: LineArrayCoverageColors::draw2d(colors.panel_bg),
        stroke: LineArrayCoverageColors::draw2d(header_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let title_text = format!(
        "{COPY_VIEW_TITLE} · {} · {}",
        clean.venue_name,
        theme_label_zh(theme_id)
    );
    draw.push(Draw2dCommand::text(
        Rect::new(
            layout.header_rect.origin.x + 12.0,
            layout.header_rect.origin.y + 8.0,
            (layout.auto_optimize_btn.origin.x - layout.header_rect.origin.x - 160.0).max(80.0),
            18.0,
        ),
        &title_text,
        12.5,
        LineArrayCoverageColors::draw2d(colors.text_primary),
    ));

    let subtitle_text = format!(
        "{COPY_METRIC_UNIFORMITY} {:.2} dB · {:.0} kg",
        clean.uniformity_std_dev_db, clean.total_weight_kg
    );
    draw.push(Draw2dCommand::text(
        Rect::new(
            layout.header_rect.origin.x + 12.0,
            layout.header_rect.origin.y + 26.0,
            (layout.auto_optimize_btn.origin.x - layout.header_rect.origin.x - 160.0).max(80.0),
            14.0,
        ),
        &subtitle_text,
        10.0,
        LineArrayCoverageColors::draw2d(colors.text_secondary),
    ));

    let badge_rect = Rect::new(
        layout.auto_optimize_btn.origin.x - 122.0,
        layout.auto_optimize_btn.origin.y,
        112.0,
        layout.auto_optimize_btn.size.y,
    );
    let badge_bg = if clean.load_compliant {
        colors.status_success
    } else {
        colors.status_error
    };
    draw.push(Draw2dCommand::RoundedRect {
        rect: badge_rect,
        radii: [6.0; 4],
        fill: LineArrayCoverageColors::draw2d_alpha(badge_bg, 48),
        stroke: LineArrayCoverageColors::draw2d(badge_bg),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    draw.push(Draw2dCommand::text(
        Rect::new(
            badge_rect.origin.x + 8.0,
            badge_rect.origin.y + 6.0,
            badge_rect.size.x - 16.0,
            14.0,
        ),
        safety_status_label(clean.load_compliant),
        10.0,
        LineArrayCoverageColors::draw2d(colors.text_primary),
    ));

    draw.push(Draw2dCommand::RoundedRect {
        rect: layout.auto_optimize_btn,
        radii: [6.0; 4],
        fill: LineArrayCoverageColors::draw2d(colors.accent_primary),
        stroke: LineArrayCoverageColors::transparent(),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    draw.push(Draw2dCommand::text(
        Rect::new(
            layout.auto_optimize_btn.origin.x + 8.0,
            layout.auto_optimize_btn.origin.y + 6.0,
            layout.auto_optimize_btn.size.x - 16.0,
            14.0,
        ),
        COPY_AUTO_OPTIMIZE,
        10.0,
        LineArrayCoverageColors::draw2d(colors.best_readable_text_on(colors.accent_primary)),
    ));

    let topo_slot = clean.detected_topology_slot();
    draw.push(Draw2dCommand::RoundedRect {
        rect: layout.topology_btn,
        radii: [6.0; 4],
        fill: LineArrayCoverageColors::draw2d(colors.card_bg),
        stroke: LineArrayCoverageColors::draw2d(colors.border_control),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    draw.push(Draw2dCommand::text(
        Rect::new(
            layout.topology_btn.origin.x + 8.0,
            layout.topology_btn.origin.y + 6.0,
            layout.topology_btn.size.x - 16.0,
            14.0,
        ),
        topology_label_by_slot(topo_slot),
        10.0,
        LineArrayCoverageColors::draw2d(colors.text_primary),
    ));

    let _rigging_count = push_rigging_canvas(draw, layout.rigging_layout, &clean, &colors);
    let _polar_count = push_polar_canvas(draw, layout.polar_layout, &clean, &colors);

    let primitive_count = draw.len().saturating_sub(start_len);
    LineArrayCoverageRenderReport {
        primitive_count,
        within_budget: primitive_count <= LINE_ARRAY_COVERAGE_MAX_PRIMITIVES,
    }
}

#[must_use]
pub fn hit_test_line_array_coverage(
    bounds: Rect,
    state: &LineArrayCoverageViewState,
    point: Vec2,
) -> Option<LineArrayCoverageAction> {
    let layout = LineArrayCoverageLayout::compute(bounds);
    if point_in_rect(point, layout.auto_optimize_btn) {
        return Some(LineArrayCoverageAction::TriggerAutoOptimizeSplay);
    }
    if point_in_rect(point, layout.topology_btn) {
        return Some(LineArrayCoverageAction::CycleSubTopology);
    }
    if let Some(index) = hit_test_rigging_cabinet(layout.rigging_layout, state, point) {
        return Some(LineArrayCoverageAction::SelectCabinet { index });
    }
    None
}
