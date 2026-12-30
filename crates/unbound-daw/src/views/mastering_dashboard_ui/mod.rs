pub mod compliance_matrix_panel;
pub mod copy;
pub mod spectrum_match_canvas;
pub mod state;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::mastering_dashboard_ui::compliance_matrix_panel::push_compliance_matrix_commands;
use crate::views::mastering_dashboard_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_BTN_CODEC_OFF, COPY_BTN_CODEC_ON, COPY_BTN_EXPORT_REPORT,
    COPY_BTN_LOAD_REF, COPY_BTN_MATCH_OFF, COPY_BTN_MATCH_ON, COPY_BTN_ONE_CLICK_MATCH,
    COPY_BTN_RUN_SCAN, COPY_SUBTITLE_MAIN, COPY_TITLE_MAIN, format_pass_rate_badge,
    format_reference_label,
};
use crate::views::mastering_dashboard_ui::spectrum_match_canvas::push_spectrum_match_commands;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens, tokens_for};

pub use copy::{ALLOWED_AUDIO_UNITS, UI_COPY_CATALOG};
pub use state::{
    COMPACT_LAYOUT_BREAKPOINT_PX, COMPLIANCE_MATRIX_MAX_PRIMITIVES, CodecClipRiskBadge,
    Draw2dContext, Draw2dRect, MASTERING_ALBUM_BUDGET_REF, MASTERING_COMBINED_MAX_PRIMITIVES,
    MASTERING_DASHBOARD_MAX_PRIMITIVES, MAX_VISIBLE_QC_ISSUE_ROWS, MIN_VIEWPORT_HEIGHT_PX,
    MIN_VIEWPORT_WIDTH_PX, MasteringDashboardLayoutMetrics, MasteringDashboardRenderStats,
    MasteringDashboardUiAction, MasteringDashboardUiState, MasteringDashboardViewportMetrics,
    PLATFORM_CARD_COUNT, PlatformComplianceCardItem, PlatformComplianceStatus, QcIssueCategory,
    QcIssueJumpItem, QcIssueSeverity, SPECTRUM_MATCH_MAX_PRIMITIVES, THIRD_OCTAVE_BAND_COUNT,
    THIRD_OCTAVE_CENTERS_HZ, apply_mastering_dashboard_action, hit_test_mastering_dashboard,
    rect_contains,
};
pub use theme_bridge::MasteringDashboardColors;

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

pub const KEY_MASTERING_DASHBOARD_ROOT: u64 = canvas_key("daw_mastering_dashboard_ui_root");
pub const KEY_MASTERING_DASHBOARD_CANVAS: u64 = canvas_key("daw_mastering_dashboard_ui_canvas");

pub struct MasteringDashboardView;

impl MasteringDashboardView {
    #[must_use]
    pub fn render_with_stats(
        ctx: &mut Draw2dContext,
        rect: Draw2dRect,
        theme: &StudioThemeTokens,
        state: &MasteringDashboardUiState,
    ) -> MasteringDashboardRenderStats {
        let start_len = ctx.len();
        let layout = MasteringDashboardLayoutMetrics::compute(rect, state.qc_issues.len());
        let colors = MasteringDashboardColors::from_tokens(theme);

        ctx.push(Draw2dCommand::RoundedRect {
            rect: layout.root_rect,
            radii: [10.0; 4],
            fill: MasteringDashboardColors::draw2d(colors.canvas_bg),
            stroke: MasteringDashboardColors::draw2d(colors.border_subtle),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        push_header_bar_commands(state, &layout, &colors, ctx);
        let drawn_bands = push_spectrum_match_commands(state, &layout, &colors, ctx);
        let drawn_issue_rows = push_compliance_matrix_commands(state, &layout, &colors, ctx);

        let used = ctx.len().saturating_sub(start_len);
        let primitive_count = if used > MASTERING_DASHBOARD_MAX_PRIMITIVES {
            ctx.truncate(start_len + MASTERING_DASHBOARD_MAX_PRIMITIVES);
            MASTERING_DASHBOARD_MAX_PRIMITIVES
        } else {
            used
        };

        MasteringDashboardRenderStats {
            primitive_count,
            drawn_bands,
            drawn_issue_rows,
        }
    }
}

fn push_header_bar_commands(
    state: &MasteringDashboardUiState,
    layout: &MasteringDashboardLayoutMetrics,
    colors: &MasteringDashboardColors,
    cmds: &mut Draw2dContext,
) {
    let header = layout.header_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: header,
        radii: [8.0; 4],
        fill: MasteringDashboardColors::draw2d(colors.panel_bg),
        stroke: MasteringDashboardColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(header.origin.x + 12.0, header.origin.y + 8.0, 260.0, 18.0),
        COPY_TITLE_MAIN,
        13.0,
        MasteringDashboardColors::draw2d(colors.text_primary),
    ));

    let subtitle_w = if layout.compact {
        (header.size.x - 160.0).max(160.0)
    } else {
        310.0
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(
            header.origin.x + 12.0,
            header.origin.y + 28.0,
            subtitle_w,
            14.0,
        ),
        if layout.compact {
            format_reference_label(state.reference_track_name.as_deref())
        } else {
            String::from(COPY_SUBTITLE_MAIN)
        },
        9.5,
        MasteringDashboardColors::draw2d(colors.text_secondary),
    ));

    let badge_w = 112.0;
    let badge_x = if layout.compact {
        header.origin.x + header.size.x - badge_w - 12.0
    } else {
        (layout.load_ref_btn.origin.x - badge_w - 10.0).max(header.origin.x + 280.0)
    };
    let badge_color = if state.album_pass_rate_percent >= 80.0 {
        colors.status_success
    } else if state.album_pass_rate_percent >= 50.0 {
        colors.status_warning
    } else {
        colors.status_error
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(badge_x, header.origin.y + 10.0, badge_w, 22.0),
        radii: [6.0; 4],
        fill: MasteringDashboardColors::draw2d(colors.card_bg),
        stroke: MasteringDashboardColors::draw2d(badge_color),
        stroke_width: 1.2,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(badge_x + 8.0, header.origin.y + 14.0, badge_w - 16.0, 14.0),
        format_pass_rate_badge(state.album_pass_rate_percent),
        9.5,
        MasteringDashboardColors::draw2d(colors.text_primary),
    ));

    push_action_button(cmds, layout.load_ref_btn, COPY_BTN_LOAD_REF, false, colors);
    push_action_button(
        cmds,
        layout.toggle_match_btn,
        if state.match_eq_enabled {
            COPY_BTN_MATCH_ON
        } else {
            COPY_BTN_MATCH_OFF
        },
        state.match_eq_enabled,
        colors,
    );
    push_action_button(
        cmds,
        layout.one_click_match_btn,
        COPY_BTN_ONE_CLICK_MATCH,
        false,
        colors,
    );
    push_action_button(
        cmds,
        layout.toggle_codec_btn,
        if state.codec_preview_enabled {
            COPY_BTN_CODEC_ON
        } else {
            COPY_BTN_CODEC_OFF
        },
        state.codec_preview_enabled,
        colors,
    );
    push_action_button(cmds, layout.run_scan_btn, COPY_BTN_RUN_SCAN, false, colors);
    push_action_button(
        cmds,
        layout.export_report_btn,
        COPY_BTN_EXPORT_REPORT,
        false,
        colors,
    );
}

fn push_action_button(
    cmds: &mut Draw2dContext,
    rect: Rect,
    label: &str,
    active: bool,
    colors: &MasteringDashboardColors,
) {
    let fill = if active {
        colors.selection_fill
    } else {
        colors.card_bg
    };
    let stroke = if active {
        colors.selection_border
    } else {
        colors.control_border
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [5.0; 4],
        fill: MasteringDashboardColors::draw2d(fill),
        stroke: MasteringDashboardColors::draw2d(stroke),
        stroke_width: if active { 1.4 } else { 1.0 },
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 6.0,
            rect.origin.y + 5.0,
            (rect.size.x - 12.0).max(20.0),
            14.0,
        ),
        label,
        9.0,
        MasteringDashboardColors::draw2d(colors.text_primary),
    ));
}

#[must_use]
pub fn build_mastering_dashboard_commands(
    state: &MasteringDashboardUiState,
    metrics: MasteringDashboardViewportMetrics,
    theme_id: DawThemeId,
) -> (Vec<Draw2dCommand>, MasteringDashboardRenderStats) {
    let logical = metrics.logical_size();
    let rect = Rect::new(0.0, 0.0, logical.x, logical.y);
    let theme = tokens_for(theme_id);
    let mut cmds = Vec::with_capacity(512);
    let stats = MasteringDashboardView::render_with_stats(&mut cmds, rect, theme, state);
    (cmds, stats)
}

#[must_use]
pub fn build_mastering_dashboard_view(
    state: &MasteringDashboardUiState,
    metrics: MasteringDashboardViewportMetrics,
    view: &mut ViewBuilder<'_>,
) -> MasteringDashboardRenderStats {
    let logical = metrics.logical_size();
    let rect = Rect::new(0.0, 0.0, logical.x, logical.y);
    let theme = tokens_for(state.theme_id);
    let colors = MasteringDashboardColors::from_tokens(theme);
    let mut cmds = Vec::with_capacity(512);
    let stats = MasteringDashboardView::render_with_stats(&mut cmds, rect, theme, state);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(rect.size.x))
        .height(Dim::px(rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_MASTERING_DASHBOARD_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_MASTERING_DASHBOARD_CANVAS,
            Some(Vec2::new(rect.size.x, rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_MASTERING_DASHBOARD_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_MASTERING_DASHBOARD_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    stats
}
