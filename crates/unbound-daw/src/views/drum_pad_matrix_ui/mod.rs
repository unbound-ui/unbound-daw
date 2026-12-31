pub mod copy;
pub mod render;
pub mod state;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

pub use copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_BADGE_MUTE_FULL, COPY_BADGE_MUTE_SHORT,
    COPY_BADGE_SOLO_FULL, COPY_BADGE_SOLO_SHORT, COPY_BANK_A, COPY_BANK_B, COPY_BANK_C,
    COPY_BANK_D, COPY_BTN_AUTO_SLICE, COPY_BTN_EXPORT_MIDI, COPY_BTN_MAP_16_PADS, COPY_CHOKE_OFF,
    COPY_PARAM_CHOKE, COPY_PARAM_DECAY, COPY_PARAM_PITCH, COPY_PARAM_ROUND_ROBIN,
    COPY_PARAM_STRIP_TITLE, COPY_PARAM_TRANSIENT, COPY_RR_CYCLE, COPY_RR_OFF, COPY_RR_PING_PONG,
    COPY_RR_RANDOM, COPY_SLICE_EMPTY_HINT, COPY_SLICE_PANEL_TITLE, COPY_STATUS_AUTO_SLICED,
    COPY_STATUS_EXPORTED_MIDI, COPY_STATUS_MAPPED_16_PADS, COPY_STATUS_READY, COPY_VIEW_TITLE,
    DEFAULT_PAD_LABELS, UI_COPY_CATALOG, format_bank_label, format_choke_badge, format_decay_ms,
    format_layer_count, format_pad_header, format_pad_triggered_status, format_pitch_semitones,
    format_selected_pad_summary, format_slice_count_summary, format_slice_marker_index,
    format_slice_moved_status, format_transient_attack,
};
pub use render::render_drum_pad_matrix;
pub use state::{
    DRUM_PAD_MATRIX_MAX_PRIMITIVES, Draw2dCommandList, Draw2dRect, DrumPadMatrixAction,
    DrumPadMatrixHitTarget, DrumPadMatrixLayoutMetrics, DrumPadMatrixViewState,
    DrumPadTileViewModel, DrumSlicePreviewViewModel, MAX_CHOKE_GROUP, MAX_SLICE_MARKERS,
    PAD_BANK_COUNT, PAD_GRID_COLS, PAD_GRID_ROWS, PADS_PER_BANK, PadBank, PadQuickParams,
    PadRoundRobinMode, QUICK_PARAM_COUNT, hit_test_drum_pad_matrix, pointer_x_to_waveform_norm,
    resolve_pointer_down_action, resolve_slice_drag_action,
};
pub use theme_bridge::DrumPadMatrixColors;

use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};

use crate::views::studio_theme::ssot::DawThemeId;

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

pub const KEY_DRUM_PAD_MATRIX_ROOT: u64 = canvas_key("daw_drum_pad_matrix_root");
pub const KEY_DRUM_PAD_MATRIX_CANVAS: u64 = canvas_key("daw_drum_pad_matrix_canvas");

pub fn build_drum_pad_matrix_view(
    state: &DrumPadMatrixViewState,
    pads: &[DrumPadTileViewModel; PADS_PER_BANK],
    slice_preview: &DrumSlicePreviewViewModel,
    theme_id: DawThemeId,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> DrumPadMatrixLayoutMetrics {
    let width = viewport_size.x.max(480.0);
    let height = viewport_size.y.max(360.0);
    let viewport = Rect::new(0.0, 0.0, width, height);
    let mut cmds = Vec::with_capacity(512);
    let metrics = render_drum_pad_matrix(state, pads, slice_preview, theme_id, viewport, &mut cmds);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(width))
        .height(Dim::px(height));

    view.container(KEY_DRUM_PAD_MATRIX_ROOT, root_desc, |panel| {
        panel.canvas_draw_list(
            KEY_DRUM_PAD_MATRIX_CANVAS,
            Some(Vec2::new(width, height)),
            cmds,
        );
        panel.declare_semantic(KEY_DRUM_PAD_MATRIX_ROOT, Role::Group, COPY_ACC_ROOT);
        panel.declare_semantic(KEY_DRUM_PAD_MATRIX_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    metrics
}
