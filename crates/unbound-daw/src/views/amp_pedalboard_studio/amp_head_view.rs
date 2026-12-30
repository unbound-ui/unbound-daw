use std::f32::consts::PI;

use unbound_app::Edges;
use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, TextStyle, ViewBuilder,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::amp_pedalboard_studio::state::{
    AmpKnobKind, AmpPedalboardStudioState, AmpStudioAction, AmpStudioViewportMetrics,
    AmpTopologyKind, COPY_ACC_AMP_CANVAS, COPY_BTN_AMP_ACTIVE, COPY_BTN_AMP_BYPASS,
    COPY_BTN_BRIGHT_OFF, COPY_BTN_BRIGHT_ON, COPY_BTN_GATE_OFF, COPY_BTN_GATE_ON,
    COPY_LABEL_SAG_METER, COPY_LABEL_TUBE_GLOW, COPY_SECTION_AMP_HEAD, KEY_AMP_BRIGHT_BTN,
    KEY_AMP_BYPASS_BTN, KEY_AMP_GATE_BTN, KEY_AMP_HEAD_CANVAS, KEY_AMP_HEAD_PANEL, KEY_AMP_OS_BTN,
    KEY_AMP_TOPO_BTN_BASE, amp_studio_key, indexed_amp_key, palette_for_theme,
};

const KNOB_ARC_SEGMENTS: usize = 12;
const SAG_BAR_SEGMENTS: usize = 12;
const TUBE_COUNT: usize = 4;

pub fn build_amp_head_canvas_commands(
    state: &AmpPedalboardStudioState,
    canvas_size: Vec2,
    compact: bool,
) -> Vec<Draw2dCommand> {
    let palette = palette_for_theme(state.theme);
    let w = canvas_size.x.max(360.0);
    let h = canvas_size.y.max(210.0);
    let mut cmds = Vec::with_capacity(140);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [10.0; 4],
        fill: palette.surface.raised.to_draw2d(),
        stroke: palette.border.strong.to_draw2d(),
        stroke_width: 1.6,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(8.0, 8.0, w - 16.0, 56.0),
        radii: [6.0; 4],
        fill: palette.lcd.background.to_draw2d(),
        stroke: palette.lcd.border.to_draw2d(),
        stroke_width: 1.2,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(18.0, 14.0, w * 0.56, 20.0),
        format!("箱头：{}", state.amp_topology.label()),
        if compact { 13.0 } else { 15.0 },
        palette.lcd.primary_digits.to_draw2d(),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(18.0, 36.0, w * 0.62, 16.0),
        state.amp_topology.subtitle(),
        10.5,
        palette.lcd.secondary_label.to_draw2d(),
    ));

    let tube_area_x = w - 148.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(tube_area_x - 10.0, 12.0, 142.0, 14.0),
        COPY_LABEL_TUBE_GLOW,
        10.0,
        palette.lcd.secondary_label.to_draw2d(),
    ));

    let glow = state.tube_filament_glow.clamp(0.0, 1.0);
    for idx in 0..TUBE_COUNT {
        let cx = tube_area_x + 14.0 + idx as f32 * 30.0;
        let cy = 42.0;
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(cx, cy),
            radius: 11.5,
            fill: palette.meter.amber.to_draw2d(),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: if state.amp_bypassed {
                0.08
            } else {
                0.16 + glow * 0.34
            },
        });
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(cx, cy),
            radius: 7.2,
            fill: palette.surface.sunken.to_draw2d(),
            stroke: palette.border.subtle.to_draw2d(),
            stroke_width: 1.2,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(cx, cy),
            radius: 3.6,
            fill: if state.amp_bypassed {
                palette.meter.segment_off.to_draw2d()
            } else {
                palette.lcd.active_glow.to_draw2d()
            },
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: if state.amp_bypassed {
                0.5
            } else {
                0.55 + glow * 0.45
            },
        });
    }

    let faceplate_y = 72.0;
    let faceplate_h = (h - faceplate_y - 52.0).max(88.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(8.0, faceplate_y, w - 16.0, faceplate_h),
        radii: [6.0; 4],
        fill: palette.surface.sunken.to_draw2d(),
        stroke: palette.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let knob_count = AmpKnobKind::ALL.len();
    let knob_slot_w = (w - 32.0) / knob_count as f32;
    let knob_radius = if compact { 18.0 } else { 22.0 };
    let knob_cy = faceplate_y + faceplate_h * 0.46;
    let start_angle = 0.75 * PI;
    let sweep_angle = 1.5 * PI;

    for (idx, kind) in AmpKnobKind::ALL.iter().copied().enumerate() {
        let value = state.knob_value(kind).clamp(0.0, 1.0);
        let cx = 16.0 + knob_slot_w * (idx as f32 + 0.5);
        let center = Vec2::new(cx, knob_cy);

        let mut track_pts = Vec::with_capacity(KNOB_ARC_SEGMENTS + 1);
        for step in 0..=KNOB_ARC_SEGMENTS {
            let t = step as f32 / KNOB_ARC_SEGMENTS as f32;
            let angle = start_angle + sweep_angle * t;
            track_pts.push(Vec2::new(
                center.x + (knob_radius + 4.0) * angle.cos(),
                center.y + (knob_radius + 4.0) * angle.sin(),
            ));
        }
        cmds.push(Draw2dCommand::Polyline {
            points: track_pts,
            color: palette.meter.track_bg.to_draw2d(),
            width: 3.0,
            closed: false,
            opacity: 1.0,
        });

        let active_steps =
            ((value * KNOB_ARC_SEGMENTS as f32).ceil() as usize).clamp(1, KNOB_ARC_SEGMENTS);
        let mut active_pts = Vec::with_capacity(active_steps + 1);
        for step in 0..=active_steps {
            let t = value * (step as f32 / active_steps as f32);
            let angle = start_angle + sweep_angle * t;
            active_pts.push(Vec2::new(
                center.x + (knob_radius + 4.0) * angle.cos(),
                center.y + (knob_radius + 4.0) * angle.sin(),
            ));
        }
        cmds.push(Draw2dCommand::Polyline {
            points: active_pts,
            color: if state.amp_bypassed {
                palette.text.disabled.to_draw2d()
            } else {
                palette.accent.primary.to_draw2d()
            },
            width: 3.2,
            closed: false,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::Circle {
            center,
            radius: knob_radius - 1.5,
            fill: palette.surface.raised.to_draw2d(),
            stroke: palette.border.strong.to_draw2d(),
            stroke_width: 1.4,
            opacity: 1.0,
        });

        let pointer_angle = start_angle + sweep_angle * value;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(
                center.x + (knob_radius * 0.25) * pointer_angle.cos(),
                center.y + (knob_radius * 0.25) * pointer_angle.sin(),
            ),
            end: Vec2::new(
                center.x + (knob_radius * 0.78) * pointer_angle.cos(),
                center.y + (knob_radius * 0.78) * pointer_angle.sin(),
            ),
            color: palette.text.primary.to_draw2d(),
            width: 2.2,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::text(
            Rect::new(
                cx - knob_slot_w * 0.48,
                faceplate_y + 4.0,
                knob_slot_w * 0.96,
                15.0,
            ),
            kind.label(),
            10.5,
            palette.text.secondary.to_draw2d(),
        ));

        let readout = format!("{}%", (value * 100.0).round() as i32);
        cmds.push(Draw2dCommand::text(
            Rect::new(
                cx - knob_slot_w * 0.46,
                knob_cy + knob_radius + 7.0,
                knob_slot_w * 0.92,
                15.0,
            ),
            readout,
            10.0,
            palette.text.primary.to_draw2d(),
        ));
    }

    let meter_y = h - 42.0;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(8.0, meter_y, w - 16.0, 34.0),
        radii: [6.0; 4],
        fill: palette.surface.sunken.to_draw2d(),
        stroke: palette.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(16.0, meter_y + 9.0, 96.0, 16.0),
        COPY_LABEL_SAG_METER,
        11.0,
        palette.text.secondary.to_draw2d(),
    ));

    let seg_start_x = 114.0;
    let seg_area_w = (w - seg_start_x - 76.0).max(80.0);
    let seg_gap = 3.0;
    let seg_w = ((seg_area_w - seg_gap * (SAG_BAR_SEGMENTS as f32 - 1.0))
        / SAG_BAR_SEGMENTS as f32)
        .max(4.0);
    let lit_count = ((state.sag_meter_level.clamp(0.0, 1.0) * SAG_BAR_SEGMENTS as f32).round()
        as usize)
        .min(SAG_BAR_SEGMENTS);

    for seg in 0..SAG_BAR_SEGMENTS {
        let sx = seg_start_x + seg as f32 * (seg_w + seg_gap);
        let fill = if seg < lit_count && !state.amp_bypassed {
            if seg >= SAG_BAR_SEGMENTS - 2 {
                palette.meter.red.to_draw2d()
            } else if seg >= SAG_BAR_SEGMENTS - 5 {
                palette.meter.amber.to_draw2d()
            } else {
                palette.meter.green.to_draw2d()
            }
        } else {
            palette.meter.segment_off.to_draw2d()
        };
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(sx, meter_y + 9.0, seg_w, 16.0),
            fill,
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }

    cmds.push(Draw2dCommand::text(
        Rect::new(w - 66.0, meter_y + 9.0, 52.0, 16.0),
        format!("{}%", (state.sag_meter_level * 100.0).round() as i32),
        11.0,
        palette.text.primary.to_draw2d(),
    ));

    cmds
}

pub fn build_amp_head_panel(
    state: &AmpPedalboardStudioState,
    metrics: AmpStudioViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let panel_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.amp_head_canvas_size.x + 16.0))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(8.0, 6.0, 8.0, 6.0))
        .gap(6.0);

    view.container(KEY_AMP_HEAD_PANEL, panel_desc, |panel| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        panel.container(amp_studio_key("daw_amp_head_header"), header_desc, |row| {
            row.text(
                amp_studio_key("daw_amp_head_title"),
                COPY_SECTION_AMP_HEAD,
                TextStyle::sized(13.0),
            );
            row.badge(
                amp_studio_key("daw_amp_os_badge"),
                BadgeDesc::label(state.oversampling.label()),
            );
            let bypass_label = if state.amp_bypassed {
                COPY_BTN_AMP_BYPASS
            } else {
                COPY_BTN_AMP_ACTIVE
            };
            let bypass_btn = ButtonDesc::new(Rect::ZERO, bypass_label)
                .with_variant(if state.amp_bypassed {
                    ButtonVariant::Subtle
                } else {
                    ButtonVariant::Primary
                })
                .compact()
                .with_accessible_name(bypass_label);
            row.button_action(
                KEY_AMP_BYPASS_BTN,
                bypass_btn,
                AmpStudioAction::ToggleAmpBypass,
            );
        });

        let topo_row_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(4.0);
        panel.container(amp_studio_key("daw_amp_topo_row"), topo_row_desc, |row| {
            for (idx, topo) in AmpTopologyKind::ALL.iter().copied().enumerate() {
                let selected = state.amp_topology == topo;
                let btn = ButtonDesc::new(Rect::ZERO, topo.label())
                    .with_variant(if selected {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(format!("切换箱头模型 {}", topo.label()));
                row.button_action(
                    indexed_amp_key(KEY_AMP_TOPO_BTN_BASE, idx),
                    btn,
                    AmpStudioAction::SelectTopology(topo),
                );
            }
        });

        let switch_row_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(4.0);
        panel.container(
            amp_studio_key("daw_amp_switch_row"),
            switch_row_desc,
            |row| {
                let os_btn = ButtonDesc::new(Rect::ZERO, state.oversampling.label())
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name("切换过采样抗混叠倍率");
                row.button_action(KEY_AMP_OS_BTN, os_btn, AmpStudioAction::CycleOversampling);

                let bright_label = if state.bright_switch {
                    COPY_BTN_BRIGHT_ON
                } else {
                    COPY_BTN_BRIGHT_OFF
                };
                let bright_btn = ButtonDesc::new(Rect::ZERO, bright_label)
                    .with_variant(if state.bright_switch {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(bright_label);
                row.button_action(
                    KEY_AMP_BRIGHT_BTN,
                    bright_btn,
                    AmpStudioAction::ToggleBrightSwitch,
                );

                let gate_label = if state.noise_gate_enabled {
                    COPY_BTN_GATE_ON
                } else {
                    COPY_BTN_GATE_OFF
                };
                let gate_btn = ButtonDesc::new(Rect::ZERO, gate_label)
                    .with_variant(if state.noise_gate_enabled {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(gate_label);
                row.button_action(KEY_AMP_GATE_BTN, gate_btn, AmpStudioAction::ToggleNoiseGate);
            },
        );

        let cmds =
            build_amp_head_canvas_commands(state, metrics.amp_head_canvas_size, metrics.compact);
        panel.canvas_draw_list(
            KEY_AMP_HEAD_CANVAS,
            Some(metrics.amp_head_canvas_size),
            cmds,
        );
        panel.declare_semantic(KEY_AMP_HEAD_CANVAS, Role::Group, COPY_ACC_AMP_CANVAS);
    });
}
