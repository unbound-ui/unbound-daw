use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::interactive_guide_cheatsheet_ui::copy::{
    COPY_GUIDE_BTN_COMPLETE, COPY_GUIDE_BTN_DISMISS, COPY_GUIDE_BTN_SKIP, COPY_GUIDE_HEADER_BADGE,
    COPY_GUIDE_SHORTCUT_PREFIX, COPY_GUIDE_TARGET_PREFIX, COPY_GUIDE_TRACK_DONE_DESC,
    COPY_GUIDE_TRACK_DONE_TITLE, format_step_counter_zh, track_label_zh,
};
use crate::views::interactive_guide_cheatsheet_ui::state::{
    GuideCheatsheetAction, InteractiveGuideCheatsheetState,
};
use crate::views::interactive_guide_cheatsheet_ui::theme_bridge::GuideCheatsheetColors;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GuideOverlayLayout {
    pub viewport: Rect,
    pub target_highlight_rect: Option<Rect>,
    pub connector_start: Option<Vec2>,
    pub connector_end: Option<Vec2>,
    pub card_rect: Rect,
    pub header_rect: Rect,
    pub progress_track_rect: Rect,
    pub title_rect: Rect,
    pub desc_rect: Rect,
    pub shortcut_row_rect: Rect,
    pub btn_complete_rect: Rect,
    pub btn_skip_rect: Rect,
    pub btn_dismiss_rect: Rect,
}

fn rounded_box(
    rect: Rect,
    radius: f32,
    fill: Draw2dColor,
    stroke: Draw2dColor,
    stroke_width: f32,
) -> Draw2dCommand {
    Draw2dCommand::RoundedRect {
        rect,
        radii: [radius; 4],
        fill,
        stroke,
        stroke_width,
        opacity: 1.0,
    }
}

fn clamp_rect_to_bounds(rect: Rect, bounds: Rect) -> Rect {
    let x = rect
        .origin
        .x
        .clamp(bounds.origin.x, bounds.origin.x + bounds.size.x);
    let y = rect
        .origin
        .y
        .clamp(bounds.origin.y, bounds.origin.y + bounds.size.y);
    let max_w = (bounds.origin.x + bounds.size.x - x).max(0.0);
    let max_h = (bounds.origin.y + bounds.size.y - y).max(0.0);
    Rect::new(
        x,
        y,
        rect.size.x.clamp(0.0, max_w),
        rect.size.y.clamp(0.0, max_h),
    )
}

fn point_in_rect(point: Vec2, rect: Rect) -> bool {
    point.x >= rect.origin.x
        && point.x <= rect.origin.x + rect.size.x
        && point.y >= rect.origin.y
        && point.y <= rect.origin.y + rect.size.y
}

#[must_use]
pub fn compute_guide_overlay_layout(
    viewport_size: Vec2,
    target_anchor_rect: Option<Rect>,
) -> GuideOverlayLayout {
    let vw = viewport_size.x.max(320.0);
    let vh = viewport_size.y.max(240.0);
    let viewport = Rect::new(0.0, 0.0, vw, vh);

    let margin = 20.0_f32;
    let card_w = (vw * 0.28)
        .clamp(320.0, 420.0)
        .min((vw - margin * 2.0).max(260.0));
    let card_h = 216.0_f32.min((vh - margin * 2.0).max(180.0));

    let target_highlight_rect = target_anchor_rect.map(|r| clamp_rect_to_bounds(r, viewport));

    let default_x = (vw - card_w - margin).max(margin);
    let default_y = (vh - card_h - margin).max(margin);
    let card_x = if let Some(tr) = target_highlight_rect {
        let overlaps_right =
            tr.origin.x + tr.size.x > default_x && tr.origin.y + tr.size.y > default_y;
        if overlaps_right { margin } else { default_x }
    } else {
        default_x
    };
    let card_rect = clamp_rect_to_bounds(Rect::new(card_x, default_y, card_w, card_h), viewport);

    let pad = 14.0_f32;
    let inner_x = card_rect.origin.x + pad;
    let inner_w = (card_rect.size.x - pad * 2.0).max(0.0);

    let header_rect = clamp_rect_to_bounds(
        Rect::new(
            card_rect.origin.x,
            card_rect.origin.y,
            card_rect.size.x,
            36.0,
        ),
        card_rect,
    );
    let progress_track_rect = clamp_rect_to_bounds(
        Rect::new(
            inner_x,
            header_rect.origin.y + header_rect.size.y + 8.0,
            inner_w,
            6.0,
        ),
        card_rect,
    );
    let title_rect = clamp_rect_to_bounds(
        Rect::new(
            inner_x,
            progress_track_rect.origin.y + progress_track_rect.size.y + 10.0,
            inner_w,
            24.0,
        ),
        card_rect,
    );
    let desc_rect = clamp_rect_to_bounds(
        Rect::new(
            inner_x,
            title_rect.origin.y + title_rect.size.y + 4.0,
            inner_w,
            42.0,
        ),
        card_rect,
    );
    let shortcut_row_rect = clamp_rect_to_bounds(
        Rect::new(
            inner_x,
            desc_rect.origin.y + desc_rect.size.y + 6.0,
            inner_w,
            26.0,
        ),
        card_rect,
    );

    let btn_h = 28.0_f32;
    let btn_y = (card_rect.origin.y + card_rect.size.y - pad - btn_h)
        .max(shortcut_row_rect.origin.y + 30.0);
    let gap = 8.0_f32;
    let btn_w = ((inner_w - gap * 2.0) / 3.0).max(40.0);

    let btn_complete_rect =
        clamp_rect_to_bounds(Rect::new(inner_x, btn_y, btn_w, btn_h), card_rect);
    let btn_skip_rect = clamp_rect_to_bounds(
        Rect::new(inner_x + btn_w + gap, btn_y, btn_w, btn_h),
        card_rect,
    );
    let btn_dismiss_rect = clamp_rect_to_bounds(
        Rect::new(inner_x + (btn_w + gap) * 2.0, btn_y, btn_w, btn_h),
        card_rect,
    );

    let (connector_start, connector_end) = if let Some(tr) = target_highlight_rect {
        let start = Vec2::new(
            (card_rect.origin.x + card_rect.size.x * 0.5).clamp(0.0, vw),
            card_rect.origin.y.clamp(0.0, vh),
        );
        let end = Vec2::new(
            (tr.origin.x + tr.size.x * 0.5).clamp(0.0, vw),
            (tr.origin.y + tr.size.y).clamp(0.0, vh),
        );
        (Some(start), Some(end))
    } else {
        (None, None)
    };

    GuideOverlayLayout {
        viewport,
        target_highlight_rect,
        connector_start,
        connector_end,
        card_rect,
        header_rect,
        progress_track_rect,
        title_rect,
        desc_rect,
        shortcut_row_rect,
        btn_complete_rect,
        btn_skip_rect,
        btn_dismiss_rect,
    }
}

#[must_use]
pub fn hit_test_guide_overlay(
    state: &InteractiveGuideCheatsheetState,
    viewport_size: Vec2,
    point: Vec2,
) -> Option<GuideCheatsheetAction> {
    if !state.guide_visible {
        return None;
    }
    let anchor = state.active_target_anchor_rect(viewport_size);
    let layout = compute_guide_overlay_layout(viewport_size, anchor);
    if !point_in_rect(point, layout.card_rect) {
        return None;
    }
    if point_in_rect(point, layout.btn_complete_rect) {
        return Some(GuideCheatsheetAction::CompleteActiveStep);
    }
    if point_in_rect(point, layout.btn_skip_rect) {
        return Some(GuideCheatsheetAction::SkipActiveStep);
    }
    if point_in_rect(point, layout.btn_dismiss_rect) {
        return Some(GuideCheatsheetAction::DismissGuide);
    }
    None
}

pub fn render_guide_overlay(
    state: &InteractiveGuideCheatsheetState,
    viewport_size: Vec2,
    colors: &GuideCheatsheetColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    if !state.guide_visible {
        return 0;
    }
    let start_len = cmds.len();
    let anchor = state.active_target_anchor_rect(viewport_size);
    let layout = compute_guide_overlay_layout(viewport_size, anchor);

    if let Some(target_rect) = layout.target_highlight_rect {
        cmds.push(rounded_box(
            target_rect,
            6.0,
            GuideCheatsheetColors::draw2d_alpha(colors.selection_fill, 48),
            GuideCheatsheetColors::draw2d(colors.highlight_border),
            2.0,
        ));
        if let (Some(start), Some(end)) = (layout.connector_start, layout.connector_end) {
            cmds.push(Draw2dCommand::Line {
                start,
                end,
                width: 1.5,
                color: GuideCheatsheetColors::draw2d_alpha(colors.accent_primary, 190),
                opacity: 1.0,
            });
        }
    }

    cmds.push(rounded_box(
        layout.card_rect,
        10.0,
        GuideCheatsheetColors::draw2d(colors.card_bg),
        GuideCheatsheetColors::draw2d(colors.border_strong),
        1.0,
    ));
    cmds.push(rounded_box(
        layout.header_rect,
        10.0,
        GuideCheatsheetColors::draw2d(colors.panel_bg),
        GuideCheatsheetColors::draw2d(colors.border_subtle),
        0.0,
    ));

    let badge_rect = clamp_rect_to_bounds(
        Rect::new(
            layout.header_rect.origin.x + 12.0,
            layout.header_rect.origin.y + 7.0,
            66.0,
            22.0,
        ),
        layout.header_rect,
    );
    cmds.push(rounded_box(
        badge_rect,
        4.0,
        GuideCheatsheetColors::draw2d(colors.accent_primary),
        GuideCheatsheetColors::draw2d(colors.accent_primary),
        0.0,
    ));
    cmds.push(Draw2dCommand::text(
        badge_rect,
        COPY_GUIDE_HEADER_BADGE,
        11.0,
        GuideCheatsheetColors::draw2d(colors.text_on_accent),
    ));

    let track_title_rect = clamp_rect_to_bounds(
        Rect::new(
            badge_rect.origin.x + badge_rect.size.x + 8.0,
            layout.header_rect.origin.y + 8.0,
            (layout.header_rect.size.x - 160.0).max(60.0),
            20.0,
        ),
        layout.header_rect,
    );
    cmds.push(Draw2dCommand::text(
        track_title_rect,
        track_label_zh(state.active_track),
        12.0,
        GuideCheatsheetColors::draw2d(colors.text_primary),
    ));

    let (curr_pos, total_steps) = state.active_step_position();
    let counter_text = format_step_counter_zh(curr_pos, total_steps);
    let counter_rect = clamp_rect_to_bounds(
        Rect::new(
            layout.header_rect.origin.x + (layout.header_rect.size.x - 66.0).max(0.0),
            layout.header_rect.origin.y + 8.0,
            56.0,
            20.0,
        ),
        layout.header_rect,
    );
    cmds.push(Draw2dCommand::text(
        counter_rect,
        counter_text,
        12.0,
        GuideCheatsheetColors::draw2d(colors.text_secondary),
    ));

    cmds.push(rounded_box(
        layout.progress_track_rect,
        3.0,
        GuideCheatsheetColors::draw2d(colors.progress_track),
        GuideCheatsheetColors::draw2d(colors.border_subtle),
        0.0,
    ));
    let ratio = if total_steps > 0 {
        (curr_pos as f32 / total_steps as f32).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let fill_w = (layout.progress_track_rect.size.x * ratio)
        .max(4.0)
        .min(layout.progress_track_rect.size.x);
    cmds.push(rounded_box(
        Rect::new(
            layout.progress_track_rect.origin.x,
            layout.progress_track_rect.origin.y,
            fill_w,
            layout.progress_track_rect.size.y,
        ),
        3.0,
        GuideCheatsheetColors::draw2d(colors.progress_fill),
        GuideCheatsheetColors::draw2d(colors.progress_fill),
        0.0,
    ));

    if let Some(step) = state.active_step() {
        cmds.push(Draw2dCommand::text(
            layout.title_rect,
            step.title_zh.as_str(),
            14.0,
            GuideCheatsheetColors::draw2d(colors.text_primary),
        ));
        cmds.push(Draw2dCommand::text(
            layout.desc_rect,
            step.instruction_zh.as_str(),
            12.0,
            GuideCheatsheetColors::draw2d(colors.text_secondary),
        ));

        let target_tag = format!(
            "{COPY_GUIDE_TARGET_PREFIX}：{}",
            step.target_anchor_label_zh
        );
        let target_tag_rect = clamp_rect_to_bounds(
            Rect::new(
                layout.shortcut_row_rect.origin.x,
                layout.shortcut_row_rect.origin.y + 4.0,
                (layout.shortcut_row_rect.size.x * 0.48).max(80.0),
                18.0,
            ),
            layout.shortcut_row_rect,
        );
        cmds.push(Draw2dCommand::text(
            target_tag_rect,
            target_tag,
            11.0,
            GuideCheatsheetColors::draw2d(colors.text_secondary),
        ));

        if let Some(combo) = step.shortcut_for_platform(state.platform) {
            let prefix_x = target_tag_rect.origin.x + target_tag_rect.size.x + 6.0;
            let prefix_rect = clamp_rect_to_bounds(
                Rect::new(
                    prefix_x,
                    layout.shortcut_row_rect.origin.y + 4.0,
                    52.0,
                    18.0,
                ),
                layout.shortcut_row_rect,
            );
            cmds.push(Draw2dCommand::text(
                prefix_rect,
                COPY_GUIDE_SHORTCUT_PREFIX,
                11.0,
                GuideCheatsheetColors::draw2d(colors.text_secondary),
            ));
            let mut cursor_x = prefix_rect.origin.x + prefix_rect.size.x + 4.0;
            for token in combo.split('+') {
                let pill_w = ((token.chars().count() as f32) * 8.0 + 14.0).clamp(24.0, 72.0);
                if cursor_x + pill_w
                    > layout.shortcut_row_rect.origin.x + layout.shortcut_row_rect.size.x
                {
                    break;
                }
                let pill_rect = clamp_rect_to_bounds(
                    Rect::new(
                        cursor_x,
                        layout.shortcut_row_rect.origin.y + 2.0,
                        pill_w,
                        22.0,
                    ),
                    layout.shortcut_row_rect,
                );
                cmds.push(rounded_box(
                    pill_rect,
                    4.0,
                    GuideCheatsheetColors::draw2d(colors.keycap_bg),
                    GuideCheatsheetColors::draw2d(colors.keycap_border),
                    1.0,
                ));
                cmds.push(Draw2dCommand::text(
                    pill_rect,
                    token,
                    11.0,
                    GuideCheatsheetColors::draw2d(colors.text_primary),
                ));
                cursor_x += pill_w + 4.0;
            }
        }
    } else {
        cmds.push(Draw2dCommand::text(
            layout.title_rect,
            COPY_GUIDE_TRACK_DONE_TITLE,
            14.0,
            GuideCheatsheetColors::draw2d(colors.status_success),
        ));
        cmds.push(Draw2dCommand::text(
            layout.desc_rect,
            COPY_GUIDE_TRACK_DONE_DESC,
            12.0,
            GuideCheatsheetColors::draw2d(colors.text_secondary),
        ));
    }

    cmds.push(rounded_box(
        layout.btn_complete_rect,
        6.0,
        GuideCheatsheetColors::draw2d(colors.accent_primary),
        GuideCheatsheetColors::draw2d(colors.accent_primary),
        0.0,
    ));
    cmds.push(Draw2dCommand::text(
        layout.btn_complete_rect,
        COPY_GUIDE_BTN_COMPLETE,
        12.0,
        GuideCheatsheetColors::draw2d(colors.text_on_accent),
    ));

    cmds.push(rounded_box(
        layout.btn_skip_rect,
        6.0,
        GuideCheatsheetColors::draw2d(colors.card_elevated_bg),
        GuideCheatsheetColors::draw2d(colors.control_border),
        1.0,
    ));
    cmds.push(Draw2dCommand::text(
        layout.btn_skip_rect,
        COPY_GUIDE_BTN_SKIP,
        12.0,
        GuideCheatsheetColors::draw2d(colors.text_primary),
    ));

    cmds.push(rounded_box(
        layout.btn_dismiss_rect,
        6.0,
        GuideCheatsheetColors::draw2d(colors.panel_bg),
        GuideCheatsheetColors::draw2d(colors.border_subtle),
        1.0,
    ));
    cmds.push(Draw2dCommand::text(
        layout.btn_dismiss_rect,
        COPY_GUIDE_BTN_DISMISS,
        12.0,
        GuideCheatsheetColors::draw2d(colors.text_secondary),
    ));

    cmds.len().saturating_sub(start_len)
}
