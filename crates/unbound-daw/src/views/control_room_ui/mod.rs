pub mod big_knob;
pub mod copy;
pub mod k_meter_view;
pub mod layout;
pub mod monitor_matrix;
pub mod theme_bridge;
pub mod view_model;

#[cfg(test)]
mod tests;

use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, TextStyle,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::math::Rect;

use crate::views::control_room_ui::big_knob::{build_big_knob_draw_commands, build_big_knob_panel};
use crate::views::control_room_ui::copy::{
    COPY_ACC_ROOT, COPY_BTN_CLEAR_CLIP, COPY_BTN_RESET_REF, COPY_PANEL_SUBTITLE, COPY_PANEL_TITLE,
    COPY_STATUS_BYPASS_SAFE,
};
use crate::views::control_room_ui::k_meter_view::{
    build_k_meter_draw_commands, build_k_meter_panel,
};
use crate::views::control_room_ui::layout::{ControlRoomLayoutMode, ControlRoomViewportMetrics};
use crate::views::control_room_ui::monitor_matrix::{
    build_monitor_matrix_draw_commands, build_monitor_matrix_panel,
};
use crate::views::control_room_ui::theme_bridge::ControlRoomColors;
use crate::views::control_room_ui::view_model::{ControlRoomAction, ControlRoomViewState};

pub const MAX_CONTROL_ROOM_FRAME_PRIMITIVES: usize = 1200;

const fn cr_key(name: &str) -> u64 {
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

pub const KEY_CONTROL_ROOM_ROOT: u64 = cr_key("daw_control_room_root");
pub const KEY_CONTROL_ROOM_HEADER: u64 = cr_key("daw_control_room_header");
pub const KEY_CONTROL_ROOM_BODY: u64 = cr_key("daw_control_room_body");
pub const KEY_CONTROL_ROOM_FOOTER: u64 = cr_key("daw_control_room_footer");
pub const KEY_CONTROL_ROOM_RESET_REF_BTN: u64 = cr_key("daw_control_room_reset_ref_btn");
pub const KEY_CONTROL_ROOM_CLEAR_CLIP_BTN: u64 = cr_key("daw_control_room_clear_clip_btn");

pub fn count_control_room_frame_primitives(
    state: &ControlRoomViewState,
    width: f32,
    height: f32,
) -> usize {
    let metrics = ControlRoomViewportMetrics::from_viewport(width, height);
    let knob_h = (metrics.top_row_height - 28.0).max(190.0);
    let matrix_h = (metrics.bottom_row_height - 28.0).max(270.0);
    let meter_h = (metrics.top_row_height - 28.0).max(210.0);

    let knob_count = build_big_knob_draw_commands(state, metrics.knob_width, knob_h).len();
    let matrix_count =
        build_monitor_matrix_draw_commands(state, metrics.matrix_width, matrix_h).len();
    let meter_count = build_k_meter_draw_commands(state, metrics.meter_width, meter_h).len();
    knob_count + matrix_count + meter_count
}

pub fn build_control_room_view(
    state: &ControlRoomViewState,
    width: f32,
    height: f32,
    view: &mut ViewBuilder<'_>,
) {
    let metrics = ControlRoomViewportMetrics::from_viewport(width, height);
    let colors = ControlRoomColors::for_theme(state.theme_id);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.width))
        .height(Dim::px(metrics.height))
        .fill_rgba(colors.panel_bg.to_rgba_array())
        .padding(Edges::ltrb(12.0, 10.0, 12.0, 10.0))
        .gap(8.0);

    view.container(KEY_CONTROL_ROOM_ROOT, root_desc, |root| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill_rgba(colors.card_bg.to_rgba_array())
            .padding(Edges::ltrb(12.0, 7.0, 12.0, 7.0))
            .gap(10.0);

        root.container(KEY_CONTROL_ROOM_HEADER, header_desc, |header| {
            header.text(
                cr_key("daw_cr_title"),
                COPY_PANEL_TITLE,
                TextStyle::sized(15.5),
            );
            header.badge(
                cr_key("daw_cr_slot_badge"),
                BadgeDesc::label(state.active_slot.label_zh()),
            );
            header.badge(
                cr_key("daw_cr_k_scale_badge"),
                BadgeDesc::label(state.k_scale.label_zh()),
            );
            header.badge(
                cr_key("daw_cr_channel_badge"),
                BadgeDesc::label(state.channel_check.label_zh()),
            );
            header.badge(
                cr_key("daw_cr_band_badge"),
                BadgeDesc::label(state.band_solo.label_zh()),
            );

            let reset_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_RESET_REF)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_BTN_RESET_REF);
            header.button_action(
                KEY_CONTROL_ROOM_RESET_REF_BTN,
                reset_btn,
                ControlRoomAction::ResetMasterReference,
            );

            let clear_clip_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_CLEAR_CLIP)
                .with_variant(if state.meter.any_clip() {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name(COPY_BTN_CLEAR_CLIP);
            header.button_action(
                KEY_CONTROL_ROOM_CLEAR_CLIP_BTN,
                clear_clip_btn,
                ControlRoomAction::ClearClipIndicators,
            );
        });

        match metrics.mode {
            ControlRoomLayoutMode::ThreeColumn => {
                let body_desc = RawNodeDesc::container()
                    .row()
                    .width(Dim::percent(100.0))
                    .flex_grow(1.0)
                    .gap(10.0);
                root.container(KEY_CONTROL_ROOM_BODY, body_desc, |body| {
                    build_big_knob_panel(state, metrics.knob_width, metrics.content_height, body);
                    build_monitor_matrix_panel(
                        state,
                        metrics.matrix_width,
                        metrics.content_height,
                        body,
                    );
                    build_k_meter_panel(state, metrics.meter_width, metrics.content_height, body);
                });
            }
            ControlRoomLayoutMode::CompactTwoRow => {
                let body_desc = RawNodeDesc::container()
                    .column()
                    .width(Dim::percent(100.0))
                    .flex_grow(1.0)
                    .gap(10.0);
                root.container(KEY_CONTROL_ROOM_BODY, body_desc, |body| {
                    let top_row_desc = RawNodeDesc::container()
                        .row()
                        .width(Dim::percent(100.0))
                        .gap(10.0);
                    body.container(cr_key("daw_cr_compact_top"), top_row_desc, |top| {
                        build_big_knob_panel(
                            state,
                            metrics.knob_width,
                            metrics.top_row_height,
                            top,
                        );
                        build_k_meter_panel(
                            state,
                            metrics.meter_width,
                            metrics.top_row_height,
                            top,
                        );
                    });
                    build_monitor_matrix_panel(
                        state,
                        metrics.matrix_width,
                        metrics.bottom_row_height,
                        body,
                    );
                });
            }
        }

        let footer_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill_rgba(colors.card_bg.to_rgba_array())
            .padding(Edges::ltrb(12.0, 5.0, 12.0, 5.0))
            .gap(12.0);
        root.container(KEY_CONTROL_ROOM_FOOTER, footer_desc, |footer| {
            footer.text(
                cr_key("daw_cr_subtitle"),
                COPY_PANEL_SUBTITLE,
                TextStyle::sized(11.0),
            );
            footer.badge(
                cr_key("daw_cr_bypass_badge"),
                BadgeDesc::label(COPY_STATUS_BYPASS_SAFE),
            );
        });

        root.declare_semantic(KEY_CONTROL_ROOM_ROOT, Role::Group, COPY_ACC_ROOT);
    });
}
