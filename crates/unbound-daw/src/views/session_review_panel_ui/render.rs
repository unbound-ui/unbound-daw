use unbound_app::prelude::{BadgeDesc, Dim, RawNodeDesc, Role, TextStyle};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::math::Vec2;

use crate::views::session_review_panel_ui::abc_audition_bar::build_abc_audition_bar_commands;
use crate::views::session_review_panel_ui::annotation_list::build_annotation_list_commands;
use crate::views::session_review_panel_ui::copy::{
    COPY_ACC_ANNOTATION_LIST, COPY_ACC_AUDITION_BAR, COPY_ACC_PROGRESS_BAR, COPY_ACC_ROOT,
    COPY_FOOTER_HINT, COPY_PANEL_SUBTITLE, COPY_PANEL_TITLE, format_progress_counts,
};
use crate::views::session_review_panel_ui::progress_summary::build_progress_summary_commands;
use crate::views::session_review_panel_ui::state::{
    SessionReviewPanelState, SessionReviewRenderStats,
};
use crate::views::session_review_panel_ui::theme_bridge::SessionReviewColors;

const fn ui_hash(name: &str) -> u64 {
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

const KEY_ROOT: u64 = ui_hash("daw_session_review_panel_root");
const KEY_HEADER: u64 = ui_hash("daw_session_review_panel_header");
const KEY_AUDITION: u64 = ui_hash("daw_session_review_audition_canvas");
const KEY_ANNOTATIONS: u64 = ui_hash("daw_session_review_annotations_canvas");
const KEY_SUMMARY: u64 = ui_hash("daw_session_review_summary_canvas");
const KEY_FOOTER: u64 = ui_hash("daw_session_review_panel_footer");

#[must_use]
pub fn count_session_review_primitives(
    state: &SessionReviewPanelState,
    width_px: f32,
    height_px: f32,
) -> SessionReviewRenderStats {
    let w = width_px.max(520.0);
    let h = height_px.max(560.0);
    let inner_w = (w - 20.0).max(500.0);
    let audition_h = 116.0;
    let summary_h = 64.0;
    let list_h = (h - 96.0 - audition_h - summary_h - 24.0).max(260.0);

    let audition_bar_primitives = build_abc_audition_bar_commands(state, inner_w, audition_h).len();
    let annotation_list_primitives = build_annotation_list_commands(state, inner_w, list_h).len();
    let summary_primitives = build_progress_summary_commands(state, inner_w, summary_h).len();

    SessionReviewRenderStats {
        total_primitives: audition_bar_primitives + annotation_list_primitives + summary_primitives,
        audition_bar_primitives,
        annotation_list_primitives,
        summary_primitives,
    }
}

pub fn build_session_review_panel(
    state: &SessionReviewPanelState,
    width_px: f32,
    height_px: f32,
    view: &mut ViewBuilder<'_>,
) -> SessionReviewRenderStats {
    let w = width_px.max(520.0);
    let h = height_px.max(560.0);
    let inner_w = (w - 20.0).max(500.0);
    let audition_h = 116.0;
    let summary_h = 64.0;
    let list_h = (h - 96.0 - audition_h - summary_h - 24.0).max(260.0);

    let colors = SessionReviewColors::for_theme(state.theme_id);
    let audition_cmds = build_abc_audition_bar_commands(state, inner_w, audition_h);
    let annotation_cmds = build_annotation_list_commands(state, inner_w, list_h);
    let summary_cmds = build_progress_summary_commands(state, inner_w, summary_h);

    let stats = SessionReviewRenderStats {
        total_primitives: audition_cmds.len() + annotation_cmds.len() + summary_cmds.len(),
        audition_bar_primitives: audition_cmds.len(),
        annotation_list_primitives: annotation_cmds.len(),
        summary_primitives: summary_cmds.len(),
    };

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(w))
        .height(Dim::px(h))
        .fill_rgba(colors.panel_bg.to_rgba_array())
        .padding(Edges::ltrb(10.0, 8.0, 10.0, 8.0))
        .gap(8.0);

    view.container(KEY_ROOT, root_desc, |root| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill_rgba(colors.card_bg.to_rgba_array())
            .padding(Edges::ltrb(10.0, 6.0, 10.0, 6.0))
            .gap(10.0);
        root.container(KEY_HEADER, header_desc, |header| {
            header.text(
                ui_hash("daw_session_review_title"),
                COPY_PANEL_TITLE,
                TextStyle::sized(14.5),
            );
            header.text(
                ui_hash("daw_session_review_subtitle"),
                COPY_PANEL_SUBTITLE,
                TextStyle::sized(10.5),
            );
            header.badge(
                ui_hash("daw_session_review_progress_badge"),
                BadgeDesc::label(format_progress_counts(
                    state.open_count,
                    state.in_progress_count,
                    state.resolved_count,
                )),
            );
        });

        root.canvas_draw_list(
            KEY_AUDITION,
            Some(Vec2::new(inner_w, audition_h)),
            audition_cmds,
        );
        root.declare_semantic(KEY_AUDITION, Role::Group, COPY_ACC_AUDITION_BAR);

        root.canvas_draw_list(
            KEY_ANNOTATIONS,
            Some(Vec2::new(inner_w, list_h)),
            annotation_cmds,
        );
        root.declare_semantic(KEY_ANNOTATIONS, Role::Group, COPY_ACC_ANNOTATION_LIST);

        root.canvas_draw_list(
            KEY_SUMMARY,
            Some(Vec2::new(inner_w, summary_h)),
            summary_cmds,
        );
        root.declare_semantic(KEY_SUMMARY, Role::Group, COPY_ACC_PROGRESS_BAR);

        let footer_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill_rgba(colors.card_bg.to_rgba_array())
            .padding(Edges::ltrb(10.0, 5.0, 10.0, 5.0))
            .gap(10.0);
        root.container(KEY_FOOTER, footer_desc, |footer| {
            footer.text(
                ui_hash("daw_session_review_footer_hint"),
                COPY_FOOTER_HINT,
                TextStyle::sized(10.0),
            );
            footer.badge(
                ui_hash("daw_session_review_theme_badge"),
                BadgeDesc::label(state.theme_id.display_name()),
            );
        });

        root.declare_semantic(KEY_ROOT, Role::Group, COPY_ACC_ROOT);
    });

    stats
}
