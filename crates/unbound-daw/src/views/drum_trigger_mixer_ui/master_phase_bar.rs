use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::drum_trigger_mixer_ui::copy::{
    COPY_BTN_EXPORT_MIDI, COPY_BTN_EXTRACT_GROOVE, COPY_MASTER_DRUM_PIECE, COPY_MASTER_DRY_WET,
    COPY_MASTER_DYNAMICS, COPY_MASTER_PHASE_ALIGN, COPY_MASTER_POLARITY, COPY_PANEL_TITLE,
    drum_piece_label, format_percent_norm, format_phase_readout, phase_align_mode_label,
};
use crate::views::drum_trigger_mixer_ui::state::{
    DrumTriggerMixerState, MASTER_BAR_MAX_PRIMITIVES,
};
use crate::views::drum_trigger_mixer_ui::theme_bridge::DrumTriggerMixerColors;

fn push_horizontal_slider(
    cmds: &mut Vec<Draw2dCommand>,
    x: f32,
    y: f32,
    total_w: f32,
    label: &str,
    norm: f32,
    colors: &DrumTriggerMixerColors,
) {
    let clamped = if norm.is_finite() {
        norm.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let label_w = 64.0;
    let value_w = 38.0;
    let track_x = x + label_w;
    let track_w = (total_w - label_w - value_w - 8.0).max(60.0);
    let track_y = y + 9.0;

    cmds.push(Draw2dCommand::text(
        Rect::new(x, y + 3.0, label_w, 16.0),
        label,
        10.5,
        DrumTriggerMixerColors::draw2d(colors.text_secondary),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(track_x, track_y, track_w, 6.0),
        radii: [3.0; 4],
        fill: DrumTriggerMixerColors::draw2d(colors.meter_track),
        stroke: DrumTriggerMixerColors::draw2d(colors.control_border),
        stroke_width: 0.8,
        opacity: 1.0,
    });

    let fill_w = (track_w * clamped).max(3.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(track_x, track_y, fill_w, 6.0),
        radii: [3.0; 4],
        fill: DrumTriggerMixerColors::draw2d(colors.accent_primary),
        stroke: DrumTriggerMixerColors::draw2d(colors.accent_primary),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let thumb_x = track_x + track_w * clamped;
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(thumb_x, track_y + 3.0),
        radius: 5.5,
        fill: DrumTriggerMixerColors::draw2d(colors.card_bg),
        stroke: DrumTriggerMixerColors::draw2d(colors.accent_primary),
        stroke_width: 1.6,
        opacity: 1.0,
    });

    let pct_text = format_percent_norm(clamped);
    cmds.push(Draw2dCommand::text(
        Rect::new(track_x + track_w + 8.0, y + 3.0, value_w, 16.0),
        &pct_text,
        10.5,
        DrumTriggerMixerColors::draw2d(colors.text_primary),
    ));
}

pub fn push_master_phase_bar_commands(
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

    let row1_y = rect.origin.y + 10.0;
    let row_h = 26.0;

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, row1_y + 4.0, 126.0, 20.0),
        COPY_PANEL_TITLE,
        13.5,
        DrumTriggerMixerColors::draw2d(colors.text_primary),
    ));

    let piece_pill_x = rect.origin.x + 142.0;
    let piece_pill_w = 122.0;
    let piece_text = format!(
        "{}：{}",
        COPY_MASTER_DRUM_PIECE,
        drum_piece_label(state.drum_piece)
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(piece_pill_x, row1_y, piece_pill_w, row_h),
        radii: [5.0; 4],
        fill: DrumTriggerMixerColors::draw2d(colors.card_bg),
        stroke: DrumTriggerMixerColors::draw2d(colors.control_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(piece_pill_x + 8.0, row1_y + 6.0, piece_pill_w - 14.0, 15.0),
        &piece_text,
        10.5,
        DrumTriggerMixerColors::draw2d(colors.text_primary),
    ));

    let mode_pill_x = piece_pill_x + piece_pill_w + 8.0;
    let mode_pill_w = 166.0;
    let mode_text = format!(
        "{}：{}",
        COPY_MASTER_PHASE_ALIGN,
        phase_align_mode_label(state.phase_align_mode)
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(mode_pill_x, row1_y, mode_pill_w, row_h),
        radii: [5.0; 4],
        fill: DrumTriggerMixerColors::draw2d(colors.card_bg),
        stroke: DrumTriggerMixerColors::draw2d(colors.accent_primary),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(mode_pill_x + 8.0, row1_y + 6.0, mode_pill_w - 14.0, 15.0),
        &mode_text,
        10.5,
        DrumTriggerMixerColors::draw2d(colors.text_primary),
    ));

    let phase_lcd_x = mode_pill_x + mode_pill_w + 8.0;
    let phase_lcd_w = 186.0;
    let phase_border = if state.phase_correlation >= 0.0 {
        colors.status_success
    } else {
        colors.status_warning
    };
    let phase_readout =
        format_phase_readout(state.phase_correlation, state.detected_offset_samples);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(phase_lcd_x, row1_y, phase_lcd_w, row_h),
        radii: [5.0; 4],
        fill: DrumTriggerMixerColors::draw2d(colors.lcd_bg),
        stroke: DrumTriggerMixerColors::draw2d(phase_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(phase_lcd_x + 8.0, row1_y + 6.0, phase_lcd_w - 14.0, 15.0),
        &phase_readout,
        10.0,
        DrumTriggerMixerColors::draw2d(colors.lcd_digits),
    ));

    let right_edge = rect.origin.x + rect.size.x - 12.0;
    let groove_btn_w = 102.0;
    let groove_btn_x = right_edge - groove_btn_w;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(groove_btn_x, row1_y, groove_btn_w, row_h),
        radii: [5.0; 4],
        fill: DrumTriggerMixerColors::draw2d(colors.card_bg),
        stroke: DrumTriggerMixerColors::draw2d(colors.control_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(groove_btn_x + 10.0, row1_y + 6.0, groove_btn_w - 16.0, 15.0),
        COPY_BTN_EXTRACT_GROOVE,
        10.5,
        DrumTriggerMixerColors::draw2d(colors.text_primary),
    ));

    let midi_btn_w = 112.0;
    let midi_btn_x = groove_btn_x - midi_btn_w - 8.0;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(midi_btn_x, row1_y, midi_btn_w, row_h),
        radii: [5.0; 4],
        fill: DrumTriggerMixerColors::draw2d(colors.accent_primary),
        stroke: DrumTriggerMixerColors::draw2d(colors.accent_primary),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(midi_btn_x + 10.0, row1_y + 6.0, midi_btn_w - 16.0, 15.0),
        COPY_BTN_EXPORT_MIDI,
        10.5,
        DrumTriggerMixerColors::draw2d(colors.text_on_accent),
    ));

    let pol_btn_w = 104.0;
    let pol_btn_x = midi_btn_x - pol_btn_w - 8.0;
    let (pol_fill, pol_border, pol_text_color) = if state.master_polarity_inverted {
        (
            colors.polarity_active,
            colors.polarity_active,
            colors.card_bg,
        )
    } else {
        (colors.card_bg, colors.control_border, colors.text_primary)
    };
    let pol_label = format!("{COPY_MASTER_POLARITY} Ø");
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(pol_btn_x, row1_y, pol_btn_w, row_h),
        radii: [5.0; 4],
        fill: DrumTriggerMixerColors::draw2d(pol_fill),
        stroke: DrumTriggerMixerColors::draw2d(pol_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(pol_btn_x + 8.0, row1_y + 6.0, pol_btn_w - 12.0, 15.0),
        &pol_label,
        10.0,
        DrumTriggerMixerColors::draw2d(pol_text_color),
    ));

    let row2_y = rect.origin.y + rect.size.y - 32.0;
    let slider_w = ((rect.size.x - 320.0) * 0.46).clamp(210.0, 340.0);
    push_horizontal_slider(
        cmds,
        rect.origin.x + 12.0,
        row2_y,
        slider_w,
        COPY_MASTER_DRY_WET,
        state.dry_wet_mix,
        colors,
    );
    push_horizontal_slider(
        cmds,
        rect.origin.x + 28.0 + slider_w,
        row2_y,
        slider_w,
        COPY_MASTER_DYNAMICS,
        state.dynamics_preserve,
        colors,
    );

    let status_pill_w = 248.0;
    let status_pill_x = right_edge - status_pill_w;
    let status_dot_color = if state.phase_correlation >= 0.0 {
        colors.status_success
    } else {
        colors.status_warning
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(status_pill_x, row2_y, status_pill_w, 22.0),
        radii: [11.0; 4],
        fill: DrumTriggerMixerColors::draw2d(colors.card_bg),
        stroke: DrumTriggerMixerColors::draw2d(status_dot_color),
        stroke_width: 0.9,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(status_pill_x + 12.0, row2_y + 11.0),
        radius: 3.5,
        fill: DrumTriggerMixerColors::draw2d(status_dot_color),
        stroke: DrumTriggerMixerColors::draw2d(status_dot_color),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            status_pill_x + 22.0,
            row2_y + 4.0,
            status_pill_w - 30.0,
            14.0,
        ),
        &state.status_summary_zh,
        10.0,
        DrumTriggerMixerColors::draw2d(colors.text_primary),
    ));

    let count = cmds.len().saturating_sub(start_len);
    debug_assert!(count <= MASTER_BAR_MAX_PRIMITIVES);
    count
}
