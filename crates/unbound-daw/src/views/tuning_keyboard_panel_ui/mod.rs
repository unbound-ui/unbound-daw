pub mod layout;
pub mod model;
pub mod render;

#[cfg(test)]
mod tests;

use unbound_app::prelude::{Dim, RawNodeDesc, Role, TextStyle};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::math::Vec2;

use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};
pub use crate::views::tuning_keyboard_panel_ui::layout::{
    PanelHitTarget, TuningKeyboardPanelLayout, compute_tuning_keyboard_panel_layout,
    hit_test_tuning_keyboard_panel,
};
pub use crate::views::tuning_keyboard_panel_ui::model::{
    ADAPTIVE_MODE_LABELS_ZH, AUDITION_TIMBRE_LABELS_ZH, COPY_ACC_PANEL_ROOT, COPY_PANEL_SUBTITLE,
    COPY_PANEL_TITLE, MAX_CUSTOM_STEPS, MAX_REFERENCE_HZ, MIN_REFERENCE_HZ,
    REFERENCE_PITCH_PRESETS_HZ, ScaleStepRow, TUNING_CATEGORY_LABELS_ZH, TuningKeyboardPanelAction,
    TuningKeyboardPanelState, TuningPresetListItem, UI_COPY_CATALOG, build_default_preset_catalog,
    build_equal_steps, build_just_5_limit_steps, build_sanfen_sunyi_steps,
    deviation_from_nearest_12tet_cents, parse_pitch_step_input, steps_for_preset_id,
};
pub use crate::views::tuning_keyboard_panel_ui::render::{
    MAX_TUNING_KEYBOARD_PANEL_COMMANDS, render_tuning_keyboard_panel,
};

const fn panel_key(name: &str) -> u64 {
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

pub const KEY_TUNING_KEYBOARD_PANEL_ROOT: u64 = panel_key("daw_tuning_keyboard_panel_root");
pub const KEY_TUNING_KEYBOARD_PANEL_HEADER: u64 = panel_key("daw_tuning_keyboard_panel_header");
pub const KEY_TUNING_KEYBOARD_PANEL_CANVAS: u64 = panel_key("daw_tuning_keyboard_panel_canvas");

pub fn build_tuning_keyboard_panel(
    state: &TuningKeyboardPanelState,
    theme_id: DawThemeId,
    width: f32,
    height: f32,
    view: &mut ViewBuilder<'_>,
) {
    let tokens = StudioThemeTokens::for_theme(theme_id);
    let panel_w = width.max(640.0);
    let panel_h = height.max(520.0);
    let canvas_w = (panel_w - 16.0).max(624.0);
    let canvas_h = (panel_h - 46.0).max(470.0);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(panel_w))
        .height(Dim::px(panel_h))
        .fill_rgba(tokens.surface.panel.to_rgba_array())
        .padding(Edges::ltrb(8.0, 6.0, 8.0, 6.0))
        .gap(6.0);

    view.container(KEY_TUNING_KEYBOARD_PANEL_ROOT, root_desc, |root| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill_rgba(tokens.surface.card.to_rgba_array())
            .padding(Edges::ltrb(10.0, 5.0, 10.0, 5.0))
            .gap(10.0);
        root.container(KEY_TUNING_KEYBOARD_PANEL_HEADER, header_desc, |header| {
            header.text(
                panel_key("daw_tuning_keyboard_panel_title"),
                COPY_PANEL_TITLE,
                TextStyle::sized(14.0),
            );
            header.text(
                panel_key("daw_tuning_keyboard_panel_subtitle"),
                COPY_PANEL_SUBTITLE,
                TextStyle::sized(11.0),
            );
        });

        let commands = render_tuning_keyboard_panel(state, tokens, canvas_w, canvas_h);
        root.canvas_draw_list(
            KEY_TUNING_KEYBOARD_PANEL_CANVAS,
            Some(Vec2::new(canvas_w, canvas_h)),
            commands,
        );
        root.declare_semantic(
            KEY_TUNING_KEYBOARD_PANEL_ROOT,
            Role::Group,
            COPY_ACC_PANEL_ROOT,
        );
    });
}
