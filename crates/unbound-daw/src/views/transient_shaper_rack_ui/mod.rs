pub mod copy;
pub mod render;
pub mod sidechain_ab_bar;
pub mod state;
pub mod theme_bridge;
pub mod transient_bands_rack;

#[cfg(test)]
mod tests;

use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};

use crate::views::studio_theme::ssot::StudioThemeTokens;
use crate::views::transient_shaper_rack_ui::copy::{COPY_ACC_CANVAS, COPY_ACC_ROOT};

pub use copy::UI_COPY_CATALOG;
pub use render::{TransientShaperRackView, build_transient_shaper_rack_commands};
pub use state::{
    ACTIVITY_MAX_DB, ACTIVITY_MIN_DB, BAND_RACK_BASE_MAX_PRIMITIVES,
    BAND_RACK_CONTROLS_MAX_PRIMITIVES, BAND_RACK_TOTAL_MAX_PRIMITIVES, CONTROL_BAR_MAX_PRIMITIVES,
    Draw2dContext, Draw2dRect, GAIN_MAX_DB, GAIN_MIN_DB, LISTEN_MODE_COUNT, MAX_SUGGESTION_CARDS,
    RackSlotSnapshot, SPECTRAL_DYNAMICS_STUDIO_COMBINED_MAX_PRIMITIVES, SmartSuggestionCardVm,
    SuggestionUndoEntry, TRANSIENT_SHAPER_RACK_MAX_PRIMITIVES, TransientBandCardVm,
    TransientShaperRackAction, TransientShaperRackController, TransientShaperRackLayout,
    TransientShaperRackRenderStats, TransientShaperRackUiState, apply_transient_shaper_action,
};
pub use theme_bridge::TransientShaperRackColors;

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

pub const KEY_TRANSIENT_SHAPER_RACK_ROOT: u64 = canvas_key("daw_transient_shaper_rack_root");
pub const KEY_TRANSIENT_SHAPER_RACK_CANVAS: u64 = canvas_key("daw_transient_shaper_rack_canvas");

pub fn build_transient_shaper_rack_view(
    state: &TransientShaperRackUiState,
    width_px: f32,
    height_px: f32,
    view: &mut ViewBuilder<'_>,
) -> TransientShaperRackRenderStats {
    let safe_w = if width_px.is_finite() {
        width_px.max(640.0)
    } else {
        1280.0
    };
    let safe_h = if height_px.is_finite() {
        height_px.max(460.0)
    } else {
        800.0
    };
    let rect = Rect::new(0.0, 0.0, safe_w, safe_h);
    let theme = StudioThemeTokens::for_theme(state.theme_id);
    let colors = TransientShaperRackColors::from_tokens(theme);
    let mut cmds = Vec::with_capacity(512);
    let stats = TransientShaperRackView::render_with_stats(&mut cmds, rect, theme, state);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(rect.size.x))
        .height(Dim::px(rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_TRANSIENT_SHAPER_RACK_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_TRANSIENT_SHAPER_RACK_CANVAS,
            Some(Vec2::new(rect.size.x, rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_TRANSIENT_SHAPER_RACK_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(
            KEY_TRANSIENT_SHAPER_RACK_CANVAS,
            Role::Group,
            COPY_ACC_CANVAS,
        );
    });

    stats
}
