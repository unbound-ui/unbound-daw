use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::session_review_panel_ui::copy::{
    COPY_BTN_EXPORT_JSON, COPY_BTN_EXPORT_MD, COPY_SUMMARY_TITLE, format_progress_counts,
};
use crate::views::session_review_panel_ui::state::SessionReviewPanelState;
use crate::views::session_review_panel_ui::theme_bridge::SessionReviewColors;

#[must_use]
pub fn build_progress_summary_commands(
    state: &SessionReviewPanelState,
    width: f32,
    height: f32,
) -> Vec<Draw2dCommand> {
    let w = width.max(460.0);
    let h = height.max(64.0);
    let colors = SessionReviewColors::for_theme(state.theme_id);
    let mut cmds = Vec::with_capacity(24);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [8.0; 4],
        fill: SessionReviewColors::draw2d(colors.card_bg),
        stroke: SessionReviewColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(12.0, 8.0, 110.0, 16.0),
        COPY_SUMMARY_TITLE,
        12.0,
        SessionReviewColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(124.0, 9.0, (w - 360.0).max(120.0), 15.0),
        format_progress_counts(
            state.open_count,
            state.in_progress_count,
            state.resolved_count,
        ),
        10.5,
        SessionReviewColors::draw2d(colors.text_secondary),
    ));

    let md_btn = Rect::new(w - 224.0, 6.0, 102.0, 22.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: md_btn,
        radii: [4.0; 4],
        fill: SessionReviewColors::draw2d(colors.accent_primary),
        stroke: SessionReviewColors::draw2d(colors.accent_primary),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(md_btn.origin.x + 8.0, md_btn.origin.y + 4.0, 86.0, 14.0),
        COPY_BTN_EXPORT_MD,
        10.0,
        SessionReviewColors::draw2d(colors.text_on_accent),
    ));

    let json_btn = Rect::new(w - 114.0, 6.0, 102.0, 22.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: json_btn,
        radii: [4.0; 4],
        fill: SessionReviewColors::draw2d(colors.panel_bg),
        stroke: SessionReviewColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(json_btn.origin.x + 8.0, json_btn.origin.y + 4.0, 86.0, 14.0),
        COPY_BTN_EXPORT_JSON,
        10.0,
        SessionReviewColors::draw2d(colors.text_primary),
    ));

    let bar_w = (w - 24.0).max(120.0);
    let bar_y = 38.0;
    let bar_h = 12.0;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(12.0, bar_y, bar_w, bar_h),
        radii: [4.0; 4],
        fill: SessionReviewColors::draw2d(colors.canvas_bg),
        stroke: SessionReviewColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let total = (state.open_count + state.in_progress_count + state.resolved_count).max(1) as f32;
    let resolved_w = bar_w * (state.resolved_count as f32 / total);
    let in_prog_w = bar_w * (state.in_progress_count as f32 / total);

    if resolved_w > 1.0 {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(12.0, bar_y, resolved_w, bar_h),
            radii: [4.0; 4],
            fill: SessionReviewColors::draw2d(colors.status_success),
            stroke: SessionReviewColors::draw2d(colors.status_success),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }
    if in_prog_w > 1.0 {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(12.0 + resolved_w, bar_y, in_prog_w, bar_h),
            radii: [2.0; 4],
            fill: SessionReviewColors::draw2d(colors.compare_accent),
            stroke: SessionReviewColors::draw2d(colors.compare_accent),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }

    cmds
}
