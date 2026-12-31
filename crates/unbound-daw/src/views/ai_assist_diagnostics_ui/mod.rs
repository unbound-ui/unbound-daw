pub mod copy;
pub mod layout;
pub mod model;
pub mod render;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::ai_assist_diagnostics_ui::copy::{COPY_ACC_CANVAS, COPY_ACC_ROOT};
use crate::views::ai_assist_diagnostics_ui::render::render_console_commands;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

pub use copy::UI_COPY_CATALOG;
pub use layout::AiAssistLayoutMetrics;
pub use model::{
    AiAssistRenderStats, CARD_LIST_MAX_PRIMITIVES, EVIDENCE_MAX_PRIMITIVES, FOOTER_MAX_PRIMITIVES,
    HEADER_MAX_PRIMITIVES, MAX_VISIBLE_CARDS, MIX_ADVISOR_UI_PRIMITIVE_BUDGET,
    MixAdvisorConsoleEvent, MixAdvisorConsoleViewModel, MixAdvisorFindingRow,
    ParameterDeltaPreview, SEVERITY_MASK_ALL, SEVERITY_MASK_CRITICAL, SEVERITY_MASK_INFO,
    SEVERITY_MASK_WARN, apply_console_event, sample_console_view_model,
};
pub use theme_bridge::AiAssistDiagnosticsColors;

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

pub const KEY_AI_ASSIST_DIAG_ROOT: u64 = canvas_key("daw_ai_assist_diagnostics_root");
pub const KEY_AI_ASSIST_DIAG_CANVAS: u64 = canvas_key("daw_ai_assist_diagnostics_canvas");

pub struct AiAssistDiagnosticsView;

impl AiAssistDiagnosticsView {
    pub fn render_with_stats(
        cmds: &mut Vec<Draw2dCommand>,
        rect: Rect,
        theme: &StudioThemeTokens,
        vm: &MixAdvisorConsoleViewModel,
    ) -> AiAssistRenderStats {
        let colors = AiAssistDiagnosticsColors::from_tokens(theme);
        render_console_commands(vm, rect, &colors, cmds)
    }
}

#[must_use]
pub fn build_ai_assist_diagnostics_commands(
    vm: &MixAdvisorConsoleViewModel,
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
    let mut cmds = Vec::with_capacity(256);
    let _ = AiAssistDiagnosticsView::render_with_stats(&mut cmds, rect, theme, vm);
    cmds
}

pub fn build_ai_assist_diagnostics_view(
    vm: &MixAdvisorConsoleViewModel,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> usize {
    let rect = Rect::new(
        0.0,
        0.0,
        viewport_size.x.max(640.0),
        viewport_size.y.max(480.0),
    );
    let theme = StudioThemeTokens::for_theme(vm.theme_id);
    let colors = AiAssistDiagnosticsColors::from_tokens(theme);
    let mut cmds = Vec::with_capacity(256);
    let stats = render_console_commands(vm, rect, &colors, &mut cmds);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(rect.size.x))
        .height(Dim::px(rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_AI_ASSIST_DIAG_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_AI_ASSIST_DIAG_CANVAS,
            Some(Vec2::new(rect.size.x, rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_AI_ASSIST_DIAG_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_AI_ASSIST_DIAG_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    stats.total_primitives
}
