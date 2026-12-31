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

use crate::views::ai_assist_ab_preview_ui::copy::{COPY_ACC_CANVAS, COPY_ACC_ROOT};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

pub use copy::UI_COPY_CATALOG;
pub use layout::{AiAssistAbLayout, MIN_VIEWPORT_HEIGHT, MIN_VIEWPORT_WIDTH};
pub use model::{
    AB_SWITCH_BAR_BUDGET, ACTION_BAR_BUDGET, AiAssistAbRenderStats, COMBINED_UI_BUDGET_CEILING,
    COMBINED_W4_BUDGET_ALLOCATION, DIFF_TABLE_BUDGET, MAX_VISIBLE_DIFF_ROWS,
    MAX_VISIBLE_SNAPSHOT_NODES, MIX_AB_ROLLBACK_UI_PRIMITIVE_BUDGET, MixAbActionOutcome,
    MixAbDiffEntry, MixAbHitTarget, MixAbRollbackEvent, MixAbRollbackViewModel, MixAbSlotDisplay,
    MixRollbackEntry, TIMELINE_BUDGET, sample_demo_view_model,
};
pub use render::render_panel_commands;
pub use theme_bridge::AiAssistAbColors;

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

pub const KEY_AI_ASSIST_AB_ROOT: u64 = canvas_key("daw_ai_assist_ab_preview_root");
pub const KEY_AI_ASSIST_AB_CANVAS: u64 = canvas_key("daw_ai_assist_ab_preview_canvas");

#[must_use]
pub fn build_ai_assist_ab_preview_commands(
    vm: &MixAbRollbackViewModel,
    theme_id: DawThemeId,
    viewport_w: f32,
    viewport_h: f32,
) -> (Vec<Draw2dCommand>, AiAssistAbRenderStats) {
    let rect = Rect::new(
        0.0,
        0.0,
        viewport_w.max(MIN_VIEWPORT_WIDTH),
        viewport_h.max(MIN_VIEWPORT_HEIGHT),
    );
    let theme = StudioThemeTokens::for_theme(theme_id);
    let mut cmds = Vec::with_capacity(256);
    let stats = render_panel_commands(vm, theme, rect, &mut cmds);
    (cmds, stats)
}

#[must_use]
pub fn render_mix_ab_rollback_panel(
    vm: &MixAbRollbackViewModel,
    theme_id: DawThemeId,
    viewport_w: f32,
    viewport_h: f32,
) -> usize {
    let (_, stats) = build_ai_assist_ab_preview_commands(vm, theme_id, viewport_w, viewport_h);
    stats.total_primitives
}

pub fn build_ai_assist_ab_preview_view(
    vm: &MixAbRollbackViewModel,
    theme_id: DawThemeId,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> usize {
    let rect = Rect::new(
        0.0,
        0.0,
        viewport_size.x.max(MIN_VIEWPORT_WIDTH),
        viewport_size.y.max(MIN_VIEWPORT_HEIGHT),
    );
    let theme = StudioThemeTokens::for_theme(theme_id);
    let colors = AiAssistAbColors::from_tokens(theme);
    let mut cmds = Vec::with_capacity(256);
    let stats = render_panel_commands(vm, theme, rect, &mut cmds);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(rect.size.x))
        .height(Dim::px(rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_AI_ASSIST_AB_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_AI_ASSIST_AB_CANVAS,
            Some(Vec2::new(rect.size.x, rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_AI_ASSIST_AB_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_AI_ASSIST_AB_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    stats.total_primitives
}
