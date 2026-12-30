use std::f32::consts::PI;

use unbound_app::Edges;
use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, TextStyle, ViewBuilder,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::tape_machine_ui::copy::{
    COPY_ACC_KNOBS_CANVAS, COPY_AUTO_GAIN_OFF, COPY_AUTO_GAIN_ON, COPY_BYPASS_ACTIVE,
    COPY_BYPASS_ENGAGED, COPY_CALIB_LABEL, COPY_COPY_TO_OTHER_SLOT, COPY_EQ_STD_LABEL,
    COPY_FORMULA_LABEL, COPY_HINT_FINE_TUNE, COPY_PRESET_LABEL_PREFIX, COPY_PRESET_NEXT,
    COPY_PRESET_PREV, COPY_SECTION_CONTROLS, COPY_SLOT_A, COPY_SLOT_B, COPY_SPEED_LABEL,
    COPY_WORKBENCH_SUBTITLE, COPY_WORKBENCH_TITLE,
};
use crate::views::tape_machine_ui::state::{
    KEY_TAPE_AUTO_GAIN_BTN, KEY_TAPE_BYPASS_BTN, KEY_TAPE_CALIB_BTN_BASE, KEY_TAPE_CONTROLS_PANEL,
    KEY_TAPE_COPY_SLOT_BTN, KEY_TAPE_EQ_STD_BTN_BASE, KEY_TAPE_FORMULA_BTN_BASE,
    KEY_TAPE_KNOBS_CANVAS, KEY_TAPE_PRESET_NEXT_BTN, KEY_TAPE_PRESET_PREV_BTN, KEY_TAPE_SLOT_A_BTN,
    KEY_TAPE_SLOT_B_BTN, KEY_TAPE_SPEED_BTN_BASE, KEY_TAPE_TOP_BAR, TapeAbSlot,
    TapeCalibrationLevel, TapeEqStandard, TapeFormulaKind, TapeKnobKind, TapeMachineAction,
    TapeMachineUiState, TapeMachineViewportMetrics, TapeSpeedIps, indexed_tape_key, tape_ui_key,
};
use crate::views::tape_machine_ui::theme_bridge::TapeThemeBridge;

const KNOB_ARC_SEGMENTS: usize = 12;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TapeKnobLayout {
    pub kind: TapeKnobKind,
    pub center: Vec2,
    pub radius: f32,
    pub bounds: Rect,
}

#[must_use]
pub fn compute_knob_layouts(canvas_size: Vec2, compact: bool) -> [TapeKnobLayout; 8] {
    let w = canvas_size.x.max(480.0);
    let h = canvas_size.y.max(120.0);
    let pad_x = 16.0;
    let slot_w = (w - pad_x * 2.0) / TapeKnobKind::ALL.len() as f32;
    let radius = ((slot_w * 0.28).min(h * 0.23)).clamp(16.0, if compact { 22.0 } else { 27.0 });
    let cy = h * 0.48;

    let mut out = [TapeKnobLayout {
        kind: TapeKnobKind::InputDrive,
        center: Vec2::ZERO,
        radius,
        bounds: Rect::ZERO,
    }; 8];

    for (idx, kind) in TapeKnobKind::ALL.iter().copied().enumerate() {
        let cx = pad_x + slot_w * (idx as f32 + 0.5);
        out[idx] = TapeKnobLayout {
            kind,
            center: Vec2::new(cx, cy),
            radius,
            bounds: Rect::new(cx - slot_w * 0.48, 8.0, slot_w * 0.96, h - 16.0),
        };
    }

    out
}

#[must_use]
pub fn hit_test_knob(canvas_size: Vec2, compact: bool, point: Vec2) -> Option<TapeKnobKind> {
    let layouts = compute_knob_layouts(canvas_size, compact);
    for layout in layouts {
        let r = layout.bounds;
        if point.x >= r.origin.x
            && point.x <= r.origin.x + r.size.x
            && point.y >= r.origin.y
            && point.y <= r.origin.y + r.size.y
        {
            return Some(layout.kind);
        }
    }
    None
}

#[must_use]
pub fn build_controls_knob_canvas_commands(
    state: &TapeMachineUiState,
    canvas_size: Vec2,
    compact: bool,
) -> Vec<Draw2dCommand> {
    let bridge = TapeThemeBridge::from_theme_id(state.theme_id);
    let w = canvas_size.x.max(480.0);
    let h = canvas_size.y.max(120.0);
    let mut cmds = Vec::with_capacity(110);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [10.0; 4],
        fill: TapeThemeBridge::draw(bridge.panel_bg),
        stroke: TapeThemeBridge::draw(bridge.border_strong),
        stroke_width: 1.4,
        opacity: 1.0,
    });

    let layouts = compute_knob_layouts(canvas_size, compact);
    let start_angle = 0.75 * PI;
    let sweep_angle = 1.5 * PI;

    for layout in layouts {
        let kind = layout.kind;
        let raw_val = state.params.knob_value(kind);
        let norm = kind.normalize(raw_val);
        let center = layout.center;
        let radius = layout.radius;
        let arc_r = radius + 5.0;

        let mut track_pts = Vec::with_capacity(KNOB_ARC_SEGMENTS + 1);
        for step in 0..=KNOB_ARC_SEGMENTS {
            let t = step as f32 / KNOB_ARC_SEGMENTS as f32;
            let a = start_angle + sweep_angle * t;
            track_pts.push(Vec2::new(
                center.x + arc_r * a.cos(),
                center.y + arc_r * a.sin(),
            ));
        }
        cmds.push(Draw2dCommand::Polyline {
            points: track_pts,
            color: TapeThemeBridge::draw(bridge.knob_track),
            width: 3.0,
            closed: false,
            opacity: 1.0,
        });

        let (arc_start, arc_end) = if kind.is_bipolar() {
            let mid = kind.normalize(0.0);
            if norm >= mid {
                (mid, norm)
            } else {
                (norm, mid)
            }
        } else {
            (0.0, norm)
        };
        let span = (arc_end - arc_start).abs();
        let active_steps =
            ((span * KNOB_ARC_SEGMENTS as f32).ceil() as usize).clamp(1, KNOB_ARC_SEGMENTS);
        let mut active_pts = Vec::with_capacity(active_steps + 1);
        for step in 0..=active_steps {
            let t = arc_start + (arc_end - arc_start) * (step as f32 / active_steps as f32);
            let a = start_angle + sweep_angle * t;
            active_pts.push(Vec2::new(
                center.x + arc_r * a.cos(),
                center.y + arc_r * a.sin(),
            ));
        }
        cmds.push(Draw2dCommand::Polyline {
            points: active_pts,
            color: TapeThemeBridge::draw(if state.bypassed {
                bridge.knob_disabled
            } else {
                bridge.knob_active
            }),
            width: 3.4,
            closed: false,
            opacity: 1.0,
        });

        let is_highlighted = state.selected_knob == kind || state.editing_knob == Some(kind);
        cmds.push(Draw2dCommand::Circle {
            center,
            radius,
            fill: TapeThemeBridge::draw(bridge.knob_body),
            stroke: TapeThemeBridge::draw(if is_highlighted {
                bridge.focus_ring
            } else {
                bridge.knob_rim
            }),
            stroke_width: if is_highlighted { 2.0 } else { 1.4 },
            opacity: 1.0,
        });

        let pointer_angle = start_angle + sweep_angle * norm;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(
                center.x + (radius * 0.25) * pointer_angle.cos(),
                center.y + (radius * 0.25) * pointer_angle.sin(),
            ),
            end: Vec2::new(
                center.x + (radius * 0.80) * pointer_angle.cos(),
                center.y + (radius * 0.80) * pointer_angle.sin(),
            ),
            color: TapeThemeBridge::draw(if state.bypassed {
                bridge.knob_disabled
            } else {
                bridge.knob_pointer
            }),
            width: 2.2,
            opacity: 1.0,
        });

        let label_rect = Rect::new(
            layout.bounds.origin.x + 2.0,
            10.0,
            layout.bounds.size.x - 4.0,
            16.0,
        );
        cmds.push(Draw2dCommand::text(
            label_rect,
            kind.label(),
            if compact { 10.0 } else { 11.0 },
            TapeThemeBridge::draw(bridge.text_primary),
        ));

        let readout_y = center.y + radius + 12.0;
        let readout_text = if state.editing_knob == Some(kind) {
            format!("[{}]", state.inline_input_buffer)
        } else {
            kind.format_value(raw_val)
        };
        cmds.push(Draw2dCommand::text(
            Rect::new(
                layout.bounds.origin.x + 2.0,
                readout_y,
                layout.bounds.size.x - 4.0,
                16.0,
            ),
            readout_text,
            if compact { 9.5 } else { 10.5 },
            TapeThemeBridge::draw(if state.editing_knob == Some(kind) {
                bridge.accent_primary
            } else {
                bridge.lcd_digits
            }),
        ));
    }

    cmds.push(Draw2dCommand::text(
        Rect::new(14.0, h - 18.0, w - 28.0, 14.0),
        COPY_HINT_FINE_TUNE,
        9.5,
        TapeThemeBridge::draw(bridge.text_secondary),
    ));

    cmds
}

pub fn build_top_toolbar(
    state: &TapeMachineUiState,
    metrics: TapeMachineViewportMetrics,
    parent: &mut ViewBuilder<'_>,
) {
    let top_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(10.0, 6.0, 10.0, 6.0))
        .gap(8.0);

    parent.container(KEY_TAPE_TOP_BAR, top_desc, |bar| {
        bar.text(
            tape_ui_key("daw_tape_title"),
            COPY_WORKBENCH_TITLE,
            TextStyle::sized(if metrics.compact { 14.0 } else { 16.0 }),
        );
        if !metrics.compact {
            bar.badge(
                tape_ui_key("daw_tape_subtitle"),
                BadgeDesc::label(COPY_WORKBENCH_SUBTITLE),
            );
        }

        let prev_btn = ButtonDesc::new(Rect::ZERO, COPY_PRESET_PREV)
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name(COPY_PRESET_PREV);
        bar.button_action(
            KEY_TAPE_PRESET_PREV_BTN,
            prev_btn,
            TapeMachineAction::CyclePresetPrev,
        );

        bar.badge(
            tape_ui_key("daw_tape_preset_badge"),
            BadgeDesc::label(format!(
                "{}：{}",
                COPY_PRESET_LABEL_PREFIX,
                state.active_preset_name()
            )),
        );

        let next_btn = ButtonDesc::new(Rect::ZERO, COPY_PRESET_NEXT)
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name(COPY_PRESET_NEXT);
        bar.button_action(
            KEY_TAPE_PRESET_NEXT_BTN,
            next_btn,
            TapeMachineAction::CyclePresetNext,
        );

        let slot_a_btn = ButtonDesc::new(Rect::ZERO, COPY_SLOT_A)
            .with_variant(if state.active_slot == TapeAbSlot::SlotA {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Subtle
            })
            .compact()
            .with_accessible_name(COPY_SLOT_A);
        bar.button_action(
            KEY_TAPE_SLOT_A_BTN,
            slot_a_btn,
            TapeMachineAction::SelectAbSlot(TapeAbSlot::SlotA),
        );

        let slot_b_btn = ButtonDesc::new(Rect::ZERO, COPY_SLOT_B)
            .with_variant(if state.active_slot == TapeAbSlot::SlotB {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Subtle
            })
            .compact()
            .with_accessible_name(COPY_SLOT_B);
        bar.button_action(
            KEY_TAPE_SLOT_B_BTN,
            slot_b_btn,
            TapeMachineAction::SelectAbSlot(TapeAbSlot::SlotB),
        );

        let copy_btn = ButtonDesc::new(Rect::ZERO, COPY_COPY_TO_OTHER_SLOT)
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name(COPY_COPY_TO_OTHER_SLOT);
        bar.button_action(
            KEY_TAPE_COPY_SLOT_BTN,
            copy_btn,
            TapeMachineAction::CopyActiveSlotToOther,
        );

        let bypass_label = if state.bypassed {
            COPY_BYPASS_ENGAGED
        } else {
            COPY_BYPASS_ACTIVE
        };
        let bypass_btn = ButtonDesc::new(Rect::ZERO, bypass_label)
            .with_variant(if state.bypassed {
                ButtonVariant::Subtle
            } else {
                ButtonVariant::Primary
            })
            .compact()
            .with_accessible_name(bypass_label);
        bar.button_action(
            KEY_TAPE_BYPASS_BTN,
            bypass_btn,
            TapeMachineAction::ToggleBypass,
        );

        let auto_gain_label = if state.auto_gain_comp {
            COPY_AUTO_GAIN_ON
        } else {
            COPY_AUTO_GAIN_OFF
        };
        let auto_gain_btn = ButtonDesc::new(Rect::ZERO, auto_gain_label)
            .with_variant(if state.auto_gain_comp {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Subtle
            })
            .compact()
            .with_accessible_name(auto_gain_label);
        bar.button_action(
            KEY_TAPE_AUTO_GAIN_BTN,
            auto_gain_btn,
            TapeMachineAction::ToggleAutoGainComp,
        );
    });
}

pub fn build_controls_panel(
    state: &TapeMachineUiState,
    metrics: TapeMachineViewportMetrics,
    parent: &mut ViewBuilder<'_>,
) {
    let panel_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(10.0, 8.0, 10.0, 8.0))
        .gap(6.0);

    parent.container(KEY_TAPE_CONTROLS_PANEL, panel_desc, |panel| {
        let selector_row_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        panel.container(
            tape_ui_key("daw_tape_selector_row"),
            selector_row_desc,
            |row| {
                row.text(
                    tape_ui_key("daw_tape_controls_title"),
                    COPY_SECTION_CONTROLS,
                    TextStyle::sized(if metrics.compact { 12.0 } else { 13.0 }),
                );

                row.badge(
                    tape_ui_key("daw_tape_speed_lbl"),
                    BadgeDesc::label(COPY_SPEED_LABEL),
                );
                for (idx, speed) in TapeSpeedIps::ALL.iter().copied().enumerate() {
                    let selected = state.params.speed == speed;
                    let btn = ButtonDesc::new(Rect::ZERO, speed.label())
                        .with_variant(if selected {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Subtle
                        })
                        .compact()
                        .with_accessible_name(format!("{} {}", COPY_SPEED_LABEL, speed.label()));
                    row.button_action(
                        indexed_tape_key(KEY_TAPE_SPEED_BTN_BASE, idx),
                        btn,
                        TapeMachineAction::SelectSpeed(speed),
                    );
                }

                row.badge(
                    tape_ui_key("daw_tape_formula_lbl"),
                    BadgeDesc::label(COPY_FORMULA_LABEL),
                );
                for (idx, formula) in TapeFormulaKind::ALL.iter().copied().enumerate() {
                    let selected = state.params.formula == formula;
                    let label = if metrics.compact {
                        formula.short_label()
                    } else {
                        formula.label()
                    };
                    let btn = ButtonDesc::new(Rect::ZERO, label)
                        .with_variant(if selected {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Subtle
                        })
                        .compact()
                        .with_accessible_name(formula.label());
                    row.button_action(
                        indexed_tape_key(KEY_TAPE_FORMULA_BTN_BASE, idx),
                        btn,
                        TapeMachineAction::SelectFormula(formula),
                    );
                }
            },
        );

        let calib_row_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        panel.container(tape_ui_key("daw_tape_calib_row"), calib_row_desc, |row| {
            row.badge(
                tape_ui_key("daw_tape_eq_std_lbl"),
                BadgeDesc::label(COPY_EQ_STD_LABEL),
            );
            for (idx, std) in TapeEqStandard::ALL.iter().copied().enumerate() {
                let selected = state.params.eq_standard == std;
                let btn = ButtonDesc::new(Rect::ZERO, std.label())
                    .with_variant(if selected {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(std.label());
                row.button_action(
                    indexed_tape_key(KEY_TAPE_EQ_STD_BTN_BASE, idx),
                    btn,
                    TapeMachineAction::SelectEqStandard(std),
                );
            }

            row.badge(
                tape_ui_key("daw_tape_calib_lbl"),
                BadgeDesc::label(COPY_CALIB_LABEL),
            );
            for (idx, cal) in TapeCalibrationLevel::ALL.iter().copied().enumerate() {
                let selected = state.params.calibration == cal;
                let btn = ButtonDesc::new(Rect::ZERO, cal.label())
                    .with_variant(if selected {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(format!("{} {}", COPY_CALIB_LABEL, cal.label()));
                row.button_action(
                    indexed_tape_key(KEY_TAPE_CALIB_BTN_BASE, idx),
                    btn,
                    TapeMachineAction::SelectCalibration(cal),
                );
            }

            row.badge(
                tape_ui_key("daw_tape_status_badge"),
                BadgeDesc::label(state.status_notice.clone()),
            );
        });

        let cmds = build_controls_knob_canvas_commands(
            state,
            metrics.controls_canvas_size,
            metrics.compact,
        );
        panel.canvas_draw_list(
            KEY_TAPE_KNOBS_CANVAS,
            Some(metrics.controls_canvas_size),
            cmds,
        );
        panel.declare_semantic(KEY_TAPE_KNOBS_CANVAS, Role::Group, COPY_ACC_KNOBS_CANVAS);
    });
}
