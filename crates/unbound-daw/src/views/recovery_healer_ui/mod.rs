pub mod copy;
pub mod diff_card;
pub mod renderer;
pub mod state;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::recovery_healer_ui::copy::{COPY_ACC_CANVAS, COPY_ACC_ROOT};
use crate::views::recovery_healer_ui::renderer::{
    push_banner_commands, push_body_commands, push_footer_commands, push_tabs_commands,
};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

pub use copy::UI_COPY_CATALOG;
pub use state::{
    Draw2dContext, Draw2dRect, DriverBannerLevel, FOCUS_RING_SLOTS, RECOVERY_HEALER_MAX_PRIMITIVES,
    RecoveryHealerAction, RecoveryHealerLayoutMetrics, RecoveryHealerRenderStats,
    RecoveryHealerWizardState, RecoveryPointVm, RecoveryWizardTab, RepairDiffSummaryVm,
    apply_recovery_healer_action,
};
pub use theme_bridge::RecoveryHealerColors;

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

pub const KEY_RECOVERY_HEALER_ROOT: u64 = canvas_key("daw_recovery_healer_root");
pub const KEY_RECOVERY_HEALER_CANVAS: u64 = canvas_key("daw_recovery_healer_canvas");

pub struct RecoveryHealerView;

impl RecoveryHealerView {
    pub fn render_with_stats(
        ctx: &mut Draw2dContext,
        rect: Draw2dRect,
        theme: &StudioThemeTokens,
        state: &RecoveryHealerWizardState,
    ) -> RecoveryHealerRenderStats {
        let start_len = ctx.len();
        let layout = RecoveryHealerLayoutMetrics::compute(rect, !state.banner_dismissed);
        let colors = RecoveryHealerColors::from_tokens(theme);

        ctx.push(Draw2dCommand::RoundedRect {
            rect: layout.root_rect,
            radii: [10.0; 4],
            fill: RecoveryHealerColors::draw2d(colors.canvas_bg),
            stroke: RecoveryHealerColors::draw2d(colors.border_subtle),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        let banner_primitives = push_banner_commands(state, layout.banner_rect, &colors, ctx);
        let tabs_primitives = push_tabs_commands(state, layout.tabs_rect, &colors, ctx);
        let body_primitives = push_body_commands(state, layout.body_rect, &colors, ctx);
        let footer_primitives = push_footer_commands(state, layout.footer_rect, &colors, ctx);

        let total_primitives = ctx.len() - start_len;
        debug_assert!(total_primitives <= RECOVERY_HEALER_MAX_PRIMITIVES);

        RecoveryHealerRenderStats {
            banner_primitives,
            tabs_primitives,
            body_primitives,
            footer_primitives,
            total_primitives,
        }
    }
}

#[must_use]
pub fn build_recovery_healer_commands(
    state: &RecoveryHealerWizardState,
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
    let _ = RecoveryHealerView::render_with_stats(&mut cmds, rect, theme, state);
    cmds
}

pub fn build_recovery_healer_view(
    state: &RecoveryHealerWizardState,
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
    let colors = RecoveryHealerColors::from_tokens(theme);
    let mut cmds = Vec::with_capacity(256);
    let stats = RecoveryHealerView::render_with_stats(&mut cmds, rect, theme, state);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(rect.size.x))
        .height(Dim::px(rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_RECOVERY_HEALER_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_RECOVERY_HEALER_CANVAS,
            Some(Vec2::new(rect.size.x, rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_RECOVERY_HEALER_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_RECOVERY_HEALER_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    stats.total_primitives
}
