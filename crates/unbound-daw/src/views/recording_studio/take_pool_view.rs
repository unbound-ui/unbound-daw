use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use super::copy::{
    COPY_POOL_IN_USE, COPY_POOL_PURGE_ARM, COPY_POOL_PURGE_CONFIRM, COPY_POOL_RESTORE,
    COPY_POOL_SECTION, COPY_POOL_TRASHED, COPY_POOL_UNDO_TAKE, COPY_POOL_UNUSED,
    format_peak_dbfs_zh,
};
use super::state::{RecordingStudioLayout, RecordingStudioState};
use super::theme_bridge::RecordingStudioColors;

#[must_use]
pub fn push_take_pool_commands(
    state: &RecordingStudioState,
    layout: &RecordingStudioLayout,
    colors: &RecordingStudioColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start = cmds.len();
    let r = layout.take_pool_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: r,
        radii: [8.0; 4],
        fill: RecordingStudioColors::draw2d(colors.panel_bg),
        stroke: RecordingStudioColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(r.origin.x + 12.0, r.origin.y + 8.0, r.size.x - 24.0, 18.0),
        COPY_POOL_SECTION,
        12.0,
        RecordingStudioColors::draw2d(colors.text_primary),
    ));

    let btn_y = r.origin.y + 30.0;
    let half_w = ((r.size.x - 30.0) * 0.5).max(60.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(r.origin.x + 12.0, btn_y, half_w, 24.0),
        radii: [4.0; 4],
        fill: RecordingStudioColors::draw2d(colors.card_bg),
        stroke: RecordingStudioColors::draw2d(colors.control_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(r.origin.x + 18.0, btn_y + 5.0, half_w - 12.0, 14.0),
        COPY_POOL_UNDO_TAKE,
        10.0,
        RecordingStudioColors::draw2d(colors.text_primary),
    ));

    let purge_x = r.origin.x + 18.0 + half_w;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(purge_x, btn_y, half_w, 24.0),
        radii: [4.0; 4],
        fill: RecordingStudioColors::draw2d(if state.purge_confirm_armed {
            colors.status_error
        } else {
            colors.card_bg
        }),
        stroke: RecordingStudioColors::draw2d(colors.control_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(purge_x + 6.0, btn_y + 5.0, half_w - 12.0, 14.0),
        if state.purge_confirm_armed {
            COPY_POOL_PURGE_CONFIRM
        } else {
            COPY_POOL_PURGE_ARM
        },
        10.0,
        RecordingStudioColors::draw2d(if state.purge_confirm_armed {
            colors.text_on_accent
        } else {
            colors.text_primary
        }),
    ));

    let mut row_y = btn_y + 32.0;
    let row_h = 26.0_f32;
    for item in &state.take_pool {
        if row_y + row_h > r.origin.y + r.size.y - 6.0 {
            break;
        }
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(r.origin.x + 12.0, row_y, r.size.x - 24.0, row_h),
            radii: [4.0; 4],
            fill: RecordingStudioColors::draw2d(colors.card_bg),
            stroke: RecordingStudioColors::draw2d(if item.clipped {
                colors.meter_clip
            } else {
                colors.border_subtle
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        let status_tag = if item.trashed {
            COPY_POOL_TRASHED
        } else if item.ref_count > 0 {
            COPY_POOL_IN_USE
        } else {
            COPY_POOL_UNUSED
        };
        let row_text = format!(
            "{} · {} · {}",
            item.label,
            format_peak_dbfs_zh(item.peak_dbfs),
            if item.trashed {
                COPY_POOL_RESTORE
            } else {
                status_tag
            }
        );
        cmds.push(Draw2dCommand::text(
            Rect::new(r.origin.x + 18.0, row_y + 6.0, r.size.x - 36.0, 14.0),
            row_text,
            10.0,
            RecordingStudioColors::draw2d(if item.trashed {
                colors.text_disabled
            } else {
                colors.text_primary
            }),
        ));
        row_y += row_h + 4.0;
    }

    cmds.len() - start
}
