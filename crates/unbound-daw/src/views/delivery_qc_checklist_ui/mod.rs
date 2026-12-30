pub mod copy;
pub mod limiter_cert_panel;
pub mod penalty_chart;
pub mod standard_selector;
pub mod state;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::delivery_qc_checklist_ui::copy::{COPY_ACC_CANVAS, COPY_ACC_ROOT};
use crate::views::delivery_qc_checklist_ui::limiter_cert_panel::{
    push_export_panel_commands, push_limiter_strip_commands,
};
use crate::views::delivery_qc_checklist_ui::penalty_chart::push_penalty_chart_commands;
use crate::views::delivery_qc_checklist_ui::standard_selector::{
    push_header_bar_commands, push_standard_selector_commands,
};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

pub use copy::UI_COPY_CATALOG;
pub use state::{
    CERT_EXPORT_MAX_PRIMITIVES, CertificateExportState, CertificateFormat, ChecksumStatus,
    ComplianceGrade, DELIVERY_QC_MAX_PRIMITIVES, DeliveryQcAction, DeliveryQcChecklistState,
    DeliveryQcLayoutMetrics, DeliveryQcRenderStats, Draw2dContext, Draw2dRect,
    HEADER_BAR_MAX_PRIMITIVES, LIMITER_STRIP_MAX_PRIMITIVES, LOUDNESS_COMBINED_MAX_PRIMITIVES,
    LimiterControlState, LoudnessStandardId, PENALTY_CHART_MAX_PRIMITIVES, PlatformPenaltyVm,
    STANDARD_COUNT, STANDARD_SELECTOR_MAX_PRIMITIVES, apply_delivery_qc_action,
    compute_qc_checksum,
};
pub use theme_bridge::DeliveryQcColors;

const fn canvas_key(name: &str) -> u64 {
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

pub const KEY_DELIVERY_QC_ROOT: u64 = canvas_key("daw_delivery_qc_checklist_root");
pub const KEY_DELIVERY_QC_CANVAS: u64 = canvas_key("daw_delivery_qc_checklist_canvas");

pub struct DeliveryQcChecklistView;

impl DeliveryQcChecklistView {
    pub fn render_with_stats(
        ctx: &mut Draw2dContext,
        rect: Draw2dRect,
        theme: &StudioThemeTokens,
        state: &DeliveryQcChecklistState,
    ) -> DeliveryQcRenderStats {
        let start_len = ctx.len();
        let layout = DeliveryQcLayoutMetrics::compute(rect);
        let colors = DeliveryQcColors::from_tokens(theme);

        ctx.push(Draw2dCommand::RoundedRect {
            rect: layout.root_rect,
            radii: [10.0; 4],
            fill: DeliveryQcColors::draw2d(colors.canvas_bg),
            stroke: DeliveryQcColors::draw2d(colors.border_subtle),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        let header_primitives = push_header_bar_commands(state, layout.header_rect, &colors, ctx);
        let selector_primitives =
            push_standard_selector_commands(state, layout.selector_rect, &colors, ctx);
        let penalty_primitives =
            push_penalty_chart_commands(state, layout.penalty_rect, &colors, ctx);
        let limiter_primitives =
            push_limiter_strip_commands(state, layout.limiter_rect, &colors, ctx);
        let export_primitives = push_export_panel_commands(state, layout.export_rect, &colors, ctx);

        let total_primitives = ctx.len().saturating_sub(start_len);
        debug_assert!(total_primitives <= DELIVERY_QC_MAX_PRIMITIVES);

        DeliveryQcRenderStats {
            header_primitives,
            selector_primitives,
            penalty_primitives,
            limiter_primitives,
            export_primitives,
            total_primitives,
        }
    }
}

#[must_use]
pub fn build_delivery_qc_checklist_commands(
    state: &DeliveryQcChecklistState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> Vec<Draw2dCommand> {
    let rect = Rect::new(
        0.0,
        0.0,
        viewport_size.x.max(640.0),
        viewport_size.y.max(480.0),
    );
    let theme = StudioThemeTokens::for_theme(theme_id);
    let mut cmds = Vec::with_capacity(512);
    let _ = DeliveryQcChecklistView::render_with_stats(&mut cmds, rect, theme, state);
    cmds
}

pub fn build_delivery_qc_checklist_view(
    state: &DeliveryQcChecklistState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> usize {
    let rect = Rect::new(
        0.0,
        0.0,
        viewport_size.x.max(640.0),
        viewport_size.y.max(480.0),
    );
    let theme = StudioThemeTokens::for_theme(state.theme_id);
    let colors = DeliveryQcColors::from_tokens(theme);
    let mut cmds = Vec::with_capacity(512);
    let stats = DeliveryQcChecklistView::render_with_stats(&mut cmds, rect, theme, state);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(rect.size.x))
        .height(Dim::px(rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_DELIVERY_QC_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_DELIVERY_QC_CANVAS,
            Some(Vec2::new(rect.size.x, rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_DELIVERY_QC_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_DELIVERY_QC_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    stats.total_primitives
}
