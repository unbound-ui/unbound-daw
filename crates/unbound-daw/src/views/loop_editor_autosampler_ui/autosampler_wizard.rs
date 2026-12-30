use unbound_ui::math::Rect;
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::loop_editor_autosampler_ui::copy::{
    COPY_BTN_CANCEL_CAPTURE, COPY_BTN_EXPORT_SFZ, COPY_BTN_START_CAPTURE, COPY_PARAM_KEY_RANGE,
    COPY_PARAM_PITCH_STEP, COPY_PARAM_ROUND_ROBIN, COPY_PARAM_SILENCE_TRIM,
    COPY_PARAM_SUSTAIN_TAIL, COPY_PARAM_VEL_LAYERS, COPY_SECTION_WIZARD, format_pitch_step,
    format_progress_summary, format_round_robin, format_silence_trim, format_sustain_tail,
    format_velocity_layers,
};
use crate::views::loop_editor_autosampler_ui::state::{
    AutoSamplerWizardPhase, AutoSamplerWizardVm, LoopEditorCanvasLayout,
};
use crate::views::loop_editor_autosampler_ui::theme_bridge::LoopEditorThemeBridge;

pub fn append_autosampler_wizard_commands(
    vm: &AutoSamplerWizardVm,
    layout: &LoopEditorCanvasLayout,
    bridge: &LoopEditorThemeBridge,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let before = cmds.len();
    let rect = layout.wizard_section;
    let pad = 12.0_f32;

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: LoopEditorThemeBridge::draw(bridge.card_bg),
        stroke: LoopEditorThemeBridge::draw(bridge.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + pad, rect.origin.y + 10.0, 140.0, 18.0),
        COPY_SECTION_WIZARD,
        12.5,
        LoopEditorThemeBridge::draw(bridge.text_primary),
    ));

    let phase_color = match vm.phase {
        AutoSamplerWizardPhase::Capturing | AutoSamplerWizardPhase::TrimmingAndTuning => {
            bridge.status_warn
        }
        AutoSamplerWizardPhase::Completed => bridge.status_ok,
        AutoSamplerWizardPhase::Cancelled => bridge.status_error,
        AutoSamplerWizardPhase::Configuring => bridge.accent_primary,
    };
    let phase_w = 104.0_f32;
    let phase_rect = Rect::new(
        rect.origin.x + rect.size.x - pad - phase_w,
        rect.origin.y + 8.0,
        phase_w,
        20.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: phase_rect,
        radii: [4.0; 4],
        fill: LoopEditorThemeBridge::draw(bridge.control_bg),
        stroke: LoopEditorThemeBridge::draw(phase_color),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            phase_rect.origin.x + 8.0,
            phase_rect.origin.y + 3.0,
            phase_w - 16.0,
            14.0,
        ),
        vm.phase.label_zh(),
        10.0,
        LoopEditorThemeBridge::draw(bridge.text_primary),
    ));

    let range_val = format!("{}–{}", vm.low_key_label, vm.high_key_label);
    let step_val = format_pitch_step(vm.pitch_step_semitones);
    let vel_val = format_velocity_layers(vm.velocity_layer_count);
    let rr_val = format_round_robin(vm.round_robin_takes);
    let sustain_val = format_sustain_tail(vm.sustain_ms, vm.tail_ms);
    let trim_val = format_silence_trim(vm.auto_trim_db);

    let cells = [
        (COPY_PARAM_KEY_RANGE, range_val.as_str()),
        (COPY_PARAM_PITCH_STEP, step_val.as_str()),
        (COPY_PARAM_VEL_LAYERS, vel_val.as_str()),
        (COPY_PARAM_ROUND_ROBIN, rr_val.as_str()),
        (COPY_PARAM_SUSTAIN_TAIL, sustain_val.as_str()),
        (COPY_PARAM_SILENCE_TRIM, trim_val.as_str()),
    ];

    let grid_x = rect.origin.x + pad;
    let grid_y = rect.origin.y + 36.0;
    let grid_w = (rect.size.x - pad * 2.0).max(120.0);
    let gap = 8.0_f32;
    let cols = 3usize;
    let cell_w = (grid_w - gap * (cols as f32 - 1.0)) / cols as f32;
    let cell_h = 44.0_f32;

    for (idx, (label, value)) in cells.iter().enumerate() {
        let row = idx / cols;
        let col = idx % cols;
        let cx = grid_x + col as f32 * (cell_w + gap);
        let cy = grid_y + row as f32 * (cell_h + gap);
        let cell_rect = Rect::new(cx, cy, cell_w, cell_h);

        cmds.push(Draw2dCommand::RoundedRect {
            rect: cell_rect,
            radii: [5.0; 4],
            fill: LoopEditorThemeBridge::draw(bridge.recess_bg),
            stroke: LoopEditorThemeBridge::draw(bridge.border_subtle),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(cx + 8.0, cy + 5.0, cell_w - 16.0, 14.0),
            *label,
            10.0,
            LoopEditorThemeBridge::draw(bridge.text_secondary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(cx + 8.0, cy + 22.0, cell_w - 16.0, 16.0),
            *value,
            11.5,
            LoopEditorThemeBridge::draw(bridge.text_primary),
        ));
    }

    let prog_y = grid_y + cell_h * 2.0 + gap + 14.0;
    let prog_text = format_progress_summary(vm.completed_jobs, vm.total_jobs);
    cmds.push(Draw2dCommand::text(
        Rect::new(grid_x, prog_y, grid_w, 16.0),
        &prog_text,
        11.0,
        LoopEditorThemeBridge::draw(bridge.text_primary),
    ));

    let bar_y = prog_y + 20.0;
    let bar_h = 12.0_f32;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(grid_x, bar_y, grid_w, bar_h),
        radii: [5.0; 4],
        fill: LoopEditorThemeBridge::draw(bridge.progress_track_bg),
        stroke: LoopEditorThemeBridge::draw(bridge.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let fill_w = (grid_w * vm.progress_norm()).max(if vm.completed_jobs > 0 { 8.0 } else { 0.0 });
    if fill_w > 0.5 {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(grid_x, bar_y, fill_w.min(grid_w), bar_h),
            radii: [5.0; 4],
            fill: LoopEditorThemeBridge::draw(bridge.progress_fill),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }

    let summary_y = bar_y + bar_h + 10.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(grid_x, summary_y, grid_w, 16.0),
        &vm.current_job_summary_zh,
        10.5,
        LoopEditorThemeBridge::draw(bridge.text_secondary),
    ));

    let start_active = matches!(
        vm.phase,
        AutoSamplerWizardPhase::Configuring
            | AutoSamplerWizardPhase::Completed
            | AutoSamplerWizardPhase::Cancelled
    );
    let cancel_active = matches!(
        vm.phase,
        AutoSamplerWizardPhase::Capturing | AutoSamplerWizardPhase::TrimmingAndTuning
    );

    append_action_pill(
        layout.wizard_start_btn,
        COPY_BTN_START_CAPTURE,
        start_active,
        bridge,
        cmds,
    );
    append_action_pill(
        layout.wizard_cancel_btn,
        COPY_BTN_CANCEL_CAPTURE,
        cancel_active,
        bridge,
        cmds,
    );
    append_action_pill(
        layout.wizard_export_btn,
        COPY_BTN_EXPORT_SFZ,
        vm.phase == AutoSamplerWizardPhase::Completed,
        bridge,
        cmds,
    );

    cmds.len().saturating_sub(before)
}

fn append_action_pill(
    rect: Rect,
    label: &str,
    primary: bool,
    bridge: &LoopEditorThemeBridge,
    cmds: &mut Vec<Draw2dCommand>,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [5.0; 4],
        fill: LoopEditorThemeBridge::draw(if primary {
            bridge.control_active_bg
        } else {
            bridge.control_bg
        }),
        stroke: LoopEditorThemeBridge::draw(bridge.control_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 8.0,
            rect.origin.y + 6.0,
            (rect.size.x - 16.0).max(12.0),
            15.0,
        ),
        label,
        10.5,
        LoopEditorThemeBridge::draw(if primary {
            bridge.text_on_accent
        } else {
            bridge.text_primary
        }),
    ));
}
