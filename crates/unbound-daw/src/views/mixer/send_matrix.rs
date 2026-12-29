use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, TextStyle, ui_key,
};
use unbound_daw_core::id::{BusId, SendId, TrackId};
use unbound_daw_core::model::{Project, SendTap, Track};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::mixer::MixerWorkspaceAction;
use crate::views::mixer::copy::{
    COPY_ROUTING_UNKNOWN_BUS, COPY_SECTION_SENDS, COPY_SEND_ADD, COPY_SEND_DISABLED,
    COPY_SEND_EMPTY, COPY_SEND_ENABLED, COPY_SEND_REMOVE, format_send_db_readout,
    format_send_tap_accessible_name, format_send_tap_label,
};
use crate::views::mixer::fader_math::{fader_db_to_norm, step_send_db};

pub const MAX_MIXER_SEND_SLOTS: usize = 6;

#[derive(Debug, Clone, PartialEq)]
pub struct SendMatrixSlotModel {
    pub send_id: SendId,
    pub target_bus_id: BusId,
    pub target_bus_name: String,
    pub gain_db: f64,
    pub tap: SendTap,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SendMatrixAction {
    SetSendGainDb {
        track_id: TrackId,
        send_id: SendId,
        gain_db: f64,
    },
    ToggleSendEnabled {
        track_id: TrackId,
        send_id: SendId,
    },
    ToggleSendTap {
        track_id: TrackId,
        send_id: SendId,
        next_tap: SendTap,
    },
    AddSend {
        track_id: TrackId,
        target_bus_id: BusId,
    },
    RemoveSend {
        track_id: TrackId,
        send_id: SendId,
    },
}

pub const fn toggle_send_tap(tap: SendTap) -> SendTap {
    match tap {
        SendTap::PreFader => SendTap::PostFader,
        SendTap::PostFader => SendTap::PreFader,
    }
}

pub fn resolve_bus_name(project: &Project, bus_id: BusId) -> String {
    project
        .buses
        .get(&bus_id)
        .map(|bus| bus.name.as_str().to_string())
        .unwrap_or_else(|| COPY_ROUTING_UNKNOWN_BUS.to_string())
}

pub fn collect_track_send_slots(project: &Project, track: &Track) -> Vec<SendMatrixSlotModel> {
    track
        .sends
        .values()
        .take(MAX_MIXER_SEND_SLOTS)
        .map(|send| SendMatrixSlotModel {
            send_id: send.id,
            target_bus_id: send.target_bus,
            target_bus_name: resolve_bus_name(project, send.target_bus),
            gain_db: send.gain_db.get(),
            tap: send.tap,
            enabled: send.enabled,
        })
        .collect()
}

pub fn next_available_send_bus(project: &Project, track: &Track) -> Option<BusId> {
    if track.sends.len() >= MAX_MIXER_SEND_SLOTS {
        return None;
    }
    for &bus_id in project.buses.keys() {
        let already_used = track.sends.values().any(|s| s.target_bus == bus_id);
        if !already_used {
            return Some(bus_id);
        }
    }
    project.buses.keys().next().copied()
}

pub fn send_tap_accent_color(tap: SendTap, enabled: bool, is_dark: bool) -> Draw2dColor {
    if !enabled {
        return Draw2dColor::Token(Token::OUTLINE_STRONG);
    }
    match (tap, is_dark) {
        (SendTap::PreFader, true) => Draw2dColor::Rgba([56, 189, 248, 235]),
        (SendTap::PreFader, false) => Draw2dColor::Rgba([2, 132, 199, 235]),
        (SendTap::PostFader, true) => Draw2dColor::Rgba([52, 211, 153, 235]),
        (SendTap::PostFader, false) => Draw2dColor::Rgba([5, 150, 105, 235]),
    }
}

pub fn build_send_level_bar_commands(
    gain_db: f64,
    enabled: bool,
    tap: SendTap,
    width: f32,
    height: f32,
    is_dark: bool,
) -> Vec<Draw2dCommand> {
    let w = width.max(36.0);
    let h = height.max(10.0);
    let mut cmds = Vec::with_capacity(6);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [3.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE_SUNKEN),
        stroke: Draw2dColor::Token(Token::OUTLINE),
        stroke_width: 0.75,
        opacity: if enabled { 1.0 } else { 0.55 },
    });

    let zero_x = 2.0 + (w - 4.0) * fader_db_to_norm(0.0);
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(zero_x, 1.0),
        end: Vec2::new(zero_x, h - 1.0),
        color: Draw2dColor::Token(Token::OUTLINE_STRONG),
        width: 1.0,
        opacity: 0.65,
    });

    let norm = fader_db_to_norm(gain_db);
    if norm > 0.005 {
        let fill_w = ((w - 4.0) * norm).clamp(2.0, w - 4.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(2.0, 2.0, fill_w, (h - 4.0).max(2.0)),
            radii: [2.0; 4],
            fill: send_tap_accent_color(tap, enabled, is_dark),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: if enabled { 0.9 } else { 0.35 },
        });
    }

    cmds
}

pub fn send_slot_key(tag: &str, track_id: TrackId, send_id: SendId) -> u64 {
    let mut h = 0xCBF2_9CE4_8422_2325_u64;
    for byte in tag.as_bytes() {
        h ^= u64::from(*byte);
        h = h.wrapping_mul(0x0100_0000_01B3);
    }
    h ^ track_id.get().wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ send_id.get().wrapping_mul(0x517C_C1B7_2722_0A95)
}

pub(crate) fn build_send_matrix_section(
    project: &Project,
    track: &Track,
    seed: u64,
    is_dark: bool,
    card: &mut ViewBuilder<'_>,
) {
    let slots = collect_track_send_slots(project, track);
    let sec_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .gap(3.0);
    card.container(ui_key!("daw_mix_send_mat") ^ seed, sec_desc, |sec| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(4.0);
        sec.container(ui_key!("daw_mix_send_hdr") ^ seed, header_desc, |hdr| {
            hdr.text(
                ui_key!("daw_mix_send_title") ^ seed,
                COPY_SECTION_SENDS,
                TextStyle::sized(10.5),
            );
            if let Some(target_bus_id) = next_available_send_bus(project, track) {
                let add_btn = ButtonDesc::new(Rect::ZERO, COPY_SEND_ADD)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(format!("为 {} 添加辅助发送", track.name.as_str()));
                hdr.button_action(
                    ui_key!("daw_mix_send_add") ^ seed,
                    add_btn,
                    MixerWorkspaceAction::Send(SendMatrixAction::AddSend {
                        track_id: track.id,
                        target_bus_id,
                    }),
                );
            }
        });

        if slots.is_empty() {
            sec.text(
                ui_key!("daw_mix_send_empty") ^ seed,
                COPY_SEND_EMPTY,
                TextStyle::sized(10.0),
            );
            return;
        }

        for slot in &slots {
            let row_desc = RawNodeDesc::container()
                .column()
                .width(Dim::percent(100.0))
                .gap(2.0);
            sec.container(
                send_slot_key("daw_mix_send_slot", track.id, slot.send_id),
                row_desc,
                |slot_col| {
                    let top_desc = RawNodeDesc::container()
                        .row()
                        .width(Dim::percent(100.0))
                        .gap(3.0);
                    slot_col.container(
                        send_slot_key("daw_mix_send_top", track.id, slot.send_id),
                        top_desc,
                        |top| {
                            top.text(
                                send_slot_key("daw_mix_send_bus", track.id, slot.send_id),
                                slot.target_bus_name.clone(),
                                TextStyle::sized(10.5),
                            );
                            let tap_btn = ButtonDesc::toggle_button(
                                format_send_tap_label(slot.tap),
                                slot.tap == SendTap::PreFader,
                            )
                            .compact()
                            .with_accessible_name(
                                format_send_tap_accessible_name(
                                    track.name.as_str(),
                                    &slot.target_bus_name,
                                    slot.tap,
                                ),
                            );
                            top.button_action(
                                send_slot_key("daw_mix_send_tap", track.id, slot.send_id),
                                tap_btn,
                                MixerWorkspaceAction::Send(SendMatrixAction::ToggleSendTap {
                                    track_id: track.id,
                                    send_id: slot.send_id,
                                    next_tap: toggle_send_tap(slot.tap),
                                }),
                            );
                        },
                    );

                    let bar_key = send_slot_key("daw_mix_send_bar", track.id, slot.send_id);
                    let cmds = build_send_level_bar_commands(
                        slot.gain_db,
                        slot.enabled,
                        slot.tap,
                        144.0,
                        10.0,
                        is_dark,
                    );
                    slot_col.canvas_draw_list(bar_key, Some(Vec2::new(144.0, 10.0)), cmds);
                    slot_col.declare_semantic(
                        bar_key,
                        Role::Slider,
                        format!(
                            "{} 到 {} 辅助发送电平",
                            track.name.as_str(),
                            slot.target_bus_name
                        ),
                    );

                    let ctrl_desc = RawNodeDesc::container()
                        .row()
                        .width(Dim::percent(100.0))
                        .gap(2.0);
                    slot_col.container(
                        send_slot_key("daw_mix_send_ctrl", track.id, slot.send_id),
                        ctrl_desc,
                        |ctrl| {
                            let enable_label = if slot.enabled {
                                COPY_SEND_ENABLED
                            } else {
                                COPY_SEND_DISABLED
                            };
                            ctrl.button_action(
                                send_slot_key("daw_mix_send_en", track.id, slot.send_id),
                                ButtonDesc::toggle_button(enable_label, slot.enabled)
                                    .compact()
                                    .with_accessible_name(format!(
                                        "切换 {} 到 {} 发送开关",
                                        track.name.as_str(),
                                        slot.target_bus_name
                                    )),
                                MixerWorkspaceAction::Send(SendMatrixAction::ToggleSendEnabled {
                                    track_id: track.id,
                                    send_id: slot.send_id,
                                }),
                            );
                            ctrl.button_action(
                                send_slot_key("daw_mix_send_dec", track.id, slot.send_id),
                                ButtonDesc::new(Rect::ZERO, "−")
                                    .with_variant(ButtonVariant::Subtle)
                                    .compact(),
                                MixerWorkspaceAction::Send(SendMatrixAction::SetSendGainDb {
                                    track_id: track.id,
                                    send_id: slot.send_id,
                                    gain_db: step_send_db(slot.gain_db, -1.0, false),
                                }),
                            );
                            ctrl.button_action(
                                send_slot_key("daw_mix_send_inc", track.id, slot.send_id),
                                ButtonDesc::new(Rect::ZERO, "+")
                                    .with_variant(ButtonVariant::Subtle)
                                    .compact(),
                                MixerWorkspaceAction::Send(SendMatrixAction::SetSendGainDb {
                                    track_id: track.id,
                                    send_id: slot.send_id,
                                    gain_db: step_send_db(slot.gain_db, 1.0, false),
                                }),
                            );
                            ctrl.badge(
                                send_slot_key("daw_mix_send_val", track.id, slot.send_id),
                                BadgeDesc::label(format_send_db_readout(
                                    slot.gain_db,
                                    slot.enabled,
                                )),
                            );
                            ctrl.button_action(
                                send_slot_key("daw_mix_send_rm", track.id, slot.send_id),
                                ButtonDesc::new(Rect::ZERO, COPY_SEND_REMOVE)
                                    .with_variant(ButtonVariant::Subtle)
                                    .compact(),
                                MixerWorkspaceAction::Send(SendMatrixAction::RemoveSend {
                                    track_id: track.id,
                                    send_id: slot.send_id,
                                }),
                            );
                        },
                    );
                },
            );
        }
    });
}
