pub mod copy;
pub mod cue_fader_strip;
pub mod head_stage_viz;
pub mod layout;
pub mod speaker_curve_viz;
pub mod theme_bridge;
pub mod view_model;

#[cfg(test)]
mod tests;

use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, TextStyle,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::math::Rect;

use crate::views::headphone_cue_ui::copy::{
    COPY_ACC_PANEL_ROOT, COPY_CROSSFEED_BYPASSED, COPY_CROSSFEED_ENABLED, COPY_CROSSFEED_TOGGLE,
    COPY_CUE_TALKBACK_LIVE, COPY_FOOTER_HINT, COPY_PANEL_SUBTITLE, COPY_PANEL_TITLE,
    COPY_SIM_BYPASSED, COPY_SIM_ENABLED, COPY_SIM_TOGGLE,
};
use crate::views::headphone_cue_ui::cue_fader_strip::{
    build_cue_matrix_draw_commands, build_cue_matrix_panel,
};
use crate::views::headphone_cue_ui::head_stage_viz::{
    build_head_stage_draw_commands, build_head_stage_panel,
};
use crate::views::headphone_cue_ui::layout::HeadphoneCueViewportMetrics;
use crate::views::headphone_cue_ui::speaker_curve_viz::{
    build_speaker_curve_draw_commands, build_speaker_curve_panel,
};
use crate::views::headphone_cue_ui::theme_bridge::HeadphoneCueColors;
use crate::views::headphone_cue_ui::view_model::{HeadphoneCueAction, HeadphoneCueState};

pub const MAX_HEADPHONE_CUE_FRAME_PRIMITIVES: usize = 1150;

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

pub const KEY_HEADPHONE_CUE_ROOT: u64 = panel_key("daw_headphone_cue_root");
pub const KEY_HEADPHONE_CUE_HEADER: u64 = panel_key("daw_headphone_cue_header");
pub const KEY_HEADPHONE_CUE_BODY: u64 = panel_key("daw_headphone_cue_body");
pub const KEY_HEADPHONE_CUE_RIGHT_COL: u64 = panel_key("daw_headphone_cue_right_col");
pub const KEY_HEADPHONE_CUE_FOOTER: u64 = panel_key("daw_headphone_cue_footer");
pub const KEY_HEADPHONE_TOGGLE_CROSSFEED_BTN: u64 = panel_key("daw_headphone_toggle_crossfeed_btn");
pub const KEY_HEADPHONE_TOGGLE_SIM_BTN: u64 = panel_key("daw_headphone_toggle_sim_btn");

#[must_use]
pub fn count_headphone_cue_frame_primitives(
    state: &HeadphoneCueState,
    width: f32,
    height: f32,
) -> usize {
    let metrics = HeadphoneCueViewportMetrics::from_viewport(width, height);
    let cue_cmds = build_cue_matrix_draw_commands(
        state,
        metrics.cue_matrix_width,
        (metrics.content_height - 30.0).max(320.0),
    );
    let stage_cmds = build_head_stage_draw_commands(
        state,
        metrics.right_column_width,
        (metrics.head_stage_height - 28.0).max(142.0),
    );
    let curve_cmds = build_speaker_curve_draw_commands(
        state,
        metrics.right_column_width,
        (metrics.speaker_curve_height - 28.0).max(162.0),
    );
    cue_cmds.len() + stage_cmds.len() + curve_cmds.len()
}

pub fn build_headphone_cue_panel(
    state: &HeadphoneCueState,
    width: f32,
    height: f32,
    view: &mut ViewBuilder<'_>,
) {
    let metrics = HeadphoneCueViewportMetrics::from_viewport(width, height);
    let colors = HeadphoneCueColors::for_theme(state.theme_id);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.width))
        .height(Dim::px(metrics.height))
        .fill_rgba(colors.panel_bg.to_rgba_array())
        .padding(Edges::ltrb(12.0, 10.0, 12.0, 10.0))
        .gap(10.0);

    view.container(KEY_HEADPHONE_CUE_ROOT, root_desc, |root| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill_rgba(colors.card_bg.to_rgba_array())
            .padding(Edges::ltrb(12.0, 8.0, 12.0, 8.0))
            .gap(10.0);

        root.container(KEY_HEADPHONE_CUE_HEADER, header_desc, |header| {
            header.text(
                panel_key("daw_headphone_cue_title"),
                COPY_PANEL_TITLE,
                TextStyle::sized(15.5),
            );
            header.text(
                panel_key("daw_headphone_cue_subtitle"),
                COPY_PANEL_SUBTITLE,
                TextStyle::sized(11.0),
            );
            header.badge(
                panel_key("daw_headphone_cue_active_badge"),
                BadgeDesc::label(format!("活跃返听 {} 路", state.active_cue_count())),
            );
            header.badge(
                panel_key("daw_headphone_cue_cf_badge"),
                BadgeDesc::label(if state.crossfeed.enabled {
                    COPY_CROSSFEED_ENABLED
                } else {
                    COPY_CROSSFEED_BYPASSED
                }),
            );
            header.badge(
                panel_key("daw_headphone_cue_sim_badge"),
                BadgeDesc::label(if state.monitor_sim_enabled {
                    format!(
                        "{} · {}",
                        COPY_SIM_ENABLED,
                        state.monitor_sim_mode.label_zh()
                    )
                } else {
                    COPY_SIM_BYPASSED.to_string()
                }),
            );
            if state.global_talkback_live {
                header.badge(
                    panel_key("daw_headphone_cue_tb_live_badge"),
                    BadgeDesc::label(COPY_CUE_TALKBACK_LIVE),
                );
            }

            let cf_btn = ButtonDesc::new(Rect::ZERO, COPY_CROSSFEED_TOGGLE)
                .with_variant(if state.crossfeed.enabled {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name(COPY_CROSSFEED_TOGGLE);
            header.button_action(
                KEY_HEADPHONE_TOGGLE_CROSSFEED_BTN,
                cf_btn,
                HeadphoneCueAction::ToggleCrossfeedEnabled,
            );

            let sim_btn = ButtonDesc::new(Rect::ZERO, COPY_SIM_TOGGLE)
                .with_variant(if state.monitor_sim_enabled {
                    ButtonVariant::Secondary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name(COPY_SIM_TOGGLE);
            header.button_action(
                KEY_HEADPHONE_TOGGLE_SIM_BTN,
                sim_btn,
                HeadphoneCueAction::ToggleMonitorSimEnabled,
            );
        });

        let body_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .flex_grow(1.0)
            .gap(12.0);

        root.container(KEY_HEADPHONE_CUE_BODY, body_desc, |body| {
            build_cue_matrix_panel(
                state,
                metrics.cue_matrix_width,
                metrics.content_height,
                body,
            );

            let right_col_desc = RawNodeDesc::container()
                .column()
                .width(Dim::px(metrics.right_column_width))
                .height(Dim::px(metrics.content_height))
                .gap(10.0);

            body.container(KEY_HEADPHONE_CUE_RIGHT_COL, right_col_desc, |right| {
                build_head_stage_panel(
                    state,
                    metrics.right_column_width,
                    metrics.head_stage_height,
                    right,
                );
                build_speaker_curve_panel(
                    state,
                    metrics.right_column_width,
                    metrics.speaker_curve_height,
                    right,
                );
            });
        });

        let footer_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill_rgba(colors.card_bg.to_rgba_array())
            .padding(Edges::ltrb(12.0, 6.0, 12.0, 6.0))
            .gap(12.0);

        root.container(KEY_HEADPHONE_CUE_FOOTER, footer_desc, |footer| {
            footer.text(
                panel_key("daw_headphone_cue_footer_hint"),
                COPY_FOOTER_HINT,
                TextStyle::sized(11.0),
            );
            footer.badge(
                panel_key("daw_headphone_cue_theme_badge"),
                BadgeDesc::label(state.theme_id.display_name()),
            );
        });

        root.declare_semantic(KEY_HEADPHONE_CUE_ROOT, Role::Group, COPY_ACC_PANEL_ROOT);
    });
}
