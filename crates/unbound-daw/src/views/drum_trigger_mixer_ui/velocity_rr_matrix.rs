use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::drum_trigger_mixer_ui::copy::{
    COPY_EMPTY_MATRIX, COPY_LABEL_AUDITION_IDLE, COPY_LABEL_RR_MODE, COPY_MATRIX_RANGE_HEADER,
    COPY_MATRIX_RR_HEADER, COPY_SECTION_MATRIX, format_audition_badge, format_velocity_range,
    round_robin_mode_label,
};
use crate::views::drum_trigger_mixer_ui::state::{
    DrumTriggerMixerState, MAX_RR_COLUMNS_VISIBLE, MAX_VELOCITY_LAYERS_VISIBLE,
    VELOCITY_RR_MATRIX_MAX_PRIMITIVES,
};
use crate::views::drum_trigger_mixer_ui::theme_bridge::DrumTriggerMixerColors;

pub fn push_velocity_rr_matrix_commands(
    state: &DrumTriggerMixerState,
    rect: Rect,
    colors: &DrumTriggerMixerColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: DrumTriggerMixerColors::draw2d(colors.panel_bg),
        stroke: DrumTriggerMixerColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let header_y = rect.origin.y + 8.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, header_y + 2.0, 160.0, 18.0),
        COPY_SECTION_MATRIX,
        12.0,
        DrumTriggerMixerColors::draw2d(colors.text_primary),
    ));

    let Some(slot) = state.selected_slot_vm() else {
        cmds.push(Draw2dCommand::text(
            Rect::new(rect.origin.x + 16.0, rect.origin.y + 48.0, 320.0, 18.0),
            COPY_EMPTY_MATRIX,
            11.0,
            DrumTriggerMixerColors::draw2d(colors.text_secondary),
        ));
        return cmds.len().saturating_sub(start_len);
    };

    let slot_accent = colors.slot_accent(slot.slot_index);
    let slot_badge_x = rect.origin.x + 168.0;
    let slot_badge_w = 148.0;
    let slot_badge_text = format!("槽位 {} · {}", slot.slot_index + 1, slot.name_zh);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(slot_badge_x, header_y, slot_badge_w, 22.0),
        radii: [5.0; 4],
        fill: DrumTriggerMixerColors::draw2d(colors.card_bg),
        stroke: DrumTriggerMixerColors::draw2d(slot_accent),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            slot_badge_x + 8.0,
            header_y + 4.0,
            slot_badge_w - 14.0,
            14.0,
        ),
        &slot_badge_text,
        10.0,
        DrumTriggerMixerColors::draw2d(colors.text_primary),
    ));

    let rr_pill_x = slot_badge_x + slot_badge_w + 8.0;
    let rr_pill_w = 152.0;
    let rr_pill_text = format!(
        "{}：{}",
        COPY_LABEL_RR_MODE,
        round_robin_mode_label(slot.rr_mode)
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(rr_pill_x, header_y, rr_pill_w, 22.0),
        radii: [5.0; 4],
        fill: DrumTriggerMixerColors::draw2d(colors.card_bg),
        stroke: DrumTriggerMixerColors::draw2d(colors.control_border),
        stroke_width: 0.9,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(rr_pill_x + 8.0, header_y + 4.0, rr_pill_w - 14.0, 14.0),
        &rr_pill_text,
        10.0,
        DrumTriggerMixerColors::draw2d(colors.text_primary),
    ));

    let audition_text = match state.audition_cell {
        Some((layer_idx, rr_idx)) => format_audition_badge(layer_idx, rr_idx),
        None => COPY_LABEL_AUDITION_IDLE.to_string(),
    };
    let audition_w = 240.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + rect.size.x - audition_w - 12.0,
            header_y + 4.0,
            audition_w,
            15.0,
        ),
        &audition_text,
        10.0,
        DrumTriggerMixerColors::draw2d(colors.text_secondary),
    ));

    let body_x = rect.origin.x + 12.0;
    let body_y = rect.origin.y + 36.0;
    let body_w = (rect.size.x - 24.0).max(400.0);
    let body_h = (rect.size.y - 46.0).max(80.0);

    let left_w = (body_w * 0.36).clamp(240.0, 420.0);
    let col_gap = 14.0;
    let right_x = body_x + left_w + col_gap;
    let right_w = (body_w - left_w - col_gap).max(200.0);

    cmds.push(Draw2dCommand::text(
        Rect::new(body_x, body_y, left_w, 15.0),
        COPY_MATRIX_RANGE_HEADER,
        10.0,
        DrumTriggerMixerColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(right_x, body_y, 160.0, 15.0),
        COPY_MATRIX_RR_HEADER,
        10.0,
        DrumTriggerMixerColors::draw2d(colors.text_secondary),
    ));

    let col_gap_rr = 5.0;
    let cell_w = ((right_w - col_gap_rr * (MAX_RR_COLUMNS_VISIBLE as f32 - 1.0))
        / MAX_RR_COLUMNS_VISIBLE as f32)
        .max(24.0);
    let header_rr_y = body_y + 16.0;
    for rr in 0..MAX_RR_COLUMNS_VISIBLE {
        let cx = right_x + (cell_w + col_gap_rr) * rr as f32;
        let col_label = format!("轮询 {}", rr + 1);
        cmds.push(Draw2dCommand::text(
            Rect::new(cx + 4.0, header_rr_y, cell_w - 4.0, 13.0),
            &col_label,
            9.5,
            DrumTriggerMixerColors::draw2d(colors.text_secondary),
        ));
    }

    let rows_top = body_y + 32.0;
    let rows_h = (body_h - 34.0).max(60.0);
    let visible_layers = slot.velocity_layers.len().min(MAX_VELOCITY_LAYERS_VISIBLE);
    if visible_layers == 0 {
        cmds.push(Draw2dCommand::text(
            Rect::new(body_x, rows_top + 12.0, 260.0, 16.0),
            COPY_EMPTY_MATRIX,
            10.5,
            DrumTriggerMixerColors::draw2d(colors.text_secondary),
        ));
        return cmds.len().saturating_sub(start_len);
    }

    let row_gap = 5.0;
    let row_h = ((rows_h - row_gap * (visible_layers as f32 - 1.0)) / visible_layers as f32)
        .clamp(18.0, 32.0);
    let label_w = 64.0;
    let range_num_w = 54.0;
    let bar_x = body_x + label_w + range_num_w + 6.0;
    let bar_w = (left_w - label_w - range_num_w - 8.0).max(80.0);

    for (row_idx, layer) in slot
        .velocity_layers
        .iter()
        .take(MAX_VELOCITY_LAYERS_VISIBLE)
        .enumerate()
    {
        let ry = rows_top + (row_h + row_gap) * row_idx as f32;
        let is_active_layer = slot.last_triggered_layer == Some(row_idx);

        cmds.push(Draw2dCommand::text(
            Rect::new(body_x, ry + (row_h - 13.0) * 0.5, label_w, 14.0),
            &layer.label_zh,
            10.0,
            DrumTriggerMixerColors::draw2d(if is_active_layer {
                colors.text_primary
            } else {
                colors.text_secondary
            }),
        ));

        let range_str = format_velocity_range(layer.min_velocity, layer.max_velocity);
        cmds.push(Draw2dCommand::text(
            Rect::new(
                body_x + label_w,
                ry + (row_h - 13.0) * 0.5,
                range_num_w,
                14.0,
            ),
            &range_str,
            9.5,
            DrumTriggerMixerColors::draw2d(colors.text_primary),
        ));

        let bar_h = (row_h - 6.0).max(10.0);
        let bar_y = ry + (row_h - bar_h) * 0.5;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(bar_x, bar_y, bar_w, bar_h),
            radii: [4.0; 4],
            fill: DrumTriggerMixerColors::draw2d(colors.meter_track),
            stroke: DrumTriggerMixerColors::draw2d(colors.border_subtle),
            stroke_width: 0.7,
            opacity: 1.0,
        });

        let lo_norm = (f32::from(layer.min_velocity.clamp(1, 127)) - 1.0) / 126.0;
        let hi_norm = (f32::from(layer.max_velocity.clamp(1, 127)) - 1.0) / 126.0;
        let seg_x = bar_x + bar_w * lo_norm;
        let seg_w = (bar_w * (hi_norm - lo_norm)).max(6.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(seg_x, bar_y + 1.0, seg_w, (bar_h - 2.0).max(6.0)),
            radii: [3.0; 4],
            fill: DrumTriggerMixerColors::draw2d(if is_active_layer {
                colors.accent_primary
            } else {
                slot_accent
            }),
            stroke: DrumTriggerMixerColors::draw2d(if is_active_layer {
                colors.focus_ring
            } else {
                slot_accent
            }),
            stroke_width: if is_active_layer { 1.0 } else { 0.0 },
            opacity: 1.0,
        });

        for rr_idx in 0..MAX_RR_COLUMNS_VISIBLE {
            let cx = right_x + (cell_w + col_gap_rr) * rr_idx as f32;
            let cell_rect = Rect::new(cx, ry, cell_w, row_h);
            let available = rr_idx < usize::from(layer.rr_count);
            let is_triggered =
                is_active_layer && slot.last_triggered_rr == Some(rr_idx) && available;
            let is_audition = state.audition_cell == Some((row_idx, rr_idx)) && available;

            let (fill, stroke, stroke_w) = if is_triggered {
                (colors.matrix_cell_active, colors.focus_ring, 1.6)
            } else if is_audition {
                (colors.matrix_cell_audition, colors.focus_ring, 1.4)
            } else if available {
                (colors.matrix_cell_filled, colors.control_border, 0.8)
            } else {
                (colors.meter_track, colors.border_subtle, 0.6)
            };

            cmds.push(Draw2dCommand::RoundedRect {
                rect: cell_rect,
                radii: [4.0; 4],
                fill: DrumTriggerMixerColors::draw2d(fill),
                stroke: DrumTriggerMixerColors::draw2d(stroke),
                stroke_width: stroke_w,
                opacity: 1.0,
            });

            if is_triggered {
                cmds.push(Draw2dCommand::text(
                    Rect::new(cx + 6.0, ry + (row_h - 13.0) * 0.5, cell_w - 8.0, 14.0),
                    "命中",
                    9.5,
                    DrumTriggerMixerColors::draw2d(colors.text_on_accent),
                ));
            }
        }
    }

    let count = cmds.len().saturating_sub(start_len);
    debug_assert!(count <= VELOCITY_RR_MATRIX_MAX_PRIMITIVES);
    count
}
