use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::Vec2;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::spectral_eq_resonance_ui::copy::{COPY_ACC_CANVAS, COPY_ACC_ROOT};
use crate::views::spectral_eq_resonance_ui::eq_resonance_overlay::push_eq_resonance_overlay_commands;
use crate::views::spectral_eq_resonance_ui::spectrum_canvas::push_spectrum_canvas_commands;
use crate::views::spectral_eq_resonance_ui::state::{
    SPECTRAL_EQ_RESONANCE_MAX_PRIMITIVES, SpectralEqResonanceLayout,
    SpectralEqResonanceRenderStats, SpectralEqResonanceUiState,
};
use crate::views::spectral_eq_resonance_ui::theme_bridge::SpectralEqResonanceTheme;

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

pub const KEY_SPECTRAL_EQ_RESONANCE_ROOT: u64 = canvas_key("daw_spectral_eq_resonance_root");
pub const KEY_SPECTRAL_EQ_RESONANCE_CANVAS: u64 = canvas_key("daw_spectral_eq_resonance_canvas");

#[must_use]
pub fn build_spectral_eq_resonance_commands_with_stats(
    state: &SpectralEqResonanceUiState,
    width_px: f32,
    height_px: f32,
) -> (Vec<Draw2dCommand>, SpectralEqResonanceRenderStats) {
    let layout = SpectralEqResonanceLayout::compute(width_px, height_px);
    let theme = SpectralEqResonanceTheme::from_theme(state.theme_id);
    let mut cmds = Vec::with_capacity(800);

    let spec_start = cmds.len();
    push_spectrum_canvas_commands(&mut cmds, state, &layout, &theme);
    let spectrum_primitives = cmds.len().saturating_sub(spec_start);

    let overlay_start = cmds.len();
    push_eq_resonance_overlay_commands(&mut cmds, state, &layout, &theme);
    let overlay_primitives = cmds.len().saturating_sub(overlay_start);

    cmds.truncate(SPECTRAL_EQ_RESONANCE_MAX_PRIMITIVES);
    let total_primitives = cmds.len();
    let clamped_spectrum = spectrum_primitives.min(total_primitives);
    let clamped_overlay = total_primitives.saturating_sub(clamped_spectrum);

    (
        cmds,
        SpectralEqResonanceRenderStats {
            total_primitives,
            spectrum_primitives: clamped_spectrum,
            overlay_primitives: clamped_overlay.min(overlay_primitives),
        },
    )
}

pub fn build_spectral_eq_resonance_view(
    state: &SpectralEqResonanceUiState,
    width_px: f32,
    height_px: f32,
    view: &mut ViewBuilder<'_>,
) -> SpectralEqResonanceRenderStats {
    let layout = SpectralEqResonanceLayout::compute(width_px, height_px);
    let theme = SpectralEqResonanceTheme::from_theme(state.theme_id);
    let (cmds, stats) = build_spectral_eq_resonance_commands_with_stats(state, width_px, height_px);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_rect.size.x))
        .height(Dim::px(layout.root_rect.size.y))
        .fill_rgba(theme.canvas_bg.to_rgba_array());

    view.container(KEY_SPECTRAL_EQ_RESONANCE_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_SPECTRAL_EQ_RESONANCE_CANVAS,
            Some(Vec2::new(layout.root_rect.size.x, layout.root_rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_SPECTRAL_EQ_RESONANCE_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(
            KEY_SPECTRAL_EQ_RESONANCE_CANVAS,
            Role::Group,
            COPY_ACC_CANVAS,
        );
    });

    stats
}
