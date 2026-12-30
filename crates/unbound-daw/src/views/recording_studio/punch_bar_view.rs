use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use super::copy::{
    COPY_AUTO_PUNCH_IN, COPY_AUTO_PUNCH_OUT, COPY_COUNT_IN, COPY_METRONOME_CLICK,
    COPY_METRONOME_LABEL, COPY_METRONOME_RIMSHOT, COPY_METRONOME_WOODBLOCK, COPY_PHASE_ARMED,
    COPY_PHASE_COUNT_IN, COPY_PHASE_FINALIZING, COPY_PHASE_IDLE, COPY_PHASE_POST_ROLL,
    COPY_PHASE_PRE_ROLL, COPY_PHASE_PUNCH_WAIT, COPY_PHASE_RECORDING, COPY_POST_ROLL,
    COPY_PRE_ROLL, COPY_PUNCH_SECTION, COPY_STUDIO_TITLE,
};
use super::state::{
    MetronomePresetUi, RecordingPhaseUi, RecordingStudioLayout, RecordingStudioState,
};
use super::theme_bridge::RecordingStudioColors;

#[must_use]
pub fn push_punch_bar_commands(
    state: &RecordingStudioState,
    layout: &RecordingStudioLayout,
    colors: &RecordingStudioColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start = cmds.len();
    let r = layout.punch_bar_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: r,
        radii: [8.0; 4],
        fill: RecordingStudioColors::draw2d(colors.panel_bg),
        stroke: RecordingStudioColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(r.origin.x + 12.0, r.origin.y + 8.0, 220.0, 18.0),
        COPY_STUDIO_TITLE,
        13.0,
        RecordingStudioColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(r.origin.x + 236.0, r.origin.y + 9.0, 140.0, 16.0),
        COPY_PUNCH_SECTION,
        11.0,
        RecordingStudioColors::draw2d(colors.text_secondary),
    ));

    let phase_label = match state.punch.phase {
        RecordingPhaseUi::Idle => COPY_PHASE_IDLE,
        RecordingPhaseUi::Armed => COPY_PHASE_ARMED,
        RecordingPhaseUi::CountIn => COPY_PHASE_COUNT_IN,
        RecordingPhaseUi::PreRoll => COPY_PHASE_PRE_ROLL,
        RecordingPhaseUi::PunchWait => COPY_PHASE_PUNCH_WAIT,
        RecordingPhaseUi::Recording => COPY_PHASE_RECORDING,
        RecordingPhaseUi::PostRoll => COPY_PHASE_POST_ROLL,
        RecordingPhaseUi::Finalizing => COPY_PHASE_FINALIZING,
    };
    let phase_fill = match state.punch.phase {
        RecordingPhaseUi::Recording => colors.status_error,
        RecordingPhaseUi::Armed | RecordingPhaseUi::PunchWait => colors.status_warning,
        _ => colors.accent_soft,
    };
    let badge_rect = Rect::new(r.origin.x + r.size.x - 116.0, r.origin.y + 8.0, 104.0, 22.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: badge_rect,
        radii: [6.0; 4],
        fill: RecordingStudioColors::draw2d(phase_fill),
        stroke: RecordingStudioColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            badge_rect.origin.x + 10.0,
            badge_rect.origin.y + 4.0,
            84.0,
            14.0,
        ),
        phase_label,
        11.0,
        RecordingStudioColors::draw2d(colors.text_on_accent),
    ));

    let row_y = r.origin.y + 38.0;
    let chips: [(&str, bool); 5] = [
        (COPY_AUTO_PUNCH_IN, state.punch.auto_punch_in),
        (COPY_AUTO_PUNCH_OUT, state.punch.auto_punch_out),
        (COPY_PRE_ROLL, state.punch.pre_roll_bars > 0),
        (COPY_POST_ROLL, state.punch.post_roll_bars > 0),
        (COPY_COUNT_IN, state.punch.count_in_bars > 0),
    ];
    let mut cx = r.origin.x + 12.0;
    for (label, active) in chips {
        let chip_w = 82.0_f32;
        if cx + chip_w > r.origin.x + r.size.x - 220.0 {
            break;
        }
        let fill = if active {
            colors.accent_primary
        } else {
            colors.card_bg
        };
        let fg = if active {
            colors.text_on_accent
        } else {
            colors.text_secondary
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(cx, row_y, chip_w, 26.0),
            radii: [5.0; 4],
            fill: RecordingStudioColors::draw2d(fill),
            stroke: RecordingStudioColors::draw2d(colors.control_border),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(cx + 8.0, row_y + 6.0, chip_w - 16.0, 14.0),
            label,
            11.0,
            RecordingStudioColors::draw2d(fg),
        ));
        cx += chip_w + 6.0;
    }

    let metro_name = match state.punch.metronome_preset {
        MetronomePresetUi::Woodblock => COPY_METRONOME_WOODBLOCK,
        MetronomePresetUi::DigitalClick => COPY_METRONOME_CLICK,
        MetronomePresetUi::Rimshot => COPY_METRONOME_RIMSHOT,
    };
    let metro_x = (r.origin.x + r.size.x - 208.0).max(cx + 4.0);
    let metro_w = (r.origin.x + r.size.x - 12.0 - metro_x).max(60.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(metro_x, row_y, metro_w, 26.0),
        radii: [5.0; 4],
        fill: RecordingStudioColors::draw2d(colors.lcd_bg),
        stroke: RecordingStudioColors::draw2d(colors.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(metro_x + 8.0, row_y + 6.0, metro_w - 16.0, 14.0),
        format!("{COPY_METRONOME_LABEL}：{metro_name}"),
        11.0,
        RecordingStudioColors::draw2d(colors.lcd_digits),
    ));

    cmds.len() - start
}
