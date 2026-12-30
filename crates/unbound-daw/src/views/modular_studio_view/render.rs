use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::Vec2;

use crate::views::modular_macro_browser_ui::{build_modular_macro_browser_view, compute_fnv1a_64};
use crate::views::modular_patchbay_canvas_ui::{
    ModularPatchbayColors, build_modular_patchbay_view,
};
use crate::views::modular_studio_view::state::ModularStudioState;

pub const KEY_MODULAR_STUDIO_ROOT: u64 = compute_fnv1a_64(b"daw_modular_studio_joint_root");

const SPLIT_GAP_PX: f32 = 8.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ModularStudioRenderStats {
    pub patchbay_primitives: usize,
    pub browser_primitives: usize,
    pub total_primitives: usize,
}

pub fn build_modular_studio_view_with_stats(
    state: &ModularStudioState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> ModularStudioRenderStats {
    let total_w = viewport_size.x.max(1288.0);
    let total_h = viewport_size.y.max(480.0);
    let left_w =
        ((total_w - SPLIT_GAP_PX) * 0.58).clamp(640.0, (total_w - SPLIT_GAP_PX - 640.0).max(640.0));
    let right_w = (total_w - left_w - SPLIT_GAP_PX).max(640.0);

    let colors = ModularPatchbayColors::for_theme(state.theme_id);
    let root_desc = RawNodeDesc::container()
        .row()
        .width(Dim::px(total_w))
        .height(Dim::px(total_h))
        .gap(SPLIT_GAP_PX)
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    let mut patchbay_primitives = 0usize;
    let mut browser_primitives = 0usize;

    view.container(KEY_MODULAR_STUDIO_ROOT, root_desc, |row| {
        patchbay_primitives =
            build_modular_patchbay_view(&state.patchbay, Vec2::new(left_w, total_h), row);
        browser_primitives = build_modular_macro_browser_view(
            &state.macro_browser,
            Vec2::new(right_w, total_h),
            row,
        );
        row.declare_semantic(
            KEY_MODULAR_STUDIO_ROOT,
            Role::Group,
            "模块化跳线与宏映射联合工作台",
        );
    });

    ModularStudioRenderStats {
        patchbay_primitives,
        browser_primitives,
        total_primitives: patchbay_primitives.saturating_add(browser_primitives),
    }
}

pub fn build_modular_studio_view(
    state: &ModularStudioState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> usize {
    build_modular_studio_view_with_stats(state, viewport_size, view).total_primitives
}
