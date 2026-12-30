use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::Vec2;

use crate::views::acoustic_room_floorplan_ui::{
    AcousticFloorplanColors, build_acoustic_room_floorplan_view,
};
use crate::views::reverb_decay_console_ui::{build_reverb_decay_console_view, compute_fnv1a_64};
use crate::views::spatial_reverb_studio_view::state::SpatialReverbStudioState;
use crate::views::studio_theme::ssot::tokens_for;

pub const KEY_SPATIAL_REVERB_STUDIO_ROOT: u64 =
    compute_fnv1a_64(b"daw_spatial_reverb_studio_joint_root");

const SPLIT_GAP_PX: f32 = 8.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SpatialReverbStudioRenderStats {
    pub floorplan_primitives: usize,
    pub decay_console_primitives: usize,
    pub total_primitives: usize,
}

pub fn build_spatial_reverb_studio_view_with_stats(
    state: &SpatialReverbStudioState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> SpatialReverbStudioRenderStats {
    let total_w = viewport_size.x.max(1288.0);
    let total_h = viewport_size.y.max(480.0);
    let left_w =
        ((total_w - SPLIT_GAP_PX) * 0.55).clamp(640.0, (total_w - SPLIT_GAP_PX - 640.0).max(640.0));
    let right_w = (total_w - left_w - SPLIT_GAP_PX).max(640.0);

    let theme = tokens_for(state.theme_id);
    let colors = AcousticFloorplanColors::from_tokens(theme);
    let root_desc = RawNodeDesc::container()
        .row()
        .width(Dim::px(total_w))
        .height(Dim::px(total_h))
        .gap(SPLIT_GAP_PX)
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    let mut floorplan_primitives = 0usize;
    let mut decay_console_primitives = 0usize;

    view.container(KEY_SPATIAL_REVERB_STUDIO_ROOT, root_desc, |row| {
        let fp_stats =
            build_acoustic_room_floorplan_view(theme, &state.floorplan, left_w, total_h, row);
        floorplan_primitives = fp_stats.total_primitives;
        decay_console_primitives =
            build_reverb_decay_console_view(&state.decay_console, Vec2::new(right_w, total_h), row);
        row.declare_semantic(
            KEY_SPATIAL_REVERB_STUDIO_ROOT,
            Role::Group,
            "空间混响与声学房间设计联合工作室",
        );
    });

    SpatialReverbStudioRenderStats {
        floorplan_primitives,
        decay_console_primitives,
        total_primitives: floorplan_primitives.saturating_add(decay_console_primitives),
    }
}

pub fn build_spatial_reverb_studio_view(
    state: &SpatialReverbStudioState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> usize {
    build_spatial_reverb_studio_view_with_stats(state, viewport_size, view).total_primitives
}
