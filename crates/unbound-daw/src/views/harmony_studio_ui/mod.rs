pub mod chord_pads_view;
pub mod circle_of_fifths;
pub mod copy;
pub mod state;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, TextStyle,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::math::Rect;

use crate::views::harmony_studio_ui::chord_pads_view::{
    build_chord_pads_draw_commands, build_chord_pads_panel,
};
use crate::views::harmony_studio_ui::circle_of_fifths::{
    build_circle_of_fifths_draw_commands, build_circle_of_fifths_panel,
};
use crate::views::harmony_studio_ui::copy::{
    COPY_ACC_WORKBENCH_ROOT, COPY_BTN_RESET_VOICE, COPY_BTN_TOGGLE_MODE, COPY_STATUS_READY,
    COPY_WORKBENCH_SUBTITLE, COPY_WORKBENCH_TITLE, format_common_tones_readout, format_key_badge,
    format_voice_motion_readout,
};
use crate::views::harmony_studio_ui::state::{HarmonyStudioAction, HarmonyStudioState};
use crate::views::harmony_studio_ui::theme_bridge::HarmonyStudioColors;

pub const MAX_HARMONY_STUDIO_FRAME_PRIMITIVES: usize = 740;

const fn harmony_key(name: &str) -> u64 {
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

pub const KEY_HARMONY_STUDIO_ROOT: u64 = harmony_key("daw_harmony_studio_root");
pub const KEY_HARMONY_STUDIO_HEADER: u64 = harmony_key("daw_harmony_studio_header");
pub const KEY_HARMONY_STUDIO_BODY: u64 = harmony_key("daw_harmony_studio_body");
pub const KEY_HARMONY_STUDIO_FOOTER: u64 = harmony_key("daw_harmony_studio_footer");
pub const KEY_HARMONY_TOGGLE_MODE_BTN: u64 = harmony_key("daw_harmony_toggle_mode_btn");
pub const KEY_HARMONY_RESET_VOICE_BTN: u64 = harmony_key("daw_harmony_reset_voice_btn");

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HarmonyStudioViewportMetrics {
    pub width: f32,
    pub height: f32,
    pub pads_width: f32,
    pub circle_width: f32,
    pub content_height: f32,
}

impl HarmonyStudioViewportMetrics {
    pub fn from_viewport(width: f32, height: f32) -> Self {
        let w = width.max(760.0);
        let h = height.max(520.0);
        let inner_w = (w - 36.0).max(700.0);
        let pads_width = (inner_w * 0.58).max(380.0);
        let circle_width = (inner_w - pads_width - 12.0).max(310.0);
        let content_height = (h - 118.0).max(380.0);
        Self {
            width: w,
            height: h,
            pads_width,
            circle_width,
            content_height,
        }
    }
}

pub fn count_harmony_studio_frame_primitives(
    state: &HarmonyStudioState,
    width: f32,
    height: f32,
) -> usize {
    let metrics = HarmonyStudioViewportMetrics::from_viewport(width, height);
    let canvas_h = (metrics.content_height - 32.0).max(300.0);
    let pads_count = build_chord_pads_draw_commands(state, metrics.pads_width, canvas_h).len();
    let circle_count =
        build_circle_of_fifths_draw_commands(state, metrics.circle_width, canvas_h).len();
    pads_count + circle_count
}

pub fn build_harmony_studio_view(
    state: &HarmonyStudioState,
    width: f32,
    height: f32,
    view: &mut ViewBuilder<'_>,
) {
    let metrics = HarmonyStudioViewportMetrics::from_viewport(width, height);
    let colors = HarmonyStudioColors::for_theme(state.theme_id);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.width))
        .height(Dim::px(metrics.height))
        .fill_rgba(colors.panel_bg.to_rgba_array())
        .padding(Edges::ltrb(12.0, 10.0, 12.0, 10.0))
        .gap(10.0);

    view.container(KEY_HARMONY_STUDIO_ROOT, root_desc, |root| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill_rgba(colors.card_bg.to_rgba_array())
            .padding(Edges::ltrb(12.0, 8.0, 12.0, 8.0))
            .gap(10.0);

        root.container(KEY_HARMONY_STUDIO_HEADER, header_desc, |header| {
            header.text(
                harmony_key("daw_harmony_title"),
                COPY_WORKBENCH_TITLE,
                TextStyle::sized(16.0),
            );
            header.text(
                harmony_key("daw_harmony_subtitle"),
                COPY_WORKBENCH_SUBTITLE,
                TextStyle::sized(11.5),
            );
            header.badge(
                harmony_key("daw_harmony_key_badge"),
                BadgeDesc::label(format_key_badge(
                    state.key.tonic.symbol_flat_friendly(),
                    state.key.mode.label_zh(),
                )),
            );
            header.badge(
                harmony_key("daw_harmony_motion_badge"),
                BadgeDesc::label(format_voice_motion_readout(
                    state.last_voice_leading.total_semitone_distance,
                )),
            );
            header.badge(
                harmony_key("daw_harmony_common_badge"),
                BadgeDesc::label(format_common_tones_readout(
                    state.last_voice_leading.common_tones,
                )),
            );

            let mode_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_TOGGLE_MODE)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_BTN_TOGGLE_MODE);
            header.button_action(
                KEY_HARMONY_TOGGLE_MODE_BTN,
                mode_btn,
                HarmonyStudioAction::ToggleKeyMode,
            );

            let reset_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_RESET_VOICE)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_BTN_RESET_VOICE);
            header.button_action(
                KEY_HARMONY_RESET_VOICE_BTN,
                reset_btn,
                HarmonyStudioAction::ResetVoiceLeading,
            );
        });

        let body_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .flex_grow(1.0)
            .gap(12.0);

        root.container(KEY_HARMONY_STUDIO_BODY, body_desc, |body| {
            build_chord_pads_panel(state, metrics.pads_width, metrics.content_height, body);
            build_circle_of_fifths_panel(state, metrics.circle_width, metrics.content_height, body);
        });

        let footer_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill_rgba(colors.card_bg.to_rgba_array())
            .padding(Edges::ltrb(12.0, 6.0, 12.0, 6.0))
            .gap(12.0);

        root.container(KEY_HARMONY_STUDIO_FOOTER, footer_desc, |footer| {
            footer.text(
                harmony_key("daw_harmony_footer_hint"),
                COPY_STATUS_READY,
                TextStyle::sized(11.0),
            );
            footer.badge(
                harmony_key("daw_harmony_theme_badge"),
                BadgeDesc::label(state.theme_id.display_name()),
            );
        });

        root.declare_semantic(
            KEY_HARMONY_STUDIO_ROOT,
            Role::Group,
            COPY_ACC_WORKBENCH_ROOT,
        );
    });
}
