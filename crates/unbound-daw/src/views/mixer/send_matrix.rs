use std::collections::{BTreeMap, BTreeSet};

use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, TextStyle, ui_key,
};
use unbound_daw_core::id::{BusId, SendId, TrackId};
use unbound_daw_core::model::{MixerBus, SendTap, Track};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::mixer::copy::{
    COPY_MIXER_BTN_ADD_SEND, COPY_MIXER_BTN_REMOVE_SEND, COPY_MIXER_BTN_SEND_OFF,
    COPY_MIXER_BTN_SEND_ON, COPY_MIXER_SENDS_EMPTY, format_acc_send_add, format_acc_send_level,
    format_acc_send_remove, format_acc_send_step, format_acc_send_tap, format_acc_send_toggle,
    format_send_db_readout, format_send_slot_count, send_tap_label,
};
use crate::views::mixer::fader_math::{send_level_to_norm, step_send_db};

pub const MAX_MIXER_SEND_SLOTS: usize = 8;
pub const SEND_BAR_WIDTH_PX: f32 = 128.0;
pub const SEND_BAR_HEIGHT_PX: f32 = 14.0;

#[derive(Debug, Clone, PartialEq)]
pub struct MixerSendSlotView {
    pub send_id: SendId,
    pub target_bus_id: BusId,
    pub target_bus_name: String,
    pub gain_db: f64,
    pub tap: SendTap,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SendMatrixAction {
    SetGainDb {
        track_id: TrackId,
        send_id: SendId,
        gain_db: f64,
    },
    ToggleEnabled {
        track_id: TrackId,
        send_id: SendId,
    },
    SetTap {
        track_id: TrackId,
        send_id: SendId,
        tap: SendTap,
    },
    AddSend {
        track_id: TrackId,
        target_bus: BusId,
        tap: SendTap,
    },
    RemoveSend {
        track_id: TrackId,
        send_id: SendId,
    },
}

pub const fn next_send_tap(tap: SendTap) -> SendTap {
    match tap {
        SendTap::PreFader => SendTap::PostFader,
        SendTap::PostFader => SendTap::PreFader,
    }
}

pub fn collect_track_send_slots(
    track: &Track,
    buses: &BTreeMap<BusId, MixerBus>,
) -> Vec<MixerSendSlotView> {
    track
        .sends
        .values()
        .take(MAX_MIXER_SEND_SLOTS)
        .map(|send| {
            let target_bus_name = buses
                .get(&send.target_bus)
                .map(|b| b.name.as_str().to_string())
                .unwrap_or_else(|| format!("总线 {}", send.target_bus.get()));
            MixerSendSlotView {
                send_id: send.id,
                target_bus_id: send.target_bus,
                target_bus_name,
                gain_db: send.gain_db.get(),
                tap: send.tap,
                enabled: send.enabled,
            }
        })
        .collect()
}

pub fn available_send_target_buses(
    track: &Track,
    buses: &BTreeMap<BusId, MixerBus>,
) -> Vec<(BusId, String)> {
    let used: BTreeSet<BusId> = track.sends.values().map(|s| s.target_bus).collect();
    buses
        .values()
        .filter(|bus| !used.contains(&bus.id))
        .map(|bus| (bus.id, bus.name.as_str().to_string()))
        .collect()
}

pub fn send_tap_fill_color(tap: SendTap, enabled: bool, is_dark: bool) -> Draw2dColor {
    if !enabled {
        return Draw2dColor::Token(Token::OUTLINE_STRONG);
    }
    match (tap, is_dark) {
        (SendTap::PreFader, true) => Draw2dColor::Rgba([61, 184, 245, 255]),
        (SendTap::PreFader, false) => Draw2dColor::Rgba([26, 117, 204, 255]),
        (SendTap::PostFader, true) => Draw2dColor::Rgba([61, 209, 143, 255]),
        (SendTap::PostFader, false) => Draw2dColor::Rgba([31, 148, 92, 255]),
    }
}

pub fn build_send_level_bar_draw_commands(
    gain_db: f64,
    enabled: bool,
    tap: SendTap,
    width: f32,
    height: f32,
    is_dark: bool,
) -> Vec<Draw2dCommand> {
    let w = width.max(36.0);
    let h = height.max(10.0);
    let norm = send_level_to_norm(gain_db);
    let mut cmds = Vec::with_capacity(6);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [3.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE_SUNKEN),
        stroke: Draw2dColor::Token(Token::OUTLINE),
        stroke_width: 0.75,
        opacity: if enabled { 1.0 } else { 0.55 },
    });

    let inner_w = (w - 2.0).max(4.0);
    let fill_w = inner_w * norm;
    if fill_w > 0.5 {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(1.0, 1.0, fill_w.max(2.0), (h - 2.0).max(4.0)),
            radii: [2.0; 4],
            fill: send_tap_fill_color(tap, enabled, is_dark),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: if enabled { 0.9 } else { 0.35 },
        });
    }

    let zero_x = 1.0 + inner_w * send_level_to_norm(0.0);
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(zero_x, 1.0),
        end: Vec2::new(zero_x, h - 1.0),
        color: Draw2dColor::Token(Token::OUTLINE_STRONG),
        width: 1.0,
        opacity: 0.75,
    });

    cmds.push(
        Draw2dCommand::text(
            Rect::new(4.0, (h - 10.0).max(0.0) * 0.5, (w - 8.0).max(16.0), 10.0),
            format_send_db_readout(gain_db, enabled),
            9.0,
            Draw2dColor::Token(Token::ON_SURFACE),
        )
        .with_opacity(if enabled { 0.95 } else { 0.6 }),
    );

    cmds
}

#[expect(clippy::too_many_arguments)]
pub fn build_send_matrix_section<A>(
    track: &Track,
    slots: &[MixerSendSlotView],
    available_buses: &[(BusId, String)],
    seed: u64,
    bar_width: f32,
    is_dark: bool,
    map_action: impl Fn(SendMatrixAction) -> A,
    view: &mut ViewBuilder<'_>,
) where
    A: Clone + Send + Sync + 'static,
{
    let box_desc = RawNodeDesc::container().width(Dim::percent(100.0)).gap(3.0);
    view.container(ui_key!("daw_mix_send_matrix") ^ seed, box_desc, |col| {
        col.badge(
            ui_key!("daw_mix_send_matrix_hdr") ^ seed,
            BadgeDesc::label(format_send_slot_count(slots.len())),
        );

        if slots.is_empty() {
            col.text(
                ui_key!("daw_mix_send_matrix_empty") ^ seed,
                COPY_MIXER_SENDS_EMPTY,
                TextStyle::sized(10.0),
            );
        }

        for (slot_idx, slot) in slots.iter().enumerate() {
            let slot_seed = seed ^ ((slot_idx as u64 + 1) * 0x2043);
            let slot_desc = RawNodeDesc::container().width(Dim::percent(100.0)).gap(2.0);
            col.container(
                ui_key!("daw_mix_send_slot") ^ slot_seed,
                slot_desc,
                |box_c| {
                    let top_desc = RawNodeDesc::container()
                        .row()
                        .width(Dim::percent(100.0))
                        .gap(3.0);
                    box_c.container(ui_key!("daw_mix_send_top") ^ slot_seed, top_desc, |top| {
                        top.text(
                            ui_key!("daw_mix_send_bus") ^ slot_seed,
                            slot.target_bus_name.clone(),
                            TextStyle::sized(10.5),
                        );

                        let tap_btn = ButtonDesc::toggle_button(
                            send_tap_label(slot.tap),
                            slot.tap == SendTap::PreFader,
                        )
                        .compact()
                        .with_accessible_name(format_acc_send_tap(
                            track.name.as_str(),
                            &slot.target_bus_name,
                            slot.tap,
                        ));
                        top.button_action(
                            ui_key!("daw_mix_send_tap") ^ slot_seed,
                            tap_btn,
                            map_action(SendMatrixAction::SetTap {
                                track_id: track.id,
                                send_id: slot.send_id,
                                tap: next_send_tap(slot.tap),
                            }),
                        );
                    });

                    let bar_cmds = build_send_level_bar_draw_commands(
                        slot.gain_db,
                        slot.enabled,
                        slot.tap,
                        bar_width,
                        SEND_BAR_HEIGHT_PX,
                        is_dark,
                    );
                    let bar_key = ui_key!("daw_mix_send_bar") ^ slot_seed;
                    box_c.canvas_draw_list(
                        bar_key,
                        Some(Vec2::new(bar_width, SEND_BAR_HEIGHT_PX)),
                        bar_cmds,
                    );
                    box_c.declare_semantic(
                        bar_key,
                        Role::Slider,
                        format_acc_send_level(track.name.as_str(), &slot.target_bus_name, slot.tap),
                    );

                    let ctrl_desc = RawNodeDesc::container()
                        .row()
                        .width(Dim::percent(100.0))
                        .gap(2.0);
                    box_c.container(
                        ui_key!("daw_mix_send_ctrl") ^ slot_seed,
                        ctrl_desc,
                        |ctrl| {
                            let toggle_label = if slot.enabled {
                                COPY_MIXER_BTN_SEND_ON
                            } else {
                                COPY_MIXER_BTN_SEND_OFF
                            };
                            let toggle_btn = ButtonDesc::toggle_button(toggle_label, slot.enabled)
                                .compact()
                                .with_accessible_name(format_acc_send_toggle(
                                    track.name.as_str(),
                                    &slot.target_bus_name,
                                ));
                            ctrl.button_action(
                                ui_key!("daw_mix_send_en") ^ slot_seed,
                                toggle_btn,
                                map_action(SendMatrixAction::ToggleEnabled {
                                    track_id: track.id,
                                    send_id: slot.send_id,
                                }),
                            );

                            let dec_btn = ButtonDesc::new(Rect::ZERO, "-")
                                .with_variant(ButtonVariant::Subtle)
                                .compact()
                                .with_accessible_name(format_acc_send_step(
                                    track.name.as_str(),
                                    &slot.target_bus_name,
                                    false,
                                ));
                            ctrl.button_action(
                                ui_key!("daw_mix_send_dec") ^ slot_seed,
                                dec_btn,
                                map_action(SendMatrixAction::SetGainDb {
                                    track_id: track.id,
                                    send_id: slot.send_id,
                                    gain_db: step_send_db(slot.gain_db, -2.0, false),
                                }),
                            );

                            let inc_btn = ButtonDesc::new(Rect::ZERO, "+")
                                .with_variant(ButtonVariant::Subtle)
                                .compact()
                                .with_accessible_name(format_acc_send_step(
                                    track.name.as_str(),
                                    &slot.target_bus_name,
                                    true,
                                ));
                            ctrl.button_action(
                                ui_key!("daw_mix_send_inc") ^ slot_seed,
                                inc_btn,
                                map_action(SendMatrixAction::SetGainDb {
                                    track_id: track.id,
                                    send_id: slot.send_id,
                                    gain_db: step_send_db(slot.gain_db, 2.0, false),
                                }),
                            );

                            let remove_btn =
                                ButtonDesc::new(Rect::ZERO, COPY_MIXER_BTN_REMOVE_SEND)
                                    .with_variant(ButtonVariant::Subtle)
                                    .compact()
                                    .with_accessible_name(format_acc_send_remove(
                                        track.name.as_str(),
                                        &slot.target_bus_name,
                                    ));
                            ctrl.button_action(
                                ui_key!("daw_mix_send_rm") ^ slot_seed,
                                remove_btn,
                                map_action(SendMatrixAction::RemoveSend {
                                    track_id: track.id,
                                    send_id: slot.send_id,
                                }),
                            );
                        },
                    );
                },
            );
        }

        if slots.len() < MAX_MIXER_SEND_SLOTS
            && let Some((bus_id, bus_name)) = available_buses.first()
        {
            let add_btn = ButtonDesc::new(Rect::ZERO, COPY_MIXER_BTN_ADD_SEND)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(format_acc_send_add(track.name.as_str(), bus_name));
            col.button_action(
                ui_key!("daw_mix_send_add") ^ seed,
                add_btn,
                map_action(SendMatrixAction::AddSend {
                    track_id: track.id,
                    target_bus: *bus_id,
                    tap: SendTap::PostFader,
                }),
            );
        }
    });
}
