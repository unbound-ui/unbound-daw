use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, CardDesc, Dim, RawNodeDesc, Role, TextStyle, ui_key,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_daw_core::id::TrackId;
use unbound_daw_core::model::{BusTarget, Project, Track};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::{ThemeKind, Token};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::bridge::{DEFAULT_SAMPLE_RATE_HZ, StemTelemetryUiSummary};
use crate::views::freeze_panel::{
    FreezeBadgeProps, FreezeWorkspaceState, StemTelemetryItemProps, build_freeze_status_badge,
    build_stem_telemetry_badge,
};
use crate::views::meters::{
    METER_RED_THRESHOLD_DBFS, METER_YELLOW_THRESHOLD_DBFS, TrackMeterReading, dbfs_to_meter_norm,
    format_dbfs, linear_to_dbfs,
};
use crate::views::mixer::copy::{
    COPY_GR_LABEL, COPY_MUTE_SHORT, COPY_RECORD_ARM_SHORT, COPY_RESET_ZERO_DB, COPY_ROUTING_MASTER,
    COPY_ROUTING_UNKNOWN_BUS, COPY_SECTION_DYNAMICS, COPY_SOLO_SHORT, format_routing_badge,
    format_track_gr_accessible_name, format_track_meter_accessible_name,
};
use crate::views::mixer::fader_math::{fader_db_to_norm, format_gain_diff_badge};
use crate::views::mixer::fx_drag::{
    build_expanded_fx_slots_section, collect_expanded_track_fx_slots,
};
use crate::views::mixer::fx_sends::{
    build_fx_slots_section, build_pan_send_row, collect_track_fx_slots, format_compact_pan_label,
};
use crate::views::mixer::gr_meter::{
    ChannelGrTelemetry, build_gr_meter_draw_commands, push_gr_meter_bar_commands,
};
use crate::views::mixer::send_matrix::build_send_matrix_section;
use crate::views::mixer::{MIXER_FADER_DEFAULT_DB, MixerViewState, MixerWorkspaceAction};
use crate::views::viewmodel::{WorkspaceAction, track_color_draw};

pub const MIXER_STRIP_WIDTH_PX: f32 = 138.0;
pub const MIXER_STRIP_BOTTOM_PADDING_PX: f32 = 8.0;
pub const MIXER_EXPANDED_STRIP_WIDTH_PX: f32 = 176.0;
pub const MIXER_EXPANDED_FADER_HEIGHT_PX: f32 = 168.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MixerViewMode {
    #[default]
    Compact,
    Expanded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MixerSectionVisibility {
    pub fx_inserts: bool,
    pub send_matrix: bool,
    pub dynamics_routing: bool,
}

impl Default for MixerSectionVisibility {
    fn default() -> Self {
        Self {
            fx_inserts: true,
            send_matrix: true,
            dynamics_routing: true,
        }
    }
}

pub const fn compute_mixer_fader_canvas_height(fx_slot_count: usize) -> f32 {
    match fx_slot_count {
        0 => 88.0,
        1 | 2 => 72.0,
        _ => 60.0,
    }
}

pub fn resolve_output_target_label(project: &Project, target: BusTarget) -> String {
    match target {
        BusTarget::Master => COPY_ROUTING_MASTER.to_string(),
        BusTarget::Bus(bus_id) => project
            .buses
            .get(&bus_id)
            .map(|bus| bus.name.as_str().to_string())
            .unwrap_or_else(|| COPY_ROUTING_UNKNOWN_BUS.to_string()),
    }
}

pub fn track_strip_key(tag: &str, track_id: TrackId) -> u64 {
    let mut h = 0xCBF2_9CE4_8422_2325_u64;
    for byte in tag.as_bytes() {
        h ^= u64::from(*byte);
        h = h.wrapping_mul(0x0100_0000_01B3);
    }
    h ^ track_id.get().wrapping_mul(0x9E37_79B9_7F4A_7C15)
}

pub(crate) fn build_track_mixer_strip(
    track: &Track,
    idx: usize,
    meter: TrackMeterReading,
    gain_diff: Option<(f64, f64)>,
    is_dark: bool,
    view: &mut ViewBuilder<'_>,
) {
    let seed = (idx as u64 + 1).wrapping_mul(0x9E37_79B9);
    let col_desc = RawNodeDesc::container()
        .width(Dim::px(MIXER_STRIP_WIDTH_PX))
        .height(Dim::percent(100.0))
        .padding(Edges::ltrb(0.0, 0.0, 0.0, MIXER_STRIP_BOTTOM_PADDING_PX))
        .gap(3.0);
    view.container(ui_key!("daw_mix_col") ^ seed, col_desc, |col| {
        col.card(
            ui_key!("daw_mix_card") ^ seed,
            CardDesc::default(),
            |card| {
                card.text(
                    ui_key!("daw_mix_name") ^ seed,
                    track.name.as_str().to_string(),
                    TextStyle::sized(12.0),
                );

                let fx_slots = collect_track_fx_slots(track);
                build_fx_slots_section(track, &fx_slots, seed, card);
                build_pan_send_row(track, seed, card);

                let fader_h = compute_mixer_fader_canvas_height(fx_slots.len());
                let accent = track_color_draw(track.color_index, is_dark);
                let cmds = build_mixer_strip_with_fader_draw_commands_colored(
                    meter.peak_l,
                    meter.peak_r,
                    track.gain_db.get(),
                    gain_diff,
                    accent,
                    108.0,
                    fader_h,
                );
                let canvas_key = ui_key!("daw_mix_meter") ^ seed;
                card.canvas_draw_list(canvas_key, Some(Vec2::new(108.0, fader_h)), cmds);
                card.declare_semantic(
                    canvas_key,
                    Role::Meter,
                    format!("{} 推子与电平", track.name.as_str()),
                );

                let ms_desc = RawNodeDesc::container()
                    .row()
                    .width(Dim::percent(100.0))
                    .gap(3.0);
                card.container(ui_key!("daw_mix_ms") ^ seed, ms_desc, |ms| {
                    let mute_btn = ButtonDesc::toggle_button("M", track.mute)
                        .compact()
                        .with_accessible_name(format!("静音 {}", track.name.as_str()));
                    ms.button_action(
                        ui_key!("daw_mix_m") ^ seed,
                        mute_btn,
                        WorkspaceAction::ToggleTrackMute { track_id: track.id },
                    );

                    let solo_btn = ButtonDesc::toggle_button("S", track.solo)
                        .compact()
                        .with_accessible_name(format!("独奏 {}", track.name.as_str()));
                    ms.button_action(
                        ui_key!("daw_mix_s") ^ seed,
                        solo_btn,
                        WorkspaceAction::ToggleTrackSolo { track_id: track.id },
                    );

                    let reset_btn = ButtonDesc::new(Rect::ZERO, "0dB")
                        .with_variant(ButtonVariant::Subtle)
                        .compact()
                        .with_accessible_name(format!("复位 {} 推子至 0 dB", track.name.as_str()));
                    ms.button_action(
                        ui_key!("daw_mix_reset") ^ seed,
                        reset_btn,
                        WorkspaceAction::SetTrackGainDb {
                            track_id: track.id,
                            gain_db: MIXER_FADER_DEFAULT_DB,
                        },
                    );
                });

                if let Some((before_db, after_db)) = gain_diff {
                    card.badge(
                        ui_key!("daw_mix_gain_diff") ^ seed,
                        BadgeDesc::label(format_gain_diff_badge(before_db, after_db)),
                    );
                } else {
                    let gain_text = format!("{:+.1} dB", track.gain_db.get());
                    card.badge(ui_key!("daw_mix_gain") ^ seed, BadgeDesc::label(gain_text));
                }

                let theme = if is_dark {
                    ThemeKind::Dark
                } else {
                    ThemeKind::Light
                };
                let freeze_snap = FreezeWorkspaceState::default()
                    .freeze_snapshot_for_track(track, DEFAULT_SAMPLE_RATE_HZ);
                let badge_props = FreezeBadgeProps {
                    track_id: track.id,
                    track_name: track.name.as_str().to_string(),
                    snapshot: freeze_snap.clone(),
                    compact: true,
                    theme,
                };
                build_freeze_status_badge(&badge_props, card);
                let peak_db = linear_to_dbfs(meter.peak_l.max(meter.peak_r));
                let stem_item = StemTelemetryItemProps {
                    track_id: track.id,
                    track_name: track.name.as_str().to_string(),
                    summary: StemTelemetryUiSummary {
                        track_id: track.id,
                        lufs_integrated: peak_db,
                        true_peak_dbtp: peak_db,
                        active_dsp_nodes: unbound_daw_dsp::telemetry::count_active_dsp_nodes(track),
                    },
                    freeze_snapshot: Some(freeze_snap),
                };
                build_stem_telemetry_badge(&stem_item, true, is_dark, card);
            },
        );
    });
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn build_expanded_track_mixer_strip(
    project: &Project,
    track: &Track,
    idx: usize,
    meter: TrackMeterReading,
    gain_diff: Option<(f64, f64)>,
    state: &MixerViewState,
    fader_height_px: f32,
    is_dark: bool,
    view: &mut ViewBuilder<'_>,
) {
    let seed = (idx as u64 + 1).wrapping_mul(0x9E37_79B9) ^ track.id.get().wrapping_mul(0x517C);
    let col_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(MIXER_EXPANDED_STRIP_WIDTH_PX))
        .height(Dim::percent(100.0))
        .padding(Edges::ltrb(0.0, 0.0, 0.0, MIXER_STRIP_BOTTOM_PADDING_PX))
        .gap(4.0);

    view.container(
        track_strip_key("daw_mix_exp_col", track.id),
        col_desc,
        |col| {
            col.card(
                track_strip_key("daw_mix_exp_card", track.id),
                CardDesc::default(),
                |card| {
                    let accent = track_color_draw(track.color_index, is_dark);
                    let color_bar_cmds = vec![Draw2dCommand::RoundedRect {
                        rect: Rect::new(0.0, 0.0, 148.0, 6.0),
                        radii: [3.0; 4],
                        fill: accent,
                        stroke: Draw2dColor::Token(Token::NONE),
                        stroke_width: 0.0,
                        opacity: 1.0,
                    }];
                    card.canvas_draw_list(
                        track_strip_key("daw_mix_exp_cbar", track.id),
                        Some(Vec2::new(148.0, 6.0)),
                        color_bar_cmds,
                    );

                    card.text(
                        track_strip_key("daw_mix_exp_name", track.id),
                        track.name.as_str().to_string(),
                        TextStyle::sized(12.5),
                    );

                    let target_name = resolve_output_target_label(project, track.output_target);
                    card.badge(
                        track_strip_key("daw_mix_exp_route", track.id),
                        BadgeDesc::label(format_routing_badge(&target_name)),
                    );

                    if state.sections.fx_inserts {
                        let custom_order = state.fx_slot_orders.get(&track.id).map(Vec::as_slice);
                        let fx_slots = collect_expanded_track_fx_slots(
                            track,
                            custom_order,
                            &state.fx_wet_dry_overrides,
                        );
                        build_expanded_fx_slots_section(
                            track,
                            &fx_slots,
                            state.fx_drag.as_ref(),
                            seed,
                            is_dark,
                            card,
                        );
                    }

                    if state.sections.send_matrix {
                        build_send_matrix_section(project, track, seed, is_dark, card);
                    }

                    let gr_telemetry = state.gr_telemetry.resolve_for_track(track);
                    if state.sections.dynamics_routing {
                        let dyn_desc = RawNodeDesc::container()
                            .row()
                            .width(Dim::percent(100.0))
                            .gap(4.0);
                        card.container(
                            track_strip_key("daw_mix_exp_dyn", track.id),
                            dyn_desc,
                            |dyn_row| {
                                dyn_row.text(
                                    track_strip_key("daw_mix_exp_dyn_lbl", track.id),
                                    format!("{COPY_SECTION_DYNAMICS} · {COPY_GR_LABEL}"),
                                    TextStyle::sized(10.0),
                                );
                                let gr_key = track_strip_key("daw_mix_exp_gr_canvas", track.id);
                                let gr_cmds = build_gr_meter_draw_commands(
                                    &gr_telemetry,
                                    44.0,
                                    42.0,
                                    is_dark,
                                );
                                dyn_row.canvas_draw_list(
                                    gr_key,
                                    Some(Vec2::new(44.0, 42.0)),
                                    gr_cmds,
                                );
                                dyn_row.declare_semantic(
                                    gr_key,
                                    Role::Meter,
                                    format_track_gr_accessible_name(track.name.as_str()),
                                );
                            },
                        );
                    }

                    let pan_row_desc = RawNodeDesc::container()
                        .row()
                        .width(Dim::percent(100.0))
                        .gap(4.0);
                    card.container(
                        track_strip_key("daw_mix_exp_pan_row", track.id),
                        pan_row_desc,
                        |pan_row| {
                            pan_row.button_action(
                                track_strip_key("daw_mix_exp_pan_reset", track.id),
                                ButtonDesc::new(
                                    Rect::ZERO,
                                    format_compact_pan_label(track.pan.get()),
                                )
                                .with_variant(ButtonVariant::Subtle)
                                .compact()
                                .with_accessible_name(format!("复位 {} 声像", track.name.as_str())),
                                MixerWorkspaceAction::SetTrackPan {
                                    track_id: track.id,
                                    pan: 0.0,
                                },
                            );
                            let peak_db = linear_to_dbfs(meter.peak_l.max(meter.peak_r));
                            pan_row.badge(
                                track_strip_key("daw_mix_exp_peak", track.id),
                                BadgeDesc::label(format_dbfs(peak_db)),
                            );
                        },
                    );

                    let fader_h = fader_height_px.max(96.0);
                    let strip_cmds = build_expanded_fader_meter_gr_commands(
                        meter.peak_l,
                        meter.peak_r,
                        track.gain_db.get(),
                        gain_diff,
                        &gr_telemetry,
                        accent,
                        148.0,
                        fader_h,
                        is_dark,
                    );
                    let fader_key = track_strip_key("daw_mix_exp_fader", track.id);
                    card.canvas_draw_list(fader_key, Some(Vec2::new(148.0, fader_h)), strip_cmds);
                    card.declare_semantic(
                        fader_key,
                        Role::Meter,
                        format_track_meter_accessible_name(track.name.as_str()),
                    );

                    let readout_desc = RawNodeDesc::container()
                        .row()
                        .width(Dim::percent(100.0))
                        .gap(4.0);
                    card.container(
                        track_strip_key("daw_mix_exp_readout", track.id),
                        readout_desc,
                        |readout| {
                            if let Some((before_db, after_db)) = gain_diff {
                                readout.badge(
                                    track_strip_key("daw_mix_exp_gdiff", track.id),
                                    BadgeDesc::label(format_gain_diff_badge(before_db, after_db)),
                                );
                            } else {
                                readout.badge(
                                    track_strip_key("daw_mix_exp_gain", track.id),
                                    BadgeDesc::label(format!("{:+.1} dB", track.gain_db.get())),
                                );
                            }
                            readout.badge(
                                track_strip_key("daw_mix_exp_gr_val", track.id),
                                BadgeDesc::label(gr_telemetry.readout_text()),
                            );
                        },
                    );

                    let ctrl_desc = RawNodeDesc::container()
                        .row()
                        .width(Dim::percent(100.0))
                        .gap(3.0);
                    card.container(
                        track_strip_key("daw_mix_exp_ctrl", track.id),
                        ctrl_desc,
                        |ctrl| {
                            ctrl.button_action(
                                track_strip_key("daw_mix_exp_mute", track.id),
                                ButtonDesc::toggle_button(COPY_MUTE_SHORT, track.mute)
                                    .compact()
                                    .with_accessible_name(format!("静音 {}", track.name.as_str())),
                                MixerWorkspaceAction::ToggleTrackMute { track_id: track.id },
                            );
                            ctrl.button_action(
                                track_strip_key("daw_mix_exp_solo", track.id),
                                ButtonDesc::toggle_button(COPY_SOLO_SHORT, track.solo)
                                    .compact()
                                    .with_accessible_name(format!("独奏 {}", track.name.as_str())),
                                MixerWorkspaceAction::ToggleTrackSolo { track_id: track.id },
                            );
                        },
                    );

                    let ctrl2_desc = RawNodeDesc::container()
                        .row()
                        .width(Dim::percent(100.0))
                        .gap(3.0);
                    card.container(
                        track_strip_key("daw_mix_exp_ctrl2", track.id),
                        ctrl2_desc,
                        |ctrl2| {
                            ctrl2.button_action(
                                track_strip_key("daw_mix_exp_rec", track.id),
                                ButtonDesc::toggle_button(
                                    COPY_RECORD_ARM_SHORT,
                                    track.record_arm.armed,
                                )
                                .compact()
                                .with_accessible_name(format!(
                                    "切换 {} 录音待命",
                                    track.name.as_str()
                                )),
                                MixerWorkspaceAction::ToggleTrackRecordArm { track_id: track.id },
                            );
                            ctrl2.button_action(
                                track_strip_key("daw_mix_exp_reset", track.id),
                                ButtonDesc::new(Rect::ZERO, COPY_RESET_ZERO_DB)
                                    .with_variant(ButtonVariant::Subtle)
                                    .compact()
                                    .with_accessible_name(format!(
                                        "复位 {} 推子至 0 dB",
                                        track.name.as_str()
                                    )),
                                MixerWorkspaceAction::ResetTrackGainDb { track_id: track.id },
                            );
                        },
                    );

                    let theme = if is_dark {
                        ThemeKind::Dark
                    } else {
                        ThemeKind::Light
                    };
                    let freeze_snap = FreezeWorkspaceState::default()
                        .freeze_snapshot_for_track(track, DEFAULT_SAMPLE_RATE_HZ);
                    let badge_props = FreezeBadgeProps {
                        track_id: track.id,
                        track_name: track.name.as_str().to_string(),
                        snapshot: freeze_snap.clone(),
                        compact: true,
                        theme,
                    };
                    build_freeze_status_badge(&badge_props, card);
                    let peak_db = linear_to_dbfs(meter.peak_l.max(meter.peak_r));
                    let stem_item = StemTelemetryItemProps {
                        track_id: track.id,
                        track_name: track.name.as_str().to_string(),
                        summary: StemTelemetryUiSummary {
                            track_id: track.id,
                            lufs_integrated: peak_db,
                            true_peak_dbtp: peak_db,
                            active_dsp_nodes: unbound_daw_dsp::telemetry::count_active_dsp_nodes(
                                track,
                            ),
                        },
                        freeze_snapshot: Some(freeze_snap),
                    };
                    build_stem_telemetry_badge(&stem_item, true, is_dark, card);
                },
            );
        },
    );
}

#[allow(clippy::too_many_arguments)]
pub fn build_expanded_fader_meter_gr_commands(
    peak_l: f32,
    peak_r: f32,
    gain_db: f64,
    gain_diff: Option<(f64, f64)>,
    gr_telemetry: &ChannelGrTelemetry,
    accent: Draw2dColor,
    width: f32,
    height: f32,
    is_dark: bool,
) -> Vec<Draw2dCommand> {
    let w = width.max(116.0);
    let h = height.max(72.0);
    let mut cmds = Vec::with_capacity(48);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [4.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE_SUNKEN),
        stroke: Draw2dColor::Token(Token::OUTLINE),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let track_y = 8.0;
    let track_h = (h - 16.0).max(32.0);
    let fader_cx = 26.0;

    for tick_db in [6.0_f64, 0.0, -6.0, -12.0, -24.0, -48.0] {
        let ty = track_y + track_h * (1.0 - fader_db_to_norm(tick_db));
        let is_zero = tick_db.abs() < 0.01;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(fader_cx - if is_zero { 14.0 } else { 9.0 }, ty),
            end: Vec2::new(fader_cx + if is_zero { 14.0 } else { 9.0 }, ty),
            color: Draw2dColor::Token(if is_zero {
                Token::OUTLINE_STRONG
            } else {
                Token::OUTLINE
            }),
            width: if is_zero { 1.4 } else { 0.8 },
            opacity: if is_zero { 0.95 } else { 0.55 },
        });
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(fader_cx - 3.0, track_y, 6.0, track_h),
        radii: [3.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE),
        stroke: Draw2dColor::Token(Token::OUTLINE),
        stroke_width: 0.75,
        opacity: 1.0,
    });

    if let Some((before_db, after_db)) = gain_diff {
        let y_a = track_y + track_h * (1.0 - fader_db_to_norm(before_db));
        let y_b = track_y + track_h * (1.0 - fader_db_to_norm(after_db));
        let lo_y = y_a.min(y_b);
        let hi_y = y_a.max(y_b);
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(fader_cx - 4.5, lo_y, 9.0, (hi_y - lo_y).max(2.0)),
            fill: Draw2dColor::Token(Token::WARNING),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 0.55,
        });
    }

    let thumb_norm = fader_db_to_norm(gain_db);
    let thumb_y =
        (track_y + track_h * (1.0 - thumb_norm) - 5.0).clamp(track_y, track_y + track_h - 10.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(fader_cx - 12.0, thumb_y, 24.0, 10.0),
        radii: [2.5; 4],
        fill: accent,
        stroke: Draw2dColor::Token(Token::ON_PRIMARY),
        stroke_width: 1.0,
        opacity: 0.98,
    });

    let meter_left_x = 54.0;
    let gr_w = 14.0;
    let gr_x = w - gr_w - 8.0;
    let meter_avail = (gr_x - meter_left_x - 8.0).max(20.0);
    let bar_w = ((meter_avail - 4.0) * 0.5).clamp(8.0, 22.0);
    let meter_right_x = meter_left_x + bar_w + 4.0;
    push_stereo_meter_bars(
        &mut cmds,
        [(meter_left_x, peak_l), (meter_right_x, peak_r)],
        track_y,
        bar_w,
        track_h,
    );

    push_gr_meter_bar_commands(
        &mut cmds,
        gr_telemetry,
        gr_x,
        track_y,
        gr_w,
        track_h,
        is_dark,
    );

    cmds
}

pub fn build_mixer_strip_draw_commands(
    peak_l: f32,
    peak_r: f32,
    accent: Token,
    width: f32,
    height: f32,
) -> Vec<Draw2dCommand> {
    let mut cmds = Vec::with_capacity(20);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, width, height),
        radii: [4.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE_SUNKEN),
        stroke: Draw2dColor::Token(Token::OUTLINE),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(2.0, 2.0, (width - 4.0).max(4.0), 4.0),
        fill: Draw2dColor::Token(accent),
        stroke: Draw2dColor::Token(Token::NONE),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let bar_y = 10.0;
    let bar_h = (height - 16.0).max(20.0);
    let bar_w = ((width - 20.0) * 0.5).clamp(8.0, 22.0);
    let left_x = 8.0;
    let right_x = left_x + bar_w + 4.0;
    push_stereo_meter_bars(
        &mut cmds,
        [(left_x, peak_l), (right_x, peak_r)],
        bar_y,
        bar_w,
        bar_h,
    );
    cmds
}

pub fn build_mixer_strip_with_fader_draw_commands(
    peak_l: f32,
    peak_r: f32,
    gain_db: f64,
    gain_diff: Option<(f64, f64)>,
    accent: Token,
    width: f32,
    height: f32,
) -> Vec<Draw2dCommand> {
    build_mixer_strip_with_fader_draw_commands_colored(
        peak_l,
        peak_r,
        gain_db,
        gain_diff,
        Draw2dColor::Token(accent),
        width,
        height,
    )
}

pub fn build_mixer_strip_with_fader_draw_commands_colored(
    peak_l: f32,
    peak_r: f32,
    gain_db: f64,
    gain_diff: Option<(f64, f64)>,
    accent: Draw2dColor,
    width: f32,
    height: f32,
) -> Vec<Draw2dCommand> {
    let mut cmds = Vec::with_capacity(32);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, width, height),
        radii: [4.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE_SUNKEN),
        stroke: Draw2dColor::Token(Token::OUTLINE),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(2.0, 2.0, (width - 4.0).max(4.0), 4.0),
        fill: accent,
        stroke: Draw2dColor::Token(Token::NONE),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let track_y = 10.0;
    let track_h = (height - 16.0).max(24.0);
    let fader_cx = 24.0;
    let zero_norm = fader_db_to_norm(0.0);
    let zero_y = track_y + track_h * (1.0 - zero_norm);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(fader_cx - 2.5, track_y, 5.0, track_h),
        radii: [2.5; 4],
        fill: Draw2dColor::Token(Token::SURFACE),
        stroke: Draw2dColor::Token(Token::OUTLINE),
        stroke_width: 0.75,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(fader_cx - 12.0, zero_y),
        end: Vec2::new(fader_cx + 12.0, zero_y),
        color: Draw2dColor::Token(Token::OUTLINE_STRONG),
        width: 1.25,
        opacity: 0.9,
    });

    if let Some((before_db, after_db)) = gain_diff {
        let y_a = track_y + track_h * (1.0 - fader_db_to_norm(before_db));
        let y_b = track_y + track_h * (1.0 - fader_db_to_norm(after_db));
        let lo_y = y_a.min(y_b);
        let hi_y = y_a.max(y_b);
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(fader_cx - 4.0, lo_y, 8.0, (hi_y - lo_y).max(2.0)),
            fill: Draw2dColor::Token(Token::WARNING),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 0.55,
        });
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(fader_cx - 10.0, y_a),
            end: Vec2::new(fader_cx + 10.0, y_a),
            color: Draw2dColor::Token(Token::OUTLINE_STRONG),
            width: 1.5,
            opacity: 0.9,
        });
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(fader_cx - 10.0, y_b),
            end: Vec2::new(fader_cx + 10.0, y_b),
            color: Draw2dColor::Token(Token::PRIMARY),
            width: 1.75,
            opacity: 0.95,
        });
    }

    let thumb_norm = fader_db_to_norm(gain_db);
    let thumb_y =
        (track_y + track_h * (1.0 - thumb_norm) - 4.0).clamp(track_y, track_y + track_h - 8.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(fader_cx - 10.0, thumb_y, 20.0, 8.0),
        radii: [2.0; 4],
        fill: accent,
        stroke: Draw2dColor::Token(Token::ON_PRIMARY),
        stroke_width: 1.0,
        opacity: 0.96,
    });

    let meter_left_x = 50.0;
    let bar_w = ((width - meter_left_x - 12.0) * 0.5).clamp(8.0, 20.0);
    let meter_right_x = meter_left_x + bar_w + 4.0;
    push_stereo_meter_bars(
        &mut cmds,
        [(meter_left_x, peak_l), (meter_right_x, peak_r)],
        track_y,
        bar_w,
        track_h,
    );

    cmds
}

fn push_stereo_meter_bars(
    cmds: &mut Vec<Draw2dCommand>,
    bars: [(f32, f32); 2],
    bar_y: f32,
    bar_w: f32,
    bar_h: f32,
) {
    let yellow_norm = dbfs_to_meter_norm(METER_YELLOW_THRESHOLD_DBFS);
    let red_norm = dbfs_to_meter_norm(METER_RED_THRESHOLD_DBFS);

    for (x, peak) in bars {
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(x, bar_y, bar_w, bar_h),
            fill: Draw2dColor::Token(Token::SURFACE),
            stroke: Draw2dColor::Token(Token::OUTLINE),
            stroke_width: 0.75,
            opacity: 1.0,
        });
        let norm = dbfs_to_meter_norm(linear_to_dbfs(peak));
        for (lo, hi, tone) in [
            (0.0_f32, yellow_norm, Token::SUCCESS),
            (yellow_norm, red_norm, Token::WARNING),
            (red_norm, 1.0_f32, Token::ERROR),
        ] {
            let active_hi = norm.min(hi);
            if active_hi > lo + 0.005 {
                let y_top = bar_y + bar_h * (1.0 - active_hi);
                let y_bot = bar_y + bar_h * (1.0 - lo);
                cmds.push(Draw2dCommand::Rect {
                    rect: Rect::new(
                        x + 1.0,
                        y_top,
                        (bar_w - 2.0).max(2.0),
                        (y_bot - y_top).max(1.5),
                    ),
                    fill: Draw2dColor::Token(tone),
                    stroke: Draw2dColor::Token(Token::NONE),
                    stroke_width: 0.0,
                    opacity: 0.92,
                });
            }
        }
    }
}
