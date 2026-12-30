use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::session_review_panel_ui::copy::{
    COPY_ANNOTATION_SECTION_TITLE, COPY_BTN_ADD_AT_PLAYHEAD, COPY_FILTER_ALL,
    COPY_STATUS_IN_PROGRESS, COPY_STATUS_OPEN, COPY_STATUS_RESOLVED,
};
use crate::views::session_review_panel_ui::state::{
    MAX_VISIBLE_ANNOTATIONS, ReviewStatusUi, SessionReviewPanelState,
};
use crate::views::session_review_panel_ui::theme_bridge::SessionReviewColors;

#[must_use]
pub fn build_annotation_list_commands(
    state: &SessionReviewPanelState,
    width: f32,
    height: f32,
) -> Vec<Draw2dCommand> {
    let w = width.max(460.0);
    let h = height.max(240.0);
    let colors = SessionReviewColors::for_theme(state.theme_id);
    let mut cmds = Vec::with_capacity(140);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [8.0; 4],
        fill: SessionReviewColors::draw2d(colors.card_bg),
        stroke: SessionReviewColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(12.0, 10.0, 140.0, 18.0),
        COPY_ANNOTATION_SECTION_TITLE,
        12.5,
        SessionReviewColors::draw2d(colors.text_primary),
    ));

    let filters = [
        (None, COPY_FILTER_ALL),
        (Some(ReviewStatusUi::Open), COPY_STATUS_OPEN),
        (Some(ReviewStatusUi::InProgress), COPY_STATUS_IN_PROGRESS),
        (Some(ReviewStatusUi::Resolved), COPY_STATUS_RESOLVED),
    ];
    let mut fx = 152.0;
    for (status_opt, label) in filters {
        let active = state.status_filter == status_opt;
        let rect = Rect::new(fx, 8.0, 62.0, 22.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [4.0; 4],
            fill: SessionReviewColors::draw2d(if active {
                colors.accent_primary
            } else {
                colors.panel_bg
            }),
            stroke: SessionReviewColors::draw2d(if active {
                colors.accent_primary
            } else {
                colors.border_subtle
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(fx + 6.0, 12.0, 50.0, 14.0),
            label,
            10.0,
            SessionReviewColors::draw2d(if active {
                colors.text_on_accent
            } else {
                colors.text_secondary
            }),
        ));
        fx += 66.0;
    }

    let add_rect = Rect::new((w - 134.0).max(fx + 6.0), 8.0, 122.0, 22.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: add_rect,
        radii: [4.0; 4],
        fill: SessionReviewColors::draw2d(colors.accent_soft),
        stroke: SessionReviewColors::draw2d(colors.accent_primary),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            add_rect.origin.x + 8.0,
            add_rect.origin.y + 4.0,
            106.0,
            14.0,
        ),
        COPY_BTN_ADD_AT_PLAYHEAD,
        10.0,
        SessionReviewColors::draw2d(colors.text_primary),
    ));

    let mut y = 38.0;
    let row_h = 34.0;
    for ann in state
        .annotations
        .iter()
        .filter(|a| state.status_filter.is_none_or(|f| a.status == f))
        .take(MAX_VISIBLE_ANNOTATIONS)
    {
        if y + row_h > h - 6.0 {
            break;
        }
        let card = Rect::new(10.0, y, w - 20.0, row_h - 4.0);
        let fill = if ann.selected {
            colors.accent_soft
        } else {
            colors.panel_bg
        };
        let stroke = if ann.selected {
            colors.accent_primary
        } else {
            colors.border_subtle
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: card,
            radii: [5.0; 4],
            fill: SessionReviewColors::draw2d(fill),
            stroke: SessionReviewColors::draw2d(stroke),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        let time_badge = Rect::new(16.0, y + 4.0, 114.0, 22.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: time_badge,
            radii: [4.0; 4],
            fill: SessionReviewColors::draw2d(colors.canvas_bg),
            stroke: SessionReviewColors::draw2d(colors.border_subtle),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(20.0, y + 8.0, 106.0, 14.0),
            format!("{} · {}", ann.bar_beat_text, ann.timecode_text),
            9.5,
            SessionReviewColors::draw2d(colors.text_primary),
        ));

        let body = format!(
            "[{}] {}：{}",
            ann.category_zh, ann.author_name, ann.body_preview_zh
        );
        cmds.push(Draw2dCommand::text(
            Rect::new(138.0, y + 8.0, (w - 220.0).max(120.0), 15.0),
            body,
            10.5,
            SessionReviewColors::draw2d(colors.text_primary),
        ));

        let (st_label, st_fill) = match ann.status {
            ReviewStatusUi::Open => (COPY_STATUS_OPEN, colors.status_warning_soft),
            ReviewStatusUi::InProgress => (COPY_STATUS_IN_PROGRESS, colors.compare_soft),
            ReviewStatusUi::Resolved => (COPY_STATUS_RESOLVED, colors.status_success_soft),
        };
        let st_rect = Rect::new(w - 74.0, y + 5.0, 58.0, 20.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: st_rect,
            radii: [4.0; 4],
            fill: SessionReviewColors::draw2d(st_fill),
            stroke: SessionReviewColors::draw2d(colors.border_subtle),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(st_rect.origin.x + 8.0, st_rect.origin.y + 3.0, 42.0, 14.0),
            st_label,
            9.5,
            SessionReviewColors::draw2d(colors.text_primary),
        ));

        y += row_h;
    }

    cmds
}
