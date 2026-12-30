use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, TextStyle,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_daw_core::midi_fx::{MAX_MIDI_FX_SLOTS, MidiFxKind, MidiFxParams, MidiFxSlot};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::midi_fx_rack::copy::{
    COPY_ACC_PANEL_ROOT, COPY_ACC_SIGNAL_CANVAS, COPY_ADD_TOOLBAR_TITLE, COPY_CLEAR_RACK,
    COPY_EMPTY_RACK_HINT, COPY_GLOBAL_ACTIVE, COPY_GLOBAL_BYPASSED, COPY_PANEL_SUBTITLE,
    COPY_PANEL_TITLE, COPY_PARAM_CHORD_PRESET, COPY_PARAM_CURVE_AMOUNT, COPY_PARAM_CURVE_MODE,
    COPY_PARAM_DECAY, COPY_PARAM_FIXED_VEL, COPY_PARAM_GATE, COPY_PARAM_HOLD, COPY_PARAM_INVERSION,
    COPY_PARAM_MAX_REPEATS, COPY_PARAM_MODE, COPY_PARAM_OCTAVES, COPY_PARAM_OUT_MAX,
    COPY_PARAM_OUT_MIN, COPY_PARAM_RANDOMIZE, COPY_PARAM_RATE, COPY_PARAM_ROOT, COPY_PARAM_SCALE,
    COPY_PARAM_SLOPE, COPY_PARAM_SNAP_MODE, COPY_PARAM_STRUM, COPY_PARAM_STRUM_DIR,
    COPY_PARAM_SWING, COPY_PARAM_TRIPLET, COPY_PRINT_TO_CLIP, COPY_REPEAT_UNLIMITED,
    COPY_SLOT_ACTIVE, COPY_SLOT_BYPASSED, COPY_SLOT_COLLAPSE, COPY_SLOT_EXPAND,
    COPY_SLOT_MOVE_DOWN, COPY_SLOT_MOVE_UP, COPY_SLOT_REMOVE, COPY_SWITCH_OFF, COPY_SWITCH_ON,
    COPY_THEME_DARK, COPY_THEME_LIGHT, arp_mode_label, chord_preset_label, effect_kind_label,
    format_percent, format_signed_percent, format_slot_count_badge, pitch_class_label,
    scale_snap_mode_label, scale_type_label, strum_direction_label, sync_rate_label,
    velocity_curve_mode_label,
};
use crate::views::midi_fx_rack::state::MidiFxRackViewState;
use crate::views::midi_fx_rack::types::{
    KEY_MIDI_FX_ADD_ARP_BTN, KEY_MIDI_FX_ADD_CHORD_BTN, KEY_MIDI_FX_ADD_REPEAT_BTN,
    KEY_MIDI_FX_ADD_SCALE_BTN, KEY_MIDI_FX_ADD_VELOCITY_BTN, KEY_MIDI_FX_CHAIN_LIST,
    KEY_MIDI_FX_CLEAR_BTN, KEY_MIDI_FX_GLOBAL_BYPASS_BTN, KEY_MIDI_FX_HEADER,
    KEY_MIDI_FX_PRINT_BTN, KEY_MIDI_FX_ROOT, KEY_MIDI_FX_SIGNAL_CANVAS, KEY_MIDI_FX_STATUS_BAR,
    MidiFxRackAction, MidiFxRackViewportMetrics, indexed_key, midi_fx_key,
};
use crate::views::tracks::is_dark_theme;

pub fn build_signal_flow_canvas_commands(
    state: &MidiFxRackViewState,
    canvas_w: f32,
    canvas_h: f32,
) -> Vec<Draw2dCommand> {
    let dark = is_dark_theme(state.theme);
    let bg = if dark {
        Draw2dColor::Rgba([22, 26, 36, 255])
    } else {
        Draw2dColor::Rgba([242, 245, 250, 255])
    };
    let border = if dark {
        Draw2dColor::Rgba([54, 64, 84, 255])
    } else {
        Draw2dColor::Rgba([206, 214, 226, 255])
    };
    let wire_active = if dark {
        Draw2dColor::Rgba([56, 189, 248, 235])
    } else {
        Draw2dColor::Rgba([14, 116, 144, 235])
    };
    let wire_dim = if dark {
        Draw2dColor::Rgba([100, 116, 139, 150])
    } else {
        Draw2dColor::Rgba([148, 163, 184, 175])
    };

    let mut cmds = Vec::with_capacity(32);
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(0.0, 0.0, canvas_w, canvas_h),
        fill: bg,
        stroke: border,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let mid_y = canvas_h * 0.5;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(12.0, mid_y),
        end: Vec2::new((canvas_w - 12.0).max(16.0), mid_y),
        color: if state.rack.bypass {
            wire_dim
        } else {
            wire_active
        },
        width: 2.0,
        opacity: if state.rack.bypass { 0.5 } else { 0.85 },
    });

    let count = state.rack.slots.len();
    if count == 0 {
        return cmds;
    }

    let usable_w = (canvas_w - 32.0).max(60.0);
    let step = usable_w / (count as f32);
    let node_w = (step * 0.65).clamp(24.0, 88.0);
    let node_h = (canvas_h * 0.58).clamp(18.0, 32.0);

    for (idx, slot) in state.rack.slots.iter().enumerate() {
        let cx = 16.0 + step * (idx as f32 + 0.5);
        let active = !state.rack.bypass && !slot.bypass;
        let selected = state.selected_slot_id == Some(slot.id);
        let fill = if !active {
            Draw2dColor::Rgba([100, 110, 126, 200])
        } else if selected {
            Draw2dColor::Rgba([56, 189, 248, 255])
        } else {
            Draw2dColor::Rgba([99, 102, 241, 240])
        };
        let stroke = if selected {
            if dark {
                Draw2dColor::Rgba([255, 255, 255, 240])
            } else {
                Draw2dColor::Rgba([15, 23, 42, 240])
            }
        } else {
            border
        };
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(cx - node_w * 0.5, mid_y - node_h * 0.5, node_w, node_h),
            fill,
            stroke,
            stroke_width: if selected { 1.6 } else { 1.0 },
            opacity: if active { 1.0 } else { 0.55 },
        });
    }

    cmds
}

pub fn build_midi_fx_rack_view(
    state: &MidiFxRackViewState,
    metrics: MidiFxRackViewportMetrics,
    root: &mut ViewBuilder<'_>,
) {
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.width_logical))
        .height(Dim::px(metrics.height_logical))
        .padding(Edges::all(if metrics.compact { 8.0 } else { 12.0 }))
        .gap(if metrics.compact { 6.0 } else { 8.0 })
        .fill(Token::SURFACE_SUNKEN.raw());

    root.container(KEY_MIDI_FX_ROOT, root_desc, |panel| {
        build_header(state, metrics, panel);
        build_add_toolbar(panel);
        let cmds = build_signal_flow_canvas_commands(
            state,
            metrics.signal_canvas_size.x,
            metrics.signal_canvas_size.y,
        );
        panel.canvas_draw_list(
            KEY_MIDI_FX_SIGNAL_CANVAS,
            Some(metrics.signal_canvas_size),
            cmds,
        );
        panel.declare_semantic(
            KEY_MIDI_FX_SIGNAL_CANVAS,
            Role::Canvas,
            COPY_ACC_SIGNAL_CANVAS,
        );
        build_chain_list(state, panel);
        build_status_bar(state, panel);
    });
    root.declare_semantic(KEY_MIDI_FX_ROOT, Role::Group, COPY_ACC_PANEL_ROOT);
}

fn build_header(
    state: &MidiFxRackViewState,
    metrics: MidiFxRackViewportMetrics,
    panel: &mut ViewBuilder<'_>,
) {
    let header_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .padding(Edges::xy(10.0, 8.0))
        .gap(8.0)
        .fill(Token::SURFACE.raw());

    panel.container(KEY_MIDI_FX_HEADER, header_desc, |header| {
        let title_col = RawNodeDesc::container().column().flex_grow(1.0).gap(2.0);
        header.container(midi_fx_key("daw_midi_fx_title_col"), title_col, |col| {
            col.text(
                midi_fx_key("daw_midi_fx_title"),
                COPY_PANEL_TITLE,
                TextStyle::sized(if metrics.compact { 14.0 } else { 16.0 }),
            );
            col.text(
                midi_fx_key("daw_midi_fx_subtitle"),
                format!("{} · {}", state.track_name, COPY_PANEL_SUBTITLE),
                TextStyle::sized(11.0),
            );
        });

        let right_row = RawNodeDesc::container().row().gap(6.0);
        header.container(midi_fx_key("daw_midi_fx_header_right"), right_row, |row| {
            row.badge(
                midi_fx_key("daw_midi_fx_count_badge"),
                BadgeDesc::label(format_slot_count_badge(
                    state.active_slot_count(),
                    state.rack.slots.len(),
                    MAX_MIDI_FX_SLOTS,
                )),
            );
            row.badge(
                midi_fx_key("daw_midi_fx_theme_badge"),
                BadgeDesc::label(if is_dark_theme(state.theme) {
                    COPY_THEME_DARK
                } else {
                    COPY_THEME_LIGHT
                }),
            );
            row.button_action(
                KEY_MIDI_FX_GLOBAL_BYPASS_BTN,
                ButtonDesc::new(
                    Rect::ZERO,
                    if state.rack.bypass {
                        COPY_GLOBAL_BYPASSED
                    } else {
                        COPY_GLOBAL_ACTIVE
                    },
                )
                .with_variant(if state.rack.bypass {
                    ButtonVariant::Subtle
                } else {
                    ButtonVariant::Primary
                })
                .compact(),
                MidiFxRackAction::ToggleRackBypass,
            );
            row.button_action(
                KEY_MIDI_FX_PRINT_BTN,
                ButtonDesc::new(Rect::ZERO, COPY_PRINT_TO_CLIP)
                    .with_variant(ButtonVariant::Subtle)
                    .compact(),
                MidiFxRackAction::PrintToMidiClip,
            );
            row.button_action(
                KEY_MIDI_FX_CLEAR_BTN,
                ButtonDesc::new(Rect::ZERO, COPY_CLEAR_RACK)
                    .with_variant(ButtonVariant::Subtle)
                    .compact(),
                MidiFxRackAction::ClearRack,
            );
        });
    });
}

fn build_add_toolbar(panel: &mut ViewBuilder<'_>) {
    let row_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .padding(Edges::xy(8.0, 6.0))
        .gap(6.0)
        .fill(Token::SURFACE.raw());

    panel.container(midi_fx_key("daw_midi_fx_add_bar"), row_desc, |row| {
        row.text(
            midi_fx_key("daw_midi_fx_add_label"),
            COPY_ADD_TOOLBAR_TITLE,
            TextStyle::sized(11.5),
        );
        let buttons = [
            (KEY_MIDI_FX_ADD_ARP_BTN, MidiFxKind::Arpeggiator),
            (KEY_MIDI_FX_ADD_CHORD_BTN, MidiFxKind::ChordTrigger),
            (KEY_MIDI_FX_ADD_SCALE_BTN, MidiFxKind::ScaleQuantizer),
            (KEY_MIDI_FX_ADD_REPEAT_BTN, MidiFxKind::NoteRepeat),
            (KEY_MIDI_FX_ADD_VELOCITY_BTN, MidiFxKind::VelocityCurve),
        ];
        for (key, kind) in buttons {
            row.button_action(
                key,
                ButtonDesc::new(Rect::ZERO, format!("+ {}", effect_kind_label(kind)))
                    .with_variant(ButtonVariant::Subtle)
                    .compact(),
                MidiFxRackAction::AddEffect(kind),
            );
        }
    });
}

fn build_chain_list(state: &MidiFxRackViewState, panel: &mut ViewBuilder<'_>) {
    let list_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .flex_grow(1.0)
        .gap(6.0);

    panel.container(KEY_MIDI_FX_CHAIN_LIST, list_desc, |list| {
        if state.rack.slots.is_empty() {
            list.text(
                midi_fx_key("daw_midi_fx_empty_hint"),
                COPY_EMPTY_RACK_HINT,
                TextStyle::sized(12.0),
            );
            return;
        }
        let total = state.rack.slots.len();
        for (idx, slot) in state.rack.slots.iter().enumerate() {
            build_slot_card(state, slot, idx, total, list);
        }
    });
}

fn build_slot_card(
    state: &MidiFxRackViewState,
    slot: &MidiFxSlot,
    idx: usize,
    total: usize,
    list: &mut ViewBuilder<'_>,
) {
    let raw_id = slot.id.get();
    let collapsed = state.is_slot_collapsed(slot.id);
    let card_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .padding(Edges::all(8.0))
        .gap(4.0)
        .fill(Token::SURFACE.raw());

    list.container(
        indexed_key("daw_midi_fx_slot_card", raw_id),
        card_desc,
        |card| {
            let head_desc = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .gap(6.0);
            card.container(
                indexed_key("daw_midi_fx_slot_head", raw_id),
                head_desc,
                |head| {
                    head.badge(
                        indexed_key("daw_midi_fx_slot_index", raw_id),
                        BadgeDesc::label(format!("#{}", idx + 1)),
                    );
                    head.text(
                        indexed_key("daw_midi_fx_slot_title", raw_id),
                        effect_kind_label(slot.kind()),
                        TextStyle::sized(12.5),
                    );
                    head.button_action(
                        indexed_key("daw_midi_fx_slot_bypass", raw_id),
                        ButtonDesc::new(
                            Rect::ZERO,
                            if slot.bypass {
                                COPY_SLOT_BYPASSED
                            } else {
                                COPY_SLOT_ACTIVE
                            },
                        )
                        .with_variant(if slot.bypass {
                            ButtonVariant::Subtle
                        } else {
                            ButtonVariant::Primary
                        })
                        .compact(),
                        MidiFxRackAction::ToggleSlotBypass(slot.id),
                    );
                    if idx > 0 {
                        head.button_action(
                            indexed_key("daw_midi_fx_slot_up", raw_id),
                            ButtonDesc::new(Rect::ZERO, COPY_SLOT_MOVE_UP)
                                .with_variant(ButtonVariant::Subtle)
                                .compact(),
                            MidiFxRackAction::MoveSlotUp(slot.id),
                        );
                    }
                    if idx + 1 < total {
                        head.button_action(
                            indexed_key("daw_midi_fx_slot_down", raw_id),
                            ButtonDesc::new(Rect::ZERO, COPY_SLOT_MOVE_DOWN)
                                .with_variant(ButtonVariant::Subtle)
                                .compact(),
                            MidiFxRackAction::MoveSlotDown(slot.id),
                        );
                    }
                    head.button_action(
                        indexed_key("daw_midi_fx_slot_collapse", raw_id),
                        ButtonDesc::new(
                            Rect::ZERO,
                            if collapsed {
                                COPY_SLOT_EXPAND
                            } else {
                                COPY_SLOT_COLLAPSE
                            },
                        )
                        .with_variant(ButtonVariant::Subtle)
                        .compact(),
                        MidiFxRackAction::ToggleSlotCollapsed(slot.id),
                    );
                    head.button_action(
                        indexed_key("daw_midi_fx_slot_remove", raw_id),
                        ButtonDesc::new(Rect::ZERO, COPY_SLOT_REMOVE)
                            .with_variant(ButtonVariant::Subtle)
                            .compact(),
                        MidiFxRackAction::RemoveSlot(slot.id),
                    );
                },
            );

            if !collapsed {
                build_slot_params(slot, card);
            }
        },
    );
}

fn build_slot_params(slot: &MidiFxSlot, card: &mut ViewBuilder<'_>) {
    let raw_id = slot.id.get();
    match &slot.params {
        MidiFxParams::Arpeggiator(p) => {
            build_cycle_row(
                card,
                raw_id,
                1,
                COPY_PARAM_MODE,
                arp_mode_label(p.mode).to_string(),
                MidiFxRackAction::CycleArpMode(slot.id),
            );
            build_step_row(
                card,
                raw_id,
                2,
                COPY_PARAM_OCTAVES,
                format!("{} 八度", p.octaves),
                MidiFxRackAction::StepArpOctaves {
                    slot_id: slot.id,
                    delta: -1,
                },
                MidiFxRackAction::StepArpOctaves {
                    slot_id: slot.id,
                    delta: 1,
                },
            );
            build_cycle_row(
                card,
                raw_id,
                3,
                COPY_PARAM_RATE,
                sync_rate_label(p.rate).to_string(),
                MidiFxRackAction::CycleArpRate(slot.id),
            );
            build_step_row(
                card,
                raw_id,
                4,
                COPY_PARAM_GATE,
                format_percent(p.gate),
                MidiFxRackAction::StepArpGate {
                    slot_id: slot.id,
                    delta: -0.05,
                },
                MidiFxRackAction::StepArpGate {
                    slot_id: slot.id,
                    delta: 0.05,
                },
            );
            build_cycle_row(
                card,
                raw_id,
                5,
                COPY_PARAM_HOLD,
                if p.hold {
                    COPY_SWITCH_ON.to_string()
                } else {
                    COPY_SWITCH_OFF.to_string()
                },
                MidiFxRackAction::ToggleArpHold(slot.id),
            );
            build_step_row(
                card,
                raw_id,
                6,
                COPY_PARAM_SWING,
                format_percent(p.swing),
                MidiFxRackAction::StepArpSwing {
                    slot_id: slot.id,
                    delta: -0.05,
                },
                MidiFxRackAction::StepArpSwing {
                    slot_id: slot.id,
                    delta: 0.05,
                },
            );
        }
        MidiFxParams::ChordTrigger(p) => {
            build_cycle_row(
                card,
                raw_id,
                11,
                COPY_PARAM_CHORD_PRESET,
                chord_preset_label(p.preset).to_string(),
                MidiFxRackAction::CycleChordPreset(slot.id),
            );
            build_step_row(
                card,
                raw_id,
                12,
                COPY_PARAM_INVERSION,
                format!("{:+}", p.inversion),
                MidiFxRackAction::StepChordInversion {
                    slot_id: slot.id,
                    delta: -1,
                },
                MidiFxRackAction::StepChordInversion {
                    slot_id: slot.id,
                    delta: 1,
                },
            );
            build_step_row(
                card,
                raw_id,
                13,
                COPY_PARAM_STRUM,
                format!("{} 采样点", p.strum_frames),
                MidiFxRackAction::StepChordStrum {
                    slot_id: slot.id,
                    delta: -120,
                },
                MidiFxRackAction::StepChordStrum {
                    slot_id: slot.id,
                    delta: 120,
                },
            );
            build_cycle_row(
                card,
                raw_id,
                14,
                COPY_PARAM_STRUM_DIR,
                strum_direction_label(p.strum_direction).to_string(),
                MidiFxRackAction::CycleChordStrumDir(slot.id),
            );
            build_step_row(
                card,
                raw_id,
                15,
                COPY_PARAM_DECAY,
                format_percent(p.velocity_decay),
                MidiFxRackAction::StepChordDecay {
                    slot_id: slot.id,
                    delta: -0.05,
                },
                MidiFxRackAction::StepChordDecay {
                    slot_id: slot.id,
                    delta: 0.05,
                },
            );
        }
        MidiFxParams::ScaleQuantizer(p) => {
            build_cycle_row(
                card,
                raw_id,
                21,
                COPY_PARAM_ROOT,
                pitch_class_label(p.root).to_string(),
                MidiFxRackAction::CycleScaleRoot(slot.id),
            );
            build_cycle_row(
                card,
                raw_id,
                22,
                COPY_PARAM_SCALE,
                scale_type_label(p.scale).to_string(),
                MidiFxRackAction::CycleScaleType(slot.id),
            );
            build_cycle_row(
                card,
                raw_id,
                23,
                COPY_PARAM_SNAP_MODE,
                scale_snap_mode_label(p.snap_mode).to_string(),
                MidiFxRackAction::CycleScaleSnapMode(slot.id),
            );
        }
        MidiFxParams::NoteRepeat(p) => {
            build_cycle_row(
                card,
                raw_id,
                31,
                COPY_PARAM_RATE,
                sync_rate_label(p.rate).to_string(),
                MidiFxRackAction::CycleRepeatRate(slot.id),
            );
            build_cycle_row(
                card,
                raw_id,
                32,
                COPY_PARAM_TRIPLET,
                if p.triplet {
                    COPY_SWITCH_ON.to_string()
                } else {
                    COPY_SWITCH_OFF.to_string()
                },
                MidiFxRackAction::ToggleRepeatTriplet(slot.id),
            );
            build_step_row(
                card,
                raw_id,
                33,
                COPY_PARAM_GATE,
                format_percent(p.gate),
                MidiFxRackAction::StepRepeatGate {
                    slot_id: slot.id,
                    delta: -0.05,
                },
                MidiFxRackAction::StepRepeatGate {
                    slot_id: slot.id,
                    delta: 0.05,
                },
            );
            build_step_row(
                card,
                raw_id,
                34,
                COPY_PARAM_SLOPE,
                format_signed_percent(p.velocity_slope),
                MidiFxRackAction::StepRepeatSlope {
                    slot_id: slot.id,
                    delta: -0.1,
                },
                MidiFxRackAction::StepRepeatSlope {
                    slot_id: slot.id,
                    delta: 0.1,
                },
            );
            build_step_row(
                card,
                raw_id,
                35,
                COPY_PARAM_MAX_REPEATS,
                if p.max_repeats == 0 {
                    COPY_REPEAT_UNLIMITED.to_string()
                } else {
                    format!("{} 次", p.max_repeats)
                },
                MidiFxRackAction::StepRepeatMax {
                    slot_id: slot.id,
                    delta: -1,
                },
                MidiFxRackAction::StepRepeatMax {
                    slot_id: slot.id,
                    delta: 1,
                },
            );
        }
        MidiFxParams::VelocityCurve(p) => {
            build_cycle_row(
                card,
                raw_id,
                41,
                COPY_PARAM_CURVE_MODE,
                velocity_curve_mode_label(p.mode).to_string(),
                MidiFxRackAction::CycleVelocityMode(slot.id),
            );
            build_step_row(
                card,
                raw_id,
                42,
                COPY_PARAM_CURVE_AMOUNT,
                format_signed_percent(p.curve_amount),
                MidiFxRackAction::StepVelocityCurve {
                    slot_id: slot.id,
                    delta: -0.1,
                },
                MidiFxRackAction::StepVelocityCurve {
                    slot_id: slot.id,
                    delta: 0.1,
                },
            );
            build_step_row(
                card,
                raw_id,
                43,
                COPY_PARAM_FIXED_VEL,
                format!("{}", p.fixed_velocity),
                MidiFxRackAction::StepVelocityFixed {
                    slot_id: slot.id,
                    delta: -4,
                },
                MidiFxRackAction::StepVelocityFixed {
                    slot_id: slot.id,
                    delta: 4,
                },
            );
            build_step_row(
                card,
                raw_id,
                44,
                COPY_PARAM_OUT_MIN,
                format!("{}", p.out_min),
                MidiFxRackAction::StepVelocityOutMin {
                    slot_id: slot.id,
                    delta: -4,
                },
                MidiFxRackAction::StepVelocityOutMin {
                    slot_id: slot.id,
                    delta: 4,
                },
            );
            build_step_row(
                card,
                raw_id,
                45,
                COPY_PARAM_OUT_MAX,
                format!("{}", p.out_max),
                MidiFxRackAction::StepVelocityOutMax {
                    slot_id: slot.id,
                    delta: -4,
                },
                MidiFxRackAction::StepVelocityOutMax {
                    slot_id: slot.id,
                    delta: 4,
                },
            );
            build_step_row(
                card,
                raw_id,
                46,
                COPY_PARAM_RANDOMIZE,
                format_percent(p.randomize_amount),
                MidiFxRackAction::StepVelocityRandom {
                    slot_id: slot.id,
                    delta: -0.05,
                },
                MidiFxRackAction::StepVelocityRandom {
                    slot_id: slot.id,
                    delta: 0.05,
                },
            );
        }
    }
}

fn build_cycle_row(
    parent: &mut ViewBuilder<'_>,
    slot_raw_id: u64,
    param_idx: u64,
    label: &str,
    value: String,
    action: MidiFxRackAction,
) {
    let salt = slot_raw_id * 100 + param_idx;
    let row_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .gap(6.0);
    parent.container(
        indexed_key("daw_midi_fx_param_row", salt),
        row_desc,
        |row| {
            row.text(
                indexed_key("daw_midi_fx_param_label", salt),
                format!("{label}：{value}"),
                TextStyle::sized(10.5),
            );
            row.button_action(
                indexed_key("daw_midi_fx_param_cycle", salt),
                ButtonDesc::new(Rect::ZERO, "切换")
                    .with_variant(ButtonVariant::Subtle)
                    .compact(),
                action,
            );
        },
    );
}

fn build_step_row(
    parent: &mut ViewBuilder<'_>,
    slot_raw_id: u64,
    param_idx: u64,
    label: &str,
    value: String,
    dec_action: MidiFxRackAction,
    inc_action: MidiFxRackAction,
) {
    let salt = slot_raw_id * 100 + param_idx;
    let row_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .gap(6.0);
    parent.container(
        indexed_key("daw_midi_fx_param_row", salt),
        row_desc,
        |row| {
            row.text(
                indexed_key("daw_midi_fx_param_label", salt),
                format!("{label}：{value}"),
                TextStyle::sized(10.5),
            );
            row.button_action(
                indexed_key("daw_midi_fx_param_dec", salt),
                ButtonDesc::new(Rect::ZERO, "−")
                    .with_variant(ButtonVariant::Subtle)
                    .compact(),
                dec_action,
            );
            row.button_action(
                indexed_key("daw_midi_fx_param_inc", salt),
                ButtonDesc::new(Rect::ZERO, "+")
                    .with_variant(ButtonVariant::Subtle)
                    .compact(),
                inc_action,
            );
        },
    );
}

fn build_status_bar(state: &MidiFxRackViewState, panel: &mut ViewBuilder<'_>) {
    let bar_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .padding(Edges::xy(8.0, 4.0))
        .fill(Token::SURFACE.raw());
    panel.container(KEY_MIDI_FX_STATUS_BAR, bar_desc, |bar| {
        bar.text(
            midi_fx_key("daw_midi_fx_status_text"),
            state.status_message.clone(),
            TextStyle::sized(11.0),
        );
    });
}
