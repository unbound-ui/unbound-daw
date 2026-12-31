pub mod copy;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::score_export_preflight_hud_ui::copy::{COPY_ACC_CANVAS, COPY_ACC_ROOT};
use crate::views::score_export_preflight_hud_ui::render::{
    push_checks_commands, push_footer_commands, push_header_commands, push_part_header_commands,
    push_wireframe_commands,
};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

pub use copy::UI_COPY_CATALOG;
pub use state::{
    Draw2dContext, Draw2dRect, ExportVectorFormat, MAX_BEAM_SLOPE, MAX_STAFF_SPACE_MM,
    MAX_TEMPO_BPM, MAX_VISIBLE_PARTS, MIN_LYRIC_GAP_SP, MIN_STAFF_SPACE_MM, MIN_TEMPO_BPM,
    PageOrientation, PaperSizePreset, PartClefKind, PartHeaderVm, PreflightAuditSummary,
    PreflightCheckItem, PreflightMarginsMm, PreflightSeverity,
    SCORE_EXPORT_PREFLIGHT_HUD_MAX_PRIMITIVES, ScoreExportPreflightAction,
    ScoreExportPreflightHudState, ScorePreflightHudLayoutMetrics, ScorePreflightRenderStats,
    apply_score_export_preflight_action,
};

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

pub const KEY_SCORE_EXPORT_PREFLIGHT_ROOT: u64 = canvas_key("daw_score_export_preflight_root");
pub const KEY_SCORE_EXPORT_PREFLIGHT_CANVAS: u64 = canvas_key("daw_score_export_preflight_canvas");

pub struct ScoreExportPreflightHudView;

impl ScoreExportPreflightHudView {
    pub fn render_with_stats(
        ctx: &mut Draw2dContext,
        rect: Draw2dRect,
        theme: &StudioThemeTokens,
        state: &ScoreExportPreflightHudState,
    ) -> ScorePreflightRenderStats {
        let start_len = ctx.len();
        let layout = ScorePreflightHudLayoutMetrics::compute(rect);
        let audit = state.run_preflight_audit();

        ctx.push(Draw2dCommand::RoundedRect {
            rect: layout.root_rect,
            radii: [10.0; 4],
            fill: theme.surface.canvas.to_draw2d(),
            stroke: theme.border.subtle.to_draw2d(),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        let header_primitives = push_header_commands(state, &audit, layout.header_rect, theme, ctx);
        let part_header_primitives =
            push_part_header_commands(state, layout.part_header_rect, theme, ctx);
        let checks_primitives = push_checks_commands(&audit, layout.checks_rect, theme, ctx);
        let wireframe_primitives =
            push_wireframe_commands(state, layout.wireframe_rect, theme, ctx);
        let footer_primitives = push_footer_commands(state, &audit, layout.footer_rect, theme, ctx);

        let total_primitives = ctx.len().saturating_sub(start_len);
        debug_assert!(total_primitives <= SCORE_EXPORT_PREFLIGHT_HUD_MAX_PRIMITIVES);

        ScorePreflightRenderStats {
            header_primitives,
            part_header_primitives,
            checks_primitives,
            wireframe_primitives,
            footer_primitives,
            total_primitives,
        }
    }
}

#[must_use]
pub fn build_score_export_preflight_hud_commands(
    state: &ScoreExportPreflightHudState,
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
    let mut cmds = Vec::with_capacity(128);
    let _ = ScoreExportPreflightHudView::render_with_stats(&mut cmds, rect, theme, state);
    cmds
}

pub fn build_score_export_preflight_hud_view(
    state: &ScoreExportPreflightHudState,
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
    let mut cmds = Vec::with_capacity(128);
    let stats = ScoreExportPreflightHudView::render_with_stats(&mut cmds, rect, theme, state);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(rect.size.x))
        .height(Dim::px(rect.size.y))
        .fill_rgba(theme.surface.canvas.to_rgba_array());

    view.container(KEY_SCORE_EXPORT_PREFLIGHT_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_SCORE_EXPORT_PREFLIGHT_CANVAS,
            Some(Vec2::new(rect.size.x, rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_SCORE_EXPORT_PREFLIGHT_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(
            KEY_SCORE_EXPORT_PREFLIGHT_CANVAS,
            Role::Group,
            COPY_ACC_CANVAS,
        );
    });

    stats.total_primitives
}
