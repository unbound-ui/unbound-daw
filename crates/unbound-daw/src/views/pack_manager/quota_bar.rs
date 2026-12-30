use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::pack_manager::copy::{
    COPY_QUOTA_HARD_WARN, COPY_QUOTA_HEALTHY, COPY_QUOTA_SOFT_WARN, COPY_QUOTA_TITLE,
    format_quota_mb,
};
use crate::views::pack_manager::state::PackManagerViewState;
use crate::views::pack_manager::theme_bridge::PackManagerColors;

pub fn build_quota_bar_commands(
    state: &PackManagerViewState,
    rect: Rect,
    colors: &PackManagerColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start = cmds.len();
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: PackManagerColors::draw2d(colors.panel_bg),
        stroke: PackManagerColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 6.0, 180.0, 18.0),
        COPY_QUOTA_TITLE,
        12.0,
        PackManagerColors::draw2d(colors.text_primary),
    ));

    let usage_text = format_quota_mb(state.used_bytes, state.hard_quota_bytes);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + rect.size.x - 190.0,
            rect.origin.y + 6.0,
            178.0,
            18.0,
        ),
        usage_text,
        11.0,
        PackManagerColors::draw2d(colors.text_secondary),
    ));

    let bar_x = rect.origin.x + 12.0;
    let bar_y = rect.origin.y + 28.0;
    let bar_w = (rect.size.x - 24.0).max(60.0);
    let bar_h = 8.0;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(bar_x, bar_y, bar_w, bar_h),
        radii: [4.0; 4],
        fill: PackManagerColors::draw2d(colors.meter_track),
        stroke: PackManagerColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let hard = state.hard_quota_bytes.max(1) as f32;
    let ratio = ((state.used_bytes as f32) / hard).clamp(0.0, 1.0);
    let soft_ratio = ((state.soft_quota_bytes as f32) / hard).clamp(0.0, 1.0);

    let (fill_color, hint_copy) = if state.used_bytes >= state.hard_quota_bytes {
        (colors.status_error, COPY_QUOTA_HARD_WARN)
    } else if state.used_bytes >= state.soft_quota_bytes {
        (colors.status_warning, COPY_QUOTA_SOFT_WARN)
    } else {
        (colors.status_success, COPY_QUOTA_HEALTHY)
    };

    if ratio > 0.001 {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(bar_x, bar_y, (bar_w * ratio).max(4.0), bar_h),
            radii: [4.0; 4],
            fill: PackManagerColors::draw2d(fill_color),
            stroke: PackManagerColors::draw2d(fill_color),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }

    let marker_x = bar_x + bar_w * soft_ratio;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(marker_x - 1.0, bar_y - 2.0, 2.0, bar_h + 4.0),
        radii: [1.0; 4],
        fill: PackManagerColors::draw2d(colors.border_strong),
        stroke: PackManagerColors::draw2d(colors.border_strong),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(bar_x, rect.origin.y + 39.0, bar_w, 14.0),
        hint_copy,
        10.0,
        PackManagerColors::draw2d(colors.text_secondary),
    ));

    cmds.len() - start
}
