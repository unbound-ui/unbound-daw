use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::loop_editor_autosampler_ui::copy::{
    COPY_ENV_SECTION, COPY_FILTER_SECTION, COPY_LEGATO_OFF, COPY_LEGATO_ON, COPY_MACRO_ATTACK,
    COPY_MACRO_CUTOFF, COPY_MACRO_DECAY, COPY_MACRO_GLIDE, COPY_MACRO_HOLD, COPY_MACRO_RELEASE,
    COPY_MACRO_RESONANCE, COPY_MACRO_SUSTAIN, COPY_SECTION_MACRO, filter_mode_label,
    format_macro_value_zh,
};
use crate::views::loop_editor_autosampler_ui::state::{
    FILTER_MODE_COUNT, LoopEditorCanvasLayout, SynthMacroControlVm, sanitize_unit,
};
use crate::views::loop_editor_autosampler_ui::theme_bridge::LoopEditorThemeBridge;

pub fn append_macro_panel_commands(
    vm: &SynthMacroControlVm,
    layout: &LoopEditorCanvasLayout,
    bridge: &LoopEditorThemeBridge,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let before = cmds.len();
    let rect = layout.macro_section;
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
        Rect::new(rect.origin.x + pad, rect.origin.y + 10.0, 150.0, 18.0),
        COPY_SECTION_MACRO,
        12.5,
        LoopEditorThemeBridge::draw(bridge.text_primary),
    ));

    let legato_rect = layout.legato_toggle_btn;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: legato_rect,
        radii: [4.0; 4],
        fill: LoopEditorThemeBridge::draw(if vm.legato_enabled {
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
            legato_rect.origin.x + 8.0,
            legato_rect.origin.y + 3.0,
            (legato_rect.size.x - 16.0).max(16.0),
            14.0,
        ),
        if vm.legato_enabled {
            COPY_LEGATO_ON
        } else {
            COPY_LEGATO_OFF
        },
        10.0,
        LoopEditorThemeBridge::draw(if vm.legato_enabled {
            bridge.text_on_accent
        } else {
            bridge.text_primary
        }),
    ));

    let env_rect = Rect::new(
        rect.origin.x + pad,
        rect.origin.y + 34.0,
        (rect.size.x - pad * 2.0).max(120.0),
        74.0,
    );
    append_ahdsr_preview(vm, env_rect, bridge, cmds);

    let filter_label_y = env_rect.origin.y + env_rect.size.y + 8.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + pad, filter_label_y + 3.0, 74.0, 15.0),
        COPY_FILTER_SECTION,
        10.5,
        LoopEditorThemeBridge::draw(bridge.text_secondary),
    ));

    for idx in 0..FILTER_MODE_COUNT {
        let mode_rect = layout.filter_mode_rects[idx as usize];
        let active = vm.filter_mode_index == idx;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: mode_rect,
            radii: [4.0; 4],
            fill: LoopEditorThemeBridge::draw(if active {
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
                mode_rect.origin.x + 6.0,
                mode_rect.origin.y + 3.0,
                (mode_rect.size.x - 12.0).max(12.0),
                14.0,
            ),
            filter_mode_label(idx),
            10.0,
            LoopEditorThemeBridge::draw(if active {
                bridge.text_on_accent
            } else {
                bridge.text_primary
            }),
        ));
    }

    let slider_labels = [
        COPY_MACRO_ATTACK,
        COPY_MACRO_HOLD,
        COPY_MACRO_DECAY,
        COPY_MACRO_SUSTAIN,
        COPY_MACRO_RELEASE,
        COPY_MACRO_CUTOFF,
        COPY_MACRO_RESONANCE,
        COPY_MACRO_GLIDE,
    ];

    for (idx, label) in slider_labels.iter().enumerate() {
        let slot_rect = layout.macro_slider_rects[idx];
        let val = vm.macro_value(idx as u8);
        let val_text = format_macro_value_zh(idx as u8, val);

        cmds.push(Draw2dCommand::text(
            Rect::new(
                slot_rect.origin.x,
                slot_rect.origin.y,
                slot_rect.size.x * 0.45,
                13.0,
            ),
            *label,
            10.0,
            LoopEditorThemeBridge::draw(bridge.text_secondary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                slot_rect.origin.x + slot_rect.size.x * 0.45,
                slot_rect.origin.y,
                slot_rect.size.x * 0.55,
                13.0,
            ),
            &val_text,
            10.0,
            LoopEditorThemeBridge::draw(bridge.text_primary),
        ));

        let track_y = slot_rect.origin.y + 16.0;
        let track_h = 6.0_f32;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(slot_rect.origin.x, track_y, slot_rect.size.x, track_h),
            radii: [3.0; 4],
            fill: LoopEditorThemeBridge::draw(bridge.progress_track_bg),
            stroke: LoopEditorThemeBridge::draw(bridge.border_subtle),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        let fill_w = (slot_rect.size.x * val).max(3.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                slot_rect.origin.x,
                track_y,
                fill_w.min(slot_rect.size.x),
                track_h,
            ),
            radii: [3.0; 4],
            fill: LoopEditorThemeBridge::draw(bridge.accent_primary),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        let knob_x = (slot_rect.origin.x + slot_rect.size.x * val).clamp(
            slot_rect.origin.x + 4.0,
            slot_rect.origin.x + slot_rect.size.x - 4.0,
        );
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(knob_x, track_y + track_h * 0.5),
            radius: 4.5,
            fill: LoopEditorThemeBridge::draw(bridge.env_node_fill),
            stroke: LoopEditorThemeBridge::draw(bridge.card_bg),
            stroke_width: 1.0,
            opacity: 1.0,
        });
    }

    cmds.len().saturating_sub(before)
}

fn append_ahdsr_preview(
    vm: &SynthMacroControlVm,
    rect: Rect,
    bridge: &LoopEditorThemeBridge,
    cmds: &mut Vec<Draw2dCommand>,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [5.0; 4],
        fill: LoopEditorThemeBridge::draw(bridge.wave_bg),
        stroke: LoopEditorThemeBridge::draw(bridge.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 8.0, rect.origin.y + 4.0, 96.0, 14.0),
        COPY_ENV_SECTION,
        9.5,
        LoopEditorThemeBridge::draw(bridge.text_secondary),
    ));

    let pad_x = 12.0_f32;
    let top_y = rect.origin.y + 18.0;
    let bot_y = rect.origin.y + rect.size.y - 10.0;
    let inner_w = (rect.size.x - pad_x * 2.0).max(40.0);
    let inner_h = (bot_y - top_y).max(16.0);

    let mid_y = top_y + inner_h * 0.5;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(rect.origin.x + pad_x, mid_y),
        end: Vec2::new(rect.origin.x + pad_x + inner_w, mid_y),
        color: LoopEditorThemeBridge::draw(bridge.wave_grid),
        width: 1.0,
        opacity: 0.55,
    });

    let a = sanitize_unit(vm.attack_norm);
    let h = sanitize_unit(vm.hold_norm);
    let d = sanitize_unit(vm.decay_norm);
    let s = sanitize_unit(vm.sustain_norm);
    let r = sanitize_unit(vm.release_norm);

    let w_a = inner_w * (0.06 + a * 0.16);
    let w_h = inner_w * (0.04 + h * 0.12);
    let w_d = inner_w * (0.08 + d * 0.18);
    let w_r = inner_w * (0.10 + r * 0.20);
    let w_s = (inner_w - w_a - w_h - w_d - w_r).max(inner_w * 0.12);
    let scale = inner_w / (w_a + w_h + w_d + w_s + w_r).max(1.0);

    let x0 = rect.origin.x + pad_x;
    let x1 = x0 + w_a * scale;
    let x2 = x1 + w_h * scale;
    let x3 = x2 + w_d * scale;
    let x4 = x3 + w_s * scale;
    let x5 = x4 + w_r * scale;
    let y_sustain = bot_y - s * inner_h;

    let pts = [
        Vec2::new(x0, bot_y),
        Vec2::new(x1, top_y),
        Vec2::new(x2, top_y),
        Vec2::new(x3, y_sustain),
        Vec2::new(x4, y_sustain),
        Vec2::new(x5, bot_y),
    ];

    for seg in 0..5 {
        cmds.push(Draw2dCommand::Line {
            start: pts[seg],
            end: pts[seg + 1],
            color: LoopEditorThemeBridge::draw(bridge.env_curve_stroke),
            width: 2.0,
            opacity: 1.0,
        });
    }

    for pt in &pts[1..5] {
        cmds.push(Draw2dCommand::Circle {
            center: *pt,
            radius: 3.5,
            fill: LoopEditorThemeBridge::draw(bridge.env_node_fill),
            stroke: LoopEditorThemeBridge::draw(bridge.wave_bg),
            stroke_width: 1.0,
            opacity: 1.0,
        });
    }
}
